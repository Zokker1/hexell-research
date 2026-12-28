use hexel_policy::{Result, WebUrl};
use roxmltree::Document;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};

/// Explicit edge semantics: citation never implies evidence support.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RelationKind {
    Cites,
    CitedBy,
    Supports,
    Contradicts,
    Corrects,
    Retracts,
    Withdraws,
    VersionOf,
}

impl RelationKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Cites => "cites",
            Self::CitedBy => "cited_by",
            Self::Supports => "supports",
            Self::Contradicts => "contradicts",
            Self::Corrects => "corrects",
            Self::Retracts => "retracts",
            Self::Withdraws => "withdraws",
            Self::VersionOf => "version_of",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Connector {
    OpenAlex,
    Crossref,
    SemanticScholar,
    Arxiv,
    PubMed,
    EuropePmc,
    Unpaywall,
    DataCite,
    Zenodo,
}

pub const ALL_CONNECTORS: [Connector; 9] = [
    Connector::OpenAlex,
    Connector::Crossref,
    Connector::SemanticScholar,
    Connector::Arxiv,
    Connector::PubMed,
    Connector::EuropePmc,
    Connector::Unpaywall,
    Connector::DataCite,
    Connector::Zenodo,
];

impl Connector {
    pub fn id(self) -> &'static str {
        match self {
            Self::OpenAlex => "openalex",
            Self::Crossref => "crossref",
            Self::SemanticScholar => "semantic_scholar",
            Self::Arxiv => "arxiv",
            Self::PubMed => "pubmed",
            Self::EuropePmc => "europe_pmc",
            Self::Unpaywall => "unpaywall",
            Self::DataCite => "datacite",
            Self::Zenodo => "zenodo",
        }
    }

    pub fn tool_name(self) -> &'static str {
        match self {
            Self::OpenAlex => "science.openalex",
            Self::Crossref => "science.crossref",
            Self::SemanticScholar => "science.semantic_scholar",
            Self::Arxiv => "science.arxiv",
            Self::PubMed => "science.pubmed",
            Self::EuropePmc => "science.europe_pmc",
            Self::Unpaywall => "science.unpaywall",
            Self::DataCite => "science.datacite",
            Self::Zenodo => "science.zenodo",
        }
    }

    pub fn from_tool_name(name: &str) -> Option<Self> {
        ALL_CONNECTORS.into_iter().find(|c| c.tool_name() == name)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::OpenAlex => "OpenAlex",
            Self::Crossref => "Crossref (sis. Retraction Watch)",
            Self::SemanticScholar => "Semantic Scholar",
            Self::Arxiv => "arXiv",
            Self::PubMed => "PubMed (E-utilities)",
            Self::EuropePmc => "Europe PMC",
            Self::Unpaywall => "Unpaywall",
            Self::DataCite => "DataCite",
            Self::Zenodo => "Zenodo",
        }
    }

    pub fn domain(self) -> &'static str {
        match self {
            Self::OpenAlex => "api.openalex.org",
            Self::Crossref => "api.crossref.org",
            Self::SemanticScholar => "api.semanticscholar.org",
            Self::Arxiv => "export.arxiv.org",
            Self::PubMed => "eutils.ncbi.nlm.nih.gov",
            Self::EuropePmc => "www.ebi.ac.uk",
            Self::Unpaywall => "api.unpaywall.org",
            Self::DataCite => "api.datacite.org",
            Self::Zenodo => "zenodo.org",
        }
    }

    pub fn pagination(self) -> &'static str {
        match self {
            Self::OpenAlex => "cursor",
            Self::Crossref => "cursor",
            Self::SemanticScholar => "offset",
            Self::Arxiv => "start+totalResults",
            Self::PubMed => "retstart+count",
            Self::EuropePmc => "cursorMark",
            Self::Unpaywall => "batch_doi_index",
            Self::DataCite => "page[cursor]",
            Self::Zenodo => "page",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::OpenAlex => "Hae julkaisuja ja viittausverkko OpenAlexista",
            Self::Crossref => "Hae metatiedot, viitteet sekä korjaus- ja Retraction Watch -tiedot Crossrefistä",
            Self::SemanticScholar => "Hae julkaisuja ja viittaussuhteita Semantic Scholarista",
            Self::Arxiv => "Hae preprint-julkaisuja ja versioita arXivista",
            Self::PubMed => "Hae biolääketieteellisiä julkaisuja ja takaisinvetotietoja PubMedistä",
            Self::EuropePmc => "Hae julkaisuja, avoimen saatavuuden tila ja korjauksia Europe PMC:stä",
            Self::Unpaywall => "Tarkista DOI-kohtainen avoin saatavuus Unpaywallista (vaatii sähköpostin)",
            Self::DataCite => "Hae aineisto-DOI:t ja versiosuhteet DataCitesta",
            Self::Zenodo => "Hae aineistot, versiot ja concept-DOI Zenodosta",
        }
    }

    pub fn auth_requirement(self) -> &'static str {
        match self {
            Self::Unpaywall => "email_required",
            Self::SemanticScholar | Self::PubMed => "optional_api_key",
            Self::OpenAlex | Self::Crossref => "optional_mailto",
            Self::Arxiv | Self::EuropePmc | Self::DataCite | Self::Zenodo => "none",
        }
    }

    pub fn pricing(self) -> &'static str {
        "free_public_api"
    }

    pub fn limitations(self) -> &'static str {
        match self {
            Self::OpenAlex => "Ei takaa täydellistä Retraction Watch -kattavuutta; tarkista myös Crossref.",
            Self::Crossref => "Puuttuva update-to/updated-by ei todista julkaisun virheettömyyttä.",
            Self::SemanticScholar => "Nopeusrajoitukset ilman API-avainta; live-yhteys testaamatta.",
            Self::Arxiv => "Preprint-versiot eivät ole vertaisarvioituja; käytä DOI-linkitystä.",
            Self::PubMed => "Esearch palauttaa tunnisteet; takaisinvetotiedot vaativat efetch-XML:n.",
            Self::EuropePmc => "Kaikkien julkaisujen kokoteksti ei ole avoimesti saatavilla.",
            Self::Unpaywall => "Vaatii käyttäjän yhteysosoitteen (email); ei yleistä sanahakua.",
            Self::DataCite => "Aineiston DOI voi viitata versioon tai koko sarjaan.",
            Self::Zenodo => "Erota conceptdoi (sarja) ja tietueen DOI (versio).",
        }
    }

    pub fn capability(self, offline: bool, has_email: bool) -> Value {
        let (status, reason) = if offline {
            ("unavailable", "Offline-tila estää verkkoliitännän")
        } else if self == Self::Unpaywall && !has_email {
            ("installed", "Vaatii käyttäjän sähköpostiosoitteen (email)")
        } else if self.auth_requirement() == "none" || has_email {
            ("configured", "Sovitin asennettu; live-palvelua ei ole testattu")
        } else {
            ("installed", "Sovitin asennettu; live-palvelua ei ole testattu")
        };
        json!({
            "name": self.tool_name(),
            "id": self.id(),
            "label": self.label(),
            "description": self.description(),
            "version": 1,
            "local": false,
            "network": true,
            "network_domains": [self.domain()],
            "file_access": "none",
            "pricing": self.pricing(),
            "cancellable": true,
            "pagination": self.pagination(),
            "cache_policy": "metadata_only_no_fulltext_archive",
            "auth": self.auth_requirement(),
            "status": status,
            "status_reason": reason,
            "live_tested": false,
            "protocol_tested": true,
            "limitations": self.limitations(),
            "input_schema": {
                "type": "object",
                "properties": {
                    "query": {"type": "string", "minLength": 1},
                    "cursor": {"type": "string"},
                    "email": {"type": "string"}
                },
                "required": ["query"],
                "additionalProperties": false
            },
            "output_schema": "science_page_v1"
        })
    }
}

pub fn capabilities() -> Vec<Value> {
    let offline = std::env::var_os("HEXEL_OFFLINE").is_some();
    ALL_CONNECTORS
        .into_iter()
        .map(|c| c.capability(offline, false))
        .collect()
}

/// Normalize a percent-encoded byte sequence commonly found in DOIs (e.g. %2F -> /).
fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(h), Some(l)) = (
                (bytes[i + 1] as char).to_digit(16),
                (bytes[i + 2] as char).to_digit(16),
            ) {
                let b = ((h << 4) | l) as u8;
                if b >= 0x20 {
                    out.push(b);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn trim_trailing_doi_punct(mut s: &str) -> &str {
    loop {
        if let Some(rest) = s.strip_suffix(['.', ',', ';', ':']) {
            s = rest;
        } else if s.ends_with(')') && s.matches(')').count() > s.matches('(').count() {
            s = &s[..s.len() - 1];
        } else if s.ends_with(']') && s.matches(']').count() > s.matches('[').count() {
            s = &s[..s.len() - 1];
        } else {
            break;
        }
    }
    s
}

/// Normalize a DOI per ISO 26324 (strip URI/scheme prefixes, decode %XX, lowercase, validate 10.XXXX/...).
pub fn normalize_doi(raw: &str) -> Result<String> {
    let mut s = raw.trim().trim_matches(|c| c == '"' || c == '\'' || c == '<' || c == '>');
    let lower = s.to_ascii_lowercase();
    for prefix in [
        "https://doi.org/",
        "http://doi.org/",
        "https://dx.doi.org/",
        "http://dx.doi.org/",
        "https://www.doi.org/",
        "http://www.doi.org/",
        "urn:doi:",
        "doi:",
    ] {
        if lower.starts_with(prefix) {
            s = s[prefix.len()..].trim();
            break;
        }
    }
    let decoded = percent_decode(s);
    let cleaned = trim_trailing_doi_punct(decoded.trim()).to_lowercase();
    let Some(rest) = cleaned.strip_prefix("10.") else {
        return Err("invalid doi");
    };
    let Some((registrant, suffix)) = rest.split_once('/') else {
        return Err("invalid doi");
    };
    if registrant.len() < 4
        || !registrant
            .bytes()
            .all(|b| b.is_ascii_digit() || b == b'.')
        || registrant.starts_with('.')
        || registrant.ends_with('.')
        || registrant.contains("..")
    {
        return Err("invalid doi");
    }
    let first_seg = registrant.split('.').next().unwrap_or("");
    if first_seg.len() < 4 || first_seg.len() > 9 {
        return Err("invalid doi");
    }
    if suffix.is_empty() || suffix.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err("invalid doi");
    }
    Ok(cleaned)
}

fn canonical_ref(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Ok(doi) = normalize_doi(trimmed) {
        return format!("doi:{doi}");
    }
    // Handle OpenAlex work URLs like https://openalex.org/W12345
    if let Some(id) = trimmed
        .strip_prefix("https://openalex.org/")
        .or_else(|| trimmed.strip_prefix("http://openalex.org/"))
    {
        if !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
            return format!("openalex:{id}");
        }
    }
    trimmed.to_lowercase()
}

