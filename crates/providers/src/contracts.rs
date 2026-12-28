use crate::adapters::{Profile, Provider::*};
use serde_json::{json, Value};
use std::sync::atomic::AtomicBool;
fn check(p: crate::adapters::Provider) {
    let profile = Profile {
        provider: p,
        address: if p == Custom {
            "https://example.org/v1/chat/completions".into()
        } else {
            String::new()
        },
        route: if p == Openrouter {
            "example".into()
        } else {
            String::new()
        },
    };
    let endpoint = profile.endpoint("demo").unwrap();
    let b = profile
        .request("demo", "system instruction", "question")
        .unwrap();
    assert!(b.to_string().contains("system instruction") && b.to_string().contains("question"));
    assert_eq!(
        profile.auth(),
        match p {
            Ollama | LmStudio => None,
            Anthropic => Some("x-api-key"),
            Gemini => Some("x-goog-api-key"),
            _ => Some("Authorization"),
        }
    );
    if p == Openrouter {
        assert_eq!(b["provider"]["allow_fallbacks"], false);
        assert_eq!(b["provider"]["only"], json!(["example"]))
    }
    let text = r#"{"answer":"kyllä"}"#;
    let events: Vec<Value> = match p {
        Ollama => vec![
            json!({"message":{"content":text},"done":false}),
            json!({"done":true,"done_reason":"stop","eval_count":3,"prompt_eval_count":4}),
        ],
        Openai => vec![
            json!({"type":"response.output_text.delta","delta":text}),
            json!({"type":"response.completed","response":{"status":"completed","usage":{"total_tokens":7}}}),
        ],
        Anthropic => vec![
            json!({"type":"message_start","message":{"usage":{"input_tokens":4}}}),
            json!({"type":"content_block_delta","delta":{"type":"text_delta","text":text}}),
            json!({"type":"message_delta","delta":{"stop_reason":"end_turn"},"usage":{"output_tokens":3}}),
            json!({"type":"message_stop"}),
        ],
        Gemini => vec![
            json!({"candidates":[{"content":{"parts":[{"thought":true,"text":"private"},{"text":text}]}}]}),
            json!({"candidates":[{"finishReason":"STOP"}],"usageMetadata":{"totalTokenCount":7}}),
        ],
        _ => vec![
            json!({"choices":[{"delta":{"content":text}}]}),
            json!({"choices":[{"finish_reason":"stop","delta":{}}],"usage":{"total_tokens":7}}),
        ],
    };
    let mut raw = events
        .iter()
        .map(|v| {
            if p == Ollama {
                format!("{v}\n")
            } else {
                format!("data: {v}\n\n")
            }
        })
        .collect::<String>();
    if !matches!(p, Ollama | Openai | Anthropic | Gemini) {
        raw.push_str("data: [DONE]\n\n")
    }
    let read = |code, bytes: &[u8], cancel| {
        profile.decode(
            code,
            std::io::BufReader::with_capacity(1, bytes),
            &AtomicBool::new(cancel),
        )
    };
    assert_eq!(read(200, raw.as_bytes(), false), Ok((text.into(), 7)));
    let (_, tokens) = read(200, raw.as_bytes(), false).unwrap();
    assert_eq!(profile.charge(tokens, 3), Some(21));
    assert_eq!(profile.charge(tokens, 0), profile.local().then_some(0));
    assert_eq!(profile.charge(tokens, i64::MAX), None);
    assert!(read(200, &raw.as_bytes()[..raw.len() / 2], false).is_err());
    assert_eq!(read(200, raw.as_bytes(), true), Err("cancelled"));
    assert_eq!(read(429, b"", false), Err("quota"));
    assert_eq!(read(401, b"", false), Err("unauthorized"));
    assert!(read(200, b"data: {}\n", false).is_err());
    println!("{} {p:?} {:?} 7 tokens; interrupted, 429, 401 and cancelled rejected. Synthetic input: {raw}",endpoint,profile.auth());
}
#[test]
fn ollama() {
    check(Ollama)
}
#[test]
fn lm_studio() {
    check(LmStudio)
}
#[test]
fn openrouter() {
    check(Openrouter)
}
#[test]
fn mistral() {
    check(Mistral)
}
#[test]
fn custom() {
    check(Custom)
}
#[test]
fn openai() {
    check(Openai)
}
#[test]
fn anthropic() {
    check(Anthropic)
}
#[test]
fn gemini() {
    check(Gemini)
}
#[test]
fn deepseek() {
    check(Deepseek)
}
#[test]
fn local() {
    for (p, expected) in [
        (Ollama, "http://127.0.0.1:11434/api/chat"),
        (LmStudio, "http://127.0.0.1:1234/v1/chat/completions"),
    ] {
        let mut profile = Profile {
            provider: p,
            ..Default::default()
        };
        assert_eq!(profile.endpoint("model").unwrap().as_str(), expected);
        assert!(profile.vault().is_err());
        if p == Ollama {
            assert!(profile.endpoint("model:cloud").is_err())
        }
        profile.address = "https://example.com".into();
        assert!(profile.endpoint("model").is_err());
    }
    for addr in [
        "https://localhost/v1/chat/completions",
        "http://example.org/chat/completions",
        "https://127.0.0.1/chat/completions",
        "https://example.org/chat/completions?key=secret",
    ] {
        assert!(Profile {
            provider: Custom,
            address: addr.into(),
            ..Default::default()
        }
        .endpoint("model")
        .is_err())
    }
}
#[test]
fn tools() {
    for provider in [
        Deepseek, Ollama, LmStudio, Openrouter, Mistral, Custom, Openai, Anthropic, Gemini,
    ] {
        let p = Profile {
            provider,
            ..Default::default()
        };
        assert!(!p.native_tools());
    }
}

