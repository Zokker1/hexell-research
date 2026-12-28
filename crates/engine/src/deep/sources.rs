//! The choice and quality of sources: the topic's own site and the original sources first, commercial ones are marked.
use super::*;

/// The type of a source's publisher. It does not replace checking a claim against the passage of the source.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    /// The own site of the subject of the study.
    Oma,
    Tutkimus,
    Viranomainen,
    Media,
    Muu,
    /// The publisher sells products or services related to the topic.
    Kaupallinen,
}
impl Origin {
    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Origin::Oma => l.pick("aiheen oma sivusto", "the subject's own site"),
            Origin::Tutkimus => l.pick("tutkimus", "research"),
            Origin::Viranomainen => l.pick("viranomainen", "authority"),
            Origin::Media => l.pick("media", "media"),
            Origin::Muu => l.pick("muu sivusto", "other site"),
            Origin::Kaupallinen => l.pick("kaupallinen lähde", "commercial source"),
        }
    }
}
pub(super) const ORIGIN_TASK: &str = "Arvioi myös sivun julkaisija kenttään source_kind: tutkimus = alkuperäinen tutkimusartikkeli tai tieteellinen katsaus itse, ei siitä kertova juttu; viranomainen = viranomainen, tilastolaitos tai kansainvälinen järjestö; media = toimitettu uutis- tai aikakauslehti; kaupallinen = julkaisija myy tai välittää aiheeseen liittyviä tuotteita tai palveluja tai sivu on mainos tai kumppanuussisältöä, vaikka teksti olisi artikkeli; muu = blogi, foorumi, tietosanakirja tai muu.";
pub(super) const ORIGIN_TASK_EN: &str = "Also judge the publisher of the page in the source_kind field: research = the original research article or scientific review itself, not a story about it; authority = a public authority, statistical office or international organisation; media = an edited newspaper or magazine; commercial = the publisher sells or brokers products or services related to the topic, or the page is advertising or affiliate content, even if the text looks like an article; other = a blog, forum, encyclopedia or something else.";