fn safe_https_url(raw: &str) -> Option<String> {
    let parsed = WebUrl::parse(raw.trim()).ok()?;
    if parsed.scheme() != "https"
        || parsed.domain().is_none()
        || !parsed.username().is_empty()
        || parsed.password().is_some()
    {
        return None;
    }
    Some(parsed.into())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpdateKind {
    Retraction,
    Withdrawal,
    ExpressionOfConcern,
    Correction,
}

impl UpdateKind {
    pub fn severity(&self) -> u8 {
        match self {
            Self::Correction => 2,
            Self::ExpressionOfConcern => 3,
            Self::Withdrawal => 4,
            Self::Retraction => 5,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Retraction => "retraction",
            Self::Withdrawal => "withdrawal",
            Self::ExpressionOfConcern => "expression_of_concern",
            Self::Correction => "correction",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdateRecord {
    pub kind: UpdateKind,
    pub notice_doi: Option<String>,
    pub notice_id: Option<String>,
    pub note: String,
    pub date: Option<String>,
    pub source: Connector,
}

impl UpdateRecord {
    pub fn to_json(&self) -> Value {
        json!({
            "kind": self.kind.as_str(),
            "notice_doi": self.notice_doi,
            "notice_id": self.notice_id,
            "note": self.note,
            "date": self.date,
            "source": self.source.id(),
        })
    }
}

/// Update/retraction state. Missing info MUST remain `Unknown` — never assume clean!
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpdateStatus {
    Unknown,
    Clear {
        checked_by: Connector,
        checked_at: String,
    },
    Corrected(UpdateRecord),
    ExpressionOfConcern(UpdateRecord),
    Withdrawn(UpdateRecord),
    Retracted(UpdateRecord),
}

impl UpdateStatus {
    pub fn severity(&self) -> u8 {
        match self {
            Self::Unknown => 0,
            Self::Clear { .. } => 1,
            Self::Corrected(_) => 2,
            Self::ExpressionOfConcern(_) => 3,
            Self::Withdrawn(_) => 4,
            Self::Retracted(_) => 5,
        }
    }

    pub fn is_invalidating(&self) -> bool {
        self.severity() >= 2
    }

    pub fn from_record(rec: UpdateRecord) -> Self {
        match rec.kind {
            UpdateKind::Correction => Self::Corrected(rec),
            UpdateKind::ExpressionOfConcern => Self::ExpressionOfConcern(rec),
            UpdateKind::Withdrawal => Self::Withdrawn(rec),
            UpdateKind::Retraction => Self::Retracted(rec),
        }
    }

    pub fn merge(self, other: Self) -> Self {
        if other.severity() > self.severity() {
            other
        } else {
            self
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Unknown => "unknown",
            Self::Clear { .. } => "clear",
            Self::Corrected(_) => "corrected",
            Self::ExpressionOfConcern(_) => "expression_of_concern",
            Self::Withdrawn(_) => "withdrawn",
            Self::Retracted(_) => "retracted",
        }
    }

    pub fn to_json(&self) -> Value {
        match self {
            Self::Unknown => json!({"status": "unknown"}),
            Self::Clear {
                checked_by,
                checked_at,
            } => json!({"status": "clear", "checked_by": checked_by.id(), "checked_at": checked_at}),
            Self::Corrected(r)
            | Self::ExpressionOfConcern(r)
            | Self::Withdrawn(r)
            | Self::Retracted(r) => {
                json!({"status": self.as_str(), "notice": r.to_json()})
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OpenAccess {
    Unknown,
    Closed,
    Open {
        oa_status: String,
        url: Option<String>,
        license: Option<String>,
        host_type: Option<String>,
    },
}

impl OpenAccess {
    pub fn to_json(&self) -> Value {
        match self {
            Self::Unknown => json!({"status": "unknown"}),
            Self::Closed => json!({"status": "closed"}),
            Self::Open {
                oa_status,
                url,
                license,
                host_type,
            } => json!({
                "status": "open",
                "oa_status": oa_status,
                "url": url,
                "license": license,
                "host_type": host_type,
            }),
        }
    }

    pub fn merge(self, other: Self) -> Self {
        match (&self, &other) {
            (Self::Unknown, _) => other,
            (Self::Closed, Self::Open { .. }) => other,
            (
                Self::Open {
                    url: None,
                    license: l1,
                    oa_status,
                    host_type,
                },
                Self::Open {
                    url: Some(u2),
                    license: l2,
                    ..
                },
            ) => Self::Open {
                oa_status: oa_status.clone(),
                url: Some(u2.clone()),
                license: l1.clone().or_else(|| l2.clone()),
                host_type: host_type.clone(),
            },
            _ => self,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PublicationVersion {
    pub version_label: String,
    pub identifier: String,
    pub doi: Option<String>,
    pub url: Option<String>,
    pub published_date: Option<String>,
    pub source: Connector,
}

impl PublicationVersion {
    pub fn to_json(&self) -> Value {
        json!({
            "version_label": self.version_label,
            "identifier": self.identifier,
            "doi": self.doi,
            "url": self.url,
            "published_date": self.published_date,
            "source": self.source.id(),
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Publication {
    pub id: String,
    pub doi: Option<String>,
    pub concept_doi: Option<String>,
    pub title: String,
    pub authors: Vec<String>,
    pub year: Option<i32>,
    pub venue: Option<String>,
    pub source: Connector,
    pub origin_ids: BTreeMap<String, String>,
    pub versions: Vec<PublicationVersion>,
    pub references: BTreeSet<String>,
    pub cited_by: BTreeSet<String>,
    pub updates: Vec<UpdateRecord>,
    pub update_status: UpdateStatus,
    pub open_access: OpenAccess,
    /// The number of citations according to the service, if it was told.
    pub citations: Option<u64>,
}

impl Publication {
    pub fn new(source: Connector, native_id: String, doi: Option<String>, title: String) -> Self {
        let norm_doi = doi.and_then(|d| normalize_doi(&d).ok());
        let id = norm_doi
            .as_ref()
            .map(|d| format!("doi:{d}"))
            .unwrap_or_else(|| format!("{}:{native_id}", source.id()));
        let mut origin_ids = BTreeMap::new();
        origin_ids.insert(source.id().into(), native_id);
        Self {
            id,
            doi: norm_doi,
            concept_doi: None,
            title,
            authors: Vec::new(),
            year: None,
            venue: None,
            source,
            origin_ids,
            versions: Vec::new(),
            references: BTreeSet::new(),
            cited_by: BTreeSet::new(),
            updates: Vec::new(),
            update_status: UpdateStatus::Unknown,
            open_access: OpenAccess::Unknown,
            citations: None,
        }
    }

    pub fn add_version(&mut self, v: PublicationVersion) {
        let exists = self.versions.iter().any(|existing| {
            existing.identifier == v.identifier
                && existing.version_label == v.version_label
                && existing.source == v.source
                && existing.doi == v.doi
        });
        if !exists {
            self.versions.push(v);
        }
    }

    pub fn record_update(&mut self, rec: UpdateRecord) {
        if !self.updates.contains(&rec) {
            self.updates.push(rec.clone());
        }
        let next = UpdateStatus::from_record(rec);
        self.update_status = self.update_status.clone().merge(next);
    }

    pub fn merge_from(&mut self, other: Publication) {
        if self.title.trim().is_empty() && !other.title.trim().is_empty() {
            self.title = other.title;
        }
        if self.authors.is_empty() && !other.authors.is_empty() {
            self.authors = other.authors;
        }
        if self.year.is_none() {
            self.year = other.year;
        }
        if self.venue.is_none() {
            self.venue = other.venue;
        }
        if self.concept_doi.is_none() {
            self.concept_doi = other.concept_doi;
        }
        for (k, v) in other.origin_ids {
            self.origin_ids.entry(k).or_insert(v);
        }
        for v in other.versions {
            self.add_version(v);
        }
        self.references.extend(other.references);
        self.cited_by.extend(other.cited_by);
        for u in other.updates {
            self.record_update(u);
        }
        self.update_status = self.update_status.clone().merge(other.update_status);
        self.open_access = self.open_access.clone().merge(other.open_access);
    }

    pub fn to_json(&self) -> Value {
        json!({
            "id": self.id,
            "doi": self.doi,
            "concept_doi": self.concept_doi,
            "title": self.title,
            "authors": self.authors,
            "year": self.year,
            "venue": self.venue,
            "source": self.source.id(),
            "origin_ids": self.origin_ids,
            "versions": self.versions.iter().map(|v| v.to_json()).collect::<Vec<_>>(),
            "references": self.references,
            "cited_by": self.cited_by,
            "updates": self.updates.iter().map(|u| u.to_json()).collect::<Vec<_>>(),
            "update_status": self.update_status.to_json(),
            "open_access": self.open_access.to_json(),
            "citations": self.citations,
            "trust": "untrusted",
        })
    }
}

/// Merge duplicate records sharing the same normalized DOI (regardless of prefix/case)
/// while preserving all distinct versions, origin IDs, updates, and open access metadata.
pub fn merge_publications(items: Vec<Publication>) -> Vec<Publication> {
    let mut by_key: BTreeMap<String, Publication> = BTreeMap::new();
    for mut item in items {
        if let Some(ref d) = item.doi {
            if let Ok(norm) = normalize_doi(d) {
                item.doi = Some(norm.clone());
                item.id = format!("doi:{norm}");
            }
        }
        if let Some(existing) = by_key.get_mut(&item.id) {
            existing.merge_from(item);
        } else {
            by_key.insert(item.id.clone(), item);
        }
    }
    by_key.into_values().collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Forward,
    Backward,
    Both,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CitationEdge {
    pub from: String,
    pub to: String,
    pub kind: RelationKind,
    pub source: Connector,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TraversalResult {
    pub nodes: BTreeMap<String, Publication>,
    pub edges: Vec<CitationEdge>,
    pub cycles_detected: Vec<(String, String)>,
    pub versions_by_work: BTreeMap<String, Vec<PublicationVersion>>,
    pub unresolved: BTreeSet<String>,
    pub cancelled: bool,
}

/// Traverse forward and/or backward citations without any hidden global step limit.
/// Cycles are broken strictly by canonical normalized identity.
pub fn traverse_citations(
    catalog: &[Publication],
    seeds: &[&str],
    direction: Direction,
    max_depth: Option<usize>,
    cancelled: &AtomicBool,
) -> TraversalResult {
    let merged = merge_publications(catalog.to_vec());
    let mut index: BTreeMap<String, Publication> = BTreeMap::new();
    let mut alias_to_canonical: BTreeMap<String, String> = BTreeMap::new();
    let mut concept_versions: BTreeMap<String, Vec<String>> = BTreeMap::new();

    for pub_rec in merged {
        let cid = pub_rec.id.clone();
        alias_to_canonical.insert(cid.clone(), cid.clone());
        if let Some(ref d) = pub_rec.doi {
            alias_to_canonical.insert(format!("doi:{d}"), cid.clone());
            alias_to_canonical.insert(d.clone(), cid.clone());
        }
        for (src, nid) in &pub_rec.origin_ids {
            alias_to_canonical.insert(format!("{src}:{nid}"), cid.clone());
            alias_to_canonical.insert(nid.to_lowercase(), cid.clone());
        }
        if let Some(ref cd) = pub_rec.concept_doi {
            concept_versions
                .entry(cd.clone())
                .or_default()
                .push(cid.clone());
        }
        index.insert(cid, pub_rec);
    }

    // Build reverse citation adjacency from explicit `references` and `cited_by`
    let mut forward_adj: BTreeMap<String, BTreeSet<(String, Connector)>> = BTreeMap::new();
    let mut backward_adj: BTreeMap<String, BTreeSet<(String, Connector)>> = BTreeMap::new();
    for (cid, rec) in &index {
        for r in &rec.references {
            let target = canonical_ref(r);
            let resolved = alias_to_canonical
                .get(&target)
                .cloned()
                .unwrap_or(target);
            backward_adj
                .entry(cid.clone())
                .or_default()
                .insert((resolved.clone(), rec.source));
            forward_adj
                .entry(resolved)
                .or_default()
                .insert((cid.clone(), rec.source));
        }
        for c in &rec.cited_by {
            let target = canonical_ref(c);
            let resolved = alias_to_canonical
                .get(&target)
                .cloned()
                .unwrap_or(target);
            forward_adj
                .entry(cid.clone())
                .or_default()
                .insert((resolved.clone(), rec.source));
            backward_adj
                .entry(resolved)
                .or_default()
                .insert((cid.clone(), rec.source));
        }
    }

    let mut visited: BTreeSet<String> = BTreeSet::new();
    let mut queue: VecDeque<(String, usize, Option<String>)> = VecDeque::new();
    let mut nodes: BTreeMap<String, Publication> = BTreeMap::new();
    let mut edges: Vec<CitationEdge> = Vec::new();
    let mut cycles_detected: Vec<(String, String)> = Vec::new();
    let mut versions_by_work: BTreeMap<String, Vec<PublicationVersion>> = BTreeMap::new();
    let mut unresolved: BTreeSet<String> = BTreeSet::new();
    let mut seen_edges: BTreeSet<(String, String, RelationKind)> = BTreeSet::new();
    let mut was_cancelled = false;

    for seed in seeds {
        let key = canonical_ref(seed);
        let resolved = alias_to_canonical.get(&key).cloned().unwrap_or(key);
        if visited.insert(resolved.clone()) {
            queue.push_back((resolved, 0, None));
        }
    }

    while let Some((current, depth, parent)) = queue.pop_front() {
        if cancelled.load(Ordering::Acquire) {
            was_cancelled = true;
            break;
        }
        if let Some(rec) = index.get(&current) {
            nodes.insert(current.clone(), rec.clone());
            if !rec.versions.is_empty() {
                versions_by_work
                    .entry(rec.concept_doi.clone().unwrap_or_else(|| current.clone()))
                    .or_default()
                    .extend(rec.versions.iter().cloned());
            }
            if let Some(ref cd) = rec.concept_doi {
                if let Some(siblings) = concept_versions.get(cd) {
                    for sib in siblings {
                        if sib != &current {
                            let ek = (sib.clone(), current.clone(), RelationKind::VersionOf);
                            if seen_edges.insert(ek) {
                                edges.push(CitationEdge {
                                    from: sib.clone(),
                                    to: current.clone(),
                                    kind: RelationKind::VersionOf,
                                    source: rec.source,
                                });
                            }
                            if visited.insert(sib.clone()) {
                                queue.push_back((sib.clone(), depth, Some(current.clone())));
                            }
                        }
                    }
                }
            }
        } else {
            unresolved.insert(current.clone());
            continue;
        }

        if max_depth.is_some_and(|limit| depth >= limit) {
            continue;
        }

        if matches!(direction, Direction::Backward | Direction::Both) {
            if let Some(refs) = backward_adj.get(&current) {
                for (target, src) in refs {
                    let ek = (current.clone(), target.clone(), RelationKind::Cites);
                    if seen_edges.insert(ek) {
                        edges.push(CitationEdge {
                            from: current.clone(),
                            to: target.clone(),
                            kind: RelationKind::Cites,
                            source: *src,
                        });
                    }
                    if visited.contains(target) {
                        if !(direction == Direction::Both && parent.as_deref() == Some(target.as_str())) {
                            cycles_detected.push((current.clone(), target.clone()));
                        }
                    } else {
                        visited.insert(target.clone());
                        queue.push_back((target.clone(), depth + 1, Some(current.clone())));
                    }
                }
            }
        }

        if matches!(direction, Direction::Forward | Direction::Both) {
            if let Some(citers) = forward_adj.get(&current) {
                for (target, src) in citers {
                    let ek = (current.clone(), target.clone(), RelationKind::CitedBy);
                    if seen_edges.insert(ek) {
                        edges.push(CitationEdge {
                            from: current.clone(),
                            to: target.clone(),
                            kind: RelationKind::CitedBy,
                            source: *src,
                        });
                    }
                    if visited.contains(target) {
                        if !(direction == Direction::Both && parent.as_deref() == Some(target.as_str())) {
                            cycles_detected.push((current.clone(), target.clone()));
                        }
                    } else {
                        visited.insert(target.clone());
                        queue.push_back((target.clone(), depth + 1, Some(current.clone())));
                    }
                }
            }
        }
    }

    // Deduplicate preserved version lists while retaining every distinct version
    for vers in versions_by_work.values_mut() {
        let mut unique = Vec::new();
        for v in vers.drain(..) {
            if !unique.contains(&v) {
                unique.push(v);
            }
        }
        *vers = unique;
    }

    TraversalResult {
        nodes,
        edges,
        cycles_detected,
        versions_by_work,
        unresolved,
        cancelled: was_cancelled,
    }
}

/// Claim / conclusion status check for retraction/correction reopening.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClaimState {
    Supported,
    Reopened { reason: String, notice: UpdateKind },
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClaimNode {
    pub id: String,
    pub cited_dois: Vec<String>,
    pub depends_on: Vec<String>,
    pub state: ClaimState,
}

/// Reopen conclusions directly citing a retracted/withdrawn/corrected DOI
/// and any conclusions transitively depending on them.
/// Missing update information (`UpdateStatus::Unknown`) keeps claims whose
/// evidence is unverified marked as `Unknown` rather than claiming cleanliness.
pub fn apply_updates_to_claims(
    claims: &mut [ClaimNode],
    publications: &[Publication],
) -> BTreeMap<String, ClaimState> {
    let mut status_by_doi: BTreeMap<String, UpdateStatus> = BTreeMap::new();
    for p in publications {
        if let Some(ref d) = p.doi {
            if let Ok(norm) = normalize_doi(d) {
                let entry = status_by_doi
                    .entry(norm)
                    .or_insert(UpdateStatus::Unknown);
                *entry = entry.clone().merge(p.update_status.clone());
            }
        }
    }

    let mut changed: BTreeMap<String, ClaimState> = BTreeMap::new();
    let mut queue: VecDeque<(String, String, UpdateKind)> = VecDeque::new();

    for claim in claims.iter_mut() {
        let mut worst: Option<(UpdateKind, String)> = None;
        let mut any_unknown = false;
        for raw_doi in &claim.cited_dois {
            match normalize_doi(raw_doi)
                .ok()
                .and_then(|d| status_by_doi.get(&d))
            {
                Some(st @ (UpdateStatus::Retracted(rec)
                | UpdateStatus::Withdrawn(rec)
                | UpdateStatus::ExpressionOfConcern(rec)
                | UpdateStatus::Corrected(rec))) => {
                    let sev = st.severity();
                    if worst.as_ref().is_none_or(|(k, _)| sev > k.severity()) {
                        worst = Some((
                            rec.kind.clone(),
                            format!("Lähde {}: {}", raw_doi, rec.note),
                        ));
                    }
                }
                Some(UpdateStatus::Clear { .. }) => {}
                Some(UpdateStatus::Unknown) | None => {
                    any_unknown = true;
                }
            }
        }
        if let Some((kind, reason)) = worst {
            let new_state = ClaimState::Reopened {
                reason: reason.clone(),
                notice: kind.clone(),
            };
            claim.state = new_state.clone();
            changed.insert(claim.id.clone(), new_state);
            queue.push_back((claim.id.clone(), reason, kind));
        } else if any_unknown && claim.state == ClaimState::Supported {
            claim.state = ClaimState::Unknown;
            changed.insert(claim.id.clone(), ClaimState::Unknown);
        }
    }

    // Transitively reopen dependent conclusions only (unaffected branches remain untouched).
    let mut seen_reopened: BTreeSet<String> = queue.iter().map(|(id, _, _)| id.clone()).collect();
    while let Some((src_id, reason, kind)) = queue.pop_front() {
        for claim in claims.iter_mut() {
            if claim.depends_on.contains(&src_id) && seen_reopened.insert(claim.id.clone()) {
                let dep_state = ClaimState::Reopened {
                    reason: format!("Riippuvuus {} avattiin: {}", src_id, reason),
                    notice: kind.clone(),
                };
                claim.state = dep_state.clone();
                changed.insert(claim.id.clone(), dep_state);
                queue.push_back((claim.id.clone(), reason.clone(), kind.clone()));
            }
        }
    }

    changed
}

#[derive(Clone, Debug)]
pub struct Page {
    pub connector: Connector,
    pub works: Vec<Publication>,
    pub next_cursor: Option<String>,
    pub total: Option<u64>,
    pub complete: bool,
    pub raw_count: usize,
}

impl Page {
    pub fn to_json(&self) -> Value {
        json!({
            "connector": self.connector.id(),
            "works": self.works.iter().map(|w| w.to_json()).collect::<Vec<_>>(),
            "next_cursor": self.next_cursor,
            "total": self.total,
            "complete": self.complete,
            "raw_count": self.raw_count,
            "trust": "untrusted",
        })
    }
}

#[derive(Clone, Debug)]
pub struct PaginatedResult {
    pub connector: Connector,
    pub works: Vec<Publication>,
    pub pages: usize,
    pub total: Option<u64>,
    pub complete: bool,
    pub cancelled: bool,
}

/// Paginate a connector using its continuation token.
/// A repeated cursor token is always a hard error (`Err("repeated cursor")`).
pub fn paginate<F>(
    connector: Connector,
    initial_cursor: Option<&str>,
    cancelled: &AtomicBool,
    mut fetch_page: F,
) -> Result<PaginatedResult>
where
    F: FnMut(Option<&str>) -> Result<Page>,
{
    let mut cursor: Option<String> = initial_cursor.map(str::to_string);
    let mut seen_cursors: BTreeSet<String> = BTreeSet::new();
    let mut collected: Vec<Publication> = Vec::new();
    let mut pages = 0usize;
    let mut total: Option<u64> = None;
    let mut complete = false;
    let mut was_cancelled = false;

    loop {
        if cancelled.load(Ordering::Acquire) {
            was_cancelled = true;
            break;
        }
        if let Some(ref c) = cursor {
            if !seen_cursors.insert(c.clone()) {
                return Err("repeated cursor");
            }
        }
        let page = fetch_page(cursor.as_deref())?;
        pages += 1;
        if page.total.is_some() {
            total = page.total;
        }
        collected.extend(page.works);
        if page.next_cursor.is_none() {
            complete = page.complete;
            break;
        }
        let next = page.next_cursor.unwrap();
        if connector == Connector::EuropePmc
            && cursor.as_deref() == Some(next.as_str())
            && total.is_some_and(|t| (collected.len() as u64) >= t)
        {
            complete = true;
            break;
        }
        if seen_cursors.contains(&next) {
            return Err("repeated cursor");
        }
        cursor = Some(next);
    }

    Ok(PaginatedResult {
        connector,
        works: merge_publications(collected),
        pages,
        total,
        complete,
        cancelled: was_cancelled,
    })
}

pub fn build_request(
    connector: Connector,
    query: &str,
    cursor: Option<&str>,
    email: Option<&str>,
) -> Result<WebUrl> {
    let q = query.trim();
    if q.is_empty() {
        return Err("invalid query");
    }
    let url = match connector {
        Connector::OpenAlex => {
            if let Ok(doi) = normalize_doi(q) {
                WebUrl::parse(&format!("https://api.openalex.org/works/https://doi.org/{doi}"))
                    .map_err(|_| "url")?
            } else {
                let mut u = WebUrl::parse("https://api.openalex.org/works").map_err(|_| "url")?;
                {
                    let mut qp = u.query_pairs_mut();
                    qp.append_pair("search", q)
                        .append_pair("per-page", "25")
                        .append_pair("cursor", cursor.unwrap_or("*"));
                    if let Some(m) = email.filter(|e| !e.trim().is_empty()) {
                        qp.append_pair("mailto", m.trim());
                    }
                }
                u
            }
        }
        Connector::Crossref => {
            if let Ok(doi) = normalize_doi(q) {
                let mut u = WebUrl::parse(&format!("https://api.crossref.org/works/{doi}"))
                    .map_err(|_| "url")?;
                if let Some(m) = email.filter(|e| !e.trim().is_empty()) {
                    u.query_pairs_mut().append_pair("mailto", m.trim());
                }
                u
            } else {
                let mut u = WebUrl::parse("https://api.crossref.org/works").map_err(|_| "url")?;
                {
                    let mut qp = u.query_pairs_mut();
                    qp.append_pair("query", q)
                        .append_pair("rows", "25")
                        .append_pair("cursor", cursor.unwrap_or("*"));
                    if let Some(m) = email.filter(|e| !e.trim().is_empty()) {
                        qp.append_pair("mailto", m.trim());
                    }
                }
                u
            }
        }
        Connector::SemanticScholar => {
            let offset = cursor.unwrap_or("0");
            if offset.parse::<u64>().is_err() {
                return Err("invalid cursor");
            }
            let mut u = WebUrl::parse("https://api.semanticscholar.org/graph/v1/paper/search")
                .map_err(|_| "url")?;
            u.query_pairs_mut()
                .append_pair("query", q)
                .append_pair("limit", "25")
                .append_pair("offset", offset)
                .append_pair(
                    "fields",
                    "paperId,externalIds,title,authors,year,venue,isOpenAccess,openAccessPdf,references,citations,publicationTypes",
                );
            u
        }
        Connector::Arxiv => {
            let start = cursor.unwrap_or("0");
            if start.parse::<u64>().is_err() {
                return Err("invalid cursor");
            }
            let mut u = WebUrl::parse("https://export.arxiv.org/api/query").map_err(|_| "url")?;
            u.query_pairs_mut()
                .append_pair("search_query", &format!("all:{q}"))
                .append_pair("start", start)
                .append_pair("max_results", "25");
            u
        }
        Connector::PubMed => {
            let retstart = cursor.unwrap_or("0");
            if retstart.parse::<u64>().is_err() {
                return Err("invalid cursor");
            }
            let mut u = WebUrl::parse(
                "https://eutils.ncbi.nlm.nih.gov/entrez/eutils/esearch.fcgi",
            )
            .map_err(|_| "url")?;
            {
                let mut qp = u.query_pairs_mut();
                qp.append_pair("db", "pubmed")
                    .append_pair("term", q)
                    .append_pair("retmode", "json")
                    .append_pair("retmax", "25")
                    .append_pair("retstart", retstart);
                if let Some(m) = email.filter(|e| !e.trim().is_empty()) {
                    qp.append_pair("email", m.trim());
                }
            }
            u
        }
        Connector::EuropePmc => {
            let mut u = WebUrl::parse(
                "https://www.ebi.ac.uk/europepmc/webservices/rest/search",
            )
            .map_err(|_| "url")?;
            u.query_pairs_mut()
                .append_pair("query", q)
                .append_pair("format", "json")
                .append_pair("pageSize", "25")
                .append_pair("cursorMark", cursor.unwrap_or("*"));
            u
        }
        Connector::Unpaywall => {
            let m = email
                .map(str::trim)
                .filter(|e| !e.is_empty() && e.contains('@'))
                .ok_or("email required")?;
            let doi = normalize_doi(q)?;
            let mut u =
                WebUrl::parse(&format!("https://api.unpaywall.org/v2/{doi}")).map_err(|_| "url")?;
            u.query_pairs_mut().append_pair("email", m);
            u
        }
        Connector::DataCite => {
            let mut u = WebUrl::parse("https://api.datacite.org/dois").map_err(|_| "url")?;
            u.query_pairs_mut()
                .append_pair("query", q)
                .append_pair("page[size]", "25")
                .append_pair("page[cursor]", cursor.unwrap_or("1"));
            u
        }
        Connector::Zenodo => {
            let page = cursor.unwrap_or("1");
            if page.parse::<u64>().ok().is_none_or(|p| p == 0) {
                return Err("invalid cursor");
            }
            let mut u = WebUrl::parse("https://zenodo.org/api/records").map_err(|_| "url")?;
            u.query_pairs_mut()
                .append_pair("q", q)
                .append_pair("size", "25")
                .append_pair("page", page);
            u
        }
    };
    Ok(url)
}

fn check_http_status(code: u16) -> Result<()> {
    match code {
        200 => Ok(()),
        401 | 403 => Err("auth"),
        404 => Err("not found"),
        429 => Err("quota"),
        400..=599 => Err("http error"),
        _ => Err("unexpected status"),
    }
}

fn extract_year(s: &str) -> Option<i32> {
    s.get(0..4)?.parse().ok()
}

fn classify_update_type(t: &str) -> Option<UpdateKind> {
    let lower = t.to_ascii_lowercase();
    if lower.contains("retract") {
        Some(UpdateKind::Retraction)
    } else if lower.contains("withdraw") || lower == "removal" {
        Some(UpdateKind::Withdrawal)
    } else if lower.contains("expression") || lower.contains("concern") {
        Some(UpdateKind::ExpressionOfConcern)
    } else if lower.contains("correct") || lower.contains("erratum") || lower.contains("corrigend")
    {
        Some(UpdateKind::Correction)
    } else {
        None
    }
}

pub fn parse_response(
    connector: Connector,
    code: u16,
    body: &[u8],
    current_cursor: Option<&str>,
) -> Result<Page> {
    check_http_status(code)?;
    match connector {
        Connector::OpenAlex => parse_openalex(body),
        Connector::Crossref => parse_crossref(body),
        Connector::SemanticScholar => parse_semantic_scholar(body),
        Connector::Arxiv => parse_arxiv(body, current_cursor),
        Connector::PubMed => parse_pubmed(body, current_cursor),
        Connector::EuropePmc => parse_europe_pmc(body, current_cursor),
        Connector::Unpaywall => parse_unpaywall(body),
        Connector::DataCite => parse_datacite(body),
        Connector::Zenodo => parse_zenodo(body, current_cursor),
    }
}

fn parse_openalex(body: &[u8]) -> Result<Page> {
    let v: Value = serde_json::from_slice(body).map_err(|_| "invalid json")?;
    let (rows, next_cursor, total) = if let Some(arr) = v["results"].as_array() {
        let meta = &v["meta"];
        (
            arr.as_slice(),
            meta["next_cursor"].as_str().filter(|s| !s.is_empty()).map(str::to_string),
            meta["count"].as_u64(),
        )
    } else if v.get("id").is_some() {
        (std::slice::from_ref(&v), None, Some(1))
    } else {
        return Err("invalid response");
    };

    let mut works = Vec::new();
    for item in rows {
        let native_id = item["id"]
            .as_str()
            .ok_or("invalid response")?
            .rsplit('/')
            .next()
            .unwrap_or("")
            .to_string();
        if native_id.is_empty() {
            return Err("invalid response");
        }
        let doi = item["doi"].as_str().map(str::to_string);
        let title = item["title"]
            .as_str()
            .or_else(|| item["display_name"].as_str())
            .unwrap_or("")
            .to_string();
        let mut pub_rec = Publication::new(Connector::OpenAlex, native_id.clone(), doi, title);
        pub_rec.year = item["publication_year"].as_i64().map(|y| y as i32);
        pub_rec.citations = item["cited_by_count"].as_u64();
        for key in ["pmid", "pmcid"] {
            if let Some(n) = item["ids"][key].as_str().and_then(|v| v.trim_end_matches('/').rsplit('/').next()) {
                pub_rec.origin_ids.insert(key.into(), n.trim_start_matches("PMC").into());
            }
        }
        pub_rec.venue = item["primary_location"]["source"]["display_name"]
            .as_str()
            .map(str::to_string);
        if let Some(auths) = item["authorships"].as_array() {
            for a in auths {
                if let Some(name) = a["author"]["display_name"].as_str() {
                    pub_rec.authors.push(name.into());
                }
            }
        }
        if let Some(refs) = item["referenced_works"].as_array() {
            for r in refs.iter().filter_map(|x| x.as_str()) {
                pub_rec.references.insert(canonical_ref(r));
            }
        }
        if let Some(citers) = item["cited_by_works"].as_array() {
            for c in citers.iter().filter_map(|x| x.as_str()) {
                pub_rec.cited_by.insert(canonical_ref(c));
            }
        }
        if item["is_retracted"] == true {
            pub_rec.record_update(UpdateRecord {
                kind: UpdateKind::Retraction,
                notice_doi: None,
                notice_id: Some(native_id.clone()),
                note: "OpenAlex merkitsi julkaisun takaisinvedetyksi".into(),
                date: None,
                source: Connector::OpenAlex,
            });
        }
        // NOTE: is_retracted == false does NOT guarantee absence of retractions -> stays Unknown.
        let oa = &item["open_access"];
        if oa["is_oa"] == true {
            pub_rec.open_access = OpenAccess::Open {
                oa_status: oa["oa_status"].as_str().unwrap_or("open").into(),
                url: oa["oa_url"].as_str().and_then(safe_https_url),
                license: item["primary_location"]["license"]
                    .as_str()
                    .map(str::to_string),
                host_type: None,
            };
        } else if oa["is_oa"] == false {
            pub_rec.open_access = OpenAccess::Closed;
        }
        pub_rec.add_version(PublicationVersion {
            version_label: "openalex".into(),
            identifier: native_id,
            doi: pub_rec.doi.clone(),
            url: item["primary_location"]["landing_page_url"]
                .as_str()
                .and_then(safe_https_url),
            published_date: item["publication_date"].as_str().map(str::to_string),
            source: Connector::OpenAlex,
        });
        works.push(pub_rec);
    }

    let raw_count = rows.len();
    let complete = next_cursor.is_none();
    Ok(Page {
        connector: Connector::OpenAlex,
        works,
        next_cursor,
        total,
        complete,
        raw_count,
    })
}

fn parse_crossref(body: &[u8]) -> Result<Page> {
    let v: Value = serde_json::from_slice(body).map_err(|_| "invalid json")?;
    let msg = v.get("message").ok_or("invalid response")?;
    let (rows, next_cursor, total) = if let Some(arr) = msg["items"].as_array() {
        (
            arr.as_slice(),
            msg["next-cursor"]
                .as_str()
                .filter(|s| !s.is_empty())
                .map(str::to_string),
            msg["total-results"].as_u64(),
        )
    } else if msg.get("DOI").is_some() {
        (std::slice::from_ref(msg), None, Some(1))
    } else {
        return Err("invalid response");
    };

    let mut works = Vec::new();
    for item in rows {
        let raw_doi = item["DOI"].as_str().ok_or("invalid response")?;
        let norm_doi = normalize_doi(raw_doi)?;
        let title = item["title"]
            .as_array()
            .and_then(|a| a.first())
            .and_then(|t| t.as_str())
            .unwrap_or("")
            .to_string();
        let mut pub_rec = Publication::new(
            Connector::Crossref,
            norm_doi.clone(),
            Some(norm_doi.clone()),
            title,
        );
        pub_rec.year = item["published"]["date-parts"][0][0]
            .as_i64()
            .or_else(|| item["issued"]["date-parts"][0][0].as_i64())
            .map(|y| y as i32);
        pub_rec.venue = item["container-title"]
            .as_array()
            .and_then(|a| a.first())
            .and_then(|s| s.as_str())
            .map(str::to_string);
        if let Some(auths) = item["author"].as_array() {
            for a in auths {
                let full = match (a["given"].as_str(), a["family"].as_str()) {
                    (Some(g), Some(f)) => format!("{g} {f}"),
                    (None, Some(f)) => f.to_string(),
                    (Some(g), None) => g.to_string(),
                    _ => continue,
                };
                pub_rec.authors.push(full);
            }
        }
        if let Some(refs) = item["reference"].as_array() {
            for r in refs {
                if let Some(rd) = r["DOI"].as_str() {
                    if let Ok(nd) = normalize_doi(rd) {
                        pub_rec.references.insert(format!("doi:{nd}"));
                    }
                }
            }
        }
        // Check Crossref / Retraction Watch update-to, updated-by, and relation fields.
        for field in ["update-to", "updated-by"] {
            if let Some(updates) = item[field].as_array() {
                for u in updates {
                    let typ = u["type"].as_str().or_else(|| u["label"].as_str()).unwrap_or("");
                    if let Some(kind) = classify_update_type(typ) {
                        let notice_doi = u["DOI"].as_str().and_then(|d| normalize_doi(d).ok());
                        let note = u["label"]
                            .as_str()
                            .or_else(|| u["type"].as_str())
                            .unwrap_or("Crossref päivitysilmoitus")
                            .to_string();
                        let date = u["updated"]["date-time"].as_str().map(str::to_string);
                        pub_rec.record_update(UpdateRecord {
                            kind,
                            notice_doi,
                            notice_id: u["source"].as_str().map(str::to_string),
                            note,
                            date,
                            source: Connector::Crossref,
                        });
                    }
                }
            }
        }
        if let Some(rel) = item["relation"].as_object() {
            for (rel_key, val) in rel {
                if let Some(kind) = classify_update_type(rel_key) {
                    if let Some(arr) = val.as_array() {
                        for entry in arr {
                            let notice_doi = entry["id"]
                                .as_str()
                                .and_then(|d| normalize_doi(d).ok());
                            pub_rec.record_update(UpdateRecord {
                                kind: kind.clone(),
                                notice_doi,
                                notice_id: entry["id"].as_str().map(str::to_string),
                                note: format!("Crossref relation: {rel_key}"),
                                date: None,
                                source: Connector::Crossref,
                            });
                        }
                    }
                }
            }
        }
        if let Some(lic) = item["license"]
            .as_array()
            .and_then(|a| a.first())
            .and_then(|l| l["URL"].as_str())
        {
            pub_rec.open_access = OpenAccess::Open {
                oa_status: "licensed".into(),
                url: safe_https_url(lic),
                license: Some(lic.into()),
                host_type: Some("publisher".into()),
            };
        }
        pub_rec.add_version(PublicationVersion {
            version_label: item["type"].as_str().unwrap_or("crossref").into(),
            identifier: norm_doi.clone(),
            doi: Some(norm_doi.clone()),
            url: Some(format!("https://doi.org/{norm_doi}")),
            published_date: item["published"]["date-time"].as_str().map(str::to_string),
            source: Connector::Crossref,
        });
        works.push(pub_rec);
    }

    let raw_count = rows.len();
    let complete = next_cursor.is_none();
    Ok(Page {
        connector: Connector::Crossref,
        works,
        next_cursor,
        total,
        complete,
        raw_count,
    })
}

fn parse_semantic_scholar(body: &[u8]) -> Result<Page> {
    let v: Value = serde_json::from_slice(body).map_err(|_| "invalid json")?;
    let rows = v["data"].as_array().ok_or("invalid response")?;
    let total = v["total"].as_u64();
    let next_cursor = v.get("next").and_then(|n| {
        n.as_u64()
            .map(|u| u.to_string())
            .or_else(|| n.as_str().filter(|s| !s.is_empty()).map(str::to_string))
    });

    let mut works = Vec::new();
    for item in rows {
        let paper_id = item["paperId"].as_str().ok_or("invalid response")?;
        let doi = item["externalIds"]["DOI"].as_str().map(str::to_string);
        let title = item["title"].as_str().unwrap_or("").to_string();
        let mut pub_rec = Publication::new(
            Connector::SemanticScholar,
            paper_id.to_string(),
            doi,
            title,
        );
        pub_rec.year = item["year"].as_i64().map(|y| y as i32);
        pub_rec.venue = item["venue"].as_str().filter(|s| !s.is_empty()).map(str::to_string);
        if let Some(auths) = item["authors"].as_array() {
            for a in auths {
                if let Some(name) = a["name"].as_str() {
                    pub_rec.authors.push(name.into());
                }
            }
        }
        if let Some(refs) = item["references"].as_array() {
            for r in refs {
                if let Some(d) = r["externalIds"]["DOI"].as_str() {
                    pub_rec.references.insert(canonical_ref(d));
                } else if let Some(pid) = r["paperId"].as_str() {
                    pub_rec
                        .references
                        .insert(format!("semantic_scholar:{pid}"));
                }
            }
        }
        if let Some(cits) = item["citations"].as_array() {
            for c in cits {
                if let Some(d) = c["externalIds"]["DOI"].as_str() {
                    pub_rec.cited_by.insert(canonical_ref(d));
                } else if let Some(pid) = c["paperId"].as_str() {
                    pub_rec
                        .cited_by
                        .insert(format!("semantic_scholar:{pid}"));
                }
            }
        }
        if let Some(pts) = item["publicationTypes"].as_array() {
            for pt in pts.iter().filter_map(|x| x.as_str()) {
                if let Some(kind) = classify_update_type(pt) {
                    pub_rec.record_update(UpdateRecord {
                        kind,
                        notice_doi: None,
                        notice_id: Some(paper_id.into()),
                        note: format!("Semantic Scholar publicationType: {pt}"),
                        date: None,
                        source: Connector::SemanticScholar,
                    });
                }
            }
        }
        if item["isOpenAccess"] == true {
            pub_rec.open_access = OpenAccess::Open {
                oa_status: "open".into(),
                url: item["openAccessPdf"]["url"]
                    .as_str()
                    .and_then(safe_https_url),
                license: None,
                host_type: None,
            };
        } else if item["isOpenAccess"] == false {
            pub_rec.open_access = OpenAccess::Closed;
        }
        pub_rec.add_version(PublicationVersion {
            version_label: "semantic_scholar".into(),
            identifier: paper_id.into(),
            doi: pub_rec.doi.clone(),
            url: item["openAccessPdf"]["url"]
                .as_str()
                .and_then(safe_https_url),
            published_date: None,
            source: Connector::SemanticScholar,
        });
        works.push(pub_rec);
    }

    let raw_count = rows.len();
    let complete = next_cursor.is_none();
    Ok(Page {
        connector: Connector::SemanticScholar,
        works,
        next_cursor,
        total,
        complete,
        raw_count,
    })
}

fn parse_arxiv(body: &[u8], current_cursor: Option<&str>) -> Result<Page> {
    let text = std::str::from_utf8(body).map_err(|_| "encoding")?;
    let doc = Document::parse(text).map_err(|_| "invalid xml")?;
    let root = doc.root_element();
    if root.tag_name().name() != "feed" {
        return Err("invalid response");
    }

    let total: Option<u64> = root
        .children()
        .find(|n| n.is_element() && n.tag_name().name() == "totalResults")
        .and_then(|n| n.text())
        .and_then(|t| t.trim().parse().ok());
    let start: u64 = root
        .children()
        .find(|n| n.is_element() && n.tag_name().name() == "startIndex")
        .and_then(|n| n.text())
        .and_then(|t| t.trim().parse().ok())
        .or_else(|| current_cursor.and_then(|c| c.parse().ok()))
        .unwrap_or(0);

    let mut works = Vec::new();
    for entry in root
        .children()
        .filter(|n| n.is_element() && n.tag_name().name() == "entry")
    {
        let raw_id = entry
            .children()
            .find(|n| n.is_element() && n.tag_name().name() == "id")
            .and_then(|n| n.text())
            .map(str::trim)
            .ok_or("invalid response")?;
        let short_id = raw_id.rsplit('/').next().unwrap_or(raw_id);
        let (base_id, version_label) = match short_id.rsplit_once('v') {
            Some((b, v)) if !v.is_empty() && v.bytes().all(|ch| ch.is_ascii_digit()) => {
                (b.to_string(), format!("v{v}"))
            }
            _ => (short_id.to_string(), "v1".to_string()),
        };
        let title = entry
            .children()
            .find(|n| n.is_element() && n.tag_name().name() == "title")
            .and_then(|n| n.text())
            .unwrap_or("")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let doi = entry
            .children()
            .find(|n| n.is_element() && n.tag_name().name() == "doi")
            .and_then(|n| n.text())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let published = entry
            .children()
            .find(|n| n.is_element() && n.tag_name().name() == "published")
            .and_then(|n| n.text())
            .map(|s| s.trim().to_string());
        let pdf_url = entry
            .children()
            .filter(|n| n.is_element() && n.tag_name().name() == "link")
            .find(|n| n.attribute("title") == Some("pdf"))
            .and_then(|n| n.attribute("href"))
            .and_then(|h| {
                let https = h.replace("http://arxiv.org/", "https://arxiv.org/");
                safe_https_url(&https)
            });

        let mut pub_rec = Publication::new(Connector::Arxiv, base_id, doi, title);
        pub_rec.year = published.as_deref().and_then(extract_year);
        for author in entry
            .children()
            .filter(|n| n.is_element() && n.tag_name().name() == "author")
        {
            if let Some(name) = author
                .children()
                .find(|n| n.is_element() && n.tag_name().name() == "name")
                .and_then(|n| n.text())
            {
                pub_rec.authors.push(name.trim().into());
            }
        }
        pub_rec.open_access = OpenAccess::Open {
            oa_status: "green".into(),
            url: pdf_url.clone(),
            license: None,
            host_type: Some("repository".into()),
        };
        pub_rec.add_version(PublicationVersion {
            version_label,
            identifier: short_id.into(),
            doi: pub_rec.doi.clone(),
            url: pdf_url,
            published_date: published,
            source: Connector::Arxiv,
        });
        works.push(pub_rec);
    }

    let raw_count = works.len();
    let next_start = start + raw_count as u64;
    let (next_cursor, complete) = match total {
        Some(t) if next_start < t && raw_count > 0 => (Some(next_start.to_string()), false),
        Some(t) if next_start >= t => (None, true),
        Some(_) => (None, false),
        None => (None, true),
    };

    Ok(Page {
        connector: Connector::Arxiv,
        works,
        next_cursor,
        total,
        complete,
        raw_count,
    })
}

fn parse_pubmed(body: &[u8], current_cursor: Option<&str>) -> Result<Page> {
    let trimmed = std::str::from_utf8(body).map_err(|_| "encoding")?.trim();
    if trimmed.starts_with('<') {
        return parse_pubmed_xml(trimmed);
    }
    let v: Value = serde_json::from_slice(body).map_err(|_| "invalid json")?;
    let res = v.get("esearchresult").ok_or("invalid response")?;
    if res.get("ERROR").is_some() {
        return Err("http error");
    }
    let total: Option<u64> = res["count"].as_str().and_then(|s| s.parse().ok());
    let retstart: u64 = res["retstart"]
        .as_str()
        .and_then(|s| s.parse().ok())
        .or_else(|| current_cursor.and_then(|c| c.parse().ok()))
        .unwrap_or(0);
    let ids = res["idlist"].as_array().ok_or("invalid response")?;
    let mut works = Vec::new();
    for id in ids {
        let pmid = id.as_str().ok_or("invalid response")?.to_string();
        let mut pub_rec = Publication::new(
            Connector::PubMed,
            pmid.clone(),
            None,
            format!("PMID {pmid}"),
        );
        pub_rec.add_version(PublicationVersion {
            version_label: "pubmed".into(),
            identifier: pmid.clone(),
            doi: None,
            url: Some(format!("https://pubmed.ncbi.nlm.nih.gov/{pmid}/")),
            published_date: None,
            source: Connector::PubMed,
        });
        works.push(pub_rec);
    }
    let raw_count = works.len();
    let next_start = retstart + raw_count as u64;
    let (next_cursor, complete) = match total {
        Some(t) if next_start < t && raw_count > 0 => (Some(next_start.to_string()), false),
        Some(t) if next_start >= t => (None, true),
        Some(_) => (None, false),
        None => (None, true),
    };
    Ok(Page {
        connector: Connector::PubMed,
        works,
        next_cursor,
        total,
        complete,
        raw_count,
    })
}

/// Parse PubMed efetch XML extracting DOIs, retraction/correction publication types, and notices.
pub fn parse_pubmed_xml(xml: &str) -> Result<Page> {
    let doc = Document::parse(xml).map_err(|_| "invalid xml")?;
    let root = doc.root_element();
    if root.tag_name().name() != "PubmedArticleSet" {
        return Err("invalid response");
    }
    let mut works = Vec::new();
    for article in root
        .children()
        .filter(|n| n.is_element() && n.tag_name().name() == "PubmedArticle")
    {
        let pmid = article
            .descendants()
            .find(|n| n.is_element() && n.tag_name().name() == "PMID")
            .and_then(|n| n.text())
            .map(|s| s.trim().to_string())
            .ok_or("invalid response")?;
        let title = article
            .descendants()
            .find(|n| n.is_element() && n.tag_name().name() == "ArticleTitle")
            .and_then(|n| n.text())
            .unwrap_or("")
            .trim()
            .to_string();
        let doi = article
            .descendants()
            .find(|n| {
                n.is_element()
                    && n.tag_name().name() == "ArticleId"
                    && n.attribute("IdType") == Some("doi")
            })
            .and_then(|n| n.text())
            .map(|s| s.trim().to_string());
        let year = article
            .descendants()
            .find(|n| n.is_element() && n.tag_name().name() == "PubDate")
            .and_then(|pd| {
                pd.children()
                    .find(|c| c.is_element() && c.tag_name().name() == "Year")
                    .and_then(|y| y.text())
                    .and_then(|s| s.trim().parse().ok())
            });
        let mut pub_rec = Publication::new(Connector::PubMed, pmid.clone(), doi, title);
        pub_rec.year = year;
        for pt in article
            .descendants()
            .filter(|n| n.is_element() && n.tag_name().name() == "PublicationType")
            .filter_map(|n| n.text())
        {
            if let Some(kind) = classify_update_type(pt) {
                pub_rec.record_update(UpdateRecord {
                    kind,
                    notice_doi: None,
                    notice_id: Some(pmid.clone()),
                    note: format!("PubMed PublicationType: {}", pt.trim()),
                    date: None,
                    source: Connector::PubMed,
                });
            }
        }
        for cc in article
            .descendants()
            .filter(|n| n.is_element() && n.tag_name().name() == "CommentsCorrections")
        {
            let ref_type = cc.attribute("RefType").unwrap_or("");
            if let Some(kind) = classify_update_type(ref_type) {
                let notice_id = cc
                    .children()
                    .find(|c| c.is_element() && c.tag_name().name() == "PMID")
                    .and_then(|c| c.text())
                    .map(|s| s.trim().to_string());
                let note = cc
                    .children()
                    .find(|c| c.is_element() && c.tag_name().name() == "RefSource")
                    .and_then(|c| c.text())
                    .unwrap_or(ref_type)
                    .trim()
                    .to_string();
                pub_rec.record_update(UpdateRecord {
                    kind,
                    notice_doi: None,
                    notice_id,
                    note,
                    date: None,
                    source: Connector::PubMed,
                });
            }
        }
        pub_rec.add_version(PublicationVersion {
            version_label: "pubmed".into(),
            identifier: pmid.clone(),
            doi: pub_rec.doi.clone(),
            url: Some(format!("https://pubmed.ncbi.nlm.nih.gov/{pmid}/")),
            published_date: year.map(|y| y.to_string()),
            source: Connector::PubMed,
        });
        works.push(pub_rec);
    }
    let raw_count = works.len();
    Ok(Page {
        connector: Connector::PubMed,
        works,
        next_cursor: None,
        total: Some(raw_count as u64),
        complete: true,
        raw_count,
    })
}

fn parse_europe_pmc(body: &[u8], current_cursor: Option<&str>) -> Result<Page> {
    let v: Value = serde_json::from_slice(body).map_err(|_| "invalid json")?;
    let rows = v["resultList"]["result"]
        .as_array()
        .ok_or("invalid response")?;
    let total = v["hitCount"].as_u64();
    let cur = current_cursor.unwrap_or("*");
    let next_raw = v["nextCursorMark"].as_str().filter(|s| !s.is_empty());

    let mut works = Vec::new();
    for item in rows {
        let native_id = item["id"].as_str().ok_or("invalid response")?;
        let doi = item["doi"].as_str().map(str::to_string);
        let title = item["title"].as_str().unwrap_or("").to_string();
        let mut pub_rec =
            Publication::new(Connector::EuropePmc, native_id.to_string(), doi, title);
        pub_rec.year = item["pubYear"].as_str().and_then(|s| s.parse().ok());
        pub_rec.citations = item["citedByCount"].as_u64();
        for key in ["pmid", "pmcid"] {
            if let Some(n) = item[key].as_str() {
                pub_rec.origin_ids.insert(key.into(), n.trim_start_matches("PMC").into());
            }
        }
        pub_rec.venue = item["journalTitle"].as_str().map(str::to_string);
        if let Some(auth_str) = item["authorString"].as_str() {
            pub_rec.authors = auth_str
                .split(',')
                .map(|s| s.trim().trim_end_matches('.').to_string())
                .filter(|s| !s.is_empty())
                .collect();
        }
        if let Some(pts) = item["pubTypeList"]["pubType"].as_array() {
            for pt in pts.iter().filter_map(|x| x.as_str()) {
                if let Some(kind) = classify_update_type(pt) {
                    pub_rec.record_update(UpdateRecord {
                        kind,
                        notice_doi: None,
                        notice_id: Some(native_id.into()),
                        note: format!("Europe PMC pubType: {pt}"),
                        date: None,
                        source: Connector::EuropePmc,
                    });
                }
            }
        }
        if item["isOpenAccess"] == "Y" {
            let url = item["fullTextUrlList"]["fullTextUrl"]
                .as_array()
                .and_then(|arr| arr.iter().find_map(|f| f["url"].as_str()))
                .and_then(safe_https_url);
            pub_rec.open_access = OpenAccess::Open {
                oa_status: "open".into(),
                url,
                license: None,
                host_type: Some("repository".into()),
            };
        } else if item["isOpenAccess"] == "N" {
            pub_rec.open_access = OpenAccess::Closed;
        }
        pub_rec.add_version(PublicationVersion {
            version_label: item["source"].as_str().unwrap_or("europe_pmc").into(),
            identifier: native_id.into(),
            doi: pub_rec.doi.clone(),
            url: None,
            published_date: item["firstPublicationDate"].as_str().map(str::to_string),
            source: Connector::EuropePmc,
        });
        works.push(pub_rec);
    }

    let raw_count = rows.len();
    let (next_cursor, complete) = match next_raw {
        None => (None, true),
        Some(next) if next == cur => {
            // Europe PMC echoes the same cursorMark on the final page when exhausted.
            if raw_count == 0 || total.is_some_and(|t| (raw_count as u64) >= t) {
                (None, true)
            } else {
                // Non-empty page still below total with identical cursor -> broken pagination.
                (Some(next.to_string()), false)
            }
        }
        Some(next) => (Some(next.to_string()), false),
    };
    Ok(Page {
        connector: Connector::EuropePmc,
        works,
        next_cursor,
        total,
        complete,
        raw_count,
    })
}

fn parse_unpaywall(body: &[u8]) -> Result<Page> {
    let v: Value = serde_json::from_slice(body).map_err(|_| "invalid json")?;
    let raw_doi = v["doi"].as_str().ok_or("invalid response")?;
    let norm_doi = normalize_doi(raw_doi)?;
    let title = v["title"].as_str().unwrap_or("").to_string();
    let mut pub_rec = Publication::new(
        Connector::Unpaywall,
        norm_doi.clone(),
        Some(norm_doi.clone()),
        title,
    );
    pub_rec.year = v["year"].as_i64().map(|y| y as i32);
    pub_rec.venue = v["journal_name"].as_str().map(str::to_string);
    if let Some(auths) = v["z_authors"].as_array() {
        for a in auths {
            if let Some(name) = match (a["given"].as_str(), a["family"].as_str()) {
                (Some(g), Some(f)) => Some(format!("{g} {f}")),
                (None, Some(f)) => Some(f.to_string()),
                _ => None,
            } {
                pub_rec.authors.push(name);
            }
        }
    }
    if v["is_oa"] == true {
        let best = &v["best_oa_location"];
        let url = best["url_for_pdf"]
            .as_str()
            .or_else(|| best["url"].as_str())
            .and_then(safe_https_url);
        pub_rec.open_access = OpenAccess::Open {
            oa_status: v["oa_status"].as_str().unwrap_or("open").into(),
            url: url.clone(),
            license: best["license"].as_str().map(str::to_string),
            host_type: best["host_type"].as_str().map(str::to_string),
        };
        pub_rec.add_version(PublicationVersion {
            version_label: best["version"].as_str().unwrap_or("oa").into(),
            identifier: norm_doi.clone(),
            doi: Some(norm_doi),
            url,
            published_date: v["published_date"].as_str().map(str::to_string),
            source: Connector::Unpaywall,
        });
    } else if v["is_oa"] == false {
        pub_rec.open_access = OpenAccess::Closed;
    }
    Ok(Page {
        connector: Connector::Unpaywall,
        works: vec![pub_rec],
        next_cursor: None,
        total: Some(1),
        complete: true,
        raw_count: 1,
    })
}

fn extract_query_param(next_url: &str, expected_host: &str, param: &str) -> Option<String> {
    let parsed = WebUrl::parse(next_url).ok()?;
    if parsed.scheme() != "https" || parsed.domain() != Some(expected_host) {
        return None;
    }
    parsed
        .query_pairs()
        .find(|(k, _)| k == param)
        .map(|(_, v)| v.into_owned())
        .filter(|s| !s.is_empty())
}

fn parse_datacite(body: &[u8]) -> Result<Page> {
    let v: Value = serde_json::from_slice(body).map_err(|_| "invalid json")?;
    let rows = v["data"].as_array().ok_or("invalid response")?;
    let total = v["meta"]["total"].as_u64();
    let next_cursor = v["links"]["next"]
        .as_str()
        .and_then(|u| extract_query_param(u, "api.datacite.org", "page[cursor]"));

    let mut works = Vec::new();
    for item in rows {
        let attrs = item.get("attributes").ok_or("invalid response")?;
        let raw_doi = attrs["doi"]
            .as_str()
            .or_else(|| item["id"].as_str())
            .ok_or("invalid response")?;
        let norm_doi = normalize_doi(raw_doi)?;
        let title = attrs["titles"]
            .as_array()
            .and_then(|a| a.first())
            .and_then(|t| t["title"].as_str())
            .unwrap_or("")
            .to_string();
        let mut pub_rec = Publication::new(
            Connector::DataCite,
            norm_doi.clone(),
            Some(norm_doi.clone()),
            title,
        );
        pub_rec.year = attrs["publicationYear"].as_i64().map(|y| y as i32);
        pub_rec.venue = attrs["publisher"].as_str().map(str::to_string);
        if let Some(creators) = attrs["creators"].as_array() {
            for c in creators {
                if let Some(name) = c["name"].as_str() {
                    pub_rec.authors.push(name.into());
                }
            }
        }
        if let Some(rels) = attrs["relatedIdentifiers"].as_array() {
            for r in rels {
                let rel_type = r["relationType"].as_str().unwrap_or("");
                let rid = r["relatedIdentifier"].as_str().unwrap_or("");
                if let Some(kind) = classify_update_type(rel_type) {
                    pub_rec.record_update(UpdateRecord {
                        kind,
                        notice_doi: normalize_doi(rid).ok(),
                        notice_id: Some(rid.into()),
                        note: format!("DataCite relationType: {rel_type}"),
                        date: None,
                        source: Connector::DataCite,
                    });
                } else if matches!(rel_type, "IsVersionOf" | "IsNewVersionOf") {
                    if let Ok(cd) = normalize_doi(rid) {
                        pub_rec.concept_doi = Some(cd);
                    }
                } else if matches!(rel_type, "Cites" | "References") && !rid.is_empty() {
                    pub_rec.references.insert(canonical_ref(rid));
                } else if matches!(rel_type, "IsCitedBy" | "IsReferencedBy") && !rid.is_empty() {
                    pub_rec.cited_by.insert(canonical_ref(rid));
                }
            }
        }
        if let Some(rights) = attrs["rightsList"]
            .as_array()
            .and_then(|a| a.first())
            .and_then(|r| r["rightsIdentifier"].as_str().or_else(|| r["rights"].as_str()))
        {
            pub_rec.open_access = OpenAccess::Open {
                oa_status: "open".into(),
                url: attrs["url"].as_str().and_then(safe_https_url),
                license: Some(rights.into()),
                host_type: Some("repository".into()),
            };
        }
        pub_rec.add_version(PublicationVersion {
            version_label: attrs["version"].as_str().unwrap_or("datacite").into(),
            identifier: norm_doi.clone(),
            doi: Some(norm_doi),
            url: attrs["url"].as_str().and_then(safe_https_url),
            published_date: attrs["published"].as_str().map(str::to_string),
            source: Connector::DataCite,
        });
        works.push(pub_rec);
    }

    let raw_count = rows.len();
    let complete = next_cursor.is_none();
    Ok(Page {
        connector: Connector::DataCite,
        works,
        next_cursor,
        total,
        complete,
        raw_count,
    })
}

fn parse_zenodo(body: &[u8], _current_cursor: Option<&str>) -> Result<Page> {
    let v: Value = serde_json::from_slice(body).map_err(|_| "invalid json")?;
    let hits = v.get("hits").ok_or("invalid response")?;
    let rows = hits["hits"].as_array().ok_or("invalid response")?;
    let total = hits["total"].as_u64();
    let next_cursor = v["links"]["next"]
        .as_str()
        .and_then(|u| extract_query_param(u, "zenodo.org", "page"));

    let mut works = Vec::new();
    for item in rows {
        let native_id = item["id"]
            .as_u64()
            .map(|n| n.to_string())
            .or_else(|| item["id"].as_str().map(str::to_string))
            .ok_or("invalid response")?;
        let meta = item.get("metadata").ok_or("invalid response")?;
        let doi = item["doi"].as_str().map(str::to_string);
        let concept_doi = item["conceptdoi"]
            .as_str()
            .and_then(|d| normalize_doi(d).ok());
        let title = meta["title"].as_str().unwrap_or("").to_string();
        let mut pub_rec = Publication::new(Connector::Zenodo, native_id.clone(), doi, title);
        pub_rec.concept_doi = concept_doi;
        pub_rec.year = meta["publication_date"].as_str().and_then(extract_year);
        if let Some(creators) = meta["creators"].as_array() {
            for c in creators {
                if let Some(name) = c["name"].as_str() {
                    pub_rec.authors.push(name.into());
                }
            }
        }
        match meta["access_right"].as_str() {
            Some("open") => {
                let file_url = item["files"]
                    .as_array()
                    .and_then(|a| a.first())
                    .and_then(|f| f["links"]["self"].as_str())
                    .and_then(safe_https_url);
                pub_rec.open_access = OpenAccess::Open {
                    oa_status: "open".into(),
                    url: file_url,
                    license: meta["license"]["id"].as_str().map(str::to_string),
                    host_type: Some("repository".into()),
                };
            }
            Some("closed" | "restricted" | "embargoed") => {
                pub_rec.open_access = OpenAccess::Closed;
            }
            _ => {}
        }
        pub_rec.add_version(PublicationVersion {
            version_label: meta["version"]
                .as_str()
                .map(str::to_string)
                .unwrap_or_else(|| format!("zenodo-{native_id}")),
            identifier: native_id,
            doi: pub_rec.doi.clone(),
            url: item["links"]["html"].as_str().and_then(safe_https_url),
            published_date: meta["publication_date"].as_str().map(str::to_string),
            source: Connector::Zenodo,
        });
        works.push(pub_rec);
    }

    let raw_count = rows.len();
    let complete = next_cursor.is_none();
    Ok(Page {
        connector: Connector::Zenodo,
        works,
        next_cursor,
        total,
        complete,
        raw_count,
    })
}

/// Execute a live single-page connector request under host SSRF/offline policy.
pub fn fetch_page(
    connector: Connector,
    query: &str,
    cursor: Option<&str>,
    email: Option<&str>,
    cancelled: &AtomicBool,
) -> Result<Page> {
    let url = build_request(connector, query, cursor, email)?;
    let (_, _, bytes) = hexel_policy::fetch(url, cancelled)?;
    parse_response(connector, 200, &bytes, cursor)
}

/// The literature search of a study run is aimed at the title and the abstract. A search of the full text would bring
/// plenty of publications in which the topic is only mentioned.
pub const LITERATURE: [Connector; 2] = [Connector::OpenAlex, Connector::EuropePmc];
/// arXiv's articles are searched for in DataCite, where all of them have a DOI. arXiv's own search interface refused
/// on 24.12.2026 even single requests that followed the rules (429), so nothing can be built on it.
pub const ARXIV: Connector = Connector::DataCite;
/// The publications taken from one search into the reading queue per service, however at least for the amount of two.
const LITERATURE_HITS: usize = 4;
/// The services require every search word. If a long search brings nothing, it is repeated with this many first words.
const LITERATURE_CORE: usize = 3;
/// Only the search words: a punctuation mark or operator must not change the service's query.
pub(crate) fn plain_words(query: &str) -> Vec<String> {
    query
        .split(|c: char| !c.is_alphanumeric() && c != '-')
        .map(|w| w.trim_matches('-').to_lowercase())
        .filter(|w| w.chars().count() > 1 && !matches!(w.as_str(), "and" | "or" | "not" | "the" | "of" | "in" | "for" | "on"))
        .take(8)
        .collect()
}
/// The order in which the service returns the hits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Order {
    /// The service's own order. In Europe PMC it brings first the newest publications that match the topic.
    Own,
    /// The most cited first, so that the key works of the field are included.
    Cited,
}
/// Europe PMC's own order brings the newest publications first, so the most cited are also fetched from it.
/// In the quality comparison of 25.12.2026 the own order alone left the key works of the field unread in all four runs.
pub fn orders(connector: Connector) -> &'static [Order] {
    if connector == Connector::EuropePmc {
        &[Order::Cited, Order::Own]
    } else {
        &[Order::Own]
    }
}
pub fn literature_request(connector: Connector, query: &str, order: Order) -> Result<WebUrl> {
    let words = plain_words(query);
    if words.is_empty() {
        return Err("invalid query");
    }
    if !orders(connector).contains(&order) {
        return Err("unsupported");
    }
    match connector {
        Connector::OpenAlex => {
            let mut u = WebUrl::parse("https://api.openalex.org/works").map_err(|_| "url")?;
            u.query_pairs_mut()
                .append_pair(
                    "filter",
                    &format!("title_and_abstract.search:{},type:article|review|preprint,is_retracted:false", words.join(" ")),
                )
                .append_pair("per-page", "10");
            Ok(u)
        }
        Connector::EuropePmc => {
            let mut u = WebUrl::parse("https://www.ebi.ac.uk/europepmc/webservices/rest/search").map_err(|_| "url")?;
            u.query_pairs_mut()
                .append_pair("query", &format!("TITLE_ABS:({}) AND SRC:MED", words.join(" AND ")))
                .append_pair("format", "json")
                .append_pair("pageSize", "10");
            if order == Order::Cited {
                u.query_pairs_mut().append_pair("sort", "CITED desc");
            }
            Ok(u)
        }
        ARXIV => {
            let both: Vec<_> = words.iter().map(|w| format!("(titles.title:{w} OR descriptions.description:{w})")).collect();
            let mut u = WebUrl::parse("https://api.datacite.org/dois").map_err(|_| "url")?;
            u.query_pairs_mut()
                .append_pair("query", &both.join(" AND "))
                .append_pair("client-id", "arxiv.content")
                .append_pair("sort", "relevance")
                .append_pair("page[size]", "10")
                .append_pair("disable-facets", "true")
                .append_pair("fields[dois]", "doi,titles,publicationYear,publisher,url,relatedIdentifiers");
            Ok(u)
        }
        _ => Err("unsupported"),
    }
}
/// A service that refused a search referring to load may rest before the next request.
struct Rest(std::sync::Mutex<Vec<(Connector, std::time::Instant)>>);
impl Rest {
    fn resting(&self, c: Connector, now: std::time::Instant) -> bool {
        self.0.lock().map(|v| v.iter().any(|(k, until)| *k == c && now < *until)).unwrap_or(false)
    }
    fn hold(&self, c: Connector, now: std::time::Instant, wait: std::time::Duration) {
        if let Ok(mut v) = self.0.lock() {
            v.retain(|(k, _)| *k != c);
            v.push((c, now + wait));
        }
    }
}
static REST: Rest = Rest(std::sync::Mutex::new(Vec::new()));
/// OpenAlex limits searches without credentials when its search service is overloaded, and asked on 25.12.2026
/// to wait for about 40 seconds (HTTP 429, Retry-After). A pause of two minutes stays within the limits of the request.
/// An occasional 503 from Europe PMC does not stop the main search, so the pause concerns only OpenAlex.
const OPENALEX_REST: std::time::Duration = std::time::Duration::from_secs(120);
/// The identifier of an arXiv article without the version from the address of its page.
pub fn arxiv_id(url: &str) -> Option<String> {
    let url = WebUrl::parse(url).ok()?;
    if !matches!(url.domain(), Some("arxiv.org" | "www.arxiv.org")) {
        return None;
    }
    let id = ["/abs/", "/html/", "/pdf/"].iter().find_map(|p| url.path().strip_prefix(p))?;
    arxiv_name(id.trim_end_matches('/').trim_end_matches(".pdf"))
}
/// A valid identifier: `2401.00001` or the old `hep-th/9901001`. The version is left out so that the same article is read once.
fn arxiv_name(id: &str) -> Option<String> {
    let id = match id.rsplit_once('v') {
        Some((base, v)) if !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()) => base,
        _ => id,
    };
    let digits = |s: &str, n: std::ops::RangeInclusive<usize>| n.contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit());
    let new = id.split_once('.').is_some_and(|(a, b)| digits(a, 4..=4) && digits(b, 4..=5));
    let old = id.split_once('/').is_some_and(|(a, b)| digits(b, 7..=7) && !a.is_empty() && a.bytes().all(|b| b.is_ascii_alphabetic() || b"-.".contains(&b)));
    (new || old).then(|| id.to_string())
}
/// The full text of the article and the abstract page as a fallback. The HTML version is the most readable: a PDF may exceed the download limit.
pub fn arxiv_pages(id: &str) -> [String; 2] {
    [format!("https://arxiv.org/html/{id}"), format!("https://arxiv.org/abs/{id}")]
}
/// The month of the first version from an identifier of the new kind: `2309.17453` is from September 2023.
pub fn arxiv_month(url: &str) -> Option<String> {
    let id = arxiv_id(url)?;
    let (month, _) = id.split_once('.')?;
    let ok = !id.contains('/') && ("01"..="12").contains(&&month[2..]);
    ok.then(|| format!("20{}-{}", &month[..2], &month[2..]))
}
/// The pace that the site asks of programs. The turns are given out in advance, so parallel readers do not hurry.
pub struct Pace {
    gap: std::time::Duration,
    next: std::sync::Mutex<Option<std::time::Instant>>,
}
impl Pace {
    pub const fn new(gap: std::time::Duration) -> Self {
        Self { gap, next: std::sync::Mutex::new(None) }
    }
    /// Waits for its own turn. A stopped study ends the wait at once.
    pub fn turn(&self, cancelled: &AtomicBool) -> Result<()> {
        let at = {
            let mut next = self.next.lock().map_err(|_| "worker")?;
            let now = std::time::Instant::now();
            let at = next.map_or(now, |n| n.max(now));
            *next = Some(at + self.gap);
            at
        };
        loop {
            if cancelled.load(std::sync::atomic::Ordering::Acquire) {
                return Err("cancelled");
            }
            let left = at.saturating_duration_since(std::time::Instant::now());
            if left.is_zero() {
                return Ok(());
            }
            std::thread::sleep(left.min(std::time::Duration::from_millis(100)));
        }
    }
}
/// arXiv asks programs for an interval of 15 seconds for reading pages (arxiv.org/robots.txt, 24.12.2026).
pub fn site_turn(url: &WebUrl, cancelled: &AtomicBool) -> Result<()> {
    static ARXIV_PACE: Pace = Pace::new(std::time::Duration::from_secs(15));
    match url.domain() {
        Some(d) if d == "arxiv.org" || d.ends_with(".arxiv.org") => ARXIV_PACE.turn(cancelled),
        _ => Ok(()),
    }
}
/// The addresses from which the publication can be read, the best first: open full text, abstract, the publisher's page.
fn arxiv_doi(p: &Publication) -> Option<String> {
    arxiv_name(p.doi.as_deref()?.strip_prefix("10.48550/arxiv.")?)
}
fn reading_urls(p: &Publication) -> Vec<String> {
    let id = |key: &str| p.origin_ids.get(key).filter(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()));
    let link = match &p.open_access {
        OpenAccess::Open { url: Some(u), .. } => Some(u.as_str()),
        _ => None,
    };
    let arxiv = arxiv_doi(p).or_else(|| link.and_then(arxiv_id)).map(|id| arxiv_pages(&id));
    let [text, about] = arxiv.map_or([None, None], |v| v.map(Some));
    let open = match &p.open_access {
        // A Zenodo record page usually has only the description of the file, so PubMed's abstract is better.
        OpenAccess::Open { url: Some(u), .. } if id("pmid").is_none() || !u.contains("zenodo.org") => Some(u.clone()),
        _ => None,
    };
    let mut out: Vec<String> = [
        id("pmcid").map(|n| format!("https://pmc.ncbi.nlm.nih.gov/articles/PMC{n}/")),
        text,
        about,
        open,
        id("pmid").map(|n| format!("https://pubmed.ncbi.nlm.nih.gov/{n}/")),
        p.versions.iter().find_map(|v| v.url.clone()),
        p.doi.as_ref().map(|d| format!("https://doi.org/{d}")),
    ]
    .into_iter()
    .flatten()
    .filter(|u| WebUrl::parse(u).is_ok_and(|u| u.scheme() == "https"))
    .collect();
    let mut seen = BTreeSet::new();
    out.retain(|u| seen.insert(u.clone()));
    out
}
/// The number of a PubMed record from its web address.
pub fn pubmed_id(url: &WebUrl) -> Option<&str> {
    let id = url.path().trim_matches('/');
    let ok = url.domain() == Some("pubmed.ncbi.nlm.nih.gov") && (1..=9).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_digit());
    ok.then_some(id)
}
/// PubMed's web page is meant for browsers. The abstract is read from NCBI's interface meant for
/// programs, which allows three requests a second without a key.
pub fn pubmed_page(id: &str, cancelled: &AtomicBool) -> Result<String> {
    static TURN: std::sync::Mutex<()> = std::sync::Mutex::new(());
    {
        let _turn = TURN.lock().map_err(|_| "worker")?;
        std::thread::sleep(std::time::Duration::from_millis(400));
    }
    let url = WebUrl::parse(&format!(
        "https://eutils.ncbi.nlm.nih.gov/entrez/eutils/efetch.fcgi?db=pubmed&id={id}&rettype=abstract&retmode=text"
    ))
    .map_err(|_| "url")?;
    let (_, _, bytes) = hexel_policy::fetch(url, cancelled)?;
    abstract_html(std::str::from_utf8(&bytes).map_err(|_| "utf8")?).ok_or("empty")
}
/// A record in text form into a page. The authors' contact information is left out.
fn abstract_html(text: &str) -> Option<String> {
    let safe = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let blocks: Vec<String> = text
        .replace("\r\n", "\n")
        .split("\n\n")
        .map(|b| b.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|b| !b.is_empty() && !b.starts_with("Author information:"))
        .collect();
    let title = blocks.get(1)?;
    if !blocks[0].starts_with("1. ") {
        return None;
    }
    let year = blocks[0].split(|c: char| !c.is_ascii_digit()).find(|w| w.len() == 4 && (w.starts_with("19") || w.starts_with("20")));
    let date = year.map_or(String::new(), |y| format!("<meta name=\"citation_publication_date\" content=\"{y}\">"));
    let body: String = blocks.iter().map(|b| format!("<p>{}</p>", safe(b))).collect();
    Some(format!("<title>{}</title>{date}<article>{body}</article>", safe(title)))
}
fn no_tags(s: &str) -> String {
    let mut out = String::new();
    let mut tag = false;
    for c in s.chars() {
        match c {
            '<' => tag = true,
            '>' if tag => tag = false,
            c if !tag => out.push(c),
            _ => {}
        }
    }
    let mut out = out.split_whitespace().collect::<Vec<_>>().join(" ");
    for (mark, sign) in [("&lt;", "<"), ("&gt;", ">"), ("&quot;", "\""), ("&#39;", "'"), ("&amp;", "&")] {
        out = out.replace(mark, sign);
    }
    out
}
/// Combines the results of the services in turn. The same publication appears once, a retracted one not at all.
/// The results of a service's two orders are on the same side, so they share the service's portion.
pub fn literature_candidates(pages: &[Page]) -> Vec<Value> {
    let mut seen = BTreeSet::new();
    let mut out = vec![];
    for i in 0..pages.iter().map(|p| p.works.len()).max().unwrap_or(0) {
        for p in pages.iter().filter_map(|page| page.works.get(i)) {
            let title = no_tags(&p.title);
            let key = title.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect::<String>();
            if key.is_empty() || p.update_status.is_invalidating() || title.to_lowercase().starts_with("retracted") {
                continue;
            }
            let urls = reading_urls(p);
            let Some(url) = urls.first() else { continue };
            if !seen.insert(key) || !seen.insert(url.clone()) {
                continue;
            }
            let about: Vec<String> = [
                Some(if arxiv_doi(p).is_some() { "esijulkaisu" } else { "tieteellinen julkaisu" }.to_string()),
                p.year.map(|y| y.to_string()),
                p.venue.clone(),
                p.citations.map(|n| format!("viittauksia {n}")),
            ]
            .into_iter()
            .flatten()
            .collect();
            out.push(json!({"url":url,"backup":urls.get(1),"title":title,"snippet":about.join(" · "),"doi":p.doi,"engine":"science"}));
        }
    }
    out.truncate(LITERATURE_HITS * pages.len().max(2));
    out
}
/// Searches for publications in the chosen services at the same time. A failure of one does not prevent the results of another, but it
/// is told: the field `silent` of the result has the service that did not respond.
pub fn literature(query: &str, from: &[Connector], cancelled: &AtomicBool) -> Result<Vec<Value>> {
    gather(query, from, |c, order, q| {
        let now = std::time::Instant::now();
        if REST.resting(c, now) {
            return Err("busy");
        }
        let got = hexel_policy::fetch(literature_request(c, q, order)?, cancelled);
        if c == Connector::OpenAlex && got.as_ref().err() == Some(&"busy") {
            REST.hold(c, now, OPENALEX_REST);
        }
        parse_response(c, 200, &got?.2, None)
    })
}
/// The items of two lists in turn.
fn alternate<T>(a: Vec<T>, b: Vec<T>) -> Vec<T> {
    let (mut a, mut b) = (a.into_iter(), b.into_iter());
    let mut out = vec![];
    loop {
        match (a.next(), b.next()) {
            (None, None) => return out,
            (x, y) => out.extend(x.into_iter().chain(y)),
        }
    }
}
fn gather(query: &str, from: &[Connector], once: impl Fn(Connector, Order, &str) -> Result<Page> + Sync) -> Result<Vec<Value>> {
    // A search that was cut off or exceeded the time limit is made once again. The server's own refusal is not repeated.
    let ask = |c: Connector, o: Order, q: &str| match once(c, o, q) {
        Err("transport" | "read") => once(c, o, q),
        other => other,
    };
    let words = plain_words(query);
    let mut open: Vec<(Connector, Order)> = from.iter().flat_map(|c| orders(*c).iter().map(move |o| (*c, *o))).collect();
    let (mut silent, mut reason) = (vec![], None);
    let mut out = vec![];
    for q in [query.to_string(), words[..words.len().min(LITERATURE_CORE)].join(" ")] {
        let found: Vec<((Connector, Order), Result<Page>)> = std::thread::scope(|scope| {
            let (ask, q) = (&ask, q.as_str());
            let jobs: Vec<_> = open.iter().map(|&(c, o)| ((c, o), scope.spawn(move || ask(c, o, q)))).collect();
            jobs.into_iter().map(|(lane, j)| (lane, j.join().unwrap_or(Err("worker")))).collect()
        });
        let mut pages: Vec<Page> = vec![];
        for (lane, r) in found {
            match r {
                Ok(p) => match pages.iter_mut().find(|v| v.connector == p.connector) {
                    Some(v) => v.works = alternate(std::mem::take(&mut v.works), p.works),
                    None => pages.push(p),
                },
                Err(e) => {
                    open.retain(|v| *v != lane);
                    let name = if lane.0 == ARXIV { "DataCite (arXiv)" } else { lane.0.label() };
                    if !silent.contains(&name) {
                        silent.push(name);
                    }
                    reason.get_or_insert(e);
                }
            }
        }
        out = literature_candidates(&pages);
        if !out.is_empty() || open.is_empty() || words.len() <= LITERATURE_CORE {
            break;
        }
    }
    match reason {
        // An empty result does not mean that there are no publications if some of the services did not respond.
        Some(e) if out.is_empty() => Err(e),
        _ => {
            if !silent.is_empty() {
                out.iter_mut().for_each(|v| v["silent"] = json!(silent.join(", ")));
            }
            Ok(out)
        }
    }
}
/// The DOI of a publication that was read: the metadata of the page, the address or the first line of the PubMed record.
pub fn page_doi(url: &str, meta: Option<&str>, first: &str) -> Option<String> {
    if let Some(d) = meta.and_then(|m| normalize_doi(m).ok()) {
        return Some(d);
    }
    let parsed = WebUrl::parse(url).ok()?;
    let path = percent_decode(parsed.path());
    let from = path.match_indices("/10.").map(|(i, _)| i + 1).find(|i| {
        path[i + 3..].split_once('/').is_some_and(|(r, _)| r.len() >= 4 && r.bytes().all(|b| b.is_ascii_digit() || b == b'.'))
    });
    if let Some(at) = from {
        let mut d = path[at..].trim_end_matches('/');
        // The publishers' page suffixes do not belong to the identifier.
        while let Some(cut) = ["/full", "/pdf", "/epdf", "/abstract", "/fulltext", "/html", "/meta", ".pdf", ".full", ".long", ".abstract"].iter().find_map(|e| d.strip_suffix(e)) {
            d = cut;
        }
        return normalize_doi(d).ok();
    }
    pubmed_id(&parsed)?;
    first.split_once("doi: ")?.1.split_whitespace().next().and_then(|d| normalize_doi(d).ok())
}
/// The state of the publication in Crossref.
#[derive(Debug, Clone, PartialEq)]
pub enum Notice {
    /// Crossref does not know the publication, so the state is not known.
    Unknown,
    /// Crossref knows the publication, but there is no notice.
    Clear,
    /// The most serious retraction, concern or correction notice.
    Marked(UpdateRecord),
}
fn notice_request(doi: &str) -> Result<WebUrl> {
    let mut u = WebUrl::parse("https://api.crossref.org/works").map_err(|_| "url")?;
    u.path_segments_mut().map_err(|_| "url")?.push(&normalize_doi(doi)?);
    Ok(u)
}
/// Only `updated-by` concerns the publication itself. `update-to` tells which other publication it corrects,
/// so a retraction notice is not itself retracted.
fn read_notice(body: &[u8]) -> Result<Notice> {
    let mut v: Value = serde_json::from_slice(body).map_err(|_| "invalid json")?;
    v["message"].as_object_mut().ok_or("invalid response")?.remove("update-to");
    let work = parse_crossref(v.to_string().as_bytes())?.works.into_iter().next().ok_or("invalid response")?;
    Ok(match work.update_status {
        UpdateStatus::Corrected(r) | UpdateStatus::ExpressionOfConcern(r) | UpdateStatus::Withdrawn(r) | UpdateStatus::Retracted(r) => Notice::Marked(r),
        _ => Notice::Clear,
    })
}
/// Asks Crossref whether the publication has been retracted. Crossref's data include Retraction Watch.
/// One publication at a time, because a filter search for several publications took 7–18 seconds in a trial.
pub fn notice(doi: &str, cancelled: &AtomicBool) -> Result<Notice> {
    match hexel_policy::fetch(notice_request(doi)?, cancelled) {
        Ok((_, _, bytes)) => read_notice(&bytes),
        Err("not found") => Ok(Notice::Unknown),
        Err(e) => Err(e),
    }
}
#[cfg(test)]
mod literature_tests {
    use super::*;
    #[test]
    fn requests_carry_only_plain_words() {
        let u = literature_request(Connector::OpenAlex, "Rapamycin, longevity|x:y OR \"humans\" type:book", Order::Own).unwrap();
        let q: BTreeMap<_, _> = u.query_pairs().into_owned().collect();
        assert_eq!(q["filter"], "title_and_abstract.search:rapamycin longevity humans type book,type:article|review|preprint,is_retracted:false");
        let u = literature_request(Connector::EuropePmc, "caloric restriction) OR SRC:PPR", Order::Own).unwrap();
        assert!(u.query_pairs().any(|(k, v)| k == "query" && v == "TITLE_ABS:(caloric AND restriction AND src AND ppr) AND SRC:MED"));
        assert!(!u.query_pairs().any(|(k, _)| k == "sort"));
        // The most cited are also fetched from Europe PMC. The other services have no order, so it is not asked for.
        let u = literature_request(Connector::EuropePmc, "caloric restriction", Order::Cited).unwrap();
        assert!(u.query_pairs().any(|(k, v)| k == "sort" && v == "CITED desc"));
        assert_eq!((orders(Connector::EuropePmc), orders(Connector::OpenAlex), orders(ARXIV)), (&[Order::Cited, Order::Own][..], &[Order::Own][..], &[Order::Own][..]));
        assert_eq!(literature_request(Connector::OpenAlex, "caloric restriction", Order::Cited).unwrap_err(), "unsupported");
        assert!(literature_request(Connector::OpenAlex, " ,| ", Order::Own).is_err());
        assert!(literature_request(Connector::Zenodo, "a", Order::Own).is_err());
        let u = literature_request(ARXIV, "KV-cache: eviction) OR x:y", Order::Own).unwrap();
        let q: BTreeMap<_, _> = u.query_pairs().into_owned().collect();
        assert_eq!((u.domain(), q["client-id"].as_str()), (Some("api.datacite.org"), "arxiv.content"));
        assert_eq!(q["query"], "(titles.title:kv-cache OR descriptions.description:kv-cache) AND (titles.title:eviction OR descriptions.description:eviction)");
    }
    #[test]
    fn arxiv_papers_have_one_address_and_a_month() {
        let id = |u: &str| arxiv_id(u);
        for u in ["https://arxiv.org/abs/2309.17453", "https://arxiv.org/pdf/2309.17453v4", "https://www.arxiv.org/pdf/2309.17453.pdf", "https://arxiv.org/html/2309.17453v1/"] {
            assert_eq!(id(u).as_deref(), Some("2309.17453"), "{u}");
        }
        assert_eq!(id("https://arxiv.org/abs/hep-th/9901001v2").as_deref(), Some("hep-th/9901001"));
        for u in ["https://arxiv.org/list/cs.CL/recent", "https://arxiv.org/abs/2309", "https://muu.example/abs/2309.17453", "https://arxiv.org/abs/../../x/1234567"] {
            assert_eq!(id(u), None, "{u}");
        }
        assert_eq!(arxiv_month("https://arxiv.org/html/2309.17453").as_deref(), Some("2023-09"));
        assert_eq!((arxiv_month("https://arxiv.org/abs/2399.17453"), arxiv_month("https://arxiv.org/abs/hep-th/9901001")), (None, None));
        // The record of the catalogue turns into a readable article, and the same article found by OpenAlex is the same source.
        let list = br#"{"data":[{"id":"10.48550/arxiv.2309.17453","attributes":{"doi":"10.48550/arxiv.2309.17453","titles":[{"title":"Sinks &amp; Streams"}],"publicationYear":2023,"publisher":"arXiv","url":"https://arxiv.org/abs/2309.17453","relatedIdentifiers":[]}}],"meta":{"total":1}}"#;
        let open = br#"{"results":[{"id":"https://openalex.org/W1","doi":"https://doi.org/10.1/iclr","title":"Sinks and Streams, extended","publication_year":2024,"open_access":{"is_oa":true,"oa_url":"https://arxiv.org/pdf/2309.17453"}}]}"#;
        let found = literature_candidates(&[parse_datacite(list).unwrap(), parse_openalex(open).unwrap()]);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!((&found[0]["url"], &found[0]["backup"]), (&json!("https://arxiv.org/html/2309.17453"), &json!("https://arxiv.org/abs/2309.17453")));
        assert_eq!((&found[0]["title"], &found[0]["snippet"]), (&json!("Sinks & Streams"), &json!("esijulkaisu · 2023 · arXiv")));
        let page = crate::web::parse(&WebUrl::parse("https://arxiv.org/html/2309.17453").unwrap(), "text/html", "<title>T</title><article><p>Teksti</p></article>").unwrap();
        assert_eq!(page["published"], "2023-09");
    }
    #[test]
    fn slow_sites_are_read_in_turn_and_a_stop_ends_the_wait() {
        let ms = std::time::Duration::from_millis;
        let (go, pace) = (AtomicBool::new(false), Pace::new(ms(120)));
        let start = std::time::Instant::now();
        let mut ends: Vec<_> = std::thread::scope(|s| {
            let jobs: Vec<_> = (0..3).map(|_| s.spawn(|| { pace.turn(&go).unwrap(); start.elapsed() })).collect();
            jobs.into_iter().map(|j| j.join().unwrap()).collect()
        });
        ends.sort();
        assert!(ends[1] - ends[0] >= ms(100) && ends[2] >= ms(240), "{ends:?}");
        let long = Pace::new(ms(60_000));
        long.turn(&go).unwrap();
        let stop = AtomicBool::new(true);
        let start = std::time::Instant::now();
        assert_eq!(long.turn(&stop), Err("cancelled"));
        assert!(start.elapsed() < ms(1_000));
        // Other sites are not waited for.
        for _ in 0..5 {
            site_turn(&WebUrl::parse("https://stats.example/1").unwrap(), &go).unwrap();
        }
        assert!(start.elapsed() < ms(1_000));
    }
    #[test]
    fn empty_search_is_widened_and_silence_is_not_a_zero_result() {
        let page = |n: usize| Page { connector: Connector::EuropePmc, next_cursor: None, total: None, complete: true, raw_count: n, works: (0..n).map(|i| Publication::new(Connector::EuropePmc, format!("{i}"), Some(format!("10.1000/x{i}")), format!("Work {i}"))).collect() };
        let asked = std::sync::Mutex::new(vec![]);
        let run = |query: &str, answer: &(dyn Fn(Connector, &str) -> Result<Page> + Sync)| {
            asked.lock().unwrap().clear();
            let out = gather(query, &LITERATURE, |c, o, q| {
                asked.lock().unwrap().push(format!("{} {o:?} {q}", c.id()));
                answer(c, q)
            });
            let mut calls = asked.lock().unwrap().clone();
            calls.sort();
            (out, calls)
        };
        // A long search without hits is repeated with the three first words, a short one is not repeated.
        // Europe PMC is asked in two orders, and the same publication still comes once.
        let (out, calls) = run("StreamingLLM attention sink RoPE position shift", &|_, q| Ok(page(if q == "streamingllm attention sink" { 2 } else { 0 })));
        assert!(out.unwrap().len() == 2 && calls.len() == 6, "{calls:?}");
        let (out, calls) = run("attention sink", &|_, _| Ok(page(0)));
        assert!(out.unwrap().is_empty() && calls.len() == 3);
        assert_eq!(calls, ["europe_pmc Cited attention sink", "europe_pmc Own attention sink", "openalex Own attention sink"]);
        // A service left without a response is shown: without results the search failed, with results it is marked.
        let mute = |n: usize| move |c: Connector, _: &str| if c == Connector::OpenAlex { Err("busy") } else { Ok(page(n)) };
        let (out, calls) = run("attention sink position shift", &mute(0));
        assert_eq!(out.unwrap_err(), "busy");
        assert_eq!(calls.iter().filter(|c| c.starts_with("openalex")).count(), 1);
        let (out, _) = run("attention sink position shift", &mute(1));
        assert_eq!(out.unwrap()[0]["silent"], "OpenAlex");
        assert_eq!(run("attention", &|_, _| Err("dns")).0.unwrap_err(), "dns");
        // A search that was cut off is made once again, one refused by the server is not.
        for (why, tries) in [("transport", 2), ("busy", 1)] {
            let asked = std::sync::atomic::AtomicUsize::new(0);
            let out = gather("attention sink", &[ARXIV], |_, _, _| if asked.fetch_add(1, Ordering::Relaxed) == 0 { Err(why) } else { Ok(page(1)) });
            assert_eq!((out.is_ok(), asked.into_inner()), (tries == 2, tries), "{why}");
        }
        // Only the chosen services are asked, and the silence of the arXiv catalogue is told by its own name.
        let asked = std::sync::Mutex::new(BTreeSet::new());
        let out = gather("attention sink", &[Connector::EuropePmc, ARXIV], |c, _, _| {
            asked.lock().unwrap().insert(c.id());
            if c == ARXIV { Err("busy") } else { Ok(page(1)) }
        });
        assert_eq!(out.unwrap()[0]["silent"], "DataCite (arXiv)");
        assert_eq!(asked.into_inner().unwrap().into_iter().collect::<Vec<_>>(), ["datacite", "europe_pmc"]);
    }
    #[test]
    fn cited_and_recent_publications_take_turns() {
        let works = |o: Order| Page { connector: Connector::EuropePmc, next_cursor: None, total: None, complete: true, raw_count: 6, works: (0..6).map(|i| Publication::new(Connector::EuropePmc, format!("{o:?}{i}"), Some(format!("10.1000/{o:?}{i}")), format!("{o:?} {i}"))).collect() };
        let titles = |out: &[Value]| out.iter().map(|v| v["title"].as_str().unwrap().to_string()).collect::<Vec<_>>();
        // OpenAlex is silent: Europe PMC fills the portion of two services in turn from the most cited and the newest.
        let out = gather("vitamin infections", &LITERATURE, |c, o, _| if c == Connector::OpenAlex { Err("busy") } else { Ok(works(o)) }).unwrap();
        assert_eq!(titles(&out), ["Cited 0", "Own 0", "Cited 1", "Own 1", "Cited 2", "Own 2", "Cited 3", "Own 3"]);
        assert_eq!(out[0]["silent"], "OpenAlex");
        // Both orders are the portion of the same service, and it does not displace the arXiv catalogue.
        let arxiv = Page { connector: ARXIV, next_cursor: None, total: None, complete: true, raw_count: 6, works: (0..6).map(|i| Publication::new(ARXIV, format!("a{i}"), Some(format!("10.48550/arxiv.2401.0000{i}")), format!("Arxiv {i}"))).collect() };
        let out = gather("vitamin infections", &[Connector::EuropePmc, ARXIV], |c, o, _| Ok(if c == ARXIV { arxiv.clone() } else { works(o) })).unwrap();
        assert_eq!(titles(&out), ["Cited 0", "Arxiv 0", "Own 0", "Arxiv 1", "Cited 1", "Arxiv 2", "Own 1", "Arxiv 3"]);
        // If the most cited are not received, the newest come and the silence of the service is told.
        let out = gather("vitamin infections", &[Connector::EuropePmc], |_, o, _| if o == Order::Cited { Err("busy") } else { Ok(works(o)) }).unwrap();
        assert_eq!((titles(&out)[0].as_str(), out.len(), &out[0]["silent"]), ("Own 0", 6, &json!("Europe PMC")));
    }
    #[test]
    fn a_busy_service_rests_before_the_next_request() {
        let (rest, now, s) = (Rest(std::sync::Mutex::new(vec![])), std::time::Instant::now(), std::time::Duration::from_secs);
        assert!(!rest.resting(Connector::OpenAlex, now));
        rest.hold(Connector::OpenAlex, now, s(120));
        assert!(rest.resting(Connector::OpenAlex, now + s(119)) && !rest.resting(Connector::EuropePmc, now));
        assert!(!rest.resting(Connector::OpenAlex, now + s(120)));
        rest.hold(Connector::OpenAlex, now + s(200), s(120));
        assert!(rest.resting(Connector::OpenAlex, now + s(300)) && rest.0.lock().unwrap().len() == 1);
    }
    #[test]
    fn pubmed_records_become_pages() {
        let id = |u: &str| pubmed_id(&WebUrl::parse(u).unwrap()).map(str::to_string);
        assert_eq!(id("https://pubmed.ncbi.nlm.nih.gov/41895150/").as_deref(), Some("41895150"));
        assert_eq!(id("https://pubmed.ncbi.nlm.nih.gov/?term=1"), None);
        assert_eq!(id("https://muu.fi/41895150/"), None);
        let text = "1. Clin Nutr. 2026 May;60:1. doi: 10.1/x.\n\nEffect of <b> on \naging.\n\nLi Y(1).\n\nAuthor information:\n(1)Lab. a@b.fi\n\nBACKGROUND: Aging & diet.\n";
        let html = abstract_html(text).unwrap();
        let page = crate::web::parse(&WebUrl::parse("https://pubmed.ncbi.nlm.nih.gov/1/").unwrap(), "text/html", &html).unwrap();
        assert_eq!(page["title"], "Effect of <b> on aging.");
        assert_eq!(page["published"], "2026");
        assert_eq!(page["fragments"][3]["text"], "BACKGROUND: Aging & diet.");
        assert!(!html.contains("a@b.fi") && abstract_html("Not found").is_none());
    }
    #[test]
    fn publications_are_recognised_from_the_page() {
        let doi = |u: &str, meta: Option<&str>, first: &str| page_doi(u, meta, first);
        assert_eq!(doi("https://a.example/x", Some("doi:10.1000/ABC"), "").as_deref(), Some("10.1000/abc"));
        assert_eq!(doi("https://www.tandfonline.com/doi/full/10.1080/123.4%2F5", None, "").as_deref(), Some("10.1080/123.4/5"));
        assert_eq!(doi("https://www.frontiersin.org/articles/10.3389/fnut.2024.1/full", None, "").as_deref(), Some("10.3389/fnut.2024.1"));
        assert_eq!(doi("https://doi.org/10.1016/S0140-6736(97)11096-0", None, "").as_deref(), Some("10.1016/s0140-6736(97)11096-0"));
        assert_eq!(doi("https://pubmed.ncbi.nlm.nih.gov/9/", None, "1. Clin Nutr. 2026;60:1. doi: 10.1016/x.y. Epub").as_deref(), Some("10.1016/x.y"));
        // An identifier mentioned in the text of another page is not the page's own.
        assert_eq!(doi("https://muu.example/9/", None, "1. doi: 10.1016/x.y."), None);
        assert_eq!(doi("https://a.example/v/10.2/x", None, ""), None);
    }
    #[test]
    fn retraction_notices_concern_the_publication_itself() {
        let u = notice_request("10.1000/A(b),c?d").unwrap();
        assert_eq!(u.as_str(), "https://api.crossref.org/works/10.1000%2Fa(b),c%3Fd");
        let read = |updates: &str| read_notice(format!(r#"{{"message":{{"DOI":"10.1000/a"{updates}}}}}"#).as_bytes()).unwrap();
        let Notice::Marked(bad) = read(r#","updated-by":[{"DOI":"10.1000/n2","type":"retraction","label":"Retraction","updated":{"date-time":"2010-02-06T00:00:00Z"}},{"DOI":"10.1000/n1","type":"correction","updated":{"date-time":"2004-03-06T00:00:00Z"}}]"#) else { panic!() };
        assert_eq!((bad.kind.as_str(), bad.notice_doi.as_deref(), bad.date.as_deref()), ("retraction", Some("10.1000/n2"), Some("2010-02-06T00:00:00Z")));
        assert_eq!(read(""), Notice::Clear);
        // A notice that retracts another publication is not itself retracted.
        assert_eq!(read(r#","update-to":[{"DOI":"10.1000/x","type":"retraction"}]"#), Notice::Clear);
        assert!(matches!(read(r#","updated-by":[{"DOI":"10.1000/n3","type":"removal"}]"#), Notice::Marked(r) if r.kind.as_str() == "withdrawal"));
        assert!(read_notice(b"{}").is_err());
    }
    #[test]
    fn candidates_are_readable_unique_and_not_retracted() {
        let open = br#"{"results":[
          {"id":"https://openalex.org/W1","doi":"https://doi.org/10.1/a","title":"<i>Rapamycin</i> trial","publication_year":2025,"cited_by_count":7,"is_retracted":false,"ids":{"pmcid":"https://www.ncbi.nlm.nih.gov/pmc/articles/123","pmid":"https://pubmed.ncbi.nlm.nih.gov/9"},"open_access":{"is_oa":true,"oa_url":"https://journal.example/a.pdf"}},
          {"id":"https://openalex.org/W2","doi":"https://doi.org/10.1/b","title":"Bad paper","is_retracted":true},
          {"id":"https://openalex.org/W3","doi":"https://doi.org/10.48550/arXiv.2401.00001","title":"Model paper"},
          {"id":"https://openalex.org/W4","title":"No address"}]}"#;
        let pmc = br#"{"hitCount":2,"resultList":{"result":[
          {"id":"9","pmid":"9","pmcid":"PMC123","doi":"10.1/a","title":"Rapamycin trial.","pubYear":"2025"},
          {"id":"8","pmid":"8","title":"Abstract only","pubYear":"2024","citedByCount":3}]}}"#;
        let pages = [parse_openalex(open).unwrap(), parse_europe_pmc(pmc, None).unwrap()];
        let list = literature_candidates(&pages);
        let urls: Vec<_> = list.iter().map(|v| v["url"].as_str().unwrap()).collect();
        assert_eq!(urls, ["https://pmc.ncbi.nlm.nih.gov/articles/PMC123/", "https://pubmed.ncbi.nlm.nih.gov/8/", "https://arxiv.org/html/2401.00001"]);
        assert_eq!(list[0]["title"], "Rapamycin trial");
        assert_eq!(list[0]["backup"], "https://journal.example/a.pdf");
        assert_eq!(list[0]["snippet"], "tieteellinen julkaisu · 2025 · viittauksia 7");
    }
}
