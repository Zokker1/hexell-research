//! Tests of an English study. The program's own Finnish text must not end up in the model's
//! instructions, the events, the notes, the report or the export files.
use super::invent::tests::{inventive, maker};
use super::lab::tests::bench;
use super::reasoning::tests::{own, Mind};
use super::tests::{terms, World};
use super::*;
use hexel_providers::images::{Drawn, Refused};
use std::sync::{Arc, Mutex};

/// A service that removes the letters ä and ö from the test model's responses and records everything that is sent to the model.
/// Thus every ä or ö found in the end result is the program's own text.
#[derive(Clone)]
struct Listener<S> {
    inner: S,
    heard: Arc<Mutex<Vec<String>>>,
}
fn listen<S>(inner: S) -> Listener<S> {
    Listener { inner, heard: Default::default() }
}
fn ascii(s: &str) -> String {
    s.replace('ä', "a").replace('ö', "o").replace('Ä', "A").replace('Ö', "O")
}
fn plain(v: Value) -> Value {
    serde_json::from_str(&ascii(&v.to_string())).unwrap()
}
impl<S: Services> Services for Listener<S> {
    fn ready(&self) -> bool {
        self.inner.ready()
    }
    fn ready_for(&self, search: bool) -> bool {
        self.inner.ready_for(search)
    }
    fn model(&mut self, _: &str, _: &str, _: &Value, _: &AtomicBool) -> Result<(String, i64)> {
        unreachable!()
    }
    fn call(&mut self, a: &Call<'_>, c: &AtomicBool) -> Result<(String, Usage)> {
        self.heard.lock().unwrap().push(format!("{} {}", a.system, a.prompt));
        self.inner.call(a, c).map(|(text, used)| (ascii(&text), used))
    }
    fn search(&mut self, q: &str) -> hexel_policy::Result<(u16, Value)> {
        self.inner.search(q).map(|(code, v)| (code, plain(v)))
    }
    fn papers(&mut self, q: &str, from: &[Connector]) -> hexel_policy::Result<Vec<Value>> {
        self.inner.papers(q, from)
    }
    fn health(&mut self, r: Registry, q: &str) -> hexel_policy::Result<Vec<Value>> {
        self.inner.health(r, q)
    }
    fn notice(&mut self, doi: &str) -> hexel_policy::Result<Notice> {
        self.inner.notice(doi)
    }
    fn read(&mut self, url: WebUrl) -> hexel_policy::Result<(WebUrl, String, Vec<u8>)> {
        self.inner.read(url).map(|(url, mime, body)| (url, mime, ascii(&String::from_utf8(body).unwrap()).into_bytes()))
    }
    fn can_compute(&self) -> bool {
        self.inner.can_compute()
    }
    fn compute(&mut self, code: &str, cases: &[Value], c: &AtomicBool) -> std::result::Result<Vec<Value>, String> {
        self.inner.compute(code, cases, c)
    }
    fn toolbox(&mut self) -> std::result::Result<Vec<String>, String> {
        self.inner.toolbox()
    }
    fn experiment(&mut self, code: &str, seeds: &[u64], limit_s: u64, c: &AtomicBool) -> std::result::Result<Value, String> {
        self.inner.experiment(code, seeds, limit_s, c).map(plain)
    }
    fn can_draw(&self) -> bool {
        self.inner.can_draw()
    }
    fn draw(&mut self, i: &Images, prompt: &str, c: &AtomicBool) -> std::result::Result<Drawn, Refused> {
        self.inner.draw(i, prompt, c)
    }
}
/// The program's Finnish texts directly from the code: the first text of every `pick` and `say!` call
/// cut at the gaps.
fn finnish() -> Vec<String> {
    let files = [
        include_str!("../deep.rs"),
        include_str!("../research.rs"),
        include_str!("digest.rs"),
        include_str!("inquiry.rs"),
        include_str!("invent.rs"),
        include_str!("lab.rs"),
        include_str!("methods.rs"),
        include_str!("notices.rs"),
        include_str!("overview.rs"),
        include_str!("pictures.rs"),
        include_str!("pool.rs"),
        include_str!("reasoning.rs"),
        include_str!("sources.rs"),
        include_str!("sums.rs"),
        include_str!("../../../reports/src/lib.rs"),
        include_str!("../../../reports/src/docx.rs"),
        include_str!("../../../reports/src/export.rs"),
        include_str!("../../../reports/src/picture.rs"),
        include_str!("../../../core/src/lib.rs"),
    ];
    /// The text from the next quotation mark onwards and the code after it.
    fn literal(code: &str) -> Option<(String, &str)> {
        let code = &code[code.find('"')? + 1..];
        let mut skip = false;
        let end = code.char_indices().find(|(_, c)| {
            let stop = *c == '"' && !skip;
            skip = *c == '\\' && !skip;
            stop
        })?.0;
        Some((code[..end].replace("\\n", "\n").replace("\\\"", "\""), &code[end + 1..]))
    }
    let mut out = BTreeSet::new();
    for file in files {
        for mark in [".pick(", "say!("] {
            for code in file.split(mark).skip(1) {
                let Some((fi, rest)) = literal(code) else { continue };
                let Some((en, _)) = literal(rest) else { continue };
                let parts = |s: &str| s.split(['{', '}', '\n']).map(|p| p.trim().to_string()).filter(|p| p.chars().count() >= 9 && p.contains(' ')).collect::<Vec<_>>();
                let same = parts(&en);
                out.extend(parts(&fi).into_iter().filter(|p| !same.contains(p)));
            }
        }
    }
    out.into_iter().collect()
}
/// Everything of the study that is shown to the user, and everything that was sent to the model. The texts of Word and Excel
/// are checked by the report library.
fn everything<S>(c: &Controller, s: &Listener<S>) -> Result<Vec<(String, String)>> {
    let mut out: Vec<(String, String)> = s.heard.lock().unwrap().iter().map(|p| ("ohje".into(), p.clone())).collect();
    for (seq, v) in c.db.events("web-x", 0, 100_000)? {
        out.push((format!("tapahtuma {seq}"), v["reason"].to_string()));
    }
    out.push(("tila".into(), c.db.snapshot("web-x")?.unwrap().1.to_string()));
    let rep = c.report_at("web-x", c.latest_seq("web-x")?)?;
    assert!(rep.html().contains("<html lang=\"en\">") && rep.pdf().windows(12).any(|w| w == b"/Lang (en-US"));
    let texts = [("raportti", rep.markdown()), ("html", rep.html()), ("csv", rep.csv()), ("json", rep.json().to_string()), ("kaavio", rep.chart_svg())];
    out.extend(texts.map(|(k, v)| (k.to_string(), v)));
    out.push(("muistiinpanot".into(), c.notebook("web-x")?.unwrap_or_default()));
    out.push(("kirjasto".into(), c.library("web-x")?.to_string()));
    Ok(out)
}
fn check<S>(name: &str, c: &Controller, s: &Listener<S>) -> Result<()> {
    let known = finnish();
    assert!(known.len() > 400, "{}", known.len());
    let mut leaks = BTreeSet::new();
    for (place, text) in everything(c, s)? {
        let around = |at: usize| text[..at].chars().rev().take(60).collect::<Vec<_>>().into_iter().rev().chain(text[at..].chars().take(60)).collect::<String>();
        let mut end = 0;
        for (at, _) in text.match_indices(['ä', 'ö', 'Ä', 'Ö']) {
            // The same sentence is reported once.
            if at >= end {
                leaks.insert(format!("{place}: {}", around(at)));
                end = at + 200;
            }
        }
        for p in &known {
            if let Some(at) = text.find(p.as_str()) {
                leaks.insert(format!("{place}: [{p}] {}", around(at)));
            }
        }
    }
    let shown: Vec<_> = leaks.iter().take(40).cloned().collect();
    assert!(leaks.is_empty(), "{name}: {} vuotoa\n{}", leaks.len(), shown.join("\n"));
    Ok(())
}
fn start<S: Services>(s: &S, t: &Terms) -> Result<(tempfile::TempDir, Controller)> {
    let dir = tempfile::tempdir()?;
    let mut c = Controller::open(&dir.path().join("db"))?;
    c.research_create("web-x", "A long subject", t, s)?;
    Ok((dir, c))
}
fn english(t: Terms) -> Terms {
    Terms { lang: Lang::En, ..t }
}

