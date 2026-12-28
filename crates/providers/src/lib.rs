pub mod adapters;
pub mod catalog;
#[cfg(test)]
mod contracts;
pub mod images;
pub mod search;
pub mod vault;
pub fn public_status(configured: bool) -> serde_json::Value {
    serde_json::json!({"configured":configured,"provider":"DeepSeek","roles":["director","researcher","reviewer","writer"],"model":"deepseek-flash","tools":"unverified"})
}
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub fn status(code: u16) -> Result<(), &'static str> {
    match code {
        200..=299 => Ok(()),
        401 | 403 => Err("unauthorized"),
        429 => Err("quota"),
        _ => Err("transport"),
    }
}
/// Why the service ended the response midway. The identifiers vary by service.
pub fn cut_reason(finish: Option<&str>) -> &'static str {
    match finish.unwrap_or("") {
        "length" | "max_tokens" | "MAX_TOKENS" | "max_output_tokens" | "model_context_window_exceeded" => "length",
        "content_filter" | "refusal" | "SAFETY" | "PROHIBITED_CONTENT" | "BLOCKLIST" | "RECITATION" | "SPII" => "filtered",
        "insufficient_system_resource" => "busy",
        "stop" | "end_turn" | "STOP" | "completed" => "empty",
        _ => "ended",
    }
}
#[derive(Default)]
pub struct Stream {
    buffer: Vec<u8>,
    text: String,
    continuation: String,
    calls: BTreeMap<u64, (String, String, String)>,
    finish: Option<String>,
    usage: Option<Value>,
    done: bool,
    cancelled: bool,
}
pub struct Reply {
    pub message: Value,
    pub usage: Value,
}
impl Stream {
    pub fn cancel(&mut self) {
        *self = Self {
            cancelled: true,
            ..Self::default()
        }
    }
    pub fn push(&mut self, chunk: &[u8]) -> Result<(), &'static str> {
        if self.cancelled {
            return Err("cancelled");
        }
        self.buffer.extend_from_slice(chunk);
        while let Some(i) = self.buffer.iter().position(|b| *b == 10) {
            let line: Vec<u8> = self.buffer.drain(..=i).collect();
            let line = std::str::from_utf8(&line).map_err(|_| "encoding")?.trim();
            if line.is_empty() || line.starts_with(':') {
                continue;
            }
            let data = line.strip_prefix("data:").ok_or("invalid event")?.trim();
            if self.done {
                return Err("extra data");
            }
            if data == "[DONE]" {
                self.done = true;
                continue;
            }
            let v: Value = serde_json::from_str(data).map_err(|_| "invalid JSON")?;
            if !v["usage"].is_null() {
                self.usage = Some(v["usage"].clone())
            }
            let c = &v["choices"][0];
            if let Some(reason) = c["finish_reason"].as_str() {
                self.finish = Some(reason.into())
            }
            let delta = &c["delta"];
            self.text.push_str(delta["content"].as_str().unwrap_or(""));
            // Mistral's reasoning model sends the beginning of the response as a list that also has reasoning.
            for part in delta["content"].as_array().into_iter().flatten().filter(|p| p["type"] == "text") {
                self.text.push_str(part["text"].as_str().unwrap_or(""));
            }
            self.continuation
                .push_str(delta["reasoning_content"].as_str().unwrap_or(""));
            for call in delta["tool_calls"].as_array().into_iter().flatten() {
                let item = self
                    .calls
                    .entry(call["index"].as_u64().ok_or("missing index")?)
                    .or_default();
                item.0.push_str(call["id"].as_str().unwrap_or(""));
                item.1
                    .push_str(call["function"]["name"].as_str().unwrap_or(""));
                item.2
                    .push_str(call["function"]["arguments"].as_str().unwrap_or(""));
            }
        }
        Ok(())
    }
    pub fn finish(self) -> Result<Reply, &'static str> {
        match self.close()? {
            (reply, None) => Ok(reply),
            _ => Err("incomplete"),
        }
    }
    /// The response, and the reason if it was left unfinished. A response left unfinished has also been billed, so its usage is kept.
    pub fn close(self) -> Result<(Reply, Option<&'static str>), &'static str> {
        if self.cancelled {
            return Err("cancelled");
        }
        if !self.done || !self.buffer.is_empty() {
            return Err("unknown billing");
        }
        let mut message = json!({"role":"assistant","content":self.text});
        if !self.continuation.is_empty() {
            message["reasoning_content"] = json!(self.continuation)
        }
        let mut cut = None;
        match self.finish.as_deref() {
            Some("stop") if !self.text.trim().is_empty() && self.calls.is_empty() => {}
            Some("tool_calls") if !self.calls.is_empty() => {
                let mut list = vec![];
                for (_, (id, name, args)) in self.calls {
                    if id.is_empty()
                        || name.is_empty()
                        || !serde_json::from_str::<Value>(&args)
                            .map_err(|_| "arguments")?
                            .is_object()
                    {
                        return Err("bad tool");
                    }
                    list.push(json!({"id":id,"type":"function","function":{"name":name,"arguments":args}}))
                }
                message["tool_calls"] = json!(list);
            }
            other => cut = Some(cut_reason(other)),
        }
        let usage = self
            .usage
            .filter(|u| u["total_tokens"].as_u64().is_some())
            .ok_or(if cut.is_some() { "incomplete" } else { "unknown billing" })?;
        Ok((Reply { message, usage }, cut))
    }
}
pub fn followup(
    messages: &mut Vec<Value>,
    reply: Reply,
    outputs: &BTreeMap<String, String>,
) -> Result<(), &'static str> {
    let calls = reply.message["tool_calls"].as_array().ok_or("no calls")?;
    let mut additions = vec![reply.message.clone()];
    let mut seen = std::collections::HashSet::new();
    for c in calls {
        let id = c["id"].as_str().ok_or("id")?;
        if !seen.insert(id) {
            return Err("duplicate");
        }
        additions.push(json!({"role":"tool","tool_call_id":id,"content":outputs.get(id).ok_or("missing result")?}));
    }
    messages.extend(additions);
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    fn send(s: &mut Stream, v: Value) {
        for b in format!("data: {v}\r\n\r\n").as_bytes() {
            s.push(&[*b]).unwrap()
        }
    }
    fn start(s: &mut Stream) {
        send(
            s,
            json!({"choices":[{"delta":{"tool_calls":[{"id":"c1","index":0,"function":{"name":"lookup","arguments":"{\"q\":"}}]}}]}),
        )
    }
    #[test]
    fn wire() {
        let mut s = Stream::default();
        start(&mut s);
        send(
            &mut s,
            json!({"choices":[{"delta":{"tool_calls":[{"index":0,"function":{"arguments":"\"järvi\"}"}}]},"finish_reason":"tool_calls"}],"usage":{"total_tokens":153}}),
        );
        s.push(b"data: [DONE]\n\n").unwrap();
        let r = s.finish().unwrap();
        assert_eq!(r.usage["total_tokens"], 153);
        let mut msgs = vec![];
        followup(
            &mut msgs,
            r,
            &[("c1".to_string(), "test result".to_string())].into(),
        )
        .unwrap();
        assert_eq!(msgs[1]["tool_call_id"], "c1");
        assert_eq!(
            msgs[0]["tool_calls"][0]["function"]["arguments"],
            "{\"q\":\"järvi\"}"
        );
    }
    #[test]
    fn errors() {
        assert_eq!(status(401), Err("unauthorized"));
        assert_eq!(status(429), Err("quota"));
        assert!(Stream::default().finish().is_err());
        for reason in ["stop", "length"] {
            let mut s = Stream::default();
            send(
                &mut s,
                json!({"choices":[{"delta":{"content":" "},"finish_reason":reason}],"usage":{"total_tokens":2}}),
            );
            s.push(b"data: [DONE]\n").unwrap();
            assert!(s.finish().is_err());
        }
        // The cost and reason of a response left unfinished are kept; without usage information the cost is unclear.
        for (finish, usage, want) in [("length", json!({"total_tokens":9}), Ok("length")), ("insufficient_system_resource", json!({"total_tokens":9}), Ok("busy")), ("length", Value::Null, Err("incomplete"))] {
            let mut s = Stream::default();
            send(&mut s, json!({"choices":[{"delta":{"content":"{\"a\":"},"finish_reason":finish}],"usage":usage}));
            s.push(b"data: [DONE]\n").unwrap();
            assert_eq!(s.close().map(|(r, cut)| (r.usage["total_tokens"].as_i64(), cut)), want.map(|w| (Some(9), Some(w))));
        }
    }
    #[test]
    fn stream_cancel() {
        let mut s = Stream::default();
        start(&mut s);
        s.cancel();
        assert_eq!(s.push(b"x"), Err("cancelled"));
        assert!(s.finish().is_err());
        let mut fresh = Stream::default();
        send(
            &mut fresh,
            json!({"choices":[{"delta":{"content":"ok"},"finish_reason":"stop"}],"usage":{"total_tokens":3}}),
        );
        fresh.push(b"data: [DONE]\n").unwrap();
        let r = fresh.finish().unwrap();
        assert!(r.message.get("tool_calls").is_none())
    }
    #[test]
    fn credentials() {
        let v = vault::Vault::temporary();
        let initial = "TEST_ONLY_KEY_A";
        v.set(initial).unwrap();
        assert_eq!(v.read().unwrap(), initial);
        v.set("TEST_ONLY_KEY_B").unwrap();
        assert!(v.read().unwrap() != initial);
        // Its own key goes first, and the other is valid only when it is missing.
        let spare = vault::Vault::temporary();
        spare.set("TEST_ONLY_KEY_C").unwrap();
        let v = v.or(vault::Vault::temporary());
        assert_eq!(v.read().unwrap(), "TEST_ONLY_KEY_B");
        let chosen = vault::Vault::temporary().or(spare);
        assert_eq!(chosen.read().unwrap(), "TEST_ONLY_KEY_C");
        chosen.delete().unwrap();
        v.delete().unwrap();
        assert!(!v.exists());
        assert!(!public_status(false).to_string().contains("TEST_ONLY_KEY"));
    }
}

