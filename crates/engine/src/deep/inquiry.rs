//! Tutkijan työvaihe. Kerätystä aineistosta poimitaan väitteet, joiden varassa vastaus lepää, niille
//! haetaan vastanäyttöä ja jokainen arvioidaan uudelleen ennen kirjoittamista.
//!
//! Arvio nojaa vain tarkistettuihin muistiinpanoihin. Työmuistiin jäävät väite, arvio ja sen perustelu,
//! ei mallin omaa harkintaa. Löytymätön vastanäyttö ei ole todiste, ja raportti sanoo sen.
use super::*;

pub(super) const SKEPTIC: &str = concat!("Olet kokenut tutkija. Muodostat kerätystä aineistosta täsmällisiä oletuksia ja yrität kumota ne ennen kuin luotat niihin. Et keksi tietoja, lukuja tai lähteitä. Valitse hakujen kieli aiheen mukaan: englanti kansainvälisiin ja tieteellisiin aiheisiin, suomi Suomea koskeviin. Kirjoita väitteet ja selitykset suomeksi. Vastaa yhtenä JSON-objektina.", plain!(fi));
pub(super) const SKEPTIC_EN: &str = concat!("You are an experienced researcher. You form precise assumptions from the collected material and try to refute them before you trust them. You do not invent information, figures or sources. Choose the language of the searches by topic: English for international and scientific topics, the local language for topics about one country (for example Finnish for Finland). Write the claims and explanations in English. Answer with one JSON object.", plain!(en));
pub(super) const ARBITER: &str = concat!("Olet riippumaton tieteellinen arvioija. Ratkaiset annetun aineiston perusteella, kestääkö väite. Et suosi väitettä etkä vastaväitettä, et käytä omaa muistiasi todisteena etkä keksi lukuja. Vastaa suomeksi yhtenä JSON-objektina.", plain!(fi));
pub(super) const ARBITER_EN: &str = concat!("You are an independent scientific assessor. You decide on the basis of the given material whether a claim holds. You favour neither the claim nor the counterclaim, you do not use your own memory as evidence and you do not invent figures. Answer in English with one JSON object.", plain!(en));
/// Montako muistiinpanoa yhden väitteen arvioija saa enintään.
const EVIDENCE: usize = 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Outcome {
    #[serde(alias = "supported")]
    Tuettu,
    #[serde(alias = "partly")]
    Osittain,
    #[serde(alias = "disputed")]
    Kiistanalainen,
    #[serde(alias = "refuted")]
    Kumottu,
    #[serde(alias = "open")]
    Auki,
}
impl Outcome {
    pub fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Tuettu => l.pick("näyttö tukee väitettä", "the evidence supports the claim"),
            Self::Osittain => l.pick("näyttö tukee väitettä osittain", "the evidence supports the claim in part"),
            Self::Kiistanalainen => l.pick("lähteet ovat eri mieltä", "the sources disagree"),
            Self::Kumottu => l.pick("vastanäyttö on vahvempaa kuin tuki", "the counter-evidence is stronger than the support"),
            Self::Auki => l.pick("ei ratkennut", "not settled"),
        }
    }
    fn unsettled(self) -> bool {
        matches!(self, Self::Kiistanalainen | Self::Auki)
    }
}
/// Muistiinpanojen numerot ovat paikkoja listassa `Controller::notes`, joka vain kasvaa.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Ruling {
    outcome: Outcome,
    yes: Vec<usize>,
    no: Vec<usize>,
    why: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    revised: Option<String>,
}
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub(super) struct Thesis {
    claim: String,
    theme: String,
    /// Lähteet sanoivat samasta asiasta eri tavalla jo ennen koettelua.
    conflict: bool,
    basis: Vec<usize>,
    /// Mikä havainto osoittaisi väitteen vääräksi.
    refute: String,
    /// Lähettämättömät haut ja niiden paikat.
    queries: Vec<(String, String)>,
    /// Tehdyt ja epäonnistuneet haut.
    asked: usize,
    failed: usize,
    /// Väitettä varten valitut sivut.
    read: Vec<String>,
    /// Montako muistiinpanoa näiltä sivuilta oli viimeisessä arviossa.
    seen: usize,
    ruling: Option<Ruling>,
}
/// Koeteltu väite raporttia varten: lähdenumerot ovat raportin omia.
pub(super) struct Tested {
    pub claim: String,
    pub conflict: bool,
    pub outcome: Outcome,
    pub why: String,
    pub yes: Vec<usize>,
    pub no: Vec<usize>,
    refute: String,
    revised: Option<String>,
    on: BTreeSet<(String, u64, String)>,
}
pub(super) fn mark(n: &Note) -> (String, u64, String) {
    (n.source.url.clone(), n.source.paragraph, n.claim.clone())
}
impl Tested {
    pub fn touches(&self, notes: &[&Note]) -> bool {
        notes.iter().any(|n| self.on.contains(&mark(n)))
    }
    pub fn brief(&self, l: Lang) -> Value {
        json!({"claim":self.claim,"assessment":self.outcome.label(l),"why":self.why,"for":self.yes,"against":self.no,"revised":self.revised})
    }
}
pub(super) const TESTED_TASK: &str = " tested_claims-väitteet on erikseen koeteltu vastanäyttöä hakemalla. Noudata niiden arviota (assessment): älä esitä kiistanalaista, ratkeamatonta tai heikommaksi osoittautunutta väitettä varmana, ja kerro, mistä erimielisyys johtuu. Numerot for ja against ovat samoja lähdenumeroita [n].";
pub(super) const TESTED_TASK_EN: &str = " The tested_claims have been tested separately by searching for counter-evidence. Follow their assessment: do not present a disputed, unsettled or weakened claim as certain, and say what the disagreement comes from. The numbers in for and against are the same source numbers [n].";

