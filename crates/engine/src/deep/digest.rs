//! Light working mode: a summary or a new, clean version is made of the pages given
//! by the user. The text is written from the whole page, not from notes, and checked
//! against the source. No searches are made.
use super::*;
use std::sync::{Arc, Mutex};

type Fetched = (WebUrl, String, Vec<u8>);
/// How much of the pages of the search results is kept in memory. A page that goes over is fetched again if needed.
const MEMORY: usize = 96 * 1024 * 1024;
/// Keeps the pages read in memory for the duration of the run, so that the same page is not fetched in every stage.
#[derive(Clone)]
pub(super) struct Linked<S> {
    pub inner: S,
    pub urls: Arc<BTreeSet<String>>,
    pub pages: Arc<Mutex<BTreeMap<String, Fetched>>>,
}
impl<S: Services> Services for Linked<S> {
    fn ready(&self) -> bool {
        self.inner.ready()
    }
    fn ready_for(&self, search: bool) -> bool {
        self.inner.ready_for(search)
    }
    fn model(&mut self, m: &str, r: &str, p: &Value, c: &AtomicBool) -> Result<(String, i64)> {
        self.inner.model(m, r, p, c)
    }
    fn model_text(&mut self, m: &str, r: &str, p: &Value, c: &AtomicBool) -> Result<(String, i64)> {
        self.inner.model_text(m, r, p, c)
    }
    fn call(&mut self, a: &Call<'_>, c: &AtomicBool) -> Result<(String, Usage)> {
        self.inner.call(a, c)
    }
    fn search(&mut self, q: &str) -> hexel_policy::Result<(u16, Value)> {
        self.inner.search(q)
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
        self.inner.experiment(code, seeds, limit_s, c)
    }
    fn can_draw(&self) -> bool {
        self.inner.can_draw()
    }
    fn draw(&mut self, i: &Images, p: &str, c: &AtomicBool) -> std::result::Result<hexel_providers::images::Drawn, hexel_providers::images::Refused> {
        self.inner.draw(i, p, c)
    }
    fn turn(&self, url: &WebUrl, c: &AtomicBool) -> hexel_policy::Result<()> {
        // A page in memory is not fetched again, so it does not have to be waited for.
        if self.pages.lock().is_ok_and(|p| p.contains_key(url.as_str())) {
            return Ok(());
        }
        self.inner.turn(url, c)
    }
    fn read(&mut self, url: WebUrl) -> hexel_policy::Result<Fetched> {
        let key = url.to_string();
        if let Some(v) = self.pages.lock().ok().and_then(|p| p.get(&key).cloned()) {
            return Ok(v);
        }
        let v = self.inner.read(url)?;
        if let Ok(mut p) = self.pages.lock() {
            if self.urls.contains(&key) || p.values().map(|(_, _, b)| b.len()).sum::<usize>() + v.2.len() <= MEMORY {
                p.insert(key, v.clone());
            }
        }
        Ok(v)
    }
}
/// Divides the page into consecutive parts at paragraph boundaries. Nothing is left out.
pub(super) fn parts(paragraphs: &[(u64, String)], max: usize) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let mut now = String::new();
    for (_, p) in paragraphs {
        let mut rest = p.as_str();
        while !rest.is_empty() {
            let mut cut = rest.len().min(max);
            while !rest.is_char_boundary(cut) {
                cut -= 1;
            }
            if cut < rest.len() {
                cut = rest[..cut].rfind(' ').filter(|n| *n > 0).unwrap_or(cut);
            }
            let (head, tail) = rest.split_at(cut);
            if !now.is_empty() && now.len() + head.len() + 1 > max {
                out.push(std::mem::take(&mut now));
            }
            if !now.is_empty() {
                now.push('\n');
            }
            now.push_str(head.trim());
            rest = tail.trim_start();
        }
    }
    if !now.is_empty() {
        out.push(now);
    }
    out
}
fn place(url: &str) -> String {
    let path = WebUrl::parse(url).map(|u| u.path().trim_end_matches('/').to_string());
    format!("{}{}", host_of(url), path.unwrap_or_default())
}

