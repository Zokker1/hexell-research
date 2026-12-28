//! The comparison arms of the benchmark bench (docs/EVALUATION.md, decision D51).
//!
//! A: a direct answer from the same model without a search.
//! B: a simple search. The model words at most three searches, the same free databases as in Hexell
//! return the hits, at most the first 12 are read with the application's own reader and the model writes the report
//! with one call. No plan, screening, rounds, notes or check.
//!
//! Both use the same service layer (`Services`) as Hexell, so the model call, the pacing of a free model,
//! the database searches and the page reader are the same. Key points or key works are never given here.
use hexel_engine::research::{Busy, Call, Services};
use hexel_providers::adapters::Usage;
use hexel_tools::health::Registry;
use hexel_tools::science::{Connector, ARXIV, LITERATURE};
use serde_json::{json, Value};
use std::sync::atomic::AtomicBool;
use std::time::Instant;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

/// At most this many hits are read.
pub const READ: usize = 12;
/// At most this many characters of a source's text are given to the writer.
pub const CLIP: usize = 6_000;
/// Searches at most.
pub const QUERIES: usize = 3;

#[derive(Default, Debug)]
pub struct Tally {
    pub calls: u32,
    pub usage: Usage,
    /// The time waited because of an overload.
    pub waited_s: u64,
}
impl Tally {
    fn add(&mut self, u: Usage) {
        self.calls += 1;
        self.usage.input += u.input;
        self.usage.output += u.output;
        self.usage.cached += u.cached;
    }
}

/// One model call. In an overload we wait as in the application, at most about an hour in total.
pub fn ask<S: Services>(s: &mut S, call: &Call<'_>, tally: &mut Tally) -> Result<String> {
    let started = Instant::now();
    let mut backoff = 30u64;
    loop {
        match s.call(call, &AtomicBool::new(false)) {
            Ok((text, used)) => {
                tally.add(used);
                return Ok(text);
            }
            Err(e) => {
                let Some(busy) = e.downcast_ref::<Busy>() else {
                    return Err(e.to_string().into());
                };
                let wait = busy.wait_s.unwrap_or(backoff).clamp(1, 300);
                if started.elapsed().as_secs() + wait > 3_600 {
                    return Err("the model service was congested for about an hour".into());
                }
                tally.waited_s += wait;
                std::thread::sleep(s.second() * wait as u32);
                backoff = (backoff * 2).min(300);
            }
        }
    }
}

/// Arm A.
pub fn direct<S: Services>(s: &mut S, model: &str, prompt_a: &str, question: &str, max_tokens: u32, tally: &mut Tally) -> Result<String> {
    let prompt = json!(format!("{prompt_a}{question}"));
    ask(s, &Call { model, role: "writer", system: "Olet huolellinen tutkija.", prompt: &prompt, json: false, think: false, effort: None, max_tokens }, tally)
}

fn clip(s: &str, most: usize) -> String {
    match s.char_indices().nth(most) {
        Some((i, _)) => format!("{}…", &s[..i]),
        None => s.to_string(),
    }
}

