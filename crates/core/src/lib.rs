use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub mod lang;
pub mod quality;
pub use lang::{english, Lang};
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Running,
    Reviewing,
    Waiting,
    Paused,
    Finalizing,
    Completed,
    Partial,
    Stopped,
}
use Phase::*;
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Run {
    pub objective: String,
    pub goal_rev: u64,
    pub epoch: u64,
    pub rev: u64,
    pub phase: Phase,
    pub questions: BTreeSet<String>,
    pub facts: BTreeMap<String, String>,
    pub archived: Vec<String>,
    pub deadline: Option<u64>,
    pub finish_by: Option<u64>,
    pub report: String,
    pub reason: String,
    pub observed_at: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub graph: Option<quality::Graph>,
    /// The language is chosen when the study is created, and it does not change midway.
    #[serde(default, skip_serializing_if = "Lang::is_default")]
    pub lang: Lang,
}
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Event {
    Question {
        id: String,
    },
    Finding {
        id: String,
        text: String,
        epoch: u64,
    },
    Propose,
    Review {
        accepted: bool,
    },
    Pause,
    Resume,
    Stop,
    Finish {
        within_s: u64,
    },
    /// Writes an unfinished report to the end from the collected material. There is no time limit.
    Compose,
    Extend {
        deadline: u64,
    },
    Steer {
        text: String,
        retain: BTreeSet<String>,
    },
    Tick,
}
use Event::*;
impl Run {
    pub fn new(objective: &str, deadline: Option<u64>) -> Self {
        Self::new_in(Lang::Fi, objective, deadline)
    }
    pub fn new_in(lang: Lang, objective: &str, deadline: Option<u64>) -> Self {
        Self {
            lang,
            objective: objective.into(),
            goal_rev: 1,
            epoch: 1,
            rev: 1,
            phase: Running,
            questions: BTreeSet::from(["root".into()]),
            facts: BTreeMap::new(),
            archived: vec![],
            deadline,
            finish_by: None,
            report: say!(lang, "{objective}\nEi vielä havaintoja.", "{objective}\nNo findings yet."),
            reason: String::new(),
            observed_at: 0,
            graph: None,
        }
    }
    pub fn accepts_work(&self) -> bool {
        self.phase == Running
    }
    pub fn terminal(&self) -> bool {
        matches!(self.phase, Completed | Partial | Stopped)
    }
    fn freeze(&mut self, phase: Phase, why: &str) {
        self.phase = phase;
        self.epoch += 1;
        self.reason = why.into()
    }
    pub fn render(&mut self) {
        let l = self.lang;
        let mut lines = vec![self.objective.clone()];
        lines.extend(self.facts.iter().map(|(k, v)| {
            if k == "root" {
                v.clone()
            } else {
                format!("{k}: {v}")
            }
        }));
        lines.extend(self.questions.iter().map(|v| {
            if v == "root" {
                l.pick("Avoin: pääkysymys", "Open: main question").into()
            } else {
                say!(l, "Avoin: {v}", "Open: {v}")
            }
        }));
        self.report = lines.join("\n")
    }
    pub fn reduce(&self, event: Event, now: u64) -> Result<Self, &'static str> {
        if self.terminal() && !(matches!(event, Compose) && self.phase != Completed) {
            return Err("terminal");
        }
        let mut r = self.clone();
        let l = self.lang;
        let now = now.max(self.observed_at);
        r.observed_at = now;
        if self.terminal() {
            // The old deadline has already passed, and it does not concern the user's new request.
            (r.deadline, r.finish_by) = (None, None);
            r.freeze(Finalizing, l.pick("Kirjoitetaan raportti loppuun", "Writing the rest of the report"));
            r.rev += 1;
            r.render();
            return Ok(r);
        }
        if matches!(event, Stop) {
            r.freeze(Stopped, l.pick("Pysäytetty", "Stopped"));
        } else if r.finish_by.or(r.deadline).is_some_and(|at| now >= at) {
            r.freeze(Partial, l.pick("Määräaika saavutettu", "Deadline reached"));
        } else {
            if r.graph.is_some()
                && matches!(
                    event,
                    Propose | Review { .. } | Question { .. } | Finding { .. }
                )
            {
                return Err("assessment required");
            }
            match event {
                Tick => return Ok(r),
                Pause if matches!(r.phase, Running | Reviewing | Waiting) => {
                    r.freeze(Paused, l.pick("Tauolla", "Paused"))
                }
                Resume if r.phase == Paused => r.freeze(Running, ""),
                Extend { deadline }
                    if deadline > now
                        && r.phase != Finalizing
                        && r.deadline.is_some_and(|d| deadline > d) =>
                {
                    r.deadline = Some(deadline)
                }
                Finish { within_s } => {
                    let at = now.checked_add(within_s).ok_or("time overflow")?;
                    r.finish_by = Some(r.finish_by.or(r.deadline).map_or(at, |d| at.min(d)));
                    r.freeze(
                        if within_s == 0 { Partial } else { Finalizing },
                        l.pick("Käyttäjän viimeistelypyyntö", "The user asked to finish"),
                    );
                }
                Steer { text, retain } if r.phase != Finalizing && !text.trim().is_empty() => {
                    r.goal_rev += 1;
                    r.graph = None;
                    r.objective = text;
                    r.facts.retain(|id, v| {
                        if retain.contains(id) {
                            true
                        } else {
                            r.archived.push(v.clone());
                            false
                        }
                    });
                    r.questions = BTreeSet::from(["root".into()]);
                    r.freeze(
                        if r.phase == Paused { Paused } else { Running },
                        l.pick("Uusi rajaus", "New scope"),
                    )
                }
                Question { id }
                    if r.accepts_work() && !id.is_empty() && !r.facts.contains_key(&id) =>
                {
                    r.questions.insert(id);
                }
                Finding { id, text, epoch }
                    if r.accepts_work() && epoch == r.epoch && !text.trim().is_empty() =>
                {
                    if r.facts.get(&id) == Some(&text) {
                        r.freeze(Waiting, l.pick("Toistuva havainto", "Repeated finding"))
                    } else if r.questions.remove(&id) {
                        r.facts.insert(id, text);
                    } else {
                        return Err("unknown question");
                    }
                }
                Propose if r.accepts_work() => r.phase = Reviewing,
                Review { accepted } if r.phase == Reviewing => {
                    if accepted && r.questions.is_empty() && !r.facts.is_empty() {
                        r.freeze(Completed, l.pick("Arvioitu", "Assessed"))
                    } else {
                        r.freeze(Waiting, l.pick("Näyttö ei riitä", "Not enough evidence"))
                    }
                }
                _ => return Err("invalid transition"),
            }
        }
        r.rev += 1;
        r.render();
        Ok(r)
    }
}

