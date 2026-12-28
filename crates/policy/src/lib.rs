use reqwest::{blocking::Client, redirect::Policy, Url};
use std::{
    io::Read,
    net::{IpAddr, SocketAddr, ToSocketAddrs},
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};
pub type Result<T> = std::result::Result<T, &'static str>;

fn public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => {
            let [a, b, c, _] = v.octets();
            !matches!(a, 0 | 10 | 127 | 224..=255)
                && !matches!(
                    (a, b),
                    (100, 64..=127) | (169, 254) | (172, 16..=31) | (192, 168) | (198, 18..=19)
                )
                && !matches!(
                    (a, b, c),
                    (192, 0, 0 | 2) | (192, 88, 99) | (198, 51, 100) | (203, 0, 113)
                )
        }
        IpAddr::V6(v) => {
            let [a, b, ..] = v.segments();
            (0x2000..=0x3fff).contains(&a)
                && a != 0x2002
                && !(a == 0x2001 && (b <= 0x1ff || b == 0xdb8))
                && !(a == 0x3fff && b < 4096)
        }
    }
}
pub fn validate(url: &Url, ips: &[SocketAddr]) -> Result<SocketAddr> {
    if url.scheme() != "https"
        || url.port_or_known_default() != Some(443)
        || !url.username().is_empty()
        || url.password().is_some()
        || url.domain().is_none()
    {
        return Err("denied");
    }
    if ips.is_empty() || ips.iter().any(|a| !public(a.ip()) || a.port() != 443) {
        return Err("denied");
    }
    Ok(ips[0])
}
/// The server's response code as a reason: `busy` may pass, the others do not.
fn refusal(code: u16) -> &'static str {
    match code {
        404 | 410 => "not found",
        401 | 402 | 403 | 451 => "refused",
        408 | 425 | 429 | 500..=599 => "busy",
        _ => "http",
    }
}
pub fn fetch(mut url: Url, cancel: &AtomicBool) -> Result<(Url, String, Vec<u8>)> {
    if std::env::var_os("HEXEL_OFFLINE").is_some() {
        return Err("offline");
    }
    for _ in 0..=5 {
        if cancel.load(Ordering::Acquire) {
            return Err("cancelled");
        }
        let host = url.domain().ok_or("domain")?;
        if !host.contains('.') || url.scheme() != "https" {
            return Err("denied");
        }
        let ips: Vec<_> = (host, 443).to_socket_addrs().map_err(|_| "dns")?.collect();
        let addr = validate(&url, &ips)?;
        let client = Client::builder()
            .no_proxy()
            .https_only(true)
            .redirect(Policy::none())
            .resolve(host, addr)
            .timeout(Duration::from_secs(20))
            // Many sites refuse a request without an identifier. The identifier contains no user information.
            .user_agent("Mozilla/5.0 (compatible; HexellResearch/0.1)")
            .build()
            .map_err(|_| "client")?;
        let mut response = client.get(url.clone()).send().map_err(|_| "transport")?;
        if response.remote_addr() != Some(addr) {
            return Err("address mismatch");
        }
        if response.status().is_redirection() {
            let next = response
                .headers()
                .get("location")
                .ok_or("location")?
                .to_str()
                .map_err(|_| "location")?;
            url = url.join(next).map_err(|_| "redirect")?;
            continue;
        }
        if !response.status().is_success() {
            return Err(refusal(response.status().as_u16()));
        }
        let mime = response
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default()
            .to_owned();
        let mut out = vec![];
        let mut buf = [0; 8192];
        loop {
            if cancel.load(Ordering::Acquire) {
                return Err("cancelled");
            }
            let n = response.read(&mut buf).map_err(|_| "read")?;
            if n == 0 {
                break;
            }
            if out.len() + n > 8 * 1024 * 1024 {
                return Err("size");
            }
            out.extend_from_slice(&buf[..n])
        }
        return Ok((url, mime, out));
    }
    Err("redirect limit")
}
pub use reqwest::Url as WebUrl;
