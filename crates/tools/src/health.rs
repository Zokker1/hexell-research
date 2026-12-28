//! Open health databases for a study run: clinical trials (ClinicalTrials.gov), the official
//! labels of medicines (openFDA and DailyMed) and dietary supplements (NIH DSLD and openFDA CAERS).
//!
//! A search result is only a hint for reading. Evidence arises from a page that has been read, so a record is converted into a page
//! from the service's own interface. The conversion is repeatable: the same record produces the same text.
use hexel_policy::{fetch, Result, WebUrl};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::sync::atomic::AtomicBool;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Registry {
    Trials,
    Drugs,
    Supplements,
}
impl Registry {
    pub const ALL: [Self; 3] = [Self::Trials, Self::Drugs, Self::Supplements];
    pub fn id(self) -> &'static str {
        match self {
            Self::Trials => "trials",
            Self::Drugs => "drugs",
            Self::Supplements => "supplements",
        }
    }
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|r| r.id() == id)
    }
    pub fn tool_name(self) -> &'static str {
        match self {
            Self::Trials => "health.trials",
            Self::Drugs => "health.drugs",
            Self::Supplements => "health.supplements",
        }
    }
}
const TRIALS: &str = "https://clinicaltrials.gov/api/v2/studies";
const LABELS: &str = "https://api.fda.gov/drug/label.json";
const REPORTS: &str = "https://api.fda.gov/food/event.json";
const PRODUCTS: &str = "https://api.ods.od.nih.gov/dsld/v9/";
/// The CAERS class that has vitamins, minerals, proteins and other dietary supplements.
const SUPPLEMENT_CLASS: &str = "54";
const TRIAL_HITS: usize = 5;
/// A trial without results tells only the plan, so a few of them are read.
const TRIAL_PLANS: usize = 2;
const PRODUCT_HITS: usize = 3;

fn with(base: &str, pairs: &[(&str, &str)]) -> Result<WebUrl> {
    let mut u = WebUrl::parse(base).map_err(|_| "url")?;
    u.query_pairs_mut().extend_pairs(pairs);
    Ok(u)
}
/// The search words without operators, so that the model cannot change the service's query.
fn words(query: &str) -> Result<Vec<String>> {
    let w = crate::science::plain_words(query);
    if w.is_empty() { Err("invalid query") } else { Ok(w) }
}
pub fn trials_request(query: &str) -> Result<WebUrl> {
    let all = words(query)?.join(" AND ");
    let term = ["ConditionSearch", "InterventionSearch", "TitleSearch"].map(|a| format!("AREA[{a}]({all})")).join(" OR ");
    with(TRIALS, &[
        ("query.term", &term),
        ("pageSize", "20"),
        ("fields", "NCTId,BriefTitle,OverallStatus,HasResults,EnrollmentCount,Phase,CompletionDate"),
    ])
}
/// Without a route of administration it is asked in how many labels each route of administration occurs.
pub fn drugs_request(query: &str, kind: &str, route: Option<&str>) -> Result<WebUrl> {
    let name = words(query)?.join(" ");
    let by = ["generic_name", "brand_name", "substance_name"].map(|f| format!("openfda.{f}:\"{name}\"")).join(" OR ");
    let mut search = format!("({by}) AND openfda.product_type:\"{kind}\"");
    match route {
        None => with(LABELS, &[("search", &search), ("count", "openfda.route.exact")]),
        Some(r) => {
            search.push_str(&format!(" AND openfda.route.exact:\"{}\"", words(r)?.join(" ").to_uppercase()));
            with(LABELS, &[("search", &search), ("limit", "15")])
        }
    }
}
pub fn supplements_request(query: &str) -> Result<WebUrl> {
    // State 1: the product was on sale when the entry was saved.
    with(&format!("{PRODUCTS}search-filter"), &[("q", &words(query)?.join(" ")), ("status", "1"), ("size", "12")])
}
/// A summary of adverse event reports that the reader can also open in a browser.
fn reports_url(query: &str) -> Result<WebUrl> {
    let name = words(query)?.join(" ");
    with(REPORTS, &[
        ("search", &format!("products.name_brand:\"{name}\" AND products.industry_code:{SUPPLEMENT_CLASS}")),
        ("count", "reactions.exact"),
    ])
}