#[test]
fn usage_split_and_thinking() {
    let p = Profile::default();
    let raw = "data: {\"choices\":[{\"delta\":{\"content\":\"ok\"}}]}\n\ndata: {\"choices\":[{\"finish_reason\":\"stop\",\"delta\":{}}],\"usage\":{\"total_tokens\":10,\"completion_tokens\":3}}\n\ndata: [DONE]\n\n";
    let (_, u) = p.decode_usage(200, raw.as_bytes(), &AtomicBool::new(false)).unwrap();
    assert_eq!((u.input, u.output), (7, 3));
    let b = p.request_mode("deepseek-flash", "s", "u", true, Some(100)).unwrap();
    assert_eq!(b["thinking"]["type"], "disabled");
}
/// The fields of the requests have been checked from the services' own instructions on 24.12.2026.
#[test]
fn thinking_is_asked_in_each_services_own_way() {
    use crate::adapters::Ask;
    let body = |provider, effort, think| {
        let route = if provider == Openrouter { "example".into() } else { String::new() };
        let ask = Ask { model: "demo", system: "s", user: "u", json: true, think, effort, max_tokens: 100, timeout_s: 1 };
        Profile { provider, route, ..Profile::default() }.asked(&ask).unwrap()
    };
    assert_eq!(body(Deepseek, None, true)["thinking"]["type"], "enabled");
    assert_eq!(body(Deepseek, Some("off"), false)["thinking"]["type"], "disabled");
    assert_eq!(body(Openai, Some("medium"), true)["reasoning"], json!({"effort":"medium"}));
    assert_eq!(body(Openrouter, Some("low"), false)["reasoning"], json!({"effort":"low"}));
    assert_eq!(body(Openrouter, Some("off"), false)["reasoning"], json!({"enabled":false}));
    let claude = body(Anthropic, Some("medium"), true);
    assert_eq!((&claude["thinking"]["type"], &claude["output_config"]["effort"]), (&json!("adaptive"), &json!("medium")));
    let quick = body(Anthropic, Some("low"), false);
    assert!(quick.get("thinking").is_none() && quick["output_config"]["effort"] == "low");
    assert_eq!(body(Anthropic, Some("none"), false)["thinking"]["type"], "disabled");
    let gemini = body(Gemini, Some("low"), false);
    assert_eq!((&gemini["generationConfig"]["thinkingConfig"]["thinkingLevel"], &gemini["generationConfig"]["maxOutputTokens"]), (&json!("LOW"), &json!(100)));
    assert_eq!(body(Mistral, Some("low"), true)["reasoning_effort"], "high");
    assert_eq!((body(Ollama, Some("on"), true)["think"].clone(), body(Ollama, None, true)["think"].clone()), (json!(true), json!(false)));
    // When there is no information about the model's reasoning, no field that the service could reject is added to the request.
    for p in [Openai, Anthropic, Gemini, Mistral, Openrouter] {
        let plain = body(p, None, true).to_string();
        assert!(!["reasoning", "thinking", "effort"].iter().any(|f| plain.contains(f)), "{plain}");
    }
}
#[test]
fn refused_request_is_told_apart_from_an_unclear_one() {
    use crate::adapters::declined;
    let busy = |code| declined(code, "", Some(7), None).map(|a| (a.cut, a.wait_s, a.usage.total()));
    for code in [429, 503, 529] {
        assert_eq!(busy(code), Ok((Some("refused"), Some(7), 0)));
    }
    assert_eq!(declined(429, r#"{"error":{"code":"insufficient_quota"}}"#, None, None).unwrap_err(), "balance");
    // A free model's minute limit is waited out, the daily limit is not released by waiting.
    assert_eq!(declined(429, "", None, Some(12)).map(|a| (a.cut, a.wait_s)), Ok((Some("refused"), Some(12))));
    assert_eq!(declined(429, "", None, Some(40_000)).unwrap_err(), "daily");
    assert_eq!(declined(429, r#"{"error":{"message":"Rate limit exceeded: free-models-per-day"}}"#, None, None).unwrap_err(), "daily");
    assert_eq!(declined(404, r#"{"error":{"message":"No endpoints found matching your data policy"}}"#, None, None).unwrap_err(), "training");
    assert_eq!(declined(404, "", None, None).unwrap_err(), "rejected");
    // Observed on 28.12.2026 with the free version of Nemotron 3 Ultra (identifiers changed): the provider does not find the model.
    let gone = r#"{"error":{"message":"Provider returned error","code":404,"metadata":{"raw":"{\"status\":404,\"title\":\"Not Found\",\"detail\":\"Function 'f-1': Not found for account 'a-1'\"}","provider_name":"Nvidia"}}}"#;
    assert_eq!(declined(404, gone, None, None).unwrap_err(), "unavailable");
    // A provider's 400 concerns the request itself, so it does not tell that the model is gone.
    assert_eq!(declined(400, &gone.replace("404", "400"), None, None).unwrap_err(), "rejected");
    assert_eq!(
        crate::adapters::service_said(gone),
        r#"Provider returned error | {"status":404,"title":"Not Found","detail":"Function 'f-1': Not found for account 'a-1'"}"#
    );
    assert_eq!(crate::adapters::service_said("<html>\n  ei  json\n</html>"), "<html> ei json </html>");
    assert_eq!(crate::adapters::service_said(&"x".repeat(500)).chars().count(), 300);
    assert_eq!((busy(402), busy(400), busy(401)), (Err("balance"), Err("rejected"), Err("unauthorized")));
    // After these the work may have started and cost money, so they are not repeated by themselves.
    for code in [500, 502, 504] {
        assert_eq!(busy(code), Err("transport"));
    }
}
#[test]
fn cached_input_is_read_and_reasoning_is_left_out() {
    let deepseek = Profile::default();
    let read = |p: &Profile, raw: String| p.decode_answer(200, raw.as_bytes(), &AtomicBool::new(false)).unwrap();
    let last = |usage: Value| format!("data: {}\n\ndata: [DONE]\n\n", json!({"choices":[{"finish_reason":"stop","delta":{"content":"valmis"}}],"usage":usage}));
    let a = read(&deepseek, last(json!({"total_tokens":120,"completion_tokens":20,"prompt_cache_hit_tokens":64})));
    assert_eq!((a.usage.input, a.usage.output, a.usage.cached), (100, 20, 64));
    let b = read(&deepseek, last(json!({"total_tokens":120,"completion_tokens":20,"prompt_tokens_details":{"cached_tokens":999}})));
    assert_eq!(b.usage.cached, 0, "mahdoton luku ei alenna hintaa");
    let mistral = Profile { provider: Mistral, ..Profile::default() };
    let list = json!({"choices":[{"delta":{"content":[{"type":"thinking","thinking":[{"type":"text","text":"yksityinen"}]},{"type":"text","text":"Vastaus "}]}}]});
    let c = read(&mistral, format!("data: {list}\n\n{}", last(json!({"total_tokens":9}))));
    assert_eq!(c.text, "Vastaus valmis");
}
#[test]
fn only_the_free_variant_is_free() {
    let p = Profile { provider: Openrouter, route: "primeintellect".into(), ..Profile::default() };
    assert!(p.free("prime-intellect/intellect-4:free") && p.endpoint("prime-intellect/intellect-4:free").is_ok());
    for other in ["prime-intellect/intellect-4", "a/b:nitro", "a/b:x:free", ":free", "openrouter/free"] {
        assert!(!p.free(other), "{other}");
    }
    // Other suffixes and routers would change the model, the backend provider or the price without the user knowing.
    for refused in ["a/b:nitro", "a/b:floor", "a/b:x:free", "openrouter/auto", "openrouter/free"] {
        assert_eq!(p.endpoint(refused), Err("reitti"), "{refused}");
    }
    assert!(Profile { route: String::new(), ..p.clone() }.endpoint("a/b:free").is_err());
    assert!(!Profile { provider: Custom, ..p }.free("a/b:free"));
}
