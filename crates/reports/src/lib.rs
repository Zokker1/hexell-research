mod docx;
pub mod export;
mod font;
mod pdf;
pub mod picture;
pub mod text;
use hexel_core::{
    quality::{Locator, Status, Support},
    say, Lang, Phase, Run,
};
use std::collections::BTreeMap;
/// A long report begins with this heading and contains its own chapters; any other summary is wrapped under it.
pub const LONG_REPORT: &str = "## Yhteenveto ja päätelmät";
const LONG_REPORT_EN: &str = "## Summary and conclusions";
/// The beginning of a summary or new version made of given pages.
const DIGEST_REPORT: &str = "## Lyhyesti";
const DIGEST_REPORT_EN: &str = "## In brief";
/// In place of the list of sources in a report made without sources.
const CLAIMS: &str = "Päättelyn väitteet";
const CLAIMS_EN: &str = "Claims of the reasoning";
pub fn long_report(l: Lang) -> &'static str {
    l.pick(LONG_REPORT, LONG_REPORT_EN)
}
pub fn digest_report(l: Lang) -> &'static str {
    l.pick(DIGEST_REPORT, DIGEST_REPORT_EN)
}
pub fn claims(l: Lang) -> &'static str {
    l.pick(CLAIMS, CLAIMS_EN)
}
/// The part whose numbered items the references [n] of the text point to.
pub(crate) fn cited_part(heading: &str) -> bool {
    ["Lähdeluettelo", "Sources", CLAIMS, CLAIMS_EN].contains(&heading)
}
/// The table of contents, whose items lead to the chapters.
pub(crate) fn contents_part(heading: &str) -> bool {
    ["Sisällys", "Contents"].contains(&heading)
}
#[derive(Clone, Debug, PartialEq)]
pub struct Section {
    pub heading: String,
    pub claim: String,
    pub version: usize,
    pub citations: Vec<String>,
    pub sources: Vec<(Locator, String, String)>,
    pub open: bool,
    /// Additional sources: (claim, source, kind of support, justification).
    pub notes: Vec<(String, Locator, String, String)>,
}
pub struct Report {
    pub order: Vec<String>,
    /// The short title: given by the model or the beginning of the question.
    pub title: String,
    pub objective: String,
    pub revision: u64,
    pub goal: u64,
    pub partial: bool,
    pub sections: BTreeMap<String, Section>,
    /// The summary and conclusions of the Writer model (Markdown, the list of sources added in code).
    pub synthesis: Option<String>,
    /// The illustrations attached to the text in order of appearance.
    pub pictures: Vec<picture::Picture>,
    /// Made without sources by the user's choice.
    pub unsourced: bool,
    /// The language of the study: all the fixed texts of the report.
    pub lang: Lang,
}
fn kind_label(s: &Support, l: Lang) -> &'static str {
    match s {
        Support::Direct => l.pick("Tuki", "Supports"),
        Support::Partial => l.pick("Osittainen", "Partly supports"),
        Support::Contradiction => l.pick("Vastanäyttö", "Contradicts"),
        Support::None => l.pick("Ei tukea", "No support"),
    }
}
fn plain(s: &str) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .flat_map(|ch| {
            if "\\`*{}[]<>_()#!|~&".contains(ch) {
                vec!['\\', ch]
            } else {
                vec![ch]
            }
        })
        .collect()
}
impl Report {
    /// A note at the beginning of the report: what the text has been made of.
    pub fn origin_note(&self) -> &'static str {
        if self.unsourced {
            self.lang.pick(
                "Tämä raportti on tehty ilman lähteitä. Tekoäly kirjoitti sen omasta tiedostaan ja päättelystään, joten tarkista tärkeät asiat ennen kuin toimit niiden mukaan.",
                "This report was made without sources. An AI wrote it from its own knowledge and reasoning, so check important matters before you act on them.",
            )
        } else {
            self.lang.pick(
                "Raportin on kirjoittanut tekoäly lähteistä kerätystä tiedosta. Päätelmät ovat mallin tulkintaa.",
                "This report was written by an AI from information collected from sources. The conclusions are the model\'s interpretation.",
            )
        }
    }
    /// The heading of the part by theme.
    pub fn themes_title(&self) -> &'static str {
        if self.unsourced { self.lang.pick("Teemojen päätelmät", "Conclusions by theme") } else { self.lang.pick("Teemojen päälähteet", "Main sources by theme") }
    }
    pub fn from_run(run: &Run) -> Result<Self, &'static str> {
        let unsourced = run.graph.as_ref().is_some_and(|g| g.unsourced);
        let l = run.lang;
        let mut sections = BTreeMap::new();
        if let Some(graph) = &run.graph {
            if graph.goal_rev != run.goal_rev {
                return Err("stale plan");
            }
            let states = graph.statuses()?;
            for (id, c) in &graph.criteria {
                let history = graph
                    .nodes
                    .get(id)
                    .map(|v| v.as_slice())
                    .unwrap_or_default();
                let open = states[id] != Status::Supported;
                let mut citations = vec![];
                let mut sources = vec![];
                // Work done without sources has no passages of sources, and the checker's assessment is not shown as one.
                if let Some(node) = history.last().filter(|_| !unsourced) {
                    for edge in &node.checks {
                        let loc = &edge.source;
                        if !loc.url.starts_with("https://")
                            || loc.paragraph == 0
                            || loc.version.len() != 64
                        {
                            return Err("invalid citation");
                        }
                        let kind = kind_label(&edge.result.support, l);
                        sources.push((loc.clone(), kind.into(), edge.result.reason.clone()));
                        citations.push(say!(
                            l,
                            "{} · <{}> · kappale {} · SHA-256 `{}` · {}",
                            "{} · <{}> · paragraph {} · SHA-256 `{}` · {}",
                            kind,
                            loc.url,
                            loc.paragraph,
                            loc.version,
                            plain(&edge.result.reason)
                        ));
                    }
                }
                let claim = if open {
                    say!(l, "Avoin · {} · {}", "Open · {} · {}", c.impact, c.test)
                } else {
                    if citations.is_empty() && !unsourced {
                        return Err("missing citation");
                    }
                    history
                        .last()
                        .and_then(|n| n.claim.as_ref())
                        .ok_or("missing claim")?
                        .text
                        .clone()
                };
                let mut notes = vec![];
                for node in graph.notes.get(id).into_iter().flatten() {
                    let Some(text) = node.claim.as_ref().map(|c| c.text.clone()) else { continue };
                    for edge in &node.checks {
                        if edge.source.url.starts_with("https://") && edge.source.paragraph > 0 {
                            notes.push((text.clone(), edge.source.clone(), kind_label(&edge.result.support, l).to_string(), edge.result.reason.clone()));
                        }
                    }
                }
                sections.insert(
                    id.clone(),
                    Section {
                        heading: c.question.clone(),
                        claim,
                        version: history.len(),
                        citations,
                        sources,
                        open,
                        notes,
                    },
                );
            }
        } else {
            for q in &run.questions {
                sections.insert(
                    q.clone(),
                    Section {
                        heading: q.clone(),
                        claim: l.pick("Avoin kysymys", "Open question").into(),
                        version: 0,
                        citations: vec![],
                        sources: vec![],
                        open: true,
                        notes: vec![],
                    },
                );
            }
        }
        let mut order = run
            .graph
            .as_ref()
            .map(|g| g.order.clone())
            .unwrap_or_default();
        for key in sections.keys() {
            if !order.contains(key) {
                order.push(key.clone())
            }
        }
        Ok(Self {
            order,
            title: run
                .graph
                .as_ref()
                .and_then(|g| g.title.clone())
                .unwrap_or_else(|| text::short_title(&run.objective)),
            objective: run.objective.clone(),
            revision: run.rev,
            goal: run.goal_rev,
            partial: run.phase != Phase::Completed || run.graph.is_none(),
            sections,
            synthesis: run.graph.as_ref().and_then(|g| g.synthesis.clone()),
            pictures: vec![],
            unsourced,
            lang: l,
        })
    }
    pub fn changes(&self, older: &Self) -> std::collections::BTreeSet<String> {
        self.sections
            .keys()
            .chain(older.sections.keys())
            .filter(|k| self.sections.get(*k) != older.sections.get(*k))
            .cloned()
            .collect()
    }
    /// The report written chapter by chapter, if the study was made as deep research.
    pub fn long_report(&self) -> Option<&str> {
        self.synthesis
            .as_deref()
            .filter(|t| [LONG_REPORT, LONG_REPORT_EN, DIGEST_REPORT, DIGEST_REPORT_EN].iter().any(|h| t.starts_with(h)))
    }
    /// The kind of the report under the title.
    pub(crate) fn kind(&self) -> &'static str {
        if self.partial { self.lang.pick("Väliraportti", "Interim report") } else { self.lang.pick("Tutkimusraportti", "Research report") }
    }
    pub fn markdown(&self) -> String {
        let l = self.lang;
        let mut out = say!(
            l,
            "# {}\n\n{} · tavoite {} · versio {}\n",
            "# {}\n\n{} · goal {} · version {}\n",
            plain(&self.title),
            self.kind(),
            self.goal,
            self.revision
        );
        if self.title != self.objective {
            out.push_str(&say!(l, "\n**Tutkimuskysymys:** {}\n", "\n**Research question:** {}\n", plain(&self.objective)));
        }
        if let Some(text) = self.long_report() {
            let mark = if self.unsourced { "**" } else { "*" };
            out.push_str(&format!("\n{mark}{}{mark}\n\n", self.origin_note()));
            out.push_str(text.trim());
            out.push_str(&format!("\n\n---\n\n# {}\n", self.themes_title()));
        } else if let Some(text) = &self.synthesis {
            out.push_str(l.pick(
                "\n## Yhteenveto ja päätelmät\n\n*Kirjoittaja-mallin laatima synteesi alla olevasta tarkistetusta näytöstä. Johtopäätökset ovat mallin tulkintaa, eivät tarkistettuja väitteitä.*\n\n",
                "\n## Summary and conclusions\n\n*A synthesis written by the writer model from the checked evidence below. The conclusions are the model\'s interpretation, not checked claims.*\n\n",
            ));
            // The headings of the summary one level lower, so that the structure stays intact.
            for line in text.trim().lines() {
                if line.starts_with('#') {
                    out.push('#');
                }
                out.push_str(line);
                out.push('\n');
            }
            out.push_str(l.pick("\n---\n\n# Tarkistettu näyttö osakysymyksittäin\n", "\n---\n\n# Checked evidence by subquestion\n"));
        }
        for section in self.order.iter().filter_map(|k| self.sections.get(k)) {
            out.push_str(&format!(
                "\n## {} · v{}\n\n{}\n\n",
                plain(&section.heading),
                section.version,
                plain(&section.claim)
            ));
            for source in &section.citations {
                out.push_str(&format!("- {source}\n"))
            }
            if !section.notes.is_empty() {
                out.push_str(l.pick("\n**Lisälähteet**\n\n", "\n**Further sources**\n\n"));
                for (claim, loc, kind, reason) in &section.notes {
                    out.push_str(&say!(
                        l,
                        "- {} · {} · <{}> · kappale {} · {}\n",
                        "- {} · {} · <{}> · paragraph {} · {}\n",
                        plain(claim),
                        kind,
                        loc.url,
                        loc.paragraph,
                        plain(reason)
                    ));
                }
            }
        }
        out
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn work_without_sources_says_so_everywhere() {
        let mut rep = export::sample_report();
        rep.unsourced = true;
        rep.synthesis = Some(format!("{LONG_REPORT}\n\nPäätelmä [1].\n\n## {CLAIMS}\n\n1. Väite. **Päättelyä, kesti tarkistuksen.** Perustelu.\n"));
        for text in [rep.markdown(), rep.html()] {
            assert!(text.contains("tehty ilman lähteitä") && !text.contains("lähteistä kerätystä") && !text.contains("Teemojen päälähteet"));
        }
        assert_eq!(rep.json()["unsourced"], true);
        // A reference leads to a claim in the same way as to a source.
        let pdf = String::from_utf8_lossy(&rep.pdf()).into_owned();
        assert!(pdf.contains("/Dest ["));
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(rep.docx().unwrap())).unwrap();
        let mut doc = String::new();
        std::io::Read::read_to_string(&mut zip.by_name("word/document.xml").unwrap(), &mut doc).unwrap();
        assert!(doc.contains("tehty ilman lähteitä") && doc.contains("w:name=\"lahde_1\"") && doc.contains("w:anchor=\"lahde_1\""));
    }
    #[test]
    fn checked_reasoning_is_not_accepted_as_a_source() {
        use hexel_core::quality::*;
        let c = Criterion { id: "a".into(), question: "q".into(), test: "t".into(), impact: "i".into(), expected: "e".into(), required: true, dependencies: Default::default() };
        let mut graph = Graph::plan(1, vec![c]).unwrap();
        let edge = Edge { source: Locator { url: "hexel:p0000".into(), version: "0".repeat(64), paragraph: 1 }, result: Verdict { support: Support::Direct, reason: "r".into() }, reviewer: "m".into(), prompt_hash: "h".into() };
        graph.nodes.insert("a".into(), vec![Node { claim: Some(Claim { text: "väite".into(), kind: Kind::Conclusion }), checks: vec![edge] }]);
        let mut run = Run::new("tavoite", None);
        run.graph = Some(graph);
        assert_eq!(Report::from_run(&run).err(), Some("invalid citation"));
        run.graph.as_mut().unwrap().unsourced = true;
        let rep = Report::from_run(&run).unwrap();
        assert!(rep.unsourced && rep.sections["a"].sources.is_empty() && rep.sections["a"].claim == "väite" && !rep.sections["a"].open);
    }
    #[test]
    fn privacy() {
        let mut rep = export::sample_report();
        // Script tags and spreadsheet formulas MUST be escaped/neutralized.
        let html = rep.html();
        assert!(!html.contains("<script>alert(1)</script>"));
        assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
        assert!(html.contains("Content-Security-Policy"));

        let csv = rep.csv();
        assert!(csv.contains("'=CMD|"));

        let xlsx = String::from_utf8_lossy(
            &{
                let b = rep.xlsx().unwrap();
                let mut z = zip::ZipArchive::new(std::io::Cursor::new(b)).unwrap();
                let mut f = z.by_name("xl/worksheets/sheet1.xml").unwrap();
                let mut s = Vec::new();
                std::io::Read::read_to_end(&mut f, &mut s).unwrap();
                s
            },
        )
        .into_owned();
        assert!(!xlsx.contains("<f>"));
        assert!(xlsx.contains("&#39;=CMD|"));

        // Caller-supplied synthetic secret MUST block repro bundle export.
        rep.objective = "Tutkimus SYNTHETIC_API_KEY_T22".into();
        assert_eq!(
            rep.repro_bundle("r", &["SYNTHETIC_API_KEY_T22"])
                .unwrap_err()
                .to_string(),
            "secret detected in export"
        );
    }
}