fn get(url: WebUrl, cancelled: &AtomicBool) -> Result<Value> {
    let (_, _, bytes) = fetch(url, cancelled)?;
    serde_json::from_slice(&bytes).map_err(|_| "invalid json")
}
/// openFDA responds with 404 when there are no hits. It is not a failure.
fn get_some(url: WebUrl, cancelled: &AtomicBool) -> Result<Option<Value>> {
    match get(url, cancelled) {
        Ok(v) => Ok(Some(v)),
        Err("not found") => Ok(None),
        Err(e) => Err(e),
    }
}
pub fn search(registry: Registry, query: &str, cancelled: &AtomicBool) -> Result<Vec<Value>> {
    match registry {
        Registry::Trials => trial_candidates(&get(trials_request(query)?, cancelled)?),
        Registry::Drugs => {
            for kind in ["HUMAN PRESCRIPTION DRUG", "HUMAN OTC DRUG"] {
                // The most common route of administration first: otherwise a substance used as a tablet could give
                // for example the label of an infusion of a cancer medicine.
                let Some(routes) = get_some(drugs_request(query, kind, None)?, cancelled)? else { continue };
                let usual = str_at(&routes, "/results/0/term");
                if usual.is_empty() {
                    continue;
                }
                if let Some(v) = get_some(drugs_request(query, kind, Some(usual))?, cancelled)? {
                    return drug_candidates(&v);
                }
            }
            Ok(vec![])
        }
        Registry::Supplements => {
            // A failure of one service does not prevent the results of the other.
            let labels = get(supplements_request(query)?, cancelled).and_then(|v| product_candidates(&v));
            let url = reports_url(query)?;
            let reports = get_some(url.clone(), cancelled);
            let mut out = match (labels, &reports) {
                (Ok(v), _) => v,
                (Err(_), Ok(_)) => vec![],
                (Err(e), Err(_)) => return Err(e),
            };
            if let Ok(Some(_)) = reports {
                let title = format!("Haittailmoitukset: {}", words(query)?.join(" "));
                out.push(candidate(url.as_str(), None, &title, "FDA:n haittailmoitusten kooste ravintolisistä · ilmoitus ei todista syy-yhteyttä"));
            }
            Ok(out)
        }
    }
}
/// The search hit's own explanations in English. The name of a publication, trial or preparation is not touched.
pub fn english(hit: &mut Value) {
    const WHOLE: [(&str, &str); 9] = [
        ("tieteellinen julkaisu", "scientific publication"),
        ("esijulkaisu", "preprint"),
        ("kliininen koe", "clinical trial"),
        ("tulokset julkaistu rekisterissä", "results posted in the registry"),
        ("ei tuloksia rekisterissä", "no results in the registry"),
        ("lääkkeen virallinen valmisteseloste Yhdysvalloissa", "official drug label in the United States"),
        ("ravintolisän pakkausmerkintä", "dietary supplement label"),
        ("FDA:n haittailmoitusten kooste ravintolisistä", "FDA summary of adverse event reports on dietary supplements"),
        ("ilmoitus ei todista syy-yhteyttä", "a report does not prove a causal link"),
    ];
    let said = |part: &str| {
        let known = WHOLE.iter().find(|(fi, _)| *fi == part).map(|(_, en)| en.to_string());
        let start = |fi: &str, en: &str| part.strip_prefix(fi).map(|rest| format!("{en}{rest}"));
        known
            .or_else(|| start("viittauksia ", "citations "))
            .or_else(|| start("päivitetty ", "updated "))
            .or_else(|| start("tallennettu ", "recorded "))
            .or_else(|| part.strip_suffix(" osallistujaa").map(|n| format!("{n} participants")))
            .unwrap_or_else(|| part.to_string())
    };
    if let Some(about) = hit["snippet"].as_str() {
        hit["snippet"] = json!(about.split(" · ").map(said).collect::<Vec<_>>().join(" · "));
    }
    if hit["engine"] == "health" {
        let title = hit["title"].as_str().unwrap_or("");
        let title = title.strip_suffix(": valmisteseloste").map(|t| format!("{t}: drug label")).or_else(|| title.strip_prefix("Haittailmoitukset: ").map(|t| format!("Adverse event reports: {t}")));
        if let Some(t) = title {
            hit["title"] = json!(t);
        }
    }
}
fn candidate(url: &str, backup: Option<&str>, title: &str, about: &str) -> Value {
    json!({"url":url,"backup":backup,"title":title,"snippet":about,"engine":"health"})
}
fn str_at<'a>(v: &'a Value, path: &str) -> &'a str {
    v.pointer(path).and_then(Value::as_str).unwrap_or("").trim()
}
fn list_at<'a>(v: &'a Value, path: &str) -> impl Iterator<Item = &'a Value> {
    v.pointer(path).and_then(Value::as_array).into_iter().flatten()
}
fn digits(s: &str) -> bool {
    (1..=9).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit())
}
fn nct(id: &str) -> bool {
    id.strip_prefix("NCT").is_some_and(|n| n.len() == 8 && digits(n))
}
/// The trials whose results have been published in the registry first. Otherwise the service's own order.
fn trial_candidates(v: &Value) -> Result<Vec<Value>> {
    let mut rows: Vec<&Value> = v["studies"].as_array().ok_or("invalid response")?.iter().collect();
    rows.sort_by_key(|s| s["hasResults"] != true);
    let mut plans = 0;
    Ok(rows
        .into_iter()
        .filter_map(|s| {
            let p = &s["protocolSection"];
            let id = str_at(p, "/identificationModule/nctId");
            let title = str_at(p, "/identificationModule/briefTitle");
            let enrolled = p.pointer("/designModule/enrollmentInfo/count").and_then(Value::as_u64);
            // A cancelled trial to which nobody was admitted tells nothing about the topic.
            if !nct(id) || title.is_empty() || enrolled == Some(0) {
                return None;
            }
            if s["hasResults"] != true {
                plans += 1;
                if plans > TRIAL_PLANS {
                    return None;
                }
            }
            let about: Vec<String> = [
                Some("kliininen koe".to_string()),
                Some(if s["hasResults"] == true { "tulokset julkaistu rekisterissä" } else { "ei tuloksia rekisterissä" }.to_string()),
                Some(readable(str_at(p, "/statusModule/overallStatus"))).filter(|s| !s.is_empty()),
                enrolled.map(|n| format!("{n} osallistujaa")),
                Some(str_at(p, "/statusModule/completionDateStruct/date").to_string()).filter(|s| !s.is_empty()),
            ]
            .into_iter()
            .flatten()
            .collect();
            Some(candidate(&format!("https://clinicaltrials.gov/study/{id}"), None, title, &about.join(" · ")))
        })
        .take(TRIAL_HITS)
        .collect())
}
/// One label is enough: dozens of manufacturers have the same active substance. The original preparation of one
/// substance is first, the second best is left in reserve.
fn drug_candidates(v: &Value) -> Result<Vec<Value>> {
    let mut rows: Vec<(usize, bool, std::cmp::Reverse<&str>, &str, String, String)> = vec![];
    for r in v["results"].as_array().ok_or("invalid response")? {
        let id = str_at(r, "/set_id");
        if id.len() != 36 || !id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-') {
            continue;
        }
        let first = |f: &str| str_at(r, &format!("/openfda/{f}/0")).to_string();
        let original = str_at(r, "/openfda/application_number/0").starts_with("NDA") || str_at(r, "/openfda/application_number/0").starts_with("BLA");
        let substances = list_at(r, "/openfda/substance_name").count();
        rows.push((substances.max(1), !original, std::cmp::Reverse(str_at(r, "/effective_time")), id, first("brand_name"), first("generic_name")));
    }
    rows.sort();
    let url = |id: &str| format!("https://dailymed.nlm.nih.gov/dailymed/drugInfo.cfm?setid={id}");
    let backup = rows.get(1).map(|r| url(r.3));
    Ok(rows
        .first()
        .map(|(_, _, when, id, brand, generic)| {
            let about = format!("lääkkeen virallinen valmisteseloste Yhdysvalloissa · {generic} · päivitetty {}", when.0.get(..4).unwrap_or("?"));
            candidate(&url(id), backup.as_deref(), &format!("{brand}: valmisteseloste"), &about)
        })
        .into_iter()
        .collect())
}
/// Products of different manufacturers, the most recent entry first.
fn product_candidates(v: &Value) -> Result<Vec<Value>> {
    let mut rows: Vec<(&str, &Value)> = v["hits"].as_array().ok_or("invalid response")?.iter().map(|h| (str_at(h, "/_id"), &h["_source"])).collect();
    rows.sort_by_key(|(_, s)| std::cmp::Reverse(str_at(s, "/entryDate").get(..4).unwrap_or("").to_string()));
    let mut brands = BTreeSet::new();
    Ok(rows
        .into_iter()
        .filter(|(id, s)| digits(id) && !str_at(s, "/fullName").is_empty() && brands.insert(str_at(s, "/brandName").to_lowercase()))
        .take(PRODUCT_HITS)
        .map(|(id, s)| {
            let title = format!("{} ({})", str_at(s, "/fullName"), str_at(s, "/brandName"));
            let about = format!("ravintolisän pakkausmerkintä · tallennettu {}", str_at(s, "/entryDate"));
            candidate(&format!("https://dsld.od.nih.gov/label/{id}"), None, &title, &about)
        })
        .collect())
}

