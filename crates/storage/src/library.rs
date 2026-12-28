//! Tutkimuksen pysyvä työmuisti: muistiinpanot, luetut sivut, tehdyt haut, jäsennys ja luvut.
//! Raakaa sivua ei tallenneta. Muistiinpano sisältää oman muotoilun, lyhyen lainauksen ja tarkan viitteen.
use super::*;

impl Store {
    /// Tallentaa tai korvaa merkinnän. Vanhentunut työntekijä (väärä sukupolvi tai tavoite) ei voi kirjoittaa.
    /// Päättyneeseen tutkimukseen voi lisätä vain kuvia.
    pub fn keep(
        &mut self,
        run: &str,
        epoch: u64,
        kind: &str,
        key: &str,
        value: &Value,
    ) -> Result<()> {
        let n = self.0.execute(
            "INSERT INTO library(run_id,goal_rev,kind,key,value) SELECT id,goal_rev,?3,?4,?5 FROM runs WHERE id=?1 AND epoch=?2 AND (json_extract(snapshot,'$.phase') IN ('running','finalizing') OR (?3 IN ('picture','image') AND json_extract(snapshot,'$.phase') IN ('completed','partial'))) ON CONFLICT(run_id,goal_rev,kind,key) DO UPDATE SET value=excluded.value",
            params![run, epoch as i64, kind, key, value.to_string()],
        )?;
        if n != 1 {
            return Err("vanhentunut".into());
        }
        Ok(())
    }
    pub fn kept(&self, run: &str, goal_rev: u64, kind: &str) -> Result<Vec<(String, Value)>> {
        let mut q = self.0.prepare(
            "SELECT key,value FROM library WHERE run_id=? AND goal_rev=? AND kind=? ORDER BY n",
        )?;
        let rows = q.query_map(params![run, goal_rev as i64, kind], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })?;
        rows.map(|r| {
            let (k, v) = r?;
            Ok((k, serde_json::from_str(&v)?))
        })
        .collect()
    }
    /// Poistaa yhden merkinnän. Palauttaa, oliko sitä.
    pub fn drop_kept(&mut self, run: &str, goal_rev: u64, kind: &str, key: &str) -> Result<bool> {
        Ok(self.0.execute(
            "DELETE FROM library WHERE run_id=? AND goal_rev=? AND kind=? AND key=?",
            params![run, goal_rev as i64, kind, key],
        )? > 0)
    }
    pub fn forget(&mut self, run: &str, goal_rev: u64, kind: &str) -> Result<()> {
        self.0.execute(
            "DELETE FROM library WHERE run_id=? AND goal_rev=? AND kind=?",
            params![run, goal_rev as i64, kind],
        )?;
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn library_guards_generation_and_survives_backup() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let mut db = Store::open(&dir.path().join("db"))?;
        let state = |rev: i64, epoch: i64| json!({"rev":rev,"goal_rev":1,"epoch":epoch,"phase":"running","objective":"x"});
        db.commit("r", "a", 0, &json!({}), &state(1, 1))?;
        db.keep("r", 1, "note", "n1", &json!({"claim":"ä"}))?;
        db.keep("r", 1, "note", "n0", &json!(2))?;
        db.keep("r", 1, "note", "n1", &json!(1))?;
        let expected = vec![("n1".to_string(), json!(1)), ("n0".to_string(), json!(2))];
        assert_eq!(db.kept("r", 1, "note")?, expected);
        db.commit("r", "b", 1, &json!({}), &state(2, 2))?;
        assert!(db.keep("r", 1, "note", "late", &json!(3)).is_err());
        assert!(db.kept("r", 2, "note")?.is_empty());
        let zip = db.export_run_archive("r", &[])?;
        let mut end = state(3, 2);
        end["phase"] = json!("completed");
        db.commit("r", "c", 2, &json!({}), &end)?;
        assert!(db.keep("r", 2, "note", "late", &json!(3)).is_err());
        assert!(db.keep("r", 1, "picture", "1", &json!(3)).is_err());
        db.keep("r", 2, "picture", "1", &json!(3))?;
        assert!(db.drop_kept("r", 1, "picture", "1")? && !db.drop_kept("r", 1, "picture", "1")?);
        let mut other = Store::open(&dir.path().join("other"))?;
        other.import_run_archive(&zip, &Default::default())?;
        assert_eq!(other.kept("r", 1, "note")?, expected);
        other.delete_run_confirmed("r", "r")?;
        assert!(other.kept("r", 1, "note")?.is_empty());
        Ok(())
    }
}
