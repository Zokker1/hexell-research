use super::*;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Cursor, Read, Write};
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

#[derive(Clone, Debug)]
pub struct ArchiveLimits {
    pub max_files: usize,
    pub max_file_bytes: u64,
    pub max_total_bytes: u64,
}

impl Default for ArchiveLimits {
    fn default() -> Self {
        Self {
            max_files: 64,
            // The pictures of the report are in the same file as the notes.
            max_file_bytes: 64 << 20,
            max_total_bytes: 96 << 20,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeleteReceipt {
    pub run_id: String,
    pub deleted_events: usize,
    pub deleted_memories: usize,
    pub note: String,
}

fn safe_member_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('/')
        && !name.starts_with('\\')
        && !name.contains('\\')
        && !name.contains(':')
        && !name.contains('\0')
        && !name.split('/').any(|seg| seg.is_empty() || seg == "." || seg == "..")
}

impl Store {
    /// Export a single run into a versioned ZIP backup with SHA-256 manifest.
    /// Raw unauthorized fulltext is never stored in `fragments` (only SHA-256 digests).
    /// Fails closed if any caller-supplied secret appears in the serialized payload.
    pub fn export_run_archive(&self, run_id: &str, secrets: &[&str]) -> Result<Vec<u8>> {
        let run_row: (i64, i64, i64, i64, String) = self.0.query_row(
            "SELECT rev, seq, epoch, goal_rev, snapshot FROM runs WHERE id=?",
            [run_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )?;

        let mut goals_q = self
            .0
            .prepare("SELECT goal_rev, objective FROM goals WHERE run_id=? ORDER BY goal_rev")?;
        let goals: Vec<Value> = goals_q
            .query_map([run_id], |r| {
                Ok(json!({"goal_rev": r.get::<_, i64>(0)?, "objective": r.get::<_, String>(1)?}))
            })?
            .collect::<rusqlite::Result<_>>()?;

        let mut ev_q = self.0.prepare(
            "SELECT seq, rev, command_id, request, payload, created FROM events WHERE run_id=? ORDER BY seq",
        )?;
        let events: Vec<Value> = ev_q
            .query_map([run_id], |r| {
                Ok(json!({
                    "seq": r.get::<_, i64>(0)?,
                    "rev": r.get::<_, i64>(1)?,
                    "command_id": r.get::<_, String>(2)?,
                    "request": r.get::<_, String>(3)?,
                    "payload": r.get::<_, String>(4)?,
                    "created": r.get::<_, String>(5)?,
                }))
            })?
            .collect::<rusqlite::Result<_>>()?;

        let mut src_q = self.0.prepare("SELECT url FROM sources WHERE run_id=? ORDER BY url")?;
        let sources: Vec<String> = src_q
            .query_map([run_id], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;

        let mut sv_q = self.0.prepare(
            "SELECT url, hash, mime, origin_hint, fetched FROM source_versions WHERE run_id=? ORDER BY url, hash",
        )?;
        let source_versions: Vec<Value> = sv_q
            .query_map([run_id], |r| {
                Ok(json!({
                    "url": r.get::<_, String>(0)?,
                    "hash": r.get::<_, String>(1)?,
                    "mime": r.get::<_, String>(2)?,
                    "origin_hint": r.get::<_, Option<String>>(3)?,
                    "fetched": r.get::<_, String>(4)?,
                }))
            })?
            .collect::<rusqlite::Result<_>>()?;

        let mut frag_q = self.0.prepare(
            "SELECT url, hash, paragraph, digest FROM fragments WHERE run_id=? ORDER BY url, hash, paragraph",
        )?;
        let fragments: Vec<Value> = frag_q
            .query_map([run_id], |r| {
                Ok(json!({
                    "url": r.get::<_, String>(0)?,
                    "hash": r.get::<_, String>(1)?,
                    "paragraph": r.get::<_, i64>(2)?,
                    "digest": r.get::<_, Option<String>>(3)?,
                }))
            })?
            .collect::<rusqlite::Result<_>>()?;

        let mut library_q = self.0.prepare(
            "SELECT goal_rev, kind, key, value FROM library WHERE run_id=? ORDER BY n",
        )?;
        let library: Vec<Value> = library_q
            .query_map([run_id], |r| {
                Ok(json!({
                    "goal_rev": r.get::<_, i64>(0)?,
                    "kind": r.get::<_, String>(1)?,
                    "key": r.get::<_, String>(2)?,
                    "value": r.get::<_, String>(3)?,
                }))
            })?
            .collect::<rusqlite::Result<_>>()?;

        let data_json = serde_json::to_vec_pretty(&json!({
            "run": {
                "id": run_id,
                "rev": run_row.0,
                "seq": run_row.1,
                "epoch": run_row.2,
                "goal_rev": run_row.3,
                "snapshot": run_row.4,
            },
            "goals": goals,
            "events": events,
            "sources": sources,
            "source_versions": source_versions,
            "fragments": fragments,
            "library": library,
        }))?;

        let text_check = String::from_utf8_lossy(&data_json);
        for s in secrets {
            if !s.is_empty() && text_check.contains(s) {
                return Err("secret detected in backup".into());
            }
        }

        let mut files = BTreeMap::new();
        files.insert(
            "run.json",
            json!({"size": data_json.len(), "sha256": sha256_hex(&data_json)}),
        );
        let manifest = serde_json::to_vec_pretty(&json!({
            "schema": 1,
            "run_id": run_id,
            "files": files,
        }))?;

        let buf = Cursor::new(Vec::new());
        let mut z = ZipWriter::new(buf);
        let opts = SimpleFileOptions::default();
        z.start_file("manifest.json", opts)?;
        z.write_all(&manifest)?;
        z.start_file("run.json", opts)?;
        z.write_all(&data_json)?;
        Ok(z.finish()?.into_inner())
    }

    /// Validate and atomically restore a single-run backup archive into this database.
    /// Rejects corrupt archives, path traversal, symlinks, zip bombs, duplicate entries,
    /// manifest mismatches, and unknown future schema versions without modifying the DB.
    pub fn import_run_archive(&mut self, zip_bytes: &[u8], limits: &ArchiveLimits) -> Result<String> {
        let mut archive = ZipArchive::new(Cursor::new(zip_bytes)).map_err(|_| "corrupt archive")?;
        if archive.len() > limits.max_files {
            return Err("too many archive entries".into());
        }

        let mut seen = BTreeSet::new();
        let mut extracted: BTreeMap<String, Vec<u8>> = BTreeMap::new();
        let mut total_bytes = 0u64;

        for i in 0..archive.len() {
            let file = archive.by_index(i).map_err(|_| "corrupt entry")?;
            let name = file.name().to_string();
            if !safe_member_name(&name) {
                return Err("unsafe archive path".into());
            }
            if file.is_dir() {
                return Err("unexpected directory".into());
            }
            if file.unix_mode().is_some_and(|m| (m & 0o170000) == 0o120000) {
                return Err("symlink rejected".into());
            }
            if !seen.insert(name.clone()) {
                return Err("duplicate archive entry".into());
            }
            let mut bytes = Vec::new();
            let mut limited = file.take(limits.max_file_bytes + 1);
            limited.read_to_end(&mut bytes)?;
            if bytes.len() as u64 > limits.max_file_bytes {
                return Err("archive file too large".into());
            }
            total_bytes = total_bytes
                .checked_add(bytes.len() as u64)
                .ok_or("archive size overflow")?;
            if total_bytes > limits.max_total_bytes {
                return Err("archive total too large".into());
            }
            extracted.insert(name, bytes);
        }

        let manifest_raw = extracted.remove("manifest.json").ok_or("missing manifest")?;
        let manifest: Value = serde_json::from_slice(&manifest_raw).map_err(|_| "invalid manifest")?;
        if manifest["schema"].as_u64() != Some(1) {
            return Err("unknown archive schema".into());
        }
        let run_id = manifest["run_id"]
            .as_str()
            .filter(|s| !s.is_empty())
            .ok_or("invalid run id")?
            .to_string();
        let files_map = manifest["files"].as_object().ok_or("invalid manifest files")?;
        if files_map.len() != extracted.len() {
            return Err("manifest file count mismatch".into());
        }
        for (fname, meta) in files_map {
            let content = extracted.get(fname).ok_or("missing listed file")?;
            if meta["size"].as_u64() != Some(content.len() as u64)
                || meta["sha256"].as_str() != Some(sha256_hex(content).as_str())
            {
                return Err("manifest hash mismatch".into());
            }
        }

        let data: Value = serde_json::from_slice(extracted.get("run.json").ok_or("missing run.json")?)
            .map_err(|_| "invalid run.json")?;
        if data["run"]["id"].as_str() != Some(run_id.as_str()) {
            return Err("run id mismatch".into());
        }

        // Atomic insert inside one IMMEDIATE transaction; rolls back completely on any error.
        let tx = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if tx
            .query_row("SELECT 1 FROM runs WHERE id=?", [&run_id], |_| Ok(()))
            .optional()?
            .is_some()
        {
            return Err("run already exists".into());
        }
        let r = &data["run"];
        tx.execute(
            "INSERT INTO runs(id,rev,seq,epoch,goal_rev,snapshot) VALUES(?,?,?,?,?,?)",
            params![
                run_id,
                r["rev"].as_i64().ok_or("rev")?,
                r["seq"].as_i64().ok_or("seq")?,
                r["epoch"].as_i64().ok_or("epoch")?,
                r["goal_rev"].as_i64().ok_or("goal_rev")?,
                r["snapshot"].as_str().ok_or("snapshot")?,
            ],
        )?;
        for g in data["goals"].as_array().ok_or("goals")? {
            tx.execute(
                "INSERT INTO goals(run_id,goal_rev,objective) VALUES(?,?,?)",
                params![
                    run_id,
                    g["goal_rev"].as_i64().ok_or("goal_rev")?,
                    g["objective"].as_str().ok_or("objective")?,
                ],
            )?;
        }
        for e in data["events"].as_array().ok_or("events")? {
            tx.execute(
                "INSERT INTO events(run_id,seq,rev,command_id,request,payload,created) VALUES(?,?,?,?,?,?,?)",
                params![
                    run_id,
                    e["seq"].as_i64().ok_or("seq")?,
                    e["rev"].as_i64().ok_or("rev")?,
                    e["command_id"].as_str().ok_or("command_id")?,
                    e["request"].as_str().ok_or("request")?,
                    e["payload"].as_str().ok_or("payload")?,
                    e["created"].as_str().ok_or("created")?,
                ],
            )?;
        }
        if let Some(srcs) = data["sources"].as_array() {
            for u in srcs.iter().filter_map(|v| v.as_str()) {
                tx.execute("INSERT INTO sources(run_id,url) VALUES(?,?)", params![run_id, u])?;
            }
        }
        if let Some(svs) = data["source_versions"].as_array() {
            for sv in svs {
                tx.execute(
                    "INSERT INTO source_versions(run_id,url,hash,mime,origin_hint,fetched) VALUES(?,?,?,?,?,?)",
                    params![
                        run_id,
                        sv["url"].as_str().ok_or("url")?,
                        sv["hash"].as_str().ok_or("hash")?,
                        sv["mime"].as_str().ok_or("mime")?,
                        sv["origin_hint"].as_str(),
                        sv["fetched"].as_str().ok_or("fetched")?,
                    ],
                )?;
            }
        }
        if let Some(frags) = data["fragments"].as_array() {
            for f in frags {
                tx.execute(
                    "INSERT INTO fragments(run_id,url,hash,paragraph,digest) VALUES(?,?,?,?,?)",
                    params![
                        run_id,
                        f["url"].as_str().ok_or("url")?,
                        f["hash"].as_str().ok_or("hash")?,
                        f["paragraph"].as_i64().ok_or("paragraph")?,
                        f["digest"].as_str(),
                    ],
                )?;
            }
        }
        // In backups made before the working memory the field does not exist.
        for v in data["library"].as_array().into_iter().flatten() {
            tx.execute(
                "INSERT INTO library(run_id,goal_rev,kind,key,value) VALUES(?,?,?,?,?)",
                params![
                    run_id,
                    v["goal_rev"].as_i64().ok_or("goal_rev")?,
                    v["kind"].as_str().ok_or("kind")?,
                    v["key"].as_str().ok_or("key")?,
                    v["value"].as_str().ok_or("value")?,
                ],
            )?;
        }
        tx.commit()?;
        Ok(run_id)
    }

    /// Delete one run and all derived DB records (including FTS5 memory index via trigger).
    /// Fails closed unless `confirmation` EXACTLY equals `run_id`.
    pub fn delete_run_confirmed(&mut self, run_id: &str, confirmation: &str) -> Result<DeleteReceipt> {
        if run_id.trim().is_empty() || confirmation != run_id {
            return Err("confirmation mismatch".into());
        }
        let tx = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if tx
            .query_row("SELECT 1 FROM runs WHERE id=?", [run_id], |_| Ok(()))
            .optional()?
            .is_none()
        {
            return Err("missing run".into());
        }
        let deleted_memories = tx.execute("DELETE FROM memories WHERE run_id=?", [run_id])?;
        tx.execute("DELETE FROM library WHERE run_id=?", [run_id])?;
        tx.execute("DELETE FROM fragments WHERE run_id=?", [run_id])?;
        tx.execute("DELETE FROM source_versions WHERE run_id=?", [run_id])?;
        tx.execute("DELETE FROM sources WHERE run_id=?", [run_id])?;
        tx.execute("DELETE FROM ledger WHERE run_id=?", [run_id])?;
        tx.execute("DELETE FROM attempts WHERE run_id=?", [run_id])?;
        tx.execute("DELETE FROM budgets WHERE run_id=?", [run_id])?;
        let deleted_events = tx.execute("DELETE FROM events WHERE run_id=?", [run_id])?;
        tx.execute("DELETE FROM goals WHERE run_id=?", [run_id])?;
        tx.execute("DELETE FROM runs WHERE id=?", [run_id])?;
        tx.commit()?;
        Ok(DeleteReceipt {
            run_id: run_id.to_string(),
            deleted_events,
            deleted_memories,
            note: "Tutkimus ja sen hakuindeksi poistettiin. Erilliset viennit ja varmuuskopiot säilyvät levyllä.".into(),
        })
    }
}
