//! Retracted publications. The state of the publications read is checked from Crossref before
//! writing, so that the report is not based on a study that its publisher has withdrawn.
//!
//! The absence of a notice does not prove a publication to be free of errors, and the report says so.
use super::*;

/// The publication has a notice in Crossref.
pub(super) struct Mark {
    pub url: String,
    title: String,
    status: String,
    date: String,
    notice: Option<String>,
    /// The user gave the page themselves, so it is not left out.
    given: bool,
}
impl Mark {
    fn pulled(&self) -> bool {
        matches!(self.status.as_str(), "retraction" | "withdrawal")
    }
    /// The information of a retracted publication is not used unless the user gave the page themselves.
    pub fn unusable(&self) -> bool {
        self.pulled() && !self.given
    }
    pub fn label(&self, l: Lang) -> String {
        let what = match self.status.as_str() {
            "retraction" => l.pick("vedetty takaisin", "retracted"),
            "withdrawal" => l.pick("poistettu julkaisusta", "withdrawn"),
            "expression_of_concern" => l.pick("julkaisija on ilmaissut epäilyn", "the publisher has expressed concern"),
            _ => l.pick("julkaisua on korjattu", "a correction to the publication was issued"),
        };
        format!("{what} {}", self.date).trim_end().into()
    }
}
/// The section of the report that names the retracted sources.
pub(super) fn section(marks: &[Mark], l: Lang) -> String {
    let pulled: Vec<_> = marks.iter().filter(|m| m.pulled()).collect();
    if pulled.is_empty() {
        return String::new();
    }
    let mut out = String::from(l.pick("\n## Takaisinvedetyt lähteet\n\nNämä julkaisut on peruttu, joten niihin ei pidä luottaa. Niiden tietoja ei käytetty raportissa, ellei toisin mainita.\n\n", "\n## Retracted sources\n\nThese publications have been retracted and should not be relied on. Their information was not used in the report unless stated otherwise.\n\n"));
    for m in pulled {
        out.push_str(&format!("- <{}> · {} · {}", m.url, clip(&m.title, 200).replace('<', "&lt;"), m.label(l)));
        if let Some(d) = &m.notice {
            out.push_str(&say!(l, " · ilmoitus: <https://doi.org/{}>", " · notice: <https://doi.org/{}>", d.replace(['<', '>'], "")));
        }
        out.push_str(if m.given { l.pick(" · Annoit lähteen itse, joten sen tiedot ovat mukana.\n", " · You gave the source yourself, so its information is included.\n") } else { "\n" });
    }
    out
}

