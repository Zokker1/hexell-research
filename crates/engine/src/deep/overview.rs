//! The overview: what is already known about a theme, what the sources disagree on and what is missing.
//!
//! The overview guides the searches and the outline, but it is not evidence: the report is still written
//! from the checked notes. Therefore every point names its notes, and a point that has a number
//! not found in them is replaced with the note's own text. The overview also knows up to which
//! note it reaches, so newer ones are always shown to the model as such.
//!
//! In the same place are two other ways of making better use of the collected material: measuring the novelty
//! of a round and the clarifications asked for by the writer from sources already read.
use super::*;

/// The notes of a small theme fit in the request as such, so no overview is made of it.
const LEAST: usize = 16;
/// The overview is updated when there are this many new notes.
const FRESH: usize = 10;
/// After this many failures the overview of a theme is no longer requested, so that money is not spent on repetition.
const TRIES: u64 = 2;
const KNOWN: usize = 14;
const DISPUTED: usize = 6;
const MISSING: usize = 6;
const KEEPER: &str = "Olet tutkimusryhmän kirjuri. Pidät yllä tiivistä ja tarkkaa tilannekuvaa tarkistetuista muistiinpanoista, jotta ryhmä ei tutki samaa asiaa kahdesti eikä unohda ristiriitoja. Et lisää omaa tietoa, et pyöristä lukuja etkä vahvista väitettä, jonka muistiinpano esittää varauksin. Kirjoita suomeksi yhtenä JSON-objektina.";
const KEEPER_EN: &str = "You are the secretary of a research team. You maintain a concise and accurate overview of the verified notes, so that the team does not study the same thing twice or forget contradictions. You do not add information of your own, round figures or strengthen a claim that a note states with reservations. Write in English as one JSON object.";