pub(super) fn within(host: &str, domain: &str) -> bool {
    host == domain || host.strip_suffix(domain).is_some_and(|h| h.ends_with('.'))
}
/// A domain named by the model is accepted only if it is a mere public identifier.
pub(super) fn domain(raw: &str) -> Option<String> {
    let s = raw.trim().trim_start_matches("https://").trim_start_matches("http://");
    let host = s.split('/').next()?.to_lowercase();
    let host = host.strip_prefix("www.").unwrap_or(&host).to_string();
    // The identifier of a platform would bring the pages of all the other users too.
    const SHARED: [&str; 16] = ["youtube.com", "facebook.com", "instagram.com", "x.com", "twitter.com", "tiktok.com", "linkedin.com", "reddit.com", "medium.com", "substack.com", "wikipedia.org", "amazon.com", "google.com", "github.io", "wordpress.com", "blogspot.com"];
    let ok = host.contains('.')
        && host.split('.').all(|p| !p.is_empty() && p.chars().all(|c| c.is_alphanumeric() || c == '-'))
        && host.rsplit('.').next().is_some_and(|t| t.len() >= 2 && t.chars().all(char::is_alphabetic))
        && host_of(&format!("https://{host}/")) == host
        && !SHARED.contains(&host.as_str());
    ok.then_some(host)
}
/// Accepts those of the named sites that appear in the search results, the user's links or the question.
/// A subsite of a confirmed site is valid at the same time.
pub(super) fn confirmed(named: &[String], seen: &[String], goal: &str) -> Vec<String> {
    let goal = goal.to_lowercase();
    let mut sites: Vec<String> = named.iter().filter_map(|s| domain(s)).collect();
    sites.sort_by_key(String::len);
    sites.dedup();
    let mut out: Vec<String> = vec![];
    for d in sites {
        if goal.contains(&d) || out.iter().any(|o| within(&d, o)) || seen.iter().any(|u| within(&host_of(u), &d)) {
            out.push(d);
        }
    }
    out
}
/// The distribution of the source base for the reader.
pub(super) fn mix(origins: impl Iterator<Item = Origin>, l: Lang) -> String {
    let mut n = BTreeMap::<Origin, usize>::new();
    for o in origins {
        *n.entry(o).or_default() += 1;
    }
    if n.is_empty() {
        return String::new();
    }
    let list: Vec<_> = n.iter().map(|(o, n)| format!("{} {n}", o.label(l))).collect();
    say!(l, " Viitatuista lähteistä: {}. Tyyppi kuvaa julkaisijaa, ei yksittäisen väitteen luotettavuutta.", " Of the cited sources: {}. The type describes the publisher, not the reliability of a single claim.", list.join(", "))
}
/// The type that can be inferred with certainty from the address. An unclear one is left for the reader of the page to assess.
pub(super) fn known(url: &str, own: &[String]) -> Option<Origin> {
    let host = host_of(url);
    let any = |list: &[&str]| list.iter().any(|d| within(&host, d));
    if own.iter().any(|d| within(&host, d)) {
        return Some(Origin::Oma);
    }
    if any(&[
        "pubmed.ncbi.nlm.nih.gov", "pmc.ncbi.nlm.nih.gov", "arxiv.org", "doi.org", "europepmc.org", "biorxiv.org", "medrxiv.org",
        "cochranelibrary.com", "jamanetwork.com", "nejm.org", "bmj.com", "plos.org", "frontiersin.org", "mdpi.com", "sciencedirect.com",
        "springer.com", "biomedcentral.com", "academic.oup.com", "onlinelibrary.wiley.com", "tandfonline.com", "pnas.org", "cell.com",
        "thelancet.com", "aclanthology.org", "journals.sagepub.com", "ahajournals.org", "julkari.fi", "theseus.fi",
    ]) || within(&host, "nature.com") && url.contains("/articles/s")
        || within(&host, "science.org") && url.contains("/doi/")
    {
        return Some(Origin::Tutkimus);
    }
    // A trial's own registry record and a manufacturer's package label: the authority only publishes them.
    if within(&host, "clinicaltrials.gov") {
        return Some(Origin::Tutkimus);
    }
    if host == "dsld.od.nih.gov" {
        return Some(Origin::Kaupallinen);
    }
    let public = [".gov", ".int", ".europa.eu", ".gov.uk", ".gouv.fr"].iter().any(|e| host.ends_with(e));
    if public || any(&["europa.eu", "nhs.uk", "stat.fi", "thl.fi", "fimea.fi", "ruokavirasto.fi", "finlex.fi", "vero.fi", "kela.fi", "suomi.fi", "traficom.fi", "tukes.fi", "stm.fi", "vm.fi", "oecd.org", "worldbank.org", "un.org"]) {
        return Some(Origin::Viranomainen);
    }
    None
}
/// The reader's assessment supplements what is known from the address. The page's own claim is not enough for the own site.
pub(super) fn settle(url: &str, own: &[String], read: &Value) -> Origin {
    known(url, own).unwrap_or(match read.as_str() {
        Some("tutkimus" | "research") => Origin::Tutkimus,
        Some("viranomainen" | "authority") => Origin::Viranomainen,
        Some("media") => Origin::Media,
        Some("kaupallinen" | "commercial") => Origin::Kaupallinen,
        _ => Origin::Muu,
    })
}
/// The size of one part to be read and the maximum number of parts. The subject's own page and a page given by the user are read
/// in full, an original study and an authority's publication closely, the others in one go.
pub(super) fn portion(url: &str, own: &[String], link: bool, digest: bool) -> (usize, usize) {
    match known(url, own) {
        _ if digest => (200_000, 1),
        Some(Origin::Oma) => (16_000, 8),
        _ if link => (24_000, 8),
        Some(Origin::Tutkimus | Origin::Viranomainen) => (24_000, 3),
        _ => (70_000, 1),
    }
}
/// The beginnings of the words of the question. Finnish inflection is left out when they are compared and not whole words.
pub(super) fn stems(question: &str) -> BTreeSet<String> {
    keywords(question).iter().filter(|w| w.chars().count() > 3).map(|w| w.chars().take(6).collect()).collect()
}
/// The pages already read in the order in which the answer to the question is most likely to be found in them.
pub(super) fn likely(question: &str, pages: &[(String, Value)], notes: &[Note]) -> Vec<String> {
    let stems = stems(question);
    let mut out: Vec<(i32, &String)> = pages
        .iter()
        .filter(|(_, v)| v["status"] == "read")
        .map(|(hint, v)| {
            let mut hay = format!("{hint} {}", v["title"].as_str().unwrap_or(""));
            for n in notes.iter().filter(|n| v["url"] == n.source.url.as_str()) {
                hay.push(' ');
                hay.push_str(&n.claim);
            }
            let hay = hay.to_lowercase();
            let hits = stems.iter().filter(|s| hay.contains(s.as_str())).count() as i32;
            let first = match v["origin"].as_str() {
                Some("oma") => 4,
                Some("tutkimus" | "viranomainen") => 2,
                _ => 0,
            };
            (if hits == 0 { 0 } else { hits * 2 + first }, hint)
        })
        .filter(|(n, _)| *n > 0)
        .collect();
    out.sort_by_key(|(n, _)| std::cmp::Reverse(*n));
    out.into_iter().map(|(_, u)| u.clone()).collect()
}
/// The reading queue for a theme: the largest score first, in a tie the order in which they were found. Those judged side issues
/// wait in a queue of their own until there is nothing else to read.
#[derive(Default)]
pub(super) struct Queue(Vec<(i32, String)>, Vec<(i32, String)>);
impl Queue {
    pub fn push(&mut self, score: i32, url: String) {
        Self::put(&mut self.0, score, url);
    }
    pub fn defer(&mut self, score: i32, url: String) {
        Self::put(&mut self.1, score, url);
    }
    fn put(list: &mut Vec<(i32, String)>, score: i32, url: String) {
        let at = list.partition_point(|(s, _)| *s >= score);
        list.insert(at, (score, url));
    }
    pub fn urls(&self) -> impl Iterator<Item = &String> {
        self.0.iter().chain(&self.1).map(|(_, u)| u)
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty() && self.1.is_empty()
    }
    /// Is there anything in the queue other than side issues?
    pub fn ready(&self) -> bool {
        !self.0.is_empty()
    }
    /// `later`: taken from the queue of side issues.
    pub fn take(&mut self, later: bool, mut fits: impl FnMut(&str) -> bool) -> Option<String> {
        let list = if later { &mut self.1 } else { &mut self.0 };
        let at = list.iter().position(|(_, u)| fits(u))?;
        Some(list.remove(at).1)
    }
}
/// The sites that are not worth trying again at once: those judged commercial and those that repeatedly prevent reading.
pub(super) fn avoid(pages: &[(String, Value)]) -> BTreeSet<String> {
    let mut hosts = BTreeMap::<String, (usize, bool, bool)>::new();
    for (hint, v) in pages {
        let at = hosts.entry(host_of(v["url"].as_str().unwrap_or(hint))).or_default();
        match v["status"].as_str() {
            Some("failed") => at.0 += 1,
            _ => at.1 = true,
        }
        at.2 |= v["origin"] == "kaupallinen";
    }
    hosts.into_iter().filter(|(_, (failed, open, shop))| *shop || *failed >= 2 && !open).map(|(h, _)| h).collect()
}
/// An open archive to which anyone can submit a publication. The address does not tell whether it has been peer reviewed.
pub(super) fn unreviewed(url: &str) -> bool {
    let host = host_of(url);
    ["arxiv.org", "biorxiv.org", "medrxiv.org", "zenodo.org", "ssrn.com", "preprints.org", "researchsquare.com", "osf.io", "researchgate.net", "figshare.com"].iter().any(|d| within(&host, d))
}
/// Archives that have publications of many publishers: several pages of them can be read at a time.
pub(super) fn archive(host: &str) -> bool {
    ["pmc.ncbi.nlm.nih.gov", "pubmed.ncbi.nlm.nih.gov", "arxiv.org", "doi.org", "europepmc.org", "clinicaltrials.gov", "dailymed.nlm.nih.gov", "dsld.od.nih.gov"].iter().any(|d| within(host, d))
}
/// The value of a search result: relevance to the question, placing by the search engine and quality of the source.
pub(super) fn score(found: &Value, place: usize, terms: &BTreeSet<String>, own: &[String], seen: &BTreeSet<String>, avoid: &BTreeSet<String>) -> i32 {
    let url = found["url"].as_str().unwrap_or("");
    let host = host_of(url);
    let hay = format!("{} {} {url}", found["title"].as_str().unwrap_or(""), found["snippet"].as_str().unwrap_or("")).to_lowercase();
    let hits = terms.iter().filter(|k| hay.contains(*k)).count();
    let mut n = (hits * 12 / terms.len().max(1)) as i32 - (place as i32 / 3).min(5);
    // The top of a database search is read first, but the rest alternate with the web sources.
    if found["engine"].is_string() {
        return n.max(0) + 9 - 2 * place as i32;
    }
    n += match known(url, own) {
        Some(Origin::Oma) => 12,
        Some(Origin::Kaupallinen) | None => 0,
        Some(_) => 7,
    };
    if !seen.contains(&host) {
        n += 2;
    }
    let path = url.to_lowercase();
    let selling = ["/product", "/shop", "/store/", "/collections/", "/cart", "coupon", "discount", "affiliate"].iter().any(|p| path.contains(p));
    if avoid.contains(&host) || selling {
        n -= 10;
    }
    // These require signing in or do not contain readable text.
    if ["x.com", "twitter.com", "facebook.com", "instagram.com", "tiktok.com", "youtube.com", "pinterest.com"].iter().any(|d| within(&host, d)) {
        n -= 12;
    }
    n
}
/// The internal pages of the own site that may have content.
pub(super) fn inner(page: &str, links: &[String], own: &[String]) -> Vec<String> {
    let skip = ["privacy", "terms", "cart", "login", "account", "signin", "signup", "cookie", "career", "contact", "refund", "shipping", "/cdn", "/search", "/product", "/collections", "/shop", "/store"];
    let file = [".jpg", ".jpeg", ".png", ".webp", ".svg", ".gif", ".zip", ".mp4", ".mp3", ".css", ".js", ".xml", ".ico"];
    let mut out: Vec<String> = vec![];
    for link in links {
        let Ok(mut url) = WebUrl::parse(link) else { continue };
        url.set_fragment(None);
        url.set_query(None);
        let path = url.path().to_lowercase();
        let host = host_of(url.as_str());
        let text = url.to_string();
        if url.scheme() == "https"
            && own.iter().any(|d| within(&host, d))
            && !skip.iter().any(|w| path.contains(w))
            && !file.iter().any(|e| path.ends_with(e))
            && text.trim_end_matches('/') != page.trim_end_matches('/')
            && !out.contains(&text)
        {
            out.push(text);
        }
    }
    out.truncate(40);
    out
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn domains() {
        assert_eq!(domain("https://www.Esimerkki.fi/polku").as_deref(), Some("esimerkki.fi"));
        for bad in ["localhost", "127.0.0.1", "a b.fi", "youtube.com", "x.fi:80", "u@x.fi", "", ".fi"] {
            assert_eq!(domain(bad), None, "{bad}");
        }
        assert!(within("a.b.fi", "b.fi") && !within("ab.fi", "b.fi"));
    }
    #[test]
    fn important_pages_are_read_closely() {
        let own = ["kohde.fi".to_string()];
        let of = |u: &str, link: bool| portion(u, &own, link, false);
        let (subject, given, study, other) = (of("https://www.kohde.fi/a", false), of("https://blogi.example/a", true), of("https://pmc.ncbi.nlm.nih.gov/articles/PMC1/", false), of("https://fi.wikipedia.org/wiki/A", false));
        assert_eq!(subject, of("https://www.kohde.fi/a", true));
        // More parts or a smaller part: more notes from the same text.
        assert!(subject.0 < study.0 && subject.1 > study.1 && given.1 > study.1 && study.1 > other.1);
        assert_eq!(portion("https://www.kohde.fi/a", &own, true, true).1, 1);
        let page = |status: &str, origin: &str| json!({"status":status,"origin":origin,"title":"Sähkön hinnat","url":"u"});
        let pages = [("a", "read", "media"), ("b", "failed", "oma"), ("c", "read", "oma"), ("d", "read", "tutkimus")].map(|(k, s, o)| (k.to_string(), page(s, o)));
        assert_eq!(likely("Miten sähkön hinta muodostuu?", &pages, &[]), ["c", "d", "a"]);
        assert!(likely("Kissojen uni", &pages, &[]).is_empty());
    }
    #[test]
    fn confirmed_sites() {
        let named = ["protocol.a.fi", "a.fi", "keksitty.fi", "b.fi"].map(String::from);
        let seen = ["https://www.a.fi/x".to_string(), "https://eib.fi/".to_string()];
        assert_eq!(confirmed(&named, &seen, "Mitä sivu b.fi sanoo?"), ["a.fi", "b.fi", "protocol.a.fi"]);
    }
    #[test]
    fn kinds() {
        let own = ["bryanjohnson.com".to_string()];
        let is = |u: &str, k: &str| settle(u, &own, &json!(k));
        assert_eq!(is("https://protocol.bryanjohnson.com/", "kaupallinen"), Origin::Oma);
        // A shop that claims to be official does not get the mark of the own site.
        assert_eq!(is("https://getbryanjohnson.com/", "oma"), Origin::Muu);
        assert_eq!(is("https://pmc.ncbi.nlm.nih.gov/articles/PMC1/", "muu"), Origin::Tutkimus);
        assert_eq!(is("https://www.fda.gov/x", "media"), Origin::Viranomainen);
        assert_eq!(is("https://clinicaltrials.gov/study/NCT1", "viranomainen"), Origin::Tutkimus);
        assert_eq!(is("https://dsld.od.nih.gov/label/1", "viranomainen"), Origin::Kaupallinen);
        assert_eq!(is("https://vitamins.example/blog/a", "kaupallinen"), Origin::Kaupallinen);
        assert_eq!(serde_json::to_value(Origin::Oma).unwrap(), "oma");
    }
    #[test]
    fn best_first() {
        let own = ["bryanjohnson.com".to_string()];
        let terms: BTreeSet<String> = ["blueprint", "protocol"].map(String::from).into();
        let shops = BTreeSet::from(["shop.example".to_string()]);
        let mut q = Queue::default();
        for (i, u) in ["https://x.com/bj/blueprint-protocol", "https://shop.example/blueprint-protocol", "https://news.example/blueprint-protocol", "https://pubmed.ncbi.nlm.nih.gov/1/", "https://protocol.bryanjohnson.com/"].iter().enumerate() {
            q.push(score(&json!({"url":u}), i, &terms, &own, &BTreeSet::new(), &shops), u.to_string());
        }
        let order: Vec<_> = q.urls().map(|u| host_of(u)).collect();
        assert_eq!(order[0], "protocol.bryanjohnson.com");
        assert_eq!(order[3..], ["shop.example", "x.com"]);
        assert!(q.take(false, |u| u.contains("pubmed")).is_some() && q.take(false, |u| u.contains("pubmed")).is_none());
        // A side issue does not come from the ordinary queue even if its score were the largest.
        q.defer(99, "https://pmc.ncbi.nlm.nih.gov/historia".into());
        assert!(q.urls().any(|u| u.ends_with("historia")) && q.take(false, |u| u.ends_with("historia")).is_none());
        while q.take(false, |_| true).is_some() {}
        assert!(!q.ready() && !q.is_empty());
        assert_eq!(q.take(true, |_| true).as_deref(), Some("https://pmc.ncbi.nlm.nih.gov/historia"));
        assert!(q.is_empty());
    }
    #[test]
    fn hosts_to_avoid() {
        let page = |u: &str, status: &str, origin: Option<&str>| (u.to_string(), json!({"status":status,"origin":origin}));
        let pages = [
            page("https://kerran.fi/1", "failed", None),
            page("https://estaa.fi/1", "failed", None),
            page("https://estaa.fi/2", "failed", None),
            page("https://osin.fi/1", "failed", None),
            page("https://osin.fi/2", "failed", None),
            page("https://osin.fi/3", "read", Some("media")),
            page("https://kauppa.fi/1", "read", Some("kaupallinen")),
        ];
        assert_eq!(avoid(&pages), ["estaa.fi", "kauppa.fi"].map(String::from).into());
    }
    #[test]
    fn inner_pages() {
        let own = ["a.fi".to_string()];
        let links = ["https://a.fi/#x", "https://a.fi/uni?ref=1", "https://a.fi/uni", "https://b.fi/uni", "https://a.fi/privacy-policy", "https://a.fi/k.png", "http://a.fi/uni2"].map(String::from);
        assert_eq!(inner("https://a.fi/", &links, &own), ["https://a.fi/uni"]);
    }
}