impl Controller {
    /// The DOI of a page that was read: the page's own metadata, the address or the result of the publication search.
    pub(super) fn publication(&self, id: &str, hint: &str, page: &CachedPage) -> Result<Option<String>> {
        let first = page.fragments.first().map_or("", |(_, t)| t.as_str());
        if let Some(d) = hexel_tools::science::page_doi(&page.url, page.doi.as_deref(), first).or_else(|| hexel_tools::science::page_doi(hint, None, "")) {
            return Ok(Some(d));
        }
        let goal = self.get(id)?.goal_rev;
        Ok(self.db.kept(id, goal, "doi")?.into_iter().find(|(k, _)| k == hint).and_then(|(_, v)| v.as_str().map(str::to_string)))
    }
    /// The source pages of the notes whose DOI is known. A refined study also uses the notes of earlier
    /// scopes, so their pages are included.
    fn publications(&self, id: &str) -> Result<Vec<(String, Value)>> {
        let mut open: BTreeSet<String> = self.notes(id)?.into_iter().map(|n| n.source.url).collect();
        let mut out = vec![];
        for goal in (1..=self.get(id)?.goal_rev).rev() {
            for (hint, page) in self.db.kept(id, goal, "page")? {
                if page["doi"].is_string() && open.remove(page["url"].as_str().unwrap_or("")) {
                    out.push((hint, page));
                }
            }
        }
        Ok(out)
    }
    /// Asks the state of new publications. A failure of the service is recorded, and it does not stop the report.
    pub(super) fn screen<S: Services>(&mut self, id: &str, epoch: u64, t: &Terms, s: &S, clock: &impl Fn() -> u64) -> Result<()> {
        if !t.uses(Feed::Retractions) {
            return Ok(());
        }
        let goal = self.get(id)?.goal_rev;
        let known: BTreeSet<String> = self.db.kept(id, goal, "notice")?.into_iter().filter(|(_, v)| v["status"] != "failed").map(|(k, _)| k).collect();
        let dois: BTreeSet<String> = self.publications(id)?.into_iter().filter_map(|(_, v)| v["doi"].as_str().map(str::to_string)).filter(|d| !known.contains(d)).collect();
        if dois.is_empty() {
            return Ok(());
        }
        let mut service = s.clone();
        // A service that does not respond is not waited for separately at every publication.
        let mut misses = 0;
        for (i, doi) in dois.iter().enumerate() {
            if i % 10 == 0 {
                self.progress(id, epoch, &say!(t.lang, "Tarkistetaan, onko lähteitä vedetty takaisin · {}/{}", "Checking whether sources have been retracted · {}/{}", i + 1, dois.len()), clock())?;
            }
            let found = if misses < 2 { service.notice(doi) } else { Err("skipped") };
            misses = if found.is_err() { misses + 1 } else { 0 };
            let entry = match found {
                Err(_) => json!({"status":"failed"}),
                Ok(Notice::Unknown) => json!({"status":"unknown"}),
                Ok(Notice::Clear) => json!({"status":"none"}),
                Ok(Notice::Marked(r)) => json!({"status":r.kind.as_str(),"date":r.date.as_deref().map(|d| d.chars().take(10).collect::<String>()),"notice":r.notice_doi}),
            };
            self.db.keep(id, epoch, "notice", doi, &entry)?;
        }
        Ok(())
    }
    /// The sources read that have a retraction, concern or correction notice.
    pub(super) fn marks(&self, id: &str) -> Result<Vec<Mark>> {
        let goal = self.get(id)?.goal_rev;
        let known: BTreeMap<String, Value> = self.db.kept(id, goal, "notice")?.into_iter().filter(|(_, v)| !matches!(v["status"].as_str(), Some("none" | "unknown" | "failed") | None)).collect();
        if known.is_empty() {
            return Ok(vec![]);
        }
        let links = self.terms(id)?.link_urls()?;
        Ok(self
            .publications(id)?
            .into_iter()
            .filter_map(|(hint, p)| {
                let v = known.get(p["doi"].as_str()?)?;
                let of = |v: &Value| v.as_str().unwrap_or("").to_string();
                Some(Mark { given: links.contains(&hint), url: of(&p["url"]), title: of(&p["title"]), status: of(&v["status"]), date: of(&v["date"]), notice: v["notice"].as_str().map(str::to_string) })
            })
            .collect())
    }
    /// What is told about the check in the method section of the report.
    pub(super) fn screening(&self, id: &str) -> Result<String> {
        let l = self.lang(id);
        let goal = self.get(id)?.goal_rev;
        let all = self.db.kept(id, goal, "notice")?;
        let count = |s: &str| all.iter().filter(|(_, v)| v["status"] == s).count();
        let (failed, unknown) = (count("failed"), count("unknown"));
        if all.is_empty() {
            return Ok(String::new());
        }
        if failed > 0 {
            return Ok(l.pick(" Takaisinvetoja ei voitu tarkistaa kaikilta julkaisuilta, koska Crossref ei vastannut.", " Retractions could not be checked for all publications because Crossref did not respond.").into());
        }
        let missing = match unknown {
            0 => String::new(),
            n => say!(l, ", {} ei löytynyt sieltä", ", {} not found there", count_label(n, l.pick("julkaisua", "publication"), l.pick("julkaisua", "publications"))),
        };
        Ok(say!(l, " Takaisinvedot tarkistettiin Crossref-tietokannasta {}{missing}. Merkinnän puuttuminen ei takaa, että julkaisu on virheetön.", " Retractions were checked in the Crossref database for {}{missing}. The absence of a mark does not guarantee that a publication is free of errors.", count_label(all.len() - unknown, l.pick("julkaisulta", "publication"), l.pick("julkaisulta", "publications"))))
    }
    /// The notes on which the report may be based. A retracted source is left out, and a theme that rested
    /// on it gets another source or is reopened.
    pub(super) fn usable_notes(&mut self, id: &str, t: &Terms, clock: &impl Fn() -> u64) -> Result<Vec<Note>> {
        let mut notes = self.notes(id)?;
        let marks = self.marks(id)?;
        if marks.is_empty() {
            return Ok(notes);
        }
        for n in &mut notes {
            n.notice = marks.iter().find(|m| m.url == n.source.url).map(|m| m.label(t.lang));
        }
        let pulled: BTreeMap<&str, &Mark> = marks.iter().filter(|m| m.pulled() && !m.given).map(|m| (m.url.as_str(), m)).collect();
        notes.retain(|n| !pulled.contains_key(n.source.url.as_str()));
        let run = self.get(id)?;
        let Some(mut graph) = run.graph.clone().filter(|_| run.accepts_work() && !pulled.is_empty()) else {
            return Ok(notes);
        };
        let mut touched = false;
        for (theme, versions) in &mut graph.nodes {
            let Some(node) = versions.last_mut() else { continue };
            let Some(mark) = node.checks.iter().find_map(|e| pulled.get(e.source.url.as_str())) else { continue };
            if let Some(n) = notes.iter().find(|n| n.theme == *theme && n.support == Support::Direct) {
                versions.push(supported(n, &t.roles["reviewer"], t.lang));
                touched = true;
            } else if !node.checks.iter().any(|e| e.result.support == Support::Contradiction) {
                let url = mark.notice.as_ref().map_or_else(|| mark.url.clone(), |d| format!("https://doi.org/{d}"));
                let reason = say!(t.lang, "Lähde on {}", "The source has been {}", mark.label(t.lang));
                node.checks.push(Edge {
                    source: Locator { url, version: format!("{:x}", Sha256::digest(reason.as_bytes())), paragraph: 1 },
                    result: Verdict { support: Support::Contradiction, reason },
                    reviewer: "science:crossref".into(),
                    prompt_hash: format!("{:x}", Sha256::digest(t.lang.pick(CHECKER, CHECKER_EN).as_bytes())),
                });
                touched = true;
            }
        }
        if touched {
            self.record_graph_as(id, &run, graph, false, Some(t.lang.pick("Takaisinvedetyn lähteen tiedot jätettiin pois", "The information from a retracted source was left out").into()), clock())?;
        }
        Ok(notes)
    }
}