/// The search phrases from the model's JSON response. A missing or empty list is an error, not a guessed search.
pub fn queries(reply: &str) -> Result<Vec<String>> {
    let start = reply.find('{').ok_or("no search phrases were received")?;
    let end = reply.rfind('}').ok_or("no search phrases were received")?;
    let v: Value = serde_json::from_str(&reply[start..=end])?;
    let list: Vec<String> = v["haut"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(|q| q.trim().to_string())
        .filter(|q| !q.is_empty())
        .take(QUERIES)
        .collect();
    if list.is_empty() {
        return Err("no search phrases were received".into());
    }
    Ok(list)
}

/// Arm B. Returns the report and the material of the funnel in the same form as what is extracted from Hexell's test profile.
pub fn simple<S: Services>(s: &mut S, model: &str, question: &str, max_tokens: u32, tally: &mut Tally) -> Result<(String, Value)> {
    let ask_queries = json!({
        "tehtava": "Muotoile enintään kolme lyhyttä englanninkielistä hakulausetta, joilla tieteellisistä tietokannoista löytyvät tähän kysymykseen vastaavat tutkimukset. Vastaa JSON-muodossa {\"haut\": [\"...\"]}.",
        "kysymys": question
    });
    let reply = ask(s, &Call { model, role: "planner", system: "Olet huolellinen tutkija. Vastaa vain JSON-objektilla.", prompt: &ask_queries, json: true, think: false, effort: None, max_tokens: 1_000 }, tally)?;
    let list = queries(&reply)?;
    let from: Vec<Connector> = LITERATURE.into_iter().chain([ARXIV]).collect();
    let (mut hits, mut log) = (Vec::<Value>::new(), Vec::<Value>::new());
    for q in &list {
        let papers = s.papers(q, &from);
        let trials = s.health(Registry::Trials, q);
        for (name, result) in [("tiede", papers), ("terveys", trials)] {
            match result {
                Ok(list) => {
                    hits.extend(list);
                    log.push(json!({"haku": q, "palvelu": name, "tila": "ok"}));
                }
                Err(e) => log.push(json!({"haku": q, "palvelu": name, "tila": "failed", "syy": e.to_string()})),
            }
        }
    }
    // The same address only once, the databases' own order is kept.
    let mut seen = std::collections::BTreeSet::new();
    hits.retain(|c| c["url"].as_str().is_some_and(|u| seen.insert(u.to_string())));
    let mut sources = Vec::new();
    let mut pages = Vec::new();
    for c in hits.iter().take(READ) {
        let url = c["url"].as_str().unwrap_or_default().to_string();
        let title = c["title"].as_str().unwrap_or_default().to_string();
        let read = hexel_policy::WebUrl::parse(&url)
            .map_err(|e| e.to_string())
            .and_then(|u| {
                s.turn(&u, &AtomicBool::new(false)).map_err(|e| e.to_string())?;
                s.read(u).map_err(|e| e.to_string())
            })
            .and_then(|(u, mime, bytes)| {
                let text = String::from_utf8_lossy(&bytes).to_string();
                hexel_tools::web::parse(&u, &mime, &text).map_err(|e| e.to_string())
            });
        let (status, text, why) = match read {
            Ok(page) => {
                let text: Vec<&str> = page["fragments"].as_array().into_iter().flatten().filter_map(|f| f["text"].as_str()).collect();
                if text.is_empty() {
                    ("failed", String::new(), Some("empty page".to_string()))
                } else {
                    ("read", text.join("\n"), None)
                }
            }
            Err(e) => ("failed", String::new(), Some(e)),
        };
        let about = c["snippet"].as_str().unwrap_or_default();
        sources.push(json!({"n": sources.len() + 1, "otsikko": title, "osoite": url, "teksti": if status == "read" { clip(&text, CLIP) } else { clip(about, 600) }}));
        pages.push(json!({"url": url, "tila": status, "otsikko": title, "doi": c["doi"], "syy": why}));
    }
    if sources.is_empty() {
        return Err("the searches returned no sources".into());
    }
    let write = json!({
        "tehtava": "Kirjoita perusteellinen suomenkielinen tutkimusraportti kysymykseen käyttäen vain alla olevia lähteitä. Merkitse viitteet tekstiin lähteen numerolla muodossa [n]. Kerro, mikä on epävarmaa. Älä kirjoita lähdeluetteloa, se lisätään automaattisesti.",
        "kysymys": question,
        "lahteet": sources
    });
    let body = ask(s, &Call { model, role: "writer", system: "Olet huolellinen tutkija.", prompt: &write, json: false, think: false, effort: None, max_tokens }, tally)?;
    let mut report = body.trim_end().to_string();
    report.push_str("\n\n## Lähdeluettelo\n\n");
    for (i, c) in hits.iter().take(READ).enumerate() {
        let doi = c["doi"].as_str().map(|d| format!(" https://doi.org/{d}")).unwrap_or_default();
        report.push_str(&format!("[{}] {}. {}{}\n", i + 1, c["title"].as_str().unwrap_or_default(), c["url"].as_str().unwrap_or_default(), doi));
    }
    let material = json!({
        "osumat": hits.iter().map(|c| json!({"url": c["url"], "otsikko": c["title"], "doi": c["doi"]})).collect::<Vec<_>>(),
        "doit": [],
        "karsitut": [],
        "sivuseikat": [],
        "sivut": pages,
        "muistiinpanot": [],
        "haut": log,
    });
    Ok((report, material))
}

/// The costs in dollars from prices that are dollars × 10¹² per token.
pub fn cost_usd(usage: Usage, input: i64, output: i64, cached: Option<i64>) -> f64 {
    let fresh = (usage.input - usage.cached).max(0) as f64 * input as f64;
    let hit = usage.cached as f64 * cached.unwrap_or(input) as f64;
    (fresh + hit + usage.output as f64 * output as f64) / 1e12
}

/// How long it took.
pub fn seconds(since: Instant) -> u64 {
    since.elapsed().as_secs()
}

#[cfg(test)]
mod tests {
    use super::*;
    use hexel_policy::WebUrl;
    use std::sync::atomic::Ordering::SeqCst;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    #[derive(Clone, Default)]
    struct Fake {
        log: Arc<Mutex<Vec<String>>>,
        busy_once: Arc<AtomicBool>,
    }
    impl Fake {
        fn note(&self, s: String) {
            self.log.lock().unwrap().push(s);
        }
        fn lines(&self) -> Vec<String> {
            self.log.lock().unwrap().clone()
        }
    }
    impl Services for Fake {
        fn ready(&self) -> bool {
            true
        }
        fn model(&mut self, _: &str, _: &str, _: &Value, _: &AtomicBool) -> Result<(String, i64)> {
            Err("vain call".into())
        }
        fn second(&self) -> Duration {
            Duration::from_millis(1)
        }
        fn call(&mut self, a: &Call<'_>, _: &AtomicBool) -> Result<(String, Usage)> {
            if self.busy_once.swap(false, SeqCst) {
                return Err(Box::new(Busy { wait_s: Some(2) }));
            }
            let p = a.prompt.to_string();
            // The evaluator's material must never end up with the model.
            assert!(!p.contains("keskeiset") && !p.contains("perusteokset"));
            self.note(format!("malli:{}:{}", a.role, a.json));
            let usage = Usage { input: 100, output: 50, cached: 20 };
            if a.json {
                return Ok((r#"{"haut": ["vitamin d infection", "  ", "vitamin d trial", "extra", "liikaa"]}"#.into(), usage));
            }
            if a.prompt["lahteet"].is_array() {
                let n = a.prompt["lahteet"].as_array().unwrap().len();
                return Ok((format!("Raportti {n} lähteestä [1]."), usage));
            }
            Ok(("Suora vastaus [1].".into(), usage))
        }
        fn search(&mut self, _: &str) -> hexel_policy::Result<(u16, Value)> {
            panic!("the simple search does not use the paid web search")
        }
        fn papers(&mut self, q: &str, from: &[Connector]) -> hexel_policy::Result<Vec<Value>> {
            assert_eq!(from.len(), 3);
            self.note(format!("tiede:{q}"));
            Ok((0..6).map(|i| json!({"url": format!("https://example.org/{}/{i}", q.replace(' ', "-")), "title": format!("{q} {i}"), "snippet": "tiivis", "doi": format!("10.1/{i}")})).chain([json!({"url": "https://example.org/sama", "title": "sama"})]).collect())
        }
        fn health(&mut self, _: Registry, q: &str) -> hexel_policy::Result<Vec<Value>> {
            self.note(format!("terveys:{q}"));
            Err("429")
        }
        fn read(&mut self, url: WebUrl) -> hexel_policy::Result<(WebUrl, String, Vec<u8>)> {
            self.note("luku".into());
            if url.as_str().ends_with("/2") {
                return Err("403");
            }
            Ok((url, "text/html".into(), "<html><body><p>Tutkimuksen tulos on selvä ja riittävän pitkä kappale luettavaksi.</p></body></html>".as_bytes().to_vec()))
        }
    }

    #[test]
    fn simple_search_does_only_the_promised_steps() {
        let mut s = Fake::default();
        let mut t = Tally::default();
        let (report, material) = simple(&mut s, "a/b:free", "Auttaako D-vitamiini?", 4_000, &mut t).unwrap();
        let log = s.lines();
        // Two model calls: the searches and the writing. No plan, screening or check.
        assert_eq!(log.iter().filter(|l| l.starts_with("malli")).cloned().collect::<Vec<_>>(), ["malli:planner:true", "malli:writer:false"]);
        // An empty search is rejected, and there are at most three searches.
        assert_eq!(log.iter().filter(|l| l.starts_with("tiede")).count(), 3);
        assert_eq!(log.iter().filter(|l| l.starts_with("terveys")).count(), 3);
        assert_eq!(log.iter().filter(|l| *l == "luku").count(), READ);
        assert!(report.starts_with("Raportti 12 lähteestä [1]."));
        assert_eq!(report.matches("\n[").count(), READ);
        assert!(report.contains("https://doi.org/10.1/0"));
        // The same address only once.
        assert_eq!(material["osumat"].as_array().unwrap().len(), 3 * 6 + 1);
        let pages = material["sivut"].as_array().unwrap();
        assert_eq!(pages.len(), READ);
        assert!(pages.iter().any(|p| p["tila"] == "failed") && pages.iter().any(|p| p["tila"] == "read"));
        assert!(material["haut"].as_array().unwrap().iter().any(|h| h["tila"] == "failed"));
        assert_eq!((t.calls, t.usage.input, t.usage.output, t.usage.cached), (2, 200, 100, 40));
    }

    #[test]
    fn direct_answer_is_one_call_and_waits_out_congestion() {
        let mut s = Fake::default();
        s.busy_once.store(true, SeqCst);
        let mut t = Tally::default();
        let text = direct(&mut s, "a/b:free", "Kirjoita: ", "Kysymys?", 4_000, &mut t).unwrap();
        assert_eq!(text, "Suora vastaus [1].");
        assert_eq!((t.calls, t.waited_s), (1, 2));
        assert!(s.lines().iter().all(|l| !l.starts_with("tiede") && l != "luku"));
    }

    #[test]
    fn missing_queries_are_an_error_not_a_guess() {
        assert!(queries("ei JSONia").is_err());
        assert!(queries(r#"{"haut": []}"#).is_err());
        assert_eq!(queries(r#"vastaus: {"haut": ["a", "b"]}"#).unwrap(), ["a", "b"]);
    }

    #[test]
    fn cost_counts_cached_input_at_its_own_price() {
        let u = Usage { input: 1_000_000, output: 500_000, cached: 400_000 };
        // $0.27 / M input, $0.07 / M cache, $1.10 / M output.
        let c = cost_usd(u, 270_000, 1_100_000, Some(70_000));
        assert!((c - (0.6 * 0.27 + 0.4 * 0.07 + 0.5 * 1.10)).abs() < 1e-9, "{c}");
        assert_eq!(cost_usd(u, 0, 0, None), 0.0);
    }
}