#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
struct Point {
    text: String,
    notes: Vec<usize>,
}
/// The overview of one theme.
#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
pub(super) struct Overview {
    /// Note numbers smaller than this are included in the overview.
    pub seen: usize,
    known: Vec<Point>,
    disputed: Vec<Point>,
    missing: Vec<String>,
}
impl Overview {
    /// The overview for a request, at most about `room` bytes.
    pub fn brief(&self, room: usize) -> Value {
        let all = || self.known.iter().chain(&self.disputed).map(|p| p.text.len()).chain(self.missing.iter().map(String::len));
        let most = fit::cap(all(), room.saturating_sub(all().count() * 4 + 60));
        let said = |list: &[Point]| list.iter().map(|p| fit::cut(&p.text, most)).collect::<Vec<_>>();
        json!({"known":said(&self.known),"disputed":said(&self.disputed),"missing":self.missing.iter().map(|m| fit::cut(m, most)).collect::<Vec<_>>()})
    }
    /// The open matters for the outline. The outliner sees the notes itself.
    pub fn open(&self) -> Value {
        json!({"disputed":self.disputed.iter().map(|p| &p.text).collect::<Vec<_>>(),"missing":self.missing})
    }
    fn full(&self) -> Value {
        json!({"known":self.known,"disputed":self.disputed,"missing":self.missing})
    }
}
/// Is every number of the text in one of the item's own notes?
fn grounded(said: &str, refs: &[usize], notes: &[Note]) -> bool {
    let known: Vec<f64> = refs.iter().flat_map(|n| [sums::numbers_in(&notes[*n].claim), sums::numbers_in(&notes[*n].quote)]).flatten().collect();
    sums::readings(said).iter().all(|one| one.iter().any(|x| known.iter().any(|k| (k - x).abs() <= 1e-9 * k.abs().max(1.0))))
}
/// The model's response as an overview. `mine` = the notes that may be cited. `None` if no point is valid.
fn read(reply: &Value, notes: &[Note], mine: &BTreeSet<usize>, old: &Overview, seen: usize, l: Lang) -> Option<Overview> {
    let points = |key: &str, most: usize, least: usize| -> Vec<Point> {
        let list = reply[key].as_array().into_iter().flatten().filter_map(|v| {
            let refs: BTreeSet<usize> = v["notes"].as_array()?.iter().filter_map(|n| Some(n.as_u64()? as usize)).filter(|n| mine.contains(n)).collect();
            let refs: Vec<usize> = refs.into_iter().collect();
            let said = text(&v["text"]).map(|c| clip(&cites(&c, |_| None), 300)).filter(|_| refs.len() >= least)?;
            let said = if grounded(&said, &refs, notes) { said } else { refs.iter().take(least).map(|n| clip(&notes[*n].claim, 300)).collect::<Vec<_>>().join(l.pick(" Toisaalta: ", " On the other hand: ")) };
            Some(Point { text: said, notes: refs })
        });
        list.take(most).collect()
    };
    let missing: Vec<String> = reply["missing"].as_array().into_iter().flatten().filter_map(text).map(|m| clip(&cites(&m, |_| None), 200)).take(MISSING).collect();
    let mut new = Overview { seen, known: points("known", KNOWN, 1), disputed: points("disputed", DISPUTED, 2), missing };
    if new.known.is_empty() && new.disputed.is_empty() {
        return None;
    }
    // A contradiction must not disappear unnoticed. It is removed only when a new point uses its notes.
    let used: BTreeSet<usize> = new.known.iter().chain(&new.disputed).flat_map(|p| p.notes.iter().copied()).collect();
    let lost = |p: &&Point| !p.notes.iter().any(|n| used.contains(n));
    let room = |now: usize, most: usize| (most * 3 / 2).saturating_sub(now);
    let (a, b) = (room(new.disputed.len(), DISPUTED), room(new.known.len(), KNOWN));
    new.disputed.extend(old.disputed.iter().filter(lost).take(a).cloned());
    new.known.extend(old.known.iter().filter(lost).take(b).cloned());
    Some(new)
}
/// How many of the notes `from..` tell something new? A repetition is a claim most of whose words and
/// all of whose numbers are already in one earlier note. A negative result is not a repetition of a positive one.
pub(super) fn fresh(notes: &[Note], from: usize) -> usize {
    let shape = |n: &Note| {
        let not = n.claim.to_lowercase().split(|c: char| !c.is_alphanumeric()).any(|w| ["ei", "eivät", "eikä", "eivätkä", "ilman", "no", "not", "nor", "without", "cannot"].contains(&w));
        (sources::stems(&n.claim), sums::numbers_in(&n.claim), not)
    };
    let all: Vec<_> = notes.iter().map(shape).collect();
    (from..notes.len())
        .filter(|i| {
            let (words, numbers, not) = &all[*i];
            words.len() < 4
                || !all[..*i].iter().any(|(w, n, k)| k == not && words.intersection(w).count() * 4 >= words.len() * 3 && numbers.iter().all(|x| n.contains(x)))
        })
        .count()
}
/// Is the search in practice the same as an earlier one? Word order, inflection or one changed word in a long search
/// does not make it new, but a different year or number does.
pub(super) fn same_query(a: &str, b: &str) -> bool {
    let parts = |q: &str| -> (BTreeSet<String>, BTreeSet<String>) {
        q.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(|w| w.to_lowercase().chars().take(6).collect::<String>()).partition(|w| !w.chars().any(|c| c.is_ascii_digit()))
    };
    let ((a, x), (b, y)) = (parts(a), parts(b));
    // The singular and plural are the same word although the beginning of a short word is not enough to connect them.
    let alike = |v: &String, w: &String| v == w || v.len().min(w.len()) >= 4 && (v.starts_with(w.as_str()) || w.starts_with(v.as_str()));
    let both = a.iter().filter(|v| b.iter().any(|w| alike(v, w))).count();
    x == y && both * 6 >= (a.len() + b.len()).saturating_sub(both) * 5
}
/// A clarification asked for by the writer: what still has to be found out from the source.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub(super) struct Need {
    pub url: String,
    pub ask: String,
}
pub(super) const NEEDS_TASK: &str = " Jos luku tarvitsee tarkan tiedon, jota muistiinpanoissa ei ole mutta joka todennäköisesti on jossakin jo luetussa lähteessä (esimerkiksi otoskoko, menetelmä, seuranta-aika, vertailukohta, luku tai rajoitus), pyydä sitä kentässä needs: enintään kaksi kohtaa lukua kohden, source = lähteen numero ja ask = täsmällinen kysymys. Ohjelma lukee lähteen uudelleen sen kannalta. Jätä needs muuten tyhjäksi.";
pub(super) const NEEDS_TASK_EN: &str = " If a chapter needs an exact detail that is not in the notes but is probably in one of the sources already read (for example the sample size, method, follow-up time, comparison, a figure or a limitation), ask for it in the needs field: at most two items per chapter, source = the number of the source and ask = a precise question. The program reads the source again with that in mind. Otherwise leave needs empty.";

