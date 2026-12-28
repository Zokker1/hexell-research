use super::*;
use sha2::{Digest, Sha256};
fn digest(text: &str) -> String {
    format!("{:x}", Sha256::digest(text.as_bytes()))
}
impl Store {
    pub fn record_page(&mut self, run: &str, epoch: i64, page: &Value) -> Result<()> {
        let url = page["url"].as_str().ok_or("url")?;
        let hash = page["version"]
            .as_str()
            .filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
            .ok_or("version")?;
        let mime = page["mime"].as_str().ok_or("mime")?;
        let parts = page["fragments"].as_array().ok_or("not a page")?;
        let tx = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.query_row("SELECT 1 FROM runs WHERE id=? AND epoch=? AND json_extract(snapshot,'$.phase')='running'",params![run,epoch], |_|Ok(()))?;
        tx.execute(
            "INSERT OR IGNORE INTO sources VALUES(?,?)",
            params![run, url],
        )?;
        tx.execute("INSERT OR IGNORE INTO source_versions(run_id,url,hash,mime,origin_hint) VALUES(?,?,?,?,?)",params![run,url,hash,mime,page["origin_hint"].as_str()])?;
        for (i, p) in parts.iter().enumerate() {
            if p["paragraph"] != i + 1 || p["text"].as_str().is_none_or(|s| s.trim().is_empty()) {
                return Err("invalid fragment".into());
            }
            tx.execute(
                "INSERT INTO fragments VALUES(?,?,?,?,?) ON CONFLICT DO UPDATE SET digest=excluded.digest WHERE fragments.digest IS NULL",
                params![run, url, hash, i + 1,digest(p["text"].as_str().unwrap())],
            )?;
        }
        tx.commit()?;
        Ok(())
    }
    pub fn matches_fragment(
        &self,
        run: &str,
        url: &str,
        hash: &str,
        paragraph: u64,
        text: &str,
    ) -> Result<bool> {
        Ok(self.0.query_row("SELECT EXISTS(SELECT 1 FROM fragments WHERE run_id=? AND url=? AND hash=? AND paragraph=? AND digest=?)",params![run,url,hash,paragraph,digest(text)],|r|r.get(0))?)
    }
    pub fn has_locator(&self, run: &str, url: &str, hash: &str, paragraph: u64) -> Result<bool> {
        Ok(self.0.query_row("SELECT EXISTS(SELECT 1 FROM fragments WHERE run_id=? AND url=? AND hash=? AND paragraph=?)",params![run,url,hash,paragraph],|r|r.get(0))?)
    }
}
