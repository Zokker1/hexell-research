use hexel_policy::{Result, WebUrl};
use scraper::{Html, Selector};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

fn link(base: &WebUrl, s: &str) -> Option<String> {
    let mut url = base.join(s.trim()).ok()?;
    if url.scheme() != "https"
        || url.domain().is_none()
        || url.password().is_some()
        || !url.username().is_empty()
    {
        return None;
    }
    url.set_fragment(None);
    Some(url.into())
}
pub fn parse(base: &WebUrl, mime: &str, text: &str) -> Result<Value> {
    let mime = mime.split(';').next().unwrap_or("").trim().to_lowercase();
    let mut links = BTreeSet::new();
    let mut paragraphs = Vec::new();
    let mut origin = None;
    let mut title: Option<String> = None;
    let mut published: Option<String> = None;
    let mut doi: Option<String> = None;
    match mime.as_str() {
        "text/plain" => paragraphs.extend(
            text.lines()
                .filter(|s| !s.trim().is_empty())
                .map(str::to_string),
        ),
        "text/html" => {
            let page = Html::parse_document(text);
            // Extract the title and a hint of the date of publication from the metadata as context for the checker and the writer.
            title = page
                .select(&Selector::parse("title").unwrap())
                .next()
                .map(|el| {
                    el.text()
                        .collect::<Vec<_>>()
                        .join(" ")
                        .split_whitespace()
                        .collect::<Vec<_>>()
                        .join(" ")
                })
                .filter(|s| !s.is_empty())
                .or_else(|| {
                    page.select(&Selector::parse("meta[property='og:title']").unwrap())
                        .next()
                        .and_then(|el| el.value().attr("content"))
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                });
            published = [
                "meta[property='article:published_time']",
                "meta[name='article:published_time']",
                "meta[property='article:modified_time']",
                "meta[name='date']",
                "meta[name='publishdate']",
                "meta[name='pubdate']",
                "meta[name='DC.date.issued']",
                "meta[name='citation_publication_date']",
                "meta[name='citation_date']",
            ]
            .iter()
            .find_map(|sel| {
                page.select(&Selector::parse(sel).unwrap())
                    .next()
                    .and_then(|el| el.value().attr("content"))
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
            })
            .or_else(|| {
                page.select(&Selector::parse("time[datetime]").unwrap())
                    .next()
                    .and_then(|el| el.value().attr("datetime"))
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
            })
            // arXiv's HTML version has no date, but the identifier of the article tells the month.
            .or_else(|| crate::science::arxiv_month(base.as_str()));
            doi = ["citation_doi", "dc.identifier", "prism.doi", "bepress_citation_doi"].iter().find_map(|name| {
                page.select(&Selector::parse(&format!("meta[name='{name}' i]")).unwrap())
                    .filter_map(|el| el.value().attr("content"))
                    .find_map(|v| crate::science::normalize_doi(v).ok())
            });
            let block_sel = Selector::parse("h1,h2,h3,h4,p,li,blockquote,tr,pre").unwrap();
            let noise_sel = Selector::parse("nav,footer,aside,script,style,noscript").unwrap();
            let containers: Vec<_> = page
                .select(&Selector::parse("article,main").unwrap())
                .collect();
            let roots: Vec<_> = if containers.is_empty() {
                vec![page.root_element()]
            } else {
                containers
            };
            let cell_sel = Selector::parse("th,td").unwrap();
            let mut seen_text = BTreeSet::new();
            for body in roots {
                let noise_ids: BTreeSet<_> = body.select(&noise_sel).map(|n| n.id()).collect();
                for el in body.select(&block_sel) {
                    // Skip clear navigation, footer and script rubbish.
                    if el
                        .ancestors()
                        .any(|a| noise_ids.contains(&a.id()))
                    {
                        continue;
                    }
                    let s = if el.value().name() == "tr" {
                        let cells: Vec<String> = el
                            .select(&cell_sel)
                            .map(|c| {
                                c.text()
                                    .collect::<Vec<_>>()
                                    .join(" ")
                                    .split_whitespace()
                                    .collect::<Vec<_>>()
                                    .join(" ")
                            })
                            .filter(|c| !c.is_empty())
                            .collect();
                        if cells.is_empty() {
                            String::new()
                        } else {
                            cells.join(" | ")
                        }
                    } else {
                        // Do not repeat the text inside li/blockquote separately if the parent is not tr.
                        el.text()
                            .collect::<Vec<_>>()
                            .join(" ")
                            .split_whitespace()
                            .collect::<Vec<_>>()
                            .join(" ")
                    };
                    if !s.is_empty() && seen_text.insert(s.clone()) {
                        paragraphs.push(s);
                    }
                }
            }
            for el in page.select(&Selector::parse("a[href],link[rel=canonical]").unwrap()) {
                if let Some(href) = el.value().attr("href").and_then(|v| link(base, v)) {
                    if el.value().attr("rel") == Some("canonical") {
                        origin = Some(href.clone())
                    }
                    links.insert(href);
                }
            }
        }
        "application/rss+xml" | "application/xml" | "text/xml" | "application/atom+xml" => {
            let xml = roxmltree::Document::parse(text).map_err(|_| "invalid xml")?;
            if !matches!(
                xml.root_element().tag_name().name(),
                "rss" | "feed" | "urlset" | "sitemapindex"
            ) {
                return Err("unknown feed");
            }
            for el in xml
                .descendants()
                .filter(|n| n.is_element() && matches!(n.tag_name().name(), "loc" | "link"))
            {
                if let Some(href) = el
                    .attribute("href")
                    .or_else(|| el.text())
                    .and_then(|v| link(base, v))
                {
                    links.insert(href);
                }
            }
        }
        _ => return Err("mime"),
    }
    if paragraphs.is_empty() && links.is_empty() {
        return Err("empty");
    }
    let hash = format!("{:x}", Sha256::digest(text.as_bytes()));
    let fragments: Vec<_> = paragraphs
        .iter()
        .enumerate()
        .map(|(i, p)| json!({"paragraph":i+1,"text":p}))
        .collect();
    Ok(
        json!({"url":base.as_str(),"mime":mime,"version":hash,"origin_hint":origin,"title":title,"published":published,"doi":doi,"links":links,"fragments":fragments,"trust":"untrusted"}),
    )
}
pub fn changed(a: &Value, b: &Value) -> Result<bool> {
    if a["url"] != b["url"] || !a["version"].is_string() || !b["version"].is_string() {
        return Err("not comparable");
    }
    Ok(a["version"] != b["version"])
}
pub fn archive(url: &WebUrl) -> WebUrl {
    let mut endpoint = WebUrl::parse("https://archive.org/wayback/available").unwrap();
    endpoint.query_pairs_mut().append_pair("url", url.as_str());
    endpoint
}
pub fn archive_result(response: &Value) -> Result<String> {
    let closest = &response["archived_snapshots"]["closest"];
    if closest["available"] != true {
        return Err("no archive");
    }
    let mut url = WebUrl::parse(closest["url"].as_str().ok_or("url")?).map_err(|_| "invalid")?;
    if url.domain() != Some("web.archive.org") {
        return Err("denied");
    }
    url.set_scheme("https").map_err(|_| "invalid")?;
    Ok(url.into())
}
// A hint deliberately carries neither rank text nor a citable fragment.
/// Tavily tells a full monthly quota with the code 432 and the limit of pay-as-you-go billing with the code 433.
fn accepted(code: u16) -> Result<()> {
    match code {
        200 => Ok(()),
        401 => Err("search key"),
        429 => Err("quota"),
        432 | 433 => Err("search limit"),
        _ => Err("search failed"),
    }
}
pub fn search(code: u16, response: &Value) -> Result<Vec<String>> {
    accepted(code)?;
    let hits = &response["web"]["results"];
    if hits.is_null() && response.get("query").is_some() {
        return Ok(vec![]);
    }
    let rows = hits.as_array().ok_or("invalid results")?;
    Ok(rows
        .iter()
        .filter_map(|v| {
            let url = WebUrl::parse(v["url"].as_str()?).ok()?;
            link(&url, "")
        })
        .collect())
}