impl Controller {
    pub(super) fn overviews(&self, id: &str) -> Result<BTreeMap<String, Overview>> {
        let goal = self.get(id)?.goal_rev;
        self.db.kept(id, goal, "overview")?.into_iter().map(|(k, v)| Ok((k, serde_json::from_value(v)?))).collect()
    }
    /// Updates the overview of the themes that have accumulated something new. A failure does not stop
    /// the study: then the model sees the newest notes as before.
    pub(super) fn refresh<S: Services>(&mut self, id: &str, epoch: u64, t: &Terms, s: &S, clock: &impl Fn() -> u64) -> Result<()> {
        if t.work.digest() || t.unsourced {
            return Ok(());
        }
        let goal = self.get(id)?.goal_rev;
        let mut misses: BTreeMap<String, u64> = self.db.kept(id, goal, "overview_miss")?.into_iter().filter_map(|(k, v)| Some((k, v.as_u64()?))).collect();
        let mut failed: BTreeSet<String> = misses.iter().filter(|(_, n)| **n >= TRIES).map(|(k, _)| k.clone()).collect();
        loop {
            if self.must_turn(id, t)? {
                return Ok(());
            }
            let run = self.get(id)?;
            let graph = run.graph.as_ref().ok_or("missing plan")?.clone();
            let notes = self.notes(id)?;
            let pulled = self.pulled(id)?;
            let old = self.overviews(id)?;
            let out_cap = Self::output_cap(t, "researcher", 5_000);
            let room = Self::room(t, "researcher", out_cap) * 4 / 5;
            let mut jobs = vec![];
            let mut covers: BTreeMap<String, (BTreeSet<usize>, usize)> = BTreeMap::new();
            for c in graph.order.iter().filter_map(|k| graph.criteria.get(k)) {
                if failed.contains(&c.id) {
                    continue;
                }
                let was = old.get(&c.id).cloned().unwrap_or_default();
                let mine: Vec<usize> = (0..notes.len()).filter(|n| notes[*n].theme == c.id && !pulled.contains(&notes[*n].source.url)).collect();
                let new: Vec<usize> = mine.iter().copied().filter(|n| *n >= was.seen).collect();
                if mine.len() < LEAST || new.len() < FRESH {
                    continue;
                }
                let before = was.full();
                let mut size = before.to_string().len();
                let shown: Vec<Value> = new
                    .iter()
                    .map(|n| (n, &notes[*n]))
                    .map(|(n, v)| json!({"n":n,"claim":v.claim,"host":host_of(&v.source.url),"publisher":v.origin.map(|o| o.label(t.lang)),"support":support_word(&v.support, t.lang)}))
                    .take_while(|v| {
                        size += v.to_string().len() + 1;
                        size <= room
                    })
                    .collect();
                if shown.is_empty() {
                    failed.insert(c.id.clone());
                    continue;
                }
                // What did not fit is read the next time. The limit thus does not claim too much.
                let seen = new.get(shown.len()).copied().unwrap_or(notes.len());
                covers.insert(c.id.clone(), (mine.into_iter().filter(|n| *n < seen).collect(), seen));
                jobs.push(Job {
                    key: c.id.clone(),
                    role: "researcher",
                    system: t.lang.pick(KEEPER, KEEPER_EN),
                    prompt: json!({"step":"overview","goal":run.objective,"theme":c.question,"overview":before,"untrusted_notes":shown,"task":say!(t.lang, "Päivitä teeman tilannekuva: yhdistä kohdan overview tieto ja uudet muistiinpanot. known = mitä teemasta tiedetään, enintään {KNOWN} kohtaa, tärkein ensin; yhdistä samaa tarkoittavat ja säilytä luvut, ehdot ja varaukset. disputed = missä muistiinpanot ovat eri mieltä, enintään {DISPUTED} kohtaa: kerro molemmat kannat. Säilytä aiempi ristiriita, kunnes uusi tieto ratkaisee sen. missing = mitä teemasta ei vielä tiedetä mutta pitäisi tietää, enintään {MISSING} täsmällistä kohtaa. notes = niiden muistiinpanojen numerot n, joihin kohta nojaa; ristiriidassa vähintään yksi kummaltakin puolelta. Käytä vain annettua tietoa. Palauta {{\"known\":[{{\"text\":\"…\",\"notes\":[3,8]}}],\"disputed\":[{{\"text\":\"…\",\"notes\":[3,9]}}],\"missing\":[\"…\"]}}. {UNTRUSTED}", "Update the overview of the theme: combine the information in overview with the new notes. known = what is known about the theme, at most {KNOWN} items, the most important first; merge those that mean the same and keep the figures, conditions and reservations. disputed = where the notes disagree, at most {DISPUTED} items: state both positions. Keep an earlier disagreement until new information settles it. missing = what is not yet known about the theme but should be, at most {MISSING} precise items. notes = the numbers n of the notes the item rests on; for a disagreement at least one from each side. Use only the information given. Return {{\"known\":[{{\"text\":\"…\",\"notes\":[3,8]}}],\"disputed\":[{{\"text\":\"…\",\"notes\":[3,9]}}],\"missing\":[\"…\"]}}. {UNTRUSTED_EN}")}),
                    json: true,
                    think: false,
                    max_tokens: out_cap,
                });
            }
            if jobs.is_empty() {
                return Ok(());
            }
            self.progress(id, epoch, &say!(t.lang, "Kootaan tilannekuvaa · {} · {}", "Building the overview · {} · {}", count_label(jobs.len(), t.lang.pick("teema", "theme"), t.lang.pick("teemaa", "themes")), self.tally_text(id)?), clock())?;
            let (replies, lost) = self.each(id, epoch, t, s, jobs, WORKERS, true)?;
            let mut missed: Vec<String> = lost.into_iter().map(|(k, _)| k).collect();
            for (key, reply) in replies {
                let (mine, seen) = &covers[&key];
                match read(&reply, &notes, mine, &old.get(&key).cloned().unwrap_or_default(), *seen, t.lang) {
                    Some(new) => self.db.keep(id, epoch, "overview", &key, &serde_json::to_value(new)?)?,
                    None => missed.push(key),
                }
            }
            for key in missed {
                let n = misses.entry(key.clone()).or_default();
                *n += 1;
                self.db.keep(id, epoch, "overview_miss", &key, &json!(*n))?;
                failed.insert(key);
            }
        }
    }
    /// The themes whose overview was left entirely unmade. A silent deficiency would weaken the report without the reader knowing.
    pub(super) fn unsketched(&self, id: &str) -> Result<String> {
        let (l, goal) = (self.lang(id), self.get(id)?.goal_rev);
        let made: BTreeSet<String> = self.db.kept(id, goal, "overview")?.into_iter().map(|(k, _)| k).collect();
        let n = self.db.kept(id, goal, "overview_miss")?.iter().filter(|(k, _)| !made.contains(k)).count();
        Ok(if n == 0 { String::new() } else { say!(l, " Tilannekuva jäi tekemättä {}, joten niiden haut ja luvut nojaavat pelkkiin muistiinpanoihin.", " The overview could not be made for {}, so their searches and chapters rely on the notes alone.", count_label(n, l.pick("teemasta", "theme"), l.pick("teemasta", "themes"))) })
    }
    /// Reads again the sources about which the writer asked for a clarification. The answer comes as checked
    /// notes, which are added to the chapter that asked. The same source is not read twice for this.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn look_up<S: Services>(&mut self, id: &str, epoch: u64, t: &Terms, s: &S, chapters: &mut [Chapter], notes: &[Note], clock: &impl Fn() -> u64) -> Result<()> {
        let goal = self.get(id)?.goal_rev;
        let asked: BTreeSet<String> = self.db.kept(id, goal, "asked")?.into_iter().map(|(k, _)| k).collect();
        let pages = self.db.kept(id, goal, "page")?;
        // The source -> the questions and the chapters that asked them.
        let mut wanted: BTreeMap<String, Vec<(usize, String)>> = BTreeMap::new();
        for (at, c) in chapters.iter().enumerate() {
            for n in c.needs.iter().filter(|n| !asked.contains(&n.url)) {
                wanted.entry(n.url.clone()).or_default().push((at, n.ask.clone()));
            }
        }
        let mut todo = vec![];
        for (url, asks) in wanted {
            let Some((hint, _)) = pages.iter().find(|(_, v)| v["status"] == "read" && v["url"] == url.as_str()) else { continue };
            // The answer belongs to the theme that the chapter that asked deals with most.
            let mut themes: BTreeMap<&str, usize> = BTreeMap::new();
            for n in chapters[asks[0].0].notes.iter().filter_map(|n| notes.get(*n)) {
                *themes.entry(n.theme.as_str()).or_default() += 1;
            }
            let Some((theme, _)) = themes.into_iter().max_by_key(|(_, n)| *n) else { continue };
            todo.push((theme.to_string(), hint.clone(), url, asks));
        }
        let mut have = notes.len();
        for chunk in todo.chunks(WORKERS) {
            if self.must_write(id, t)? {
                break;
            }
            let list: Vec<(String, String)> = chunk.iter().map(|(theme, hint, ..)| (theme.clone(), hint.clone())).collect();
            let asks: BTreeMap<String, String> = chunk.iter().map(|(_, hint, _, asks)| (hint.clone(), asks.iter().map(|(_, a)| a.as_str()).collect::<Vec<_>>().join(" "))).collect();
            match self.read_pages(id, epoch, t, s, &list, Reading { again: true, ask: Some(&asks), ..Default::default() }, clock) {
                Err(e) if fatal(&e.to_string()) && e.to_string() != "budget" => return Err(e),
                // Without an answer the chapter is written with what there already is.
                _ => {}
            }
            let now = self.usable_notes(id, t, clock)?;
            for (_, _, url, asks) in chunk {
                let mut found = 0;
                for i in (have..now.len()).filter(|i| now[*i].source.url == *url && fresh(&now[..=*i], *i) == 1) {
                    let words = sources::stems(&now[i].claim);
                    let at = asks.iter().enumerate().max_by_key(|(k, (_, a))| (sources::stems(a).intersection(&words).count(), usize::MAX - k)).map_or(asks[0].0, |(_, (at, _))| *at);
                    chapters[at].notes.push(i);
                    found += 1;
                }
                let ask: Vec<&str> = asks.iter().map(|(_, a)| a.as_str()).collect();
                self.db.keep(id, epoch, "asked", url, &json!({"url":url,"ask":ask.join(" "),"chapter":chapters[asks[0].0].title,"found":found}))?;
            }
            have = now.len();
            let title = self.db.kept(id, goal, "outline")?.pop().map_or(Value::Null, |(_, v)| v["title"].clone());
            self.db.keep(id, epoch, "outline", "1", &json!({"notes":have,"title":title,"chapters":chapters}))?;
        }
        Ok(())
    }
    /// For the report's working method: what the writer asked to be checked and what it did not get to see.
    pub(super) fn handling(&self, id: &str) -> Result<String> {
        let l = self.lang(id);
        let goal = self.get(id)?.goal_rev;
        let asked = self.db.kept(id, goal, "asked")?;
        let mut out = String::new();
        if !asked.is_empty() {
            let found: u64 = asked.iter().filter_map(|(_, v)| v["found"].as_u64()).sum();
            out.push_str(&say!(l, " Kirjoittaja pyysi tarkennuksia {} lähteestä. Ne luettiin uudelleen, ja niistä saatiin {}.", " The writer asked for details from {}. They were read again and gave {}.", asked.len(), count_label(found as usize, l.pick("uusi muistiinpano", "new note"), l.pick("uutta muistiinpanoa", "new notes"))));
        }
        let unseen: u64 = self.db.kept(id, goal, "unseen")?.iter().filter_map(|(_, v)| v["notes"].as_u64()).sum();
        if unseen > 0 {
            out.push_str(&say!(l, " {} ei mahtunut lukujen kirjoittajalle näytettävään aineistoon, joten niitä ei ole käytetty tekstissä.", " {} did not fit in the material shown to the writer of the chapters, so the text does not use them.", count_label(unseen as usize, l.pick("muistiinpano", "note"), l.pick("muistiinpanoa", "notes"))));
        }
        let (mut asked, mut mute, mut names) = (0, 0, BTreeSet::new());
        for (_, v) in self.db.kept(id, goal, "query")?.iter().filter(|(_, v)| v["engine"] == "science") {
            asked += 1;
            mute += usize::from(v["status"] == "failed" || v["silent"].is_string());
            // The field lists all the silent services of a search, so the names are separated before they are combined.
            names.extend(v["silent"].as_str().into_iter().flat_map(|s| s.split(", ")).map(str::to_string));
        }
        if mute > 0 {
            let names = if names.is_empty() { String::new() } else { format!(" ({})", names.into_iter().collect::<Vec<_>>().join(", ")) };
            out.push_str(&say!(l, " Tiedetietokannat vastasivat vain osittain: {mute}/{asked} haussa ainakin yksi palvelu ei vastannut{names}, joten olennaisia julkaisuja voi puuttua. Palvelu voi rajoittaa tunnuksettomia hakuja kuormituksen vuoksi tai sen maksuton kiintiö voi olla täynnä.", " The science databases answered only in part: in {mute}/{asked} searches at least one service did not answer{names}, so relevant publications may be missing. The service may limit searches without an account under load, or its free quota may be used up."));
        }
        Ok(out)
    }
    /// The overview for the user interface and the notes file.
    pub(super) fn overview_list(&self, id: &str) -> Result<Vec<Value>> {
        let show = |list: &[Point]| list.iter().map(|p| json!({"text":p.text,"notes":p.notes.len()})).collect::<Vec<_>>();
        Ok(self.overviews(id)?.into_iter().map(|(k, o)| json!({"theme":k,"known":show(&o.known),"disputed":show(&o.disputed),"missing":o.missing})).collect())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn note(claim: &str) -> Note {
        serde_json::from_value(json!({"theme":"t01","claim":claim,"quote":"","source":{"url":"https://a.example/","version":"v","paragraph":1},"title":null,"published":null,"support":"Direct","reason":"r"})).unwrap()
    }
    #[test]
    fn repeated_facts_are_not_progress() {
        let old = "Mehiläisen siipi värähtelee noin 230 kertaa sekunnissa";
        for (new, is_new) in [
            ("Mehiläisen siivet värähtelevät noin 230 kertaa sekunnissa.", 0),
            ("Mehiläisen siivet värähtelevät noin 250 kertaa sekunnissa.", 1),
            ("Mehiläisen siipi ei värähtele 230 kertaa sekunnissa.", 1),
            ("Mehiläisen siipi värähtelee nopeammin kylmässä säässä, kun yhdyskunta lämmittää pesää.", 1),
            ("Lyhyt huomio", 1),
        ] {
            assert_eq!(fresh(&[note(old), note(new)], 1), is_new, "{new}");
        }
        assert_eq!(fresh(&[note(old)], 1), 0);
        // A repetition inside the same batch is counted once.
        assert_eq!(fresh(&[note(old), note(old)], 0), 1);
    }
    #[test]
    fn reworded_query_is_the_same_query() {
        assert!(same_query("bee wing frequency study", "study: Bee wing frequency"));
        assert!(same_query("metformin aging human trial placebo results", "metformin aging humans trial placebo result"));
        assert!(!same_query("bee wing frequency 2023", "bee wing frequency 2024"));
        assert!(!same_query("bee wing frequency", "bee wing temperature"));
        assert!(!same_query("mehiläinen", "ampiainen"));
    }
    #[test]
    fn overview_keeps_only_what_the_notes_say() {
        let mut notes = vec![note("Teho oli 12,5 % yhdessä kokeessa."), note("Tehoa ei havaittu 300 ihmisen kokeessa."), note("Hinta on 40 euroa.")];
        notes[2].theme = "t02".into();
        let mine = BTreeSet::from([0, 1]);
        let reply = json!({"known":[
            {"text":"Teho oli 12,5 % [3].","notes":[0]},
            {"text":"Teho oli 15 %.","notes":[0]},
            {"text":"Hinta on 40 euroa.","notes":[2, 9_999]},
            {"text":"Ilman pohjaa","notes":[]},
        ],"disputed":[{"text":"Teho vaihtelee.","notes":[0]},{"text":"Teho oli 12,5 % tai nolla 300 ihmisen kokeessa.","notes":[1, 0]}],"missing":["Pitkän ajan teho", ""]});
        let new = read(&reply, &notes, &mine, &Overview::default(), 3, Lang::Fi).unwrap();
        assert_eq!(new.known.iter().map(|p| p.text.as_str()).collect::<Vec<_>>(), ["Teho oli 12,5 %.", "Teho oli 12,5 % yhdessä kokeessa."]);
        assert_eq!((new.disputed.len(), new.disputed[0].notes.clone(), new.missing.len(), new.seen), (1, vec![0, 1], 1, 3));
        assert!(read(&json!({"known":[{"text":"x","notes":[7]}],"missing":["y"]}), &notes, &mine, &new, 3, Lang::Fi).is_none());
        // A contradiction that the model forgot is kept. A settled contradiction is removed.
        notes.push(note("Uusi mittaus tehtiin 2025."));
        let mine = BTreeSet::from([0, 1, 3]);
        let forgot = read(&json!({"known":[{"text":"Uusi mittaus tehtiin 2025.","notes":[3]}]}), &notes, &mine, &new, 4, Lang::Fi).unwrap();
        assert_eq!((forgot.disputed.len(), forgot.known.len()), (1, 3));
        let solved = read(&json!({"known":[{"text":"Teho jäi toistamatta.","notes":[0, 1, 3]}]}), &notes, &mine, &new, 4, Lang::Fi).unwrap();
        assert_eq!((solved.disputed.len(), solved.known.len()), (0, 1));
        // The form that goes into the request stays within the given space.
        assert!(forgot.brief(160).to_string().len() <= 200 && forgot.brief(9_000)["disputed"][0].as_str().unwrap().contains("300"));
    }
}
