//! Sending the model requests. The next request leaves as soon as the previous one frees a place, so a slow
//! response does not stop the others. Every paid response is saved as it arrives, and a crash, a pause
//! or a network break does not lose it. In an overload we wait, but an unclear paid request is not repeated.
use super::*;
use hexel_providers::catalog::Spec;
use std::collections::VecDeque;
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

/// One model request and its identifier within its own group.
pub(super) struct Job {
    pub key: String,
    pub role: &'static str,
    pub system: &'static str,
    pub prompt: Value,
    pub json: bool,
    pub think: bool,
    pub max_tokens: i64,
}
/// How many times a billed response that the service ended midway is requested again.
const RETRIES: usize = 2;
/// The waits in seconds when the service refuses a request because of an overload. A refused request costs nothing.
const PATIENCE: [u64; 6] = [5, 15, 30, 60, 120, 120];
/// The wait asked for by the service is followed up to this.
const LONGEST_WAIT: u64 = 300;
/// The model's own reasoning uses the same space as the response. This allowance is given to it on top of the space of the response,
/// so that long reasoning does not cut off the response. An unused allowance costs nothing.
const THOUGHT: i64 = 32_000;

/// The name of the stage without the progress of the previous group, so that the new progress replaces the old one and does not grow after it.
fn doing(reason: &str) -> String {
    let progress = |s: &str| match s.split_once(' ') {
        Some((n, "valmiina" | "done")) => n.split_once('/').is_some_and(|(a, b)| [a, b].iter().all(|v| !v.is_empty() && v.bytes().all(|c| c.is_ascii_digit()))),
        _ => s == "vastaus jäi kesken, pyydetään uudelleen" || s == "an answer was cut off, asking again",
    };
    let mut s = reason;
    while let Some((head, _)) = s.rsplit_once(" · ").filter(|(_, tail)| progress(tail)) {
        s = head;
    }
    s.into()
}
/// The largest response space that fits in the model's limits with this input.
fn most(spec: &Spec, job: &Job) -> i64 {
    let input = (job.prompt.to_string().len() + job.system.len()) as i64 / 2 + 1_500;
    spec.max_output.min(spec.context / 3).min(spec.context - input)
}
/// The space to request: the response's own space and the allowance for reasoning if the model reasons.
fn roomy(spec: &Spec, job: &Job, think: bool, answer: i64) -> i64 {
    let ponders = spec.thinking.as_ref().map_or(think, |v| !["off", "none"].contains(&v.level(think)));
    if ponders { (answer + THOUGHT).min(most(spec, job)).max(answer) } else { answer }
}
/// The response space of the new attempt without the allowance for reasoning, and whether the model reasons. `None` = the same request would not help.
/// If the response was cut off although the reasoning had its own allowance or the space cannot be increased, the next attempt is made without reasoning.
fn longer(reason: &str, job: &Job, answer: i64, tries: usize, most: i64) -> Option<(i64, bool)> {
    match reason {
        "filtered" => None,
        "length" => {
            let room = answer.saturating_mul(2).min(most).max(answer);
            let think = job.think && tries == 0 && job.max_tokens == answer && room > answer;
            (room > answer || think != job.think).then_some((room, think))
        }
        _ => Some((answer, job.think && tries == 0)),
    }
}
fn sized(j: &Job, think: bool, max_tokens: i64) -> Arc<Job> {
    Arc::new(Job { key: j.key.clone(), role: j.role, system: j.system, prompt: j.prompt.clone(), json: j.json, think, max_tokens })
}
struct Slot {
    job: Arc<Job>,
    /// The response's own space. `job.max_tokens` is larger when the reasoning has its allowance.
    answer: i64,
    /// The position in the group: the responses are returned in the order of the requests.
    at: usize,
    tries: usize,
    waits: usize,
}
struct Sent {
    slot: Slot,
    model: String,
}
/// The service did not take the request for processing.
fn refused(e: &(dyn std::error::Error + Send + Sync + 'static)) -> bool {
    e.is::<Busy>() || matches!(e.to_string().as_str(), "balance" | "daily" | "training" | "unavailable" | "rejected" | "unauthorized")
}
/// The identifier of the same request. The response space and the reasoning do not change what was asked.
fn seal(job: &Job, model: &str) -> String {
    format!("{:x}", Sha256::digest(format!("{model}\n{}\n{}\n{}\n{}", job.role, job.json, job.system, job.prompt)))
}
impl Controller {
    /// All the requests at the same time.
    pub(super) fn batch<S: Services>(&mut self, id: &str, epoch: u64, t: &Terms, s: &S, jobs: Vec<Job>) -> Result<Vec<(String, Result<Value>)>> {
        let wide = jobs.len();
        self.pool(id, epoch, t, s, jobs, wide, &mut |_, _, _| Ok(()))
    }
    /// At most `wide` requests at the same time. `arrived` gets every valid response as soon as it has arrived.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn pool<S: Services>(
        &mut self,
        id: &str,
        epoch: u64,
        t: &Terms,
        s: &S,
        jobs: Vec<Job>,
        wide: usize,
        arrived: &mut dyn FnMut(&mut Self, &str, &Value) -> Result<()>,
    ) -> Result<Vec<(String, Result<Value>)>> {
        let run = self.get(id)?;
        // A study that has ended allows only the planning of pictures requested by the user.
        let (after, goal, label) = (run.terminal(), run.goal_rev, doing(&run.reason));
        // The capacity of a free model is shared by everyone and may be full for a long time. Waiting costs nothing, so it is continued for about an hour.
        // When the user is waiting for finishing or for pictures, a shorter wait is enough.
        let finishing = run.phase == Phase::Finalizing && run.finish_by.or(run.deadline).is_some();
        let patience = |free: bool| match free {
            true if !finishing && !after => PATIENCE.len() + 12,
            false if finishing => 2,
            _ => PATIENCE.len(),
        };
        let all = jobs.len();
        let mut wide = wide.max(1);
        let long = all > wide;
        let mut out: Vec<(usize, String, Result<Value>)> = vec![];
        let mut queue: VecDeque<Slot> = VecDeque::new();
        // An earlier run paid for these but did not have time to use them. Each response is valid once.
        let mut saved: BTreeMap<String, Value> = if after { BTreeMap::new() } else { self.db.kept(id, goal, "inbox")?.into_iter().filter(|(_, v)| v["epoch"] != epoch).collect() };
        for (at, job) in jobs.into_iter().enumerate() {
            let seal = seal(&job, &t.roles[job.role]);
            match saved.remove(&seal) {
                Some(mut v) => {
                    self.db.drop_kept(id, goal, "inbox", &seal)?;
                    let reply = v["reply"].take();
                    arrived(self, &job.key, &reply)?;
                    out.push((at, job.key, Ok(reply)));
                }
                None => {
                    let answer = job.max_tokens;
                    let room = t.specs.get(&t.roles[job.role]).map_or(answer, |spec| roomy(spec, &job, job.think, answer));
                    queue.push_back(Slot { job: Arc::new(Job { max_tokens: room, ..job }), answer, at, tries: 0, waits: 0 });
                }
            }
        }
        let mut held: Vec<(String, u64, String)> = vec![];
        let cancel = AtomicBool::new(false);
        let (tx, rx) = mpsc::channel::<(String, Result<(String, Usage)>)>();
        let done = std::thread::scope(|scope| -> Result<()> {
            let mut flying: BTreeMap<String, Sent> = BTreeMap::new();
            let mut sent = 0;
            // The reservation does not fit in the spending limit until the real cost of some request in progress is known.
            let mut full = false;
            let mut pause: Option<Instant> = None;
            let mut halt: Option<String> = None;
            let mut work = || -> Result<()> {
                loop {
                    if pause.is_some_and(|at| Instant::now() >= at) {
                        pause = None;
                        let _ = self.note(id, epoch, &label);
                    }
                    while halt.is_none() && pause.is_none() && !full && flying.len() < wide {
                        let Some(mut slot) = queue.pop_front() else { break };
                        let model = t.roles[slot.job.role].clone();
                        match self.admit(id, epoch, t, &slot.job, &model, after) {
                            Ok(request) => {
                                sent += 1;
                                let (mut service, job, cancel, tx) = (s.clone(), slot.job.clone(), &cancel, tx.clone());
                                let effort = t.specs[&model].thinking.as_ref().map(|v| v.level(job.think).to_string());
                                let (name, to) = (request.clone(), model.clone());
                                scope.spawn(move || {
                                    let ask = Call { model: &to, role: job.role, system: job.system, prompt: &job.prompt, json: job.json, think: job.think, effort: effort.as_deref(), max_tokens: job.max_tokens as u32 };
                                    let reply = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| service.call(&ask, cancel)));
                                    let _ = tx.send((name, reply.unwrap_or_else(|_| Err("worker stopped".into()))));
                                });
                                flying.insert(request, Sent { slot, model });
                            }
                            // The allowance for reasoning must not prevent a request that would otherwise fit in the spending limit.
                            Err(e) if e.to_string() == "budget" && slot.job.max_tokens > slot.answer => {
                                slot.job = sized(&slot.job, slot.job.think, slot.answer);
                                queue.push_front(slot);
                            }
                            Err(e) if e.to_string() == "budget" && !flying.is_empty() => {
                                queue.push_front(slot);
                                full = true;
                            }
                            // On a repeat round the finished responses of the other requests are kept.
                            Err(e) if sent == 0 && out.is_empty() => return Err(e),
                            Err(e) => {
                                halt = Some(e.to_string());
                                out.push((slot.at, slot.job.key.clone(), Err(e)));
                            }
                        }
                    }
                    if flying.is_empty() && (halt.is_some() || queue.is_empty()) {
                        break;
                    }
                    let Ok((request, reply)) = rx.recv_timeout(Duration::from_millis(15)) else {
                        if halt.is_none() && !self.current(id, epoch, after) {
                            cancel.store(true, std::sync::atomic::Ordering::Release);
                            halt = Some("vanhentunut".into());
                        }
                        continue;
                    };
                    full = false;
                    let Sent { mut slot, model } = flying.remove(&request).ok_or(t.lang.pick("vastaus puuttuu", "no answer"))?;
                    let mut reply = self.receive(id, epoch, t, &slot.job, &model, &request, reply)?;
                    if let Err(e) = &reply {
                        let free = t.profile.free(&model);
                        // A paid unclear request is not repeated. A free one cannot leave a bill, so after a break a new attempt is made.
                        let torn = free && matches!(e.to_string().as_str(), "transport" | "stream" | "provider" | "incomplete");
                        let again = match (e.downcast_ref::<Cut>(), e.downcast_ref::<Busy>()) {
                            (Some(cut), _) if slot.tries < RETRIES => {
                                let spec = &t.specs[&model];
                                longer(cut.reason, &slot.job, slot.answer, slot.tries, most(spec, &slot.job)).map(|(answer, think)| {
                                    slot.tries += 1;
                                    slot.answer = answer;
                                    slot.job = sized(&slot.job, think, roomy(spec, &slot.job, think, answer));
                                    if !after {
                                        let _ = self.note(id, epoch, &say!(t.lang, "{label} · vastaus jäi kesken, pyydetään uudelleen", "{label} · an answer was cut off, asking again"));
                                    }
                                })
                            }
                            (_, busy) if busy.is_some() && slot.waits < patience(free) || torn && slot.waits < RETRIES => {
                                let asked = busy.and_then(|b| b.wait_s).unwrap_or(0).min(LONGEST_WAIT);
                                let wait = PATIENCE.get(slot.waits).copied().unwrap_or(LONGEST_WAIT).max(asked);
                                slot.waits += 1;
                                // One overload often refuses all the requests in progress: the pace is halved once because of it.
                                if pause.is_none() {
                                    wide = (wide / 2).max(1);
                                    let _ = self.note(id, epoch, &if torn {
                                        say!(t.lang, "Yhteys mallipalveluun katkesi, yritetään uudelleen {wait} sekunnin kuluttua", "The connection to the model service was lost, trying again in {wait} seconds")
                                    } else {
                                        say!(t.lang, "Mallipalvelu on ruuhkainen, jatketaan {wait} sekunnin kuluttua", "The model service is overloaded, continuing in {wait} seconds")
                                    });
                                }
                                let until = Instant::now() + s.second() * wait as u32;
                                pause = Some(pause.map_or(until, |at| at.max(until)));
                                Some(())
                            }
                            _ => None,
                        };
                        if again.is_some() && halt.is_none() {
                            queue.push_front(slot);
                            continue;
                        }
                        // A free model that has been full for a long time stops the work, so that the pages and chapters are not left undone one by one.
                        if free && e.is::<Busy>() {
                            reply = Err("crowded".into());
                        }
                    }
                    if let Ok(v) = &reply {
                        let seal = seal(&slot.job, &model);
                        let safe = !after && self.db.keep(id, epoch, "inbox", &seal, &json!({"epoch":epoch,"reply":v})).is_ok();
                        let used = arrived(self, &slot.job.key, v);
                        if safe && used.is_ok() {
                            held.push((id.into(), goal, seal));
                        } else if safe {
                            // An unusable response is not offered again when continuing.
                            self.db.drop_kept(id, goal, "inbox", &seal)?;
                        }
                        if let Err(e) = used {
                            reply = Err(e);
                        }
                    }
                    if let Err(e) = &reply {
                        if halt.is_none() && fatal(&e.to_string()) && e.to_string() != "budget" {
                            halt = Some(e.to_string());
                        }
                    }
                    out.push((slot.at, slot.job.key.clone(), reply));
                    if long && halt.is_none() && out.len() < all {
                        let _ = self.note(id, epoch, &say!(t.lang, "{label} · {}/{all} valmiina", "{label} · {}/{all} done", out.len()));
                    }
                }
                // After a stop those in the queue are not sent at all.
                if let Some(why) = &halt {
                    out.extend(queue.drain(..).map(|slot| (slot.at, slot.job.key.clone(), Err(why.clone().into()))));
                }
                Ok(())
            };
            let done = work();
            if done.is_err() {
                cancel.store(true, std::sync::atomic::Ordering::Release);
            }
            done
        });
        done?;
        // The responses of the previous group may still be processed by the same stage, those older than that have already been used.
        self.inbox.push_back(held);
        while self.inbox.len() > 2 {
            for (run, goal, key) in self.inbox.pop_front().unwrap_or_default() {
                self.db.drop_kept(&run, goal, "inbox", &key)?;
            }
        }
        out.sort_by_key(|(at, ..)| *at);
        Ok(out.into_iter().map(|(_, key, reply)| (key, reply)).collect())
    }
    fn current(&self, id: &str, epoch: u64, after: bool) -> bool {
        self.get(id).is_ok_and(|r| r.epoch == epoch && (after || matches!(r.phase, Phase::Running | Phase::Finalizing)))
    }
    /// Status information for the duration of the wait. The clock does not advance, so this cannot trigger the deadline.
    fn note(&mut self, id: &str, epoch: u64, text: &str) -> Result<()> {
        let now = self.get(id)?.observed_at;
        self.progress(id, epoch, text, now)
    }
    /// Reserves the cost before sending and returns the identifier of the request.
    fn admit(&mut self, id: &str, epoch: u64, t: &Terms, job: &Job, model: &str, after: bool) -> Result<String> {
        let spec = t.specs.get(model).ok_or(t.lang.pick("Mallin tiedot puuttuvat", "Model details are missing"))?;
        // There are at most as many tokens as bytes, so the reservation cannot fall below the cost.
        let bound = Usage { input: (job.prompt.to_string().len() + job.system.len() + 256) as i64, output: job.max_tokens, cached: 0 };
        let request = format!("model-{}", self.db.spent(id)?.0);
        if let Err(e) = self.db.reserve(id, &request, epoch as i64, t.price(spec, bound), false, if after { "picture" } else { job.role }) {
            return Err(if self.get(id)?.epoch != epoch { "vanhentunut".into() } else { e });
        }
        if !self.db.send_once(id, &request)? {
            return Err("vanhentunut".into());
        }
        Ok(request)
    }
    /// Records the real cost and interprets the response.
    #[allow(clippy::too_many_arguments)]
    fn receive(&mut self, id: &str, epoch: u64, t: &Terms, job: &Job, model: &str, request: &str, result: Result<(String, Usage)>) -> Result<Result<Value>> {
        let cost = match &result {
            Ok((_, usage)) => t.price(&t.specs[model], *usage),
            Err(e) => match e.downcast_ref::<Cut>() {
                Some(cut) => t.price(&t.specs[model], cut.usage),
                // The service refused the request before processing: the reservation is released. The cost of any other error remains unclear.
                None => refused(e.as_ref()).then_some(0),
            },
        };
        // No bill arises from a free model's request even if the response is cut off.
        let cost = cost.or_else(|| t.profile.free(model).then_some(0));
        let current = self.db.reconcile(id, request, cost)?;
        // A refused request used nothing. The usage of a broken connection is not known, so it is not guessed.
        let used = match &result {
            Ok((_, usage)) => Some(*usage),
            Err(e) => e.downcast_ref::<Cut>().map(|cut| cut.usage).or_else(|| refused(e.as_ref()).then(Usage::default)),
        };
        if let Some(used) = used {
            self.db.measure(id, request, used.input, used.output)?;
        }
        if let Err(e) = &result {
            // The reason stays in the log. Something preventing the recording (e.g. the user's pause) must not cover the error itself.
            let (reason, usage) = match e.downcast_ref::<Cut>() {
                Some(cut) => (cut.reason.to_string(), Some(cut.usage)),
                None if e.is::<Busy>() => ("busy".into(), None),
                None => (e.to_string(), None),
            };
            let _ = self.db.keep(id, epoch, "trouble", request, &json!({"role":job.role,"step":job.prompt["step"],"reason":reason,"output":usage.map(|u| u.output),"room":job.max_tokens}));
        }
        Ok(match result {
            Err(e) if !current && e.is::<Cut>() => Err("vanhentunut".into()),
            Err(e) => Err(e),
            Ok(_) if !current => Err("vanhentunut".into()),
            Ok((raw, _)) if job.json => parse_json_reply(&raw).map_err(Into::into),
            Ok((raw, _)) => Ok(json!(extract_markdown(&raw))),
        })
    }
    /// One essential request. An invalid but billed response is requested once again;
    /// a request left unclear is not repeated.
    pub(super) fn single<S: Services>(&mut self, id: &str, epoch: u64, t: &Terms, s: &S, make: impl Fn() -> Job) -> Result<Value> {
        let mut last = None;
        for _ in 0..2 {
            let (_, result) = self.batch(id, epoch, t, s, vec![make()])?.pop().ok_or(t.lang.pick("vastaus puuttuu", "no answer"))?;
            match result {
                Err(e) if e.is::<serde_json::Error>() => last = Some(e),
                other => return other,
            }
        }
        Err(last.unwrap())
    }
    /// The responses by key and the failed requests with their reasons. A reason that stops the study is returned as an error.
    /// `soft`: running out of money is not an error, but the responses received are used.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn each<S: Services>(&mut self, id: &str, epoch: u64, t: &Terms, s: &S, jobs: Vec<Job>, wide: usize, soft: bool) -> Result<(BTreeMap<String, Value>, Vec<(String, Failure)>)> {
        let stops = |e: &Failure| fatal(&e.to_string()) && !(soft && e.to_string() == "budget");
        let keys: Vec<String> = jobs.iter().map(|j| j.key.clone()).collect();
        let replies = match self.pool(id, epoch, t, s, jobs, wide, &mut |_, _, _| Ok(())) {
            Ok(v) => v,
            Err(e) if stops(&e) => return Err(e),
            Err(e) => return Ok((BTreeMap::new(), keys.into_iter().map(|k| (k, e.to_string().into())).collect())),
        };
        let (mut out, mut lost) = (BTreeMap::new(), vec![]);
        for (key, reply) in replies {
            match reply {
                Ok(v) => {
                    out.insert(key, v);
                }
                Err(e) if stops(&e) => return Err(e),
                Err(e) => lost.push((key, e)),
            }
        }
        Ok((out, lost))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use hexel_providers::catalog::Thinking;
    use std::sync::Mutex;

    #[test]
    fn progress_replaces_the_earlier_progress() {
        for (reason, name) in [("Luetaan lähteitä · 10/11 valmiina", "Luetaan lähteitä"), ("Laboratorio · kirjoitetaan (2) · 3/9 valmiina · 1/9 valmiina", "Laboratorio · kirjoitetaan (2)"), ("Reading · 1/2 done · an answer was cut off, asking again", "Reading"), ("Laboratorio · ajetaan 2 koetta · 0/2 ajettu", "Laboratorio · ajetaan 2 koetta · 0/2 ajettu"), ("Kaikki valmiina", "Kaikki valmiina")] {
            assert_eq!(doing(reason), name);
        }
    }
    /// A service whose response times, overload and breaks are set by the identifier of the request.
    #[derive(Clone, Default)]
    struct Desk {
        log: Arc<Mutex<Vec<String>>>,
        /// How many times the service refuses a request before it accepts them, and the wait it asks for.
        busy: Arc<Mutex<usize>>,
        wait_s: Option<u64>,
        /// The identifier whose response is delayed until all the others have responded.
        slow: &'static str,
        /// The identifier whose connection breaks.
        torn: &'static str,
        /// How many tokens the response takes with its reasoning and without reasoning. A smaller space cuts it off.
        needs: (u32, u32),
        /// The length of a second in the test.
        tick: Duration,
        now: Arc<Mutex<(usize, usize)>>,
        /// How many requests wait for each other before the first response. A slow disk must not spread them over different times.
        meet: usize,
    }
    impl Desk {
        fn said(&self, what: &str) -> usize {
            self.log.lock().unwrap().iter().filter(|v| v.starts_with(what)).count()
        }
    }
    impl Services for Desk {
        fn ready(&self) -> bool {
            true
        }
        fn model(&mut self, _: &str, _: &str, _: &Value, _: &AtomicBool) -> Result<(String, i64)> {
            unreachable!()
        }
        fn search(&mut self, _: &str) -> hexel_policy::Result<(u16, Value)> {
            unreachable!()
        }
        fn read(&mut self, _: WebUrl) -> hexel_policy::Result<(WebUrl, String, Vec<u8>)> {
            unreachable!()
        }
        fn second(&self) -> Duration {
            self.tick
        }
        fn call(&mut self, a: &Call<'_>, cancel: &AtomicBool) -> Result<(String, Usage)> {
            let name = a.prompt["name"].as_str().unwrap().to_string();
            {
                let mut left = self.busy.lock().unwrap();
                if *left > 0 {
                    *left -= 1;
                    self.log.lock().unwrap().push(format!("torjuttu {name}"));
                    return Err(Box::new(Busy { wait_s: self.wait_s }));
                }
            }
            self.log.lock().unwrap().push(format!("kysytty {name} {:?}", a.effort));
            self.log.lock().unwrap().push(format!("tila {name} {} {}", a.max_tokens, a.think));
            if a.max_tokens < if a.think { self.needs.0 } else { self.needs.1 } {
                return Err(Box::new(Cut { reason: "length", usage: Usage { input: 100, output: a.max_tokens as i64, cached: 0 } }));
            }
            {
                let mut now = self.now.lock().unwrap();
                now.0 += 1;
                now.1 = now.1.max(now.0);
            }
            let start = Instant::now();
            while self.now.lock().unwrap().1 < self.meet && start.elapsed() < Duration::from_secs(10) {
                std::thread::sleep(Duration::from_millis(1));
            }
            std::thread::sleep(Duration::from_millis(5));
            if name == self.slow {
                let all = a.prompt["all"].as_u64().unwrap() as usize;
                let start = Instant::now();
                while self.said("vastattu") + 1 < all && start.elapsed() < Duration::from_secs(60) && !cancel.load(std::sync::atomic::Ordering::Acquire) {
                    std::thread::sleep(Duration::from_millis(2));
                }
            }
            self.now.lock().unwrap().0 -= 1;
            if name == self.torn {
                return Err("transport".into());
            }
            self.log.lock().unwrap().push(format!("vastattu {name}"));
            Ok((json!({"ok":name}).to_string(), Usage { input: 100, output: 100, cached: 50 }))
        }
    }
    fn jobs(n: usize) -> Vec<Job> {
        (1..=n).map(|i| Job { key: format!("k{i}"), role: "writer", system: "ohje", prompt: json!({"step":"koe","name":format!("p{i}"),"all":n}), json: true, think: false, max_tokens: 1_000 }).collect()
    }
    fn start(d: &Desk, limit: Option<i64>) -> Result<(tempfile::TempDir, Controller, Terms)> {
        opened(d, super::super::tests::terms(Depth::Tiivis, limit))
    }
    fn opened(d: &Desk, t: Terms) -> Result<(tempfile::TempDir, Controller, Terms)> {
        let dir = tempfile::tempdir()?;
        let mut c = Controller::open(&dir.path().join("db"))?;
        c.research_create("web-x", "Pitkä aihe", &t, d)?;
        Ok((dir, c, t))
    }
    fn desk() -> Desk {
        Desk { tick: Duration::from_millis(1), ..Default::default() }
    }
    fn good(out: &[(String, Result<Value>)]) -> Vec<&str> {
        out.iter().filter(|(_, r)| r.is_ok()).map(|(k, _)| k.as_str()).collect()
    }

    #[test]
    fn slow_reply_does_not_hold_up_the_rest_and_each_is_used_on_arrival() -> Result<()> {
        let d = Desk { slow: "p1", meet: 3, ..desk() };
        let (_dir, mut c, t) = start(&d, None)?;
        let mut order = vec![];
        let out = c.pool("web-x", 1, &t, &d, jobs(9), 3, &mut |c, key, v| {
            // The response is saved even before it is used.
            assert!(c.db.kept("web-x", 1, "inbox")?.iter().any(|(_, kept)| kept["reply"] == *v));
            order.push(key.to_string());
            Ok(())
        })?;
        assert_eq!(order.last().map(String::as_str), Some("k1"), "{order:?}");
        // The results are still returned in the order of the requests.
        assert_eq!(good(&out), (1..=9).map(|i| format!("k{i}")).collect::<Vec<_>>());
        assert_eq!(d.now.lock().unwrap().1, 3, "enintään kolme yhtä aikaa");
        assert_eq!(c.costs("web-x")?.2, 0);
        Ok(())
    }
    #[test]
    fn paid_reply_survives_a_break_and_is_not_bought_twice() -> Result<()> {
        let d = Desk { torn: "p3", ..desk() };
        let (_dir, mut c, t) = start(&d, None)?;
        let out = c.batch("web-x", 1, &t, &d, jobs(4))?;
        assert_eq!(good(&out), ["k1", "k2", "k4"]);
        c.hold("web-x", 1, "Työ keskeytyi", 2)?;
        let epoch = c.apply("web-x", "resume", Event::Resume, 3)?.epoch;
        let again = Desk { torn: "", ..d.clone() };
        let out = c.batch("web-x", epoch, &t, &again, jobs(4))?;
        assert_eq!((good(&out).len(), d.said("kysytty p1"), d.said("kysytty p3")), (4, 1, 2));
        // The same response is valid only once: a new request in the same run goes to the service.
        c.batch("web-x", epoch, &t, &again, jobs(1))?;
        assert_eq!(d.said("kysytty p1"), 2);
        // An unclear request stays reserved, and old responses do not accumulate.
        assert!(c.costs("web-x")?.2 > 0);
        for i in 0..3 {
            c.batch("web-x", epoch, &t, &again, jobs(i + 1).split_off(i))?;
        }
        assert!(c.db.kept("web-x", 1, "inbox")?.len() <= 2);
        Ok(())
    }
    #[test]
    fn unusable_reply_is_not_offered_again() -> Result<()> {
        let d = desk();
        let (_dir, mut c, t) = start(&d, None)?;
        let out = c.pool("web-x", 1, &t, &d, jobs(2), 2, &mut |_, key, _| if key == "k1" { Err("ei kelpaa".into()) } else { Ok(()) })?;
        assert_eq!(good(&out), ["k2"]);
        assert_eq!(c.db.kept("web-x", 1, "inbox")?.len(), 1);
        Ok(())
    }
    #[test]
    fn busy_service_is_waited_out_for_free() -> Result<()> {
        let d = Desk { busy: Arc::new(Mutex::new(5)), wait_s: Some(40), ..desk() };
        let (_dir, mut c, t) = start(&d, None)?;
        let begun = Instant::now();
        let out = c.batch("web-x", 1, &t, &d, jobs(4))?;
        assert_eq!((good(&out).len(), d.said("torjuttu"), d.said("vastattu")), (4, 5, 4));
        assert!(begun.elapsed() >= Duration::from_millis(80), "palvelun pyytämää odotusta noudatettiin kahdesti");
        // Refused requests cost nothing and do not remain reserved.
        let (_, paid, open, _) = c.costs("web-x")?;
        assert_eq!(c.tokens("web-x")?, (400, 400, 0));
        assert_eq!((paid, open), (4 * t.price(&t.specs["m"], Usage { input: 100, output: 100, cached: 50 }).unwrap(), 0));
        assert!(c.db.kept("web-x", 1, "trouble")?.iter().all(|(_, v)| v["reason"] == "busy"));
        assert!(c.events("web-x", 0)?.iter().any(|(_, v)| v.to_string().contains("ruuhkainen, jatketaan 40 sekunnin kuluttua")));
        // An endless overload ends in a clear message, not in waiting.
        let stuck = Desk { busy: Arc::new(Mutex::new(usize::MAX)), ..desk() };
        let out = c.batch("web-x", 1, &t, &stuck, jobs(1))?;
        assert!(out[0].1.as_ref().unwrap_err().to_string().contains("ruuhkainen"));
        assert_eq!(stuck.said("torjuttu"), 1 + PATIENCE.len());
        assert_eq!(c.costs("web-x")?.2, 0);
        Ok(())
    }
    /// The same study with OpenRouter's free model.
    fn gratis() -> Terms {
        let mut t = super::super::tests::terms(Depth::Tiivis, Some(1));
        let name = "tekija/malli:free".to_string();
        t.profile = hexel_providers::adapters::Profile { provider: hexel_providers::adapters::Provider::Openrouter, route: "tekija".into(), ..Default::default() };
        t.roles.values_mut().for_each(|m| *m = name.clone());
        let spec = Spec { model: name.clone(), input: 0, output: 0, ..t.specs["m"].clone() };
        (t.specs, t.micro_per_token) = (BTreeMap::from([(name, spec)]), 0);
        t
    }
    #[test]
    fn zero_price_is_accepted_only_from_a_free_model() {
        let t = gratis();
        assert!(t.validate().is_ok());
        // The same zero in another model is a missing price, not a free service.
        let mut paid = gratis();
        paid.roles.insert("writer".into(), "tekija/malli".into());
        paid.specs.insert("tekija/malli".into(), t.specs["tekija/malli:free"].clone());
        assert!(paid.validate().is_err());
        paid.micro_per_token = 1;
        assert!(paid.validate().unwrap_err().to_string().contains("hintoja ei tiedetä"));
        assert!(Terms { depth: None, ..gratis() }.validate().is_err());
    }
    #[test]
    fn free_request_is_repeated_after_a_break_and_costs_nothing() -> Result<()> {
        let d = Desk { torn: "p2", ..desk() };
        let (_dir, mut c, t) = opened(&d, gratis())?;
        let out = c.batch("web-x", 1, &t, &d, jobs(3))?;
        assert_eq!((good(&out), d.said("kysytty p2")), (vec!["k1", "k3"], 1 + RETRIES));
        assert_eq!(out[1].1.as_ref().unwrap_err().to_string(), "transport");
        let (_, paid, open, _) = c.costs("web-x")?;
        assert_eq!((paid, open), (0, 0), "epäselvää laskua ei jää");
        assert!(c.events("web-x", 0)?.iter().any(|(_, v)| v.to_string().contains("katkesi, yritetään uudelleen 5 sekunnin kuluttua")));
        Ok(())
    }
    #[test]
    fn crowded_free_model_is_waited_for_long_and_then_the_work_stops() -> Result<()> {
        let d = Desk { busy: Arc::new(Mutex::new(PATIENCE.len() + 5)), tick: Duration::from_micros(10), ..desk() };
        let (_dir, mut c, t) = opened(&d, gratis())?;
        assert_eq!(good(&c.batch("web-x", 1, &t, &d, jobs(1))?), ["k1"]);
        // A stopping reason is returned as an error, so no page is silently left unread.
        let stuck = Desk { busy: Arc::new(Mutex::new(usize::MAX)), tick: d.tick, ..desk() };
        let stop = c.each("web-x", 1, &t, &stuck, jobs(3), 1, true).unwrap_err();
        assert_eq!((stop.to_string().as_str(), stuck.said("torjuttu p1"), stuck.said("torjuttu p2")), ("crowded", 1 + PATIENCE.len() + 12, 0));
        assert_eq!(c.costs("web-x")?.2, 0);
        Ok(())
    }
    #[test]
    fn pause_ends_the_wait() -> Result<()> {
        // The wait would last for hours, so the test ends only if a pause cuts it off.
        let d = Desk { busy: Arc::new(Mutex::new(1)), tick: Duration::from_secs(3_600), ..desk() };
        let (dir, mut c, t) = start(&d, None)?;
        let path = dir.path().join("db");
        let user = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(100));
            Controller::open(&path).unwrap().apply("web-x", "pause", Event::Pause, 2).unwrap();
        });
        let out = c.batch("web-x", 1, &t, &d, jobs(1))?;
        user.join().unwrap();
        assert_eq!(out[0].1.as_ref().unwrap_err().to_string(), "vanhentunut");
        assert_eq!(d.said("kysytty"), 0);
        Ok(())
    }
    #[test]
    fn budget_waits_for_running_requests_before_giving_up() -> Result<()> {
        let d = desk();
        let (_dir, c, t) = start(&d, None)?;
        let one = t.price(&t.specs["m"], Usage { input: (jobs(1)[0].prompt.to_string().len() + 4 + 256) as i64, output: 1_000, cached: 0 }).unwrap();
        drop(c);
        // The limit is enough for one reservation at a time, but the real costs are much smaller.
        let (_dir, mut c, t) = start(&d, Some(one + one / 2))?;
        let out = c.batch("web-x", 1, &t, &d, jobs(3))?;
        assert_eq!(good(&out).len(), 3);
        // When not a single reservation fits, the reason is the spending limit.
        let (_dir, mut c, t) = start(&d, Some(one / 2))?;
        assert_eq!(c.batch("web-x", 1, &t, &d, jobs(2)).unwrap_err().to_string(), "budget");
        Ok(())
    }
    #[test]
    fn thinking_level_follows_the_task() -> Result<()> {
        let d = desk();
        let (_dir, mut c, mut t) = start(&d, None)?;
        t.specs.get_mut("m").unwrap().thinking = Some(Thinking { light: "low".into(), deep: "high".into() });
        let deep = Job { think: true, ..jobs(2).pop().unwrap() };
        c.batch("web-x", 1, &t, &d, jobs(1).into_iter().chain([deep]).collect())?;
        assert_eq!((d.said("kysytty p1 Some(\"low\")"), d.said("kysytty p2 Some(\"high\")")), (1, 1));
        Ok(())
    }
    fn sizes(d: &Desk) -> Vec<String> {
        d.log.lock().unwrap().iter().filter_map(|v| v.strip_prefix("tila p1 ")).map(str::to_string).collect()
    }
    fn pondering(max_tokens: i64) -> Vec<Job> {
        jobs(1).into_iter().map(|j| Job { think: true, max_tokens, ..j }).collect()
    }
    /// In the user's run on 24.12.2026 the check needed 16 500 tokens, there was space for 12 000 and the work was paid for twice.
    #[test]
    fn thinking_does_not_eat_the_room_of_the_answer() -> Result<()> {
        let d = Desk { needs: (16_500, 4_000), ..desk() };
        let (_dir, mut c, mut t) = start(&d, None)?;
        assert_eq!(good(&c.batch("web-x", 1, &t, &d, pondering(12_000))?), ["k1"]);
        assert_eq!(sizes(&d), ["44000 true"]);
        assert!(c.db.kept("web-x", 1, "trouble")?.is_empty());
        // An unused allowance is released: only the real cost remains to be paid.
        assert_eq!(c.costs("web-x")?.2, 0);
        // Without reasoning no allowance is needed. A model whose reasoning cannot be switched off always gets it.
        for (light, room) in [("off", "4000 false"), ("low", "36000 false")] {
            t.specs.get_mut("m").unwrap().thinking = Some(Thinking { light: light.into(), deep: "high".into() });
            let d = desk();
            c.batch("web-x", 1, &t, &d, pondering(4_000).into_iter().map(|j| Job { think: false, ..j }).collect())?;
            assert_eq!(sizes(&d), [room]);
        }
        Ok(())
    }
    #[test]
    fn reserve_for_thinking_never_blocks_a_request_that_fits_the_budget() -> Result<()> {
        let price = |t: &Terms, output| t.price(&t.specs["m"], Usage { input: 1_000, output, cached: 0 }).unwrap();
        let d = desk();
        let (_dir, _c, t) = start(&d, None)?;
        let (_dir, mut c, t) = start(&d, Some(price(&t, 12_000)))?;
        assert_eq!(good(&c.batch("web-x", 1, &t, &d, pondering(12_000))?), ["k1"]);
        assert_eq!(sizes(&d), ["12000 true"]);
        // When there is not enough money even for a small request, the reason is still the spending limit.
        let (_dir, mut c, t) = start(&d, Some(price(&t, 6_000)))?;
        assert_eq!(c.batch("web-x", 1, &t, &d, pondering(12_000)).unwrap_err().to_string(), "budget");
        Ok(())
    }
    #[test]
    fn cut_answer_gets_more_room_and_then_skips_thinking() -> Result<()> {
        // The reasoning does not end even within its own allowance: the next attempt writes the response at once.
        let d = Desk { needs: (u32::MAX, 20_000), ..desk() };
        let (_dir, mut c, t) = start(&d, None)?;
        assert_eq!(good(&c.batch("web-x", 1, &t, &d, pondering(12_000))?), ["k1"]);
        assert_eq!(sizes(&d), ["44000 true", "24000 false"]);
        assert!(c.events("web-x", 0)?.iter().any(|(_, v)| v.to_string().contains("vastaus jäi kesken, pyydetään uudelleen")));
        // The model's limits also hold with the input. In a full space the help is to go without reasoning, not to repeat the same.
        let d = Desk { needs: (u32::MAX, 5_000), ..desk() };
        let (_dir, mut c, mut t) = start(&d, None)?;
        t.specs.get_mut("m").unwrap().context = 18_000;
        assert_eq!(good(&c.batch("web-x", 1, &t, &d, pondering(6_000))?), ["k1"]);
        assert_eq!(sizes(&d), ["6000 true", "6000 false"]);
        let long = Job { prompt: json!({"step":"koe","name":"p1","all":1,"text":"x".repeat(20_000)}), ..pondering(4_000).pop().unwrap() };
        let d = desk();
        c.batch("web-x", 1, &t, &d, vec![long])?;
        let room: i64 = sizes(&d)[0].split(' ').next().unwrap().parse()?;
        assert!((4_000..=6_000).contains(&room) && room + 10_000 + 1_500 <= 18_000, "{room}");
        // When the response does not fit in any space, there are at most three attempts.
        let d = Desk { needs: (u32::MAX, u32::MAX), ..desk() };
        let (_dir, mut c, t) = start(&d, None)?;
        assert!(c.batch("web-x", 1, &t, &d, pondering(12_000))?[0].1.is_err());
        assert_eq!(sizes(&d), ["44000 true", "24000 false", "48000 false"]);
        Ok(())
    }
    /// The cache discount is calculated only with a known price.
    #[test]
    fn cached_input_costs_less_only_when_the_price_is_known() {
        let t = super::super::tests::terms(Depth::Tiivis, None);
        let used = Usage { input: 1_000_000, output: 0, cached: 400_000 };
        let mut spec = t.specs["m"].clone();
        assert_eq!(t.price(&spec, used), Some(300_000));
        spec.cached = Some(6_000);
        assert_eq!(t.price(&spec, used), Some(182_400));
        // A faulty price or number does not make a call cheaper than it can be.
        spec.cached = Some(900_000);
        assert_eq!(t.price(&spec, used), Some(300_000));
        spec.cached = Some(0);
        assert_eq!(t.price(&spec, Usage { cached: 9_000_000, ..used }), Some(0));
    }
}