/// Temporary search candidates for prioritising the pages in memory.
/// These are NOT stored in the database or the events or used as proof in the report.
pub fn search_candidates(code: u16, response: &Value) -> Result<Vec<Value>> {
    accepted(code)?;
    let hits = &response["web"]["results"];
    if hits.is_null() && response.get("query").is_some() {
        return Ok(vec![]);
    }
    let rows = hits.as_array().ok_or("invalid results")?;
    Ok(rows
        .iter()
        .filter_map(|v| {
            let parsed = WebUrl::parse(v["url"].as_str()?).ok()?;
            let clean_url = link(&parsed, "")?;
            let title = v["title"].as_str().unwrap_or("").trim();
            let description = v["description"].as_str().unwrap_or("").trim();
            let age = v["age"]
                .as_str()
                .or_else(|| v["page_age"].as_str())
                .unwrap_or("")
                .trim();
            let extra: Vec<&str> = v["extra_snippets"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|s| s.as_str())
                .take(2)
                .collect();
            let mut snippet = description.to_string();
            if !extra.is_empty() {
                if !snippet.is_empty() {
                    snippet.push_str(" | ");
                }
                snippet.push_str(&extra.join(" | "));
            }
            Some(json!({
                "url": clean_url,
                "title": title.chars().take(200).collect::<String>(),
                "snippet": snippet.chars().take(400).collect::<String>(),
                "age": age,
            }))
        })
        .collect())
}
