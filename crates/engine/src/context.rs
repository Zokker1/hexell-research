use super::*;
use hexel_storage::memory::Observation;
use serde_json::Value;
pub struct Window<'a> {
    pub profile: &'a str,
    pub capacity: usize,
    pub reserved: usize,
    pub permitted: bool,
}
#[derive(Default)]
pub struct Session {
    active: Option<(String, String, u64, u64, u64)>,
    turns: Vec<Value>,
    pub generation: u64,
}
impl Session {
    pub fn checkpoint(
        &self,
        controller: &mut Controller,
        id: &str,
        epoch: u64,
        observation: &Observation,
        profiles: &[&str],
    ) -> Result<i64> {
        controller.db.remember(id,epoch,observation,profiles).map_err(|_|"Havaintoa ei tallennettu. Säilytä avoin istunto, tarkista levytila ja ajon tila ja yritä uudelleen.".into())
    }
    pub fn prepare(
        &mut self,
        c: &Controller,
        id: &str,
        window: &Window,
        query: &str,
    ) -> Result<Value> {
        let permission = c.db.permission_version()?;
        let run = c.get(id)?;
        if !run.accepts_work() || !window.permitted || window.profile.trim().is_empty() {
            return Err("Ei lähetyslupaa".into());
        }
        let limit = window
            .capacity
            .checked_sub(window.reserved)
            .ok_or("invalid budget")?;
        // UTF-8 bytes conservatively bound byte-fallback tokens. Caller reserves envelope and reply.
        let fits = |v: &Value| v.to_string().len() <= limit;
        let mut packet =
            json!({"goal":run.objective,"revision":run.goal_rev,"task":query,"untrusted":[]});
        if !fits(&packet) {
            return Err("Tehtävä ei mahdu kontekstiin".into());
        }
        c.db.recall(id, run.goal_rev, window.profile, query, |o| {
            for (detail, text) in [("original", &o.body), ("summary", &o.summary)] {
                if text.trim().is_empty() {
                    continue;
                }
                packet["untrusted"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!({"ref":o.locator,"detail":detail,"text":text}));
                if fits(&packet) {
                    return Ok(true);
                }
                packet["untrusted"].as_array_mut().unwrap().pop();
            }
            if o.required {
                return Err("Pakollinen havainto ei mahdu kontekstiin".into());
            }
            Ok(true)
        })?;
        let active = (
            id.to_owned(),
            window.profile.to_owned(),
            run.goal_rev,
            run.epoch,
            permission,
        );
        // Only retain local task labels. Source content is reconstructed under current permissions every time.
        if self.active.as_ref() == Some(&active) {
            packet["earlier_tasks"] = json!(self.turns);
            if !fits(&packet) {
                packet.as_object_mut().unwrap().remove("earlier_tasks");
            }
        }
        if packet.get("earlier_tasks").is_none() {
            self.generation += 1;
            self.turns.clear();
            self.active = Some(active);
        }
        self.turns.push(json!(query));
        if c.db.permission_version()? != permission || c.get(id)?.rev != run.rev {
            return Err("Konteksti muuttui".into());
        }
        Ok(packet)
    }
}