/// A registry record as a readable page. `None` = the address belongs to the ordinary reader.
pub fn page(url: &WebUrl, cancelled: &AtomicBool) -> Option<Result<String>> {
    let last = url.path().trim_end_matches('/').rsplit('/').next().unwrap_or("");
    match url.domain()? {
        "clinicaltrials.gov" | "www.clinicaltrials.gov" if nct(last) => {
            Some(WebUrl::parse(&format!("{TRIALS}/{last}")).map_err(|_| "url").and_then(|u| get(u, cancelled)).and_then(|v| trial_page(&v)))
        }
        "dsld.od.nih.gov" if url.path().starts_with("/label/") && digits(last) => {
            Some(WebUrl::parse(&format!("{PRODUCTS}label/{last}")).map_err(|_| "url").and_then(|u| get(u, cancelled)).and_then(|v| product_page(&v)))
        }
        "api.fda.gov" if url.path() == "/food/event.json" => {
            let search = url.query_pairs().find(|(k, _)| k == "search")?.1.into_owned();
            let part = |pairs: &[(&str, &str)]| with(REPORTS, pairs).and_then(|u| get(u, cancelled));
            Some((|| {
                let total = part(&[("search", &search), ("limit", "1")])?;
                let reactions = part(&[("search", &search), ("count", "reactions.exact")])?;
                let outcomes = part(&[("search", &search), ("count", "outcomes.exact")])?;
                reports_page(&search, &total, &reactions, &outcomes)
            })())
        }
        _ => None,
    }
}
/// `COMPLETED` → `Completed`, `NOT_YET_RECRUITING` → `Not yet recruiting`.
fn readable(code: &str) -> String {
    let s = code.replace('_', " ").to_lowercase();
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}
fn squash(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}
fn short(s: &str, most: usize) -> String {
    let s = squash(s);
    if s.chars().count() <= most { s } else { s.chars().take(most).collect::<String>() + "…" }
}
/// The paragraphs into a page. The registry's text is outside material, so its markup is disabled.
struct Sheet(Vec<String>);
impl Sheet {
    fn add(&mut self, text: String) {
        let text = squash(&text);
        if !text.is_empty() {
            self.0.push(text);
        }
    }
    /// `Heading: value.` only when the value exists.
    fn field(&mut self, name: &str, value: &str) {
        if !value.trim().is_empty() {
            self.add(format!("{name}: {}", short(value, 3_000)));
        }
    }
    fn html(self, title: &str, date: &str) -> Result<String> {
        if self.0.is_empty() || title.trim().is_empty() {
            return Err("empty");
        }
        let safe = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;");
        let date = if date.is_empty() { String::new() } else { format!("<meta name=\"citation_publication_date\" content=\"{}\">", safe(date)) };
        let body: String = self.0.iter().map(|p| format!("<p>{}</p>", safe(p))).collect();
        Ok(format!("<title>{}</title>{date}<article>{body}</article>", safe(&squash(title))))
    }
}
fn joined(items: impl Iterator<Item = String>, by: &str) -> String {
    items.filter(|s| !s.trim().is_empty()).collect::<Vec<_>>().join(by)
}
fn names(v: &Value, path: &str) -> String {
    joined(list_at(v, path).filter_map(|x| x.as_str().map(str::to_string)), ", ")
}