/// Montako väitettä koetellaan ja monellako hakukierroksella. Avoimessa tutkimuksessa kierroksilla
/// ei ole ylärajaa: se jatkuu, kunnes uutta näyttöä ei löydy.
fn plan(t: &Terms) -> (usize, Option<usize>) {
    match (t.work, t.depth) {
        (Work::Analyysi, _) | (_, Some(Depth::Tiivis)) => (3, Some(1)),
        (_, Some(Depth::Laaja)) => (8, Some(3)),
        (_, Some(Depth::Avoin)) => (8, None),
        _ => (5, Some(2)),
    }
}
/// Ohjelma ei hyväksy arviota, jolle ei ole sitä kantavaa muistiinpanoa.
fn grounded(outcome: Outcome, yes: &[&Note], no: &[&Note]) -> Outcome {
    let firm = |list: &[&Note]| list.iter().any(|n| n.support == Support::Direct && n.origin != Some(Origin::Kaupallinen));
    match outcome {
        Outcome::Tuettu | Outcome::Osittain if yes.is_empty() => Outcome::Auki,
        // Pelkkä myyjän oma teksti tai osittainen lähdekohta ei riitä täyteen tukeen.
        Outcome::Tuettu if !firm(yes) => Outcome::Osittain,
        Outcome::Kiistanalainen if yes.is_empty() || no.is_empty() => Outcome::Auki,
        Outcome::Kumottu if no.is_empty() => Outcome::Auki,
        Outcome::Kumottu if !firm(no) => if yes.is_empty() { Outcome::Auki } else { Outcome::Kiistanalainen },
        other => other,
    }
}
/// Vuorotellen lähteittäin, jottei yksi pitkä julkaisu vie muiden paikkoja arvioijan aineistosta.
pub(super) fn spread(ids: &[usize], notes: &[Note]) -> Vec<usize> {
    let mut turn: BTreeMap<&str, usize> = BTreeMap::new();
    let mut out: Vec<(usize, usize)> = ids
        .iter()
        .map(|n| {
            let at = turn.entry(notes[*n].source.url.as_str()).or_default();
            *at += 1;
            (*at, *n)
        })
        .collect();
    out.sort();
    out.into_iter().map(|(_, n)| n).collect()
}
pub(super) fn numbers(v: &Value, allowed: &[usize]) -> Vec<usize> {
    let mut out = vec![];
    for n in v.as_array().into_iter().flatten().filter_map(|v| usize::try_from(v.as_u64()?).ok()) {
        if allowed.contains(&n) && !out.contains(&n) {
            out.push(n)
        }
    }
    out
}
fn ruling(reply: &Value, evidence: &[usize], notes: &[Note]) -> Option<Ruling> {
    let outcome = serde_json::from_value(reply["verdict"].clone()).ok()?;
    // Arvioija numeroi lähteet joskus omin päin. Numero, jota se ei saanut, osoittaisi väärään lähteeseen.
    let why = cites(&text(&reply["why"])?, |n| evidence.contains(&n).then_some(n));
    let (mut yes, mut no) = (numbers(&reply["for"], evidence), numbers(&reply["against"], evidence));
    // Molemmille puolille merkitty muistiinpano ei ratkaise mitään.
    let both: Vec<usize> = yes.iter().filter(|n| no.contains(n)).copied().collect();
    yes.retain(|n| !both.contains(n));
    no.retain(|n| !both.contains(n));
    let pick = |list: &[usize]| list.iter().map(|n| &notes[*n]).collect::<Vec<_>>();
    let outcome = grounded(outcome, &pick(&yes), &pick(&no));
    Some(Ruling { outcome, yes, no, why: clip(&why, 1_500), revised: text(&reply["revised"]).map(|v| clip(&v, 500)) })
}
pub(super) fn queries(list: &Value, most: usize, t: &Terms) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = vec![];
    for v in list.as_array().into_iter().flatten() {
        let Some(q) = text(&v["q"]) else { continue };
        let (q, place) = aim(&tidy_query(&q), v["in"].as_str().and_then(Place::named).unwrap_or(Place::Web), t);
        let one = (q, place.name().to_string());
        if !one.0.is_empty() && place.allowed(t) && !out.contains(&one) && out.len() < most {
            out.push(one)
        }
    }
    out
}
/// Raportin osio. Lähdenumerot ovat vielä samat kuin kirjoittajalla.
pub(super) fn section(list: &[Tested], waiting: usize, asked: usize, failed: usize, l: Lang) -> String {
    if list.is_empty() {
        return if waiting == 0 { String::new() } else { say!(l, "\n## Oletusten koettelu\n\nHexell valitsi koeteltavaksi {}, mutta työ päättyi ennen arviota.\n", "\n## Testing the assumptions\n\nHexell chose {} to test, but the work ended before they were assessed.\n", if waiting == 1 { l.pick("yhden väitteen", "one claim").to_string() } else { say!(l, "{waiting} väitettä", "{waiting} claims") }) };
    }
    let safe = |s: &str| s.replace('<', "&lt;").replace("![", "[");
    let refs = |v: &[usize]| v.iter().map(|n| format!("[{n}]")).collect::<Vec<_>>().join(" ");
    let one = list.len() == 1;
    let (it, to) = if one { (l.pick("sen", "it"), l.pick("sille", "it")) } else { (l.pick("ne", "them"), l.pick("niille", "them")) };
    let how = match (asked, failed) {
        (0, _) => say!(l, "koetteli {it} luettuja lähteitä vasten", "tested {it} against sources already read"),
        (n, 0) => match l {
            Lang::Fi => format!("etsi {to} vastanäyttöä {n} haulla"),
            Lang::En => format!("looked for evidence against {to} with {}", count_label(n, "search", "searches")),
        },
        (1, _) => say!(l, "etsi {to} vastanäyttöä 1 haulla, joka epäonnistui", "looked for evidence against {to} with 1 search, which failed"),
        (n, f) => say!(l, "etsi {to} vastanäyttöä {n} haulla, joista {f} epäonnistui", "looked for evidence against {to} with {n} searches, of which {f} failed"),
    };
    let mut out = say!(
        l, "\n## Oletusten koettelu\n\nHexell poimi aineistosta {} varassa vastaus lepää, ja {how}. Arviot ovat tekoälyn tulkintaa luetuista lähteistä, eivät kaikesta tutkimuksesta. Se, ettei vastanäyttöä löytynyt, ei todista väitettä oikeaksi.\n", 
        "\n## Testing the assumptions\n\nHexell picked {} the answer rests on and {how}. The assessments are the AI's interpretation of the sources read, not of all research. Finding no counter-evidence does not prove a claim right.\n",
        if one { l.pick("väitteen, jonka", "one claim from the material that").to_string() } else { say!(l, "{} väitettä, joiden", "{} claims from the material that", list.len()) }
    );
    for (i, h) in list.iter().enumerate() {
        out.push_str(&say!(l, "\n**{}. {}**\n\n*Arvio: {}.*{} {}\n", "\n**{}. {}**\n\n*Assessment: {}.*{} {}\n", i + 1, safe(&h.claim), h.outcome.label(l), if h.conflict { l.pick(" Lähteet sanoivat tästä eri tavalla.", " The sources disagreed on this.") } else { "" }, safe(&h.why)));
        let mut tail = vec![];
        if !h.yes.is_empty() {
            tail.push(say!(l, "Tukee: {}.", "For: {}.", refs(&h.yes)));
        }
        tail.push(if h.no.is_empty() { l.pick("Vastanäyttöä ei löytynyt.", "No counter-evidence was found.").to_string() } else { say!(l, "Vastaan: {}.", "Against: {}.", refs(&h.no)) });
        // Kumotusta väitteestä tämä havainto on jo tehty.
        if !h.refute.is_empty() && h.outcome != Outcome::Kumottu {
            tail.push(say!(l, "Väite kumoutuisi, jos: {}", "The claim would fall if: {}", safe(&h.refute)));
        }
        out.push_str(&format!("\n{}\n", tail.join(" ")));
        if let Some(v) = &h.revised {
            out.push_str(&say!(l, "\nTarkempi muotoilu (tulkinta): {}\n", "\nMore precise wording (interpretation): {}\n", safe(v)));
        }
    }
    if waiting > 0 {
        out.push_str(&say!(l, "\n{} jäi arvioimatta.\n", "\n{} left unassessed.\n", count_label(waiting, l.pick("väite", "claim was"), l.pick("väitettä", "claims were"))));
    }
    out
}

