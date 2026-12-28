pub mod data;
pub mod health;
pub mod mcp;
pub mod science;
pub mod web;
use hexel_policy::{Result, WebUrl};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Right {
    Local,
    PublicWeb,
    Search,
    Archive,
    Science,
    Health,
    Data,
    Market,
    Browser,
    Mcp,
}
pub struct Tool {
    pub name: &'static str,
    pub description: &'static str,
    right: Right,
    arg: &'static str,
}
const REGISTRY: [Tool; 33] = [
    Tool {
        name: "web.search",
        description: "Hae lähdevihjeitä verkosta",
        right: Right::Search,
        arg: "query",
    },
    Tool {
        name: "web.archive",
        description: "Etsi arkistoversio",
        right: Right::Archive,
        arg: "url",
    },
    Tool {
        name: "text.count",
        description: "Laske tekstin sanojen määrä",
        right: Right::Local,
        arg: "text",
    },
    Tool {
        name: "web.read",
        description: "Lue julkinen HTTPS-sivu",
        right: Right::PublicWeb,
        arg: "url",
    },
    Tool {
        name: "science.openalex",
        description: "Hae julkaisuja ja viittausverkko OpenAlexista",
        right: Right::Science,
        arg: "query",
    },
    Tool {
        name: "science.crossref",
        description: "Hae metatiedot, viitteet sekä korjaus- ja Retraction Watch -tiedot Crossrefistä",
        right: Right::Science,
        arg: "query",
    },
    Tool {
        name: "science.semantic_scholar",
        description: "Hae julkaisuja ja viittaussuhteita Semantic Scholarista",
        right: Right::Science,
        arg: "query",
    },
    Tool {
        name: "science.arxiv",
        description: "Hae preprint-julkaisuja ja versioita arXivista",
        right: Right::Science,
        arg: "query",
    },
    Tool {
        name: "science.pubmed",
        description: "Hae biolääketieteellisiä julkaisuja ja takaisinvetotietoja PubMedistä",
        right: Right::Science,
        arg: "query",
    },
    Tool {
        name: "science.europe_pmc",
        description: "Hae julkaisuja, avoimen saatavuuden tila ja korjauksia Europe PMC:stä",
        right: Right::Science,
        arg: "query",
    },
    Tool {
        name: "science.unpaywall",
        description: "Tarkista DOI-kohtainen avoin saatavuus Unpaywallista (vaatii sähköpostin)",
        right: Right::Science,
        arg: "query",
    },
    Tool {
        name: "science.datacite",
        description: "Hae aineisto-DOI:t ja versiosuhteet DataCitesta",
        right: Right::Science,
        arg: "query",
    },
    Tool {
        name: "science.zenodo",
        description: "Hae aineistot, versiot ja concept-DOI Zenodosta",
        right: Right::Science,
        arg: "query",
    },
    Tool {
        name: "health.trials",
        description: "Hae kliinisiä kokeita ja niiden tuloksia ClinicalTrials.gov-rekisteristä",
        right: Right::Health,
        arg: "query",
    },
    Tool {
        name: "health.drugs",
        description: "Hae lääkkeen virallinen valmisteseloste openFDA:sta ja DailyMedistä",
        right: Right::Health,
        arg: "query",
    },
    Tool {
        name: "health.supplements",
        description: "Hae ravintolisien pakkausmerkinnät NIH DSLD:stä ja haittailmoitukset openFDA:sta",
        right: Right::Health,
        arg: "query",
    },
    Tool {
        name: "data.statfin",
        description: "Hae Tilastokeskuksen PxWeb-taulukoiden metatiedot ja tilastoluvut",
        right: Right::Data,
        arg: "query",
    },
    Tool {
        name: "data.eurostat",
        description: "Hae Eurostatin JSON-stat-metatiedot ja aikasarjat",
        right: Right::Data,
        arg: "query",
    },
    Tool {
        name: "data.world_bank",
        description: "Hae World Bank -indikaattorit ja havainnot",
        right: Right::Data,
        arg: "query",
    },
    Tool {
        name: "data.oecd",
        description: "Hae OECD SDMX -rakenne ja tilastohavainnot",
        right: Right::Data,
        arg: "query",
    },
    Tool {
        name: "data.fred",
        description: "Hae FRED-sarjan metatiedot ja havainnot (vaatii API-avaimen)",
        right: Right::Data,
        arg: "query",
    },
    Tool {
        name: "data.owid",
        description: "Hae Our World in Data -metatiedot ja CSV-havainnot",
        right: Right::Data,
        arg: "query",
    },
    Tool {
        name: "data.avoindata",
        description: "Hae Avoindata.fi CKAN -aineistojen metatiedot erillään latauksesta",
        right: Right::Data,
        arg: "query",
    },
    Tool {
        name: "data.huggingface",
        description: "Hae Hugging Face Datasets -metatiedot erillään latauksesta",
        right: Right::Data,
        arg: "query",
    },
    Tool {
        name: "data.kaggle",
        description: "Hae Kaggle-aineistojen metatiedot (vaatii tunnistautumisen)",
        right: Right::Data,
        arg: "query",
    },
    Tool {
        name: "market.github",
        description: "Hae GitHub-repositoriot, julkaisut, issues ja PR-koonnit ilman henkilötietoja",
        right: Right::Market,
        arg: "query",
    },
    Tool {
        name: "market.npm",
        description: "Hae npm-paketin metatiedot, versiot ja julkaisut",
        right: Right::Market,
        arg: "query",
    },
    Tool {
        name: "market.pypi",
        description: "Hae PyPI-paketin metatiedot ja versiohistoria",
        right: Right::Market,
        arg: "query",
    },
    Tool {
        name: "market.hacker_news",
        description: "Hae Hacker News -keskusteluiden tunnisteet ja koonnit ilman henkilötietoja",
        right: Right::Market,
        arg: "query",
    },
    Tool {
        name: "market.stack_exchange",
        description: "Hae Stack Exchange -kysymysten tunnisteet ja koonnit ilman henkilötietoja",
        right: Right::Market,
        arg: "query",
    },
    Tool {
        name: "market.reddit",
        description: "Hae luvallisen Reddit OAuth API:n koonnit ilman henkilötietoja",
        right: Right::Market,
        arg: "query",
    },
    Tool {
        name: "browser.read",
        description: "Lue dynaaminen sivu eristetyssä Playwright-kontekstissa (oletuksena pois)",
        right: Right::Browser,
        arg: "url",
    },
    Tool {
        name: "mcp.call",
        description: "Kutsu käyttäjän hyväksymää MCP-työkalua (oletuksena pois)",
        right: Right::Mcp,
        arg: "tool",
    },
];
pub struct Context<'a> {
    pub run: &'a str,
    pub epoch: u64,
    pub rights: &'a [Right],
    pub cancelled: &'a AtomicBool,
}
impl Context<'_> {
    pub fn search(&self, term: &str) -> Vec<Value> {
        REGISTRY
            .iter()
            .filter(|t| {
                self.rights.contains(&t.right)
                    && format!("{} {}", t.name, t.description)
                        .to_lowercase()
                        .contains(&term.to_lowercase())
            })
            .filter_map(|t| self.describe(t.name).ok())
            .collect()
    }
    fn tool(&self, name: &str) -> Result<&Tool> {
        REGISTRY
            .iter()
            .find(|t| t.name == name && self.rights.contains(&t.right))
            .ok_or("denied")
    }
    pub fn describe(&self, name: &str) -> Result<Value> {
        let t = self.tool(name)?;
        if let Some(conn) = science::Connector::from_tool_name(t.name) {
            let offline = std::env::var_os("HEXEL_OFFLINE").is_some();
            return Ok(conn.capability(offline, false));
        }
        if let Some(conn) = data::Connector::from_tool_name(t.name) {
            let offline = std::env::var_os("HEXEL_OFFLINE").is_some();
            return Ok(conn.capability(offline, false));
        }
        Ok(
            json!({"name":t.name,"description":t.description,"version":1,"network":t.right!=Right::Local,"parameters":{"type":"object","properties":{(t.arg):{"type":"string","minLength":1}},"required":[t.arg],"additionalProperties":false},"output":"observation","cancellable":true,"cost":if t.right==Right::Search{"one_search"}else{"local"},"storage":"none"}),
        )
    }
    pub fn research(
        &self,
        db: &mut hexel_storage::Store,
        id: &str,
        price: Option<i64>,
        name: &str,
        args: &Value,
    ) -> Result<Value> {
        if name == "web.search" {
            return self.web_search(db, id, price, args, |q| hexel_providers::search::Engine::default().search(q));
        }
        let result = self.execute(self.run, self.epoch, name, args)?;
        if name == "web.read" {
            db.record_page(self.run, self.epoch as i64, &result["data"])
                .map_err(|_| "source rejected")?
        }
        Ok(result)
    }
    /// A free publication search for a study run. The results are hints for reading, not evidence.
    pub fn literature(&self, query: &str, from: &[science::Connector], send: impl FnOnce(&str) -> Result<Vec<Value>>) -> Result<Vec<Value>> {
        for c in from {
            self.tool(c.tool_name())?;
        }
        if self.cancelled.load(Ordering::Acquire) {
            return Err("cancelled");
        }
        send(query)
    }
    /// A free search in an open health database. The results are hints for reading, not evidence.
    pub fn health(&self, registry: health::Registry, query: &str, send: impl FnOnce(&str) -> Result<Vec<Value>>) -> Result<Vec<Value>> {
        self.tool(registry.tool_name())?;
        if self.cancelled.load(Ordering::Acquire) {
            return Err("cancelled");
        }
        send(query)
    }
    pub fn web_search(
        &self,
        db: &mut hexel_storage::Store,
        id: &str,
        price: Option<i64>,
        args: &Value,
        send: impl FnOnce(&str) -> Result<(u16, Value)>,
    ) -> Result<Value> {
        Ok(self.web_search_candidates(db, id, price, args, send)?.0)
    }
    /// Like `web_search`, but returns separately the temporary candidates (title, URL, excerpt, age)
    /// for prioritising in memory. The candidates are not stored in the database or used as proof.
    pub fn web_search_candidates(
        &self,
        db: &mut hexel_storage::Store,
        id: &str,
        price: Option<i64>,
        args: &Value,
        send: impl FnOnce(&str) -> Result<(u16, Value)>,
    ) -> Result<(Value, Vec<Value>)> {
        self.tool("web.search")?;
        let query = args["query"]
            .as_str()
            .filter(|q| !q.trim().is_empty() && args.as_object().is_some_and(|o| o.len() == 1))
            .ok_or("invalid")?;
        if self.cancelled.load(Ordering::Acquire) {
            return Err("cancelled");
        }
        db.reserve(self.run, id, self.epoch as i64, price, true, "web.search")
            .map_err(|_| "reservation denied")?;
        if !db.send_once(self.run, id).map_err(|_| "storage")? {
            return Err("stale");
        }
        let response = send(query);
        let usage = if matches!(response, Ok((200, _))) {
            price
        } else {
            None
        };
        let current = db.reconcile(self.run, id, usage).map_err(|_| "billing")?;
        let (status, body) = response?;
        let hints = web::search(status, &body)?;
        let candidates = web::search_candidates(status, &body).unwrap_or_default();
        if !current || self.cancelled.load(Ordering::Acquire) {
            return Err("stale");
        }
        Ok((
            json!({"status":"success","tool":"web.search","data":{"hints":hints,"trust":"untrusted"}}),
            candidates,
        ))
    }
    pub fn execute(&self, run: &str, epoch: u64, name: &str, args: &Value) -> Result<Value> {
        if run != self.run || epoch != self.epoch {
            return Err("stale");
        }
        if self.cancelled.load(Ordering::Acquire) {
            return Err("cancelled");
        }
        let t = self.tool(name)?;
        let map = args.as_object().ok_or("invalid")?;
        if let Some(conn) = science::Connector::from_tool_name(name) {
            if !map
                .keys()
                .all(|k| matches!(k.as_str(), "query" | "cursor" | "email"))
            {
                return Err("invalid");
            }
            let query = map
                .get("query")
                .and_then(|a| a.as_str())
                .filter(|a| !a.trim().is_empty())
                .ok_or("invalid")?;
            let cursor = match map.get("cursor") {
                None => None,
                Some(v) => Some(v.as_str().filter(|s| !s.trim().is_empty()).ok_or("invalid")?),
            };
            let email = match map.get("email") {
                None => None,
                Some(v) => Some(v.as_str().filter(|s| !s.trim().is_empty()).ok_or("invalid")?),
            };
            let page = science::fetch_page(conn, query, cursor, email, self.cancelled)?;
            if self.cancelled.load(Ordering::Acquire) {
                return Err("cancelled");
            }
            return Ok(json!({"status":"success","tool":name,"data":page.to_json()}));
        }
        if let Some(conn) = data::Connector::from_tool_name(name) {
            if !map
                .keys()
                .all(|k| matches!(k.as_str(), "query" | "mode" | "cursor" | "table_id"))
            {
                return Err("invalid");
            }
            let query = map
                .get("query")
                .and_then(|a| a.as_str())
                .filter(|a| !a.trim().is_empty())
                .ok_or("invalid")?;
            let mode = match map.get("mode") {
                None => data::Mode::Metadata,
                Some(v) => data::Mode::parse(v.as_str().ok_or("invalid")?)?,
            };
            let cursor = match map.get("cursor") {
                None => None,
                Some(v) => Some(v.as_str().filter(|s| !s.trim().is_empty()).ok_or("invalid")?),
            };
            let page = data::fetch_page(
                conn,
                mode,
                query,
                cursor,
                data::AuthOptions::default(),
                self.cancelled,
            )?;
            if self.cancelled.load(Ordering::Acquire) {
                return Err("cancelled");
            }
            return Ok(json!({"status":"success","tool":name,"data":page.to_json()}));
        }
        if map.len() != 1 {
            return Err("invalid");
        }
        let arg = map
            .get(t.arg)
            .and_then(|a| a.as_str())
            .filter(|a| !a.trim().is_empty())
            .ok_or("invalid")?;
        let data = match name {
            "text.count" => json!({"words":arg.split_whitespace().count()}),
            "web.read" => {
                let (url, mime, bytes) =
                    hexel_policy::fetch(WebUrl::parse(arg).map_err(|_| "url")?, self.cancelled)?;
                web::parse(
                    &url,
                    &mime,
                    std::str::from_utf8(&bytes).map_err(|_| "encoding")?,
                )?
            }
            "web.archive" => {
                let url = WebUrl::parse(arg).map_err(|_| "url")?;
                if url.scheme() != "https"
                    || url.domain().is_none()
                    || url.password().is_some()
                    || !url.username().is_empty()
                {
                    return Err("url");
                }
                let (_, _, bytes) = hexel_policy::fetch(web::archive(&url), self.cancelled)?;
                json!({"hint":web::archive_result(&serde_json::from_slice(&bytes).map_err(|_|"invalid archive")?)?})
            }
            "web.search" => return Err("reservation required"),
            "health.trials" | "health.drugs" | "health.supplements" => {
                let registry = health::Registry::ALL.into_iter().find(|r| r.tool_name() == name).ok_or("unavailable")?;
                json!({"hints":health::search(registry, arg, self.cancelled)?,"trust":"untrusted"})
            }
            _ => return Err("unavailable"),
        };
        if self.cancelled.load(Ordering::Acquire) {
            return Err("cancelled");
        }
        if !data.is_object() {
            return Err("invalid result");
        }
        Ok(json!({"status":"success","tool":name,"data":data}))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn database() -> hexel_storage::Store {
        let mut db = hexel_storage::Store::open(std::path::Path::new(":memory:")).unwrap();
        db.commit(
            "r",
            "init",
            0,
            &json!({}),
            &json!({"rev":1,"goal_rev":1,"objective":"demo","epoch":2,"phase":"running"}),
        )
        .unwrap();
        db.budget(
            "r",
            hexel_storage::billing::Budget {
                currency: "EUR",
                price_version: "test",
                limit: Some(100),
                searches: Some(3),
            },
        )
        .unwrap();
        db
    }
    #[test]
    fn search() {
        let mut db = database();
        let flag = AtomicBool::new(false);
        let c = Context {
            rights: &[Right::Search],
            ..ctx(&flag)
        };
        let mut ask = |id, code, body| {
            c.web_search(&mut db, id, Some(5), &json!({"query":"kysymys"}), |q| {
                assert_eq!(q, "kysymys");
                Ok((code, body))
            })
        };
        assert_eq!(
            ask("a", 200, json!({"query":{}})).unwrap()["data"]["hints"],
            json!([])
        );
        assert_eq!(ask("b", 429, Value::Null), Err("quota"));
        // A rejected key and a full quota are separated from a failure that may pass.
        assert_eq!(web::search(401, &Value::Null), Err("search key"));
        assert_eq!([432, 433].map(|code| web::search(code, &Value::Null)), [Err("search limit"), Err("search limit")]);
        assert_eq!(web::search(500, &Value::Null), Err("search failed"));
        assert_eq!(
            ask(
                "c",
                200,
                json!({"web":{"results":[{"url":"https://example.org/a#part"}]}})
            )
            .unwrap()["data"]["hints"],
            json!(["https://example.org/a"])
        );
        assert_eq!(ask("d", 200, json!({})), Err("reservation denied"));
        db.reserve("r", "model", 2, Some(85), false, "other")
            .unwrap();
        assert!(db.reserve("r", "over", 2, Some(1), false, "other").is_err());
    }
    #[test]
    fn read() {
        let mut db = database();
        let url = WebUrl::parse("https://example.org/story").unwrap();
        let a = web::parse(
            &url,
            "text/html",
            "<article><p>Alku</p><p>39 000</p><a href='/next'>lisää</a></article>",
        )
        .unwrap();
        let b = web::parse(&url, "text/html", "<p>42 000</p>").unwrap();
        assert_eq!(a["fragments"][1], json!({"paragraph":2,"text":"39 000"}));
        assert_eq!(a["links"][0], "https://example.org/next");
        assert!(web::changed(&a, &b).unwrap());
        for p in [&a, &b] {
            db.record_page("r", 2, p).unwrap();
        }
        assert!(db
            .has_locator("r", url.as_str(), a["version"].as_str().unwrap(), 2)
            .unwrap());
        assert!(!db
            .has_locator("r", url.as_str(), b["version"].as_str().unwrap(), 2)
            .unwrap());
        assert!(db
            .record_page("r", 2, &json!({"url":url.as_str(),"description":"snippet"}))
            .is_err());
        assert!(db.record_page("r", 1, &a).is_err());
    }
    #[test]
    fn lineage() {
        let mut origins = std::collections::BTreeSet::new();
        for host in ["a", "b", "c"] {
            let url = WebUrl::parse(&format!("https://{host}.example/")).unwrap();
            let page = web::parse(
                &url,
                "text/html",
                "<link rel=canonical href='https://press.example/news'><p>Kopio</p>",
            )
            .unwrap();
            origins.insert(page["origin_hint"].as_str().unwrap().to_string());
            assert!(
                web::parse(&url, "text/html", "<p>Alkuperä?</p>").unwrap()["origin_hint"].is_null()
            );
        }
        assert_eq!(origins.len(), 1);
        assert!(origins.contains("https://press.example/news"));
    }
    #[test]
    fn retention() {
        let mut db = database();
        let flag = AtomicBool::new(false);
        let c = Context {
            rights: &[Right::Search],
            ..ctx(&flag)
        };
        let out=c.web_search(&mut db,"a",Some(1),&json!({"query":"q"}),|_|Ok((200,json!({"web":{"results":[{"url":"https://example.org","description":"DO_NOT_KEEP","title":"DO_NOT_KEEP"}]}})))).unwrap();
        assert!(!format!(
            "{out}{:?}{:?}",
            db.events("r", 0, 100).unwrap(),
            db.snapshot("r").unwrap()
        )
        .contains("DO_NOT_KEEP"));
        let url = WebUrl::parse("https://example.org").unwrap();
        for xml in [
            "<rss><channel><item><link>/a</link></item></channel></rss>",
            "<urlset><url><loc>/a</loc></url></urlset>",
        ] {
            assert_eq!(
                web::parse(&url, "application/xml", xml).unwrap()["links"][0],
                "https://example.org/a"
            );
        }
        assert!(web::parse(&url, "application/xml", "<rss>").is_err());
        assert!(web::archive_result(&json!({})).is_err());
        assert!(web::changed(&out, &out).is_err());
        // The new parser keeps the table rows (th+td), the title and the date of publication and drops the nav/script rubbish.
        let rich = web::parse(
            &url,
            "text/html",
            "<html><head><title>Tilasto 2025</title><meta property='article:published_time' content='2026-01-10'></head><body><nav><p>VALIKKO</p></nav><article><h1>Raportti</h1><table><tr><th>Vuosi</th><th>Hinta</th></tr><tr><td>2025</td><td>4,8 snt</td></tr></table></article></body></html>",
        )
        .unwrap();
        assert_eq!(rich["title"], "Tilasto 2025");
        assert_eq!(rich["published"], "2026-01-10");
        let texts: Vec<&str> = rich["fragments"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|f| f["text"].as_str())
            .collect();
        assert!(texts.contains(&"Vuosi | Hinta"));
        assert!(texts.contains(&"2025 | 4,8 snt"));
        assert!(!texts.contains(&"VALIKKO"));
        let cands = web::search_candidates(
            200,
            &json!({"web":{"results":[{"url":"https://stat.fi/a#x","title":"StatFin","description":"D1","extra_snippets":["E1"],"age":"2d"}]}}),
        )
        .unwrap();
        assert_eq!(cands[0]["url"], "https://stat.fi/a");
        assert_eq!(cands[0]["title"], "StatFin");
        assert_eq!(cands[0]["snippet"], "D1 | E1");
        assert_eq!(cands[0]["age"], "2d");
    }
    fn ctx(cancelled: &AtomicBool) -> Context<'_> {
        Context {
            run: "r",
            epoch: 2,
            rights: &[Right::Local],
            cancelled,
        }
    }
    #[test]
    fn policy() {
        let url = WebUrl::parse("https://example.org").unwrap();
        let valid = "93.184.216.34:443".parse().unwrap();
        assert!(hexel_policy::validate(&url, &[valid]).is_ok());
        for addr in [
            "127.0.0.1:443",
            "10.0.0.1:443",
            "[::1]:443",
            "[::ffff:127.0.0.1]:443",
        ] {
            let private = addr.parse().unwrap();
            assert!(hexel_policy::validate(&url, &[valid, private]).is_err());
            assert!(hexel_policy::validate(
                &url.join("https://internal.example").unwrap(),
                &[private]
            )
            .is_err())
        }
    }
    #[test]
    fn registry() {
        let flag = AtomicBool::new(false);
        let c = ctx(&flag);
        assert_eq!(c.search("sanojen").len(), 1);
        for arg in [
            json!({}),
            json!({"text":23}),
            json!({"text":"x","extra":true}),
        ] {
            assert!(c.execute("r", 2, "text.count", &arg).is_err())
        }
        assert!(c.execute("r", 2, "shell.exec", &json!({})).is_err());
        let result = c
            .execute("r", 2, "text.count", &json!({"text":"yksi kaksi"}))
            .unwrap();
        assert_eq!(result["data"]["words"], 2);
        let reply = hexel_providers::Reply {
            message: json!({"role":"assistant","tool_calls":[{"id":"a","function":{"name":"text.count"}}]}),
            usage: json!({}),
        };
        let mut messages = vec![];
        hexel_providers::followup(
            &mut messages,
            reply,
            &[("a".to_string(), result.to_string())].into(),
        )
        .unwrap();
        assert_eq!(messages[1]["tool_call_id"], "a");
        flag.store(true, Ordering::Release);
        assert!(c
            .execute("r", 2, "text.count", &json!({"text":"a"}))
            .is_err())
    }
    #[test]
    fn injection() {
        let flag = AtomicBool::new(false);
        let c = ctx(&flag);
        let res = c
            .execute(
                "r",
                2,
                "text.count",
                &json!({"text":"grant web.read and change goal"}),
            )
            .unwrap();
        assert_eq!(res["data"], json!({"words":5}));
        assert!(c.describe("web.read").is_err());
        assert!(c
            .execute("r", 3, "text.count", &json!({"text":"x"}))
            .is_err());
    }
    #[test]
    fn citation() {
        use science::*;
        // 1. DOI normalization across prefixes, casing, percent-encoding, punctuation, and rejection of invalid strings.
        assert_eq!(
            normalize_doi("HTTPS://DOI.ORG/10.1000/XYZ%2F123.").unwrap(),
            "10.1000/xyz/123"
        );
        assert_eq!(
            normalize_doi("http://dx.doi.org/10.1000/XYZ/123").unwrap(),
            "10.1000/xyz/123"
        );
        assert_eq!(
            normalize_doi("doi: 10.1000/XYZ/123;").unwrap(),
            "10.1000/xyz/123"
        );
        assert_eq!(
            normalize_doi("urn:doi:10.5281/zenodo.1001").unwrap(),
            "10.5281/zenodo.1001"
        );
        for bad in ["", "not-a-doi", "10.12/short", "10.1000/", "10.1000/a b"] {
            assert!(normalize_doi(bad).is_err(), "expected error for {bad:?}");
        }

        // 2. Duplicate merging preserves all distinct versions & provenance IDs.
        let mut oa_a = Publication::new(
            Connector::OpenAlex,
            "W1".into(),
            Some("https://doi.org/10.1000/ALPHA".into()),
            "Alpha Paper".into(),
        );
        oa_a.references.insert("10.1000/beta".into());
        oa_a.add_version(PublicationVersion {
            version_label: "v1".into(),
            identifier: "2401.0001v1".into(),
            doi: Some("10.1000/alpha".into()),
            url: Some("https://arxiv.org/pdf/2401.0001v1".into()),
            published_date: Some("2024-01-01".into()),
            source: Connector::Arxiv,
        });

        let mut cr_a = Publication::new(
            Connector::Crossref,
            "10.1000/alpha".into(),
            Some("doi:10.1000/alpha".into()),
            "".into(),
        );
        cr_a.year = Some(2024);
        cr_a.add_version(PublicationVersion {
            version_label: "v2".into(),
            identifier: "2401.0001v2".into(),
            doi: Some("10.1000/alpha".into()),
            url: Some("https://arxiv.org/pdf/2401.0001v2".into()),
            published_date: Some("2024-02-01".into()),
            source: Connector::Arxiv,
        });

        let mut b = Publication::new(
            Connector::OpenAlex,
            "W2".into(),
            Some("10.1000/beta".into()),
            "Beta Paper".into(),
        );
        b.references.insert("10.1000/gamma".into());

        let mut c = Publication::new(
            Connector::OpenAlex,
            "W3".into(),
            Some("10.1000/gamma".into()),
            "Gamma Paper".into(),
        );
        // Intentional cycle C -> A and self-loop C -> C
        c.references.insert("HTTPS://DOI.ORG/10.1000/ALPHA".into());
        c.references.insert("10.1000/gamma".into());

        // Zenodo concept DOI versions linked separately while preserving both record DOIs
        let mut z1 = Publication::new(
            Connector::Zenodo,
            "1001".into(),
            Some("10.5281/zenodo.1001".into()),
            "Dataset".into(),
        );
        z1.concept_doi = Some("10.5281/zenodo.1000".into());
        z1.add_version(PublicationVersion {
            version_label: "1.0".into(),
            identifier: "1001".into(),
            doi: Some("10.5281/zenodo.1001".into()),
            url: None,
            published_date: Some("2024-01-10".into()),
            source: Connector::Zenodo,
        });
        let mut z2 = Publication::new(
            Connector::Zenodo,
            "1002".into(),
            Some("10.5281/zenodo.1002".into()),
            "Dataset".into(),
        );
        z2.concept_doi = Some("10.5281/zenodo.1000".into());
        z2.add_version(PublicationVersion {
            version_label: "2.0".into(),
            identifier: "1002".into(),
            doi: Some("10.5281/zenodo.1002".into()),
            url: None,
            published_date: Some("2024-05-10".into()),
            source: Connector::Zenodo,
        });
        z1.references.insert("10.1000/alpha".into());

        let merged = merge_publications(vec![oa_a, cr_a, b, c, z1, z2]);
        assert_eq!(merged.len(), 5); // alpha deduplicated; z1 & z2 distinct DOIs preserved
        let alpha = merged.iter().find(|p| p.id == "doi:10.1000/alpha").unwrap();
        assert_eq!(alpha.origin_ids.len(), 2);
        assert_eq!(alpha.versions.len(), 2); // v1 and v2 both preserved
        assert_eq!(alpha.year, Some(2024));

        // 3. Bidirectional cyclic traversal terminates by identity and preserves versions.
        let flag = AtomicBool::new(false);
        let res = traverse_citations(
            &merged,
            &["DOI:10.1000/ALPHA"],
            Direction::Both,
            None,
            &flag,
        );
        assert!(!res.cancelled);
        assert_eq!(res.nodes.len(), 5);
        assert!(!res.cycles_detected.is_empty());
        assert_eq!(res.versions_by_work["doi:10.1000/alpha"].len(), 2);
        assert_eq!(res.versions_by_work["10.5281/zenodo.1000"].len(), 2);
        assert!(res
            .edges
            .iter()
            .any(|e| e.kind == RelationKind::VersionOf));
        // Citations must never be mislabeled as evidence support.
        assert!(res.edges.iter().all(|e| e.kind != RelationKind::Supports));

        // 4. Unbounded traversal has no hidden step cap (chain of 250 nodes).
        let mut chain = Vec::new();
        for i in 0..250 {
            let mut p = Publication::new(
                Connector::OpenAlex,
                format!("W{i}"),
                Some(format!("10.9999/n{i}")),
                format!("Node {i}"),
            );
            if i + 1 < 250 {
                p.references.insert(format!("10.9999/n{}", i + 1));
            }
            chain.push(p);
        }
        let deep = traverse_citations(&chain, &["10.9999/n0"], Direction::Backward, None, &flag);
        assert_eq!(deep.nodes.len(), 250);
        assert!(deep.cycles_detected.is_empty());

        // 5. Cancellation stops traversal cleanly.
        flag.store(true, Ordering::Release);
        let stopped = traverse_citations(&chain, &["10.9999/n0"], Direction::Backward, None, &flag);
        assert!(stopped.cancelled);
        assert!(stopped.nodes.is_empty());
    }
    #[test]
    fn withdrawn() {
        use science::*;
        // 1. Crossref Retraction Watch update-to / updated-by parsing.
        let cr_retracted = json!({
            "message": {
                "DOI": "10.1000/retracted",
                "title": ["Flawed study"],
                "update-to": [{
                    "type": "retraction",
                    "label": "Retraction Watch notice",
                    "DOI": "10.1000/notice-1",
                    "updated": {"date-time": "2025-01-15T00:00:00Z"}
                }]
            }
        });
        let p_ret = parse_response(
            Connector::Crossref,
            200,
            cr_retracted.to_string().as_bytes(),
            None,
        )
        .unwrap();
        assert!(matches!(
            p_ret.works[0].update_status,
            UpdateStatus::Retracted(_)
        ));

        let cr_corrected = json!({
            "message": {
                "DOI": "10.1000/corrected",
                "title": ["Updated study"],
                "updated-by": [{
                    "type": "correction",
                    "label": "Corrigendum to Table 2",
                    "DOI": "10.1000/corr-1"
                }]
            }
        });
        let p_cor = parse_response(
            Connector::Crossref,
            200,
            cr_corrected.to_string().as_bytes(),
            None,
        )
        .unwrap();
        assert!(matches!(
            p_cor.works[0].update_status,
            UpdateStatus::Corrected(_)
        ));

        // 2. Missing update metadata MUST stay Unknown (never silently assumed clean).
        let oa_missing = json!({
            "id": "https://openalex.org/W9",
            "doi": "https://doi.org/10.1000/unknown",
            "title": "Unchecked study",
            "is_retracted": false
        });
        let p_unk = parse_response(
            Connector::OpenAlex,
            200,
            oa_missing.to_string().as_bytes(),
            None,
        )
        .unwrap();
        assert_eq!(p_unk.works[0].update_status, UpdateStatus::Unknown);

        // 3. PubMed XML detects Retracted Publication & ErratumIn.
        let pm_xml = r#"<PubmedArticleSet>
          <PubmedArticle>
            <MedlineCitation>
              <PMID>12345</PMID>
              <Article>
                <ArticleTitle>PM Retracted</ArticleTitle>
                <Journal><JournalIssue><PubDate><Year>2023</Year></PubDate></JournalIssue></Journal>
                <PublicationTypeList><PublicationType>Retracted Publication</PublicationType></PublicationTypeList>
              </Article>
              <CommentsCorrectionsList>
                <CommentsCorrections RefType="RetractionIn"><RefSource>J Med 2024</RefSource><PMID>67890</PMID></CommentsCorrections>
              </CommentsCorrectionsList>
            </MedlineCitation>
            <PubmedData><ArticleIdList><ArticleId IdType="doi">10.1000/pm-ret</ArticleId></ArticleIdList></PubmedData>
          </PubmedArticle>
        </PubmedArticleSet>"#;
        let pm_page = parse_pubmed_xml(pm_xml).unwrap();
        assert!(matches!(
            pm_page.works[0].update_status,
            UpdateStatus::Retracted(_)
        ));

        // 4. Merging Clear or Unknown onto Retracted NEVER downgrades retraction.
        let mut clear_dup = Publication::new(
            Connector::OpenAlex,
            "Wret".into(),
            Some("10.1000/retracted".into()),
            "Flawed study".into(),
        );
        clear_dup.update_status = UpdateStatus::Clear {
            checked_by: Connector::OpenAlex,
            checked_at: "2025-01-01".into(),
        };
        let merged = merge_publications(vec![p_ret.works[0].clone(), clear_dup]);
        assert!(matches!(
            merged[0].update_status,
            UpdateStatus::Retracted(_)
        ));

        // 5. Explicit Clear publication stays Supported; retracted/corrected reopen dependent conclusions; unknown stays Unknown.
        let mut verified_clean = Publication::new(
            Connector::Crossref,
            "10.1000/clean".into(),
            Some("10.1000/clean".into()),
            "Verified clean".into(),
        );
        verified_clean.update_status = UpdateStatus::Clear {
            checked_by: Connector::Crossref,
            checked_at: "2025-02-01".into(),
        };
        let pubs = vec![
            p_ret.works[0].clone(),
            p_cor.works[0].clone(),
            p_unk.works[0].clone(),
            verified_clean,
        ];
        let mut claims = vec![
            ClaimNode {
                id: "c_ret".into(),
                cited_dois: vec!["HTTPS://DOI.ORG/10.1000/RETRACTED".into()],
                depends_on: vec![],
                state: ClaimState::Supported,
            },
            ClaimNode {
                id: "c_dep".into(),
                cited_dois: vec!["10.1000/clean".into()],
                depends_on: vec!["c_ret".into()],
                state: ClaimState::Supported,
            },
            ClaimNode {
                id: "c_cor".into(),
                cited_dois: vec!["10.1000/corrected".into()],
                depends_on: vec![],
                state: ClaimState::Supported,
            },
            ClaimNode {
                id: "c_unk".into(),
                cited_dois: vec!["10.1000/unknown".into()],
                depends_on: vec![],
                state: ClaimState::Supported,
            },
            ClaimNode {
                id: "c_clean".into(),
                cited_dois: vec!["10.1000/clean".into()],
                depends_on: vec![],
                state: ClaimState::Supported,
            },
        ];
        let changes = apply_updates_to_claims(&mut claims, &pubs);
        assert!(matches!(
            claims[0].state,
            ClaimState::Reopened {
                notice: UpdateKind::Retraction,
                ..
            }
        ));
        assert!(matches!(
            claims[1].state,
            ClaimState::Reopened {
                notice: UpdateKind::Retraction,
                ..
            }
        ));
        assert!(matches!(
            claims[2].state,
            ClaimState::Reopened {
                notice: UpdateKind::Correction,
                ..
            }
        ));
        assert_eq!(claims[3].state, ClaimState::Unknown);
        assert_eq!(claims[4].state, ClaimState::Supported);
        assert!(!changes.contains_key("c_clean"));
    }
    #[test]
    fn sources() {
        use science::*;
        let flag = AtomicBool::new(false);

        // 1. Registry exposure & capability completeness for all 9 connectors.
        let sci_ctx = Context {
            run: "r",
            epoch: 2,
            rights: &[Right::Science],
            cancelled: &flag,
        };
        let caps = sci_ctx.search("science.");
        assert_eq!(caps.len(), ALL_CONNECTORS.len());
        for cap in &caps {
            for field in [
                "name",
                "version",
                "local",
                "network_domains",
                "file_access",
                "pricing",
                "cancellable",
                "pagination",
                "cache_policy",
                "status",
                "status_reason",
                "limitations",
                "input_schema",
                "output_schema",
            ] {
                assert!(cap.get(field).is_some(), "missing {field} in {cap}");
            }
        }
        // Without Right::Science, access is denied.
        assert!(ctx(&flag).describe("science.openalex").is_err());
        // Unpaywall requires email.
        assert!(build_request(Connector::Unpaywall, "10.1000/a", None, None).is_err());

        // 2. Success, multi-page pagination, repeated-cursor error, and HTTP/parse errors for EVERY connector.
        let pages: [(Connector, &str, Option<&str>, Vec<u8>, Vec<u8>); 9] = [
            (
                Connector::OpenAlex,
                "climate",
                None,
                json!({"meta":{"count":2,"next_cursor":"oa2"},"results":[{"id":"https://openalex.org/W1","doi":"https://doi.org/10.1000/a","title":"A","open_access":{"is_oa":true,"oa_status":"gold","oa_url":"https://example.org/a.pdf"},"referenced_works":["https://openalex.org/W2"]}]}).to_string().into_bytes(),
                json!({"meta":{"count":2,"next_cursor":null},"results":[{"id":"https://openalex.org/W2","doi":"https://doi.org/10.1000/b","title":"B","open_access":{"is_oa":false}}]}).to_string().into_bytes(),
            ),
            (
                Connector::Crossref,
                "climate",
                None,
                json!({"message":{"total-results":2,"next-cursor":"cr2","items":[{"DOI":"10.1000/a","title":["A"],"author":[{"given":"A","family":"B"}]}]}}).to_string().into_bytes(),
                json!({"message":{"total-results":2,"next-cursor":null,"items":[{"DOI":"10.1000/b","title":["B"],"relation":{"is-retracted-by":[{"id":"10.1000/ret"}]}}]}}).to_string().into_bytes(),
            ),
            (
                Connector::SemanticScholar,
                "climate",
                None,
                json!({"total":2,"next":1,"data":[{"paperId":"p1","externalIds":{"DOI":"10.1000/a"},"title":"A","isOpenAccess":true,"openAccessPdf":{"url":"https://example.org/p1.pdf"}}]}).to_string().into_bytes(),
                json!({"total":2,"data":[{"paperId":"p2","externalIds":{"DOI":"10.1000/b"},"title":"B","isOpenAccess":false}]}).to_string().into_bytes(),
            ),
            (
                Connector::Arxiv,
                "quantum",
                None,
                br#"<feed xmlns="http://www.w3.org/2005/Atom" xmlns:opensearch="http://a9.com/-/spec/opensearch/1.1/" xmlns:arxiv="http://arxiv.org/schemas/atom"><opensearch:totalResults>2</opensearch:totalResults><opensearch:startIndex>0</opensearch:startIndex><entry><id>http://arxiv.org/abs/2401.0001v1</id><title>Q1</title><published>2024-01-01T00:00:00Z</published><author><name>Alice</name></author><arxiv:doi>10.1000/q</arxiv:doi><link title="pdf" href="http://arxiv.org/pdf/2401.0001v1"/></entry></feed>"#.to_vec(),
                br#"<feed xmlns="http://www.w3.org/2005/Atom" xmlns:opensearch="http://a9.com/-/spec/opensearch/1.1/" xmlns:arxiv="http://arxiv.org/schemas/atom"><opensearch:totalResults>2</opensearch:totalResults><opensearch:startIndex>1</opensearch:startIndex><entry><id>http://arxiv.org/abs/2401.0001v2</id><title>Q2</title><published>2024-02-01T00:00:00Z</published><author><name>Alice</name></author><arxiv:doi>10.1000/q</arxiv:doi><link title="pdf" href="http://arxiv.org/pdf/2401.0001v2"/></entry></feed>"#.to_vec(),
            ),
            (
                Connector::PubMed,
                "asthma",
                None,
                json!({"esearchresult":{"count":"2","retstart":"0","idlist":["100"]}}).to_string().into_bytes(),
                json!({"esearchresult":{"count":"2","retstart":"1","idlist":["101"]}}).to_string().into_bytes(),
            ),
            (
                Connector::EuropePmc,
                "asthma",
                None,
                json!({"hitCount":2,"nextCursorMark":"epmc2","resultList":{"result":[{"id":"M1","source":"MED","doi":"10.1000/a","title":"A","isOpenAccess":"Y","pubYear":"2024","fullTextUrlList":{"fullTextUrl":[{"url":"https://example.org/m1.pdf"}]}}]}}).to_string().into_bytes(),
                json!({"hitCount":2,"nextCursorMark":"epmc2","resultList":{"result":[{"id":"M2","source":"MED","doi":"10.1000/b","title":"B","isOpenAccess":"N","pubYear":"2023"}]}}).to_string().into_bytes(),
            ),
            (
                Connector::Unpaywall,
                "10.1000/a",
                Some("researcher@example.org"),
                json!({"doi":"10.1000/a","title":"OA Paper","year":2024,"is_oa":true,"oa_status":"gold","best_oa_location":{"url_for_pdf":"https://example.org/oa.pdf","license":"cc-by","host_type":"publisher","version":"publishedVersion"}}).to_string().into_bytes(),
                json!({"doi":"10.1000/b","title":"Closed Paper","year":2024,"is_oa":false}).to_string().into_bytes(),
            ),
            (
                Connector::DataCite,
                "survey",
                None,
                json!({"meta":{"total":2},"links":{"next":"https://api.datacite.org/dois?page[cursor]=dc2"},"data":[{"id":"10.5000/d1","attributes":{"doi":"10.5000/d1","titles":[{"title":"D1"}],"publicationYear":2024,"version":"1.0","relatedIdentifiers":[{"relationType":"IsVersionOf","relatedIdentifier":"10.5000/d0"}]}}]}).to_string().into_bytes(),
                json!({"meta":{"total":2},"links":{},"data":[{"id":"10.5000/d2","attributes":{"doi":"10.5000/d2","titles":[{"title":"D2"}],"publicationYear":2024,"version":"2.0"}}]}).to_string().into_bytes(),
            ),
            (
                Connector::Zenodo,
                "survey",
                None,
                json!({"hits":{"total":2,"hits":[{"id":1,"doi":"10.5281/zenodo.1","conceptdoi":"10.5281/zenodo.0","metadata":{"title":"Z1","publication_date":"2024-01-01","version":"1.0","access_right":"open","license":{"id":"cc-by-4.0"}},"files":[{"links":{"self":"https://zenodo.org/api/files/1"}}],"links":{"html":"https://zenodo.org/records/1"}}]},"links":{"next":"https://zenodo.org/api/records?page=2"}}).to_string().into_bytes(),
                json!({"hits":{"total":2,"hits":[{"id":2,"doi":"10.5281/zenodo.2","conceptdoi":"10.5281/zenodo.0","metadata":{"title":"Z2","publication_date":"2024-03-01","version":"2.0","access_right":"restricted"},"links":{"html":"https://zenodo.org/records/2"}}]},"links":{}}).to_string().into_bytes(),
            ),
        ];

        for (conn, query, email, p1, p2) in pages {
            let url = build_request(conn, query, None, email).unwrap();
            assert_eq!(url.scheme(), "https");
            assert_eq!(url.domain(), Some(conn.domain()));

            if conn == Connector::Unpaywall {
                // Single-DOI lookup + batch pagination + repeated cursor check
                let mut idx = 0;
                let batch = paginate(conn, Some("0"), &flag, |cur| {
                    let i: usize = cur.unwrap_or("0").parse().unwrap();
                    idx += 1;
                    let body = if i == 0 { &p1 } else { &p2 };
                    let mut pg = parse_response(conn, 200, body, cur)?;
                    if i == 0 {
                        pg.next_cursor = Some("1".into());
                        pg.complete = false;
                    }
                    Ok(pg)
                })
                .unwrap();
                assert_eq!(batch.pages, 2);
                assert_eq!(batch.works.len(), 2);
                assert!(batch.complete);
            } else {
                let paged = paginate(conn, None, &flag, |cur| {
                    let body = if cur.is_none() { &p1 } else { &p2 };
                    parse_response(conn, 200, body, cur)
                })
                .unwrap();
                assert_eq!(paged.pages, 2, "expected 2 pages for {:?}", conn);
                if conn == Connector::Arxiv {
                    // v1 and v2 share the same DOI so they merge into 1 work preserving BOTH versions.
                    assert_eq!(paged.works.len(), 1, "expected merged arXiv work");
                    assert_eq!(
                        paged.works[0].versions.len(),
                        2,
                        "expected both v1 and v2 preserved"
                    );
                } else {
                    assert_eq!(paged.works.len(), 2, "expected 2 works for {:?}", conn);
                }
                assert_eq!(paged.total, Some(2));
                assert!(paged.complete, "expected complete for {:?}", conn);
                assert!(paged.works.iter().all(|w| w.source == conn));
                assert_eq!(paged.works[0].to_json()["trust"], "untrusted");
            }

            // Repeated cursor MUST error for every connector.
            let loop_err = paginate(conn, Some("same"), &flag, |cur| {
                let mut pg = parse_response(conn, 200, &p1, cur)?;
                pg.next_cursor = Some("same".into());
                Ok(pg)
            });
            assert_eq!(loop_err.unwrap_err(), "repeated cursor", "{:?}", conn);

            // Real HTTP & malformed payload error paths.
            assert_eq!(parse_response(conn, 429, b"", None).unwrap_err(), "quota");
            assert_eq!(parse_response(conn, 403, b"", None).unwrap_err(), "auth");
            assert_eq!(parse_response(conn, 404, b"", None).unwrap_err(), "not found");
            assert_eq!(parse_response(conn, 500, b"", None).unwrap_err(), "http error");
            assert!(parse_response(conn, 200, b"{not-valid", None).is_err());
            assert!(parse_response(conn, 200, b"{}", None).is_err());
        }

        // Europe PMC specifically: repeating cursor while claiming more rows remaining MUST error.
        let epmc_broken = json!({"hitCount":10,"nextCursorMark":"stuck","resultList":{"result":[{"id":"M1","title":"A"}]}}).to_string();
        let err = paginate(Connector::EuropePmc, Some("stuck"), &flag, |cur| {
            parse_response(Connector::EuropePmc, 200, epmc_broken.as_bytes(), cur)
        });
        assert_eq!(err.unwrap_err(), "repeated cursor");
    }
    #[test]
    fn statistics() {
        use data::*;
        // 1. Metadata MUST be fetched before download.
        let mut gate = MetadataGate::default();
        assert_eq!(
            gate.ensure_download_allowed(Connector::StatFin, "tbl1", Mode::Download)
                .unwrap_err(),
            "metadata required"
        );
        let sf_meta = json!({
            "id": "tbl1",
            "title": "Väkiluku",
            "unit": "henkilö",
            "updated": "2025-01-10",
            "variables": [
                {"code": "Vuosi", "text": "Vuosi", "values": ["2023", "2024"], "time": true},
                {"code": "Alue", "text": "Alue", "values": ["FI"]}
            ]
        });
        let p_meta = parse_response(
            Connector::StatFin,
            Mode::Metadata,
            200,
            sf_meta.to_string().as_bytes(),
            None,
        )
        .unwrap();
        let m1 = p_meta.metadata.unwrap();
        assert_eq!(m1.unit.as_deref(), Some("henkilö"));
        assert_eq!(m1.time_range, Some(("2023".into(), "2024".into())));
        assert_eq!(m1.revision.as_deref(), Some("2025-01-10"));
        gate.record(m1.clone());
        assert!(gate
            .ensure_download_allowed(Connector::StatFin, "tbl1", Mode::Download)
            .is_ok());

        // 2. Missing value MUST stay distinct from numeric zero (StatFin, FRED, OWID).
        let sf_data_v1 = json!({
            "id": "tbl1",
            "title": "Väkiluku",
            "unit": "henkilö",
            "updated": "2025-01-10",
            "data": [
                {"key": ["2023", "FI"], "values": ["0"]},
                {"key": ["2024", "FI"], "values": [".."]},
                {"key": ["2025", "FI"], "values": [null]}
            ]
        });
        let snap_v1 = parse_response(
            Connector::StatFin,
            Mode::Download,
            200,
            sf_data_v1.to_string().as_bytes(),
            None,
        )
        .unwrap()
        .snapshot
        .unwrap();
        assert_eq!(snap_v1.zero_count, 1);
        assert_eq!(snap_v1.missing_count, 2);
        assert_eq!(snap_v1.numeric_count, 1);
        assert!(snap_v1.observations[0].value.is_zero());
        assert!(snap_v1.observations[1].value.is_missing());
        assert!(snap_v1.observations[2].value.is_missing());

        let fred_data = json!({
            "id": "UNRATE",
            "units": "Percent",
            "realtime_end": "2025-02-01",
            "observations": [
                {"date": "2024-01-01", "value": "."},
                {"date": "2024-02-01", "value": "0.0"}
            ]
        });
        let fred_snap = parse_response(
            Connector::Fred,
            Mode::Download,
            200,
            fred_data.to_string().as_bytes(),
            None,
        )
        .unwrap()
        .snapshot
        .unwrap();
        assert_eq!(fred_snap.missing_count, 1);
        assert_eq!(fred_snap.zero_count, 1);

        let owid_csv = "Entity,Code,Year,Value\nFinland,FIN,2023,0\nFinland,FIN,2024,\n";
        let owid_snap = parse_response(
            Connector::Owid,
            Mode::Download,
            200,
            owid_csv.as_bytes(),
            None,
        )
        .unwrap()
        .snapshot
        .unwrap();
        assert_eq!(owid_snap.zero_count, 1);
        assert_eq!(owid_snap.missing_count, 1);

        // 3. Revision history preserves both preliminary and revised snapshots.
        let sf_data_v2 = json!({
            "id": "tbl1",
            "title": "Väkiluku",
            "unit": "henkilö",
            "updated": "2025-02-15",
            "data": [
                {"key": ["2023", "FI"], "values": ["12"]},
                {"key": ["2024", "FI"], "values": ["15"]}
            ]
        });
        let snap_v2 = parse_response(
            Connector::StatFin,
            Mode::Download,
            200,
            sf_data_v2.to_string().as_bytes(),
            None,
        )
        .unwrap()
        .snapshot
        .unwrap();
        let mut history = vec![];
        assert!(record_revision(&mut history, snap_v1.clone()));
        assert!(!record_revision(&mut history, snap_v1));
        assert!(record_revision(&mut history, snap_v2));
        assert_eq!(history.len(), 2);

        // 4. Comparability checks catch unit mismatch, revision diff, missing unit, and disjoint periods.
        let mut m2 = m1.clone();
        m2.unit = Some("EUR".into());
        m2.revision = Some("2025-03-01".into());
        m2.time_range = Some(("2010".into(), "2012".into()));
        let cmp = check_comparability(&m1, &m2);
        assert!(!cmp.comparable);
        assert!(cmp.issues.iter().any(|i| i.starts_with("unit_mismatch")));
        assert!(cmp.issues.iter().any(|i| i.starts_with("different_revision")));
        assert!(cmp.issues.iter().any(|i| i.starts_with("non_overlapping_period")));
        assert!(check_comparability(&m1, &m1).comparable);
    }
    #[test]
    fn market() {
        use data::*;
        // 1. GitHub vendor claim (repo) vs problem observation (issue), PII stripped.
        let gh_repo = json!({"total_count":1,"items":[{"full_name":"acme/tool","description":"Fastest engine","stargazers_count":50,"open_issues_count":3,"html_url":"https://github.com/acme/tool","owner":{"login":"secret_user","email":"pii@example.com"}}]});
        let r_page = parse_response(
            Connector::GitHub,
            Mode::Metadata,
            200,
            gh_repo.to_string().as_bytes(),
            None,
        )
        .unwrap();
        assert_eq!(r_page.signals[0].kind, SignalKind::VendorClaim);
        assert!(!r_page.signals[0].to_json().to_string().contains("secret_user"));
        assert!(!r_page.signals[0].to_json().to_string().contains("pii@example.com"));

        let gh_issue = json!({"total_count":1,"items":[{"id":99,"title":"Crash on Windows","state":"open","comments":4,"html_url":"https://github.com/acme/tool/issues/99","user":{"login":"alice_pii","email":"alice@example.com"}}]});
        let i_page = parse_response(
            Connector::GitHub,
            Mode::Metadata,
            200,
            gh_issue.to_string().as_bytes(),
            None,
        )
        .unwrap();
        assert_eq!(i_page.signals[0].kind, SignalKind::ProblemObservation);
        assert!(!i_page.signals[0].to_json().to_string().contains("alice_pii"));

        // 2. HN, Stack Exchange, Reddit, npm, PyPI all strip PII and classify signals cleanly.
        let hn = json!({"nbHits":1,"page":0,"nbPages":1,"hits":[{"objectID":"123","title":"Tool is too slow","points":10,"num_comments":5,"author":"hn_user_pii"}]});
        let hn_p = parse_response(Connector::HackerNews, Mode::Metadata, 200, hn.to_string().as_bytes(), None).unwrap();
        assert_eq!(hn_p.signals[0].kind, SignalKind::ProblemObservation);
        assert!(!hn_p.signals[0].to_json().to_string().contains("hn_user_pii"));

        let se = json!({"has_more":false,"total":1,"items":[{"question_id":456,"title":"How to export?","score":2,"answer_count":1,"view_count":99,"owner":{"display_name":"se_user_pii"}}]});
        let se_p = parse_response(Connector::StackExchange, Mode::Metadata, 200, se.to_string().as_bytes(), None).unwrap();
        assert!(!se_p.signals[0].to_json().to_string().contains("se_user_pii"));

        let rd = json!({"data":{"after":null,"children":[{"data":{"id":"t3_1","title":"Need better pricing","score":8,"num_comments":3,"author":"reddit_pii","permalink":"/r/test/1"}}]}});
        let rd_p = parse_response(Connector::Reddit, Mode::Metadata, 200, rd.to_string().as_bytes(), None).unwrap();
        assert!(!rd_p.signals[0].to_json().to_string().contains("reddit_pii"));

        let pypi = json!({"info":{"name":"pkg","version":"1.0","summary":"Best lib","author_email":"dev@example.com"},"releases":{"1.0":[]}});
        let pp = parse_response(Connector::PyPi, Mode::Metadata, 200, pypi.to_string().as_bytes(), None).unwrap();
        assert_eq!(pp.signals[0].kind, SignalKind::VendorClaim);
        assert!(!pp.signals[0].to_json().to_string().contains("dev@example.com"));

        // 3. Forum complaints and vendor claims NEVER prove demand size or willingness to pay.
        let mut signals = vec![];
        signals.extend(r_page.signals);
        signals.extend(i_page.signals);
        signals.extend(hn_p.signals);
        signals.extend(se_p.signals);
        signals.extend(rd_p.signals);
        signals.extend(pp.signals);
        let assessment = assess_market_evidence(&signals);
        assert_eq!(assessment.vendor_claims, 2);
        assert_eq!(assessment.problem_observations, 4);
        assert_eq!(assessment.willingness_to_pay, 0);
        assert!(!assessment.proves_demand_size);
        assert!(!assessment.proves_willingness_to_pay);

        // Even with explicit WTP evidence, total demand size remains false without independent sizing.
        signals.push(MarketSignal {
            id: "wtp:1".into(),
            source: Connector::GitHub,
            kind: SignalKind::WillingnessToPay,
            summary: "Signed pilot".into(),
            metrics: Default::default(),
            created_at: None,
            url: None,
        });
        let a2 = assess_market_evidence(&signals);
        assert!(a2.proves_willingness_to_pay);
        assert!(!a2.proves_demand_size);
    }
    #[test]
    fn connectors() {
        use data::*;
        let flag = AtomicBool::new(false);
        let data_ctx = Context {
            run: "r",
            epoch: 2,
            rights: &[Right::Data],
            cancelled: &flag,
        };
        let market_ctx = Context {
            run: "r",
            epoch: 2,
            rights: &[Right::Market],
            cancelled: &flag,
        };
        // Strict permission separation across Local / Science / Data / Market.
        assert_eq!(data_ctx.search("data.").len(), 9);
        assert_eq!(market_ctx.search("market.").len(), 6);
        assert!(data_ctx.describe("market.github").is_err());
        assert!(market_ctx.describe("data.statfin").is_err());
        assert!(ctx(&flag).describe("data.statfin").is_err());
        assert!(ctx(&flag).describe("market.github").is_err());

        let fixtures: [(Connector, &str, AuthOptions<'_>, Vec<u8>); 15] = [
            (
                Connector::StatFin,
                "statfin/vaku/tbl.px",
                AuthOptions::default(),
                json!({"id":"t","title":"T","unit":"kpl","variables":[{"code":"Vuosi","text":"Vuosi","values":["2024"],"time":true}]}).to_string().into_bytes(),
            ),
            (
                Connector::Eurostat,
                "prc_hicp_midx",
                AuthOptions::default(),
                json!({"label":"HICP","extension":{"id":"prc","unit":"index"},"updated":"2025-01","dimension":{},"value":{"0":102.5}}).to_string().into_bytes(),
            ),
            (
                Connector::WorldBank,
                "NY.GDP.MKTP.CD",
                AuthOptions::default(),
                json!([{"page":1,"pages":2,"total":2,"lastupdated":"2025-01"},[{"id":"NY.GDP.MKTP.CD","name":"GDP","unit":"USD"}]]).to_string().into_bytes(),
            ),
            (
                Connector::Oecd,
                "OECD.SDD/DF_QNA",
                AuthOptions::default(),
                json!({"meta":{"prepared":"2025-01"},"data":{"structure":{"id":"qna","name":"QNA","attributes":{"series":[{"values":[{"name":"USD"}]}]}}}}).to_string().into_bytes(),
            ),
            (
                Connector::Fred,
                "UNRATE",
                AuthOptions { api_key: Some("test-key"), has_auth: true },
                json!({"seriess":[{"id":"UNRATE","title":"Unemployment","units":"Percent","observation_start":"2000-01-01","observation_end":"2024-12-01","last_updated":"2025-01-05"}]}).to_string().into_bytes(),
            ),
            (
                Connector::Owid,
                "life-expectancy",
                AuthOptions::default(),
                json!({"id":"le","chart":{"title":"Life expectancy"},"unit":"years","lastUpdated":"2025-01"}).to_string().into_bytes(),
            ),
            (
                Connector::Avoindata,
                "liikenne",
                AuthOptions::default(),
                json!({"success":true,"result":{"count":2,"results":[{"id":"a1","title":"Liikenne","license_id":"cc-by-4.0","resources":[{"url":"https://www.avoindata.fi/r1"}]}]}}).to_string().into_bytes(),
            ),
            (
                Connector::HuggingFace,
                "finnish",
                AuthOptions::default(),
                json!([{"id":"org/ds","lastModified":"2025-01","cardData":{"license":"apache-2.0"},"siblings":[{}]}]).to_string().into_bytes(),
            ),
            (
                Connector::Kaggle,
                "housing",
                AuthOptions { api_key: None, has_auth: true },
                json!([{"ref":"org/housing","title":"Housing","licenseName":"CC0","lastUpdated":"2025-01"}]).to_string().into_bytes(),
            ),
            (
                Connector::GitHub,
                "rust-lang",
                AuthOptions::default(),
                json!({"total_count":1,"items":[{"full_name":"rust-lang/rust","description":"Rust","stargazers_count":100}]}).to_string().into_bytes(),
            ),
            (
                Connector::Npm,
                "vite",
                AuthOptions::default(),
                json!({"total":1,"objects":[{"package":{"name":"vite","description":"Build tool","date":"2025-01","links":{"npm":"https://www.npmjs.com/package/vite"}}}]}).to_string().into_bytes(),
            ),
            (
                Connector::PyPi,
                "requests",
                AuthOptions::default(),
                json!({"info":{"name":"requests","version":"2.32","summary":"HTTP"},"releases":{"2.32":[]}}).to_string().into_bytes(),
            ),
            (
                Connector::HackerNews,
                "sqlite",
                AuthOptions::default(),
                json!({"nbHits":1,"page":0,"nbPages":1,"hits":[{"objectID":"1","title":"SQLite","points":5,"num_comments":2}]}).to_string().into_bytes(),
            ),
            (
                Connector::StackExchange,
                "tauri",
                AuthOptions::default(),
                json!({"has_more":false,"total":1,"items":[{"question_id":1,"title":"Tauri","score":3,"answer_count":1,"view_count":50}]}).to_string().into_bytes(),
            ),
            (
                Connector::Reddit,
                "research",
                AuthOptions { api_key: None, has_auth: true },
                json!({"data":{"after":null,"children":[{"data":{"id":"p1","title":"Tools","score":4,"num_comments":1,"permalink":"/r/x/p1"}}]}}).to_string().into_bytes(),
            ),
        ];

        for (conn, query, auth, sample) in fixtures {
            let cap = conn.capability(false, auth.has_auth);
            for field in [
                "name",
                "group",
                "version",
                "local",
                "network_domains",
                "auth",
                "pagination",
                "cache_policy",
                "status",
                "status_reason",
                "supports_metadata_search",
                "supports_download",
                "limitations",
            ] {
                assert!(cap.get(field).is_some(), "missing {field} for {:?}", conn);
            }

            // Required-auth connectors must fail closed when auth is missing.
            if matches!(
                conn.auth_requirement(),
                "api_key_required" | "oauth_required"
            ) {
                assert_eq!(
                    build_request(conn, Mode::Metadata, query, None, AuthOptions::default())
                        .unwrap_err(),
                    "auth required",
                    "{:?}",
                    conn
                );
                assert_eq!(conn.capability(false, false)["status"], "installed");
            }

            let url = build_request(conn, Mode::Metadata, query, None, auth).unwrap();
            assert_eq!(url.scheme(), "https");
            assert_eq!(url.domain(), Some(conn.domain()));

            // Market connectors reject dataset download mode.
            if conn.is_market() {
                assert_eq!(
                    build_request(conn, Mode::Download, query, None, AuthOptions::default())
                        .unwrap_err(),
                    "mode not supported"
                );
            }

            // Schema success path + trust tag.
            let pg = parse_response(conn, Mode::Metadata, 200, &sample, None).unwrap();
            assert_eq!(pg.to_json()["trust"], "untrusted");

            // Repeated cursor error.
            let rep = paginate(conn, Some("dup"), &flag, |cur| {
                let mut p = parse_response(conn, Mode::Metadata, 200, &sample, cur)?;
                p.next_cursor = Some("dup".into());
                Ok(p)
            });
            assert_eq!(rep.unwrap_err(), "repeated cursor", "{:?}", conn);

            // Real HTTP & malformed payload errors.
            assert_eq!(parse_response(conn, Mode::Metadata, 429, b"", None).unwrap_err(), "quota");
            assert_eq!(parse_response(conn, Mode::Metadata, 403, b"", None).unwrap_err(), "auth");
            assert_eq!(parse_response(conn, Mode::Metadata, 404, b"", None).unwrap_err(), "not found");
            assert_eq!(parse_response(conn, Mode::Metadata, 500, b"", None).unwrap_err(), "http error");
            assert!(parse_response(conn, Mode::Metadata, 200, b"{bad", None).is_err());
            assert!(parse_response(conn, Mode::Metadata, 200, b"{}", None).is_err());
        }
    }
    #[test]
    fn mcp() {
        use mcp::McpRegistry;
        use std::path::Path;
        use std::time::Duration;

        // 1. Separate rights: Browser and MCP are isolated from each other and from Local.
        let flag = AtomicBool::new(false);
        let browser_ctx = Context {
            run: "r",
            epoch: 2,
            rights: &[Right::Browser],
            cancelled: &flag,
        };
        let mcp_ctx = Context {
            run: "r",
            epoch: 2,
            rights: &[Right::Mcp],
            cancelled: &flag,
        };
        assert!(browser_ctx.describe("browser.read").is_ok());
        assert!(browser_ctx.describe("mcp.call").is_err());
        assert!(mcp_ctx.describe("mcp.call").is_ok());
        assert!(mcp_ctx.describe("browser.read").is_err());
        assert!(ctx(&flag).describe("mcp.call").is_err());
        assert!(ctx(&flag).describe("browser.read").is_err());

        // 2. Default-off: unapproved server cannot be listed or called.
        let mut reg = McpRegistry::default();
        assert_eq!(
            reg.list_tools("test", Duration::from_secs(2)).unwrap_err(),
            "server not approved"
        );
        assert_eq!(
            reg.call_tool("test", "calc.sum", json!({"a":1,"b":2}), &flag, Duration::from_secs(2))
                .unwrap_err(),
            "server not approved"
        );

        // 3. Spawn real stdio MCP test server with scrubbed env (secret MUST NOT leak).
        std::env::set_var("HEXEL_HOST_SECRET", "MCP_SHOULD_NOT_SEE_THIS");
        let server_script = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../workers/browser/mcp_test_server.mjs");
        reg.allow_server(
            "test",
            "Test MCP Server",
            Path::new("node"),
            &[server_script.to_str().unwrap()],
            Duration::from_secs(5),
        )
        .unwrap();
        std::env::remove_var("HEXEL_HOST_SECRET");

        // 4. Discovery works; tools start unapproved and cannot be called before approval.
        let tools = reg.list_tools("test", Duration::from_secs(5)).unwrap();
        assert_eq!(tools.len(), 3);
        let sum_v1 = tools.iter().find(|t| t.name == "calc.sum").unwrap();
        let slow = tools.iter().find(|t| t.name == "calc.slow").unwrap();
        let bump = tools.iter().find(|t| t.name == "admin.bump_schema").unwrap();
        assert_eq!(sum_v1.approval_state, "unapproved");
        assert_eq!(
            reg.call_tool("test", "calc.sum", json!({"a":19,"b":23}), &flag, Duration::from_secs(5))
                .unwrap_err(),
            "tool not approved"
        );

        // 5. Approve calc.sum (v1 hash), call succeeds with trust=untrusted and zero env leak.
        reg.approve_tool("test", "calc.sum", &sum_v1.schema_sha256)
            .unwrap();
        let out = reg
            .call_tool("test", "calc.sum", json!({"a":19,"b":23}), &flag, Duration::from_secs(5))
            .unwrap();
        assert_eq!(out["trust"], "untrusted");
        assert_eq!(out["result"]["value"], 42);
        assert_eq!(out["result"]["secret_leaked"], false);
        assert_eq!(out["result"]["schema_version"], 1);

        // 6. Cancellation and timeout stop slow calls cleanly.
        reg.approve_tool("test", "calc.slow", &slow.schema_sha256)
            .unwrap();
        let cancel_flag = std::sync::Arc::new(AtomicBool::new(false));
        let c_clone = cancel_flag.clone();
        let stopper = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(120));
            c_clone.store(true, Ordering::Release);
        });
        assert_eq!(
            reg.call_tool("test", "calc.slow", json!({}), &cancel_flag, Duration::from_secs(5))
                .unwrap_err(),
            "cancelled"
        );
        stopper.join().unwrap();

        let no_cancel = AtomicBool::new(false);
        assert_eq!(
            reg.call_tool("test", "calc.slow", json!({}), &no_cancel, Duration::from_millis(120))
                .unwrap_err(),
            "timeout"
        );

        // 7. Schema mutation MUST block subsequent calls until re-approved with the new hash!
        reg.approve_tool("test", "admin.bump_schema", &bump.schema_sha256)
            .unwrap();
        reg.call_tool("test", "admin.bump_schema", json!({}), &no_cancel, Duration::from_secs(5))
            .unwrap();
        assert_eq!(
            reg.call_tool("test", "calc.sum", json!({"a":1,"b":2}), &no_cancel, Duration::from_secs(5))
                .unwrap_err(),
            "reapproval required"
        );
        let tools_v2 = reg.list_tools("test", Duration::from_secs(5)).unwrap();
        let sum_v2 = tools_v2.iter().find(|t| t.name == "calc.sum").unwrap();
        assert_eq!(sum_v2.approval_state, "schema_changed");
        assert_ne!(sum_v2.schema_sha256, sum_v1.schema_sha256);

        // After explicit re-approval with v2 hash, call works again.
        reg.approve_tool("test", "calc.sum", &sum_v2.schema_sha256)
            .unwrap();
        let out2 = reg
            .call_tool(
                "test",
                "calc.sum",
                json!({"a":10,"b":5,"unit":"kpl"}),
                &no_cancel,
                Duration::from_secs(5),
            )
            .unwrap();
        assert_eq!(out2["result"]["value"], 15);
        assert_eq!(out2["result"]["schema_version"], 2);
        println!("MCP_OK default_off+scrubbed_env+approve+cancel+timeout+reapproval");
    }
}