fn trial_page(v: &Value) -> Result<String> {
    let p = &v["protocolSection"];
    let id = str_at(p, "/identificationModule/nctId");
    if !nct(id) {
        return Err("invalid response");
    }
    let title = str_at(p, "/identificationModule/briefTitle");
    let done = v["hasResults"] == true && v["resultsSection"].is_object();
    let posted = str_at(p, "/statusModule/resultsFirstPostDateStruct/date");
    let updated = str_at(p, "/statusModule/lastUpdatePostDateStruct/date");
    let mut s = Sheet(vec![]);
    s.add(format!("{title} (ClinicalTrials.gov {id})"));
    s.field("Official title", str_at(p, "/identificationModule/officialTitle"));
    let part = |name: &str, value: String| if value.is_empty() { String::new() } else { format!("{name}: {value}") };
    let enrolled = p.pointer("/designModule/enrollmentInfo/count").and_then(Value::as_u64).map_or(String::new(), |n| {
        let kind = str_at(p, "/designModule/enrollmentInfo/type").to_lowercase();
        if kind.is_empty() { n.to_string() } else { format!("{n} participants ({kind})") }
    });
    let phases = joined(list_at(p, "/designModule/phases").filter_map(Value::as_str).map(|c| if c == "NA" { "not applicable".into() } else { c.replace("PHASE", "").replace('_', " ").to_lowercase() }), " and ");
    s.add(joined(
        [
            part("Registry status", readable(str_at(p, "/statusModule/overallStatus"))),
            part("Reason for stopping", short(str_at(p, "/statusModule/whyStopped"), 400).trim_end_matches('.').into()),
            part("Study type", readable(str_at(p, "/designModule/studyType"))),
            part("Phase", phases),
            part("Enrollment", enrolled),
            part("Start", str_at(p, "/statusModule/startDateStruct/date").into()),
            part("Completion", str_at(p, "/statusModule/completionDateStruct/date").into()),
            part("Sponsor", str_at(p, "/sponsorCollaboratorsModule/leadSponsor/name").into()),
            if done { format!("Results were posted in the registry on {posted}") } else { "No results have been posted in the registry for this study, so the record only describes the plan".into() },
        ]
        .into_iter(),
        ". ",
    ));
    let d = "/designModule/designInfo";
    s.add(joined(
        [
            part("Allocation", readable(str_at(p, &format!("{d}/allocation")))),
            part("Design", readable(str_at(p, &format!("{d}/interventionModel")))),
            part("Purpose", readable(str_at(p, &format!("{d}/primaryPurpose")))),
            part("Masking", readable(str_at(p, &format!("{d}/maskingInfo/masking")))),
            part("Observational model", readable(str_at(p, &format!("{d}/observationalModel")))),
        ]
        .into_iter(),
        ". ",
    ));
    s.field("Conditions", &names(p, "/conditionsModule/conditions"));
    s.field("Summary", str_at(p, "/descriptionModule/briefSummary"));
    for block in str_at(p, "/descriptionModule/detailedDescription").split("\n\n").take(12) {
        s.add(short(block, 1_500));
    }
    for a in list_at(p, "/armsInterventionsModule/armGroups") {
        let used = names(a, "/interventionNames");
        s.add(format!("Study arm: {} ({}). {} {}", str_at(a, "/label"), readable(str_at(a, "/type")), short(str_at(a, "/description"), 800), if used.is_empty() { String::new() } else { format!("Interventions: {used}.") }));
    }
    for (name, path) in [("Primary outcome", "primaryOutcomes"), ("Secondary outcome", "secondaryOutcomes")] {
        for o in list_at(p, &format!("/outcomesModule/{path}")).take(10) {
            s.add(format!("{name} measured: {}. Time frame: {}. {}", str_at(o, "/measure"), str_at(o, "/timeFrame"), short(str_at(o, "/description"), 500)));
        }
    }
    let ages = joined([str_at(p, "/eligibilityModule/minimumAge"), str_at(p, "/eligibilityModule/maximumAge")].map(str::to_string).into_iter(), " to ");
    s.add(format!("Eligibility: {}", joined([part("sex", str_at(p, "/eligibilityModule/sex").to_lowercase()), part("age", ages), short(str_at(p, "/eligibilityModule/eligibilityCriteria"), 1_800)].into_iter(), ". ")));
    if done {
        let r = &v["resultsSection"];
        for o in list_at(r, "/outcomeMeasuresModule/outcomeMeasures").take(24) {
            outcome(&mut s, o);
        }
        harms(&mut s, &r["adverseEventsModule"]);
        s.field("Limitations reported by the study team", str_at(r, "/moreInfoModule/limitationsAndCaveats/description"));
    }
    for r in list_at(p, "/referencesModule/references").filter(|r| str_at(r, "/type") != "BACKGROUND").take(6) {
        s.field("Publication linked to this study", &short(str_at(r, "/citation"), 500));
    }
    s.html(title, if done && !posted.is_empty() { posted } else { updated })
}
fn group_name(v: &Value, path: &str, id: &str) -> String {
    list_at(v, path).find(|g| str_at(g, "/id") == id).map_or(id, |g| str_at(g, "/title")).to_string()
}
/// One measured result: the value of every group and the statistical comparison in the same paragraph.
fn outcome(s: &mut Sheet, o: &Value) {
    let unit = str_at(o, "/unitOfMeasure");
    let group = |id: &str| group_name(o, "/groups", id);
    let size = |id: &str| list_at(o, "/denoms/0/counts").find(|c| str_at(c, "/groupId") == id).map(|c| str_at(c, "/value"));
    let mut rows = vec![];
    for class in list_at(o, "/classes") {
        for cat in list_at(class, "/categories") {
            let name = joined([str_at(class, "/title"), str_at(cat, "/title")].map(str::to_string).into_iter(), ", ");
            let values = joined(
                list_at(cat, "/measurements").map(|m| {
                    let id = str_at(m, "/groupId");
                    let spread = str_at(m, "/spread");
                    let (low, high) = (str_at(m, "/lowerLimit"), str_at(m, "/upperLimit"));
                    let around = if !spread.is_empty() { format!(" ± {spread}") } else if !low.is_empty() || !high.is_empty() { format!(" ({low} to {high})") } else { String::new() };
                    format!("{}{} = {}{around}", group(id), size(id).map_or(String::new(), |n| format!(" (n={n})")), str_at(m, "/value"))
                }),
                "; ",
            );
            if !values.is_empty() {
                rows.push(if name.is_empty() { values } else { format!("{name}: {values}") });
            }
        }
    }
    if rows.is_empty() {
        return;
    }
    let shown = rows.len().min(12);
    let kind = joined([readable(str_at(o, "/paramType")), str_at(o, "/dispersionType").to_string()].into_iter(), ", ");
    s.add(format!(
        "Result, {} outcome: {}. Time frame: {}. Reported as {kind} in {unit}. {}{}",
        str_at(o, "/type").to_lowercase(),
        str_at(o, "/title"),
        str_at(o, "/timeFrame"),
        rows[..shown].join(". "),
        if rows.len() > shown { format!(". {} more rows are in the registry", rows.len() - shown) } else { String::new() }
    ));
    for a in list_at(o, "/analyses").take(4) {
        let between = joined(list_at(a, "/groupIds").filter_map(Value::as_str).map(group), " vs ");
        let (low, high) = (str_at(a, "/ciLowerLimit"), str_at(a, "/ciUpperLimit"));
        let estimate = str_at(a, "/paramValue");
        let text = joined(
            [
                if str_at(a, "/pValue").is_empty() { String::new() } else { format!("p-value {}", str_at(a, "/pValue")) },
                if estimate.is_empty() { String::new() } else { format!("{} {estimate}", str_at(a, "/paramType")) },
                if low.is_empty() && high.is_empty() { String::new() } else { format!("{}% confidence interval {low} to {high}", str_at(a, "/ciPctValue")) },
                str_at(a, "/statisticalMethod").to_string(),
            ]
            .into_iter(),
            ", ",
        );
        if !text.is_empty() {
            s.add(format!("Statistical comparison for \"{}\": {between}: {text}", short(str_at(o, "/title"), 200)));
        }
    }
}
fn harms(s: &mut Sheet, m: &Value) {
    let group = |id: &str| group_name(m, "/eventGroups", id);
    let of = |g: &Value, a: &str, b: &str| Some((g[a].as_u64()?, g[b].as_u64()?));
    for (name, a, b) in [("Serious adverse events", "seriousNumAffected", "seriousNumAtRisk"), ("Other adverse events", "otherNumAffected", "otherNumAtRisk"), ("Deaths", "deathsNumAffected", "deathsNumAtRisk")] {
        let rows = joined(list_at(m, "/eventGroups").filter_map(|g| of(g, a, b).map(|(x, y)| format!("{}: {x} of {y} participants", str_at(g, "/title")))), "; ");
        s.field(name, &rows);
    }
    for (name, path) in [("Serious adverse event", "/seriousEvents"), ("Common adverse event", "/otherEvents")] {
        let mut rows: Vec<(u64, String)> = list_at(m, path)
            .map(|e| {
                let stats: Vec<_> = list_at(e, "/stats").filter_map(|x| of(x, "numAffected", "numAtRisk").map(|(n, all)| (n, format!("{} {n}/{all}", group(str_at(x, "/groupId")))))).collect();
                (stats.iter().map(|(n, _)| n).sum(), format!("{}: {}", str_at(e, "/term"), stats.into_iter().map(|(_, t)| t).collect::<Vec<_>>().join(", ")))
            })
            .filter(|(n, _)| *n > 0)
            .collect();
        rows.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        for (_, text) in rows.into_iter().take(12) {
            s.field(name, &text);
        }
    }
}

