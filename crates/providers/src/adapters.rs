use crate::{vault::Vault, Stream};
use reqwest::{blocking::Client, redirect::Policy, Url};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    io::{BufRead, BufReader, Read},
    net::ToSocketAddrs,
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};
type Result<T> = std::result::Result<T, &'static str>;
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    #[serde(default)]
    pub provider: Provider,
    #[serde(default)]
    pub address: String,
    #[serde(default)]
    pub route: String,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Provider {
    #[default]
    Deepseek,
    Ollama,
    LmStudio,
    Openrouter,
    Mistral,
    Custom,
    Openai,
    Anthropic,
    Gemini,
}
use Provider::*;
/// The measured usage of one response. If the service does not itemise the response, the whole amount is `output`,
/// whereupon the cost is estimated upwards.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Usage {
    pub input: i64,
    pub output: i64,
    /// The part of the input read from the service's cache. Included in the figure `input`.
    pub cached: i64,
}
impl Usage {
    pub fn total(&self) -> i64 {
        self.input.saturating_add(self.output)
    }
}
/// A response ended by the service. `cut` tells the reason if the text was left unfinished; the usage has still been billed.
/// The exception is `refused`: an overloaded service did not accept the request, so nothing was billed.
#[derive(Debug, PartialEq)]
pub struct Answer {
    pub text: String,
    pub usage: Usage,
    pub cut: Option<&'static str>,
    /// The wait asked for by the service in seconds when `cut` is `refused`.
    pub wait_s: Option<u64>,
}
impl Answer {
    fn refused(wait_s: Option<u64>) -> Self {
        Self { text: String::new(), usage: Usage::default(), cut: Some("refused"), wait_s }
    }
    fn whole(self) -> Result<(String, Usage)> {
        match self.cut {
            None => Ok((self.text, self.usage)),
            Some("refused") => Err("quota"),
            Some(_) => Err("incomplete"),
        }
    }
}
/// One model request.
pub struct Ask<'a> {
    pub model: &'a str,
    pub system: &'a str,
    pub user: &'a str,
    pub json: bool,
    /// Allows the model's own reasoning (planning and outlining). The reasoning is not stored.
    pub think: bool,
    /// The level of reasoning read from the model catalogue. A missing level leaves the service's own default in force.
    pub effort: Option<&'a str>,
    pub max_tokens: u32,
    pub timeout_s: u64,
}
impl Profile {
    pub fn charge(&self, tokens: i64, rate: i64) -> Option<i64> {
        if tokens <= 0 || rate < 0 || (!self.local() && rate == 0) {
            return None;
        }
        tokens.checked_mul(rate)
    }
    pub fn local(&self) -> bool {
        matches!(self.provider, Ollama | LmStudio)
    }
    /// OpenRouter's free model (`author/model:free`). No bill can arise from the request.
    pub fn free(&self, model: &str) -> bool {
        self.provider == Openrouter && model.strip_suffix(":free").is_some_and(|m| m.contains('/') && !m.contains(':'))
    }
    pub fn endpoint(&self, model: &str) -> Result<Url> {
        if model.is_empty() || model.trim() != model || model.chars().any(|c| c.is_control()) {
            return Err("malli");
        }
        if self.provider != Custom && !self.address.is_empty() {
            return Err("osoite");
        }
        if self.provider == Openrouter
            && (self.route.trim().is_empty()
                || model.contains(':') && !self.free(model)
                || matches!(model, "openrouter/auto" | "openrouter/free"))
        {
            return Err("reitti");
        }
        let raw = match self.provider {
            Ollama => {
                if model.contains("cloud") || model.contains('/') {
                    return Err("paikallinen malli");
                }
                "http://127.0.0.1:11434/api/chat"
            }
            LmStudio => "http://127.0.0.1:1234/v1/chat/completions",
            Deepseek => "https://api.deepseek.com/chat/completions",
            Mistral => "https://api.mistral.ai/v1/chat/completions",
            Openrouter => "https://openrouter.ai/api/v1/chat/completions",
            Custom => &self.address,
            Openai => "https://api.openai.com/v1/responses",
            Anthropic => "https://api.anthropic.com/v1/messages",
            Gemini => {
                if !model
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
                {
                    return Err("malli");
                }
                return Url::parse(&format!("https://generativelanguage.googleapis.com/v1beta/models/{model}:streamGenerateContent?alt=sse")).map_err(|_|"osoite");
            }
        };
        let url = Url::parse(raw).map_err(|_| "osoite")?;
        if !self.local()
            && (url.scheme() != "https"
                || url.port_or_known_default() != Some(443)
                || url
                    .domain()
                    .is_none_or(|d| !d.contains('.') || d.ends_with(".local"))
                || url.query().is_some()
                || url.fragment().is_some()
                || !url.username().is_empty()
                || url.password().is_some()
                || self.provider == Custom && !url.path().ends_with("/chat/completions"))
        {
            return Err("osoite");
        }
        Ok(url)
    }
    pub fn vault(&self) -> Result<Vault> {
        self.endpoint("model")?;
        if self.local() {
            return Err("Ei avainta");
        }
        if self.provider == Deepseek {
            return Ok(Vault::deepseek());
        }
        Ok(Vault::profile(&format!(
            "{:x}",
            Sha256::digest(serde_json::to_vec(self).map_err(|_| "profile")?)
        )))
    }
    /// The key with which the requests are sent. In OpenRouter the key saved for pictures is also valid for the text model
    /// if it does not have its own: the service and the account are the same.
    pub fn key(&self) -> Result<Vault> {
        let own = self.vault()?;
        Ok(if self.provider == Openrouter { own.or(Vault::pictures()) } else { own })
    }
    pub fn auth(&self) -> Option<&'static str> {
        match self.provider {
            Ollama | LmStudio => None,
            Anthropic => Some("x-api-key"),
            Gemini => Some("x-goog-api-key"),
            _ => Some("Authorization"),
        }
    }
    pub fn native_tools(&self) -> bool {
        false
    }
    pub fn request(&self, model: &str, system: &str, user: &str) -> Result<Value> {
        self.request_mode(model, system, user, true, None)
    }
    pub fn request_mode(
        &self,
        model: &str,
        system: &str,
        user: &str,
        json_mode: bool,
        max_tokens: Option<u32>,
    ) -> Result<Value> {
        self.endpoint(model)?;
        let messages = json!([{"role":"system","content":system},{"role":"user","content":user}]);
        let mut b = json!({"model":model,"messages":messages,"stream":true});
        match self.provider {
            Ollama => {
                if json_mode {
                    b["format"] = json!("json");
                }
                b["think"] = json!(false);
                if let Some(n) = max_tokens {
                    // Ollama's default window would silently cut off a long input: reserve space for the input and the response.
                    let input = (system.len() + user.len()) as u64 / 2;
                    b["options"] = json!({"num_predict":n,"num_ctx":input + u64::from(n) + 1024});
                }
            }
            LmStudio | Custom => {
                b["stream_options"] = json!({"include_usage":true});
                if let Some(n) = max_tokens {
                    b["max_tokens"] = json!(n);
                }
            }
            Openrouter => {
                b["provider"] =
                    json!({"only":[self.route],"allow_fallbacks":false,"require_parameters":true});
                if let Some(n) = max_tokens {
                    b["max_tokens"] = json!(n);
                }
            }
            Mistral | Deepseek => {
                if json_mode {
                    b["response_format"] = json!({"type":"json_object"});
                }
                if let Some(n) = max_tokens {
                    b["max_tokens"] = json!(n);
                }
                if self.provider == Deepseek {
                    // The service's default is reasoning on, and it would eat the space reserved for the response.
                    b["thinking"] = json!({"type":"disabled"});
                }
            }
            Openai => {
                b = json!({"model":model,"instructions":system,"input":user,"stream":true,"store":false});
                if json_mode {
                    b["text"] = json!({"format":{"type":"json_object"}});
                }
                if let Some(n) = max_tokens {
                    b["max_output_tokens"] = json!(n);
                }
            }
            Anthropic => {
                b = json!({"model":model,"system":system,"messages":[{"role":"user","content":user}],"stream":true,"max_tokens":max_tokens.unwrap_or(4096)})
            }
            Gemini => {
                b = json!({"systemInstruction":{"parts":[{"text":system}]},"contents":[{"role":"user","parts":[{"text":user}]}]});
                if json_mode || max_tokens.is_some() {
                    let mut cfg = json!({});
                    if json_mode {
                        cfg["responseMimeType"] = json!("application/json");
                    }
                    if let Some(n) = max_tokens {
                        cfg["maxOutputTokens"] = json!(n);
                    }
                    b["generationConfig"] = cfg;
                }
            }
        }
        Ok(b)
    }
    pub fn send(
        &self,
        model: &str,
        system: &str,
        user: &str,
        cancel: &AtomicBool,
    ) -> Result<(String, i64)> {
        self.send_mode(model, system, user, true, Some(4096), 180, cancel)
    }
    pub fn send_mode(
        &self,
        model: &str,
        system: &str,
        user: &str,
        json_mode: bool,
        max_tokens: Option<u32>,
        timeout_secs: u64,
        cancel: &AtomicBool,
    ) -> Result<(String, i64)> {
        let body = self.request_mode(model, system, user, json_mode, max_tokens)?;
        self.post(model, body, timeout_secs, cancel)?
            .whole()
            .map(|(text, usage)| (text, usage.total()))
    }
    pub fn ask(&self, a: &Ask<'_>, cancel: &AtomicBool) -> Result<Answer> {
        self.post(a.model, self.asked(a)?, a.timeout_s, cancel)
    }
    /// The request and the adjustment of reasoning in each service's own form.
    pub fn asked(&self, a: &Ask<'_>) -> Result<Value> {
        let mut body = self.request_mode(a.model, a.system, a.user, a.json, Some(a.max_tokens))?;
        let Some(level) = a.effort else {
            if self.provider == Deepseek && a.think {
                body["thinking"] = json!({"type":"enabled"});
            }
            return Ok(body);
        };
        match (self.provider, level) {
            (Deepseek, _) => body["thinking"] = json!({"type":if a.think { "enabled" } else { "disabled" }}),
            (Ollama, _) => body["think"] = json!(a.think),
            (Openrouter, "on" | "off") => body["reasoning"] = json!({"enabled":a.think}),
            (Openrouter | Openai, _) => body["reasoning"] = json!({"effort":level}),
            (Anthropic, "none") => body["thinking"] = json!({"type":"disabled"}),
            (Anthropic, _) => {
                if a.think {
                    body["thinking"] = json!({"type":"adaptive"});
                }
                body["output_config"] = json!({"effort":level});
            }
            (Gemini, _) => body["generationConfig"]["thinkingConfig"] = json!({"thinkingLevel":level.to_uppercase()}),
            // The service's own levels differ from the catalogue, but `high` suits all adjustable models.
            (Mistral, _) if a.think => body["reasoning_effort"] = json!("high"),
            (Mistral | LmStudio | Custom, _) => {}
        }
        Ok(body)
    }
    fn post(
        &self,
        model: &str,
        body: Value,
        timeout_secs: u64,
        cancel: &AtomicBool,
    ) -> Result<Answer> {
        if std::env::var_os("HEXEL_OFFLINE").is_some() || cancel.load(Ordering::Acquire) {
            return Err("offline");
        }
        let url = self.endpoint(model)?;
        let mut client = Client::builder()
            .no_proxy()
            .redirect(Policy::none())
            .timeout(Duration::from_secs(timeout_secs));
        let addr = if self.local() {
            url.socket_addrs(|| None).map_err(|_| "local")?[0]
        } else {
            let host = url.domain().ok_or("domain")?;
            let ips: Vec<_> = (host, 443).to_socket_addrs().map_err(|_| "dns")?.collect();
            let addr = hexel_policy::validate(&url, &ips)?;
            client = client.https_only(true).resolve(host, addr);
            addr
        };
        let mut req = client
            .build()
            .map_err(|_| "client")?
            .post(url)
            .json(&body);
        if let Some(header) = self.auth() {
            let key = self.key()?.read()?;
            req = if header == "Authorization" {
                req.bearer_auth(key)
            } else {
                req.header(header, key)
            };
        }
        if self.provider == Anthropic {
            req = req.header("anthropic-version", "2023-06-01")
        }
        if cancel.load(Ordering::Acquire) {
            return Err("cancelled");
        }
        let response = req.send().map_err(|_| "transport")?;
        if response.remote_addr() != Some(addr) {
            return Err("peer");
        }
        let status = response.status().as_u16();
        let header = |name: &str| response.headers().get(name).and_then(|v| v.to_str().ok()).and_then(|v| v.trim().parse::<u64>().ok());
        let wait_s = header("retry-after");
        // OpenRouter tells the reset of the limit of free models only here, in milliseconds since 1970.
        let reset_s = header("x-ratelimit-reset").filter(|_| self.provider == Openrouter).map(|at| {
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
            at.saturating_sub(now).div_ceil(1_000)
        });
        if status >= 400 {
            let mut told = vec![];
            let _ = response.take(16_384).read_to_end(&mut told);
            return declined(status, &String::from_utf8_lossy(&told), wait_s, reset_s);
        }
        self.decode_answer(status, response, cancel)
    }
    pub fn decode(
        &self,
        status: u16,
        reader: impl Read,
        cancel: &AtomicBool,
    ) -> Result<(String, i64)> {
        self.decode_usage(status, reader, cancel)
            .map(|(text, usage)| (text, usage.total()))
    }
    pub fn decode_usage(
        &self,
        status: u16,
        reader: impl Read,
        cancel: &AtomicBool,
    ) -> Result<(String, Usage)> {
        self.decode_answer(status, reader, cancel)?.whole()
    }
    pub fn decode_answer(&self, status: u16, reader: impl Read, cancel: &AtomicBool) -> Result<Answer> {
        crate::status(status)?;
        let mut lines = BufReader::new(reader.take(33554433));
        let mut length = 0;
        let mut text = String::new();
        let mut usage = None;
        let mut reply = None;
        let mut stop = false;
        let mut done = false;
        let mut why: Option<String> = None;
        let mut cut = None;
        let mut chat = Stream::default();
        let mut input = None;
        let mut cached = None;
        loop {
            if cancel.load(Ordering::Acquire) {
                return Err("cancelled");
            }
            let mut raw = String::new();
            let n = lines.read_line(&mut raw).map_err(|_| "stream")?;
            if n == 0 {
                break;
            }
            length += n;
            if length > 33554432 {
                return Err("size");
            }
            let line = raw.trim();
            if line.is_empty() || line.starts_with(':') || line.starts_with("event:") {
                continue;
            }
            if done {
                return Err("extra data");
            }
            if matches!(
                self.provider,
                Deepseek | Mistral | Custom | LmStudio | Openrouter
            ) {
                if line.starts_with("data:") && line != "data: [DONE]" {
                    let event: Value = serde_json::from_str(&line[5..]).map_err(|_| "json")?;
                    if event.get("error").is_some() {
                        return Err("provider");
                    }
                }
                chat.push(raw.as_bytes())?;
                continue;
            }
            let v: Value = serde_json::from_str(if self.provider == Ollama {
                line
            } else {
                line.strip_prefix("data:").ok_or("event")?
            })
            .map_err(|_| "json")?;
            if v.get("error").is_some() {
                return Err("provider");
            }
            let kind = v["type"].as_str().unwrap_or("");
            match self.provider {
                Ollama => {
                    if v["message"].get("tool_calls").is_some() {
                        return Err("tools");
                    }
                    text.push_str(v["message"]["content"].as_str().unwrap_or(""));
                    if v["done"] == true {
                        done = true;
                        stop = v["done_reason"] == "stop";
                        why = v["done_reason"].as_str().map(Into::into);
                        usage = add(&v["prompt_eval_count"], &v["eval_count"]);
                        reply = v["eval_count"].as_i64();
                    }
                }
                Openai => match kind {
                    "response.output_text.delta" => {
                        text.push_str(v["delta"].as_str().ok_or("delta")?)
                    }
                    "response.completed" => {
                        done = true;
                        stop = v["response"]["status"] == "completed";
                        usage = v["response"]["usage"]["total_tokens"].as_i64();
                        reply = v["response"]["usage"]["output_tokens"].as_i64();
                        cached = v["response"]["usage"]["input_tokens_details"]["cached_tokens"].as_i64();
                        why = v["response"]["status"].as_str().map(Into::into)
                    }
                    "response.incomplete" => {
                        done = true;
                        usage = v["response"]["usage"]["total_tokens"].as_i64();
                        reply = v["response"]["usage"]["output_tokens"].as_i64();
                        why = v["response"]["incomplete_details"]["reason"].as_str().map(Into::into)
                    }
                    "response.failed" | "error" => return Err("incomplete"),
                    _ => {}
                },
                Anthropic => match kind {
                    "message_start" => {
                        let u = &v["message"]["usage"];
                        cached = u["cache_read_input_tokens"].as_i64();
                        input = u["input_tokens"]
                            .as_i64()
                            .and_then(|n| {
                                n.checked_add(u["cache_read_input_tokens"].as_i64().unwrap_or(0))
                            })
                            .and_then(|n| {
                                n.checked_add(
                                    u["cache_creation_input_tokens"].as_i64().unwrap_or(0),
                                )
                            })
                    }
                    "content_block_delta" if v["delta"]["type"] == "text_delta" => {
                        text.push_str(v["delta"]["text"].as_str().ok_or("text")?)
                    }
                    "message_delta" => {
                        stop = v["delta"]["stop_reason"] == "end_turn";
                        why = v["delta"]["stop_reason"].as_str().map(Into::into);
                        usage = add(&json!(input), &v["usage"]["output_tokens"]);
                        reply = v["usage"]["output_tokens"].as_i64()
                    }
                    "message_stop" => done = true,
                    "error" => return Err("provider"),
                    _ => {}
                },
                Gemini => {
                    let c = &v["candidates"][0];
                    for p in c["content"]["parts"].as_array().into_iter().flatten() {
                        if p["thought"] != true {
                            text.push_str(p["text"].as_str().unwrap_or(""))
                        }
                    }
                    if c["finishReason"].is_string() {
                        stop = c["finishReason"] == "STOP";
                        why = c["finishReason"].as_str().map(Into::into);
                        done = true
                    }
                    if let Some(n) = v["usageMetadata"]["totalTokenCount"].as_i64() {
                        usage = Some(n);
                        reply = v["usageMetadata"]["promptTokenCount"].as_i64().map(|p| n - p);
                        cached = v["usageMetadata"]["cachedContentTokenCount"].as_i64()
                    }
                }
                _ => unreachable!(),
            }
        }
        if cancel.load(Ordering::Acquire) {
            return Err("cancelled");
        }
        if matches!(
            self.provider,
            Deepseek | Mistral | Custom | LmStudio | Openrouter
        ) {
            let (r, early) = chat.close()?;
            cut = early;
            text = r.message["content"].as_str().ok_or("text")?.into();
            usage = r.usage["total_tokens"].as_i64();
            reply = r.usage["completion_tokens"].as_i64();
            cached = r.usage["prompt_cache_hit_tokens"].as_i64().or_else(|| r.usage["prompt_tokens_details"]["cached_tokens"].as_i64());
            stop = r.message.get("tool_calls").is_none();
            done = true;
        }
        if !done {
            return Err("incomplete");
        }
        if cut.is_none() && (!stop || text.trim().is_empty()) {
            cut = Some(crate::cut_reason(why.as_deref()));
        }
        let total = usage.filter(|n| *n > 0).ok_or(if cut.is_some() { "incomplete" } else { "unknown billing" })?;
        let output = reply.filter(|n| (0..=total).contains(n)).unwrap_or(total);
        let input = total - output;
        let usage = Usage { input, output, cached: cached.filter(|n| (0..=input).contains(n)).unwrap_or(0) };
        Ok(Answer { text, usage, cut, wait_s: None })
    }
}
/// The service refused the request before processing. Only these responses prove that nothing was billed:
/// after another error (e.g. 500 or 502) the work may already have started.
pub(crate) fn declined(status: u16, told: &str, wait_s: Option<u64>, reset_s: Option<u64>) -> Result<Answer> {
    if status != 429 {
        eprintln!("Palvelu torjui pyynnön ({status}): {}", service_said(told));
    }
    match status {
        402 => Err("balance"),
        429 if told.contains("insufficient_quota") => Err("balance"),
        // The daily quota is not released by waiting a moment, so it is not tried again.
        429 if told.contains("per-day") || reset_s.is_some_and(|s| s > 1_800) => Err("daily"),
        429 | 503 | 529 => Ok(Answer::refused(wait_s.or(reset_s))),
        // The account's privacy setting blocks a model whose provider may use the inputs for training.
        404 if told.contains("data policy") => Err("training"),
        // The provider of the model does not find the model (OpenRouter passes on the provider's own 404, D52). The fault is at the service's end.
        404 if told.contains("Provider returned error") => Err("unavailable"),
        400 | 404 | 413 | 422 => Err("rejected"),
        _ => Err(crate::status(status).err().unwrap_or("transport")),
    }
}
/// The service's own explanation for the refusal on one line. The text is the service's data, not an instruction.
pub(crate) fn service_said(told: &str) -> String {
    let v: Value = serde_json::from_str(told).unwrap_or(Value::Null);
    let e = &v["error"];
    let mut said = e["message"].as_str().map_or_else(|| told.to_string(), str::to_string);
    if let Some(raw) = e["metadata"]["raw"].as_str() {
        said = format!("{said} | {raw}");
    }
    said.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(300).collect()
}
fn add(a: &Value, b: &Value) -> Option<i64> {
    a.as_i64()?.checked_add(b.as_i64()?)
}
