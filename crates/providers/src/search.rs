//! The services of the web search. The response of each is converted into the same form that `hexel_tools::web` reads.
use crate::vault::Vault;
use serde_json::{json, Value};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Engine {
    /// The default because the permission of old studies concerned Brave.
    #[default]
    Brave,
    Tavily,
}
impl Engine {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
    pub fn vault(self) -> Vault {
        match self {
            Self::Brave => Vault::brave(),
            Self::Tavily => Vault::tavily(),
        }
    }
    /// The code of the response and the hits. Anything other than 200 returns without content.
    pub fn search(self, query: &str) -> Result<(u16, Value), &'static str> {
        let request = match self {
            Self::Brave => {
                let mut url = reqwest::Url::parse("https://api.search.brave.com/res/v1/web/search").unwrap();
                url.query_pairs_mut().append_pair("q", query).append_pair("count", "15").append_pair("extra_snippets", "true");
                crate::client()?.get(url).header("X-Subscription-Token", self.vault().read()?)
            }
            Self::Tavily => crate::client()?.post("https://api.tavily.com/search").bearer_auth(self.vault().read()?).json(&tavily_request(query)),
        };
        let response = request.header("Accept", "application/json").send().map_err(|_| "transport")?;
        let code = response.status().as_u16();
        if code != 200 {
            return Ok((code, Value::Null));
        }
        let body = body(response)?;
        Ok((code, if self == Self::Tavily { from_tavily(&body)? } else { body }))
    }
}
fn body(response: reqwest::blocking::Response) -> Result<Value, &'static str> {
    use std::io::Read;
    let mut buf = Vec::new();
    response.take(4194305).read_to_end(&mut buf).map_err(|_| "read")?;
    if buf.len() > 4194304 {
        return Err("size");
    }
    serde_json::from_slice(&buf).map_err(|_| "invalid response")
}
/// `basic` costs one credit. It is always given explicitly, so that the service does not choose a search of two credits.
fn tavily_request(query: &str) -> Value {
    json!({"query":query,"search_depth":"basic","auto_parameters":false,"max_results":15,"chunks_per_source":1,"include_published_date":true})
}
fn from_tavily(body: &Value) -> Result<Value, &'static str> {
    let rows = body["results"].as_array().ok_or("invalid response")?;
    let hits: Vec<Value> = rows.iter().map(|r| json!({"url":r["url"],"title":r["title"],"description":r["content"],"age":r["published_date"]})).collect();
    Ok(json!({"web":{"results":hits}}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tavily_costs_one_credit_and_reads_like_brave() {
        let sent = tavily_request("kysymys");
        assert_eq!((&sent["query"], &sent["search_depth"], &sent["auto_parameters"]), (&json!("kysymys"), &json!("basic"), &json!(false)));
        let hit = json!({"title":"Otsikko","url":"https://example.org/a","content":"Ote","score":0.8,"published_date":"Tue, 11 Mar 2025 17:00:00 GMT"});
        let read = from_tavily(&json!({"query":"kysymys","results":[hit, {"url":"https://example.org/b","published_date":null}]})).unwrap();
        assert_eq!(read["web"]["results"][0], json!({"url":"https://example.org/a","title":"Otsikko","description":"Ote","age":"Tue, 11 Mar 2025 17:00:00 GMT"}));
        assert_eq!(read["web"]["results"][1]["url"], "https://example.org/b");
        assert_eq!(from_tavily(&json!({"results":[]})).unwrap(), json!({"web":{"results":[]}}));
        // An error message must not look like an empty search result.
        assert!(from_tavily(&json!({"detail":{"error":"x"}})).is_err());
    }
    #[test]
    fn engines_keep_their_own_key_and_name() {
        assert_eq!(serde_json::to_value([Engine::Brave, Engine::Tavily]).unwrap(), json!(["brave", "tavily"]));
        assert!(Engine::Brave.is_default() && !Engine::Tavily.is_default());
        assert_ne!(Engine::Brave.vault().name(), Engine::Tavily.vault().name());
    }
}