fn product_page(v: &Value) -> Result<String> {
    let title = format!("{} ({})", str_at(v, "/fullName"), str_at(v, "/brandName"));
    if v["id"].as_u64().is_none() || str_at(v, "/fullName").is_empty() {
        return Err("invalid response");
    }
    let mut s = Sheet(vec![]);
    s.add(format!(
        "{title}: dietary supplement label sold in the United States, recorded in the NIH Dietary Supplement Label Database on {}. The information comes from the manufacturer's label. NIH does not check that it is correct.",
        str_at(v, "/entryDate")
    ));
    if v["offMarket"].as_u64() == Some(1) {
        s.add("This product is no longer on the market.".into());
    }
    let serving = joined(
        list_at(v, "/servingSizes").map(|x| {
            let daily = x["maxDailyServings"].as_f64().map_or(String::new(), |n| format!(", up to {n} servings daily"));
            format!("{} {}{daily}", x["maxQuantity"].as_f64().map_or(String::new(), |n| n.to_string()), str_at(x, "/unit"))
        }),
        "; ",
    );
    s.field("Serving size", &serving);
    s.field("Package", &names(&json!({"n":list_at(v, "/netContents").map(|x| x["display"].clone()).collect::<Vec<_>>()}), "/n"));
    fn row(s: &mut Sheet, r: &Value, depth: usize) {
        let amount = joined(
            list_at(r, "/quantity").take(3).map(|q| {
                let percent = q.pointer("/dailyValueTargetGroup/0/percent").and_then(Value::as_f64).map_or(String::new(), |n| format!(" ({n} % of daily value)"));
                let number = q["quantity"].as_f64().map_or(String::new(), |n| n.to_string());
                let per = q["servingSizeQuantity"].as_f64().map_or(String::new(), |n| format!(" per {n} {}", str_at(q, "/servingSizeUnit")));
                if number.is_empty() || str_at(q, "/unit") == "NP" { "amount not stated on the label".into() } else { format!("{number} {}{percent}{per}", str_at(q, "/unit")) }
            }),
            "; ",
        );
        let forms = joined(list_at(r, "/forms").map(|f| str_at(f, "/name").to_string()), ", ");
        s.add(format!("Ingredient: {}{}: {}", str_at(r, "/name"), if forms.is_empty() { String::new() } else { format!(" (as {forms})") }, if amount.is_empty() { "amount not stated on the label" } else { &amount }));
        if depth < 3 {
            for n in list_at(r, "/nestedRows") {
                row(s, n, depth + 1);
            }
        }
    }
    for r in list_at(v, "/ingredientRows").take(60) {
        row(&mut s, r, 0);
    }
    s.field("Other ingredients", &joined(list_at(v, "/otheringredients/ingredients").map(|i| str_at(i, "/name").to_string()), ", "));
    for x in list_at(v, "/statements") {
        let kind = str_at(x, "/type");
        if ["Precautions", "Suggested", "FDA Disclaimer", "Formula", "Seals"].iter().any(|k| kind.starts_with(k)) {
            s.field(&format!("Manufacturer's statement, {}", kind.to_lowercase()), &short(str_at(x, "/notes"), 700));
        }
    }
    s.html(&title, str_at(v, "/entryDate"))
}