pub trait Clock {
    fn seconds(&self) -> u64;
}
pub struct Replay<C> {
    pub clock: C,
    pub queue: VecDeque<String>,
}
impl<C: Clock> Replay<C> {
    pub fn next(&mut self, run: &Run) -> Result<Run, &'static str> {
        if !matches!(run.phase, Running | Reviewing) {
            return Err("inactive");
        }
        let raw = self.queue.pop_front().ok_or("empty")?;
        let event: Event = serde_json::from_str(&raw).map_err(|_| "invalid event")?;
        run.reduce(event, self.clock.seconds())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Fake(u64);
    impl Clock for Fake {
        fn seconds(&self) -> u64 {
            self.0
        }
    }
    #[test]
    fn an_unfinished_report_can_be_reopened_only_for_writing() {
        let r = Run::new("Tutkimus", Some(50)).reduce(Finish { within_s: 0 }, 10).unwrap();
        assert_eq!(r.phase, Partial);
        let w = r.reduce(Compose, 99).unwrap();
        assert_eq!((w.phase, w.finish_by, w.deadline, w.epoch), (Finalizing, None, None, r.epoch + 1));
        assert!(!w.accepts_work());
        assert!(w.reduce(finding("a"), 100).is_err() && w.reduce(Compose, 100).is_err());
        // The user can stop the writing and ask for it again.
        let s = w.reduce(Stop, 101).unwrap();
        assert_eq!(s.phase, Stopped);
        assert_eq!(s.reduce(Compose, 102).unwrap().phase, Finalizing);
        assert!(r.reduce(Resume, 99).is_err());
        let mut done = r.clone();
        done.phase = Completed;
        assert!(done.reduce(Compose, 99).is_err() && Run::new("x", None).reduce(Compose, 1).is_err());
    }
    fn finding(id: &str) -> Event {
        Finding {
            id: id.into(),
            text: format!("havainto {id}"),
            epoch: 1,
        }
    }
    #[test]
    fn long_run() {
        for seed in [11, 83] {
            let mut r = Run::new("Tutkimus", None);
            let mut q = Replay {
                clock: Fake(0),
                queue: VecDeque::new(),
            };
            q.queue
                .push_back(serde_json::to_string(&finding("root")).unwrap());
            for i in 0..(1030 + seed) {
                let id = i.to_string();
                for event in [Question { id: id.clone() }, finding(&id)] {
                    q.queue.push_back(serde_json::to_string(&event).unwrap())
                }
            }
            while !q.queue.is_empty() {
                q.clock.0 += 90;
                r = q.next(&r).unwrap();
                assert_eq!(r.phase, Running)
            }
            assert!(r.observed_at > 48 * 3600 && r.rev > 2048);
            println!("{} observations, {}s", r.facts.len(), r.observed_at);
            r = r
                .reduce(Propose, q.clock.0)
                .unwrap()
                .reduce(Review { accepted: true }, q.clock.0)
                .unwrap();
            assert_eq!(r.phase, Completed)
        }
    }
    #[test]
    fn malformed() {
        let r = Run::new("x", None);
        for raw in ["", "{}", "null", "{\"kind\":\"done\"}"] {
            let mut q = Replay {
                clock: Fake(0),
                queue: VecDeque::from([raw.into()]),
            };
            assert!(q.next(&r).is_err())
        }
        assert_eq!(
            r.reduce(Propose, 1)
                .unwrap()
                .reduce(Review { accepted: true }, 2)
                .unwrap()
                .phase,
            Waiting
        )
    }
    #[test]
    fn stalled() {
        let r = Run::new("x", None)
            .reduce(finding("root"), 1)
            .unwrap()
            .reduce(finding("root"), 2)
            .unwrap();
        assert!(!r.accepts_work() && !r.terminal());
        assert_eq!(r.facts.len(), 1)
    }
}
