use super::*;
#[derive(Debug, Clone)]
pub struct Observation {
    pub locator: String,
    pub body: String,
    pub summary: String,
    pub required: bool,
}
impl Store {
    pub fn remember(
        &mut self,
        run: &str,
        epoch: u64,
        item: &Observation,
        profiles: &[&str],
    ) -> Result<i64> {
        if item.body.trim().is_empty() || item.locator.trim().is_empty() {
            return Err("empty memory".into());
        }
        let tx = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let id:i64=tx.query_row("INSERT INTO memories(run_id,goal_rev,locator,body,summary,required) SELECT id,goal_rev,?,?,?,? FROM runs WHERE id=? AND epoch=? AND json_extract(snapshot,'$.phase')='running' RETURNING id",params![item.locator,item.body,item.summary,item.required,run,epoch],|r|r.get(0))?;
        for profile in profiles {
            tx.execute(
                "INSERT INTO memory_grants VALUES(?,?)",
                params![id, profile],
            )?;
        }
        tx.commit()?;
        Ok(id)
    }
    pub fn revoke(&mut self, run: &str, id: i64, profile: &str) -> Result<()> {
        self.0.execute("DELETE FROM memory_grants WHERE memory_id=? AND profile=? AND EXISTS(SELECT 1 FROM memories WHERE id=? AND run_id=?)",params![id,profile,id,run])?;
        Ok(())
    }
    pub fn permission_version(&self) -> Result<u64> {
        Ok(self
            .0
            .query_row("SELECT rev FROM permission_version WHERE id=1", [], |row| {
                row.get(0)
            })?)
    }
    pub fn recall(
        &self,
        run: &str,
        goal: u64,
        profile: &str,
        query: &str,
        mut visit: impl FnMut(Observation) -> Result<bool>,
    ) -> Result<()> {
        let pattern = query
            .split_whitespace()
            .map(|s| format!("\"{}\"", s.replace('"', "\"\"")))
            .collect::<Vec<_>>()
            .join(" OR ");
        let tx = self.0.unchecked_transaction()?;
        let allowed="FROM memories m JOIN memory_grants g ON g.memory_id=m.id WHERE m.run_id=?1 AND m.goal_rev=?2 AND g.profile=?3";
        let denied:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM memories m WHERE m.run_id=?1 AND m.goal_rev=?2 AND required=1 AND NOT EXISTS(SELECT 1 FROM memory_grants g WHERE g.memory_id=m.id AND g.profile=?3))",params![run,goal,profile],|r|r.get(0))?;
        if denied {
            return Err("Pakollisen lähteen lähetyslupa puuttuu".into());
        }
        for filter in ["AND required=1 ORDER BY m.id","AND required=0 AND m.id IN (SELECT rowid FROM memory_fts WHERE memory_fts MATCH ?4) ORDER BY m.id DESC"]{
 let mut q=tx.prepare(&format!("SELECT locator,body,summary,required {allowed} {filter}"))?;
 let mut rows=if filter.contains("?4"){if pattern.is_empty(){continue}q.query(params![run,goal,profile,pattern])?}else{q.query(params![run,goal,profile])?};
 while let Some(row)=rows.next()?{
 if !visit(Observation{locator:row.get(0)?,body:row.get(1)?,summary:row.get(2)?,required:row.get(3)?})?{return Ok(())}
 }
 }
        Ok(())
    }
}