#[test]
fn study_with_every_tool_speaks_only_english() -> Result<()> {
    let w = listen(bench(World::everything(), "hyvä"));
    let t = english(Terms { inquiry: true, compute: true, lab: true, science: true, registries: true, images: Some(Images { model: "meta/muse-image-2".into(), price: 10_000, count: 2 }), ..terms(Depth::Perusteellinen, None) });
    let (_d, mut c) = start(&w, &t)?;
    assert!(c.investigate("web-x", 1, &mut w.clone(), || 1)?.terminal());
    let md = c.report_at("web-x", c.latest_seq("web-x")?)?.markdown();
    for part in ["## Summary and conclusions", "## Contents", "## Testing the assumptions", "## Calculations", "## Experiments", "## Retracted sources", "## How the study was done", "## Sources", "Picture 1. ", "# Main sources by theme"] {
        assert!(md.contains(part), "{part}");
    }
    check("kaikki työkalut", &c, &w)
}
#[test]
fn study_without_sources_speaks_only_english() -> Result<()> {
    for plot in ["kumous", "jumi", "rikki"] {
        let m = listen(bench(Mind::default(), plot));
        let (_d, mut c) = start(&m, &english(Terms { compute: true, lab: true, ..own(Depth::Perusteellinen, None) }))?;
        assert!(c.investigate("web-x", 1, &mut m.clone(), || 1)?.terminal());
        let md = c.report_at("web-x", c.latest_seq("web-x")?)?.markdown();
        assert!(md.contains("## Claims of the reasoning") && md.contains("This report was made without sources."));
        check(plot, &c, &m)?;
    }
    Ok(())
}
#[test]
fn invention_speaks_only_english() -> Result<()> {
    for (plot, lab) in [("hyvä", "hyvä"), ("tunnettu", "kumous"), ("sitkeä", "hyvä"), ("vajaa", "hyvä"), ("väite", "rikki"), ("haku", "jumi")] {
        let w = listen(maker(bench(World::default(), lab), plot));
        let (_d, mut c) = start(&w, &english(inventive(terms(Depth::Perusteellinen, None))))?;
        assert!(c.investigate("web-x", 1, &mut w.clone(), || 1)?.terminal());
        let md = c.report_at("web-x", c.latest_seq("web-x")?)?.markdown();
        assert!(md.contains("## The proposal\n") && (plot == "vajaa" || md.contains("### Is the idea new?")), "{plot}");
        check(plot, &c, &w)?;
    }
    let m = listen(maker(bench(Mind::default(), "hyvä"), "hyvä"));
    let (_d, mut c) = start(&m, &english(inventive(own(Depth::Tiivis, None))))?;
    assert!(c.investigate("web-x", 1, &mut m.clone(), || 1)?.terminal());
    check("keksintö ilman lähteitä", &c, &m)
}
#[test]
fn given_pages_and_troubles_are_told_in_english() -> Result<()> {
    let links = ["https://a.example/11", "https://b.example/12", "https://c.example/13"].map(String::from).to_vec();
    for (work, only) in [(Work::Puhtaaksi, false), (Work::Tiivistelma, false), (Work::Analyysi, true)] {
        let w = listen(World::faulty());
        let (_d, mut c) = start(&w, &english(Terms { work, only_links: only, links: links.clone(), ..terms(Depth::Tiivis, None) }))?;
        assert!(c.investigate("web-x", 1, &mut w.clone(), || 1)?.terminal(), "{work:?}");
        check(&format!("{work:?}"), &c, &w)?;
    }
    // A small spending limit, a missing search service and a response left unfinished.
    for (w, limit) in [(World::everything(), 260_000), (World::everything(), 900_000)] {
        let w = listen(w);
        let (_d, mut c) = start(&w, &english(Terms { inquiry: true, compute: true, ..terms(Depth::Perusteellinen, Some(limit)) }))?;
        let end = c.investigate("web-x", 1, &mut w.clone(), || 1).map(|r| r.phase).map_err(|e| e.to_string());
        check(&format!("raja {limit} {end:?}"), &c, &w)?;
    }
    for w in World::troubled() {
        let w = listen(w);
        let (_d, mut c) = start(&w, &english(terms(Depth::Tiivis, None)))?;
        let end = c.investigate("web-x", 1, &mut w.clone(), || 1);
        let told = end.map(|r| r.reason).unwrap_or_else(|e| e.to_string());
        assert!(!told.contains(['ä', 'ö']), "{told}");
        check(&told, &c, &w)?;
    }
    Ok(())
}
/// An old study does not know a language: it is in Finnish, and its saved form does not change.
#[test]
fn old_studies_stay_finnish() -> Result<()> {
    let w = World::everything();
    let t = terms(Depth::Tiivis, None);
    assert!(!serde_json::to_string(&t)?.contains("\"lang\""));
    let (_d, mut c) = start(&w, &t)?;
    let r = c.investigate("web-x", 1, &mut w.clone(), || 1)?;
    assert!(r.lang == Lang::Fi && !serde_json::to_string(&r)?.contains("\"lang\""));
    let md = c.report_at("web-x", c.latest_seq("web-x")?)?.markdown();
    assert!(md.contains("## Yhteenveto ja päätelmät") && md.contains("## Lähdeluettelo"));
    Ok(())
}