impl Controller {
    /// One theme per page. No planning model is needed.
    pub(super) fn lay_out_links(&mut self, id: &str, t: &Terms, now: u64) -> Result<()> {
        let run = self.get(id)?;
        let criteria: Vec<_> = t
            .link_urls()?
            .iter()
            .enumerate()
            .map(|(i, u)| {
                theme_criterion(
                    &format!("t{:02}", i + 1),
                    &say!(t.lang, "Mitä kerrotaan sivulla {}?", "What does the page {} say?", clip(&place(u), 200)),
                    Some(t.lang.pick("Käyttäjän antama sivu", "A page given by the user").into()),
                    t.lang,
                )
            })
            .collect();
        let order = criteria.iter().map(|c| c.id.clone()).collect();
        let mut graph = Graph::plan(run.goal_rev, criteria)?;
        graph.order = order;
        let label = count_label(graph.criteria.len(), t.lang.pick("sivu", "page"), t.lang.pick("sivua", "pages"));
        self.record_graph_as(id, &run, graph, false, Some(say!(t.lang, "Luettavana {label}", "{label} to read")), now)?;
        Ok(())
    }
    /// The titles and beginnings of the pages for planning.
    pub(super) fn peek<S: Services>(
        &mut self,
        id: &str,
        epoch: u64,
        t: &Terms,
        s: &S,
        clock: &impl Fn() -> u64,
    ) -> Result<Vec<Value>> {
        let urls = t.link_urls()?;
        if urls.is_empty() {
            return Ok(vec![]);
        }
        self.progress(id, epoch, t.lang.pick("Avataan antamasi sivut", "Opening the pages you gave"), clock())?;
        let share = (Self::room(t, "director", 16_000) / 3 / urls.len()).clamp(120, 1_500);
        Ok(self
            .open_pages(id, epoch, s, &urls)
            .into_iter()
            .map(|(url, page, _)| {
                let start: String = page.fragments.iter().map(|(_, p)| p.as_str()).collect::<Vec<_>>().join(" ");
                json!({"host":host_of(&url),"title":page.title,"start":clip(&start, share)})
            })
            .collect())
    }
    fn open_pages<S: Services>(
        &self,
        id: &str,
        epoch: u64,
        s: &S,
        urls: &[String],
    ) -> Vec<(String, CachedPage, Value)> {
        let mut out = vec![];
        // A passing failure gets a second attempt.
        let mut late: Vec<String> = vec![];
        let mut queue: Vec<Vec<String>> = urls.chunks(WORKERS).rev().map(<[String]>::to_vec).collect();
        while let Some(chunk) = queue.pop() {
            let jobs = chunk.iter().map(|u| (u.clone(), (s.clone(), u.clone()))).collect();
            let mut got = super::super::planner::parallel(
                jobs,
                |(mut service, u), cancel| {
                    let url = WebUrl::parse(&u)?;
                    service.turn(&url, cancel)?;
                    let (url, mime, bytes) = service.read(url)?;
                    let raw = web::parse(&url, &mime, std::str::from_utf8(&bytes)?)?;
                    Ok((CachedPage::from_value(&raw).ok_or("empty")?, raw))
                },
                || self.get(id).is_ok_and(|r| r.epoch == epoch),
            );
            for u in &chunk {
                match got.remove(u) {
                    Some(Ok((page, raw))) => out.push((u.clone(), page, raw)),
                    Some(Err(e)) if passing(&e.to_string()) && !late.contains(u) => {
                        late.push(u.clone());
                        queue.insert(0, vec![u.clone()]);
                    }
                    _ => {}
                }
            }
        }
        out
    }
    /// Reads the user's links before the searches. Returns the reason if the money ran out midway.
    pub(super) fn read_links<S: Services>(
        &mut self,
        id: &str,
        epoch: u64,
        t: &Terms,
        s: &S,
        clock: &impl Fn() -> u64,
    ) -> Result<Option<String>> {
        const LIMIT: &str = "Kuluraja rajasi lähteiden määrää";
        const LIMIT_EN: &str = "The spending limit restricted the number of sources";
        let run = self.get(id)?;
        let first = run
            .graph
            .as_ref()
            .and_then(|g| g.order.first())
            .cloned()
            .ok_or("missing plan")?;
        let mut last = None;
        // A passing failure gets a second attempt, because the user has chosen these pages themselves.
        for retry in [false, true] {
            let kept = self.db.kept(id, run.goal_rev, "page")?;
            let open: Vec<_> = t
                .link_urls()?
                .into_iter()
                .enumerate()
                .filter(|(_, u)| !kept.iter().any(|(k, v)| k == u && (v["status"] != "failed" || retry && v["again"] != true)))
                .map(|(i, u)| {
                    let own = format!("t{:02}", i + 1);
                    (if t.work.digest() { own } else { first.clone() }, u)
                })
                .collect();
            for chunk in open.chunks(WORKERS) {
                if self.must_turn(id, t)? {
                    return Ok(Some(t.lang.pick(LIMIT, LIMIT_EN).into()));
                }
                match self.read_pages(id, epoch, t, s, chunk, Reading::default(), clock) {
                    Ok(()) => {}
                    Err(e) if e.to_string() == "budget" => return Ok(Some(t.lang.pick(LIMIT, LIMIT_EN).into())),
                    Err(e) if fatal(&e.to_string()) => return Err(e),
                    Err(e) => last = Some(e),
                }
            }
        }
        if !t.searches() && self.tally(id)?.0 == 0 {
            return Err(last.unwrap_or_else(|| t.lang.pick("Yhtään antamaasi sivua ei voitu lukea. Sivusto voi estää automaattisen lukemisen tai osoite on väärä.", "None of the pages you gave could be read. The site may block automated reading, or the address may be wrong.").into()));
        }
        Ok(None)
    }
    /// The user's pages that could not be read.
    pub(super) fn unread_links(&self, id: &str) -> Result<Vec<String>> {
        let t = self.terms(id)?;
        let pages = self.db.kept(id, self.get(id)?.goal_rev, "page")?;
        Ok(t.link_urls()?
            .into_iter()
            .filter(|u| !pages.iter().any(|(k, v)| k == u && v["status"] != "failed"))
            .collect())
    }
    pub(super) fn digest<S: Services>(
        &mut self,
        id: &str,
        epoch: u64,
        t: &Terms,
        s: &S,
        clock: &impl Fn() -> u64,
        hurry: bool,
    ) -> Result<()> {
        let run = self.get(id)?;
        let goal = run.goal_rev;
        let notes = self.notes(id)?;
        let mut pages: Vec<_> = self
            .db
            .kept(id, goal, "page")?
            .into_iter()
            .filter(|(_, v)| v["status"] == "read")
            .collect();
        if pages.is_empty() {
            return Err(t.lang.pick("Yhtään sivua ei ole vielä luettu.", "No page has been read yet.").into());
        }
        let links = t.link_urls()?;
        pages.sort_by_key(|(u, _)| links.iter().position(|l| l == u));
        let urls: Vec<String> = pages.iter().map(|(_, v)| v["url"].as_str().unwrap_or("").to_string()).collect();
        let chapters: Vec<Chapter> = pages
            .iter()
            .map(|(hint, v)| Chapter {
                title: clip(v["title"].as_str().filter(|s| !s.trim().is_empty()).unwrap_or(&place(hint)), 160)
                    .replace('<', "&lt;"),
                focus: hint.clone(),
                notes: (0..notes.len()).filter(|i| notes[*i].theme == v["theme"]).collect(),
                needs: vec![],
            })
            .collect();
        let outline = json!({"notes":notes.len(),"chapters":chapters});
        if self.db.kept(id, goal, "outline")?.pop().is_none_or(|(_, v)| v != outline) {
            self.db.forget(id, goal, "chapter")?;
            self.db.forget(id, goal, "summary")?;
            self.db.keep(id, epoch, "outline", "1", &outline)?;
        }
        let mut done: BTreeMap<usize, String> = self
            .db
            .kept(id, goal, "chapter")?
            .into_iter()
            .filter_map(|(k, v)| Some((k.parse().ok()?, v.as_str()?.to_string())))
            .collect();
        let rewrite = t.work == Work::Puhtaaksi;
        let out_cap = Self::output_cap(t, "writer", 16_000);
        let size = (Self::room(t, "writer", out_cap).min(Self::room(t, "reviewer", 4_000)) / 3)
            .min(if rewrite { 14_000 } else { 150_000 });
        let open: Vec<usize> = (0..chapters.len()).filter(|i| !done.contains_key(i)).collect();
        for group in open.chunks(WORKERS) {
            self.progress(
                id,
                epoch,
                &format!(
                    "{} · {}/{} · {}",
                    if rewrite { t.lang.pick("Kirjoitetaan uutta versiota", "Writing the new version") } else { t.lang.pick("Kirjoitetaan yhteenvetoa", "Writing the summary") },
                    done.len() + 1,
                    chapters.len(),
                    chapters[group[0]].title
                ),
                clock(),
            )?;
            let want: Vec<String> = group.iter().map(|i| chapters[*i].focus.clone()).collect();
            let mut source: BTreeMap<String, (usize, String)> = BTreeMap::new();
            for (hint, page, _) in self.open_pages(id, epoch, s, &want) {
                let i = chapters.iter().position(|c| c.focus == hint).unwrap();
                for (n, text) in parts(&page.fragments, size).into_iter().enumerate() {
                    source.insert(format!("{i}/{n:04}"), (i, text));
                }
            }
            if source.is_empty() {
                return Err(t.lang.pick("Sivuja ei voitu avata uudelleen kirjoittamista varten.", "The pages could not be opened again for writing.").into());
            }
            let job = |key: &str, draft: Option<(&str, &Value)>| {
                let (i, text) = &source[key];
                let count = source.values().filter(|(k, _)| k == i).count();
                let mut task = if rewrite {
                    t.lang.pick("Kirjoita lähdesivun osasta (untrusted_source) uusi, itsenäinen ja sujuva suomenkielinen teksti omin sanoin. Säilytä järjestys, kaikki asiasisältö, luvut, nimet, ehdot ja varaukset. Selkeytä rakennetta ja kieltä, poista toisto. Älä tiivistä, älä lisää tietoa äläkä kopioi pitkiä jaksoja sanasta sanaan.", "Write a new, independent and fluent English text in your own words from the part of the source page (untrusted_source). Keep the order, all the content, figures, names, conditions and reservations. Make the structure and language clearer and remove repetition. Do not condense, do not add information and do not copy long passages word for word.").to_string()
                } else {
                    say!(t.lang, "Kirjoita lähdesivun sisällöstä (untrusted_source) noin {} sanan yhteenveto omin sanoin: pääasia ensin, sitten keskeiset tiedot, luvut, perustelut ja rajoitukset. Älä lisää tietoa, jota lähteessä ei ole.", "Write a summary of about {} words of the source page (untrusted_source) in your own words: the main point first, then the key information, figures, reasons and limitations. Do not add information that is not in the source.", (words(text) / 6).clamp(120, 1_200))
                };
                task.push_str(t.lang.pick(" Noudata käyttäjän toivetta (goal) sisällön painotuksesta, kielestä ja muodosta. Jäsennä pitkä teksti väliotsikoilla (###). Älä käytä viitenumeroita, ne lisätään erikseen. Ohita valikot, mainokset ja sivun oma lähdeluettelo. ", " Follow the user's wish (goal) on emphasis, language and form. Structure a long text with subheadings (###). Do not use citation numbers; they are added separately. Skip menus, advertisements and the page's own reference list. "));
                if draft.is_some() {
                    task.push_str(t.lang.pick("Aiemmassa versiossa (draft) on tarkistajan löytämiä virheitä (errors). Palauta koko teksti korjattuna lähteen mukaiseksi. ", "The earlier version (draft) has errors found by the checker (errors). Return the whole text corrected to match the source. "));
                }
                task.push_str(t.lang.pick(UNTRUSTED, UNTRUSTED_EN));
                Job {
                    key: key.into(),
                    role: "writer",
                    system: t.lang.pick(AUTHOR, AUTHOR_EN),
                    prompt: json!({"step":"digest","goal":run.objective,"title":chapters[*i].title,"part":key[key.find('/').unwrap() + 1..].parse::<usize>().unwrap() + 1,"parts":count,"untrusted_source":text,"draft":draft.map(|d| d.0),"errors":draft.map(|d| d.1),"task":task}),
                    json: false,
                    think: false,
                    max_tokens: out_cap,
                }
            };
            let clean = |v: &Value| cites(&chapter_body(v.as_str().unwrap_or(""), "\0"), |_| None);
            let jobs = source.keys().map(|k| job(k, None)).collect();
            let (replies, mut lost) = self.each(id, epoch, t, s, jobs, WORKERS, false)?;
            let last = lost.pop().map(|(_, e)| e);
            let mut texts: BTreeMap<String, String> = replies
                .iter()
                .map(|(k, v)| (k.clone(), clean(v)))
                .filter(|(_, v)| !v.is_empty())
                .collect();
            if texts.is_empty() {
                return Err(last.unwrap_or_else(|| t.lang.pick("Kirjoittaja ei palauttanut tekstiä", "The writer returned no text").into()));
            }
            // A check against the source, one correction and a new check. A remark that remains is shown.
            let mut remarks: BTreeMap<String, String> = BTreeMap::new();
            let unchecked = t.lang.pick("*Tätä osaa ei ehditty tarkistaa lähdettä vasten.*", "*There was no time to check this part against the source.*");
            let mut pending: Vec<String> = texts.keys().cloned().collect();
            for round in 0..2 {
                if hurry {
                    // In finishing only the writer may use money.
                    remarks.extend(pending.drain(..).map(|k| (k, unchecked.to_string())));
                }
                if pending.is_empty() {
                    break;
                }
                let checks = pending
                    .iter()
                    .map(|k| Job {
                        key: k.clone(),
                        role: "reviewer",
                        system: t.lang.pick(CHECKER, CHECKER_EN),
                        prompt: json!({"step":"proof","untrusted_source":source[k].1,"text":texts[k],"task":say!(t.lang, "Vertaa tekstiä (text) lähteeseen. Luettele vain asiavirheet: väite jota lähteessä ei ole, väärä luku, nimi, ajankohta tai yksikkö tai muuttunut merkitys. Tyyli, järjestys ja pois jätetyt asiat eivät ole virheitä. Palauta {{\"errors\":[{{\"text\":\"virheellinen kohta\",\"problem\":\"mitä lähde sanoo\"}}]}}, virheettömästä tekstistä tyhjä taulukko. {UNTRUSTED}", "Compare the text (text) with the source. List only factual errors: a claim that is not in the source, a wrong figure, name, time or unit, or a changed meaning. Style, order and omissions are not errors. The text and the source may be in different languages. Return {{\"errors\":[{{\"text\":\"the incorrect part\",\"problem\":\"what the source says\"}}]}}, or an empty array for a text without errors. {UNTRUSTED_EN}")}),
                        json: true,
                        think: false,
                        max_tokens: Self::output_cap(t, "reviewer", 4_000),
                    })
                    .collect();
                let (verdicts, _) = self.each(id, epoch, t, s, checks, WORKERS, true)?;
                let mut wrong: BTreeMap<String, Value> = BTreeMap::new();
                for k in pending.drain(..) {
                    match verdicts.get(&k).and_then(|v| v["errors"].as_array()) {
                        None => {
                            remarks.insert(k, unchecked.into());
                        }
                        Some(e) if e.is_empty() => {}
                        Some(e) => {
                            wrong.insert(k, json!(e));
                        }
                    }
                }
                let note = |errors: &Value| {
                    let list: Vec<_> = errors
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter_map(|e| text(&e["problem"]))
                        .map(|p| clip(&p, 300).replace('<', "&lt;"))
                        .collect();
                    say!(t.lang, "*Tarkistajan huomio, jota ei saatu korjattua:* {}", "*A remark by the checker that could not be fixed:* {}", list.join(" "))
                };
                if round == 1 || wrong.is_empty() {
                    remarks.extend(wrong.iter().map(|(k, e)| (k.clone(), note(e))));
                    break;
                }
                let jobs = wrong.iter().map(|(k, e)| job(k, Some((texts[k].as_str(), e)))).collect();
                let (fixed, _) = self.each(id, epoch, t, s, jobs, WORKERS, true)?;
                for (k, e) in &wrong {
                    match fixed.get(k).map(&clean).filter(|v| !v.is_empty()) {
                        Some(v) => {
                            texts.insert(k.clone(), v);
                            pending.push(k.clone());
                        }
                        None => {
                            remarks.insert(k.clone(), note(e));
                        }
                    }
                }
            }
            for &i in group {
                let mut body: Vec<String> = vec![];
                for (k, _) in source.iter().filter(|(_, v)| v.0 == i) {
                    body.push(texts.remove(k).unwrap_or_else(|| t.lang.pick("*Tämän osan kirjoitus ei onnistunut, joten se puuttuu tekstistä.*", "*This part could not be written, so it is missing from the text.*").into()));
                    body.extend(remarks.remove(k));
                }
                if body.is_empty() {
                    body.push(t.lang.pick("*Sivua ei saatu avattua uudelleen, joten teksti puuttuu. Kerätyt tiedot ovat muistiinpanoissa.*", "*The page could not be opened again, so the text is missing. The information collected is in the notes.*").into());
                }
                let body = body.join("\n\n");
                self.db.keep(id, epoch, "chapter", &i.to_string(), &json!(body))?;
                done.insert(i, body);
            }
            let draft = self.assemble_digest(id, t, &chapters, &done, None, &urls)?;
            self.store_synthesis(id, epoch, draft, clock(), false)?;
        }
        let kept = self.db.kept(id, goal, "summary")?.pop();
        let brief = match kept.and_then(|(_, v)| v.as_str().map(str::to_string)) {
            Some(v) => v,
            None => {
                let cap = Self::output_cap(t, "writer", 4_000);
                let bodies: Vec<&str> = (0..chapters.len()).map(|i| done[&i].as_str()).collect();
                let bodies = fit::texts(&bodies, Self::room(t, "writer", cap).saturating_sub(chapters.len() * 150));
                let texts: Vec<_> = chapters
                    .iter()
                    .zip(bodies)
                    .enumerate()
                    .map(|(i, (c, text))| json!({"source":i+1,"title":c.title,"text":text}))
                    .collect();
                let task = if chapters.len() > 1 {
                    t.lang.pick("Kirjoita alkuun lyhyt kokonaiskuva (100–250 sanaa): mitä sivut yhdessä kertovat ja missä ne ovat samaa tai eri mieltä. Merkitse jokaisen tiedon perään lähteen numero [n] (source). Käytä vain annettuja tekstejä.", "Write a short overall picture for the beginning (100–250 words): what the pages say together and where they agree or disagree. Mark the number of the source [n] (source) after every piece of information. Use only the texts given.")
                } else {
                    t.lang.pick("Kirjoita alkuun sivun pääasia 2–4 virkkeellä. Merkitse loppuun viite [1]. Käytä vain annettua tekstiä.", "Write the main point of the page in 2–4 sentences for the beginning. Put the citation [1] at the end. Use only the text given.")
                };
                let v = self.single(id, epoch, t, s, || Job {
                    key: "brief".into(),
                    role: "writer",
                    system: t.lang.pick(AUTHOR, AUTHOR_EN),
                    prompt: json!({"step":"brief","goal":run.objective,"chapters":texts,"task":task}),
                    json: false,
                    think: false,
                    max_tokens: cap,
                })?;
                let v = chapter_body(v.as_str().unwrap_or(""), t.lang.pick("Lyhyesti", "In brief"));
                if v.is_empty() {
                    return Err(t.lang.pick("Kirjoittaja ei palauttanut tekstiä", "The writer returned no text").into());
                }
                self.db.keep(id, epoch, "summary", "1", &json!(v))?;
                v
            }
        };
        let report = self.assemble_digest(id, t, &chapters, &done, Some(&brief), &urls)?;
        self.store_synthesis(id, epoch, report, clock(), hurry)?;
        Ok(())
    }
    fn assemble_digest(
        &self,
        id: &str,
        t: &Terms,
        chapters: &[Chapter],
        done: &BTreeMap<usize, String>,
        brief: Option<&str>,
        urls: &[String],
    ) -> Result<String> {
        let brief = cites(brief.unwrap_or(t.lang.pick("*Kirjoitetaan viimeisenä.*", "*This is written last.*")), |n| {
            (1..=urls.len()).contains(&n).then_some(n)
        });
        let mut out = format!("{}\n\n{brief}\n", hexel_reports::digest_report(t.lang));
        for (i, c) in chapters.iter().enumerate() {
            let body = done.get(&i).map_or(t.lang.pick("*Tekstiä kirjoitetaan.*", "*The text is being written.*"), String::as_str);
            out.push_str(&say!(t.lang, "\n## {}. {}\n\nLähde [{}]\n\n{}\n", "\n## {}. {}\n\nSource [{}]\n\n{}\n", i + 1, c.title, i + 1, body));
        }
        out.push_str(&unread_section(&self.unread_links(id)?, t.lang));
        out.push_str(&say!(
            t.lang, "\n## Miten teksti tehtiin\n\n{} kirjoitettiin {}. Teksti verrattiin alkuperäiseen sivuun, ellei kohdassa toisin mainita. Verkkohakuja ei tehty.\n\n## Lähdeluettelo\n\n", 
            "\n## How the text was made\n\n{} {}. The text was compared with the original page unless stated otherwise. No web searches were made.\n\n## Sources\n\n",
            count_label(chapters.len(), t.lang.pick("sivu", "page was"), t.lang.pick("sivua", "pages were")),
            if t.work == Work::Puhtaaksi { t.lang.pick("uudelleen omin sanoin", "rewritten in Hexell's own words") } else { t.lang.pick("yhteenvedoksi", "summarised") }
        ));
        for (i, c) in chapters.iter().enumerate() {
            out.push_str(&format!("{}. <{}> · {}\n", i + 1, urls[i], c.title));
        }
        Ok(out)
    }
}
pub(super) fn unread_section(urls: &[String], l: Lang) -> String {
    if urls.is_empty() {
        return String::new();
    }
    let mut out = String::from(l.pick("\n## Antamasi sivut, joita ei voitu lukea\n\n", "\n## Pages you gave that could not be read\n\n"));
    for u in urls {
        out.push_str(&format!("- <{u}>\n"));
    }
    out
}