fn client() -> Result<reqwest::blocking::Client, &'static str> {
    if std::env::var_os("HEXEL_OFFLINE").is_some() {
        return Err("Offline");
    }
    reqwest::blocking::Client::builder()
        .no_proxy()
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .timeout(std::time::Duration::from_secs(60))
        .build()
        .map_err(|_| "TLS")
}
pub fn models() -> Result<Vec<String>, &'static str> {
    let r = client()?
        .get("https://api.deepseek.com/models")
        .bearer_auth(vault::Vault::deepseek().read()?)
        .send()
        .map_err(|_| "transport")?;
    status(r.status().as_u16())?;
    let list = r.json::<Value>().map_err(|_| "invalid response")?;
    Ok(list["data"]
        .as_array()
        .ok_or("invalid list")?
        .iter()
        .filter_map(|m| m["id"].as_str().map(String::from))
        .collect())
}
pub fn complete(
    model: &str,
    messages: &[Value],
    cancel: &std::sync::atomic::AtomicBool,
) -> Result<Reply, &'static str> {
    use std::io::Read;
    let cancelled = || cancel.load(std::sync::atomic::Ordering::Acquire);
    if cancelled() {
        return Err("cancelled");
    }
    let mut r = client()?
        .post("https://api.deepseek.com/chat/completions")
        .bearer_auth(vault::Vault::deepseek().read()?)
        .json(&json!({"model":model,"messages":messages,"stream":true,"response_format":{"type":"json_object"}}))
        .send()
        .map_err(|_| "unknown billing")?;
    status(r.status().as_u16())?;
    let mut s = Stream::default();
    let mut buf = [0; 8192];
    let mut bytes = 0;
    loop {
        if cancelled() {
            s.cancel();
            return Err("cancelled");
        }
        let n = r.read(&mut buf).map_err(|_| "unknown billing")?;
        if n == 0 {
            break;
        }
        bytes += n;
        if bytes > 32 * 1024 * 1024 {
            return Err("response too large");
        }
        s.push(&buf[..n])?;
    }
    if cancelled() {
        return Err("cancelled");
    }
    s.finish()
}
