use crate::{Result, Store};
use rusqlite::{params, OptionalExtension, TransactionBehavior};

#[derive(Debug)]
pub struct Budget<'a> {
    pub currency: &'a str,
    pub price_version: &'a str,
    pub limit: Option<i64>,
    pub searches: Option<i64>,
}

impl Store {
    pub fn prices(&self, id: &str) -> Result<String> {
        Ok(self.0.query_row(
            "SELECT price_version FROM budgets WHERE run_id=?",
            [id],
            |r| r.get(0),
        )?)
    }
    pub fn spent(&self, run: &str) -> Result<(i64, i64, i64, i64)> {
        Ok(self.0.query_row("SELECT count(*),coalesce(sum(actual),0),coalesce(sum(CASE WHEN actual IS NULL THEN reserved ELSE 0 END),0),coalesce(sum(search),0) FROM attempts WHERE run_id=? AND state!='cancelled'",[run],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?)))?)
    }
    pub fn budget(&mut self, run: &str, b: Budget<'_>) -> Result<()> {
        if b.limit.is_some_and(|x| x < 0)
            || b.searches.is_some_and(|x| x < 0)
            || b.currency.is_empty()
            || b.price_version.is_empty()
        {
            return Err("invalid budget".into());
        }
        self.0.execute(
            "INSERT INTO budgets VALUES(?,?,?,?,?)",
            params![run, b.currency, b.price_version, b.limit, b.searches],
        )?;
        Ok(())
    }
    /// Reserves the cost before sending. A run in progress may reserve for any work, finishing only
    /// for writing (`writer`) and a study that has ended only for pictures requested by the user (`picture`).
    pub fn reserve(
        &mut self,
        run: &str,
        id: &str,
        epoch: i64,
        bound: Option<i64>,
        search: bool,
        job: &str,
    ) -> Result<()> {
        let amount = bound.filter(|v| *v >= 0).ok_or("unknown price")?;
        let tx = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let(cash,quota):(Option<i64>,Option<i64>)=tx.query_row("SELECT b.money-coalesce(sum(coalesce(a.actual,a.reserved)),0),b.searches-coalesce(sum(a.search),0) FROM budgets b JOIN runs r ON r.id=b.run_id LEFT JOIN attempts a ON a.run_id=r.id AND a.state!='cancelled' WHERE b.run_id=?1 AND r.epoch=?2 AND (json_extract(r.snapshot,'$.phase')='running' OR (json_extract(r.snapshot,'$.phase')='finalizing' AND ?3='writer') OR (json_extract(r.snapshot,'$.phase') IN ('completed','partial') AND ?3='picture')) GROUP BY r.id",params![run,epoch,job],|r|Ok((r.get(0)?,r.get(1)?)))?;
        if cash.is_some_and(|n| amount > n) {
            return Err("budget".into());
        }
        if search && quota == Some(0) {
            return Err("quota".into());
        }
        tx.execute("INSERT INTO attempts(run_id,id,epoch,reserved,search,job,state) VALUES(?,?,?,?,?,?,'queued')",params![run,id,epoch,amount,search,job])?;
        tx.commit()?;
        Ok(())
    }
    pub fn send_once(&mut self, run: &str, id: &str) -> Result<bool> {
        Ok(self.0.execute("UPDATE attempts SET state='sending' WHERE run_id=? AND id=? AND state='queued' AND EXISTS(SELECT 1 FROM runs WHERE id=attempts.run_id AND epoch=attempts.epoch AND (json_extract(snapshot,'$.phase')='running' OR (json_extract(snapshot,'$.phase')='finalizing' AND attempts.job='writer') OR (json_extract(snapshot,'$.phase') IN ('completed','partial') AND attempts.job='picture')))",params![run,id])?==1)
    }
    pub fn reconcile(&mut self, run: &str, id: &str, usage: Option<i64>) -> Result<bool> {
        if usage.is_some_and(|x| x < 0) {
            return Err("negative cost".into());
        }
        let tx = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let row:Option<(String,Option<i64>,bool)>=tx.query_row("SELECT a.state,a.actual,a.epoch=r.epoch FROM attempts a JOIN runs r ON r.id=a.run_id WHERE run_id=? AND a.id=?",params![run,id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).optional()?;
        let (st, actual, current) = row.ok_or("unknown request")?;
        if st == "settled" && actual == usage {
            return Ok(false);
        }
        if !matches!(st.as_str(), "sending" | "unknown") {
            return Err("billing conflict".into());
        }
        let status = if usage.is_some() {
            "settled"
        } else {
            "unknown"
        };
        tx.execute(
            "UPDATE attempts SET state=?,actual=? WHERE run_id=? AND id=?",
            params![status, usage, run, id],
        )?;
        tx.commit()?;
        Ok(current && st == "sending" && usage.is_some())
    }
    /// Records the token usage reported by the service for a request once.
    pub fn measure(&mut self, run: &str, id: &str, input: i64, output: i64) -> Result<()> {
        if input < 0 || output < 0 {
            return Err("negative usage".into());
        }
        self.0.execute(
            "INSERT OR IGNORE INTO ledger(run_id,id,kind,amount) VALUES(?1,?2,'input',?3),(?1,?2,'output',?4)",
            params![run, id, input, output],
        )?;
        Ok(())
    }
    /// Tokens read and written, and the number of model requests whose usage is not known.
    pub fn tokens(&self, run: &str) -> Result<(i64, i64, i64)> {
        Ok(self.0.query_row(
            "SELECT coalesce((SELECT sum(amount) FROM ledger WHERE run_id=?1 AND kind='input'),0),coalesce((SELECT sum(amount) FROM ledger WHERE run_id=?1 AND kind='output'),0),(SELECT count(*) FROM attempts a WHERE run_id=?1 AND id LIKE 'model-%' AND state IN ('settled','unknown') AND NOT EXISTS(SELECT 1 FROM ledger l WHERE l.run_id=a.run_id AND l.id=a.id AND l.kind='output'))",
            [run],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?)
    }
    pub fn recover_calls(&mut self) -> Result<()> {
        self.0.execute(
            "UPDATE attempts SET state='unknown' WHERE state='sending'",
            [],
        )?;
        self.0.execute("UPDATE attempts SET state='cancelled' WHERE state='queued' AND epoch!=(SELECT epoch FROM runs WHERE id=attempts.run_id)",[])?;
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn tokens_are_counted_once_and_unknown_use_is_not_hidden() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let mut db = Store::open(&dir.path().join("db"))?;
        db.commit("r", "a", 0, &json!({}), &json!({"rev":1,"goal_rev":1,"epoch":1,"phase":"running","objective":"x"}))?;
        db.budget("r", Budget { currency: "USD", price_version: "v", limit: None, searches: None })?;
        assert_eq!(db.tokens("r")?, (0, 0, 0));
        for id in ["model-0", "model-1", "model-2", "search-0"] {
            db.reserve("r", id, 1, Some(10), false, "writer")?;
            assert!(db.send_once("r", id)?);
        }
        // A request on its way is not yet a missing one.
        assert_eq!(db.tokens("r")?, (0, 0, 0));
        db.reconcile("r", "model-0", Some(4))?;
        db.measure("r", "model-0", 900, 50)?;
        db.measure("r", "model-0", 900, 50)?;
        db.reconcile("r", "model-1", None)?;
        db.reconcile("r", "search-0", Some(1))?;
        assert_eq!(db.tokens("r")?, (900, 50, 1));
        assert!(db.measure("r", "model-1", -1, 0).is_err());
        assert_eq!(db.spent("r")?.1, 5);
        db.delete_run_confirmed("r", "r")?;
        assert_eq!(db.tokens("r")?, (0, 0, 0));
        Ok(())
    }
    #[test]
    fn finished_run_pays_only_for_pictures() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let mut db = Store::open(&dir.path().join("db"))?;
        let state = |rev: i64, phase: &str| json!({"rev":rev,"goal_rev":1,"epoch":1,"phase":phase,"objective":"x"});
        db.commit("r", "a", 0, &json!({}), &state(1, "running"))?;
        db.budget("r", Budget { currency: "USD", price_version: "v", limit: Some(25), searches: None })?;
        for (n, phase) in ["stopped", "finalizing", "completed", "partial"].into_iter().enumerate() {
            db.commit("r", phase, n as i64 + 1, &json!({}), &state(n as i64 + 2, phase))?;
            assert!(db.reserve("r", phase, 1, Some(10), false, "director").is_err(), "{phase}");
            let paid = matches!(phase, "completed" | "partial");
            assert_eq!(db.reserve("r", phase, 1, Some(10), false, "picture").is_ok(), paid, "{phase}");
            assert_eq!(db.send_once("r", phase)?, paid);
        }
        // A wrong generation and the user's spending limit also refuse a picture.
        assert!(db.reserve("r", "old", 2, Some(1), false, "picture").is_err());
        assert_eq!(db.reserve("r", "much", 1, Some(10), false, "picture").unwrap_err().to_string(), "budget");
        assert!(db.reconcile("r", "completed", Some(4))?);
        assert_eq!(db.spent("r")?, (2, 4, 10, 0));
        Ok(())
    }
}
