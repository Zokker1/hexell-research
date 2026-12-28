use super::*;
use hexel_core::quality::Status;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

#[derive(Default)]
pub struct Queue {
    waiting: VecDeque<String>,
}
impl Queue {
    pub fn ready(&mut self, run: &Run, capacity: usize) -> Result<Vec<String>> {
        let graph = run.graph.as_ref().ok_or("missing plan")?;
        if graph.goal_rev != run.goal_rev || !run.accepts_work() {
            return Err("inactive".into());
        }
        let status = graph.statuses()?;
        let mut required = BTreeSet::new();
        let mut pending: Vec<_> = graph
            .criteria
            .values()
            .filter(|c| c.required)
            .map(|c| c.id.clone())
            .collect();
        while let Some(k) = pending.pop() {
            if required.insert(k.clone()) {
                pending.extend(graph.criteria[&k].dependencies.iter().cloned())
            }
        }
        let ready: BTreeSet<_> = required
            .into_iter()
            .filter(|k| {
                run.questions.contains(k)
                    && graph.criteria[k]
                        .dependencies
                        .iter()
                        .all(|d| status[d] == Status::Supported)
            })
            .collect();
        self.waiting.retain(|k| ready.contains(k));
        for k in ready {
            if !self.waiting.contains(&k) {
                self.waiting.push_back(k)
            }
        }
        let count = capacity.min(self.waiting.len());
        let batch = self.waiting.iter().take(count).cloned().collect();
        self.waiting.rotate_left(count);
        Ok(batch)
    }
}
// One context per branch. The host retains all mutable state and publishes after the join.
pub fn parallel<I: Send, O: Send>(
    jobs: Vec<(String, I)>,
    work: impl Fn(I, &AtomicBool) -> Result<O> + Sync,
    mut current: impl FnMut() -> bool,
) -> BTreeMap<String, Result<O>> {
    let cancel = AtomicBool::new(!current());
    std::thread::scope(|scope| {
        let mut handles = vec![];
        for (key, input) in jobs {
            let cancel = &cancel;
            let work = &work;
            handles.push((
                key,
                scope.spawn(move || {
                    if cancel.load(Ordering::Acquire) {
                        Err("cancelled".into())
                    } else {
                        work(input, cancel)
                    }
                }),
            ));
        }
        while handles.iter().any(|(_, h)| !h.is_finished()) {
            if !current() {
                cancel.store(true, Ordering::Release)
            }
            std::thread::sleep(Duration::from_millis(15))
        }
        handles
            .into_iter()
            .map(|(key, h)| {
                (
                    key,
                    h.join().unwrap_or_else(|_| Err("worker stopped".into())),
                )
            })
            .collect()
    })
}