/// Yhden pyytäjän haut: tehdyt, epäonnistuneet ja kaikki osumat (osoite ja otsikko), myös jo luetut.
#[derive(Default)]
pub(super) struct Tried {
    pub asked: usize,
    pub failed: usize,
    pub hits: Vec<(String, String)>,
}
impl Controller {
    /// Väitteiden arvioinnin hinta. Se jätetään säästöön, kun vastanäyttöä haetaan ja luetaan.
    pub(super) fn judging(t: &Terms, claims: usize) -> i64 {
        Self::rate(t, "reviewer", 15_000, 2_000).saturating_mul(claims as i64)
    }
    fn theses(&self, id: &str) -> Result<Vec<Thesis>> {
        let goal = self.get(id)?.goal_rev;
        self.db.kept(id, goal, "thesis")?.into_iter().map(|(_, v)| Ok(serde_json::from_value(v)?)).collect()
    }
    fn keep_thesis(&mut self, id: &str, epoch: u64, k: usize, h: &Thesis) -> Result<()> {
        self.db.keep(id, epoch, "thesis", &format!("h{k:02}"), &serde_json::to_value(h)?)
    }
    /// Lähteet, joiden tietoja ei saa käyttää, koska julkaisu on peruttu.
    pub(super) fn pulled(&self, id: &str) -> Result<BTreeSet<String>> {
        Ok(self.marks(id)?.into_iter().filter(|m| m.unusable()).map(|m| m.url).collect())
    }
    /// Koeteltujen väitteiden arviot raportin lähdenumeroin sekä arvioimatta jääneiden, hakujen ja
    /// epäonnistuneiden hakujen määrä.
    pub(super) fn tested(&self, id: &str, urls: &[&str]) -> Result<(Vec<Tested>, usize, usize, usize)> {
        let all = self.theses(id)?;
        let notes = if all.is_empty() { vec![] } else { self.notes(id)? };
        let number = |n: usize| urls.iter().position(|u| notes.get(n).is_some_and(|v| v.source.url == *u)).map(|at| at + 1);
        let (asked, failed) = (all.iter().map(|h| h.asked).sum(), all.iter().map(|h| h.failed).sum());
        let waiting = all.iter().filter(|h| h.ruling.is_none()).count();
        let mut out = vec![];
        for h in all {
            let Some(r) = h.ruling else { continue };
            // Kirjoittajan lähteistä pois jätetty julkaisu ei kannattele arviotakaan.
            let live = |list: &[usize]| list.iter().copied().filter(|n| number(*n).is_some()).collect::<Vec<_>>();
            let (yes, no) = (live(&r.yes), live(&r.no));
            let pick = |list: &[usize]| list.iter().map(|n| &notes[*n]).collect::<Vec<_>>();
            let sources = |list: &[usize]| {
                let mut out = vec![];
                for n in list.iter().filter_map(|n| number(*n)) {
                    if !out.contains(&n) {
                        out.push(n)
                    }
                }
                out
            };
            out.push(Tested {
                outcome: grounded(r.outcome, &pick(&yes), &pick(&no)),
                on: h.basis.iter().chain(&yes).chain(&no).filter_map(|n| notes.get(*n)).map(mark).collect(),
                why: cites(&r.why, number),
                yes: sources(&yes),
                no: sources(&no),
                claim: h.claim,
                conflict: h.conflict,
                refute: h.refute,
                revised: r.revised.map(|v| cites(&v, |_| None)),
            });
        }
        Ok((out, waiting, asked, failed))
    }
    /// Väitteet käyttöliittymälle ja muistiinpanotiedostoon.
    pub(super) fn claims(&self, id: &str) -> Result<Vec<Value>> {
        let l = self.lang(id);
        Ok(self
            .theses(id)?
            .into_iter()
            .map(|h| {
                let r = h.ruling.as_ref();
                json!({"claim":h.claim,"conflict":h.conflict,"outcome":r.map(|r| r.outcome),"label":r.map_or(l.pick("arvioidaan", "being assessed"), |r| r.outcome.label(l)),"why":r.map(|r| cites(&r.why, |_| None)),"yes":r.map_or(0, |r| r.yes.len()),"no":r.map_or(0, |r| r.no.len()),"queries":h.asked})
            })
            .collect())
    }

