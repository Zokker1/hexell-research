use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde_json::Value;
use std::path::Path;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
pub mod archive;
pub mod billing;
mod library;
pub mod memory;
mod sources;
const MIGRATIONS: [&str; 7] = [
    include_str!("../migrations/001.sql"),
    include_str!("../migrations/002.sql"),
    include_str!("../migrations/003.sql"),
    include_str!("../migrations/004.sql"),
    include_str!("../migrations/005.sql"),
    include_str!("../migrations/006.sql"),
    include_str!("../migrations/007.sql"),
];
pub struct Store(Connection);
fn migrate(db: &mut Connection, sql: &[&str]) -> Result<()> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let v: usize = tx.pragma_query_value(None, "user_version", |r| r.get(0))?;
    if v > sql.len() {
        return Err("unknown schema".into());
    }
    for migration in &sql[v..] {
        tx.execute_batch(migration)?;
    }
    tx.pragma_update(None, "user_version", sql.len())?;
    tx.commit()?;
    Ok(())
}
impl Store {
    pub fn seen(&self, id: &str, key: &str, request: &Value) -> Result<bool> {
        let existing: Option<String> = self
            .0
            .query_row(
                "SELECT request FROM events WHERE run_id=? AND command_id=?",
                params![id, key],
                |r| r.get(0),
            )
            .optional()?;
        match existing {
            None => Ok(false),
            Some(s) if s == request.to_string() => Ok(true),
            _ => Err("command conflict".into()),
        }
    }
    pub fn open(path: &Path) -> Result<Self> {
        let mut db = Connection::open(path)?;
        db.busy_timeout(std::time::Duration::from_secs(5))?;
        db.pragma_update(None, "foreign_keys", true)?;
        migrate(&mut db, &MIGRATIONS)?;
        db.pragma_update(None, "journal_mode", "WAL")?;
        db.pragma_update(None, "synchronous", "FULL")?;
        Ok(Self(db))
    }
    pub fn list(&self) -> Result<Vec<String>> {
        let mut q = self.0.prepare("SELECT id FROM runs ORDER BY rowid DESC")?;
        let ids = q
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(ids)
    }
    pub fn snapshot(&self, id: &str) -> Result<Option<(i64, Value)>> {
        let row: Option<(i64, String)> = self
            .0
            .query_row("SELECT seq,snapshot FROM runs WHERE id=?", [id], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .optional()?;
        match row {
            Some((s, v)) => Ok(Some((s, serde_json::from_str(&v)?))),
            None => Ok(None),
        }
    }
    /// The events by which the reopening of the application interrupted work in progress.
    pub fn restarts(&self, id: &str) -> Result<Vec<i64>> {
        let mut q = self.0.prepare("SELECT seq FROM events WHERE run_id=? AND command_id>='recovery-' AND command_id<'recovery.'")?;
        let rows = q.query_map([id], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        Ok(rows)
    }
    pub fn events(&self, id: &str, after: i64, size: u32) -> Result<Vec<(i64, Value)>> {
        let mut q = self.0.prepare(
            "SELECT seq,payload FROM events WHERE run_id=? AND seq>? ORDER BY seq LIMIT ?",
        )?;
        let rows = q.query_map(params![id, after, size.clamp(1, 500)], |r| {
            Ok((r.get(0)?, r.get::<_, String>(1)?))
        })?;
        rows.map(|r| {
            let (s, v) = r?;
            Ok((s, serde_json::from_str(&v)?))
        })
        .collect()
    }
    // The caller supplies the reduced state for this cursor. Duplicate commands return their original cursor.
    pub fn commit(
        &mut self,
        id: &str,
        key: &str,
        expected: i64,
        request: &Value,
        state: &Value,
    ) -> Result<i64> {
        let tx = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let req = request.to_string();
        if let Some((seq, old)) = tx
            .query_row(
                "SELECT seq,request FROM events WHERE run_id=? AND command_id=?",
                params![id, key],
                |r| Ok((r.get(0)?, r.get::<_, String>(1)?)),
            )
            .optional()?
        {
            if old != req {
                return Err("command conflict".into());
            }
            return Ok(seq);
        }
        let seq = expected.checked_add(1).ok_or("overflow")?;
        let cur: i64 = tx
            .query_row("SELECT seq FROM runs WHERE id=?", [id], |r| r.get(0))
            .optional()?
            .unwrap_or(0);
        if cur != expected {
            return Err("cursor conflict".into());
        }
        let rev = state["rev"].as_i64().ok_or("rev")?;
        let epoch = state["epoch"].as_i64().ok_or("epoch")?;
        let goal = state["goal_rev"].as_i64().ok_or("goal_rev")?;
        let text = state["objective"].as_str().ok_or("objective")?;
        tx.execute("INSERT INTO runs VALUES(?,?,?,?,?,?) ON CONFLICT(id) DO UPDATE SET rev=excluded.rev,seq=excluded.seq,epoch=excluded.epoch,goal_rev=excluded.goal_rev,snapshot=excluded.snapshot",params![id,rev,seq,epoch,goal,state.to_string()])?;
        tx.execute(
            "INSERT OR IGNORE INTO goals VALUES(?,?,?)",
            params![id, goal, text],
        )?;
        let initial: String = tx.query_row(
            "SELECT objective FROM goals WHERE run_id=? AND goal_rev=?",
            params![id, goal],
            |r| r.get(0),
        )?;
        if initial != text {
            return Err("goal conflict".into());
        }
        tx.execute(
            "INSERT INTO events(run_id,seq,rev,command_id,request,payload) VALUES(?,?,?,?,?,?)",
            params![id, seq, rev, key, req, state.to_string()],
        )?;
        tx.commit()?;
        Ok(seq)
    }
}
#[cfg(test)]
mod tests {
    use super::billing::Budget;
    fn profile() -> (tempfile::TempDir, Store) {
        let dir = tempfile::tempdir().unwrap();
        let mut db = Store::open(&dir.path().join("db")).unwrap();
        db.commit(
            "r",
            "create",
            0,
            &json!({}),
            &json!({"rev":1,"goal_rev":1,"epoch":1,"phase":"running","objective":"x"}),
        )
        .unwrap();
        db.budget(
            "r",
            Budget {
                currency: "USD",
                price_version: "test",
                limit: Some(100),
                searches: Some(1),
            },
        )
        .unwrap();
        (dir, db)
    }
    #[test]
    fn reserve() {
        let (dir, mut a) = profile();
        let mut b = Store::open(&dir.path().join("db")).unwrap();
        let h = std::thread::spawn(move || b.reserve("r", "b", 1, Some(60), false, "b").is_ok());
        assert_ne!(
            a.reserve("r", "a", 1, Some(60), false, "a").is_ok(),
            h.join().unwrap()
        );
    }
    #[test]
    fn price() {
        let (_dir, mut a) = profile();
        assert_eq!(
            a.reserve("r", "bad", 1, None, false, "q")
                .unwrap_err()
                .to_string(),
            "unknown price"
        );
        a.reserve("r", "one", 1, Some(80), true, "a").unwrap();
        assert_eq!(
            a.reserve("r", "two", 1, Some(1), true, "b")
                .unwrap_err()
                .to_string(),
            "quota"
        );
        assert!(a.send_once("r", "one").unwrap());
        assert!(!a.reconcile("r", "one", None).unwrap());
        assert_eq!(
            a.reserve("r", "three", 1, Some(30), false, "c")
                .unwrap_err()
                .to_string(),
            "budget"
        );
    }
    #[test]
    fn resume() -> Result<()> {
        let (dir, mut a) = profile();
        a.reserve("r", "a", 1, Some(10), false, "a")?;
        a.send_once("r", "a")?;
        a.reconcile("r", "a", Some(8))?;
        a.reserve("r", "b", 1, Some(10), false, "b")?;
        drop(a);
        let mut b = Store::open(&dir.path().join("db"))?;
        b.recover_calls()?;
        assert!(b.send_once("r", "b")?);
        assert!(!b.send_once("r", "a")?);
        assert!(b.reserve("r", "c", 1, Some(83), false, "c").is_err());
        Ok(())
    }
    #[test]
    fn late_charge() -> Result<()> {
        let (_dir, mut a) = profile();
        a.reserve("r", "a", 1, Some(80), false, "a")?;
        a.send_once("r", "a")?;
        let new = json!({"rev":2,"goal_rev":2,"epoch":2,"objective":"new","phase":"running"});
        a.commit("r", "update", 1, &json!({}), &new)?;
        assert!(!a.reconcile("r", "a", Some(30))?);
        assert!(!a.reconcile("r", "a", Some(30))?);
        assert_eq!(a.snapshot("r")?.unwrap().1, new);
        a.reserve("r", "b", 2, Some(70), false, "b")?;
        assert!(a.reserve("r", "c", 2, Some(1), false, "c").is_err());
        Ok(())
    }
    #[test]
    fn crash() -> Result<()> {
        if let Some(path) = std::env::var_os("HX_TEST_CRASH") {
            let mut db = Store::open(Path::new(&path))?;
            assert!(db.send_once("r", "a")?);
            std::process::exit(73)
        }
        let (dir, mut db) = profile();
        db.reserve("r", "a", 1, Some(70), false, "a")?;
        drop(db);
        let path = dir.path().join("db");
        let status = std::process::Command::new(std::env::current_exe()?)
            .args(["--exact", "tests::crash"])
            .env("HX_TEST_CRASH", &path)
            .status()?;
        assert_eq!(status.code(), Some(73));
        let mut db = Store::open(&path)?;
        db.recover_calls()?;
        assert!(!db.send_once("r", "a")?);
        assert_eq!(
            db.0.query_row("SELECT state FROM attempts", [], |r| r.get::<_, String>(0))?,
            "unknown"
        );
        assert!(db.reserve("r", "b", 1, Some(31), false, "b").is_err());
        Ok(())
    }

    use super::*;
    use serde_json::json;
    fn path(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!(
            "hexel-{name}-{}-{}.sqlite",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ))
    }
    fn state(i: i64) -> Value {
        json!({"rev":i,"epoch":0,"goal_rev":1,"objective":"Tutkimus"})
    }
    #[test]
    fn reopen() -> Result<()> {
        let p = path("reopen");
        let mut db = Store::open(&p)?;
        for i in 0..3 {
            db.commit("r", &i.to_string(), i, &json!(i), &state(i + 1))?;
        }
        drop(db);
        let db = Store::open(&p)?;
        let mut rows = db.events("r", 0, 2)?;
        assert_eq!(rows.len(), 2);
        rows.extend(db.events("r", 2, 2)?);
        assert_eq!(rows.len(), 3);
        assert_eq!(rows.pop(), db.snapshot("r")?);
        assert_eq!(db.snapshot("r")?, Some((3, state(3))));
        Ok(())
    }
    #[test]
    fn rollback() -> Result<()> {
        let mut db = Store::open(&path("rollback"))?;
        db.0.execute_batch(
            "CREATE TRIGGER broken BEFORE INSERT ON events BEGIN SELECT RAISE(ABORT,'abort'); END;",
        )?;
        assert!(db.commit("r", "a", 0, &json!(1), &state(1)).is_err());
        assert!(db.list()?.is_empty());
        assert!(db.events("r", 0, 5)?.is_empty());
        assert_eq!(
            db.0.query_row("SELECT count(*) FROM goals", [], |r| r.get::<_, i64>(0))?,
            0
        );
        Ok(())
    }
    #[test]
    fn duplicates() -> Result<()> {
        let p = path("duplicates");
        let mut a = Store::open(&p)?;
        let mut b = Store::open(&p)?;
        let h = std::thread::spawn(move || b.commit("r", "a", 0, &json!(1), &state(1)));
        assert_eq!(a.commit("r", "a", 0, &json!(1), &state(1))?, 1);
        assert_eq!(h.join().unwrap()?, 1);
        assert!(a.commit("r", "a", 0, &json!(2), &state(2)).is_err());
        assert_eq!(a.events("r", 0, 10)?.len(), 1);
        Ok(())
    }
    #[test]
    fn migration() -> Result<()> {
        let p = path("migrate");
        let mut c = Connection::open(&p)?;
        migrate(&mut c, &MIGRATIONS[..1])?;
        c.execute_batch("INSERT INTO runs VALUES('old',1,1,1,1,'{}')")?;
        assert!(migrate(&mut c, &["", "DELETE FROM runs; INVALID SQL"]).is_err());
        drop(c);
        let db = Store::open(&p)?;
        assert_eq!(db.list()?, vec!["old"]);
        assert!(Store::open(&path("other"))?.list()?.is_empty());
        db.0.pragma_update(None, "user_version", 999)?;
        drop(db);
        assert!(Store::open(&p).is_err());
        assert_eq!(
            Connection::open(&p)?
                .query_row("SELECT id FROM runs", [], |r| r.get::<_, String>(0))?,
            "old"
        );
        Ok(())
    }
    #[test]
    fn restore() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let mut src = Store::open(&dir.path().join("src.db"))?;
        src.commit(
            "run-a",
            "init",
            0,
            &json!({}),
            &json!({"rev":1,"goal_rev":1,"epoch":1,"phase":"running","objective":"Ääkköset A"}),
        )?;
        src.commit(
            "run-b",
            "init",
            0,
            &json!({}),
            &json!({"rev":1,"goal_rev":1,"epoch":1,"phase":"running","objective":"Säilyvä B"}),
        )?;
        let secret = "SYNTHETIC_BACKUP_SECRET_T22";
        assert_eq!(
            src.export_run_archive("run-a", &["Ääkköset"]).unwrap_err().to_string(),
            "secret detected in backup"
        );
        let zip_bytes = src.export_run_archive("run-a", &[secret])?;

        // Restore into an EMPTY profile.
        let mut dst = Store::open(&dir.path().join("dst.db"))?;
        assert!(dst.list()?.is_empty());
        let restored = dst.import_run_archive(&zip_bytes, &archive::ArchiveLimits::default())?;
        assert_eq!(restored, "run-a");
        assert_eq!(dst.list()?, vec!["run-a"]);
        assert_eq!(dst.events("run-a", 0, 10)?.len(), 1);

        // Corrupt bytes cannot import.
        assert!(dst
            .import_run_archive(b"not-a-zip", &archive::ArchiveLimits::default())
            .is_err());

        // Wrong confirmation cannot delete the wrong run!
        assert_eq!(
            src.delete_run_confirmed("run-a", "run-b")
                .unwrap_err()
                .to_string(),
            "confirmation mismatch"
        );
        assert_eq!(src.list()?.len(), 2);

        // Exact confirmation deletes ONLY run-a and leaves run-b intact.
        let rec = src.delete_run_confirmed("run-a", "run-a")?;
        assert_eq!(rec.run_id, "run-a");
        assert_eq!(src.list()?, vec!["run-b"]);
        Ok(())
    }
    #[test]
    fn archive() -> Result<()> {
        use std::io::Write;
        let dir = tempfile::tempdir()?;
        let mut db = Store::open(&dir.path().join("db.sqlite"))?;
        db.commit(
            "safe",
            "init",
            0,
            &json!({}),
            &json!({"rev":1,"goal_rev":1,"epoch":1,"phase":"running","objective":"Alkuperäinen"}),
        )?;

        let make_zip = |entries: Vec<(&str, Vec<u8>)>| -> Vec<u8> {
            let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
            let opts = zip::write::SimpleFileOptions::default();
            for (n, b) in entries {
                z.start_file(n, opts).unwrap();
                z.write_all(&b).unwrap();
            }
            z.finish().unwrap().into_inner()
        };

        let limits = archive::ArchiveLimits {
            max_files: 8,
            max_file_bytes: 1024,
            max_total_bytes: 2048,
        };

        // 1. Path traversal rejected.
        let traversal = make_zip(vec![("../escape.txt", b"x".to_vec())]);
        assert_eq!(
            db.import_run_archive(&traversal, &limits).unwrap_err().to_string(),
            "unsafe archive path"
        );

        // 2. Oversized extraction rejected (zip bomb guard).
        let huge = make_zip(vec![("run.json", vec![b'a'; 4096])]);
        assert_eq!(
            db.import_run_archive(&huge, &limits).unwrap_err().to_string(),
            "archive file too large"
        );

        // 3. Unknown future schema version rejected.
        let bad_schema = make_zip(vec![
            (
                "manifest.json",
                serde_json::to_vec(&json!({"schema": 99, "run_id": "x", "files": {}})).unwrap(),
            ),
            ("run.json", b"{}".to_vec()),
        ]);
        assert_eq!(
            db.import_run_archive(&bad_schema, &limits).unwrap_err().to_string(),
            "unknown archive schema"
        );

        // 4. Manifest hash mismatch rejected.
        let bad_hash = make_zip(vec![
            (
                "manifest.json",
                serde_json::to_vec(&json!({
                    "schema": 1,
                    "run_id": "x",
                    "files": {"run.json": {"size": 2, "sha256": "0".repeat(64)}}
                }))
                .unwrap(),
            ),
            ("run.json", b"{}".to_vec()),
        ]);
        assert_eq!(
            db.import_run_archive(&bad_hash, &limits).unwrap_err().to_string(),
            "manifest hash mismatch"
        );

        // Existing profile MUST remain completely untouched after every rejected archive!
        assert_eq!(db.list()?, vec!["safe"]);
        Ok(())
    }
}
