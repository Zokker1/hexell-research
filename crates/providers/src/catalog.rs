//! Mallien rajat ja hinnat. Käyttäjän ei tarvitse syöttää niitä käsin.
//!
//! Järjestys: paikallinen palvelu kertoo omat rajansa, DeepSeekin tarkistetut listahinnat ovat
//! mukana sovelluksessa ja muiden palvelujen tiedot luetaan OpenRouterin julkisesta malliluettelosta.
//! Pyyntö luetteloon ei sisällä avainta, kysymystä eikä muuta käyttäjän tietoa.
use crate::adapters::{Profile, Provider};
use serde::{Deserialize, Serialize};
use serde_json::Value;

type Result<T> = std::result::Result<T, &'static str>;

/// Hinnat ovat mikro-USD / miljoona tokenia, jotta alle dollarin miljoonahinnat eivät pyöristy ylös.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Spec {
    pub model: String,
    pub context: i64,
    pub max_output: i64,
    pub input: i64,
    pub output: i64,
    /// Palvelun välimuistista luetun syötteen hinta. Puuttuva hinta = täysi hinta, jottei kulu näytä liian pieneltä.
    #[serde(default)]
    pub cached: Option<i64>,
    /// Harkinnan tasot. Puuttuu, jos mallin harkintaa ei voi säätää tai siitä ei ole tietoa.
    #[serde(default)]
    pub thinking: Option<Thinking>,
    /// Mistä tiedot tulevat (näytetään käyttäjälle).
    pub source: String,
}
/// Harkinnan taso palvelun omalla nimellä: suoraviivaiseen työhön ja suunnitteluun. `off` ja `on`, jos tasoja ei ole.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Thinking {
    pub light: String,
    pub deep: String,
}
impl Thinking {
    pub fn level(&self, think: bool) -> &str {
        if think { &self.deep } else { &self.light }
    }
    fn switch() -> Self {
        Self { light: "off".into(), deep: "on".into() }
    }
    /// Julkisen malliluettelon `reasoning`-kenttä. Pakollista harkintaa ei voi sammuttaa, mutta sen voi pitää lyhyenä.
    fn listed(provider: Provider, r: &Value) -> Option<Self> {
        if !r.is_object() {
            return None;
        }
        let known: Vec<&str> = r["supported_efforts"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        // Googlen oma rajapinta ei tunne tasoa `none`.
        let light = ["none", "minimal", "low", "medium", "high"].into_iter().find(|l| known.contains(l) && !(provider == Provider::Gemini && *l == "none"));
        let usual = r["default_effort"].as_str().filter(|l| ["medium", "high"].contains(l));
        let deep = usual.into_iter().chain(["high", "medium", "xhigh", "max", "low"]).find(|l| known.contains(l));
        match (light, deep) {
            (Some(light), Some(deep)) => Some(Self { light: light.into(), deep: deep.into() }),
            _ if provider == Provider::Openrouter && r["mandatory"] == false => Some(Self::switch()),
            _ => None,
        }
    }
}
/// DeepSeekin ruuhka-ajan listahinnat (kallein taso), tarkistettu 23.12.2026:
/// https://api-docs.deepseek.com/quick_start/pricing
pub fn builtin(provider: Provider, model: &str) -> Option<Spec> {
    if provider != Provider::Deepseek {
        return None;
    }
    let (input, cached, output) = match model {
        "deepseek-flash" | "deepseek-v4-flash" | "deepseek-v4-flash-vision-exp" => {
            (300_000, 6_000, 1_200_000)
        }
        "deepseek-v4-pro" => (1_320_000, 44_000, 3_960_000),
        _ => return None,
    };
    Some(Spec {
        model: model.into(),
        context: 1_048_576,
        max_output: 393_216,
        input,
        output,
        cached: Some(cached),
        thinking: Some(Thinking::switch()),
        source: "DeepSeekin hinnasto 23.12.2026 (ruuhka-ajan hinta)".into(),
    })
}
fn vendor(provider: Provider) -> Option<&'static str> {
    match provider {
        Provider::Openai => Some("openai/"),
        Provider::Anthropic => Some("anthropic/"),
        Provider::Gemini => Some("google/"),
        Provider::Mistral => Some("mistralai/"),
        Provider::Openrouter => Some(""),
        _ => None,
    }
}
/// `claude-x-4.5` ja `claude-x-4-5-20260101` ovat sama malli.
fn normal(name: &str) -> String {
    let name = name.to_lowercase().replace('.', "-");
    match name.rsplit_once('-') {
        Some((head, tail)) if tail.len() == 8 && tail.bytes().all(|b| b.is_ascii_digit()) => {
            head.into()
        }
        _ => name,
    }
}
/// Dollaria/token -merkkijono mikro-USD:ksi miljoonaa tokenia kohti, ylöspäin pyöristettynä.
fn rate(v: &Value) -> Option<i64> {
    let usd: f64 = v.as_str()?.parse().ok()?;
    (usd.is_finite() && (0.0..1.0).contains(&usd)).then(|| (usd * 1e12 - 1e-3).ceil().max(0.0) as i64)
}
/// Poimii palvelun mallit julkisesta luettelosta. Puutteellinen rivi ohitetaan, ei arvata.
pub fn parse_public(provider: Provider, list: &Value) -> Vec<Spec> {
    let Some(prefix) = vendor(provider) else {
        return vec![];
    };
    list["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|m| {
            let model = m["id"].as_str()?.strip_prefix(prefix)?;
            let free = Profile { provider, ..Profile::default() }.free(model);
            if model.contains(':') && !free || model == "openrouter/auto" {
                return None;
            }
            let context = m["context_length"].as_i64().filter(|n| *n > 0)?;
            // Ilmaismallin jokaisen hinnan pitää olla nolla. Muun mallin nollahinta on puuttuva tieto.
            let costs = m["pricing"].as_object()?.values().any(|v| v.as_str().is_some_and(|_| rate(v) != Some(0)));
            if free && costs {
                return None;
            }
            let input = rate(&m["pricing"]["prompt"]).filter(|n| free || *n > 0)?;
            let output = rate(&m["pricing"]["completion"]).filter(|n| free || *n > 0)?;
            Some(Spec {
                model: model.into(),
                context,
                max_output: m["top_provider"]["max_completion_tokens"]
                    .as_i64()
                    .filter(|n| *n > 0)
                    .unwrap_or(8192)
                    .min(context),
                input,
                output,
                cached: rate(&m["pricing"]["input_cache_read"]).filter(|n| (1..=input).contains(n)),
                thinking: Thinking::listed(provider, &m["reasoning"]),
                source: "OpenRouterin julkinen malliluettelo".into(),
            })
        })
        .collect()
}
pub fn find(specs: &[Spec], model: &str) -> Option<Spec> {
    specs
        .iter()
        .find(|s| s.model == model)
        .or_else(|| specs.iter().find(|s| normal(&s.model) == normal(model)))
        .cloned()
        .map(|s| Spec {
            model: model.into(),
            ..s
        })
}
/// Taustapalvelu, joka tarjoaa mallia OpenRouterissa.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Route {
    pub slug: String,
    pub name: String,
}
/// Saman palvelun eri versiot (`deepinfra/fp8`, `deepinfra/turbo`) kuuluvat samaan perustunnukseen.
fn parse_routes(v: &Value) -> Vec<Route> {
    let mut out: Vec<Route> = vec![];
    for e in v["data"]["endpoints"].as_array().into_iter().flatten() {
        let slug = e["tag"].as_str().and_then(|t| t.split('/').next()).unwrap_or("");
        if !slug.is_empty() && !out.iter().any(|r| r.slug == slug) {
            out.push(Route { slug: slug.into(), name: e["provider_name"].as_str().unwrap_or(slug).into() });
        }
    }
    out
}
/// Mallin taustapalvelut julkisesta luettelosta. Ei vaadi avainta eikä maksa.
pub fn routes(model: &str) -> Result<Vec<Route>> {
    let plain = |s: &str| !s.is_empty() && !s.starts_with('.') && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-:".contains(&b));
    if !model.split_once('/').is_some_and(|(maker, name)| plain(maker) && plain(name)) {
        return Err("malli");
    }
    Ok(parse_routes(&json(client(false)?.get(format!("https://openrouter.ai/api/v1/models/{model}/endpoints")))?))
}
/// Tilin ilmaismallien pyynnöt tänään (UTC-vuorokausi).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Quota {
    pub used: i64,
    pub limit: i64,
}
fn parse_quota(v: &Value) -> Option<Quota> {
    let day = &v["data"]["free_model_daily_requests"];
    let (used, limit) = (day["used"].as_i64()?, day["limit"].as_i64()?);
    (used >= 0 && limit > 0).then_some(Quota { used, limit })
}
/// Päivän ilmaispyynnöt OpenRouterin tilitiedoista. Kysely ei maksa eikä kuluta pyyntöjä.
pub fn quota(profile: &Profile) -> Result<Option<Quota>> {
    if profile.provider != Provider::Openrouter {
        return Ok(None);
    }
    let key = profile.key()?.read()?;
    Ok(parse_quota(&json(client(false)?.get("https://openrouter.ai/api/v1/key").bearer_auth(key))?))
}
fn client(local: bool) -> Result<reqwest::blocking::Client> {
    if std::env::var_os("HEXEL_OFFLINE").is_some() {
        return Err("Offline");
    }
    reqwest::blocking::Client::builder()
        .no_proxy()
        .https_only(!local)
        .redirect(reqwest::redirect::Policy::none())
        .timeout(std::time::Duration::from_secs(if local { 5 } else { 30 }))
        .build()
        .map_err(|_| "TLS")
}
fn json(r: reqwest::blocking::RequestBuilder) -> Result<Value> {
    use std::io::Read;
    let r = r.send().map_err(|_| "transport")?;
    crate::status(r.status().as_u16())?;
    let mut buf = vec![];
    r.take(16 * 1024 * 1024)
        .read_to_end(&mut buf)
        .map_err(|_| "read")?;
    serde_json::from_slice(&buf).map_err(|_| "invalid response")
}
fn local_spec(model: &str, context: i64) -> Spec {
    Spec {
        model: model.into(),
        context,
        max_output: (context / 2).clamp(1, 16_384),
        input: 0,
        output: 0,
        cached: None,
        thinking: None,
        source: "Paikallinen malli, ei hintaa".into(),
    }
}
/// Palvelun valittavissa olevat mallit rajoineen.
pub fn list(profile: &Profile) -> Result<Vec<Spec>> {
    match profile.provider {
        Provider::Deepseek => Ok(match crate::models() {
            Ok(ids) => ids
                .iter()
                .filter_map(|m| builtin(Provider::Deepseek, m))
                .collect(),
            // Ilman avainta tai yhteyttä tunnetut mallit ovat silti valittavissa.
            Err(_) => ["deepseek-flash", "deepseek-v4-pro"]
                .iter()
                .filter_map(|m| builtin(Provider::Deepseek, m))
                .collect(),
        }),
        Provider::Ollama => {
            let c = client(true)?;
            let tags = json(c.get("http://127.0.0.1:11434/api/tags"))?;
            Ok(tags["models"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|m| m["name"].as_str())
                .filter_map(|name| {
                    let show = json(
                        c.post("http://127.0.0.1:11434/api/show")
                            .json(&serde_json::json!({"model":name})),
                    )
                    .ok()?;
                    let mut spec = local_spec(name, ollama_context(&show)?);
                    spec.thinking = ollama_thinks(&show).then(Thinking::switch);
                    Some(spec)
                })
                .collect())
        }
        Provider::LmStudio => {
            let v = json(client(true)?.get("http://127.0.0.1:1234/api/v0/models"))?;
            Ok(v["data"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|m| m["type"] != "embeddings")
                .filter_map(|m| {
                    let context = m["loaded_context_length"]
                        .as_i64()
                        .or_else(|| m["max_context_length"].as_i64())?;
                    Some(local_spec(m["id"].as_str()?, context))
                })
                .collect())
        }
        Provider::Custom => Err("Oman palvelun rajoja ei voi hakea automaattisesti"),
        p => Ok(parse_public(
            p,
            &json(client(false)?.get("https://openrouter.ai/api/v1/models"))?,
        )),
    }
}
/// Mallit, jotka eivät osaa harkita, hylkäävät pyynnön, jossa harkinta on päällä.
fn ollama_thinks(show: &Value) -> bool {
    let listed = |v: &Value, ok: fn(&Value) -> bool| v.as_array().is_some_and(|a| a.iter().any(ok));
    listed(&show["thinking"]["values"], |v| *v != false) || listed(&show["capabilities"], |v| *v == "thinking")
}
fn ollama_context(show: &Value) -> Option<i64> {
    show["model_info"]
        .as_object()?
        .iter()
        .find(|(k, _)| k.ends_with(".context_length"))
        .and_then(|(_, v)| v.as_i64())
        .filter(|n| *n > 0)
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn known_and_unknown_models() {
        let s = builtin(Provider::Deepseek, "deepseek-flash").unwrap();
        assert_eq!((s.context, s.input, s.output), (1_048_576, 300_000, 1_200_000));
        assert!(builtin(Provider::Deepseek, "keksitty").is_none());
        assert!(builtin(Provider::Openai, "deepseek-flash").is_none());
    }
    #[test]
    fn public_catalog() {
        let list = json!({"data":[
            {"id":"anthropic/claude-x-4.5","context_length":200000,"pricing":{"prompt":"0.000003","completion":"0.000015"},"top_provider":{"max_completion_tokens":64000}},
            {"id":"anthropic/claude-free:free","context_length":1000,"pricing":{"prompt":"0","completion":"0"}},
            {"id":"anthropic/hinnaton","context_length":1000,"pricing":{}},
            {"id":"openai/muu","context_length":1000,"pricing":{"prompt":"0.00000015","completion":"0.0000006"}}
        ]});
        let specs = parse_public(Provider::Anthropic, &list);
        assert_eq!(specs.len(), 1);
        let s = find(&specs, "claude-x-4-5-20260101").unwrap();
        assert_eq!((s.input, s.output, s.max_output), (3_000_000, 15_000_000, 64_000));
        assert_eq!(s.model, "claude-x-4-5-20260101");
        assert_eq!(parse_public(Provider::Openai, &list)[0].input, 150_000);
        // Vain OpenRouterin omissa malleissa on ilmaisversioita, ja niiden jokaisen hinnan pitää olla nolla.
        let free = json!({"data":[
            {"id":"prime-intellect/intellect-4:free","context_length":1048576,"pricing":{"prompt":"0","completion":"0","discount":0},"top_provider":{"max_completion_tokens":131072},"reasoning":{"mandatory":true,"default_enabled":true,"supported_efforts":["max","high","low"],"default_effort":"max"}},
            {"id":"a/b:free","context_length":1000,"pricing":{"prompt":"0","completion":"0","request":"0.01"}},
            {"id":"a/b:nitro","context_length":1000,"pricing":{"prompt":"0.000001","completion":"0.000001"}},
            {"id":"openrouter/free","context_length":1000,"pricing":{"prompt":"0","completion":"0"}},
            {"id":"a/b","context_length":1000,"pricing":{"prompt":"0","completion":"0"}}
        ]});
        let found = parse_public(Provider::Openrouter, &free);
        assert_eq!(found.iter().map(|s| s.model.as_str()).collect::<Vec<_>>(), ["prime-intellect/intellect-4:free"]);
        assert_eq!((found[0].input, found[0].output, found[0].context, found[0].max_output), (0, 0, 1_048_576, 131_072));
        assert_eq!(found[0].thinking, Some(Thinking { light: "low".into(), deep: "high".into() }));
        assert!(parse_public(Provider::Anthropic, &list).iter().all(|s| !s.model.contains(':')));
        assert!(find(&specs, "toinen").is_none());
        assert_eq!((s.cached, s.thinking), (None, None));
        assert_eq!(
            ollama_context(&json!({"model_info":{"qwen3.context_length":40960}})),
            Some(40960)
        );
    }
    #[test]
    fn backend_is_found_by_its_base_name() {
        let v = json!({"data":{"endpoints":[
            {"provider_name":"DeepInfra","tag":"deepinfra/fp8"},{"provider_name":"DeepInfra","tag":"deepinfra/turbo"},
            {"provider_name":"PrimeIntellect","tag":"primeintellect/mxfp8"},{"provider_name":"Tunnukseton"}
        ]}});
        let found: Vec<_> = parse_routes(&v).into_iter().map(|r| (r.slug, r.name)).collect();
        assert_eq!(found, [("deepinfra".into(), "DeepInfra".into()), ("primeintellect".into(), "PrimeIntellect".to_string())]);
        assert!(parse_routes(&json!({})).is_empty());
        let day = |used: i64, limit: Value| parse_quota(&json!({"data":{"free_model_daily_requests":{"used":used,"limit":limit,"remaining":1}}}));
        assert_eq!(day(3, json!(50)), Some(Quota { used: 3, limit: 50 }));
        assert_eq!((day(3, json!(0)), day(3, Value::Null), parse_quota(&json!({"data":{}}))), (None, None, None));
        for bad in ["malli", "a/b/c", "a/../b", "a/b?c", "/b", "a/", "../b"] {
            assert_eq!(routes(bad), Err("malli"), "{bad}");
        }
    }
    /// Kentät ovat samassa muodossa kuin julkisessa luettelossa 24.12.2026.
    #[test]
    fn thinking_levels_and_cached_price() {
        let list = |vendor: &str, reasoning: Value| json!({"data":[{"id":format!("{vendor}m"),"context_length":1000,"pricing":{"prompt":"0.000002","completion":"0.000008","input_cache_read":"0.0000002"},"reasoning":reasoning}]});
        let read = |p, vendor: &str, r| parse_public(p, &list(vendor, r))[0].clone();
        let pair = |s: Spec| s.thinking.map(|t| (t.light, t.deep));
        let set = |a: &str, b: &str| Some((a.to_string(), b.to_string()));
        let forced = json!({"mandatory":true,"supported_efforts":["max","xhigh","high","medium","low"],"default_effort":"medium"});
        let s = read(Provider::Anthropic, "anthropic/", forced.clone());
        assert_eq!(s.cached, Some(200_000));
        assert_eq!(pair(s), set("low", "medium"));
        let free = json!({"mandatory":false,"supported_efforts":["high","minimal","none"],"default_effort":"minimal"});
        assert_eq!(pair(read(Provider::Openai, "openai/", free.clone())), set("none", "high"));
        assert_eq!(pair(read(Provider::Gemini, "google/", free)), set("minimal", "high"));
        // Tasoton harkinta kytketään vain siellä, missä kytkimen muoto tunnetaan.
        assert_eq!(pair(read(Provider::Openrouter, "muu/", json!({"mandatory":false}))), set("off", "on"));
        assert_eq!(pair(read(Provider::Openrouter, "muu/", json!({"mandatory":true}))), None);
        assert_eq!(pair(read(Provider::Anthropic, "anthropic/", json!({"mandatory":false}))), None);
        assert_eq!(pair(read(Provider::Openai, "openai/", Value::Null)), None);
        assert!(ollama_thinks(&json!({"capabilities":["completion","thinking"]})) && ollama_thinks(&json!({"thinking":{"values":["low","high"]}})));
        assert!(!ollama_thinks(&json!({"thinking":{"values":[false]}})) && !ollama_thinks(&json!({"capabilities":["completion"]})));
        // Vanha tallennettu malli avautuu ilman uusia kenttiä.
        let old: Spec = serde_json::from_value(json!({"model":"m","context":1,"max_output":1,"input":1,"output":1,"source":"x"})).unwrap();
        assert_eq!((old.cached, old.thinking), (None, None));
    }
}
