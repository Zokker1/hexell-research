//! Kuvamalli OpenRouterin kuvarajapinnassa. Yksi pyyntö tekee yhden kuvan.
//!
//! Hinta luetaan palvelun julkisesta luettelosta juuri ennen pyyntöä. Jos se on noussut yli
//! käyttäjän hyväksymän, pyyntöä ei lähetetä.
use crate::vault::Vault;
use reqwest::{blocking::Client, redirect::Policy, Url};
use serde_json::{json, Value};
use std::{
    io::Read,
    net::ToSocketAddrs,
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

const API: &str = "https://openrouter.ai/api/v1/images";
const MOST: u64 = 32 * 1024 * 1024;

#[derive(Debug)]
pub struct Drawn {
    pub bytes: Vec<u8>,
    /// Palvelun ilmoittama kulu, mikro-USD.
    pub cost: Option<i64>,
}
/// Syy, miksi kuvaa ei tullut. `billed` on `Some(0)`, kun pyyntöä ei lähetetty tai palvelu vastasi
/// virheellä: epäonnistuneesta kuvasta ei laskuteta. `None` tarkoittaa, että kulu jäi epäselväksi.
#[derive(Debug, PartialEq)]
pub struct Refused {
    pub reason: &'static str,
    pub billed: Option<i64>,
}
fn free(reason: &'static str) -> Refused {
    Refused { reason, billed: Some(0) }
}

/// Mallin tunniste muodossa `tekijä/malli`. Se tulee osaksi osoitetta, joten muu ei kelpaa.
pub fn valid_model(name: &str) -> bool {
    name.len() <= 120
        && name.split('/').count() == 2
        && name.split('/').all(|p| {
            p.starts_with(|c: char| c.is_ascii_alphanumeric())
                && p.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        })
}
/// Yhden kuvan hinta ylöspäin mikro-USD:na. Tokenihintaa ei muunneta arvaamalla.
pub fn price(listing: &Value) -> Option<i64> {
    let mut most: Option<i64> = None;
    for endpoint in listing["endpoints"].as_array()? {
        let lines = endpoint["pricing"].as_array()?;
        let mut all = 0;
        for line in lines {
            if line["billable"] != "output_image" {
                continue;
            }
            // Pyydetty 1K-kuva on vaakamuodossakin alle kaksi megapikseliä.
            let count = match line["unit"].as_str()? {
                "image" => 1.0,
                "megapixel" => 2.0,
                _ => return None,
            };
            all = all.max(micros(line["cost_usd"].as_f64()? * count)?);
        }
        if all == 0 {
            return None;
        }
        most = Some(most.unwrap_or(0).max(all));
    }
    most
}
fn micros(usd: f64) -> Option<i64> {
    (usd.is_finite() && (0.0..1_000.0).contains(&usd)).then(|| (usd * 1e6 - 1e-6).ceil() as i64)
}
/// Pyyntö sisältää vain ne asetukset, jotka mallin jokainen tarjoaja ilmoittaa tukevansa.
pub fn request(model: &str, prompt: &str, listing: &Value) -> Value {
    let allows = |field: &str, value: &str| {
        listing["endpoints"].as_array().is_some_and(|all| {
            !all.is_empty()
                && all.iter().all(|e| {
                    e["supported_parameters"][field]["values"]
                        .as_array()
                        .is_some_and(|v| v.iter().any(|x| x == value))
                })
        })
    };
    let mut body = json!({"model":model,"prompt":prompt,"n":1});
    for (field, wanted) in [
        ("aspect_ratio", &["16:9", "3:2", "4:3"][..]),
        ("resolution", &["1K"][..]),
        ("output_format", &["jpeg", "png"][..]),
    ] {
        if let Some(v) = wanted.iter().find(|v| allows(field, v)) {
            body[field] = json!(v);
        }
    }
    body
}
/// Tulkitsee palvelun vastauksen. Palvelun omaa virhetekstiä ei näytetä sellaisenaan.
pub fn decode(status: u16, body: impl Read) -> Result<Drawn, Refused> {
    match status {
        200..=299 => {}
        400 | 422 => return Err(free("Kuvamalli ei hyväksynyt piirtopyyntöä.")),
        401 => return Err(free("OpenRouter hylkäsi avaimen. Tarkista se asetuksista.")),
        402 => return Err(free("OpenRouter-tilin saldo ei riitä kuvaan.")),
        403 => return Err(free("OpenRouter esti pyynnön. Syy voi olla avaimen kuluraja tai kuvan aihe.")),
        404 => return Err(free("Kuvamallia ei löytynyt OpenRouterista.")),
        429 => return Err(free("Kuvapalvelu on ruuhkainen. Yritä myöhemmin uudelleen.")),
        _ => return Err(free("Kuvapalvelu ei saanut kuvaa valmiiksi.")),
    }
    let unclear = |reason| Refused { reason, billed: None };
    let mut raw = vec![];
    body.take(MOST + 1).read_to_end(&mut raw).map_err(|_| unclear("Yhteys katkesi kuvaa ladattaessa."))?;
    if raw.len() as u64 > MOST {
        return Err(unclear("Kuva on liian suuri."));
    }
    let reply: Value = serde_json::from_slice(&raw).map_err(|_| unclear("Kuvapalvelun vastausta ei voitu lukea."))?;
    let cost = reply["usage"]["cost"].as_f64().and_then(micros);
    use base64::Engine;
    match reply["data"][0]["b64_json"].as_str().map(|s| base64::engine::general_purpose::STANDARD.decode(s)) {
        Some(Ok(bytes)) if !bytes.is_empty() => Ok(Drawn { bytes, cost }),
        _ => Err(Refused { reason: "Kuvapalvelu ei palauttanut kuvaa.", billed: cost }),
    }
}
/// Julkinen luettelo mallin hinnoista ja asetuksista. Ei vaadi avainta eikä maksa.
pub fn listing(model: &str) -> Result<Value, &'static str> {
    if !valid_model(model) {
        return Err("Kuvamallin tunniste on muotoa tekijä/malli.");
    }
    let reply = send(&format!("{API}/models/{model}/endpoints"), 30, None).map_err(|e| e.reason)?;
    let body = match reply.status().as_u16() {
        200 => reply,
        404 => return Err("Kuvamallia ei löytynyt OpenRouterista."),
        _ => return Err("OpenRouterin hintaluetteloa ei saatu."),
    };
    let mut raw = vec![];
    body.take(4 * 1024 * 1024).read_to_end(&mut raw).map_err(|_| "Yhteys katkesi.")?;
    serde_json::from_slice(&raw).map_err(|_| "OpenRouterin hintaluetteloa ei voitu lukea.")
}
/// Piirtää yhden kuvan. `most` on käyttäjän hyväksymä hinta mikro-USD:na.
pub fn draw(model: &str, prompt: &str, most: i64, cancel: &AtomicBool) -> Result<Drawn, Refused> {
    let key = Vault::pictures().read().map_err(|_| free("OpenRouter-avain kuvia varten puuttuu."))?;
    let list = listing(model).map_err(free)?;
    if price(&list).is_some_and(|now| now > most) {
        return Err(free("Kuvamallin hinta on noussut. Tarkista se asetuksista."));
    }
    if cancel.load(Ordering::Acquire) {
        return Err(free("Kuva peruttiin ennen lähetystä."));
    }
    let reply = send(API, 300, Some((&key, &request(model, prompt, &list))))?;
    decode(reply.status().as_u16(), reply)
}
fn send(address: &str, seconds: u64, paid: Option<(&str, &Value)>) -> Result<reqwest::blocking::Response, Refused> {
    if std::env::var_os("HEXEL_OFFLINE").is_some() {
        return Err(free("Verkko ei ole käytössä."));
    }
    let url = Url::parse(address).map_err(|_| free("Virheellinen osoite."))?;
    let host = url.domain().ok_or(free("Virheellinen osoite."))?.to_string();
    let ips: Vec<_> = (host.as_str(), 443)
        .to_socket_addrs()
        .map_err(|_| free("OpenRouteriin ei saada yhteyttä."))?
        .collect();
    let addr = hexel_policy::validate(&url, &ips).map_err(free)?;
    let client = Client::builder()
        .no_proxy()
        .https_only(true)
        .redirect(Policy::none())
        .timeout(Duration::from_secs(seconds))
        .resolve(&host, addr)
        .build()
        .map_err(|_| free("Yhteyttä ei voitu avata."))?;
    let call = match paid {
        Some((key, body)) => client.post(url).bearer_auth(key).json(body),
        None => client.get(url),
    };
    let reply = call.send().map_err(|e| Refused {
        reason: "Yhteys OpenRouteriin katkesi.",
        // Jos yhteyttä ei saatu auki, pyyntö ei lähtenyt eikä maksa.
        billed: (paid.is_none() || e.is_connect()).then_some(0),
    })?;
    if reply.remote_addr() != Some(addr) {
        return Err(Refused { reason: "Yhteys ohjautui väärään osoitteeseen.", billed: None });
    }
    Ok(reply)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn list(unit: &str, usd: f64) -> Value {
        json!({"id":"meta/muse-image-2","endpoints":[{"supported_parameters":{"resolution":{"type":"enum","values":["512","1K"]},"aspect_ratio":{"type":"enum","values":["1:1","16:9"]},"output_format":{"type":"enum","values":["png","jpeg","webp"]}},"pricing":[{"billable":"input_reference","unit":"image","cost_usd":9},{"billable":"output_image","unit":unit,"cost_usd":usd}]}]})
    }
    #[test]
    fn price_and_settings_come_from_listing() {
        assert_eq!(price(&list("image", 0.01)), Some(10_000));
        assert_eq!(price(&list("megapixel", 0.003)), Some(6_000));
        assert_eq!(price(&list("token", 0.0000024)), None);
        assert_eq!((price(&json!({"endpoints":[]})), price(&json!({}))), (None, None));
        let mut two = list("image", 0.01);
        two["endpoints"].as_array_mut().unwrap().push(json!({"pricing":[{"billable":"output_image","unit":"image","cost_usd":0.04}],"supported_parameters":{"aspect_ratio":{"values":["16:9"]}}}));
        assert_eq!(price(&two), Some(40_000));
        let body = request("meta/muse-image-2", "p", &list("image", 0.01));
        assert_eq!(body, json!({"model":"meta/muse-image-2","prompt":"p","n":1,"aspect_ratio":"16:9","resolution":"1K","output_format":"jpeg"}));
        // Asetusta, jota jokin tarjoaja ei tue, ei lähetetä.
        assert_eq!(request("a/b", "p", &two), json!({"model":"a/b","prompt":"p","n":1,"aspect_ratio":"16:9"}));
        assert!(valid_model("black-forest-labs/flux-3-image.klein"));
        for bad in ["", "malli", "a/b/c", "../x", "a/..", "a/b?c", "a /b", "a/b:free"] {
            assert!(!valid_model(bad), "{bad}");
        }
    }
    #[test]
    fn reply_gives_image_and_real_cost() {
        let ok = br#"{"created":1,"data":[{"b64_json":"aGVp","media_type":"image/jpeg"}],"usage":{"cost":0.01}}"#;
        let d = decode(200, &ok[..]).unwrap();
        assert_eq!((d.bytes.as_slice(), d.cost), (&b"hei"[..], Some(10_000)));
        assert_eq!(decode(200, &br#"{"data":[{"b64_json":"aGVp"}]}"#[..]).unwrap().cost, None);
        // Virhevastaus ei maksa. Epäselvä vastaus jää epäselväksi.
        for code in [400, 401, 402, 403, 404, 429, 500, 502] {
            assert_eq!(decode(code, &b"{}"[..]).unwrap_err().billed, Some(0));
        }
        assert_eq!(decode(200, &b"rikki"[..]).unwrap_err().billed, None);
        assert_eq!(decode(200, &br#"{"data":[],"usage":{"cost":0.02}}"#[..]).unwrap_err().billed, Some(20_000));
        assert_eq!(decode(200, &br#"{"data":[{"b64_json":"%%"}]}"#[..]).unwrap_err().billed, None);
    }
}
