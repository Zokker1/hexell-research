//! The limits and prices of the models. The user does not have to enter them by hand.
//!
//! Order: a local service tells its own limits, DeepSeek's checked list prices are included
//! in the application and the information of the other services is read from OpenRouter's public model catalogue.
//! The request to the catalogue contains no key, question or other information of the user.
use crate::adapters::{Profile, Provider};
use serde::{Deserialize, Serialize};
use serde_json::Value;

type Result<T> = std::result::Result<T, &'static str>;

/// The prices are micro-USD / million tokens, so that prices of less than a dollar per million are not rounded up.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Spec {
    pub model: String,
    pub context: i64,
    pub max_output: i64,
    pub input: i64,
    pub output: i64,
    /// The price of input read from the service's cache. A missing price = the full price, so that the cost does not look too small.
    #[serde(default)]
    pub cached: Option<i64>,
    /// The levels of reasoning. Missing if the model's reasoning cannot be adjusted or there is no information about it.
    #[serde(default)]
    pub thinking: Option<Thinking>,
    /// Where the information comes from (shown to the user).
    pub source: String,
}
/// The level of reasoning by the service's own name: for straightforward work and for planning. `off` and `on` if there are no levels.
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
    /// The `reasoning` field of the public model catalogue. Compulsory reasoning cannot be switched off, but it can be kept short.
    fn listed(provider: Provider, r: &Value) -> Option<Self> {
        if !r.is_object() {
            return None;
        }
        let known: Vec<&str> = r["supported_efforts"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        // Google's own interface does not know the level `none`.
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
/// DeepSeek's list prices for peak hours (the most expensive level), checked 23.12.2026:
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
/// `claude-x-4.5` and `claude-x-4-5-20260101` are the same model.
fn normal(name: &str) -> String {
    let name = name.to_lowercase().replace('.', "-");
    match name.rsplit_once('-') {
        Some((head, tail)) if tail.len() == 8 && tail.bytes().all(|b| b.is_ascii_digit()) => {
            head.into()
        }
        _ => name,
    }
}
/// A dollars/token string into micro-USD per million tokens, rounded up.
fn rate(v: &Value) -> Option<i64> {
    let usd: f64 = v.as_str()?.parse().ok()?;
    (usd.is_finite() && (0.0..1.0).contains(&usd)).then(|| (usd * 1e12 - 1e-3).ceil().max(0.0) as i64)
}
/// Extracts the service's models from the public catalogue. A deficient row is skipped, not guessed.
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
            // Every price of a free model must be zero. The zero price of another model is missing information.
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
/// A backend provider that offers the model in OpenRouter.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Route {
    pub slug: String,
    pub name: String,
}
/// Different versions of the same service (`deepinfra/fp8`, `deepinfra/turbo`) belong to the same basic identifier.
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
/// The model's backend providers from the public catalogue. Does not require a key and costs nothing.
pub fn routes(model: &str) -> Result<Vec<Route>> {
    let plain = |s: &str| !s.is_empty() && !s.starts_with('.') && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-:".contains(&b));
    if !model.split_once('/').is_some_and(|(maker, name)| plain(maker) && plain(name)) {
        return Err("malli");
    }
    Ok(parse_routes(&json(client(false)?.get(format!("https://openrouter.ai/api/v1/models/{model}/endpoints")))?))
}
/// The account's free model requests today (UTC day).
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
/// The day's free requests from OpenRouter's account information. The query costs nothing and uses no requests.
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
/// The models that can be chosen from the service with their limits.
pub fn list(profile: &Profile) -> Result<Vec<Spec>> {
    match profile.provider {
        Provider::Deepseek => Ok(match crate::models() {
            Ok(ids) => ids
                .iter()
                .filter_map(|m| builtin(Provider::Deepseek, m))
                .collect(),
            // Without a key or connection the known models can still be chosen.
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
/// Models that cannot reason reject a request in which reasoning is on.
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
        // Only OpenRouter's own models have free versions, and every price of them must be zero.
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
    /// The fields are in the same form as in the public catalogue on 24.12.2026.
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
        // Reasoning without levels is switched on only where the form of the switch is known.
        assert_eq!(pair(read(Provider::Openrouter, "muu/", json!({"mandatory":false}))), set("off", "on"));
        assert_eq!(pair(read(Provider::Openrouter, "muu/", json!({"mandatory":true}))), None);
        assert_eq!(pair(read(Provider::Anthropic, "anthropic/", json!({"mandatory":false}))), None);
        assert_eq!(pair(read(Provider::Openai, "openai/", Value::Null)), None);
        assert!(ollama_thinks(&json!({"capabilities":["completion","thinking"]})) && ollama_thinks(&json!({"thinking":{"values":["low","high"]}})));
        assert!(!ollama_thinks(&json!({"thinking":{"values":[false]}})) && !ollama_thinks(&json!({"capabilities":["completion"]})));
        // An old saved model opens without the new fields.
        let old: Spec = serde_json::from_value(json!({"model":"m","context":1,"max_output":1,"input":1,"output":1,"source":"x"})).unwrap();
        assert_eq!((old.cached, old.thinking), (None, None));
    }
}
