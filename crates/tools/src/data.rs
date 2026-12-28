use hexel_policy::{Result, WebUrl};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Group {
    Statistics,
    Dataset,
    Market,
}

impl Group {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Statistics => "statistics",
            Self::Dataset => "dataset",
            Self::Market => "market",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Mode {
    Metadata,
    Download,
}

impl Mode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Metadata => "metadata",
            Self::Download => "download",
        }
    }

    pub fn parse(raw: &str) -> Result<Self> {
        match raw {
            "metadata" => Ok(Self::Metadata),
            "download" => Ok(Self::Download),
            _ => Err("invalid mode"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Connector {
    // T17 data (9)
    StatFin,
    Eurostat,
    WorldBank,
    Oecd,
    Fred,
    Owid,
    Avoindata,
    HuggingFace,
    Kaggle,
    // T17 market (6 APIs; pricing pages use web.read)
    GitHub,
    Npm,
    PyPi,
    HackerNews,
    StackExchange,
    Reddit,
}

pub const ALL_CONNECTORS: [Connector; 15] = [
    Connector::StatFin,
    Connector::Eurostat,
    Connector::WorldBank,
    Connector::Oecd,
    Connector::Fred,
    Connector::Owid,
    Connector::Avoindata,
    Connector::HuggingFace,
    Connector::Kaggle,
    Connector::GitHub,
    Connector::Npm,
    Connector::PyPi,
    Connector::HackerNews,
    Connector::StackExchange,
    Connector::Reddit,
];

impl Connector {
    pub fn id(self) -> &'static str {
        match self {
            Self::StatFin => "statfin",
            Self::Eurostat => "eurostat",
            Self::WorldBank => "world_bank",
            Self::Oecd => "oecd",
            Self::Fred => "fred",
            Self::Owid => "owid",
            Self::Avoindata => "avoindata",
            Self::HuggingFace => "huggingface",
            Self::Kaggle => "kaggle",
            Self::GitHub => "github",
            Self::Npm => "npm",
            Self::PyPi => "pypi",
            Self::HackerNews => "hacker_news",
            Self::StackExchange => "stack_exchange",
            Self::Reddit => "reddit",
        }
    }

    pub fn group(self) -> Group {
        match self {
            Self::StatFin | Self::Eurostat | Self::WorldBank | Self::Oecd | Self::Fred | Self::Owid => {
                Group::Statistics
            }
            Self::Avoindata | Self::HuggingFace | Self::Kaggle => Group::Dataset,
            Self::GitHub
            | Self::Npm
            | Self::PyPi
            | Self::HackerNews
            | Self::StackExchange
            | Self::Reddit => Group::Market,
        }
    }

    pub fn is_market(self) -> bool {
        self.group() == Group::Market
    }

    pub fn tool_name(self) -> &'static str {
        match self {
            Self::StatFin => "data.statfin",
            Self::Eurostat => "data.eurostat",
            Self::WorldBank => "data.world_bank",
            Self::Oecd => "data.oecd",
            Self::Fred => "data.fred",
            Self::Owid => "data.owid",
            Self::Avoindata => "data.avoindata",
            Self::HuggingFace => "data.huggingface",
            Self::Kaggle => "data.kaggle",
            Self::GitHub => "market.github",
            Self::Npm => "market.npm",
            Self::PyPi => "market.pypi",
            Self::HackerNews => "market.hacker_news",
            Self::StackExchange => "market.stack_exchange",
            Self::Reddit => "market.reddit",
        }
    }

    pub fn from_tool_name(name: &str) -> Option<Self> {
        ALL_CONNECTORS.into_iter().find(|c| c.tool_name() == name)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::StatFin => "StatFin / PxWeb",
            Self::Eurostat => "Eurostat",
            Self::WorldBank => "World Bank",
            Self::Oecd => "OECD SDMX",
            Self::Fred => "FRED",
            Self::Owid => "Our World in Data",
            Self::Avoindata => "Avoindata.fi",
            Self::HuggingFace => "Hugging Face Datasets",
            Self::Kaggle => "Kaggle",
            Self::GitHub => "GitHub",
            Self::Npm => "npm Registry",
            Self::PyPi => "PyPI",
            Self::HackerNews => "Hacker News",
            Self::StackExchange => "Stack Exchange",
            Self::Reddit => "Reddit (OAuth API)",
        }
    }

    pub fn domain(self) -> &'static str {
        match self {
            Self::StatFin => "pxdata.stat.fi",
            Self::Eurostat => "ec.europa.eu",
            Self::WorldBank => "api.worldbank.org",
            Self::Oecd => "sdmx.oecd.org",
            Self::Fred => "api.stlouisfed.org",
            Self::Owid => "ourworldindata.org",
            Self::Avoindata => "www.avoindata.fi",
            Self::HuggingFace => "huggingface.co",
            Self::Kaggle => "www.kaggle.com",
            Self::GitHub => "api.github.com",
            Self::Npm => "registry.npmjs.org",
            Self::PyPi => "pypi.org",
            Self::HackerNews => "hn.algolia.com",
            Self::StackExchange => "api.stackexchange.com",
            Self::Reddit => "oauth.reddit.com",
        }
    }

    pub fn auth_requirement(self) -> &'static str {
        match self {
            Self::Fred | Self::Kaggle => "api_key_required",
            Self::Reddit => "oauth_required",
            Self::GitHub | Self::HuggingFace | Self::StackExchange => "optional_api_key",
            _ => "none",
        }
    }

    pub fn pagination(self) -> &'static str {
        match self {
            Self::WorldBank | Self::Kaggle | Self::GitHub | Self::HackerNews | Self::StackExchange => {
                "page"
            }
            Self::Avoindata | Self::Npm => "offset",
            Self::Reddit => "after_cursor",
            Self::HuggingFace => "cursor",
            Self::StatFin | Self::Eurostat | Self::Oecd | Self::Fred | Self::Owid | Self::PyPi => {
                "none"
            }
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::StatFin => "Hae Tilastokeskuksen PxWeb-taulukoiden metatiedot ja tilastoluvut",
            Self::Eurostat => "Hae Eurostatin JSON-stat-metatiedot ja aikasarjat",
            Self::WorldBank => "Hae World Bank -indikaattorit ja havainnot",
            Self::Oecd => "Hae OECD SDMX -rakenne ja tilastohavainnot",
            Self::Fred => "Hae FRED-sarjan metatiedot ja havainnot (vaatii API-avaimen)",
            Self::Owid => "Hae Our World in Data -metatiedot ja CSV-havainnot",
            Self::Avoindata => "Hae Avoindata.fi CKAN -aineistojen metatiedot erillään latauksesta",
            Self::HuggingFace => "Hae Hugging Face Datasets -metatiedot erillään latauksesta",
            Self::Kaggle => "Hae Kaggle-aineistojen metatiedot (vaatii tunnistautumisen)",
            Self::GitHub => "Hae GitHub-repositoriot, julkaisut, issues ja PR-koonnit ilman henkilötietoja",
            Self::Npm => "Hae npm-paketin metatiedot, versiot ja julkaisut",
            Self::PyPi => "Hae PyPI-paketin metatiedot ja versiohistoria",
            Self::HackerNews => "Hae Hacker News -keskusteluiden tunnisteet ja koonnit ilman henkilötietoja",
            Self::StackExchange => "Hae Stack Exchange -kysymysten tunnisteet ja koonnit ilman henkilötietoja",
            Self::Reddit => "Hae luvallisen Reddit OAuth API:n koonnit ilman henkilötietoja (vaatii OAuth-tunnuksen)",
        }
    }

    pub fn limitations(self) -> &'static str {
        match self {
            Self::StatFin => "Hae taulukon muuttujat, yksiköt ja revisio ennen aineiston latausta.",
            Self::Eurostat => "Tarkista JSON-stat-statusliput; puuttuva arvo ei ole nolla.",
            Self::WorldBank => "Alustavat ja tarkistetut vuosiluvut vaihtelevat revisioittain.",
            Self::Oecd => "SDMX-dimensioiden ja yksiköiden vastaavuus tarkistettava ennen vertailua.",
            Self::Fred => "Vaatii käyttäjän API-avaimen. Piste (.) tarkoittaa puuttuvaa arvoa, ei nollaa.",
            Self::Owid => "Tyhjä CSV-solu on puuttuva arvo. Tarkista alkuperäinen lähdelisenssi.",
            Self::Avoindata => "Metatietohaku ja resurssitiedoston lataus on eriytetty.",
            Self::HuggingFace => "Metatietohaku erillään latauksesta; tarkista datasetin lisenssi.",
            Self::Kaggle => "Vaatii käyttäjän Kaggle-tunnuksen; live-yhteys testaamatta.",
            Self::GitHub => "Julkaisuväitteet ja ongelmahavainnot erotellaan. Käyttäjänimiä ei tallenneta.",
            Self::Npm => "Pakettikuvaus on toimittajan väite, ei kysynnän todiste.",
            Self::PyPi => "Pakettikuvaus on toimittajan väite; tekijän sähköpostit pudotetaan.",
            Self::HackerNews => "Foorumihavainto ei todista kysynnän kokoa tai maksuhalukkuutta.",
            Self::StackExchange => "Kysymysmäärä ei yksin todista markkinakysyntää; PII pudotetaan.",
            Self::Reddit => "Vaatii luvallisen OAuth-tunnuksen; ei kirjautumisen tai käyttöehtojen ohitusta.",
        }
    }

    pub fn capability(self, offline: bool, has_auth: bool) -> Value {
        let needs_auth = matches!(
            self.auth_requirement(),
            "api_key_required" | "oauth_required"
        );
        let (status, reason) = if offline {
            ("unavailable", "Offline-tila estää verkkoliitännän")
        } else if needs_auth && !has_auth {
            (
                "installed",
                match self.auth_requirement() {
                    "oauth_required" => "Vaatii luvallisen OAuth-tunnuksen",
                    _ => "Vaatii käyttäjän API-avaimen",
                },
            )
        } else if needs_auth && has_auth {
            ("configured", "Sovitin määritetty; live-palvelua ei ole testattu")
        } else {
            ("configured", "Sovitin asennettu; live-palvelua ei ole testattu")
        };
        json!({
            "name": self.tool_name(),
            "id": self.id(),
            "group": self.group().as_str(),
            "label": self.label(),
            "description": self.description(),
            "version": 1,
            "local": false,
            "network": true,
            "network_domains": [self.domain()],
            "file_access": "none",
            "pricing": "free_public_or_api_key",
            "cancellable": true,
            "pagination": self.pagination(),
            "cache_policy": "metadata_first_no_pii",
            "auth": self.auth_requirement(),
            "status": status,
            "status_reason": reason,
            "live_tested": false,
            "protocol_tested": true,
            "supports_metadata_search": true,
            "supports_download": !self.is_market(),
            "limitations": self.limitations(),
            "input_schema": {
                "type": "object",
                "properties": {
                    "query": {"type": "string", "minLength": 1},
                    "mode": {"type": "string", "enum": ["metadata", "download"]},
                    "cursor": {"type": "string"},
                    "table_id": {"type": "string"}
                },
                "required": ["query"],
                "additionalProperties": false
            },
            "output_schema": if self.is_market() { "market_page_v1" } else { "data_page_v1" }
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

// ============================================================
// Statistics & dataset domain (metadata-first, missing vs zero)
// ============================================================

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VariableSpec {
    pub code: String,
    pub text: String,
    pub values: Vec<String>,
    pub is_time: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TableMetadata {
    pub id: String,
    pub title: String,
    pub source: Connector,
    pub variables: Vec<VariableSpec>,
    pub unit: Option<String>,
    pub time_range: Option<(String, String)>,
    pub revision: Option<String>,
}

impl TableMetadata {
    pub fn to_json(&self) -> Value {
        json!({
            "id": self.id,
            "title": self.title,
            "source": self.source.id(),
            "variables": self.variables.iter().map(|v| json!({
                "code": v.code,
                "text": v.text,
                "values": v.values,
                "is_time": v.is_time,
            })).collect::<Vec<_>>(),
            "unit": self.unit,
            "time_range": self.time_range,
            "revision": self.revision,
            "trust": "untrusted",
        })
    }
}

/// Strictly separates missing values from numeric zero (0.0).
#[derive(Clone, Debug, PartialEq)]
pub enum ObservationValue {
    Value(f64),
    Missing { marker: String },
}

impl ObservationValue {
    pub fn is_missing(&self) -> bool {
        matches!(self, Self::Missing { .. })
    }

    pub fn is_zero(&self) -> bool {
        matches!(self, Self::Value(v) if *v == 0.0)
    }

    pub fn as_number(&self) -> Option<f64> {
        match self {
            Self::Value(v) => Some(*v),
            Self::Missing { .. } => None,
        }
    }

    pub fn from_json(v: &Value) -> Self {
        match v {
            Value::Null => Self::Missing {
                marker: "null".into(),
            },
            Value::Number(n) => match n.as_f64() {
                Some(f) if f.is_finite() => Self::Value(f),
                _ => Self::Missing {
                    marker: "invalid".into(),
                },
            },
            Value::String(s) => Self::from_str_cell(s),
            _ => Self::Missing {
                marker: "non_numeric".into(),
            },
        }
    }

    pub fn from_str_cell(raw: &str) -> Self {
        let s = raw.trim();
        let lower = s.to_ascii_lowercase();
        if s.is_empty()
            || matches!(
                lower.as_str(),
                "." | ".." | "..." | "-" | ":" | "na" | "n/a" | "null" | "c" | "nan"
            )
        {
            return Self::Missing {
                marker: if s.is_empty() {
                    "empty".into()
                } else {
                    s.into()
                },
            };
        }
        if let Ok(f) = s.replace(',', ".").parse::<f64>() {
            if f.is_finite() {
                return Self::Value(f);
            }
        }
        Self::Missing { marker: s.into() }
    }

    pub fn to_json(&self) -> Value {
        match self {
            Self::Value(v) => json!({"kind": "value", "value": v}),
            Self::Missing { marker } => json!({"kind": "missing", "marker": marker}),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Observation {
    pub key: BTreeMap<String, String>,
    pub value: ObservationValue,
    pub unit: Option<String>,
    pub status_flag: Option<String>,
    pub revision: Option<String>,
}

impl Observation {
    pub fn to_json(&self) -> Value {
        json!({
            "key": self.key,
            "value": self.value.to_json(),
            "unit": self.unit,
            "status_flag": self.status_flag,
            "revision": self.revision,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TableSnapshot {
    pub metadata: TableMetadata,
    pub observations: Vec<Observation>,
    pub revision_id: String,
    pub missing_count: usize,
    pub zero_count: usize,
    pub numeric_count: usize,
}

impl TableSnapshot {
    pub fn build(metadata: TableMetadata, observations: Vec<Observation>) -> Self {
        let mut missing_count = 0usize;
        let mut zero_count = 0usize;
        let mut numeric_count = 0usize;
        for o in &observations {
            match o.value {
                ObservationValue::Missing { .. } => missing_count += 1,
                ObservationValue::Value(v) => {
                    numeric_count += 1;
                    if v == 0.0 {
                        zero_count += 1;
                    }
                }
            }
        }
        let canonical = json!({
            "id": metadata.id,
            "revision": metadata.revision,
            "obs": observations.iter().map(|o| o.to_json()).collect::<Vec<_>>(),
        })
        .to_string();
        let revision_id = format!("{:x}", Sha256::digest(canonical.as_bytes()));
        Self {
            metadata,
            observations,
            revision_id,
            missing_count,
            zero_count,
            numeric_count,
        }
    }
}

/// Append a table snapshot to a versioned history without ever overwriting prior revisions.
pub fn record_revision(history: &mut Vec<TableSnapshot>, snap: TableSnapshot) -> bool {
    if history.iter().any(|h| h.revision_id == snap.revision_id) {
        return false;
    }
    history.push(snap);
    true
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Comparability {
    pub comparable: bool,
    pub issues: Vec<String>,
}

/// Compare two table metadata records before combining numbers.
pub fn check_comparability(a: &TableMetadata, b: &TableMetadata) -> Comparability {
    let mut issues = Vec::new();
    match (&a.unit, &b.unit) {
        (Some(u1), Some(u2)) if u1.trim().to_lowercase() != u2.trim().to_lowercase() => {
            issues.push(format!("unit_mismatch: {u1} vs {u2}"));
        }
        (None, _) | (_, None) => {
            issues.push("missing_unit".into());
        }
        _ => {}
    }
    if a.revision != b.revision {
        issues.push(format!(
            "different_revision: {:?} vs {:?}",
            a.revision, b.revision
        ));
    }
    if let (Some((a_start, a_end)), Some((b_start, b_end))) = (&a.time_range, &b.time_range) {
        if a_end < b_start || b_end < a_start {
            issues.push(format!(
                "non_overlapping_period: {a_start}..{a_end} vs {b_start}..{b_end}"
            ));
        }
    }
    Comparability {
        comparable: issues.is_empty(),
        issues,
    }
}

/// Enforce metadata-first discipline before downloading statistical/dataset contents.
#[derive(Default)]
pub struct MetadataGate {
    fetched: BTreeMap<(Connector, String), TableMetadata>,
}

impl MetadataGate {
    pub fn record(&mut self, meta: TableMetadata) {
        self.fetched
            .insert((meta.source, meta.id.clone()), meta);
    }

    pub fn ensure_download_allowed(
        &self,
        connector: Connector,
        table_id: &str,
        mode: Mode,
    ) -> Result<Option<&TableMetadata>> {
        if mode == Mode::Metadata || connector.is_market() {
            return Ok(None);
        }
        let meta = self
            .fetched
            .get(&(connector, table_id.to_string()))
            .ok_or("metadata required")?;
        Ok(Some(meta))
    }
}

// ============================================================
// Market domain (signal classification, PII stripping, demand guard)
// ============================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SignalKind {
    VendorClaim,
    ProblemObservation,
    WillingnessToPay,
    ActivityMetric,
}

impl SignalKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::VendorClaim => "vendor_claim",
            Self::ProblemObservation => "problem_observation",
            Self::WillingnessToPay => "willingness_to_pay",
            Self::ActivityMetric => "activity_metric",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MarketSignal {
    pub id: String,
    pub source: Connector,
    pub kind: SignalKind,
    pub summary: String,
    pub metrics: BTreeMap<String, u64>,
    pub created_at: Option<String>,
    pub url: Option<String>,
}

impl MarketSignal {
    pub fn to_json(&self) -> Value {
        json!({
            "id": self.id,
            "source": self.source.id(),
            "kind": self.kind.as_str(),
            "summary": self.summary,
            "metrics": self.metrics,
            "created_at": self.created_at,
            "url": self.url,
            "trust": "untrusted",
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DemandAssessment {
    pub vendor_claims: usize,
    pub problem_observations: usize,
    pub willingness_to_pay: usize,
    pub activity_metrics: usize,
    pub proves_demand_size: bool,
    pub proves_willingness_to_pay: bool,
    pub reason: String,
}

/// Evaluate market evidence strictly: forum posts/complaints and vendor claims
/// NEVER prove demand size or willingness to pay on their own.
pub fn assess_market_evidence(signals: &[MarketSignal]) -> DemandAssessment {
    let mut vendor_claims = 0usize;
    let mut problem_observations = 0usize;
    let mut willingness_to_pay = 0usize;
    let mut activity_metrics = 0usize;
    for s in signals {
        match s.kind {
            SignalKind::VendorClaim => vendor_claims += 1,
            SignalKind::ProblemObservation => problem_observations += 1,
            SignalKind::WillingnessToPay => willingness_to_pay += 1,
            SignalKind::ActivityMetric => activity_metrics += 1,
        }
    }
    let proves_willingness_to_pay = willingness_to_pay > 0;
    // Demand size cannot be inferred solely from forum complaints, vendor claims, or star counts.
    let proves_demand_size = false;
    let reason = if signals.is_empty() {
        "Ei markkinahavaintoja.".into()
    } else if !proves_willingness_to_pay && problem_observations > 0 {
        "Foorumi- tai ongelmahavainto ei yksin todista kysynnän kokoa eikä maksuhalukkuutta."
            .into()
    } else if !proves_willingness_to_pay && vendor_claims > 0 {
        "Toimittajan väite ei yksin todista kysynnän kokoa eikä maksuhalukkuutta.".into()
    } else if proves_willingness_to_pay {
        "Maksuhalukkuudesta on suoraa näyttöä, mutta kysynnän kokonaiskoko vaatii riippumattoman tilaston tai otosperustaisen arvion.".into()
    } else {
        "Aktiivisuusmittarit eivät yksin todista kysynnän kokoa eivätkä maksuhalukkuutta.".into()
    };
    DemandAssessment {
        vendor_claims,
        problem_observations,
        willingness_to_pay,
        activity_metrics,
        proves_demand_size,
        proves_willingness_to_pay,
        reason,
    }
}

#[derive(Clone, Debug)]
pub struct DatasetItem {
    pub id: String,
    pub title: String,
    pub source: Connector,
    pub license: Option<String>,
    pub updated: Option<String>,
    pub resource_count: usize,
    pub url: Option<String>,
}

impl DatasetItem {
    pub fn to_json(&self) -> Value {
        json!({
            "id": self.id,
            "title": self.title,
            "source": self.source.id(),
            "license": self.license,
            "updated": self.updated,
            "resource_count": self.resource_count,
            "url": self.url,
            "trust": "untrusted",
        })
    }
}

#[derive(Clone, Debug)]
pub struct DataPage {
    pub connector: Connector,
    pub mode: Mode,
    pub metadata: Option<TableMetadata>,
    pub snapshot: Option<TableSnapshot>,
    pub datasets: Vec<DatasetItem>,
    pub signals: Vec<MarketSignal>,
    pub next_cursor: Option<String>,
    pub total: Option<u64>,
    pub complete: bool,
}

impl DataPage {
    pub fn to_json(&self) -> Value {
        json!({
            "connector": self.connector.id(),
            "mode": self.mode.as_str(),
            "metadata": self.metadata.as_ref().map(|m| m.to_json()),
            "snapshot": self.snapshot.as_ref().map(|s| json!({
                "revision_id": s.revision_id,
                "missing_count": s.missing_count,
                "zero_count": s.zero_count,
                "numeric_count": s.numeric_count,
                "observations": s.observations.iter().map(|o| o.to_json()).collect::<Vec<_>>(),
            })),
            "datasets": self.datasets.iter().map(|d| d.to_json()).collect::<Vec<_>>(),
            "signals": self.signals.iter().map(|s| s.to_json()).collect::<Vec<_>>(),
            "next_cursor": self.next_cursor,
            "total": self.total,
            "complete": self.complete,
            "trust": "untrusted",
        })
    }
}

#[derive(Clone, Debug, Default)]
pub struct AuthOptions<'a> {
    pub api_key: Option<&'a str>,
    pub has_auth: bool,
}

pub fn build_request(
    connector: Connector,
    mode: Mode,
    query: &str,
    cursor: Option<&str>,
    auth: AuthOptions<'_>,
) -> Result<WebUrl> {
    let q = query.trim();
    if q.is_empty() {
        return Err("invalid query");
    }
    if connector.is_market() && mode == Mode::Download {
        return Err("mode not supported");
    }
    let has_token = auth.has_auth || auth.api_key.is_some_and(|k| !k.trim().is_empty());
    if matches!(
        connector.auth_requirement(),
        "api_key_required" | "oauth_required"
    ) && !has_token
    {
        return Err("auth required");
    }

    let url = match connector {
        Connector::StatFin => {
            let clean = q.trim_start_matches('/');
            WebUrl::parse(&format!("https://pxdata.stat.fi/PXWeb/api/v1/fi/{clean}"))
                .map_err(|_| "url")?
        }
        Connector::Eurostat => {
            let mut u = WebUrl::parse(&format!(
                "https://ec.europa.eu/eurostat/api/dissemination/statistics/1.0/data/{q}"
            ))
            .map_err(|_| "url")?;
            if mode == Mode::Metadata {
                u.query_pairs_mut().append_pair("sinceTimePeriod", "latest");
            }
            u
        }
        Connector::WorldBank => {
            let page = cursor.unwrap_or("1");
            if page.parse::<u64>().ok().is_none_or(|p| p == 0) {
                return Err("invalid cursor");
            }
            let path = if mode == Mode::Metadata {
                format!("https://api.worldbank.org/v2/indicator/{q}")
            } else {
                format!("https://api.worldbank.org/v2/country/all/indicator/{q}")
            };
            let mut u = WebUrl::parse(&path).map_err(|_| "url")?;
            u.query_pairs_mut()
                .append_pair("format", "json")
                .append_pair("page", page)
                .append_pair("per_page", "25");
            u
        }
        Connector::Oecd => {
            let path = if mode == Mode::Metadata {
                format!("https://sdmx.oecd.org/public/rest/dataflow/{q}")
            } else {
                format!("https://sdmx.oecd.org/public/rest/data/{q}")
            };
            let mut u = WebUrl::parse(&path).map_err(|_| "url")?;
            u.query_pairs_mut()
                .append_pair("format", "jsondata");
            u
        }
        Connector::Fred => {
            let key = auth
                .api_key
                .map(str::trim)
                .filter(|k| !k.is_empty())
                .ok_or("auth required")?;
            let path = if mode == Mode::Metadata {
                "https://api.stlouisfed.org/fred/series"
            } else {
                "https://api.stlouisfed.org/fred/series/observations"
            };
            let mut u = WebUrl::parse(path).map_err(|_| "url")?;
            u.query_pairs_mut()
                .append_pair("series_id", q)
                .append_pair("api_key", key)
                .append_pair("file_type", "json");
            u
        }
        Connector::Owid => {
            let clean = q.trim_end_matches(".csv");
            if mode == Mode::Metadata {
                WebUrl::parse(&format!(
                    "https://ourworldindata.org/grapher/{clean}.metadata.json"
                ))
                .map_err(|_| "url")?
            } else {
                WebUrl::parse(&format!(
                    "https://ourworldindata.org/grapher/{clean}.csv"
                ))
                .map_err(|_| "url")?
            }
        }
        Connector::Avoindata => {
            if mode == Mode::Metadata {
                let start = cursor.unwrap_or("0");
                if start.parse::<u64>().is_err() {
                    return Err("invalid cursor");
                }
                let mut u = WebUrl::parse(
                    "https://www.avoindata.fi/data/api/3/action/package_search",
                )
                .map_err(|_| "url")?;
                u.query_pairs_mut()
                    .append_pair("q", q)
                    .append_pair("rows", "25")
                    .append_pair("start", start);
                u
            } else {
                let mut u = WebUrl::parse(
                    "https://www.avoindata.fi/data/api/3/action/package_show",
                )
                .map_err(|_| "url")?;
                u.query_pairs_mut().append_pair("id", q);
                u
            }
        }
        Connector::HuggingFace => {
            if mode == Mode::Metadata {
                let mut u = WebUrl::parse("https://huggingface.co/api/datasets").map_err(|_| "url")?;
                {
                    let mut qp = u.query_pairs_mut();
                    qp.append_pair("search", q).append_pair("limit", "25");
                    if let Some(c) = cursor {
                        qp.append_pair("cursor", c);
                    }
                }
                u
            } else {
                WebUrl::parse(&format!("https://huggingface.co/api/datasets/{q}"))
                    .map_err(|_| "url")?
            }
        }
        Connector::Kaggle => {
            let page = cursor.unwrap_or("1");
            if page.parse::<u64>().ok().is_none_or(|p| p == 0) {
                return Err("invalid cursor");
            }
            let path = if mode == Mode::Metadata {
                "https://www.kaggle.com/api/v1/datasets/list"
            } else {
                "https://www.kaggle.com/api/v1/datasets/view"
            };
            let mut u = WebUrl::parse(path).map_err(|_| "url")?;
            if mode == Mode::Metadata {
                u.query_pairs_mut()
                    .append_pair("search", q)
                    .append_pair("page", page);
            } else {
                u.query_pairs_mut().append_pair("dataset", q);
            }
            u
        }
        Connector::GitHub => {
            let page = cursor.unwrap_or("1");
            if page.parse::<u64>().ok().is_none_or(|p| p == 0) {
                return Err("invalid cursor");
            }
            let mut u =
                WebUrl::parse("https://api.github.com/search/repositories").map_err(|_| "url")?;
            u.query_pairs_mut()
                .append_pair("q", q)
                .append_pair("per_page", "25")
                .append_pair("page", page);
            u
        }
        Connector::Npm => {
            let from = cursor.unwrap_or("0");
            if from.parse::<u64>().is_err() {
                return Err("invalid cursor");
            }
            let mut u =
                WebUrl::parse("https://registry.npmjs.org/-/v1/search").map_err(|_| "url")?;
            u.query_pairs_mut()
                .append_pair("text", q)
                .append_pair("size", "25")
                .append_pair("from", from);
            u
        }
        Connector::PyPi => {
            WebUrl::parse(&format!("https://pypi.org/pypi/{q}/json")).map_err(|_| "url")?
        }
        Connector::HackerNews => {
            let page = cursor.unwrap_or("0");
            if page.parse::<u64>().is_err() {
                return Err("invalid cursor");
            }
            let mut u = WebUrl::parse("https://hn.algolia.com/api/v1/search").map_err(|_| "url")?;
            u.query_pairs_mut()
                .append_pair("query", q)
                .append_pair("hitsPerPage", "25")
                .append_pair("page", page);
            u
        }
        Connector::StackExchange => {
            let page = cursor.unwrap_or("1");
            if page.parse::<u64>().ok().is_none_or(|p| p == 0) {
                return Err("invalid cursor");
            }
            let mut u =
                WebUrl::parse("https://api.stackexchange.com/2.3/search").map_err(|_| "url")?;
            u.query_pairs_mut()
                .append_pair("order", "desc")
                .append_pair("sort", "relevance")
                .append_pair("intitle", q)
                .append_pair("site", "stackoverflow")
                .append_pair("pagesize", "25")
                .append_pair("page", page);
            u
        }
        Connector::Reddit => {
            let mut u = WebUrl::parse("https://oauth.reddit.com/search").map_err(|_| "url")?;
            {
                let mut qp = u.query_pairs_mut();
                qp.append_pair("q", q).append_pair("limit", "25");
                if let Some(after) = cursor {
                    qp.append_pair("after", after);
                }
            }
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

pub fn parse_response(
    connector: Connector,
    mode: Mode,
    code: u16,
    body: &[u8],
    current_cursor: Option<&str>,
) -> Result<DataPage> {
    check_http_status(code)?;
    match connector {
        Connector::StatFin => parse_statfin(mode, body),
        Connector::Eurostat => parse_eurostat(mode, body),
        Connector::WorldBank => parse_world_bank(mode, body),
        Connector::Oecd => parse_oecd(mode, body),
        Connector::Fred => parse_fred(mode, body),
        Connector::Owid => parse_owid(mode, body),
        Connector::Avoindata => parse_avoindata(mode, body, current_cursor),
        Connector::HuggingFace => parse_huggingface(mode, body),
        Connector::Kaggle => parse_kaggle(mode, body, current_cursor),
        Connector::GitHub => parse_github(body, current_cursor),
        Connector::Npm => parse_npm(body, current_cursor),
        Connector::PyPi => parse_pypi(body),
        Connector::HackerNews => parse_hacker_news(body),
        Connector::StackExchange => parse_stack_exchange(body, current_cursor),
        Connector::Reddit => parse_reddit(body),
    }
}

fn parse_statfin(mode: Mode, body: &[u8]) -> Result<DataPage> {
    let v: Value = serde_json::from_slice(body).map_err(|_| "invalid json")?;
    if mode == Mode::Metadata {
        let title = v["title"].as_str().ok_or("invalid response")?.to_string();
        let vars = v["variables"].as_array().ok_or("invalid response")?;
        let mut variables = Vec::new();
        let mut time_range = None;
        for var in vars {
            let code = var["code"].as_str().ok_or("invalid response")?.to_string();
            let text = var["text"].as_str().unwrap_or(&code).to_string();
            let values: Vec<String> = var["values"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|x| x.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default();
            let is_time = var["time"].as_bool().unwrap_or(false)
                || code.eq_ignore_ascii_case("vuosi")
                || code.eq_ignore_ascii_case("time");
            if is_time && !values.is_empty() {
                time_range = Some((values[0].clone(), values[values.len() - 1].clone()));
            }
            variables.push(VariableSpec {
                code,
                text,
                values,
                is_time,
            });
        }
        let meta = TableMetadata {
            id: v["id"].as_str().unwrap_or(&title).to_string(),
            title,
            source: Connector::StatFin,
            variables,
            unit: v["unit"].as_str().map(str::to_string),
            time_range,
            revision: v["updated"].as_str().map(str::to_string),
        };
        return Ok(DataPage {
            connector: Connector::StatFin,
            mode,
            metadata: Some(meta),
            snapshot: None,
            datasets: vec![],
            signals: vec![],
            next_cursor: None,
            total: Some(1),
            complete: true,
        });
    }

    // Download mode: PxWeb JSON `data[]` with `key[]` & `values[]`
    let rows = v["data"].as_array().ok_or("invalid response")?;
    let unit = v["unit"].as_str().map(str::to_string);
    let revision = v["updated"].as_str().map(str::to_string);
    let mut observations = Vec::new();
    for row in rows {
        let keys = row["key"].as_array().ok_or("invalid response")?;
        let vals = row["values"].as_array().ok_or("invalid response")?;
        let mut key_map = BTreeMap::new();
        for (i, k) in keys.iter().enumerate() {
            key_map.insert(format!("d{i}"), k.as_str().unwrap_or("").to_string());
        }
        let val = vals
            .first()
            .map(ObservationValue::from_json)
            .unwrap_or(ObservationValue::Missing {
                marker: "absent".into(),
            });
        observations.push(Observation {
            key: key_map,
            value: val,
            unit: unit.clone(),
            status_flag: row["comment"].as_str().map(str::to_string),
            revision: revision.clone(),
        });
    }
    let meta = TableMetadata {
        id: v["id"].as_str().unwrap_or("statfin").to_string(),
        title: v["title"].as_str().unwrap_or("StatFin").to_string(),
        source: Connector::StatFin,
        variables: vec![],
        unit,
        time_range: None,
        revision,
    };
    let snap = TableSnapshot::build(meta.clone(), observations);
    Ok(DataPage {
        connector: Connector::StatFin,
        mode,
        metadata: Some(meta),
        snapshot: Some(snap),
        datasets: vec![],
        signals: vec![],
        next_cursor: None,
        total: Some(rows.len() as u64),
        complete: true,
    })
}

fn parse_eurostat(mode: Mode, body: &[u8]) -> Result<DataPage> {
    let v: Value = serde_json::from_slice(body).map_err(|_| "invalid json")?;
    let label = v["label"].as_str().ok_or("invalid response")?.to_string();
    let unit = v["extension"]["unit"].as_str().map(str::to_string);
    let revision = v["updated"].as_str().map(str::to_string);
    let mut variables = Vec::new();
    if let Some(dims) = v["dimension"].as_object() {
        for (k, d) in dims {
            let values: Vec<String> = d["category"]["index"]
                .as_object()
                .map(|m| m.keys().cloned().collect())
                .unwrap_or_default();
            variables.push(VariableSpec {
                code: k.clone(),
                text: d["label"].as_str().unwrap_or(k).to_string(),
                values,
                is_time: k.eq_ignore_ascii_case("time"),
            });
        }
    }
    let meta = TableMetadata {
        id: v["extension"]["id"].as_str().unwrap_or(&label).to_string(),
        title: label,
        source: Connector::Eurostat,
        variables,
        unit: unit.clone(),
        time_range: None,
        revision: revision.clone(),
    };
    if mode == Mode::Metadata {
        return Ok(DataPage {
            connector: Connector::Eurostat,
            mode,
            metadata: Some(meta),
            snapshot: None,
            datasets: vec![],
            signals: vec![],
            next_cursor: None,
            total: Some(1),
            complete: true,
        });
    }
    let val_map = v["value"].as_object().ok_or("invalid response")?;
    let statuses = v["status"].as_object();
    let mut observations = Vec::new();
    for (idx, val) in val_map {
        let mut key_map = BTreeMap::new();
        key_map.insert("index".into(), idx.clone());
        let flag = statuses
            .and_then(|s| s.get(idx))
            .and_then(|f| f.as_str())
            .map(str::to_string);
        observations.push(Observation {
            key: key_map,
            value: ObservationValue::from_json(val),
            unit: unit.clone(),
            status_flag: flag,
            revision: revision.clone(),
        });
    }
    let total = observations.len() as u64;
    let snap = TableSnapshot::build(meta.clone(), observations);
    Ok(DataPage {
        connector: Connector::Eurostat,
        mode,
        metadata: Some(meta),
        snapshot: Some(snap),
        datasets: vec![],
        signals: vec![],
        next_cursor: None,
        total: Some(total),
        complete: true,
    })
}

fn parse_world_bank(mode: Mode, body: &[u8]) -> Result<DataPage> {
    let v: Value = serde_json::from_slice(body).map_err(|_| "invalid json")?;
    let arr = v.as_array().ok_or("invalid response")?;
    if arr.len() < 2 {
        return Err("invalid response");
    }
    let header = &arr[0];
    let rows = arr[1].as_array().ok_or("invalid response")?;
    let page = header["page"].as_u64().unwrap_or(1);
    let pages = header["pages"].as_u64().unwrap_or(1);
    let total = header["total"].as_u64();
    let next_cursor = if page < pages {
        Some((page + 1).to_string())
    } else {
        None
    };

    if mode == Mode::Metadata {
        let first = rows.first().ok_or("invalid response")?;
        let meta = TableMetadata {
            id: first["id"].as_str().ok_or("invalid response")?.to_string(),
            title: first["name"].as_str().unwrap_or("").to_string(),
            source: Connector::WorldBank,
            variables: vec![],
            unit: first["unit"]
                .as_str()
                .filter(|s| !s.is_empty())
                .map(str::to_string),
            time_range: None,
            revision: header["lastupdated"].as_str().map(str::to_string),
        };
        let complete = next_cursor.is_none();
        return Ok(DataPage {
            connector: Connector::WorldBank,
            mode,
            metadata: Some(meta),
            snapshot: None,
            datasets: vec![],
            signals: vec![],
            next_cursor,
            total,
            complete,
        });
    }

    let mut observations = Vec::new();
    let mut id = String::from("wb");
    let mut title = String::new();
    for r in rows {
        if let Some(ind_id) = r["indicator"]["id"].as_str() {
            id = ind_id.to_string();
        }
        if let Some(ind_val) = r["indicator"]["value"].as_str() {
            title = ind_val.to_string();
        }
        let mut key_map = BTreeMap::new();
        key_map.insert(
            "country".into(),
            r["country"]["id"].as_str().unwrap_or("").to_string(),
        );
        key_map.insert("date".into(), r["date"].as_str().unwrap_or("").to_string());
        observations.push(Observation {
            key: key_map,
            value: ObservationValue::from_json(&r["value"]),
            unit: r["unit"]
                .as_str()
                .filter(|s| !s.is_empty())
                .map(str::to_string),
            status_flag: r["obs_status"].as_str().map(str::to_string),
            revision: header["lastupdated"].as_str().map(str::to_string),
        });
    }
    let meta = TableMetadata {
        id,
        title,
        source: Connector::WorldBank,
        variables: vec![],
        unit: observations.first().and_then(|o| o.unit.clone()),
        time_range: None,
        revision: header["lastupdated"].as_str().map(str::to_string),
    };
    let snap = TableSnapshot::build(meta.clone(), observations);
    let complete = next_cursor.is_none();
    Ok(DataPage {
        connector: Connector::WorldBank,
        mode,
        metadata: Some(meta),
        snapshot: Some(snap),
        datasets: vec![],
        signals: vec![],
        next_cursor,
        total,
        complete,
    })
}

fn parse_oecd(mode: Mode, body: &[u8]) -> Result<DataPage> {
    let v: Value = serde_json::from_slice(body).map_err(|_| "invalid json")?;
    let data = v.get("data").ok_or("invalid response")?;
    let revision = v["meta"]["prepared"].as_str().map(str::to_string);
    let structure = data.get("structure").ok_or("invalid response")?;
    let title = structure["name"].as_str().unwrap_or("OECD").to_string();
    let unit = structure["attributes"]["series"]
        .as_array()
        .and_then(|a| a.first())
        .and_then(|u| u["values"][0]["name"].as_str())
        .map(str::to_string);
    let meta = TableMetadata {
        id: structure["id"].as_str().unwrap_or(&title).to_string(),
        title,
        source: Connector::Oecd,
        variables: vec![],
        unit: unit.clone(),
        time_range: None,
        revision: revision.clone(),
    };
    if mode == Mode::Metadata {
        return Ok(DataPage {
            connector: Connector::Oecd,
            mode,
            metadata: Some(meta),
            snapshot: None,
            datasets: vec![],
            signals: vec![],
            next_cursor: None,
            total: Some(1),
            complete: true,
        });
    }
    let obs_map = data["dataSets"][0]["observations"]
        .as_object()
        .ok_or("invalid response")?;
    let mut observations = Vec::new();
    for (k, arr) in obs_map {
        let mut key_map = BTreeMap::new();
        key_map.insert("key".into(), k.clone());
        let val = arr
            .as_array()
            .and_then(|a| a.first())
            .map(ObservationValue::from_json)
            .unwrap_or(ObservationValue::Missing {
                marker: "absent".into(),
            });
        observations.push(Observation {
            key: key_map,
            value: val,
            unit: unit.clone(),
            status_flag: None,
            revision: revision.clone(),
        });
    }
    let total = observations.len() as u64;
    let snap = TableSnapshot::build(meta.clone(), observations);
    Ok(DataPage {
        connector: Connector::Oecd,
        mode,
        metadata: Some(meta),
        snapshot: Some(snap),
        datasets: vec![],
        signals: vec![],
        next_cursor: None,
        total: Some(total),
        complete: true,
    })
}

fn parse_fred(mode: Mode, body: &[u8]) -> Result<DataPage> {
    let v: Value = serde_json::from_slice(body).map_err(|_| "invalid json")?;
    if mode == Mode::Metadata {
        let rows = v["seriess"].as_array().ok_or("invalid response")?;
        let first = rows.first().ok_or("invalid response")?;
        let time_range = match (
            first["observation_start"].as_str(),
            first["observation_end"].as_str(),
        ) {
            (Some(s), Some(e)) => Some((s.into(), e.into())),
            _ => None,
        };
        let meta = TableMetadata {
            id: first["id"].as_str().ok_or("invalid response")?.to_string(),
            title: first["title"].as_str().unwrap_or("").to_string(),
            source: Connector::Fred,
            variables: vec![],
            unit: first["units"].as_str().map(str::to_string),
            time_range,
            revision: first["last_updated"].as_str().map(str::to_string),
        };
        return Ok(DataPage {
            connector: Connector::Fred,
            mode,
            metadata: Some(meta),
            snapshot: None,
            datasets: vec![],
            signals: vec![],
            next_cursor: None,
            total: Some(rows.len() as u64),
            complete: true,
        });
    }
    let rows = v["observations"].as_array().ok_or("invalid response")?;
    let rev = v["realtime_end"].as_str().map(str::to_string);
    let mut observations = Vec::new();
    for r in rows {
        let mut key_map = BTreeMap::new();
        key_map.insert("date".into(), r["date"].as_str().unwrap_or("").to_string());
        observations.push(Observation {
            key: key_map,
            value: ObservationValue::from_json(&r["value"]),
            unit: v["units"].as_str().map(str::to_string),
            status_flag: None,
            revision: r["realtime_start"].as_str().map(str::to_string).or_else(|| rev.clone()),
        });
    }
    let meta = TableMetadata {
        id: v["id"].as_str().unwrap_or("fred").to_string(),
        title: "FRED".into(),
        source: Connector::Fred,
        variables: vec![],
        unit: v["units"].as_str().map(str::to_string),
        time_range: None,
        revision: rev,
    };
    let total = observations.len() as u64;
    let snap = TableSnapshot::build(meta.clone(), observations);
    Ok(DataPage {
        connector: Connector::Fred,
        mode,
        metadata: Some(meta),
        snapshot: Some(snap),
        datasets: vec![],
        signals: vec![],
        next_cursor: None,
        total: Some(total),
        complete: true,
    })
}

fn parse_owid(mode: Mode, body: &[u8]) -> Result<DataPage> {
    if mode == Mode::Metadata {
        let v: Value = serde_json::from_slice(body).map_err(|_| "invalid json")?;
        let chart = v.get("chart").ok_or("invalid response")?;
        let title = chart["title"].as_str().ok_or("invalid response")?.to_string();
        let meta = TableMetadata {
            id: v["id"].as_str().unwrap_or(&title).to_string(),
            title,
            source: Connector::Owid,
            variables: vec![],
            unit: v["unit"].as_str().map(str::to_string),
            time_range: None,
            revision: v["lastUpdated"].as_str().map(str::to_string),
        };
        return Ok(DataPage {
            connector: Connector::Owid,
            mode,
            metadata: Some(meta),
            snapshot: None,
            datasets: vec![],
            signals: vec![],
            next_cursor: None,
            total: Some(1),
            complete: true,
        });
    }
    // Simple CSV parser: Entity,Code,Year,Value
    let text = std::str::from_utf8(body).map_err(|_| "encoding")?;
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    let header_line = lines.next().ok_or("invalid response")?;
    let headers: Vec<&str> = header_line.split(',').map(str::trim).collect();
    if headers.len() < 3 {
        return Err("invalid response");
    }
    let mut observations = Vec::new();
    for line in lines {
        let cols: Vec<&str> = line.split(',').map(str::trim).collect();
        if cols.len() < headers.len() {
            return Err("invalid response");
        }
        let mut key_map = BTreeMap::new();
        for i in 0..headers.len() - 1 {
            key_map.insert(headers[i].into(), cols[i].into());
        }
        observations.push(Observation {
            key: key_map,
            value: ObservationValue::from_str_cell(cols[headers.len() - 1]),
            unit: None,
            status_flag: None,
            revision: None,
        });
    }
    let meta = TableMetadata {
        id: headers[headers.len() - 1].into(),
        title: headers[headers.len() - 1].into(),
        source: Connector::Owid,
        variables: vec![],
        unit: None,
        time_range: None,
        revision: None,
    };
    let total = observations.len() as u64;
    let snap = TableSnapshot::build(meta.clone(), observations);
    Ok(DataPage {
        connector: Connector::Owid,
        mode,
        metadata: Some(meta),
        snapshot: Some(snap),
        datasets: vec![],
        signals: vec![],
        next_cursor: None,
        total: Some(total),
        complete: true,
    })
}

fn parse_avoindata(mode: Mode, body: &[u8], current_cursor: Option<&str>) -> Result<DataPage> {
    let v: Value = serde_json::from_slice(body).map_err(|_| "invalid json")?;
    if v["success"] != true {
        return Err("invalid response");
    }
    let res = v.get("result").ok_or("invalid response")?;
    if mode == Mode::Metadata {
        let rows = res["results"].as_array().ok_or("invalid response")?;
        let total = res["count"].as_u64();
        let start: u64 = current_cursor.and_then(|c| c.parse().ok()).unwrap_or(0);
        let datasets: Vec<DatasetItem> = rows
            .iter()
            .filter_map(|r| {
                Some(DatasetItem {
                    id: r["id"].as_str()?.to_string(),
                    title: r["title"].as_str().unwrap_or("").to_string(),
                    source: Connector::Avoindata,
                    license: r["license_id"].as_str().map(str::to_string),
                    updated: r["metadata_modified"].as_str().map(str::to_string),
                    resource_count: r["resources"].as_array().map(|a| a.len()).unwrap_or(0),
                    url: r["url"].as_str().and_then(safe_https_url),
                })
            })
            .collect();
        let next_start = start + datasets.len() as u64;
        let next_cursor = match total {
            Some(t) if next_start < t && !datasets.is_empty() => Some(next_start.to_string()),
            _ => None,
        };
        let complete = next_cursor.is_none();
        return Ok(DataPage {
            connector: Connector::Avoindata,
            mode,
            metadata: None,
            snapshot: None,
            datasets,
            signals: vec![],
            next_cursor,
            total,
            complete,
        });
    }
    let item = DatasetItem {
        id: res["id"].as_str().ok_or("invalid response")?.to_string(),
        title: res["title"].as_str().unwrap_or("").to_string(),
        source: Connector::Avoindata,
        license: res["license_id"].as_str().map(str::to_string),
        updated: res["metadata_modified"].as_str().map(str::to_string),
        resource_count: res["resources"].as_array().map(|a| a.len()).unwrap_or(0),
        url: res["resources"][0]["url"].as_str().and_then(safe_https_url),
    };
    Ok(DataPage {
        connector: Connector::Avoindata,
        mode,
        metadata: None,
        snapshot: None,
        datasets: vec![item],
        signals: vec![],
        next_cursor: None,
        total: Some(1),
        complete: true,
    })
}

fn parse_huggingface(mode: Mode, body: &[u8]) -> Result<DataPage> {
    let v: Value = serde_json::from_slice(body).map_err(|_| "invalid json")?;
    let rows = if let Some(arr) = v.as_array() {
        arr.as_slice()
    } else if v.get("id").is_some() {
        std::slice::from_ref(&v)
    } else {
        return Err("invalid response");
    };
    let mut datasets = Vec::new();
    for r in rows {
        let id = r["id"].as_str().ok_or("invalid response")?.to_string();
        datasets.push(DatasetItem {
            title: id.clone(),
            url: Some(format!("https://huggingface.co/datasets/{id}")),
            id,
            source: Connector::HuggingFace,
            license: r["cardData"]["license"].as_str().map(str::to_string),
            updated: r["lastModified"].as_str().map(str::to_string),
            resource_count: r["siblings"].as_array().map(|a| a.len()).unwrap_or(0),
        });
    }
    let total = datasets.len() as u64;
    Ok(DataPage {
        connector: Connector::HuggingFace,
        mode,
        metadata: None,
        snapshot: None,
        datasets,
        signals: vec![],
        next_cursor: None,
        total: Some(total),
        complete: true,
    })
}

fn parse_kaggle(mode: Mode, body: &[u8], _current_cursor: Option<&str>) -> Result<DataPage> {
    let v: Value = serde_json::from_slice(body).map_err(|_| "invalid json")?;
    let rows = if let Some(arr) = v.as_array() {
        arr.as_slice()
    } else if v.get("ref").is_some() {
        std::slice::from_ref(&v)
    } else {
        return Err("invalid response");
    };
    let mut datasets = Vec::new();
    for r in rows {
        let r_id = r["ref"].as_str().ok_or("invalid response")?.to_string();
        datasets.push(DatasetItem {
            title: r["title"].as_str().unwrap_or(&r_id).to_string(),
            url: Some(format!("https://www.kaggle.com/datasets/{r_id}")),
            id: r_id,
            source: Connector::Kaggle,
            license: r["licenseName"].as_str().map(str::to_string),
            updated: r["lastUpdated"].as_str().map(str::to_string),
            resource_count: r["files"].as_array().map(|a| a.len()).unwrap_or(0),
        });
    }
    let total = datasets.len() as u64;
    Ok(DataPage {
        connector: Connector::Kaggle,
        mode,
        metadata: None,
        snapshot: None,
        datasets,
        signals: vec![],
        next_cursor: None,
        total: Some(total),
        complete: true,
    })
}

// Market parsers: retain identifiers & aggregates ONLY, strictly drop PII (user/author/email/owner).

fn parse_github(body: &[u8], current_cursor: Option<&str>) -> Result<DataPage> {
    let v: Value = serde_json::from_slice(body).map_err(|_| "invalid json")?;
    let items = v["items"].as_array().ok_or("invalid response")?;
    let total = v["total_count"].as_u64();
    let page: u64 = current_cursor.and_then(|c| c.parse().ok()).unwrap_or(1);
    let mut signals = Vec::new();
    for item in items {
        let id = item["full_name"]
            .as_str()
            .map(|s| format!("gh:{s}"))
            .or_else(|| item["id"].as_u64().map(|n| format!("gh:{n}")))
            .ok_or("invalid response")?;
        let is_issue = item.get("state").is_some() || item.get("pull_request").is_some();
        let kind = if is_issue {
            SignalKind::ProblemObservation
        } else {
            SignalKind::VendorClaim
        };
        let mut metrics = BTreeMap::new();
        for (src_k, dst_k) in [
            ("stargazers_count", "stars"),
            ("forks_count", "forks"),
            ("open_issues_count", "open_issues"),
            ("comments", "comments"),
        ] {
            if let Some(n) = item[src_k].as_u64() {
                metrics.insert(dst_k.into(), n);
            }
        }
        let summary = item["title"]
            .as_str()
            .or_else(|| item["description"].as_str())
            .unwrap_or("")
            .to_string();
        signals.push(MarketSignal {
            id,
            source: Connector::GitHub,
            kind,
            summary,
            metrics,
            created_at: item["updated_at"]
                .as_str()
                .or_else(|| item["created_at"].as_str())
                .map(str::to_string),
            url: item["html_url"].as_str().and_then(safe_https_url),
        });
    }
    let next_cursor = match total {
        Some(t) if page * 25 < t && !signals.is_empty() => Some((page + 1).to_string()),
        _ => None,
    };
    let complete = next_cursor.is_none();
    Ok(DataPage {
        connector: Connector::GitHub,
        mode: Mode::Metadata,
        metadata: None,
        snapshot: None,
        datasets: vec![],
        signals,
        next_cursor,
        total,
        complete,
    })
}

fn parse_npm(body: &[u8], current_cursor: Option<&str>) -> Result<DataPage> {
    let v: Value = serde_json::from_slice(body).map_err(|_| "invalid json")?;
    let objects = v["objects"].as_array().ok_or("invalid response")?;
    let total = v["total"].as_u64();
    let from: u64 = current_cursor.and_then(|c| c.parse().ok()).unwrap_or(0);
    let mut signals = Vec::new();
    for obj in objects {
        let pkg = obj.get("package").ok_or("invalid response")?;
        let name = pkg["name"].as_str().ok_or("invalid response")?;
        let mut metrics = BTreeMap::new();
        if let Some(d) = obj["score"]["detail"]["popularity"].as_f64() {
            metrics.insert("popularity_bp".into(), (d * 10000.0) as u64);
        }
        signals.push(MarketSignal {
            id: format!("npm:{name}"),
            source: Connector::Npm,
            kind: SignalKind::VendorClaim,
            summary: pkg["description"].as_str().unwrap_or("").to_string(),
            metrics,
            created_at: pkg["date"].as_str().map(str::to_string),
            url: pkg["links"]["npm"].as_str().and_then(safe_https_url),
        });
    }
    let next_from = from + signals.len() as u64;
    let next_cursor = match total {
        Some(t) if next_from < t && !signals.is_empty() => Some(next_from.to_string()),
        _ => None,
    };
    let complete = next_cursor.is_none();
    Ok(DataPage {
        connector: Connector::Npm,
        mode: Mode::Metadata,
        metadata: None,
        snapshot: None,
        datasets: vec![],
        signals,
        next_cursor,
        total,
        complete,
    })
}

fn parse_pypi(body: &[u8]) -> Result<DataPage> {
    let v: Value = serde_json::from_slice(body).map_err(|_| "invalid json")?;
    let info = v.get("info").ok_or("invalid response")?;
    let name = info["name"].as_str().ok_or("invalid response")?;
    let version = info["version"].as_str().unwrap_or("");
    let mut metrics = BTreeMap::new();
    if let Some(rels) = v["releases"].as_object() {
        metrics.insert("releases".into(), rels.len() as u64);
    }
    let sig = MarketSignal {
        id: format!("pypi:{name}@{version}"),
        source: Connector::PyPi,
        kind: SignalKind::VendorClaim,
        summary: info["summary"].as_str().unwrap_or("").to_string(),
        metrics,
        created_at: None,
        url: info["project_url"].as_str().and_then(safe_https_url),
    };
    Ok(DataPage {
        connector: Connector::PyPi,
        mode: Mode::Metadata,
        metadata: None,
        snapshot: None,
        datasets: vec![],
        signals: vec![sig],
        next_cursor: None,
        total: Some(1),
        complete: true,
    })
}

fn parse_hacker_news(body: &[u8]) -> Result<DataPage> {
    let v: Value = serde_json::from_slice(body).map_err(|_| "invalid json")?;
    let hits = v["hits"].as_array().ok_or("invalid response")?;
    let total = v["nbHits"].as_u64();
    let page = v["page"].as_u64().unwrap_or(0);
    let nb_pages = v["nbPages"].as_u64().unwrap_or(1);
    let mut signals = Vec::new();
    for h in hits {
        let oid = h["objectID"].as_str().ok_or("invalid response")?;
        let mut metrics = BTreeMap::new();
        if let Some(p) = h["points"].as_u64() {
            metrics.insert("points".into(), p);
        }
        if let Some(c) = h["num_comments"].as_u64() {
            metrics.insert("comments".into(), c);
        }
        signals.push(MarketSignal {
            id: format!("hn:{oid}"),
            source: Connector::HackerNews,
            kind: SignalKind::ProblemObservation,
            summary: h["title"].as_str().unwrap_or("").to_string(),
            metrics,
            created_at: h["created_at"].as_str().map(str::to_string),
            url: Some(format!("https://news.ycombinator.com/item?id={oid}")),
        });
    }
    let next_cursor = if page + 1 < nb_pages && !signals.is_empty() {
        Some((page + 1).to_string())
    } else {
        None
    };
    let complete = next_cursor.is_none();
    Ok(DataPage {
        connector: Connector::HackerNews,
        mode: Mode::Metadata,
        metadata: None,
        snapshot: None,
        datasets: vec![],
        signals,
        next_cursor,
        total,
        complete,
    })
}

fn parse_stack_exchange(body: &[u8], current_cursor: Option<&str>) -> Result<DataPage> {
    let v: Value = serde_json::from_slice(body).map_err(|_| "invalid json")?;
    let items = v["items"].as_array().ok_or("invalid response")?;
    let total = v["total"].as_u64();
    let has_more = v["has_more"].as_bool().unwrap_or(false);
    let page: u64 = current_cursor.and_then(|c| c.parse().ok()).unwrap_or(1);
    let mut signals = Vec::new();
    for item in items {
        let qid = item["question_id"].as_u64().ok_or("invalid response")?;
        let mut metrics = BTreeMap::new();
        for (src_k, dst_k) in [
            ("score", "score"),
            ("answer_count", "answers"),
            ("view_count", "views"),
        ] {
            if let Some(n) = item[src_k].as_u64() {
                metrics.insert(dst_k.into(), n);
            }
        }
        signals.push(MarketSignal {
            id: format!("se:{qid}"),
            source: Connector::StackExchange,
            kind: SignalKind::ProblemObservation,
            summary: item["title"].as_str().unwrap_or("").to_string(),
            metrics,
            created_at: item["creation_date"].as_i64().map(|t| t.to_string()),
            url: item["link"].as_str().and_then(safe_https_url),
        });
    }
    let next_cursor = if has_more && !signals.is_empty() {
        Some((page + 1).to_string())
    } else {
        None
    };
    let complete = next_cursor.is_none();
    Ok(DataPage {
        connector: Connector::StackExchange,
        mode: Mode::Metadata,
        metadata: None,
        snapshot: None,
        datasets: vec![],
        signals,
        next_cursor,
        total,
        complete,
    })
}

fn parse_reddit(body: &[u8]) -> Result<DataPage> {
    let v: Value = serde_json::from_slice(body).map_err(|_| "invalid json")?;
    let children = v["data"]["children"].as_array().ok_or("invalid response")?;
    let next_cursor = v["data"]["after"]
        .as_str()
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let mut signals = Vec::new();
    for ch in children {
        let d = ch.get("data").ok_or("invalid response")?;
        let id = d["id"].as_str().ok_or("invalid response")?;
        let mut metrics = BTreeMap::new();
        if let Some(s) = d["score"].as_u64() {
            metrics.insert("score".into(), s);
        }
        if let Some(c) = d["num_comments"].as_u64() {
            metrics.insert("comments".into(), c);
        }
        signals.push(MarketSignal {
            id: format!("reddit:{id}"),
            source: Connector::Reddit,
            kind: SignalKind::ProblemObservation,
            summary: d["title"].as_str().unwrap_or("").to_string(),
            metrics,
            created_at: d["created_utc"].as_f64().map(|t| (t as u64).to_string()),
            url: d["permalink"]
                .as_str()
                .map(|p| format!("https://www.reddit.com{p}"))
                .and_then(|u| safe_https_url(&u)),
        });
    }
    let total = Some(signals.len() as u64);
    let complete = next_cursor.is_none();
    Ok(DataPage {
        connector: Connector::Reddit,
        mode: Mode::Metadata,
        metadata: None,
        snapshot: None,
        datasets: vec![],
        signals,
        next_cursor,
        total,
        complete,
    })
}

/// Paginate a data/market connector and fail immediately on repeated cursors.
pub fn paginate<F>(
    _connector: Connector,
    initial_cursor: Option<&str>,
    cancelled: &AtomicBool,
    mut fetch_page: F,
) -> Result<Vec<DataPage>>
where
    F: FnMut(Option<&str>) -> Result<DataPage>,
{
    let mut cursor = initial_cursor.map(str::to_string);
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut pages = Vec::new();
    loop {
        if cancelled.load(Ordering::Acquire) {
            return Err("cancelled");
        }
        if let Some(ref c) = cursor {
            if !seen.insert(c.clone()) {
                return Err("repeated cursor");
            }
        }
        let pg = fetch_page(cursor.as_deref())?;
        let next = pg.next_cursor.clone();
        pages.push(pg);
        match next {
            None => break,
            Some(n) if seen.contains(&n) => return Err("repeated cursor"),
            Some(n) => cursor = Some(n),
        }
    }
    Ok(pages)
}

pub fn fetch_page(
    connector: Connector,
    mode: Mode,
    query: &str,
    cursor: Option<&str>,
    auth: AuthOptions<'_>,
    cancelled: &AtomicBool,
) -> Result<DataPage> {
    let url = build_request(connector, mode, query, cursor, auth)?;
    let (_, _, bytes) = hexel_policy::fetch(url, cancelled)?;
    parse_response(connector, mode, 200, &bytes, cursor)
}