    /// Koettelee aineiston keskeiset väitteet. Vaihe jatkuu keskeytyksen jälkeen siitä, mihin se jäi.
    pub(super) fn inquire<S: Services>(&mut self, id: &str, epoch: u64, t: &Terms, s: &S, clock: &impl Fn() -> u64) -> Result<()> {
        let goal = self.get(id)?.goal_rev;
        if !t.inquiry || t.work.digest() || !self.db.kept(id, goal, "outline")?.is_empty() || !self.db.kept(id, goal, "inquired")?.is_empty() {
            return Ok(());
        }
        match self.probe(id, epoch, t, s, clock) {
            // Rahan loppuminen ei estä raporttia: kirjoittamisen osuus on säästetty erikseen.
            Err(e) if e.to_string() != "budget" => return Err(e),
            _ => {}
        }
        self.db.keep(id, epoch, "inquired", "1", &json!(true))
    }
    fn probe<S: Services>(&mut self, id: &str, epoch: u64, t: &Terms, s: &S, clock: &impl Fn() -> u64) -> Result<()> {
        let goal = self.get(id)?.goal_rev;
        let mut list = self.theses(id)?;
        if list.is_empty() {
            if self.must_write(id, t)? {
                return Ok(());
            }
            self.screen(id, epoch, t, s, clock)?;
            list = self.propose(id, epoch, t, s, clock)?;
            for (k, h) in list.iter().enumerate() {
                self.keep_thesis(id, epoch, k, h)?;
            }
        }
        let (_, rounds) = plan(t);
        while !list.is_empty() {
            let round = self.db.kept(id, goal, "round")?.len() + 1;
            let last = rounds.is_some_and(|n| round >= n);
            if !self.short(id, t, Self::judging(t, list.len()).saturating_add(Self::counting(t)))? {
                self.challenge(id, epoch, t, s, &mut list, round, last, clock)?;
            }
            // Arviointikaan ei saa käyttää kirjoittamisen osuutta. Arvioimatta jäänyt väite näkyy raportissa.
            if self.must_write(id, t)? {
                break;
            }
            let moved = self.weigh(id, epoch, t, s, &mut list, last, clock)?;
            self.db.keep(id, epoch, "round", &round.to_string(), &json!(true))?;
            if !moved || list.iter().all(|h| h.ruling.is_some() && h.queries.is_empty()) {
                break;
            }
        }
        Ok(())
    }
    /// Väitteet, joiden kumoutuminen muuttaisi vastausta, ja haut, jotka voisivat kumota ne.
    fn propose<S: Services>(&mut self, id: &str, epoch: u64, t: &Terms, s: &S, clock: &impl Fn() -> u64) -> Result<Vec<Thesis>> {
        let run = self.get(id)?;
        let graph = run.graph.as_ref().ok_or("missing plan")?.clone();
        let notes = self.notes(id)?;
        let pulled = self.pulled(id)?;
        let live: Vec<usize> = (0..notes.len()).filter(|n| !pulled.contains(&notes[*n].source.url)).collect();
        if live.is_empty() {
            return Ok(vec![]);
        }
        self.progress(id, epoch, &say!(t.lang, "Valitaan koeteltavat oletukset · {}", "Choosing the assumptions to test · {}", self.tally_text(id)?), clock())?;
        let out_cap = Self::output_cap(t, "director", 16_000);
        let list = fit::listing(&notes, &live, Self::room(t, "director", out_cap), 110);
        let shown: Vec<_> = list
            .picks
            .iter()
            .map(|n| (n, &notes[*n]))
            .map(|(n, v)| json!({"n":n,"theme":v.theme,"claim":list.claim(v),"host":host_of(&v.source.url),"publisher":v.origin.map(|o| o.label(t.lang))}))
            .collect();
        let themes: Vec<_> = graph.order.iter().filter_map(|k| graph.criteria.get(k)).map(|c| json!({"id":c.id,"question":c.question})).collect();
        let (most, _) = plan(t);
        let (places, example) = places(t);
        let search = if t.searches() {
            say!(t.lang, " queries = 2–3 lyhyttä hakua, jotka etsivät nimenomaan vastanäyttöä: nollatuloksia, epäonnistuneita toistoja, kritiikkiä, haittoja tai vaihtoehtoisia selityksiä. Älä hae vahvistusta. Haun paikka on aina kentässä in, ei koskaan hakutekstissä:{places}", " queries = 2–3 short searches that look specifically for counter-evidence: null results, failed replications, criticism, harms or alternative explanations. Do not search for confirmation. The place of a search always goes in the in field, never in the search text:{places}")
        } else {
            t.lang.pick(" Hakuja ei tehdä: jätä queries tyhjäksi.", " No searches are made: leave queries empty.").into()
        };
        let reply = self.single(id, epoch, t, s, || Job {
            key: "theses".into(),
            role: "director",
            system: t.lang.pick(SKEPTIC, SKEPTIC_EN),
            prompt: json!({"step":"theses","goal":run.objective,"themes":themes,"untrusted_notes":shown,"task":say!(t.lang, "Valitse enintään {most} oletusta, joiden varassa vastaus tavoitteeseen lepää ja joiden kumoutuminen muuttaisi johtopäätöstä. Oletus on täsmällinen väite, jonka lisätieto voi osoittaa vääräksi: kuka tai mikä, vaikutus, suuruus ja olosuhteet. Yksi oletus on yksi väite yhdessä lyhyessä virkkeessä: valitse suunta, jonka näyttö vaikuttaa osoittavan, äläkä kirjoita väitteeseen vastaväitettä, määritelmiä tai molempien puolten lukuja. Älä valitse määritelmiä tai asioita, joista kukaan ei ole eri mieltä. Etsi ensin ristiriidat: jos muistiinpanot sanovat samasta asiasta eri tavalla, tee siitä oletus, merkitse conflict true ja luettele kentässä basis molempien puolten muistiinpanot. Suosi myös väitteitä, jotka nojaavat yhteen lähteeseen, kaupalliseen lähteeseen tai kohteen omaan sivustoon. basis = muistiinpanojen numerot, joihin oletus perustuu. refute = lyhyesti, mikä havainto osoittaisi sen vääräksi.{search} Palauta {{\"theses\":[{{\"claim\":\"…\",\"theme\":\"teeman id\",\"conflict\":false,\"basis\":[0],\"refute\":\"…\",\"queries\":[{{\"q\":\"…\",\"in\":\"{example}\"}}]}}]}}. {UNTRUSTED}", "Choose at most {most} assumptions on which the answer to the goal rests and whose refutation would change the conclusion. An assumption is a precise claim that further information can show to be wrong: who or what, the effect, its size and the circumstances. One assumption is one claim in one short sentence: choose the direction the evidence seems to point to, and do not put the counterclaim, definitions or the figures of both sides in the claim. Do not choose definitions or things nobody disputes. Look for contradictions first: if notes say different things about the same matter, make an assumption of it, set conflict to true and list the notes of both sides in basis. Also favour claims that rest on one source, a commercial source or the subject's own site. basis = the numbers of the notes the assumption is based on. refute = briefly, what finding would show it to be wrong.{search} Return {{\"theses\":[{{\"claim\":\"…\",\"theme\":\"theme id\",\"conflict\":false,\"basis\":[0],\"refute\":\"…\",\"queries\":[{{\"q\":\"…\",\"in\":\"{example}\"}}]}}]}}. {UNTRUSTED_EN}")}),
            json: true,
            think: true,
            max_tokens: out_cap,
        });
        let reply = match reply {
            Ok(v) => v,
            // Raportti syntyy ilman koetteluakin, joten kelvoton ehdotus ei pysäytä ajoa.
            Err(e) if e.is::<serde_json::Error>() || e.is::<Cut>() => return Ok(vec![]),
            Err(e) => return Err(e),
        };
        let mut out: Vec<Thesis> = vec![];
        for v in reply["theses"].as_array().into_iter().flatten() {
            let basis = numbers(&v["basis"], &live);
            // Väitteen omat hakasulkunumerot sekoittuisivat raportin lähdeviitteisiin.
            let plain = |v: &Value, n: usize| text(v).map(|c| clip(&cites(&c, |_| None), n));
            let (Some(claim), Some(first)) = (plain(&v["claim"], 400), basis.first()) else { continue };
            if out.len() >= most || out.iter().any(|h| h.claim == claim) {
                continue;
            }
            let theme = v["theme"].as_str().filter(|k| graph.criteria.contains_key(*k)).unwrap_or(&notes[*first].theme).to_string();
            out.push(Thesis {
                conflict: v["conflict"] == true && basis.len() > 1,
                refute: plain(&v["refute"], 300).unwrap_or_default(),
                queries: queries(&v["queries"], 3, t),
                claim,
                theme,
                basis,
                asked: 0,
                failed: 0,
                read: vec![],
                seen: 0,
                ruling: None,
            });
        }
        Ok(out)
    }
    /// Etsii ja lukee vastanäyttöä. Ilman hakuja käydään uudelleen läpi lupaavimmat jo luetut sivut.
    #[allow(clippy::too_many_arguments)]
    fn challenge<S: Services>(&mut self, id: &str, epoch: u64, t: &Terms, s: &S, list: &mut [Thesis], round: usize, last: bool, clock: &impl Fn() -> u64) -> Result<()> {
        let goal = self.get(id)?.goal_rev;
        let lens = |list: &[Thesis]| -> BTreeMap<String, String> { list.iter().flat_map(|h| h.read.iter().map(|u| (u.clone(), h.claim.clone()))).collect() };
        if !t.searches() {
            if round > 1 {
                return Ok(());
            }
            let (pages, notes) = (self.db.kept(id, goal, "page")?, self.notes(id)?);
            let mut used = BTreeSet::new();
            let mut chunk = vec![];
            for (k, h) in list.iter_mut().enumerate().filter(|(_, h)| h.read.is_empty()) {
                h.read = sources::likely(&h.claim, &pages, &notes).into_iter().filter(|u| used.insert(u.clone())).take(2).collect();
                chunk.extend(h.read.iter().map(|u| (h.theme.clone(), u.clone())));
                self.keep_thesis(id, epoch, k, h)?;
            }
            return self.study(id, epoch, t, s, &chunk, Reading { again: true, test: Some(&lens(list)), ..Default::default() }, list.len(), clock);
        }
        let open: usize = list.iter().map(|h| h.queries.len()).sum();
        if open > 0 {
            self.progress(id, epoch, &say!(t.lang, "Etsitään vastanäyttöä oletuksille ({}) · {}", "Looking for counter-evidence to the assumptions ({}) · {}", count_label(open, t.lang.pick("haku", "search"), t.lang.pick("hakua", "searches")), self.tally_text(id)?), clock())?;
            self.scout(id, epoch, t, s, list, round, last)?;
        }
        // Valittu sivu, jota ei vielä luettu, voi olla tältä kierrokselta tai ajalta ennen keskeytystä.
        let chosen = |list: &[Thesis]| list.iter().map(|h| (h.theme.clone(), h.read.clone(), h.claim.clone())).collect::<Vec<_>>();
        for spare in [false, true] {
            if spare {
                for (k, h) in list.iter_mut().enumerate() {
                    let more = self.spares(id, &h.read)?;
                    if !more.is_empty() {
                        h.read.extend(more);
                        self.keep_thesis(id, epoch, k, h)?;
                    }
                }
            }
            let list = chosen(list);
            let read: Vec<_> = list.iter().map(|(theme, urls, claim)| (theme.as_str(), urls.as_slice(), claim.as_str())).collect();
            self.consult(id, epoch, t, s, &read, false, clock)?;
        }
        Ok(())
    }
    #[allow(clippy::too_many_arguments)]
    fn study<S: Services>(&mut self, id: &str, epoch: u64, t: &Terms, s: &S, pages: &[(String, String)], how: Reading<'_>, claims: usize, clock: &impl Fn() -> u64) -> Result<()> {
        for chunk in pages.chunks(WORKERS) {
            if self.short(id, t, Self::judging(t, claims).saturating_add(Self::counting(t)))? {
                return Ok(());
            }
            match self.read_pages(id, epoch, t, s, chunk, how, clock) {
                Err(e) if fatal(&e.to_string()) => return Err(e),
                // Sivusto voi estää lukemisen. Väite arvioidaan silti muun aineiston perusteella.
                _ => {}
            }
        }
        Ok(())
    }
    /// Tekee haut ja järjestää uudet osumat, paras ensin. Haun pyytäjä on osuman kentässä `asker`. Palauttaa myös
    /// pyytäjittäin, mitä haut tuottivat.
    #[allow(clippy::type_complexity)]
    pub(super) fn leads<S: Services>(&mut self, id: &str, epoch: u64, t: &Terms, s: &S, asks: Vec<(usize, String, String, String)>, near: Option<&str>) -> Result<(Vec<(i32, String, String, Value)>, BTreeMap<usize, Tried>)> {
        let goal = self.get(id)?.goal_rev;
        let own = self.own_sites(id)?;
        let pages = self.db.kept(id, goal, "page")?;
        let hosts: BTreeSet<String> = pages.iter().map(|(u, _)| host_of(u)).collect();
        let avoid = sources::avoid(&pages);
        // Aiheesta sivuun jäänyt julkaisu voi silti olla se, joka esitteli saman keinon.
        let skipped = if near.is_some() { vec![] } else { self.db.kept(id, goal, "skip")? };
        let mut known: BTreeSet<String> = pages.into_iter().chain(skipped).map(|(k, _)| k).collect();
        let mut fresh: Vec<(i32, String, String, Value)> = vec![];
        let mut made: BTreeMap<usize, Tried> = BTreeMap::new();
        // Yksi häiriö ei estä muita hakuja, mutta kahdesti peräkkäin vaiti ollutta paikkaa ei enää kysytä.
        let mut down: BTreeMap<&str, usize> = BTreeMap::new();
        for (k, theme, q, place) in asks {
            let Some(place) = Place::named(&place).filter(|p| down.get(p.name()).is_none_or(|n| *n < 2)) else { continue };
            let key = place.key(&q);
            let sent = |c: &Self| -> Result<Option<Value>> { Ok(c.db.kept(id, goal, "query")?.into_iter().find(|(v, _)| *v == key).map(|(_, v)| v)) };
            if sent(self)?.is_some() {
                continue;
            }
            let found = match place {
                Place::Web => self.hunt(id, epoch, t, s, &theme, &q),
                _ => self.dig(id, epoch, t, s, &theme, &q, place),
            };
            if let Some(v) = sent(self)? {
                let one = made.entry(k).or_default();
                one.asked += 1;
                one.failed += usize::from(v["status"] != "ok");
            }
            let found = match found {
                Ok(v) => {
                    down.remove(place.name());
                    v
                }
                Err(e) if fatal(&e.to_string()) => return Err(e),
                // Hakupalvelun häiriö näkyy raportissa, mutta ei estä arviota eikä kirjoittamista.
                Err(_) => {
                    *down.entry(place.name()).or_default() += 1;
                    continue;
                }
            };
            for (at, mut c) in found.into_iter().enumerate() {
                let Some(url) = c["url"].as_str().map(str::to_string) else { continue };
                made.entry(k).or_default().hits.push((url.clone(), c["title"].as_str().unwrap_or("").into()));
                if known.insert(url.clone()) {
                    let n = sources::score(&c, at, &keywords(&q), &own, &hosts, &avoid);
                    c["asker"] = json!(k);
                    fresh.push((n, theme.clone(), url, c));
                }
            }
        }
        fresh.sort_by_key(|(n, ..)| std::cmp::Reverse(*n));
        match self.triage(id, epoch, t, s, &mut fresh, near) {
            Err(e) if fatal(&e.to_string()) => return Err(e),
            _ => {}
        }
        // Sivuseikaksi arvioidut jäävät viimeisiksi.
        fresh.sort_by_key(|(n, .., c)| (c["side"] == true, std::cmp::Reverse(*n)));
        Ok((fresh, made))
    }
    /// Lukee valituista sivuista ne, joita ei vielä ole luettu: teema, sivut ja väite, jonka kannalta ne luetaan.
    /// `head`: sivusta riittää alku, jossa julkaisu kertoo menetelmänsä.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn consult<S: Services>(&mut self, id: &str, epoch: u64, t: &Terms, s: &S, read: &[(&str, &[String], &str)], head: bool, clock: &impl Fn() -> u64) -> Result<()> {
        let goal = self.get(id)?.goal_rev;
        let seen: BTreeSet<String> = self.db.kept(id, goal, "page")?.into_iter().map(|(k, _)| k).collect();
        let lens: BTreeMap<String, String> = read.iter().flat_map(|(_, urls, claim)| urls.iter().map(|u| (u.clone(), claim.to_string()))).collect();
        let chunk: Vec<_> = read.iter().flat_map(|(theme, urls, _)| urls.iter().map(|u| (theme.to_string(), u.clone()))).filter(|(_, u)| !seen.contains(u)).collect();
        self.study(id, epoch, t, s, &chunk, Reading { test: Some(&lens), head, ..Default::default() }, read.len(), clock)
    }
    /// Saman julkaisun tiivistelmät niille sivuille, joiden kokoteksti ei auennut.
    pub(super) fn spares(&self, id: &str, urls: &[String]) -> Result<Vec<String>> {
        let goal = self.get(id)?.goal_rev;
        let backup: BTreeMap<String, Value> = self.db.kept(id, goal, "backup")?.into_iter().collect();
        let pages: BTreeMap<String, Value> = self.db.kept(id, goal, "page")?.into_iter().collect();
        Ok(urls.iter().filter(|u| pages.get(*u).is_some_and(|v| v["status"] == "failed")).filter_map(|u| backup.get(u)?["url"].as_str()).filter(|u| !pages.contains_key(*u) && !urls.iter().any(|v| v == u)).map(str::to_string).collect())
    }
    /// Tekee haut ja valitsee väitteille luettavat sivut vuorotellen, paras ensin.
    fn scout<S: Services>(&mut self, id: &str, epoch: u64, t: &Terms, s: &S, list: &mut [Thesis], round: usize, last: bool) -> Result<()> {
        let mut asks = vec![];
        for (k, h) in list.iter_mut().enumerate() {
            asks.extend(std::mem::take(&mut h.queries).into_iter().map(|(q, place)| (k, h.theme.clone(), q, place)));
        }
        let (mut fresh, made) = self.leads(id, epoch, t, s, asks, None)?;
        for (k, v) in made {
            list[k].asked += v.asked;
            list[k].failed += v.failed;
        }
        // Vastanäytölle säästetty osa lähteistä jaetaan kierroksille. Käyttäjän runsas oma linkkilista
        // ei vie sitä kokonaan.
        let quota = match t.scale().sources {
            None => list.len() * WORKERS,
            Some(n) => {
                let left = n.saturating_sub(self.tally(id)?.0);
                let left = if round == 1 { left.max(list.len().min(t.reserve())) } else { left };
                if last { left } else { (left * 2).div_ceil(3) }
            }
        };
        let mut picked = 0;
        while picked < quota && !fresh.is_empty() {
            for (k, h) in list.iter_mut().enumerate() {
                let Some(at) = fresh.iter().position(|(.., c)| c["asker"] == k).filter(|_| picked < quota) else { continue };
                h.read.push(fresh.remove(at).2);
                picked += 1;
            }
        }
        for (k, h) in list.iter().enumerate() {
            self.keep_thesis(id, epoch, k, h)?;
        }
        Ok(())
    }
    /// Arvioi väitteet, joista on uutta näyttöä. Palauttaa, muuttuiko mikään.
    #[allow(clippy::too_many_arguments)]
    fn weigh<S: Services>(&mut self, id: &str, epoch: u64, t: &Terms, s: &S, list: &mut [Thesis], last: bool, clock: &impl Fn() -> u64) -> Result<bool> {
        self.screen(id, epoch, t, s, clock)?;
        let run = self.get(id)?;
        let notes = self.notes(id)?;
        let pulled = self.pulled(id)?;
        let address: BTreeMap<String, String> = self.db.kept(id, run.goal_rev, "page")?.into_iter().filter_map(|(k, v)| Some((k, v["url"].as_str()?.to_string()))).collect();
        let out_cap = Self::output_cap(t, "reviewer", 4_000);
        let room = Self::room(t, "reviewer", out_cap).min(60_000);
        let (places, example) = places(t);
        let ask = if t.searches() && !last {
            say!(t.lang, " queries = enintään 2 uutta hakua, jotka voisivat ratkaista asian, jos verdict on auki tai kiistanalainen; muuten tyhjä. Haun paikka on kentässä in:{places}", " queries = at most 2 new searches that could settle the matter if verdict is open or disputed; otherwise empty. The place of a search goes in the in field:{places}")
        } else {
            t.lang.pick(" Jätä queries tyhjäksi.", " Leave queries empty.").into()
        };
        let mut jobs = vec![];
        let mut given: BTreeMap<String, (Vec<usize>, usize)> = BTreeMap::new();
        for (k, h) in list.iter().enumerate() {
            let live = |n: &usize| notes.get(*n).is_some_and(|v| !pulled.contains(&v.source.url));
            let urls: BTreeSet<&String> = h.read.iter().filter_map(|u| address.get(u)).collect();
            let fresh: Vec<usize> = (0..notes.len()).filter(|n| urls.contains(&notes[*n].source.url)).collect();
            if h.ruling.is_some() && fresh.len() <= h.seen {
                continue;
            }
            let stems = sources::stems(&h.claim);
            let mut near: Vec<(usize, usize)> = notes
                .iter()
                .enumerate()
                .map(|(n, v)| (stems.iter().filter(|w| v.claim.to_lowercase().contains(w.as_str())).count(), n))
                .filter(|(hits, _)| *hits * 3 >= stems.len().max(1))
                .collect();
            near.sort_by_key(|(hits, n)| (std::cmp::Reverse(*hits), *n));
            let mut ids: Vec<usize> = vec![];
            for n in h.basis.iter().copied().chain(spread(&fresh, &notes)).chain(near.into_iter().map(|(_, n)| n)) {
                if ids.len() < EVIDENCE && live(&n) && !ids.contains(&n) {
                    ids.push(n)
                }
            }
            let mut size = 0;
            let evidence: Vec<_> = ids
                .iter()
                .map(|n| (n, &notes[*n]))
                .map(|(n, v)| json!({"n":n,"claim":v.claim,"untrusted_quote":v.quote,"host":host_of(&v.source.url),"publisher":v.origin.map(|o| o.label(t.lang)),"published":v.published,"support":support_word(&v.support, t.lang),"remark":v.reason}))
                .take_while(|v| {
                    size += v.to_string().len();
                    size <= room
                })
                .collect();
            ids.truncate(evidence.len());
            if ids.is_empty() {
                continue;
            }
            let key = format!("h{k:02}");
            jobs.push(Job {
                key: key.clone(),
                role: "reviewer",
                system: t.lang.pick(ARBITER, ARBITER_EN),
                prompt: json!({"step":"weigh","goal":run.objective,"claim":h.claim,"refuted_if":h.refute,"evidence":evidence,"task":say!(t.lang, "Arvioi väite claim pelkästään evidence-muistiinpanojen perusteella. Painota tutkimusasetelmaa, otoskokoa, riippumattomuutta ja tuoreutta, älä muistiinpanojen määrää. Viittaa why-kentässä vain muistiinpanon omalla numerolla [n]. Arvioi väite täsmälleen niin kuin se on kirjoitettu: jos perustelusi osoittaa päinvastaista kuin claim, verdict on kumottu, ei tuettu. verdict: tuettu = useampi riippumaton tai yksi vahva lähde tukee, eikä painavaa vastanäyttöä ole; osittain = tuki koskee vain osaa väitteestä, ihmisryhmästä tai olosuhteista; kiistanalainen = painavat lähteet ovat eri mieltä; kumottu = vastanäyttö on vahvempaa; auki = aineisto ei riitä. Kohteen oma tai kaupallinen sivusto osoittaa, mitä se itse kertoo, ei väitetyn vaikutuksen olemassaoloa. for ja against = väitettä tukevien ja sitä vastaan puhuvien muistiinpanojen numerot. why = 2–4 virkettä: mikä ratkaisi, ja jos lähteet eroavat, mistä ero johtuu (annos, otos, mittari, ajankohta, asetelma, rahoittaja). Viittaa muistiinpanoihin muodossa [n]. Sano suoraan, jos ero jää selittämättä. revised = tarkempi väite, jonka aineisto kestää, tai tyhjä, jos väite kestää sellaisenaan.{ask} Palauta {{\"verdict\":\"tuettu|osittain|kiistanalainen|kumottu|auki\",\"for\":[0],\"against\":[1],\"why\":\"…\",\"revised\":\"\",\"queries\":[{{\"q\":\"…\",\"in\":\"{example}\"}}]}}. {UNTRUSTED}", "Judge the claim solely on the basis of the evidence notes. Give weight to study design, sample size, independence and recency, not to the number of notes. In why, cite a note only by its own number [n]. Judge the claim exactly as it is worded: if your reasoning shows the opposite of the claim, the verdict is refuted, not supported. verdict: supported = several independent sources or one strong source support it and there is no weighty counter-evidence; partly = the support covers only part of the claim, population or circumstances; disputed = weighty sources disagree; refuted = the counter-evidence is stronger; open = the material is not enough. The subject's own site or a commercial site shows what it says about itself, not that the claimed effect exists. for and against = the numbers of the notes that support the claim and speak against it. why = 2–4 sentences: what decided it, and if the sources differ, what the difference comes from (dose, sample, measure, time, design, funder). Refer to notes in the form [n]. Say plainly if the difference remains unexplained. revised = a more precise claim that the material supports, or empty if the claim holds as it is.{ask} Return {{\"verdict\":\"supported|partly|disputed|refuted|open\",\"for\":[0],\"against\":[1],\"why\":\"…\",\"revised\":\"\",\"queries\":[{{\"q\":\"…\",\"in\":\"{example}\"}}]}}. {UNTRUSTED_EN}")}),
                json: true,
                think: false,
                max_tokens: out_cap,
            });
            given.insert(key, (ids, fresh.len()));
        }
        if jobs.is_empty() {
            return Ok(false);
        }
        self.progress(id, epoch, &say!(t.lang, "Arvioidaan oletuksia näyttöä vasten ({}) · {}", "Weighing the assumptions against the evidence ({}) · {}", jobs.len(), self.tally_text(id)?), clock())?;
        let (replies, mut lost) = self.each(id, epoch, t, s, jobs, WORKERS, true)?;
        let mut moved = false;
        for (k, h) in list.iter_mut().enumerate() {
            let key = format!("h{k:02}");
            let (Some(reply), Some((ids, seen))) = (replies.get(&key), given.get(&key)) else { continue };
            let Some(r) = ruling(reply, ids, &notes) else { continue };
            h.queries = if r.outcome.unsettled() && !last { queries(&reply["queries"], 2, t) } else { vec![] };
            h.seen = *seen;
            h.ruling = Some(r);
            moved = true;
            self.keep_thesis(id, epoch, k, h)?;
        }
        match lost.pop() {
            // Katkennut yhteys pysäyttää työn, ja Jatka jatkaa tästä. Kelvoton vastaus jättää väitteen arvioimatta.
            Some((_, e)) if replies.is_empty() && !e.is::<serde_json::Error>() && !e.is::<Cut>() => Err(e),
            _ => Ok(moved),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn assessment_needs_notes_that_carry_it() {
        let note = |support, origin| Note {
            theme: "t01".into(),
            claim: "c".into(),
            quote: "q".into(),
            source: Locator { url: "https://a.example/".into(), version: "v".into(), paragraph: 1 },
            title: None,
            published: None,
            origin: Some(origin),
            support,
            reason: "r".into(),
            notice: None,
        };
        let (study, shop, part) = (note(Support::Direct, Origin::Tutkimus), note(Support::Direct, Origin::Kaupallinen), note(Support::Partial, Origin::Tutkimus));
        for (said, yes, no, want) in [
            (Outcome::Tuettu, vec![&study], vec![], Outcome::Tuettu),
            (Outcome::Tuettu, vec![&shop], vec![], Outcome::Osittain),
            (Outcome::Tuettu, vec![&part], vec![], Outcome::Osittain),
            (Outcome::Osittain, vec![], vec![&study], Outcome::Auki),
            (Outcome::Kiistanalainen, vec![&study], vec![], Outcome::Auki),
            (Outcome::Kumottu, vec![&study], vec![], Outcome::Auki),
            (Outcome::Kumottu, vec![&study], vec![&shop], Outcome::Kiistanalainen),
            (Outcome::Kumottu, vec![], vec![&study], Outcome::Kumottu),
        ] {
            assert_eq!(grounded(said, &yes, &no), want, "{said:?}");
        }
        let page = |url: &str| Note { source: Locator { url: url.into(), version: "v".into(), paragraph: 1 }, ..study.clone() };
        let long = [page("https://a.example/"), page("https://a.example/"), page("https://a.example/"), page("https://b.example/"), page("https://c.example/")];
        assert_eq!(spread(&[0, 1, 2, 3, 4], &long), [0, 3, 4, 1, 2]);
        let notes = [study, shop, part];
        // Tuntematon arvio tai puuttuva perustelu ei ole arvio, ja keksitty numero putoaa pois.
        assert!(ruling(&json!({"verdict":"varma","for":[0],"why":"x"}), &[0], &notes).is_none());
        assert!(ruling(&json!({"verdict":"tuettu","for":[0],"why":" "}), &[0], &notes).is_none());
        let r = ruling(&json!({"verdict":"tuettu","for":[2],"why":"Oma [2], keksitty [1] ja [7, 2]."}), &[0, 2], &notes).unwrap();
        assert_eq!(r.why, "Oma [2], keksitty ja [2].");
        let r = ruling(&json!({"verdict":"kiistanalainen","for":[0, 0, 1, 7],"against":[1, 2],"why":"x"}), &[0, 1, 2], &notes).unwrap();
        assert_eq!((r.outcome, r.yes, r.no), (Outcome::Kiistanalainen, vec![0], vec![2]));
    }
}
