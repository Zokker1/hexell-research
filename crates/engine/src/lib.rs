use hexel_core::{Event, Phase, Run};
use hexel_storage::Store;
use serde_json::json;
use std::path::Path;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
pub mod context;
pub mod eval;
#[cfg(feature = "fixture")]
pub mod fixture;
pub mod planner;
pub mod quality;
pub mod deep;
pub mod research;
pub use hexel_core::{say, Lang};
pub use hexel_reports::{picture::folder as picture_folder, Report};
pub struct Controller {
    db: Store,
    /// The saved responses of the latest request groups (run, goal version, identifier), the oldest first.
    inbox: std::collections::VecDeque<Vec<(String, u64, String)>>,
}
impl Controller {
    pub fn open(path: &Path) -> Result<Self> {
        Ok(Self {
            db: Store::open(path)?,
            inbox: Default::default(),
        })
    }
    pub fn events(&self, id: &str, after: i64) -> Result<Vec<(i64, serde_json::Value)>> {
        self.db.events(id, after, 100)
    }
    /// Latest journal sequence of a run (the newest report version).
    pub fn latest_seq(&self, id: &str) -> Result<i64> {
        Ok(self.db.snapshot(id)?.ok_or("missing")?.0)
    }
    pub fn list(&self) -> Result<Vec<String>> {
        self.db.list()
    }
    pub fn backup_run(&self, id: &str, secrets: &[&str]) -> Result<Vec<u8>> {
        self.db.export_run_archive(id, secrets)
    }
    pub fn restore_run(&mut self, zip_bytes: &[u8]) -> Result<String> {
        self.db
            .import_run_archive(zip_bytes, &hexel_storage::archive::ArchiveLimits::default())
    }
    /// A study that is running or being finished is not deleted: its background work is still writing to the database (D54).
    pub fn delete_run(&mut self, id: &str, confirmation: &str) -> Result<hexel_storage::archive::DeleteReceipt> {
        if matches!(self.get(id)?.phase, Phase::Running | Phase::Reviewing | Phase::Finalizing) {
            return Err("running".into());
        }
        self.db.delete_run_confirmed(id, confirmation)
    }
    pub fn create(&mut self, id: &str, objective: &str, deadline: Option<u64>) -> Result<Run> {
        self.create_in(Lang::Fi, id, objective, deadline)
    }
    pub fn create_in(&mut self, lang: Lang, id: &str, objective: &str, deadline: Option<u64>) -> Result<Run> {
        if id.is_empty() || objective.trim().is_empty() {
            return Err("empty objective".into());
        }
        let r = Run::new_in(lang, objective, deadline);
        self.db.commit(
            id,
            "create",
            0,
            &json!([objective, deadline]),
            &serde_json::to_value(&r)?,
        )?;
        self.get(id)
    }
    /// The language of the study for the parts that do not have the other settings available.
    pub fn lang(&self, id: &str) -> Lang {
        self.get(id).map(|r| r.lang).unwrap_or_default()
    }
    pub fn get(&self, id: &str) -> Result<Run> {
        Ok(serde_json::from_value(
            self.db.snapshot(id)?.ok_or("missing")?.1,
        )?)
    }
    pub fn apply(&mut self, id: &str, key: &str, event: Event, now: u64) -> Result<Run> {
        let (seq, state) = self.db.snapshot(id)?.ok_or("missing")?;
        let run: Run = serde_json::from_value(state)?;
        let req = serde_json::to_value(&event)?;
        if self.db.seen(id, key, &req)? {
            return Ok(run);
        }
        if matches!(event, Event::Tick)
            && (run.terminal() || run.finish_by.or(run.deadline).is_none_or(|d| now < d))
        {
            return Ok(run);
        }
        let r = run.reduce(event, now)?;
        self.db
            .commit(id, key, seq, &req, &serde_json::to_value(&r)?)?;
        Ok(r)
    }
    pub fn control_batch(
        &mut self,
        id: &str,
        mut batch: Vec<(String, Event)>,
        now: u64,
    ) -> Result<Run> {
        batch.sort_by_key(|(_, e)| match e {
            Event::Stop => 0,
            Event::Finish { .. } => 1,
            _ => 2,
        });
        for (key, event) in batch {
            let r = self.apply(id, &key, event, now)?;
            if r.terminal() {
                break;
            }
        }
        self.get(id)
    }
    /// Did the study end before the summary of the report was written although there is material.
    pub fn report_cut(&self, id: &str) -> Result<bool> {
        let run = self.get(id)?;
        if !matches!(run.phase, Phase::Partial | Phase::Stopped) || run.graph.is_none() || !self.terms(id).is_ok_and(|t| t.depth.is_some()) {
            return Ok(false);
        }
        let have = |kind: &str| -> Result<bool> { Ok(!self.db.kept(id, run.goal_rev, kind)?.is_empty()) };
        Ok(!have("summary")? && (have("note")? || have("thought")?))
    }
    /// Opens an unfinished report to be written. No new information is searched for, and the earlier versions are kept.
    pub fn complete_report(&mut self, id: &str, key: &str, now: u64) -> Result<Run> {
        if !self.db.seen(id, key, &serde_json::to_value(Event::Compose)?)? && !self.report_cut(id)? {
            return Err("nothing to write".into());
        }
        self.apply(id, key, Event::Compose, now)
    }
    /// The writing broke off. The run returns to an interim report that can be written to the end later.
    pub fn halt(&mut self, id: &str, key: &str, epoch: u64, reason: &str, now: u64) -> Result<()> {
        let (seq, value) = self.db.snapshot(id)?.ok_or("missing")?;
        let mut run: Run = serde_json::from_value(value)?;
        if run.epoch != epoch || run.phase != Phase::Finalizing {
            return Ok(());
        }
        run.phase = Phase::Partial;
        run.epoch += 1;
        run.rev += 1;
        run.observed_at = now.max(run.observed_at);
        run.reason = reason.into();
        self.db.commit(id, key, seq, &serde_json::json!({"halt":epoch}), &serde_json::to_value(run)?)?;
        Ok(())
    }
    pub fn restarts(&self, id: &str) -> Result<Vec<i64>> {
        self.db.restarts(id)
    }
    pub fn recover(&mut self, now: u64) -> Result<()> {
        self.db.recover_calls()?;
        for id in self.list()? {
            let r = self.apply(&id, &format!("clock-{now}"), Event::Tick, now)?;
            if matches!(r.phase, Phase::Running | Phase::Reviewing) {
                self.apply(&id, &format!("recovery-{}", r.epoch), Event::Pause, now)?;
            }
            // The deadline ends the finishing by itself. Without it the writer would no longer return after the application has been closed.
            if r.phase == Phase::Finalizing && r.finish_by.or(r.deadline).is_none() {
                let why = r.lang.pick("Kirjoittaminen keskeytyi, kun sovellus suljettiin. Kerätty tieto on tallessa.", "The writing was interrupted when the app was closed. The information collected is saved.");
                self.halt(&id, &format!("recovery-{}", r.epoch), r.epoch, why, now)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hexel_core::quality::*;
    use Event::*;
    fn criterion(id: &str, deps: &[&str]) -> Criterion {
        Criterion {
            id: id.into(),
            question: format!("Tarkista {id}"),
            test: "Lue tilasto".into(),
            expected: "Vuoden 2025 kävijät".into(),
            impact: "Kävijämäärä ratkaisee".into(),
            required: true,
            dependencies: deps.iter().map(|s| s.to_string()).collect(),
        }
    }
    fn examine(c: &mut Controller, id: &str, text: &str, answer: Support) -> Result<Run> {
        examine_in(c, "r", id, text, answer)
    }
    fn examine_in(c: &mut Controller, run: &str, id: &str, text: &str, answer: Support) -> Result<Run> {
        use sha2::{Digest, Sha256};
        let url = "https://test.example/".to_string();
        let version = format!("{:x}", Sha256::digest(text.as_bytes()));
        c.db.record_page(run,1,&json!({"url":url,"version":version,"mime":"text/plain","fragments":[{"paragraph":1,"text":text}]}))?;
        c.assess(
            run,
            id,
            Claim {
                text: if id == "root" {
                    "Vuonna 2025 kävijöitä oli 39 000"
                } else {
                    "Määrä ylittää 30 000"
                }
                .into(),
                kind: Kind::Fact,
            },
            Locator {
                url,
                version,
                paragraph: 1,
            },
            text,
            "test",
            |prompt| {
                assert_eq!(prompt["untrusted_excerpt"], text);
                assert!(prompt.get("checks").is_none());
                Ok(json!({"support":answer,"reason":"Vertailtu vuotta ja määrää"}))
            },
        )
    }
    #[test]
    fn running_study_is_deleted_only_after_it_stops() -> Result<()> {
        let (_d, mut c) = controller();
        assert_eq!(c.get("r")?.phase, Phase::Running);
        assert_eq!(c.delete_run("r", "r").unwrap_err().to_string(), "running");
        assert!(c.get("r").is_ok());
        c.apply("r", "tauko", Event::Pause, 1)?;
        assert!(c.delete_run("r", "väärä").is_err() && c.get("r").is_ok());
        c.delete_run("r", "r")?;
        assert!(c.get("r").is_err() && !c.list()?.contains(&"r".to_string()));
        Ok(())
    }
    #[test]
    fn premature() -> Result<()> {
        let (_d, mut c) = controller();
        assert!(c.plan("r", vec![criterion("root", &["root"])]).is_err());
        c.plan("r", vec![criterion("root", &[])])?;
        assert!(c.apply("r", "fake", Propose, 1).is_err());
        let run = c.conclude("r", 1)?;
        assert_eq!(run.phase, Phase::Running);
        assert!(run.reason.contains("Lue tilasto"));
        Ok(())
    }
    #[test]
    fn easy() -> Result<()> {
        let (d, mut c) = controller();
        c.plan("r", vec![criterion("root", &[])])?;
        examine(&mut c, "root", "2025 kävijät 39 000", Support::Direct)?;
        drop(c);
        let mut c = Controller::open(&d.path().join("test.db"))?;
        assert_eq!(c.conclude("r", 2)?.phase, Phase::Completed);
        Ok(())
    }
    #[test]
    fn conflict() -> Result<()> {
        let (_d, mut c) = controller();
        c.plan(
            "r",
            vec![criterion("root", &[]), criterion("raja", &["root"])],
        )?;
        for key in ["root", "raja"] {
            examine(&mut c, key, "2025 kävijät 39 000", Support::Direct)?;
        }
        assert_eq!(c.get("r")?.facts.len(), 2);
        examine(
            &mut c,
            "root",
            "Korjaus 2025 kävijät 24 000",
            Support::Contradiction,
        )?;
        let r = c.conclude("r", 2)?;
        assert_eq!(r.questions.len(), 2);
        assert!(r.facts.is_empty());
        assert_eq!(r.phase, Phase::Running);
        let s = r.graph.unwrap().statuses()?;
        assert_eq!(s["root"], Status::Disputed);
        assert_eq!(s["raja"], Status::Unknown);
        Ok(())
    }
    #[test]
    fn unsupported() -> Result<()> {
        let (_d, mut c) = controller();
        c.plan("r", vec![criterion("root", &[])])?;
        let text = "Vuonna 2023 kävijöitä oli 39 000";
        let r = examine(&mut c, "root", text, Support::None)?;
        let source = r.graph.unwrap().nodes["root"][0].checks[0].source.clone();
        assert!(c
            .assess(
                "r",
                "root",
                Claim {
                    text: "uusi".into(),
                    kind: Kind::Fact
                },
                source,
                "vaihdettu teksti",
                "test",
                |_| panic!()
            )
            .is_err());
        assert_eq!(c.conclude("r", 1)?.phase, Phase::Running);
        Ok(())
    }
    use crate::context::{Session, Window};
    use hexel_storage::memory::Observation;
    fn note(key: &str, text: &str, required: bool) -> Observation {
        Observation {
            locator: key.into(),
            body: text.into(),
            summary: String::new(),
            required,
        }
    }
    #[test]
    fn compaction() -> Result<()> {
        let (d, mut c) = controller();
        let mut session = Session::default();
        let window = Window {
            capacity: 400,
            reserved: 80,
            profile: "local",
            permitted: true,
        };
        let base = note("a", "Lähtöarvo 42", false);
        session.checkpoint(&mut c, "r", 1, &base, &["local"])?;
        for i in 0..50 {
            let query = format!("Lähtöarvo selvitettävä vuoden {i} osalta");
            let packet = session.prepare(&c, "r", &window, &query)?;
            assert!(packet.to_string().len() <= 320);
            assert_eq!(packet["untrusted"][0]["text"], base.body);
        }
        assert!(session.generation > 5);
        session.checkpoint(&mut c, "r", 1, &note("b", "Vähennä 3", true), &["local"])?;
        drop(c);
        let c = Controller::open(&d.path().join("test.db"))?;
        let packet = session.prepare(&c, "r", &window, "Lähtöarvo")?;
        let numbers: Vec<i64> = packet["untrusted"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| {
                p["text"]
                    .as_str()
                    .unwrap()
                    .split_whitespace()
                    .last()
                    .unwrap()
                    .parse()
                    .unwrap()
            })
            .collect();
        assert_eq!(numbers[1] - numbers[0], 39);
        let mut c = c;
        let mut large = note("long", &"tieto ".repeat(200), true);
        large.summary = "Tiivis".into();
        session.checkpoint(&mut c, "r", 1, &large, &["local"])?;
        let short = session.prepare(&c, "r", &window, "tieto")?;
        assert_eq!(short["untrusted"][1]["detail"], "summary");
        assert_eq!(short["untrusted"][1]["text"], "Tiivis");
        println!("{} sessions, restored 42 - 3 = 39", session.generation);
        Ok(())
    }
    #[test]
    fn disk() -> Result<()> {
        let (d, mut c) = controller();
        let db = rusqlite::Connection::open(d.path().join("test.db"))?;
        db.execute_batch("CREATE TRIGGER fail_write BEFORE INSERT ON memories BEGIN SELECT RAISE(ABORT,'disk full'); END;")?;
        let session = Session::default();
        let original = note("p", "Ainoa kopio", true);
        let err = session
            .checkpoint(&mut c, "r", 1, &original, &["test"])
            .unwrap_err();
        assert!(err.to_string().contains("levytila"));
        db.execute_batch("DROP TRIGGER fail_write")?;
        session.checkpoint(&mut c, "r", 1, &original, &["test"])?;
        let text: String = db.query_row("SELECT body FROM memories", [], |row| row.get(0))?;
        assert_eq!(text, "Ainoa kopio");
        Ok(())
    }
    #[test]
    fn switch() -> Result<()> {
        let (_d, mut c) = controller();
        c.create("other", "muu", None)?;
        let mut s = Session::default();
        s.checkpoint(&mut c, "other", 1, &note("a", "luku 999", false), &["b"])?;
        let item = s.checkpoint(&mut c, "r", 1, &note("a", "luku 123", false), &["a", "b"])?;
        s.checkpoint(&mut c, "r", 1, &note("b", "luku 456", false), &["a"])?;
        let mut w = Window {
            capacity: 1000,
            reserved: 80,
            profile: "a",
            permitted: true,
        };
        assert!(s.prepare(&c, "r", &w, "luku")?.to_string().contains("456"));
        w.profile = "b";
        let packet = s.prepare(&c, "r", &w, "luku")?;
        assert_eq!(packet["goal"], "Kysymys");
        assert_eq!(packet["untrusted"].as_array().unwrap().len(), 1);
        assert_eq!(packet["untrusted"][0]["text"], "luku 123");
        assert!(packet.get("earlier_tasks").is_none());
        c.db.revoke("r", item, "b")?;
        assert!(s
            .prepare(&c, "r", &w, "luku")?
            .get("earlier_tasks")
            .is_none());
        assert_eq!(s.prepare(&c, "r", &w, "luku")?["untrusted"], json!([]));
        w.permitted = false;
        assert!(s.prepare(&c, "r", &w, "luku").is_err());
        Ok(())
    }
    #[test]
    fn revision() -> Result<()> {
        let (_dir, mut c) = controller();
        c.plan("r", vec![criterion("root", &[]), criterion("raja", &[])])?;
        examine(&mut c, "root", "2025 kävijät 39 000", Support::Direct)?;
        examine(&mut c, "raja", "2025 kävijät 39 000", Support::Direct)?;
        let before = c.report_at("r", 4)?;
        examine(
            &mut c,
            "root",
            "Korjaus 2025 kävijät 24 000",
            Support::Contradiction,
        )?;
        let after = c.report_at("r", 5)?;
        assert_eq!(before.sections["raja"], after.sections["raja"]);
        assert_eq!(after.changes(&before), ["root".to_string()].into());
        assert!(after.markdown().contains("Vastanäyttö"));
        Ok(())
    }
    #[test]
    fn parallel() {
        #[derive(Clone)]
        struct Pair(std::sync::Arc<std::sync::Barrier>);
        impl research::Services for Pair {
            fn ready(&self) -> bool {
                true
            }
            fn model(
                &mut self,
                _: &str,
                role: &str,
                prompt: &serde_json::Value,
                _: &std::sync::atomic::AtomicBool,
            ) -> Result<(String, i64)> {
                self.0.wait();
                assert_eq!(role, "director");
                assert_eq!(prompt["criterion"]["question"], prompt["context"]["task"]);
                Ok((json!({"query":prompt["criterion"]["id"]}).to_string(), 9))
            }
            fn search(&mut self, _: &str) -> hexel_policy::Result<(u16, serde_json::Value)> {
                unreachable!()
            }
            fn read(
                &mut self,
                _: hexel_policy::WebUrl,
            ) -> hexel_policy::Result<(hexel_policy::WebUrl, String, Vec<u8>)> {
                unreachable!()
            }
        }
        let (_d, mut c) = controller();
        let pair = Pair(std::sync::Arc::new(std::sync::Barrier::new(2)));
        let t = research::Terms {
            profile: Default::default(),
            roles: ["director", "researcher", "reviewer", "writer"]
                .map(|v| (v.to_string(), "fixture".into()))
                .into(),
            context: 8000,
            micro_per_token: 1,
            micro_per_search: 0,
            engine: Default::default(),
            limit: Some(16000),
            consent: true,
            depth: None,
            specs: Default::default(),
            work: Default::default(),
            links: vec![],
            only_links: false, science: false, registries: false, sources: None, inquiry: false, compute: false, lab: false, unsourced: false,
            formats: vec![],
            images: None,
            lang: Lang::Fi,
        };
        c.research_create("web-test", "test", &t, &pair).unwrap();
        let r = c
            .plan(
                "web-test",
                vec![criterion("alpha", &[]), criterion("beta", &[])],
            )
            .unwrap();
        let window = Window {
            profile: "test",
            capacity: 8000,
            reserved: 1000,
            permitted: true,
        };
        let batch = c
            .propose_batch(
                "web-test",
                &r,
                &t,
                &pair,
                &window,
                &["alpha".into(), "beta".into()],
                &Default::default(),
                &Default::default(),
            )
            .unwrap();
        assert_eq!(batch.len(), 2);
        for (k, res) in batch {
            assert_eq!(res.unwrap()["query"], k)
        }
        assert_eq!(c.costs("web-test").unwrap(), (2, 18, 0, 0));
        use std::sync::{Arc, Barrier, Mutex};
        let seen = Arc::new(Mutex::new(Vec::new()));
        let gate = Barrier::new(2);
        let out = planner::parallel(
            vec![("a".into(), "Alku"), ("b".into(), "Loppu")],
            |ctx, _| {
                seen.lock()
                    .unwrap()
                    .push((std::thread::current().id(), ctx));
                gate.wait();
                assert_eq!(seen.lock().unwrap().len(), 2);
                Ok(ctx.to_uppercase())
            },
            || true,
        );
        let ids = seen.lock().unwrap();
        assert_ne!(ids[0].0, ids[1].0);
        assert_eq!(out["a"].as_ref().unwrap(), "ALKU");
        assert_eq!(out["b"].as_ref().unwrap(), "LOPPU");
        println!("{ids:?}")
    }
    #[test]
    fn isolation() {
        use std::sync::atomic::{AtomicBool, Ordering};
        let started = AtomicBool::new(false);
        let gate = std::sync::Barrier::new(3);
        let out = planner::parallel(
            vec![
                ("ready".into(), 1),
                ("fail".into(), 2),
                ("blocked".into(), 3),
            ],
            |n, cancel| {
                gate.wait();
                match n {
                    1 => Ok(39),
                    2 => Err("source failed".into()),
                    _ => {
                        started.store(true, Ordering::Release);
                        let start = std::time::Instant::now();
                        while !cancel.load(Ordering::Acquire) {
                            assert!(start.elapsed().as_secs() < 5);
                            std::thread::yield_now()
                        }
                        Err("cancelled".into())
                    }
                }
            },
            || !started.load(Ordering::Acquire),
        );
        assert_eq!(*out["ready"].as_ref().unwrap(), 39);
        assert_eq!(
            out["fail"].as_ref().unwrap_err().to_string(),
            "source failed"
        );
        assert_eq!(
            out["blocked"].as_ref().unwrap_err().to_string(),
            "cancelled"
        );
    }
    #[test]
    fn dag() -> Result<()> {
        let (_dir, mut c) = controller();
        assert!(c
            .plan("r", vec![criterion("a", &["b"]), criterion("b", &["a"])])
            .is_err());
        let mut optional = criterion("other", &[]);
        optional.required = false;
        let mut r = c.plan(
            "r",
            vec![criterion("root", &[]), criterion("b", &["root"]), optional],
        )?;
        r.questions.insert("other".into());
        let mut q = planner::Queue::default();
        assert!(q.ready(&r, 0)?.is_empty());
        assert_eq!(q.ready(&r, 3)?, ["root"]);
        r = examine(&mut c, "root", "2025 kävijät 39 000", Support::Direct)?;
        assert_eq!(q.ready(&r, 3)?, ["b"]);
        Ok(())
    }
    #[test]
    fn fairness() -> Result<()> {
        let (_dir, mut c) = controller();
        let r = c.plan(
            "r",
            vec![
                criterion("a", &[]),
                criterion("b", &[]),
                criterion("c", &[]),
            ],
        )?;
        let mut q = planner::Queue::default();
        let mut order = vec![];
        for _ in 0..3 {
            order.extend(q.ready(&r, 2)?)
        }
        assert_eq!(order, ["a", "b", "c", "a", "b", "c"]);
        Ok(())
    }
    fn controller() -> (tempfile::TempDir, Controller) {
        let dir = tempfile::tempdir().unwrap();
        let mut c = Controller::open(&dir.path().join("test.db")).unwrap();
        c.create("r", "Kysymys", None).unwrap();
        (dir, c)
    }
    fn fact() -> Event {
        Finding {
            id: "root".into(),
            epoch: 1,
            text: "Havainto".into(),
        }
    }
    #[test]
    fn persisted_review() -> Result<()> {
        let (dir, mut c) = controller();
        c.apply("r", "1", fact(), 1)?;
        c.apply("r", "2", Propose, 2)?;
        drop(c);
        let mut c = Controller::open(&dir.path().join("test.db"))?;
        assert_eq!(c.get("r")?.phase, Phase::Reviewing);
        assert_eq!(
            c.apply("r", "3", Review { accepted: true }, 3)?.phase,
            Phase::Completed
        );
        Ok(())
    }
    #[test]
    fn deadline() -> Result<()> {
        let (dir, mut c) = controller();
        let (tx, rx) = std::sync::mpsc::channel::<()>();
        let job = std::thread::spawn(move || rx.recv());
        c.apply("r", "1", fact(), 1)?;
        c.apply("r", "2", Finish { within_s: 300 }, 20)?;
        drop(c);
        let mut c = Controller::open(&dir.path().join("test.db"))?;
        c.recover(319)?;
        assert_eq!(c.get("r")?.phase, Phase::Finalizing);
        c.recover(320)?;
        let r = c.get("r")?;
        assert_eq!(r.phase, Phase::Partial);
        assert!(r.report.contains("Havainto"));
        assert!(!job.is_finished());
        tx.send(())?;
        job.join().unwrap()?;
        Ok(())
    }
    #[test]
    fn cancel() -> Result<()> {
        let (_dir, mut c) = controller();
        let r = c.apply("r", "stop", Stop, 1)?;
        assert!(!r.accepts_work());
        assert!(c.apply("r", "late", fact(), 2).is_err());
        assert_eq!(c.get("r")?, r);
        Ok(())
    }
    #[test]
    fn steer() -> Result<()> {
        let (_dir, mut c) = controller();
        c.apply("r", "1", fact(), 1)?;
        c.apply("r", "2", Question { id: "a".into() }, 2)?;
        c.apply(
            "r",
            "3",
            Finding {
                id: "a".into(),
                epoch: 1,
                text: "Yhteinen".into(),
            },
            3,
        )?;
        let r = c.apply(
            "r",
            "4",
            Steer {
                text: "Suomi".into(),
                retain: ["a".to_string()].into(),
            },
            4,
        )?;
        assert!(r.report.contains("Yhteinen") && !r.report.contains("Havainto"));
        assert_eq!(r.archived.len(), 1);
        assert!(c.apply("r", "5", fact(), 5).is_err());
        Ok(())
    }
    #[test]
    fn pause() -> Result<()> {
        let (dir, mut c) = controller();
        c.create("d", "Aika", Some(60))?;
        c.control_batch(
            "d",
            vec![
                ("pause".into(), Pause),
                ("extend".into(), Extend { deadline: 120 }),
            ],
            1,
        )?;
        drop(c);
        let mut c = Controller::open(&dir.path().join("test.db"))?;
        let r = c.get("d")?;
        assert_eq!(r.phase, Phase::Paused);
        assert_eq!(r.deadline, Some(120));
        assert!(c.apply("d", "resume", Resume, 61)?.accepts_work());
        Ok(())
    }
    #[test]
    fn priority() -> Result<()> {
        let (_dir, mut c) = controller();
        c.create("d", "a", Some(30))?;
        c.apply("d", "a", Pause, 1)?;
        assert_eq!(c.apply("d", "t", Tick, 30)?.phase, Phase::Partial);
        c.apply("r", "a", Finish { within_s: 300 }, 1)?;
        assert_eq!(
            c.apply("r", "b", Finish { within_s: 20 }, 2)?.finish_by,
            Some(22)
        );
        let r = c.control_batch(
            "r",
            vec![
                ("finish".into(), Finish { within_s: 0 }),
                ("stop".into(), Stop),
            ],
            3,
        )?;
        assert_eq!(r.phase, Phase::Stopped);
        Ok(())
    }
    #[test]
    fn withdrawn_reopens_graph() -> Result<()> {
        let (_dir, mut c) = controller();
        c.create("sci", "Tiedejulkaisu", None)?;
        c.plan(
            "sci",
            vec![
                criterion("base", &[]),
                criterion("conclusion", &["base"]),
                criterion("other", &[]),
            ],
        )?;
        let url_base = "https://doi.org/10.1000/base";
        let url_other = "https://doi.org/10.1000/other";
        let page_base = hexel_tools::web::parse(
            &hexel_policy::WebUrl::parse(url_base).unwrap(),
            "text/plain",
            "Perustulos 42",
        )
        .unwrap();
        let page_other = hexel_tools::web::parse(
            &hexel_policy::WebUrl::parse(url_other).unwrap(),
            "text/plain",
            "Riippumaton tulos 7",
        )
        .unwrap();
        c.db.record_page("sci", 1, &page_base)?;
        c.db.record_page("sci", 1, &page_other)?;
        let ok_judge = |_| Ok(json!({"support":"Direct","reason":"suora tuki"}));
        c.assess(
            "sci",
            "base",
            hexel_core::quality::Claim {
                text: "42".into(),
                kind: hexel_core::quality::Kind::Fact,
            },
            hexel_core::quality::Locator {
                url: url_base.into(),
                version: page_base["version"].as_str().unwrap().into(),
                paragraph: 1,
            },
            "Perustulos 42",
            "reviewer",
            ok_judge,
        )?;
        c.assess(
            "sci",
            "conclusion",
            hexel_core::quality::Claim {
                text: "Johtopäätös".into(),
                kind: hexel_core::quality::Kind::Conclusion,
            },
            hexel_core::quality::Locator {
                url: url_other.into(),
                version: page_other["version"].as_str().unwrap().into(),
                paragraph: 1,
            },
            "Riippumaton tulos 7",
            "reviewer",
            ok_judge,
        )?;
        c.assess(
            "sci",
            "other",
            hexel_core::quality::Claim {
                text: "7".into(),
                kind: hexel_core::quality::Kind::Fact,
            },
            hexel_core::quality::Locator {
                url: url_other.into(),
                version: page_other["version"].as_str().unwrap().into(),
                paragraph: 1,
            },
            "Riippumaton tulos 7",
            "reviewer",
            ok_judge,
        )?;
        assert!(c.get("sci")?.questions.is_empty());

        let mut unknown_pub = hexel_tools::science::Publication::new(
            hexel_tools::science::Connector::OpenAlex,
            "W1".into(),
            Some("10.1000/base".into()),
            "Base".into(),
        );
        // Unknown status must NOT falsely clear or touch anything.
        let r_unk = c.invalidate_publication("sci", &unknown_pub)?;
        assert!(r_unk.questions.is_empty());

        unknown_pub.record_update(hexel_tools::science::UpdateRecord {
            kind: hexel_tools::science::UpdateKind::Retraction,
            notice_doi: Some("10.1000/notice".into()),
            notice_id: Some("rw-1".into()),
            note: "Retraction Watch".into(),
            date: Some("2025-01-15".into()),
            source: hexel_tools::science::Connector::Crossref,
        });
        let r_reopened = c.invalidate_publication("sci", &unknown_pub)?;
        // Both base (disputed) and dependent conclusion (unknown) reopen; unrelated 'other' stays supported.
        assert!(r_reopened.questions.contains("base"));
        assert!(r_reopened.questions.contains("conclusion"));
        assert!(!r_reopened.questions.contains("other"));
        assert!(r_reopened.facts.contains_key("other"));
        Ok(())
    }
    #[test]
    fn paired() -> Result<()> {
        let raw = include_str!("../../../benchmarks/cases.json");
        let cases = eval::load_cases(raw)?;
        let rev = cases.iter().find(|c| c.input.case_id == "revision").unwrap();
        let prompt = eval::model_prompt(&rev.input);
        let secret_refs: Vec<&str> = rev.secret_rubric.iter().map(String::as_str).collect();
        eval::assert_no_leak(&prompt, &secret_refs)?;

        // Fork the exact same saved SQLite state into two runs via backup/restore.
        let (_dir, mut c) = controller();
        c.create("pair-base", &rev.input.initial_prompt, None)?;
        c.apply(
            "pair-base",
            "f1",
            Finding {
                id: "root".into(),
                text: "42000".into(),
                epoch: 1,
            },
            1,
        )?;
        let snap_zip = c.backup_run("pair-base", &[])?;
        let (_d2, mut branch_stop) = controller();
        let (_d3, mut branch_cont) = controller();
        branch_stop.restore_run(&snap_zip)?;
        branch_cont.restore_run(&snap_zip)?;

        let r_stop = branch_stop.apply("pair-base", "fin", Finish { within_s: 0 }, 2)?;
        assert_eq!(r_stop.phase, Phase::Partial);

        branch_cont.apply(
            "pair-base",
            "q2",
            Question {
                id: "correction".into(),
            },
            2,
        )?;
        let r_cont = branch_cont.apply(
            "pair-base",
            "f2",
            Finding {
                id: "correction".into(),
                text: "39000".into(),
                epoch: 1,
            },
            10,
        )?;
        assert_eq!(r_cont.facts["correction"], "39000");

        let cmp = eval::compare_paired(
            &eval::CandidateRun {
                system_name: "stop".into(),
                case_id: "revision".into(),
                answer: "42000".into(),
                succeeded: true,
                early_finished: true,
                degraded: false,
                deadline_overrun: false,
                unknown_requests: 0,
                elapsed_s: 2,
                cost_micro: 100,
                matched_rubric: 0,
                applicable_rubric: 3,
                verified_citations: 1,
                supporting_citations: 0,
                prior_valid_items: 0,
                retained_valid_items: 0,
            },
            &eval::CandidateRun {
                system_name: "continue".into(),
                case_id: "revision".into(),
                answer: "39000".into(),
                succeeded: true,
                early_finished: false,
                degraded: false,
                deadline_overrun: false,
                unknown_requests: 0,
                elapsed_s: 10,
                cost_micro: 250,
                matched_rubric: 3,
                applicable_rubric: 3,
                verified_citations: 2,
                supporting_citations: 2,
                prior_valid_items: 0,
                retained_valid_items: 0,
            },
        );
        assert!(cmp.helpful_continuation);
        assert!(!cmp.harmful_continuation);
        assert_eq!(cmp.cost_delta_micro, 150);
        println!("PAIRED_OK helpful={} cost_delta={}", cmp.helpful_continuation, cmp.cost_delta_micro);
        Ok(())
    }
    #[test]
    fn duration() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("dur.db");
        let mut c = Controller::open(&path)?;
        c.create("dur", "Compare the suppliers.", Some(200_000))?;

        // Long simulated open run (> 24h, > 120 events, no hidden step cap).
        let mut now_s = 1000u64;
        for i in 0..130 {
            let q = format!("q{i}");
            c.apply("dur", &format!("add-{i}"), Question { id: q.clone() }, now_s)?;
            now_s += 700;
            c.apply(
                "dur",
                &format!("find-{i}"),
                Finding {
                    id: q,
                    text: format!("tulos {i}"),
                    epoch: 1,
                },
                now_s,
            )?;
        }
        assert!(now_s > 86_400);
        assert_eq!(c.get("dur")?.facts.len(), 130);

        // Simulated interruption/recovery puts active run cleanly into Paused.
        drop(c);
        let mut c = Controller::open(&path)?;
        assert!(c.restarts("dur")?.is_empty());
        c.recover(now_s + 1)?;
        assert_eq!(c.get("dur")?.phase, Phase::Paused);
        assert_eq!(c.restarts("dur")?, vec![c.latest_seq("dur")?]);
        let resumed = c.apply("dur", "res", Resume, now_s + 2)?;
        assert!(resumed.accepts_work());
        let old_epoch = resumed.epoch;

        // Mid-run steering bumps goal_rev and epoch; stale finding from old epoch MUST be rejected!
        let steered = c.apply(
            "dur",
            "steer",
            Steer {
                text: "Rajaa sitten vain Suomeen.".into(),
                retain: Default::default(),
            },
            now_s + 3,
        )?;
        assert_eq!(steered.goal_rev, 2);
        assert!(steered.epoch > old_epoch);
        assert!(c
            .apply(
                "dur",
                "stale",
                Finding {
                    id: "root".into(),
                    text: "vanha".into(),
                    epoch: old_epoch,
                },
                now_s + 4,
            )
            .is_err());

        // Deadline overrun yields Partial while retaining saved state.
        let ended = c.apply("dur", "tick-end", Tick, 200_000)?;
        assert_eq!(ended.phase, Phase::Partial);
        println!("DURATION_OK facts=130 elapsed={now_s}s recovery+steer+deadline");
        Ok(())
    }
    #[test]
    fn negative() {
        // 1. Zero successful runs edge case: zero denominators render as "ei sovellu" (not applicable), never NaN!
        let empty = eval::summarize_metrics(&[], &[]);
        assert_eq!(empty["total_runs"], 0);
        assert_eq!(empty["coverage"], "ei sovellu");
        assert_eq!(empty["citation_precision"], "ei sovellu");
        assert_eq!(empty["retention"], "ei sovellu");

        // 2. Include degraded, early-finished, and failed runs in metrics (never filter them out!).
        let good = eval::CandidateRun {
            system_name: "A".into(),
            case_id: "c1".into(),
            answer: "ok".into(),
            succeeded: true,
            early_finished: true,
            degraded: false,
            deadline_overrun: false,
            unknown_requests: 0,
            elapsed_s: 5,
            cost_micro: 100,
            matched_rubric: 2,
            applicable_rubric: 2,
            verified_citations: 1,
            supporting_citations: 1,
            prior_valid_items: 2,
            retained_valid_items: 2,
        };
        let degraded = eval::CandidateRun {
            system_name: "B".into(),
            case_id: "c1".into(),
            answer: "bad".into(),
            succeeded: true,
            early_finished: false,
            degraded: true,
            deadline_overrun: true,
            unknown_requests: 1,
            elapsed_s: 30,
            cost_micro: 500,
            matched_rubric: 0,
            applicable_rubric: 2,
            verified_citations: 2,
            supporting_citations: 0,
            prior_valid_items: 2,
            retained_valid_items: 0,
        };
        let failed = eval::CandidateRun {
            system_name: "C".into(),
            case_id: "c1".into(),
            answer: "".into(),
            succeeded: false,
            early_finished: false,
            degraded: false,
            deadline_overrun: false,
            unknown_requests: 2,
            elapsed_s: 12,
            cost_micro: 50,
            matched_rubric: 0,
            applicable_rubric: 2,
            verified_citations: 0,
            supporting_citations: 0,
            prior_valid_items: 0,
            retained_valid_items: 0,
        };
        let pair = eval::compare_paired(&good, &degraded);
        assert!(pair.harmful_continuation);
        let summary = eval::summarize_metrics(&[good, degraded, failed], &[pair]);
        assert_eq!(summary["total_runs"], 3);
        assert_eq!(summary["failed_runs"], 1);
        assert_eq!(summary["degraded_runs"], 1);
        assert_eq!(summary["early_finished_runs"], 1);
        assert_eq!(summary["deadline_overruns"], 1);
        assert_eq!(summary["unknown_requests"], 3);
        assert_eq!(summary["harmful_continuations"], 1);
        assert_eq!(summary["harmful_rate"], 1.0);
        println!("NEGATIVE_OK {summary}");
    }
    #[test]
    fn blind() -> Result<()> {
        let raw = include_str!("../../../benchmarks/cases.json");
        let cases = eval::load_cases(raw)?;

        // 1. `steer` initial question MUST end at the first period!
        let steer = cases.iter().find(|c| c.input.case_id == "steer").unwrap();
        assert_eq!(steer.input.initial_prompt, "Compare the suppliers.");
        assert_eq!(
            steer.input.deferred_steer.as_deref(),
            Some("Then limit it to Finland only.")
        );

        // 2. Rubric tokens, comparison order, and sibling runs MUST NOT appear in model prompt.
        for case in &cases {
            let prompt = eval::model_prompt(&case.input);
            let refs: Vec<&str> = case.secret_rubric.iter().map(String::as_str).collect();
            eval::assert_no_leak(&prompt, &refs)?;
        }
        assert!(eval::assert_no_leak(&json!({"rubric": ["secret"]}), &[]).is_err());
        assert!(eval::assert_no_leak(&json!({"text": "2500 g"}), &["2500 g"]).is_err());

        // 3. Blind packet hides system names and randomizes order deterministically by seed.
        let mk = |name: &str, ans: &str| eval::CandidateRun {
            system_name: name.into(),
            case_id: "revision".into(),
            answer: ans.into(),
            succeeded: true,
            early_finished: false,
            degraded: false,
            deadline_overrun: false,
            unknown_requests: 0,
            elapsed_s: 1,
            cost_micro: 10,
            matched_rubric: 1,
            applicable_rubric: 1,
            verified_citations: 1,
            supporting_citations: 1,
            prior_valid_items: 1,
            retained_valid_items: 1,
        };
        let runs = vec![
            mk("DirectModelA", "ans-a"),
            mk("ToolChainB", "ans-b"),
            mk("HexelEngineC", "ans-c"),
            mk("IndependentCheckD", "ans-d"),
        ];
        let p1 = eval::build_blind_packet("revision", 101, runs.clone());
        let p2 = eval::build_blind_packet("revision", 202, runs);
        let pub_text = p1.public_view().to_string();
        for real_name in ["DirectModelA", "ToolChainB", "HexelEngineC", "IndependentCheckD"] {
            assert!(!pub_text.contains(real_name));
        }
        assert_ne!(
            p1.entries.iter().map(|e| &e.answer).collect::<Vec<_>>(),
            p2.entries.iter().map(|e| &e.answer).collect::<Vec<_>>()
        );
        println!("BLIND_OK masked+randomized+no_leak");
        Ok(())
    }

    /// Deep search: a supported question gets additional sources from the same search, a broken model response
    /// skips only one page, and a finished run contains the writer's summary with its list of sources.
    #[derive(Clone)]
    struct Deep {
        calls: std::sync::Arc<std::sync::Mutex<Vec<String>>>,
    }
    impl research::Services for Deep {
        fn ready(&self) -> bool {
            true
        }
        fn model(
            &mut self,
            _: &str,
            role: &str,
            prompt: &serde_json::Value,
            _: &std::sync::atomic::AtomicBool,
        ) -> Result<(String, i64)> {
            self.calls.lock().unwrap().push(role.into());
            let page = prompt["untrusted"][1]["text"].as_str().unwrap_or("");
            let v = match role {
                "director" if prompt.get("criterion").is_none() => {
                    json!({"criteria":[{"id":"k","question":"Montako kävijää 2025?","test":"Lue","impact":"Luku","expected":"Kävijät 2025","required":true,"dependencies":[]}]})
                }
                "director" => json!({"query":"kävijät 2025"}),
                "researcher" if page.contains("rikki") => json!({"claim":"Rikki","paragraph":99}),
                "researcher" => json!({"claim":page,"paragraph":2}),
                "reviewer" => json!({"support":"Direct","reason":"Täsmää"}),
                "writer" if prompt.get("evidence").is_some() => {
                    assert!(prompt["evidence"].as_array().unwrap().iter().any(|e| !e["findings"].as_array().unwrap().is_empty()));
                    json!({"markdown":"## Tiivistelmä\n\nKävijöitä oli 39 000 [1], mikä vahvistuu myös [2]. <script>x</script>"})
                }
                "writer" => json!({"order":["k"],"complete":true}),
                _ => unreachable!(),
            };
            Ok((v.to_string(), 50))
        }
        fn search(&mut self, _: &str) -> hexel_policy::Result<(u16, serde_json::Value)> {
            Ok((200, json!({"web":{"results":[
                {"url":"https://a.example/1","description":"a"},
                {"url":"https://b.example/2","description":"b"},
                {"url":"https://c.example/3","description":"c"}]}})))
        }
        fn read(
            &mut self,
            url: hexel_policy::WebUrl,
        ) -> hexel_policy::Result<(hexel_policy::WebUrl, String, Vec<u8>)> {
            let body = match url.as_str() {
                "https://a.example/1" => "Vuonna 2025 kävijöitä oli 39 000.",
                "https://b.example/2" => "rikki vastaus",
                _ => "Toinen tilasto: 39 000 kävijää vuonna 2025.",
            };
            Ok((url, "text/html".into(), format!("<article><p>Otsikko</p><p>{body}</p></article>").into_bytes()))
        }
    }
    fn deep_terms() -> research::Terms {
        research::Terms {
            profile: Default::default(),
            roles: ["director", "researcher", "reviewer", "writer"]
                .map(|v| (v.to_string(), "fixture".into()))
                .into(),
            context: 8000,
            micro_per_token: 1,
            micro_per_search: 0,
            engine: Default::default(),
            limit: Some(1_000_000),
            consent: true,
            depth: None,
            specs: Default::default(),
            work: Default::default(),
            links: vec![],
            only_links: false, science: false, registries: false, sources: None, inquiry: false, compute: false, lab: false, unsourced: false,
            formats: vec![],
            images: None,
            lang: Lang::Fi,
        }
    }
    #[test]
    fn deep_research_and_synthesis() -> Result<()> {
        let (_d, mut c) = controller();
        let mut s = Deep { calls: Default::default() };
        c.research_create("web-deep", "Kävijät 2025", &deep_terms(), &s)?;
        let r = c.investigate("web-deep", 1, &mut s, || 1)?;
        assert_eq!(r.phase, Phase::Completed);
        let g = r.graph.as_ref().unwrap();
        // a.example supported the claim, b.example was skipped (a broken paragraph), c.example as an additional source.
        assert_eq!(g.notes["k"].len(), 1);
        assert_eq!(g.notes["k"][0].checks[0].source.url, "https://c.example/3");
        let text = g.synthesis.as_ref().unwrap();
        assert!(text.contains("## Lähdeluettelo"), "{text}");
        assert!(text.contains("1. <https://a.example/1>"));
        assert!(text.contains("2. <https://c.example/3>"));
        assert!(!text.contains("<script>"));
        let md = c.report_at("web-deep", c.latest_seq("web-deep")?)?.markdown();
        assert!(md.starts_with("# Kävijät 2025\n\nTutkimusraportti"));
        assert!(md.contains("## Yhteenveto ja päätelmät"));
        assert!(md.contains("**Lisälähteet**"));
        assert_eq!(s.calls.lock().unwrap().iter().filter(|r| *r == "writer").count(), 2);
        Ok(())
    }
    #[test]
    fn finish_writes_synthesis_only() -> Result<()> {
        let (_d, mut c) = controller();
        let s = Deep { calls: Default::default() };
        c.research_create("web-fin", "Kävijät 2025", &deep_terms(), &s)?;
        c.plan("web-fin", vec![criterion("k", &[]), criterion("auki", &[])])?;
        examine_in(&mut c, "web-fin", "k", "2025 kävijät 39 000", Support::Direct)?;
        let r = c.apply("web-fin", "fin", Finish { within_s: 300 }, 10)?;
        assert_eq!(r.phase, Phase::Finalizing);
        // In finishing only the writer may reserve costs.
        assert!(c.db.reserve("web-fin", "x", r.epoch as i64, Some(1), false, "researcher").is_err());
        let done = c.synthesize("web-fin", r.epoch, &mut s.clone(), 11)?;
        assert_eq!(done.phase, Phase::Partial);
        assert!(done.graph.as_ref().unwrap().synthesis.is_some());
        assert!(c.synthesize("web-fin", r.epoch, &mut s.clone(), 12).is_err());
        let md = c.report_at("web-fin", c.latest_seq("web-fin")?)?.markdown();
        assert!(md.contains("Väliraportti") && md.contains("## Yhteenveto ja päätelmät"));
        Ok(())
    }

    /// Verifies the deep research improvements of D19: extracting several findings from one page,
    /// several search angles (`queries`), following a link to a primary source (but a made-up
    /// link is refused), the checker's surrounding context and a raw Markdown synthesis
    /// with enriched evidence material (`excerpt`, `source_title`, `published`).
    #[derive(Clone)]
    struct MultiHop {
        searches: std::sync::Arc<std::sync::Mutex<Vec<String>>>,
        reads: std::sync::Arc<std::sync::Mutex<Vec<String>>>,
        reviewer_saw_ctx: std::sync::Arc<std::sync::atomic::AtomicBool>,
        writer_saw_rich: std::sync::Arc<std::sync::atomic::AtomicBool>,
    }
    impl research::Services for MultiHop {
        fn ready(&self) -> bool {
            true
        }
        fn model(
            &mut self,
            _: &str,
            role: &str,
            prompt: &serde_json::Value,
            _: &std::sync::atomic::AtomicBool,
        ) -> Result<(String, i64)> {
            let v = match role {
                "director" if prompt.get("criterion").is_none() => {
                    json!({"criteria":[{"id":"grid","question":"Miten Suomen sähkön hinta vaihteli 2025?","test":"Lue tilastot","impact":"Hintavaihtelu","expected":"Hintataso ja syyt 2025","required":true,"dependencies":[]}]})
                }
                "director" => {
                    json!({"queries":["sähkön hinta 2025 Suomi","Finland electricity price 2025 report"]})
                }
                "researcher" => {
                    let title = prompt["source_title"].as_str().unwrap_or("");
                    if title.to_lowercase().contains("blogi") {
                        json!({
                            "findings": [
                                {"claim": "Vuoden 2025 keskihinta oli 4,8 snt/kWh.", "paragraph": 2},
                                {"claim": "Talvikuukausina hinta vaihteli tuulivoiman mukaan.", "paragraph": 3}
                            ],
                            "promising_links": [
                                "https://stat.fi/electricity-2025",
                                "https://evil.invalid/hallucinated"
                            ]
                        })
                    } else {
                        json!({
                            "findings": [
                                {"claim": "Tilasto vahvistaa: vuoden 2025 keskihinta oli 4,8 snt/kWh ja huippu tammikuussa.", "paragraph": 2}
                            ]
                        })
                    }
                }
                "reviewer" => {
                    if prompt["untrusted_context"]["source_title"].is_string()
                        && prompt["untrusted_context"]["source_published"].is_string()
                        && prompt["untrusted_context"]["prev_paragraph"].is_string()
                    {
                        self.reviewer_saw_ctx.store(true, std::sync::atomic::Ordering::Release);
                    }
                    json!({"support":"Direct","reason":"Luku ja ajanjakso täsmäävät kontekstin kanssa"})
                }
                "writer" => json!({"order":["grid"],"complete":true}),
                _ => unreachable!(),
            };
            Ok((v.to_string(), 80))
        }
        fn model_text(
            &mut self,
            _: &str,
            role: &str,
            prompt: &serde_json::Value,
            _: &std::sync::atomic::AtomicBool,
        ) -> Result<(String, i64)> {
            assert_eq!(role, "writer_markdown");
            let findings = &prompt["evidence"][0]["findings"];
            if findings.as_array().is_some_and(|arr| {
                arr.iter().any(|f| {
                    f["excerpt"].is_string()
                        && f["source_title"].is_string()
                        && f["published"].is_string()
                })
            }) {
                self.writer_saw_rich.store(true, std::sync::atomic::Ordering::Release);
            }
            Ok((
                "## Tiivistelmä\n\nSähkön keskihinta vuonna 2025 oli 4,8 snt/kWh [1][2].\n\n## Lähteiden vertailu\n\n| Lähde | Havainto |\n|---|---|\n| Blogi [1] | Keskihinta ja tuulivoimavaikutus |\n| Tilasto [2] | Huippu tammikuussa |\n".into(),
                120,
            ))
        }
        fn search(&mut self, q: &str) -> hexel_policy::Result<(u16, serde_json::Value)> {
            self.searches.lock().unwrap().push(q.to_string());
            Ok((
                200,
                json!({"web":{"results":[
                    {"url":"https://blog.example/2025","title":"Energiablogi 2025","description":"sähkön hinta"},
                    {"url":"https://spam.example/seo","title":"Random","description":"unrelated"}
                ]}}),
            ))
        }
        fn read(
            &mut self,
            url: hexel_policy::WebUrl,
        ) -> hexel_policy::Result<(hexel_policy::WebUrl, String, Vec<u8>)> {
            self.reads.lock().unwrap().push(url.as_str().to_string());
            let html = match url.as_str() {
                "https://blog.example/2025" => r#"<html><head><title>Energiablogi 2025</title><meta property="article:published_time" content="2026-01-10"></head><body><nav><p>Navigaatiota ei lueta</p></nav><article><p>Johdanto sähkön hintaan</p><p>Vuoden 2025 keskihinta oli 4,8 snt/kWh.</p><p>Talvikuukausina hinta vaihteli tuulivoiman mukaan.</p><a href="https://stat.fi/electricity-2025">Tilastolähde</a></article></body></html>"#,
                "https://stat.fi/electricity-2025" => r#"<html><head><title>Sähkötilasto 2025</title><meta name="date" content="2026-01-15"></head><body><article><p>Virallinen vuosikatsaus</p><p>Tilasto vahvistaa: vuoden 2025 keskihinta oli 4,8 snt/kWh ja huippu tammikuussa.</p></article></body></html>"#,
                _ => r#"<html><head><title>Muu sivu</title></head><body><article><p>Ei olennaista.</p></article></body></html>"#,
            };
            Ok((url, "text/html".into(), html.as_bytes().to_vec()))
        }
    }
    #[test]
    fn multihop_multiclaim_and_rich_markdown_synthesis() -> Result<()> {
        let (_d, mut c) = controller();
        let mut s = MultiHop {
            searches: Default::default(),
            reads: Default::default(),
            reviewer_saw_ctx: Default::default(),
            writer_saw_rich: Default::default(),
        };
        c.research_create("web-d19", "Suomen sähkön hinta 2025", &deep_terms(), &s)?;
        let r = c.investigate("web-d19", 1, &mut s, || 1)?;
        assert_eq!(r.phase, Phase::Completed);
        // 1. The searches in both languages were run in the same round.
        assert_eq!(s.searches.lock().unwrap().len(), 2);
        // 2. The primary source was followed, the made-up link was blocked, the same page was read only once.
        let reads = s.reads.lock().unwrap().clone();
        assert!(reads.contains(&"https://stat.fi/electricity-2025".to_string()), "{reads:?}");
        assert!(!reads.contains(&"https://evil.invalid/hallucinated".to_string()));
        assert_eq!(reads.iter().filter(|u| *u == "https://blog.example/2025").count(), 1);
        // 3. The extraction of several findings saved another paragraph of the same page + the followed primary source.
        let g = r.graph.as_ref().unwrap();
        assert!(g.notes["grid"].len() >= 2, "{:?}", g.notes["grid"]);
        assert!(s.reviewer_saw_ctx.load(std::sync::atomic::Ordering::Acquire));
        assert!(s.writer_saw_rich.load(std::sync::atomic::Ordering::Acquire));
        let syn = g.synthesis.as_ref().unwrap();
        assert!(syn.contains("## Lähteiden vertailu"));
        assert!(syn.contains("Energiablogi 2025"));
        assert!(syn.contains("Sähkötilasto 2025"));
        Ok(())
    }
}