fn reports_page(search: &str, total: &Value, reactions: &Value, outcomes: &Value) -> Result<String> {
    let name = search.split('"').nth(1).filter(|s| !s.is_empty()).ok_or("invalid")?;
    let n = total.pointer("/meta/results/total").and_then(Value::as_u64).ok_or("invalid response")?;
    let date = str_at(reactions, "/meta/last_updated");
    // The reservation is in every paragraph, so that a count does not come loose from it into a note.
    let caution = "A report does not prove that the product caused the event, and the numbers cannot be used to estimate how common it is.";
    let rows = |v: &Value| joined(list_at(v, "/results").take(15).map(|r| format!("{} ({})", readable(str_at(r, "/term")), r["count"].as_u64().unwrap_or(0))), ", ");
    let mut s = Sheet(vec![]);
    s.add(format!("FDA CAERS adverse event reports for dietary supplements whose product name includes \"{name}\": {n} reports in data updated {date}. Many products contain several ingredients. {caution}"));
    s.add(format!("Most often mentioned reactions in these {n} reports (number of reports): {}. {caution}", rows(reactions)));
    s.add(format!("Outcomes mentioned in these {n} reports (number of reports): {}. {caution}", rows(outcomes)));
    s.html(&format!("FDA adverse event reports: {name} supplements"), date)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn read(url: &str, html: &str) -> Vec<String> {
        let page = crate::web::parse(&WebUrl::parse(url).unwrap(), "text/html", html).unwrap();
        page["fragments"].as_array().unwrap().iter().map(|f| f["text"].as_str().unwrap().to_string()).collect()
    }
    fn param(u: &WebUrl, key: &str) -> String {
        u.query_pairs().find(|(k, _)| k == key).unwrap().1.into_owned()
    }
    #[test]
    fn requests_carry_only_plain_words() {
        let u = trials_request("magnesium) OR AREA[Phase](PHASE3 migraine").unwrap();
        let all = "magnesium AND area AND phase AND phase3 AND migraine";
        assert_eq!(param(&u, "query.term"), format!("AREA[ConditionSearch]({all}) OR AREA[InterventionSearch]({all}) OR AREA[TitleSearch]({all})"));
        let u = drugs_request("Metformin\" OR x:\"y", "HUMAN OTC DRUG", None).unwrap();
        assert!(param(&u, "search").starts_with("(openfda.generic_name:\"metformin\" OR") && param(&u, "count") == "openfda.route.exact", "{u}");
        let u = drugs_request("metformin", "HUMAN PRESCRIPTION DRUG", Some("ORAL")).unwrap();
        assert!(param(&u, "search").ends_with("\"HUMAN PRESCRIPTION DRUG\" AND openfda.route.exact:\"ORAL\"") && param(&u, "limit") == "15", "{u}");
        assert_eq!(param(&reports_url("Creatine+limit:1").unwrap(), "search"), "products.name_brand:\"creatine limit\" AND products.industry_code:54");
        assert_eq!(param(&supplements_request("creatine&size=999").unwrap(), "size"), "12");
        for r in Registry::ALL {
            assert_eq!(Registry::from_id(r.id()), Some(r));
        }
        assert!(trials_request(" ,| ").is_err() && Registry::from_id("web").is_none());
    }
    #[test]
    fn trials_with_results_come_first() {
        let one = |id: &str, results: bool, n: u64| json!({"protocolSection":{"identificationModule":{"nctId":id,"briefTitle":format!("Koe {id}")},"statusModule":{"overallStatus":"NOT_YET_RECRUITING"},"designModule":{"enrollmentInfo":{"count":n}}},"hasResults":results});
        let list = trial_candidates(&json!({"studies":[one("NCT00000001", false, 40), one("../x", true, 40), one("NCT00000003", true, 0), one("NCT00000002", true, 40), one("NCT00000004", false, 40), one("NCT00000005", false, 40)]})).unwrap();
        let urls: Vec<_> = list.iter().map(|c| c["url"].as_str().unwrap()).collect();
        assert_eq!(urls, ["https://clinicaltrials.gov/study/NCT00000002", "https://clinicaltrials.gov/study/NCT00000001", "https://clinicaltrials.gov/study/NCT00000004"]);
        assert_eq!(list[1]["snippet"], "kliininen koe · ei tuloksia rekisterissä · Not yet recruiting · 40 osallistujaa");
        let mut hit = list[1].clone();
        english(&mut hit);
        assert_eq!((&hit["snippet"], &hit["title"]), (&json!("clinical trial · no results in the registry · Not yet recruiting · 40 participants"), &list[1]["title"]));
        assert!(trial_candidates(&json!({})).is_err());
    }
    #[test]
    fn trial_record_reads_as_a_page_with_results_and_harms() {
        let mut v = json!({"hasResults":true,"protocolSection":{
            "identificationModule":{"nctId":"NCT00000002","briefTitle":"Magnesium & <migraine>","officialTitle":"A trial"},
            "statusModule":{"overallStatus":"COMPLETED","completionDateStruct":{"date":"2015-04"},"resultsFirstPostDateStruct":{"date":"2016-01-02"},"lastUpdatePostDateStruct":{"date":"2020-01-01"}},
            "designModule":{"studyType":"INTERVENTIONAL","phases":["PHASE2","PHASE3"],"enrollmentInfo":{"count":60,"type":"ACTUAL"},"designInfo":{"allocation":"RANDOMIZED","maskingInfo":{"masking":"DOUBLE"}}},
            "eligibilityModule":{"sex":"ALL","minimumAge":"18 Years"}},
          "resultsSection":{"outcomeMeasuresModule":{"outcomeMeasures":[{"type":"PRIMARY","title":"Migraine days","timeFrame":"12 weeks","paramType":"MEAN","dispersionType":"Standard Deviation","unitOfMeasure":"days per month",
              "groups":[{"id":"OG0","title":"Magnesium"},{"id":"OG1","title":"Placebo"}],"denoms":[{"counts":[{"groupId":"OG0","value":"30"},{"groupId":"OG1","value":"29"}]}],
              "classes":[{"categories":[{"measurements":[{"groupId":"OG0","value":"4.1","spread":"1.2"},{"groupId":"OG1","value":"5.0","lowerLimit":"4.2","upperLimit":"5.8"}]}]}],
              "analyses":[{"groupIds":["OG0","OG1"],"pValue":"0.03","paramType":"Mean Difference","paramValue":"-0.9","ciPctValue":"95","ciLowerLimit":"-1.7","ciUpperLimit":"-0.1"}]},
              {"type":"SECONDARY","title":"Tyhjä","classes":[]}]},
            "adverseEventsModule":{"eventGroups":[{"id":"EG0","title":"Magnesium","seriousNumAffected":0,"seriousNumAtRisk":30}],"otherEvents":[{"term":"Diarrhea","stats":[{"groupId":"EG0","numAffected":5,"numAtRisk":30}]},{"term":"Ei yhtään","stats":[{"groupId":"EG0","numAffected":0,"numAtRisk":30}]}]}}});
        let html = trial_page(&v).unwrap();
        let text = read("https://clinicaltrials.gov/study/NCT00000002", &html);
        assert_eq!(text[0], "Magnesium & <migraine> (ClinicalTrials.gov NCT00000002)");
        assert!(text[2].contains("Phase: 2 and 3. Enrollment: 60 participants (actual)") && text[2].ends_with("Results were posted in the registry on 2016-01-02"), "{}", text[2]);
        assert!(text.iter().any(|t| t == "Result, primary outcome: Migraine days. Time frame: 12 weeks. Reported as Mean, Standard Deviation in days per month. Magnesium (n=30) = 4.1 ± 1.2; Placebo (n=29) = 5.0 (4.2 to 5.8)"), "{text:?}");
        assert!(text.iter().any(|t| t == "Statistical comparison for \"Migraine days\": Magnesium vs Placebo: p-value 0.03, Mean Difference -0.9, 95% confidence interval -1.7 to -0.1"));
        assert!(text.contains(&"Serious adverse events: Magnesium: 0 of 30 participants".into()) && text.contains(&"Common adverse event: Diarrhea: Magnesium 5/30".into()));
        assert!(!text.iter().any(|t| t.contains("Ei yhtään") || t.contains("Tyhjä")));
        assert!(html.contains("content=\"2016-01-02\"") && html == trial_page(&v).unwrap());
        // Without results the page says so directly.
        v["hasResults"] = json!(false);
        assert!(read("https://clinicaltrials.gov/study/NCT00000002", &trial_page(&v).unwrap())[2].contains("No results have been posted"));
        assert!(trial_page(&json!({"error":"x"})).is_err());
    }
    #[test]
    fn best_drug_label_is_the_plain_original() {
        let one = |id: u8, names: &[&str], app: &str, day: &str| json!({"set_id":format!("0000000{id}-0000-0000-0000-000000000000"),"effective_time":day,"openfda":{"brand_name":[format!("Merkki {id}")],"generic_name":["AINE"],"substance_name":names,"application_number":[app]}});
        let list = drug_candidates(&json!({"results":[one(1, &["A", "B"], "NDA1", "20260101"), one(2, &["A"], "ANDA2", "20260901"), one(3, &["A"], "NDA3", "20250101"), {"set_id":"x&y=1"}]})).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0]["url"], "https://dailymed.nlm.nih.gov/dailymed/drugInfo.cfm?setid=00000003-0000-0000-0000-000000000000");
        assert!(list[0]["backup"].as_str().unwrap().contains("00000002-") && list[0]["title"] == "Merkki 3: valmisteseloste");
        let mut hit = list[0].clone();
        english(&mut hit);
        assert_eq!((&hit["title"], hit["snippet"].as_str().unwrap().contains(['ä', 'ö'])), (&json!("Merkki 3: drug label"), false));
    }
    #[test]
    fn supplement_labels_and_reports_keep_their_caveats() {
        let hit = |id: &str, brand: &str, day: &str| json!({"_id":id,"_source":{"fullName":"Creatine","brandName":brand,"entryDate":day}});
        let list = product_candidates(&json!({"hits":[hit("1", "A", "2014-01-01"), hit("2", "B", "2025-01-01"), hit("3", "b", "2024-01-01"), hit("x/1", "C", "2026-01-01")]})).unwrap();
        assert_eq!(list.iter().map(|c| c["url"].as_str().unwrap()).collect::<Vec<_>>(), ["https://dsld.od.nih.gov/label/2", "https://dsld.od.nih.gov/label/1"]);
        let label = json!({"id":2,"fullName":"Creatine","brandName":"B","entryDate":"2025-01-01","offMarket":0,"servingSizes":[{"maxQuantity":2.0,"unit":"Capsule(s)","maxDailyServings":1}],
            "ingredientRows":[{"name":"Creatine","forms":[{"name":"Creatine HCl"}],"quantity":[{"quantity":1.5,"unit":"Gram(s)","servingSizeQuantity":2,"servingSizeUnit":"Capsule(s)"}],"nestedRows":[{"name":"Magnesium","quantity":[{"quantity":0,"unit":"NP"}]}]}],
            "statements":[{"type":"Precautions re: Children","notes":"Keep away"},{"type":"General Statements: All Other Content","notes":"POWERFUL"}]});
        let text = read("https://dsld.od.nih.gov/label/2", &product_page(&label).unwrap());
        assert!(text[0].contains("NIH does not check that it is correct."));
        assert!(text.contains(&"Ingredient: Creatine (as Creatine HCl): 1.5 Gram(s) per 2 Capsule(s)".into()) && text.contains(&"Ingredient: Magnesium: amount not stated on the label".into()), "{text:?}");
        assert!(text.iter().any(|t| t.contains("Keep away")) && !text.iter().any(|t| t.contains("POWERFUL")));
        let url = reports_url("creatine").unwrap();
        let html = reports_page(&param(&url, "search"), &json!({"meta":{"results":{"total":217}}}), &json!({"meta":{"last_updated":"2026-11-06"},"results":[{"term":"NAUSEA","count":28}]}), &json!({"results":[{"term":"Hospitalization","count":78}]})).unwrap();
        let text = read(url.as_str(), &html);
        assert!(text.len() == 3 && text.iter().all(|t| t.contains("does not prove that the product caused")) && text[1].contains("Nausea (28)"));
    }
    #[test]
    fn only_registry_addresses_are_converted() {
        let flag = AtomicBool::new(true);
        let hit = |u: &str| page(&WebUrl::parse(u).unwrap(), &flag).is_some();
        assert!(hit("https://clinicaltrials.gov/study/NCT01228084") && hit("https://dsld.od.nih.gov/label/43261") && hit(reports_url("creatine").unwrap().as_str()));
        for u in ["https://clinicaltrials.gov/about", "https://clinicaltrials.gov/study/NCT1", "https://muu.fi/study/NCT01228084", "https://dsld.od.nih.gov/label/a", "https://dailymed.nlm.nih.gov/dailymed/drugInfo.cfm?setid=x", "https://api.fda.gov/drug/event.json?search=x"] {
            assert!(!hit(u), "{u}");
        }
    }
}
