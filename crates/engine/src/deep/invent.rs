//! Invention mode. The model makes several different suggestions about the same problem, and the checker chooses one of them.
//! A precise description with pseudocodes is written of the chosen one. Hexell looks in the sources for whether the idea has already been published, and
//! the laboratory compares it with a simpler alternative. The result decides whether the proposal is corrected, whether it is
//! presented or whether we move on to the next idea.
//!
//! All the later stages get the same proposal. The ideas, descriptions, comparison and assessments stay in the working memory, not
//! the model's own reasoning. The report does not claim the idea to be proven new: a search can only show that the idea is known.
use super::lab::{dot, Outcome};
use super::reasoning::{plain, shorten, unlink};
use super::*;

pub(super) const INVENTOR: &str = concat!("Olet kekseliäs ja kurinalainen menetelmien kehittäjä. Etsit ratkaisuja, joita ei vielä käytetä, mutta tunnet nykyiset menetelmät etkä nimeä vanhaa ideaa uudeksi. Kuvaat ideasi niin tarkasti, että toinen voi toteuttaa sen ja osoittaa sen vääräksi. Et keksi tutkimuksia, lähteitä tai tuloksia. Kirjoita suomeksi. Vastaa yhtenä JSON-objektina.", plain!(fi));
pub(super) const INVENTOR_EN: &str = concat!("You are an inventive and disciplined developer of methods. You look for solutions that are not in use yet, but you know the current methods and do not rename an old idea as new. You describe your idea so precisely that someone else can implement it and prove it wrong. You do not invent studies, sources or results. Write in English. Answer with one JSON object.", plain!(en));
pub(super) const EXAMINER: &str = concat!("Olet riippumaton ja ankara asiantuntija, joka arvioi uusia menetelmiä. Tunnet vakiintuneet menetelmät ja huomaat, kun idea on tuttu uudella nimellä, kuvaus on vajaa tai vertailu on liian helppo. Et suosi ideaa etkä keksi lähteitä. Kirjoita suomeksi. Vastaa yhtenä JSON-objektina.", plain!(fi));
pub(super) const EXAMINER_EN: &str = concat!("You are an independent and strict expert who assesses new methods. You know the established methods and notice when an idea is an old one under a new name, when a description is incomplete or when a comparison is too easy. You do not favour the idea and you do not invent sources. Write in English. Answer with one JSON object.", plain!(en));
/// For the planner: this stage collects only the background.
pub(super) const BACKGROUND: &str = "Käyttäjä haluaa uuden idean, menetelmän tai ratkaisun, ja se keksitään vasta tämän vaiheen jälkeen. Kerää nyt vain sen tausta: mikä täsmällinen ongelma on ja mistä se johtuu, miten nykyiset ratkaisut toimivat, missä ne jäävät vajaiksi ja mitä on jo kokeiltu, ja miten onnistuminen mitataan. Älä tee teemaa uudelle ehdotukselle.";
pub(super) const BACKGROUND_EN: &str = "The user wants a new idea, method or solution, and it is invented only after this step. Now collect only its background: what the precise problem is and what causes it, how the current solutions work, where they fall short and what has already been tried, and how success is measured. Do not make a theme for the new proposal.";
/// For the reasoner: an invention of one's own does not belong in the claims of the background. It would later compete with the chosen idea (D55).
pub(super) const NO_INVENTING: &str = " Käyttäjän pyytämä uusi idea keksitään vasta tämän vaiheen jälkeen, joten älä ehdota tai kuvaa uutta menetelmää äläkä kirjoita väitteitä uudesta algoritmista. Väitteet koskevat vain ongelmaa, sen syitä, nykyisiä ratkaisuja, niiden rajoja ja onnistumisen mittaamista.";
pub(super) const NO_INVENTING_EN: &str = " The new idea the user asked for is invented only after this step, so do not propose or describe a new method and do not write claims about a new algorithm. The claims deal only with the problem, its causes, the current solutions, their limits and how success is measured.";
/// When the idea has been chosen but its precise description is missing.
const IDEA_OUTLINE: &str = " Raportin alussa on jo osio, jossa valittu idea (proposal) kuvataan. Siitä ei ole täsmällistä kuvausta, pseudokoodia eikä kokeita. Suunnittele luvut sen taustaksi: mikä ongelma on, miten nykyiset ratkaisut toimivat ja missä ne jäävät vajaiksi. Älä tee lukua toiselle uudelle menetelmälle. Jos muistiinpano kuvaa muuta uutta menetelmää kuin proposal, jätä se pois luvuista.";
const IDEA_OUTLINE_EN: &str = " The report already opens with a section that describes the chosen idea (proposal). It has no precise description, pseudocode or experiments. Plan the chapters as its background: what the problem is, how the current solutions work and where they fall short. Do not make a chapter for another new method. If a note describes a new method other than the proposal, leave it out of the chapters.";
const IDEA_CHAPTER: &str = " proposal on tutkimuksen valitsema idea, joka on kuvattu raportin alussa. Siitä on vain lyhyt kuvaus, ei pseudokoodia eikä kokeita (status). Se on raportin ainoa uusi ehdotus: käytä siitä samaa nimeä, älä täydennä sen yksityiskohtia omasta päästäsi äläkä esitä muuta menetelmää tutkimuksen algoritmina. Ehdotus ei ole lähde, joten sille ei merkitä viitettä.";
const IDEA_CHAPTER_EN: &str = " proposal is the idea the study chose, described at the beginning of the report. There is only a short description of it, no pseudocode and no experiments (status). It is the only new proposal in the report: use the same name for it, do not fill in its details yourself and do not present any other method as the study's algorithm. The proposal is not a source, so it gets no citation.";
const IDEA_SUMMARY: &str = " Tutkimuksen piti tuottaa uusi ehdotus, mutta se jäi kesken: valittu idea on kohdassa proposal, eikä siitä ole täsmällistä kuvausta eikä kokeita. Sano se heti alussa ja kuvaa idea lyhyesti samalla nimellä. Älä esitä muuta menetelmää tutkimuksen ehdotuksena.";
const IDEA_SUMMARY_EN: &str = " The study was meant to produce a new proposal, but it was left unfinished: the chosen idea is in proposal, and there is no precise description of it and no experiments. Say so right at the beginning and describe the idea briefly under the same name. Do not present any other method as the study's proposal.";
/// When there is no proposal at all.
const NONE_OUTLINE: &str = " Tutkimuksessa ei syntynyt kelpaavaa ehdotusta, ja raportin alku kertoo sen. Suunnittele luvut ongelmasta ja nykyisistä ratkaisuista. Älä tee lukua uudelle menetelmälle, ja jätä pois muistiinpanot, jotka kuvaavat sellaista.";
const NONE_OUTLINE_EN: &str = " The study produced no usable proposal, and the beginning of the report says so. Plan the chapters on the problem and the current solutions. Do not make a chapter for a new method, and leave out notes that describe one.";
const NONE_CHAPTER: &str = " Tutkimuksessa ei syntynyt kelpaavaa ehdotusta, joten älä esitä mitään menetelmää tutkimuksen omana uutena algoritmina.";
const NONE_CHAPTER_EN: &str = " The study produced no usable proposal, so do not present any method as the study's own new algorithm.";
const NONE_SUMMARY: &str = " Tutkimuksen piti tuottaa uusi ehdotus, mutta kelpaavaa ehdotusta ei syntynyt. Sano se heti alussa.";
const NONE_SUMMARY_EN: &str = " The study was meant to produce a new proposal, but no usable proposal was produced. Say so right at the beginning.";

/// What the writers get of the study's proposal. All parts of the report use the same idea.
pub(super) enum Pitch {
    /// Another working mode: there is not supposed to be a proposal.
    Unasked,
    Nothing,
    /// The chosen idea without a precise description.
    Idea(Value),
    Full(Value),
}
impl Pitch {
    pub(super) fn value(&self) -> Option<&Value> {
        match self {
            Self::Idea(v) | Self::Full(v) => Some(v),
            Self::Unasked | Self::Nothing => None,
        }
    }
    /// Without the pseudocode, which is already at the beginning of the report.
    pub(super) fn brief(&self) -> Self {
        match self {
            Self::Unasked => Self::Unasked,
            Self::Nothing => Self::Nothing,
            Self::Idea(v) => Self::Idea(v.clone()),
            Self::Full(v) => Self::Full(hint(v)),
        }
    }
    pub(super) fn size(&self) -> usize {
        self.value().map_or(0, |v| v.to_string().len())
    }
    pub(super) fn outline(&self, l: Lang) -> Option<&'static str> {
        match self {
            Self::Unasked => None,
            Self::Nothing => Some(l.pick(NONE_OUTLINE, NONE_OUTLINE_EN)),
            Self::Idea(_) => Some(l.pick(IDEA_OUTLINE, IDEA_OUTLINE_EN)),
            Self::Full(_) => Some(l.pick(OUTLINE_TASK, OUTLINE_TASK_EN)),
        }
    }
    pub(super) fn chapter(&self, l: Lang) -> &'static str {
        match self {
            Self::Unasked => "",
            Self::Nothing => l.pick(NONE_CHAPTER, NONE_CHAPTER_EN),
            Self::Idea(_) => l.pick(IDEA_CHAPTER, IDEA_CHAPTER_EN),
            Self::Full(_) => l.pick(CHAPTER_TASK, CHAPTER_TASK_EN),
        }
    }
    /// The instruction for the summary. A finished proposal has an instruction of its own, otherwise the ordinary instruction is supplemented.
    pub(super) fn summary(&self, plain: &str, l: Lang) -> String {
        match self {
            Self::Unasked => plain.into(),
            Self::Nothing => format!("{plain}{}", l.pick(NONE_SUMMARY, NONE_SUMMARY_EN)),
            Self::Idea(_) => format!("{plain}{}", l.pick(IDEA_SUMMARY, IDEA_SUMMARY_EN)),
            Self::Full(_) => l.pick(SUMMARY_TASK, SUMMARY_TASK_EN).into(),
        }
    }
}
/// A chosen idea of which there is no description yet: the work was interrupted after the choice.
fn chosen(ideas: &[Idea], plans: &[Plan]) -> Option<usize> {
    (0..ideas.len()).rev().find(|k| ideas[*k].fate == Fate::Kehitteilla && plans.iter().all(|p| p.idea != *k))
}
/// The place where the pseudocode is put only after the references have been numbered. Otherwise `x[1]` would turn into a source reference.
pub(super) const CODE: &str = "\u{e000}pseudokoodi\u{e000}";
/// The instruction for the outliner, the writer of a chapter and the summary.
pub(super) const OUTLINE_TASK: &str = " Raportin alussa on jo osio, jossa ehdotus (proposal), sen pseudokoodi, uutuustarkistus ja kokeet kuvataan. Suunnittele luvut sen taustaksi: mikä ongelma on, miten nykyiset ratkaisut toimivat ja missä ne jäävät vajaiksi, miksi ehdotus muuttaisi asiaa ja missä se ei toimi. Pidä tausta tiiviinä: valitse vain ne menetelmät, joihin ehdotusta verrataan, äläkä esittele koko alaa. Älä tee lukua pseudokoodille.";
pub(super) const OUTLINE_TASK_EN: &str = " The report already opens with a section that describes the proposal, its pseudocode, the novelty check and the experiments. Plan the chapters as its background: what the problem is, how the current solutions work and where they fall short, why the proposal would change things and where it does not work. Keep the background tight: choose only the methods the proposal is compared with, and do not survey the whole field. Do not make a chapter for the pseudocode.";
pub(super) const CHAPTER_TASK: &str = " proposal on tutkimuksen oma ehdotus, joka on kuvattu raportin alussa. Liitä luvun asia siihen, kun se auttaa lukijaa, ja käytä siitä samaa nimeä. Älä toista pseudokoodia, älä muuta ehdotusta äläkä lupaa siitä enempää kuin kohdat status, result_depends_on ja novelty sanovat. Älä esitä muuta uutta menetelmää tutkimuksen ehdotuksena. Ehdotus ei ole lähde, joten sille ei merkitä viitettä.";
pub(super) const CHAPTER_TASK_EN: &str = " proposal is the study's own proposal, described at the beginning of the report. Connect the subject of the chapter to it when that helps the reader, and use the same name for it. Do not repeat the pseudocode, do not change the proposal and do not promise more than status, result_depends_on and novelty say. Do not present any other new method as the study's proposal. The proposal is not a source, so it gets no citation.";
pub(super) const SUMMARY_TASK: &str = "Kirjoita raportin alkuun yhteenveto lukijalle, joka lukee vain sen. Käytä väliotsikoita ### Ehdotus lyhyesti (mitä ehdotetaan ja miten se toimii, 1–2 kappaletta), ### Mitä siinä on uutta (täsmälleen novelty-kohdan mukaan, ei enempää), ### Mitä kokeet osoittivat (status ja experiments; kerro aina, mistä oletuksesta tulos riippuu, jos kohta result_depends_on on annettu; jos kokeita ei ole, sano se suoraan), ### Missä se voi pettää ja ### Seuraavat askeleet (täsmälliset kokeet, jotka ratkaisisivat avoimet kohdat). Käytä vain kohtien proposal, experiments ja chapters tietoja ja säilytä chapters-tekstien viitenumerot [n]. Älä kutsu ideaa mullistavaksi tai todistetuksi.";
pub(super) const SUMMARY_TASK_EN: &str = "Write the summary that opens the report, for a reader who reads nothing else. Use the subheadings ### The proposal in short (what is proposed and how it works, 1–2 paragraphs), ### What is new in it (exactly as novelty says, no more), ### What the experiments showed (status and experiments; always say which assumption the result depends on, if result_depends_on is given; if there are none, say so directly), ### Where it may fail and ### Next steps (the exact experiments that would settle the open points). Use only the information in proposal, experiments and chapters, and keep the citation numbers [n] of the chapters texts. Do not call the idea revolutionary or proven.";
/// The maximum length of the pseudocode in lines and the length of one line in characters.
const LINES: usize = 240;
const LINE: usize = 160;
/// How many notes the assessor of novelty gets at most.
const EVIDENCE: usize = 70;
/// This many versions in a row without a better result: developing no longer takes things forward.
const STALE: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
enum Fate {
    Ehdolla,
    Kehitteilla,
    Tunnettu,
    Hylatty,
}
impl Fate {
    fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Ehdolla => l.pick("jäi varalle", "kept in reserve"),
            Self::Kehitteilla => l.pick("kehitettiin pidemmälle", "developed further"),
            Self::Tunnettu => l.pick("on jo tunnettu", "already known"),
            Self::Hylatty => l.pick("hylättiin", "rejected"),
        }
    }
}
#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Idea {
    problem: String,
    name: String,
    what: String,
    why: String,
    /// The simplest current way that must be beaten.
    rival: String,
    breaks: String,
    /// The closest method that the model remembers, and the difference from it. It has not been checked from a source.
    like: String,
    /// The checker's assessment of the candidate.
    #[serde(default)]
    view: String,
    fate: Fate,
    /// Why the idea was left out.
    #[serde(default)]
    cause: String,
    batch: usize,
    /// How many descriptions had been written when the idea arose.
    after: usize,
}
#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Part {
    name: String,
    does: String,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
enum Next {
    #[serde(alias = "ready")]
    Valmis,
    #[serde(alias = "improve")]
    Paranna,
    #[serde(alias = "drop")]
    Hylkaa,
    Tunnettu,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
enum Novelty {
    #[serde(alias = "known")]
    Tunnettu,
    #[serde(alias = "close")]
    Lahella,
    #[serde(alias = "notfound")]
    Eiloytynyt,
    /// The searches did not succeed. Only the program gives this assessment.
    Tarkistamatta,
}
impl Novelty {
    fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Tunnettu => l.pick("idea on jo julkaistu", "the idea has already been published"),
            Self::Lahella => l.pick("läheisiä menetelmiä tunnetaan, mutta sama idea ei tullut vastaan", "close methods are known, but the same idea did not come up"),
            Self::Eiloytynyt => l.pick("samaa ideaa ei löytynyt luetuista lähteistä", "the same idea was not found in the sources read"),
            Self::Tarkistamatta => l.pick("uutuutta ei voitu tarkistaa", "the novelty could not be checked"),
        }
    }
}
#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Match {
    /// A part of the proposal, empty = the whole proposal.
    part: String,
    same: String,
    differs: String,
    /// Positions in the list `Controller::notes`, which only grows.
    notes: Vec<usize>,
}
/// What was found of the same idea.
#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
struct Kin {
    /// The methods remembered by the model that were searched for by name.
    recall: Vec<String>,
    /// The searches not yet sent and their places.
    queries: Vec<(String, String)>,
    asked: usize,
    failed: usize,
    /// A method searched for by name and the page of it that was chosen to be read.
    #[serde(default)]
    sought: Vec<(String, Option<String>)>,
    read: Vec<String>,
    verdict: Option<Novelty>,
    why: String,
    matches: Vec<Match>,
}
/// One version of the proposal: a precise description and which stage its checking has reached.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Plan {
    idea: usize,
    version: usize,
    summary: String,
    inputs: String,
    state: String,
    code: String,
    parts: Vec<Part>,
    cost: String,
    rival: String,
    predicts: String,
    breaks: String,
    /// What changed from the previous version.
    change: String,
    #[serde(default)]
    vets: usize,
    #[serde(default)]
    mended: bool,
    /// The deficiencies found by the checker that the model corrected, and those that remained.
    #[serde(default)]
    fixed: Vec<String>,
    #[serde(default)]
    flaws: Vec<String>,
    #[serde(default)]
    kin: Option<Kin>,
    /// The round of experiments has been made; the value is the reason if no experiments arose.
    #[serde(default)]
    lab: Option<String>,
    #[serde(default)]
    next: Option<Next>,
    #[serde(default)]
    cause: String,
    /// The change wished for in the next version on the basis of the experiments.
    #[serde(default)]
    wish: String,
}
impl Plan {
    fn brief(&self, idea: &Idea) -> Value {
        let parts: Vec<_> = self.parts.iter().enumerate().map(|(i, p)| json!({"part":i + 1,"name":p.name,"does":p.does})).collect();
        json!({"name":idea.name,"version":self.version,"problem":idea.problem,"summary":self.summary,"inputs":self.inputs,"state":self.state,"pseudocode":self.code,"parts":parts,"cost":self.cost,"simplest_alternative":self.rival,"prediction":self.predicts,"fails_if":self.breaks,"weaknesses":self.flaws})
    }
}
/// Ideas at a time, the number of versions to be tested, and the searches and pages to read of one novelty check.
/// In an open study the versions have no upper limit.
struct Pace {
    ideas: usize,
    tries: Option<usize>,
    queries: usize,
    pages: usize,
}
fn pace(t: &Terms) -> Pace {
    match t.depth {
        Some(Depth::Tiivis) => Pace { ideas: 3, tries: Some(1), queries: 4, pages: 8 },
        Some(Depth::Laaja) => Pace { ideas: 7, tries: Some(4), queries: 9, pages: 16 },
        Some(Depth::Avoin) => Pace { ideas: 7, tries: None, queries: 10, pages: 18 },
        _ => Pace { ideas: 5, tries: Some(2), queries: 6, pages: 12 },
    }
}
/// A long line continues on the next line indented deeper. Nothing is left out.
fn wrapped(line: &str) -> Vec<String> {
    let indent = line.len() - line.trim_start().len();
    let deeper = " ".repeat(indent.min(LINE / 4) + 4);
    let (mut out, mut rest) = (vec![], line.to_string());
    while rest.chars().count() > LINE {
        let end = rest.char_indices().nth(LINE).map_or(rest.len(), |(i, _)| i);
        let start = rest.len() - rest.trim_start().len();
        if start >= end {
            rest = format!("{deeper}{}", rest.trim_start());
            continue;
        }
        // A word space from the latter half of the line, otherwise it is cut at a character.
        let at = rest[start..end].rfind(' ').map(|i| i + start).filter(|i| *i > end / 2).unwrap_or(end);
        out.push(rest[..at].trim_end().to_string());
        rest = format!("{deeper}{}", rest[at..].trim_start());
    }
    out.push(rest);
    out
}
/// The name of the method for a search: without the author, and of a publication the title without the abbreviation.
fn called(known: &str) -> String {
    let s = known.split(['(', ';', ',']).next().unwrap_or("").trim();
    let s = match s.split_once(": ") {
        Some((_, title)) if title.split_whitespace().count() > 2 => title,
        Some((name, _)) => name,
        None => s,
    };
    tidy_query(s)
}
/// How certainly a page is, according to its title, about precisely this method. 3 = the title or the part after its colon
/// starts with the name, 2 = the name is in the title as one piece, 1 = at most a fifth of the words of a long name are missing.
fn titled(title: &str, name: &str) -> usize {
    let words = |s: &str| s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_string).collect::<Vec<_>>();
    let (all, wanted) = (words(title), words(name));
    let phrase = wanted.join(" ");
    let long: BTreeSet<_> = wanted.iter().filter(|w| w.chars().count() > 3).collect();
    match () {
        _ if phrase.is_empty() => 0,
        _ if std::iter::once(title).chain(title.split_once(": ").map(|(_, v)| v)).any(|v| words(v).join(" ").starts_with(&phrase)) => 3,
        _ if format!(" {}", all.join(" ")).contains(&format!(" {phrase}")) => 2,
        _ if long.len() >= 4 && long.iter().filter(|w| all.contains(w)).count() * 5 >= long.len() * 4 => 1,
        _ => 0,
    }
}
/// The pseudocode as lines. A code block must not be cut midway, and a line must not look like a heading of the report.
fn listing(v: &Value) -> String {
    let raw = match v {
        Value::Array(list) => list.iter().filter_map(Value::as_str).collect::<Vec<_>>().join("\n"),
        v => v.as_str().unwrap_or("").to_string(),
    };
    let mut lines: Vec<String> = unlink(&raw)
        .lines()
        .filter(|l| !l.trim_start().starts_with("```"))
        .flat_map(|l| {
            let l: String = l.replace('\t', "    ").replace("```", "'''").chars().filter(|c| !c.is_control() && *c != '\u{e000}').collect();
            let l = l.trim_end();
            let body = l.trim_start();
            let hashes = body.bytes().take_while(|b| *b == b'#').count();
            let l = if hashes > 0 { format!("{}//{}", &l[..l.len() - body.len()], &body[hashes..]) } else { l.to_string() };
            wrapped(&l)
        })
        .collect();
    let blank = |l: &String| l.trim().is_empty();
    while lines.first().is_some_and(blank) {
        lines.remove(0);
    }
    while lines.last().is_some_and(blank) {
        lines.pop();
    }
    let shift = lines.iter().filter(|l| !blank(l)).map(|l| l.len() - l.trim_start().len()).min().unwrap_or(0);
    let long = lines.len() > LINES;
    let mut out: Vec<String> = lines.into_iter().take(LINES).map(|l| l.get(shift..).unwrap_or("").to_string()).collect();
    if long {
        out.push("…".into());
    }
    out.join("\n")
}
/// The model may give a list or an object instead of text although it was not asked for. The content is still read, and it does not disappear silently.
fn phrase(v: &Value) -> Value {
    let end = |s: &Value| s.as_str().map(|s| s.trim().trim_end_matches('.').to_string()).filter(|s| !s.is_empty());
    match v {
        Value::Array(all) => json!(all.iter().map(phrase).filter_map(|v| end(&v)).collect::<Vec<_>>().join("; ")),
        Value::Object(o) => json!(o.iter().filter_map(|(k, v)| Some(format!("{k}: {}", end(&phrase(v))?))).collect::<Vec<_>>().join(", ")),
        Value::Number(n) => json!(n.to_string()),
        v => v.clone(),
    }
}
fn list(v: &Value, most: usize, n: usize) -> Vec<String> {
    let one = |v: &Value| match v {
        // For example {"description":"…","correction":"…"}: the deficiency first, the correction and the author after it.
        Value::Object(o) => {
            let last = |k: &str| ["corr", "fix", "kor", "auth", "tek"].iter().any(|p| k.starts_with(p));
            let (after, first): (Vec<_>, Vec<_>) = o.iter().filter_map(|(k, v)| Some((k, phrase(v).as_str()?.trim().to_string()))).filter(|(_, v)| !v.is_empty()).partition(|(k, _)| last(k));
            plain(&json!(first.into_iter().chain(after).map(|(_, v)| v).collect::<Vec<_>>().join(" ")), n)
        }
        v => plain(v, n),
    };
    match v {
        Value::Array(all) => all.iter().filter_map(one).take(most).collect(),
        Value::String(_) => plain(v, n).into_iter().collect(),
        _ => vec![],
    }
}
/// The program accepts the assessment only if a checked note carries it.
fn grounded(v: Novelty, matches: &[Match], notes: &[Note]) -> Novelty {
    let any = matches.iter().any(|m| !m.notes.is_empty());
    let firm = matches.iter().flat_map(|m| &m.notes).any(|n| notes.get(*n).is_some_and(|n| n.support == Support::Direct));
    match v {
        Novelty::Tunnettu if !firm => if any { Novelty::Lahella } else { Novelty::Eiloytynyt },
        Novelty::Lahella if !any => Novelty::Eiloytynyt,
        Novelty::Tarkistamatta => Novelty::Eiloytynyt,
        v => v,
    }
}
fn safe(s: &str) -> String {
    s.replace('<', "&lt;").replace("![", "[")
}
fn cell(s: &str) -> String {
    let s = safe(s).replace('|', "/").replace('\n', " ");
    if s.is_empty() { "–".into() } else { s }
}

impl Controller {
    fn ideas(&self, id: &str) -> Result<Vec<Idea>> {
        let goal = self.get(id)?.goal_rev;
        self.db.kept(id, goal, "idea")?.into_iter().map(|(_, v)| Ok(serde_json::from_value(v)?)).collect()
    }
    fn plans(&self, id: &str) -> Result<Vec<Plan>> {
        let goal = self.get(id)?.goal_rev;
        self.db.kept(id, goal, "spec")?.into_iter().map(|(_, v)| Ok(serde_json::from_value(v)?)).collect()
    }
    fn keep_idea(&mut self, id: &str, epoch: u64, k: usize, h: &Idea) -> Result<()> {
        self.db.keep(id, epoch, "idea", &format!("i{k:04}"), &serde_json::to_value(h)?)
    }
    fn keep_plan(&mut self, id: &str, epoch: u64, k: usize, h: &Plan) -> Result<()> {
        self.db.keep(id, epoch, "spec", &format!("s{k:04}"), &serde_json::to_value(h)?)
    }
    /// A price estimate of developing the proposal without experiments. The collection of the background leaves it in savings.
    pub(super) fn inventing(t: &Terms) -> i64 {
        if !t.invents() {
            return 0;
        }
        let read = Self::rate(t, "researcher", 12_000, 5_000).saturating_mul(if t.searches() { pace(t).pages as i64 } else { 0 });
        Self::rate(t, "director", 20_000, 15_000).saturating_mul(4).saturating_add(Self::rate(t, "reviewer", 15_000, 8_000).saturating_mul(4)).saturating_add(read)
    }
    /// The descriptions of the versions for the experiments: the round of an experiment is the position of the version in this list.
    pub(super) fn subjects(&self, id: &str, t: &Terms) -> Result<Vec<Value>> {
        if !t.invents() {
            return Ok(vec![]);
        }
        let ideas = self.ideas(id)?;
        Ok(self.plans(id)?.iter().filter_map(|p| Some(p.brief(ideas.get(p.idea)?))).collect())
    }
    /// The names of the versions for the experiments, for example "Muistava haku, versio 2" (remembering search, version 2).
    pub(super) fn titles(&self, id: &str) -> Result<Vec<String>> {
        let (l, ideas) = (self.lang(id), self.ideas(id)?);
        Ok(self.plans(id)?.iter().map(|p| say!(l, "{}, versio {}", "{}, version {}", ideas.get(p.idea).map_or("", |i| &i.name), p.version)).collect())
    }
    /// How far each version got: 0 = a known or non-working description, 1 = the main experiment spoke against it,
    /// 2 = not tried, 3 = the main experiment remained unclear, 4 = the main experiment supported it.
    fn ranks(&self, id: &str, plans: &[Plan]) -> Result<Vec<u8>> {
        let mut out = vec![];
        for (k, p) in plans.iter().enumerate() {
            let proof = self.proof(id, k)?;
            out.push(match proof.main {
                _ if p.next == Some(Next::Tunnettu) || p.next == Some(Next::Hylkaa) && proof.done == 0 => 0,
                Some((_, Outcome::Kumoaa)) => 1,
                // The checker rejected the proposal for other reasons although the main experiment supported it.
                Some((_, Outcome::Tukee)) if p.next == Some(Next::Hylkaa) => 3,
                Some((_, Outcome::Tukee)) => 4,
                Some((_, Outcome::Epaselva)) => 3,
                None => 2,
            });
        }
        Ok(out)
    }
    /// The version that comes into the report: the one that did best in the experiments, in a tie the newest.
    fn best(&self, id: &str, plans: &[Plan]) -> Result<Option<usize>> {
        Ok(self.ranks(id, plans)?.into_iter().enumerate().filter(|(_, r)| *r > 0).max_by_key(|(k, r)| (*r, *k)).map(|(k, _)| k))
    }

    /// Develops the proposal on the basis of the background. After an interruption the stage continues from where it was left.
    pub(super) fn invent<S: Services>(&mut self, id: &str, epoch: u64, t: &Terms, s: &S, clock: &impl Fn() -> u64) -> Result<()> {
        let goal = self.get(id)?.goal_rev;
        if !t.invents() || !self.db.kept(id, goal, "outline")?.is_empty() || !self.db.kept(id, goal, "invented")?.is_empty() {
            return Ok(());
        }
        let why = match self.develop(id, epoch, t, s, clock) {
            // Running out of money does not prevent the report: the share of writing has been saved separately.
            Err(e) if e.to_string() == "budget" => "raha",
            other => other?,
        };
        self.db.keep(id, epoch, "invented", "1", &json!(why))
    }
    fn develop<S: Services>(&mut self, id: &str, epoch: u64, t: &Terms, s: &S, clock: &impl Fn() -> u64) -> Result<&'static str> {
        let Pace { tries, .. } = pace(t);
        loop {
            if self.must_write(id, t)? {
                return Ok("raha");
            }
            let mut ideas = self.ideas(id)?;
            let mut plans = self.plans(id)?;
            let ranks = self.ranks(id, &plans)?;
            let open = plans.len().checked_sub(1).filter(|k| plans[*k].next.is_none());
            let Some(k) = open else {
                let last = plans.last();
                if last.is_some_and(|p| p.next == Some(Next::Valmis)) || tries.is_some_and(|n| ranks.iter().filter(|r| **r > 0).count() >= n) {
                    return Ok("");
                }
                let peak = ranks.iter().position(|r| Some(r) == ranks.iter().max());
                if peak.is_some_and(|at| ranks.len() - at > STALE) {
                    return Ok("paikallaan");
                }
                // A new version is not started unless there is enough money for checking it and for the experiments too.
                if last.is_some() && self.short(id, t, (Self::inventing(t) / 2).saturating_add(Self::trying(t)))? {
                    return Ok("raha");
                }
                if let Some(at) = last.filter(|p| p.next == Some(Next::Paranna)).map(|p| p.idea) {
                    self.specify(id, epoch, t, s, &mut ideas, &mut plans, at, false, clock)?;
                    continue;
                }
                // An interruption after the choice must not lose the choice: otherwise the remaining ideas would be compared again (D55).
                if let Some(at) = chosen(&ideas, &plans) {
                    self.specify(id, epoch, t, s, &mut ideas, &mut plans, at, false, clock)?;
                    continue;
                }
                if !ideas.iter().any(|h| h.fate == Fate::Ehdolla) {
                    // Two rounds of ideas without a single valid description: it is not worth asking for more similar ones.
                    let tried: BTreeSet<usize> = ideas.iter().filter(|h| h.after == plans.len()).map(|h| h.batch).collect();
                    if tried.len() >= 2 || self.imagine(id, epoch, t, s, &mut ideas, &plans, clock)? == 0 {
                        return Ok("tyhjä");
                    }
                }
                if let Some(at) = self.choose(id, epoch, t, s, &mut ideas, &plans, clock)? {
                    self.specify(id, epoch, t, s, &mut ideas, &mut plans, at, false, clock)?;
                }
                continue;
            };
            let p = &plans[k];
            if p.vets == 0 || p.mended && p.vets == 1 {
                self.vet(id, epoch, t, s, &mut ideas, &mut plans, k, clock)?;
            } else if !p.flaws.is_empty() && !p.mended {
                let at = p.idea;
                self.specify(id, epoch, t, s, &mut ideas, &mut plans, at, true, clock)?;
            } else if t.searches() && p.kin.as_ref().is_none_or(|v| v.verdict.is_none()) {
                self.trace(id, epoch, t, s, &mut ideas, &mut plans, k, clock)?;
            } else if t.lab && p.lab.is_none() {
                let why = self.lab_round(id, epoch, t, s, k, clock)?;
                if t.unsourced {
                    self.learn(id, epoch, t, clock)?;
                }
                self.db.keep(id, epoch, "lab", "1", &json!(why))?;
                if why == "raha" {
                    return Ok(why);
                }
                plans[k].lab = Some(why.into());
                self.keep_plan(id, epoch, k, &plans[k])?;
            } else {
                let last = tries.is_some_and(|n| ranks.iter().filter(|r| **r > 0).count() >= n);
                self.decide(id, epoch, t, s, &mut ideas, &mut plans, k, last, clock)?;
            }
        }
    }
    /// The background for the model: checked notes or the model's own claims that held.
    fn background(&self, id: &str, t: &Terms, room: usize) -> Result<(Vec<Value>, Vec<Value>)> {
        let run = self.get(id)?;
        let graph = run.graph.as_ref().ok_or("missing plan")?;
        let themes = graph.order.iter().filter_map(|k| graph.criteria.get(k)).map(|c| json!({"id":c.id,"question":c.question})).collect();
        let notes = self.matter(id)?;
        let pulled = self.pulled(id)?;
        let live: Vec<usize> = (0..notes.len()).filter(|n| notes[*n].support != Support::None && !pulled.contains(&notes[*n].source.url)).collect();
        let list = fit::listing(&notes, &live, room, 90);
        Ok((themes, list.picks.iter().map(|n| json!({"theme":notes[*n].theme,"claim":list.claim(&notes[*n]),"status":if t.unsourced { json!(clip(&notes[*n].reason, 120)) } else { json!(host_of(&notes[*n].source.url)) }})).collect()))
    }
    /// What happened to the earlier ideas, so that the same one is not suggested again.
    fn lessons(&self, ideas: &[Idea], l: Lang) -> Vec<Value> {
        ideas.iter().filter(|h| h.fate != Fate::Ehdolla).map(|h| json!({"name":h.name,"what":clip(&h.what, 400),"outcome":h.fate.label(l),"why":clip(&h.cause, 500)})).collect()
    }
    /// New ideas. Returns the number of them.
    #[allow(clippy::too_many_arguments)]
    fn imagine<S: Services>(&mut self, id: &str, epoch: u64, t: &Terms, s: &S, ideas: &mut Vec<Idea>, plans: &[Plan], clock: &impl Fn() -> u64) -> Result<usize> {
        self.progress(id, epoch, &say!(t.lang, "Keksitään ehdotuksia · {}", "Inventing proposals · {}", self.tally_text(id)?), clock())?;
        let run = self.get(id)?;
        let attachments = self.attached(id, t, &run)?;
        // When the user specifies the question further, the previous proposal is the starting point and not a new beginning.
        let earlier = if run.goal_rev > 1 && ideas.is_empty() {
            let old = |kind: &str| self.db.kept(id, run.goal_rev - 1, kind);
            let (was, specs): (Vec<Idea>, Vec<Plan>) = (old("idea")?.into_iter().filter_map(|(_, v)| serde_json::from_value(v).ok()).collect(), old("spec")?.into_iter().filter_map(|(_, v)| serde_json::from_value(v).ok()).collect());
            specs.iter().rev().find(|p| p.next != Some(Next::Tunnettu)).and_then(|p| Some(p.brief(was.get(p.idea)?))).unwrap_or(Value::Null)
        } else {
            Value::Null
        };
        let out_cap = Self::output_cap(t, "director", 14_000);
        let (themes, claims) = self.background(id, t, Self::room(t, "director", out_cap) * 2 / 3)?;
        let (most, lessons) = (pace(t).ideas, self.lessons(ideas, t.lang));
        let reply = self.single(id, epoch, t, s, || Job {
            key: "ideas".into(),
            role: "director",
            system: t.lang.pick(INVENTOR, INVENTOR_EN),
            prompt: json!({"step":"ideas","goal":run.objective,"themes":themes,"untrusted_background":claims,"untrusted_attachments":attachments,"earlier_ideas":lessons,"previous_proposal":earlier,"task":say!(t.lang, "Keksi {most} selvästi erilaista ratkaisuehdotusta tavoitteeseen. Rajaa ensin yksi täsmällinen ongelma (problem), jonka ratkeamisesta olisi hyötyä ja jonka onnistumisen voi mitata. Jokainen ehdotus muuttaa eri asiaa, joten älä anna saman idean muunnelmia. Tunnettujen osien yhdistelmä kelpaa vain, jos yhdistäminen saa aikaan jotain, mihin osat eivät pysty erikseen. name = lyhyt kuvaava nimi. what = mitä tehdään toisin ja millä mekanismilla, niin täsmällisesti, että toinen voisi toteuttaa sen. why = miksi sen pitäisi toimia. rival = yksinkertaisin nykyinen tapa, joka pitää voittaa. breaks = mitattava tulos, joka kaataisi idean. like = lähin tunnettu menetelmä, jonka muistat, ja täsmällinen ero siihen; jos et muista, jätä tyhjäksi. Pelkkä ”opetetaan malli arvioimaan” ei ole mekanismi: kerro, mitä lasketaan ja mistä. Suosi ideaa, jonka ydintä voi kokeilla pienoiskoossa tavallisella tietokoneella. earlier_ideas on jo kokeiltu tai hylätty: ota opiksi syistä äläkä toista niitä. Jos previous_proposal on annettu, kehitä ainakin yksi ehdotus siitä tarkennetun tavoitteen mukaan. Palauta {{\"problem\":\"…\",\"ideas\":[{{\"name\":\"…\",\"what\":\"…\",\"why\":\"…\",\"rival\":\"…\",\"breaks\":\"…\",\"like\":\"…\"}}]}}. {UNTRUSTED}", "Invent {most} clearly different proposals for the goal. First narrow it down to one precise problem whose solution would be useful and whose success can be measured. Each proposal changes a different thing, so do not give variants of one idea. A combination of known parts is acceptable only if combining them achieves something the parts cannot do separately. name = a short descriptive name. what = what is done differently and by which mechanism, so precisely that someone else could implement it. why = why it should work. rival = the simplest current way that it has to beat. breaks = a measurable result that would sink the idea. like = the closest known method you remember and the exact difference from it; leave it empty if you remember none. Merely “a model is trained to judge it” is not a mechanism: say what is computed and from what. Prefer an idea whose core can be tried on a small scale on an ordinary computer. The earlier_ideas have already been tried or rejected: learn from the reasons and do not repeat them. If previous_proposal is given, develop at least one proposal from it to fit the refined goal. Return {{\"problem\":\"…\",\"ideas\":[{{\"name\":\"…\",\"what\":\"…\",\"why\":\"…\",\"rival\":\"…\",\"breaks\":\"…\",\"like\":\"…\"}}]}}. {UNTRUSTED_EN}")}),
            json: true,
            think: true,
            max_tokens: out_cap,
        });
        let reply = match reply {
            Ok(v) => v,
            // A report on the background arises even without a proposal, so an invalid response does not lose the work done.
            Err(e) if e.is::<serde_json::Error>() || e.is::<Cut>() => return Ok(0),
            Err(e) => return Err(e),
        };
        let problem = plain(&reply["problem"], 1_600).unwrap_or_default();
        let (batch, before) = (ideas.iter().map(|h| h.batch + 1).max().unwrap_or(0), ideas.len());
        for v in reply["ideas"].as_array().into_iter().flatten() {
            let (Some(name), Some(what)) = (plain(&v["name"], 90), plain(&v["what"], 1_800)) else { continue };
            if ideas.len() - before >= most || ideas.iter().any(|h| h.name.to_lowercase() == name.to_lowercase() || h.what == what) {
                continue;
            }
            let part = |key: &str, n: usize| plain(&phrase(&v[key]), n).unwrap_or_default();
            ideas.push(Idea { problem: problem.clone(), name, what, why: part("why", 1_000), rival: part("rival", 500), breaks: part("breaks", 500), like: part("like", 500), view: String::new(), fate: Fate::Ehdolla, cause: String::new(), batch, after: plans.len() });
        }
        for (k, h) in ideas.iter().enumerate().skip(before) {
            self.keep_idea(id, epoch, k, h)?;
        }
        Ok(ideas.len() - before)
    }
    /// The checker compares the candidates and chooses one. `None` if none is worth developing.
    #[allow(clippy::too_many_arguments)]
    fn choose<S: Services>(&mut self, id: &str, epoch: u64, t: &Terms, s: &S, ideas: &mut [Idea], plans: &[Plan], clock: &impl Fn() -> u64) -> Result<Option<usize>> {
        let open: Vec<usize> = (0..ideas.len()).filter(|k| ideas[*k].fate == Fate::Ehdolla).collect();
        self.progress(id, epoch, &say!(t.lang, "Verrataan ehdotuksia ({}) ja valitaan yksi · {}", "Comparing the proposals ({}) and choosing one · {}", open.len(), self.tally_text(id)?), clock())?;
        let objective = self.get(id)?.objective;
        let shown: Vec<_> = open.iter().map(|k| (k, &ideas[*k])).map(|(k, h)| json!({"n":k,"name":h.name,"what":h.what,"why":h.why,"simplest_alternative":h.rival,"fails_if":h.breaks,"closest_known":h.like})).collect();
        let (lessons, problem) = (self.lessons(ideas, t.lang), ideas[open[0]].problem.clone());
        let reply = self.single(id, epoch, t, s, || Job {
            key: "choose".into(),
            role: "reviewer",
            system: t.lang.pick(EXAMINER, EXAMINER_EN),
            prompt: json!({"step":"choose","goal":objective,"problem":problem,"ideas":shown,"earlier_ideas":lessons,"task":t.lang.pick("Vertaa ehdotuksia ankarasti ja valitse yksi kehitettäväksi. Arvioi jokaisesta, vastaako se tavoitteeseen, onko mekanismi uskottava, voittaisiko se yksinkertaisimman vaihtoehdon oikeassa käytössä ja voiko sen ydintä kokeilla pienellä koneella. Nimeä kohdassa like lähin menetelmä, jonka muistat, ja kerro ero. Älä valitse ideaa, joka on tunnettu menetelmä uudella nimellä. view = 1–3 virkettä: vahvuus ja pahin heikkous. pick = valitun n. Jos mikään ei ole kehittämisen arvoinen, pick = null. Palauta {\"reviews\":[{\"n\":0,\"view\":\"…\",\"like\":\"…\"}],\"pick\":0,\"why\":\"miksi juuri tämä\"}.", "Compare the proposals strictly and choose one to develop. Judge for each whether it answers the goal, whether the mechanism is plausible, whether it would beat the simplest alternative in real use and whether its core can be tried on a small computer. In like, name the closest method you remember and state the difference. Do not choose an idea that is a known method under a new name. view = 1–3 sentences: the strength and the worst weakness. pick = the n of the chosen one. If none is worth developing, pick = null. Return {\"reviews\":[{\"n\":0,\"view\":\"…\",\"like\":\"…\"}],\"pick\":0,\"why\":\"why this one\"}.")}),
            json: true,
            think: true,
            max_tokens: Self::output_cap(t, "reviewer", 10_000),
        });
        let reply = match reply {
            Ok(v) => v,
            // Without an assessment the first one is developed: the laboratory and the novelty check test it in any case.
            Err(e) if e.is::<serde_json::Error>() || e.is::<Cut>() => json!({"pick":open[0]}),
            Err(e) => return Err(e),
        };
        for v in reply["reviews"].as_array().into_iter().flatten() {
            let Some(k) = v["n"].as_u64().map(|n| n as usize).filter(|n| open.contains(n)) else { continue };
            if let Some(view) = plain(&v["view"], 700) {
                ideas[k].view = view;
            }
            if let Some(like) = plain(&v["like"], 500) {
                ideas[k].like = like;
            }
        }
        let pick = reply["pick"].as_u64().map(|n| n as usize).filter(|n| open.contains(n));
        for k in &open {
            let h = &mut ideas[*k];
            match pick {
                Some(n) if n == *k => {
                    h.fate = Fate::Kehitteilla;
                    h.cause = plain(&reply["why"], 700).unwrap_or_default();
                }
                Some(_) => {}
                None => {
                    h.fate = Fate::Hylatty;
                    h.cause = if h.view.is_empty() { t.lang.pick("Tarkistaja ei pitänyt ideaa kehittämisen arvoisena.", "The checker did not consider the idea worth developing.").into() } else { h.view.clone() };
                }
            }
            self.keep_idea(id, epoch, *k, &ideas[*k])?;
        }
        debug_assert!(plans.iter().all(|p| p.next.is_some()));
        Ok(pick)
    }
    /// Writes a precise description of the idea: the first one, one corrected for deficiencies (`mend`) or one improved on the basis of the experiments.
    #[allow(clippy::too_many_arguments)]
    fn specify<S: Services>(&mut self, id: &str, epoch: u64, t: &Terms, s: &S, ideas: &mut [Idea], plans: &mut Vec<Plan>, at: usize, mend: bool, clock: &impl Fn() -> u64) -> Result<()> {
        let old = plans.last().filter(|p| p.idea == at).cloned();
        let version = old.as_ref().map_or(1, |p| if mend { p.version } else { p.version + 1 });
        let name = ideas[at].name.clone();
        self.progress(id, epoch, &if mend { say!(t.lang, "Korjataan ehdotusta · {name}", "Correcting the proposal · {name}") } else { say!(t.lang, "Kirjoitetaan ehdotus ja pseudokoodi · {name}, versio {version}", "Writing the proposal and its pseudocode · {name}, version {version}") }, clock())?;
        let objective = self.get(id)?.objective;
        let out_cap = Self::output_cap(t, "director", 16_000);
        let (_, claims) = self.background(id, t, Self::room(t, "director", out_cap) / 3)?;
        let idea = ideas[at].clone();
        let mut prompt = json!({"step":"spec","goal":objective,"idea":{"problem":idea.problem,"name":idea.name,"what":idea.what,"why":idea.why,"simplest_alternative":idea.rival,"fails_if":idea.breaks,"closest_known":idea.like,"reviewer":idea.view},"untrusted_background":claims});
        let aim = match &old {
            Some(p) if mend => {
                prompt["current"] = p.brief(&idea);
                prompt["flaws"] = json!(p.flaws);
                t.lang.pick("Tarkistaja löysi kuvauksesta current puutteet, jotka ovat kohdassa flaws. Korjaa ne ja palauta koko kuvaus. Pidä ydinajatus samana. Kerro change-kentässä, mitä korjasit.", "The checker found the flaws listed in flaws in the description current. Correct them and return the whole description. Keep the core idea the same. Say in change what you corrected.")
            }
            Some(p) => {
                prompt["current"] = p.brief(&idea);
                prompt["experiments"] = json!(self.proof(id, plans.len() - 1)?.shown);
                prompt["wish"] = json!(p.wish);
                t.lang.pick("Paranna kuvausta current kokeiden (experiments) perusteella: tee kohdassa wish pyydetty muutos ja palauta koko kuvaus. Muuta vain sitä, minkä tulokset antavat aiheen muuttaa. Kerro change-kentässä, mikä muuttui ja mikä koetulos sen perustelee.", "Improve the description current on the basis of the experiments: make the change asked for in wish and return the whole description. Change only what the results give reason to change. Say in change what changed and which result justifies it.")
            }
            None => t.lang.pick("Kirjoita ideasta täsmällinen kuvaus, jonka perusteella toinen ohjelmoija voi toteuttaa sen kysymättä mitään. Jätä change tyhjäksi.", "Write a precise description of the idea from which another programmer can implement it without asking anything. Leave change empty."),
        };
        prompt["task"] = json!(say!(t.lang, "{aim} summary = 2–4 virkettä: mitä menetelmä tekee ja mikä siinä ratkaisee ongelman. inputs = lähtötiedot ja parametrit oletusarvoineen. state = mitä menetelmä pitää muistissa ja miten se alustetaan. pseudocode = taulukko riveistä, enintään 80, ja rivi on enintään 120 merkkiä: pitkät määrittelyt kuuluvat kenttiin inputs ja state. Jokainen muuttuja määritellään ennen käyttöä, päivityssäännöt kirjoitetaan kaavoina ja sisennys tehdään välilyönneillä. parts = 1–5 osaa, jotka voi poistaa yksi kerrallaan, ja mitä kukin tekee. cost = aika- ja muistikustannus verrattuna yksinkertaisimpaan vaihtoehtoon. rival = täsmällinen vertailukohta ja sen asetukset: yksinkertaisin tapa, joka voisi riittää. predicts = mitattava ennuste, suunta ja suuruus. breaks = tulos, joka kaataa ehdotuksen. Älä väitä mitään kokeilluksi. Palauta {{\"summary\":\"…\",\"inputs\":\"…\",\"state\":\"…\",\"pseudocode\":[\"rivi\",\"    sisennetty rivi\"],\"parts\":[{{\"name\":\"…\",\"does\":\"…\"}}],\"cost\":\"…\",\"rival\":\"…\",\"predicts\":\"…\",\"breaks\":\"…\",\"change\":\"…\"}}. {UNTRUSTED}", "{aim} summary = 2–4 sentences: what the method does and what in it solves the problem. inputs = the inputs and the parameters with default values. state = what the method keeps in memory and how it is initialised. pseudocode = an array of lines, at most 80, each at most 120 characters: long definitions belong in inputs and state. Every variable is defined before use, update rules are written as formulas and indentation is made with spaces. parts = 1–5 parts that can be removed one at a time, and what each does. cost = the time and memory cost compared with the simplest alternative. rival = the exact baseline and its settings: the simplest way that might be enough. predicts = a measurable prediction, direction and size. breaks = the result that sinks the proposal. Do not claim that anything has been tried. Return {{\"summary\":\"…\",\"inputs\":\"…\",\"state\":\"…\",\"pseudocode\":[\"line\",\"    indented line\"],\"parts\":[{{\"name\":\"…\",\"does\":\"…\"}}],\"cost\":\"…\",\"rival\":\"…\",\"predicts\":\"…\",\"breaks\":\"…\",\"change\":\"…\"}}. {UNTRUSTED_EN}"));
        let reply = match self.single(id, epoch, t, s, || Job { key: "spec".into(), role: "director", system: t.lang.pick(INVENTOR, INVENTOR_EN), prompt: prompt.clone(), json: true, think: true, max_tokens: out_cap }) {
            Err(e) if e.is::<serde_json::Error>() || e.is::<Cut>() => Value::Null,
            other => other?,
        };
        let part = |key: &str, n: usize| plain(&phrase(&reply[key]), n).unwrap_or_default();
        let (summary, code) = (part("summary", 1_500), listing(&reply["pseudocode"]));
        // Without pseudocode and a baseline the proposal cannot be implemented or tested.
        let usable = !summary.is_empty() && code.lines().count() >= 2 && !part("rival", 9).is_empty();
        let last = plans.len().checked_sub(1);
        if !usable {
            let l = t.lang;
            return match (last, old) {
                // The correction failed: the previous description stays in force with its deficiencies, and they are shown in the report.
                (Some(k), Some(_)) if mend => {
                    (plans[k].mended, plans[k].vets) = (true, 2);
                    self.keep_plan(id, epoch, k, &plans[k])
                }
                (Some(k), Some(_)) => {
                    plans[k].next = Some(Next::Valmis);
                    plans[k].cause = l.pick("Malli ei saanut parannettua versiota valmiiksi.", "The model could not finish an improved version.").into();
                    self.keep_plan(id, epoch, k, &plans[k])
                }
                _ => {
                    (ideas[at].fate, ideas[at].cause) = (Fate::Hylatty, l.pick("Malli ei saanut ideasta täsmällistä kuvausta pseudokoodeineen.", "The model could not produce a precise description of the idea with pseudocode.").into());
                    self.keep_idea(id, epoch, at, &ideas[at])
                }
            };
        }
        let split = |v: &Value| v.as_str().and_then(|s| s.split_once(':')).map(|(a, b)| json!({"name":a,"does":b})).unwrap_or_else(|| v.clone());
        let parts = reply["parts"].as_array().into_iter().flatten().map(split).filter_map(|v| Some(Part { name: plain(&v["name"], 90)?, does: plain(&v["does"], 900)? })).take(5).collect();
        let fresh = Plan { idea: at, version, summary, inputs: part("inputs", 3_000), state: part("state", 2_000), code, parts, cost: part("cost", 2_000), rival: part("rival", 2_000), predicts: part("predicts", 2_000), breaks: part("breaks", 2_000), change: part("change", 700), vets: 0, mended: false, fixed: vec![], flaws: vec![], kin: None, lab: None, next: None, cause: String::new(), wish: String::new() };
        let k = match (last, old) {
            (Some(k), Some(old)) if mend => {
                // The description of the correction concerns the same version, so the change from the previous version is kept.
                plans[k] = Plan { vets: old.vets, mended: true, fixed: old.flaws, change: old.change, ..fresh };
                k
            }
            _ => {
                plans.push(fresh);
                plans.len() - 1
            }
        };
        self.keep_plan(id, epoch, k, &plans[k])
    }
    /// The checker looks for deficiencies in the description before searches and experiments are spent on it.
    #[allow(clippy::too_many_arguments)]
    fn vet<S: Services>(&mut self, id: &str, epoch: u64, t: &Terms, s: &S, ideas: &mut [Idea], plans: &mut [Plan], k: usize, clock: &impl Fn() -> u64) -> Result<()> {
        let at = plans[k].idea;
        self.progress(id, epoch, &say!(t.lang, "Tarkistaja etsii ehdotuksesta puutteita · {}", "The checker is looking for flaws in the proposal · {}", ideas[at].name), clock())?;
        let (objective, brief) = (self.get(id)?.objective, plans[k].brief(&ideas[at]));
        let reply = match self.single(id, epoch, t, s, || Job {
            key: "vet".into(),
            role: "reviewer",
            system: t.lang.pick(EXAMINER, EXAMINER_EN),
            prompt: json!({"step":"vet","goal":objective,"proposal":brief,"task":t.lang.pick("Lue kuvaus kuin joutuisit toteuttamaan sen huomenna. Etsi puutteet, jotka estäisivät toteutuksen tai tekisivät kokeesta harhaanjohtavan: määrittelemätön muuttuja, ristiriita kuvauksen ja pseudokoodin välillä, askel, jota ei voi laskea annetuista tiedoista, tulevan tiedon käyttö, väärä kustannusarvio, liian heikko vertailukohta tai ennuste, jota ei voi mitata. flaws = enintään 6 täsmällistä puutetta ja kustakin, miten sen voi korjata, kukin yhtenä tekstinä; tyhjä, jos olennaisia puutteita ei ole. Älä listaa tyyliseikkoja. fatal = true vain, jos ydinajatus ei voi toimia edes korjattuna. Palauta {\"flaws\":[\"…\"],\"fatal\":false,\"why\":\"…\"}.", "Read the description as if you had to implement it tomorrow. Look for flaws that would prevent the implementation or make an experiment misleading: an undefined variable, a contradiction between the description and the pseudocode, a step that cannot be computed from the given information, use of future information, a wrong cost estimate, a baseline that is too weak or a prediction that cannot be measured. flaws = at most 6 precise flaws and how to correct each, every one as a single text; empty if there are no essential flaws. Do not list matters of style. fatal = true only if the core idea cannot work even when corrected. Return {\"flaws\":[\"…\"],\"fatal\":false,\"why\":\"…\"}.")}),
            json: true,
            think: true,
            max_tokens: Self::output_cap(t, "reviewer", 10_000),
        }) {
            Err(e) if e.is::<serde_json::Error>() || e.is::<Cut>() => Value::Null,
            other => other?,
        };
        let p = &mut plans[k];
        p.vets += 1;
        p.flaws = list(&reply["flaws"], 6, 1_200);
        if let Some(why) = plain(&reply["why"], 700).filter(|_| reply["fatal"] == true) {
            (p.next, p.cause) = (Some(Next::Hylkaa), why.clone());
            (ideas[at].fate, ideas[at].cause) = (Fate::Hylatty, why);
            self.keep_idea(id, epoch, at, &ideas[at])?;
        }
        self.keep_plan(id, epoch, k, &plans[k])
    }
    /// Has the idea already been published? Searches, reading and comparison one part at a time.
    #[allow(clippy::too_many_arguments)]
    fn trace<S: Services>(&mut self, id: &str, epoch: u64, t: &Terms, s: &S, ideas: &mut [Idea], plans: &mut [Plan], k: usize, clock: &impl Fn() -> u64) -> Result<()> {
        let run = self.get(id)?;
        let theme = run.graph.as_ref().and_then(|g| g.order.first().cloned()).ok_or("missing plan")?;
        let (at, pace) = (plans[k].idea, pace(t));
        let name = ideas[at].name.clone();
        let brief = plans[k].brief(&ideas[at]);
        if plans[k].kin.is_none() {
            self.progress(id, epoch, &say!(t.lang, "Uutuustarkistus · etsitään, onko idea jo julkaistu · {name}", "Novelty check · looking for whether the idea has already been published · {name}"), clock())?;
            // A new version of the same idea continues from what was already read of the previous one.
            let before = plans[..k].iter().rev().find(|p| p.idea == at).and_then(|p| p.kin.clone()).unwrap_or_default();
            let asked: Vec<_> = self.db.kept(id, run.goal_rev, "query")?.iter().rev().take(60).filter_map(|(_, v)| v["query"].as_str().map(str::to_string)).collect();
            let ((places, example), most) = (places(t), pace.queries);
            let reply = match self.single(id, epoch, t, s, || Job {
                key: "kin".into(),
                role: "director",
                system: t.lang.pick(EXAMINER, EXAMINER_EN),
                prompt: json!({"step":"kin","goal":run.objective,"proposal":brief,"closest_known":ideas[at].like,"what_changed":plans[k].change,"previous_queries":asked,"task":say!(t.lang, "Selvitä, onko ehdotus jo julkaistu. known = enintään 6 nimettyä menetelmää, jotka muistat lähimmiksi, myös vanhemmista malleista ja muista käyttökohteista: julkaisun koko otsikko alkukielellä tai, jos et muista sitä varmasti, menetelmän nimi, ja tekijä sulkeissa. Hexell hakee jokaisen niistä erikseen nimellä, joten älä käytä nimiä queries-hauissa. queries = enintään {most} hakua, jotka kuvaavat keinon alan tavallisilla termeillä: mitä laskentaan, opetukseen tai rakenteeseen lisätään ja mitä se saa aikaan. Jätä vähintään joka toisesta hausta käyttökohde pois, koska sama keino on usein julkaistu ensin toisessa yhteydessä. Yhdessä haussa on 2–4 keskeistä sanaa, tärkein ensin: pitkä haku ei löydä mitään. Älä käytä haussa ehdotuksen omaa nimeä, koska kukaan muu ei käytä sitä. Älä toista previous_queries-hakuja. Jos tämä on parannettu versio, hae vain muuttunutta kohtaa. Haun paikka on aina kentässä in, ei koskaan hakutekstissä:{places} Palauta {{\"known\":[\"…\"],\"queries\":[{{\"q\":\"…\",\"in\":\"{example}\"}}]}}.", "Find out whether the proposal has already been published. known = at most 6 named methods that you remember as the closest, also from older models and other uses: the full title of the publication in its original language or, if you do not remember it for certain, the name of the method, and the author in parentheses. Hexell searches for each of them separately by name, so do not use the names in queries. queries = at most {most} searches that describe the means in the usual terms of the field: what is added to the computation, the training or the structure and what it brings about. Leave the use out of at least every second search, because the same means has often been published first in another context. One search has 2–4 key words, the most important first: a long search finds nothing. Do not use the proposal's own name in a search, because nobody else uses it. Do not repeat the previous_queries. If this is an improved version, search only for the part that changed. The place of a search always goes in the in field, never in the search text:{places} Return {{\"known\":[\"…\"],\"queries\":[{{\"q\":\"…\",\"in\":\"{example}\"}}]}}.")}),
                json: true,
                think: true,
                max_tokens: Self::output_cap(t, "director", 6_000),
            }) {
                Err(e) if e.is::<serde_json::Error>() || e.is::<Cut>() => Value::Null,
                other => other?,
            };
            let (mut recall, mut sought, mut read) = (before.recall, before.sought, before.read);
            // A method already read for another idea will do as such.
            let ready: BTreeMap<&str, &String> = plans.iter().filter_map(|p| p.kin.as_ref()).flat_map(|v| &v.sought).filter_map(|(n, u)| Some((n.as_str(), u.as_ref()?))).collect();
            let mut names = vec![];
            for one in list(&reply["known"], 6, 120) {
                let name = called(&one);
                if !recall.contains(&one) {
                    recall.push(one)
                }
                if !name.is_empty() && !sought.iter().any(|(n, _)| *n == name) {
                    let page = ready.get(name.as_str()).map(|u| u.to_string());
                    match &page {
                        Some(u) if !read.contains(u) => read.push(u.clone()),
                        Some(_) => {}
                        None => names.push(name.clone()),
                    }
                    sought.push((name, page));
                }
            }
            let mut queries = inquiry::queries(&reply["queries"], most, t);
            if queries.is_empty() && names.is_empty() && read.is_empty() {
                // An invalid response must not leave the novelty unchecked: a search is made with the beginning of the description.
                let short = |s: &str| s.split_whitespace().take(10).collect::<Vec<_>>().join(" ");
                let own = [short(&ideas[at].like), short(&plans[k].summary)].into_iter().filter(|q| !q.is_empty());
                queries = own.map(|q| (q, example.to_string())).collect();
            }
            // Every name is searched for alone, because a search of many names finds nothing. The names and descriptions alternate,
            // so that each gets its share of what is read.
            let first = [Place::Papers, Place::Web].into_iter().find(|p| p.allowed(t)).map_or(example, Place::name);
            let (mut names, mut rest, mut mixed) = (names.into_iter(), queries.into_iter(), vec![]);
            loop {
                let (name, one) = (names.next(), rest.next());
                if name.is_none() && one.is_none() {
                    break;
                }
                mixed.extend(name.map(|q| (q, first.to_string())));
                mixed.extend(one);
            }
            plans[k].kin = Some(Kin { recall, sought, queries: mixed, asked: before.asked, failed: before.failed, read, ..Default::default() });
            self.keep_plan(id, epoch, k, &plans[k])?;
        }
        let mut kin = plans[k].kin.clone().unwrap_or_default();
        if !kin.queries.is_empty() {
            self.progress(id, epoch, &say!(t.lang, "Uutuustarkistus · {} · {name}", "Novelty check · {} · {name}", count_label(kin.queries.len(), t.lang.pick("haku", "search"), t.lang.pick("hakua", "searches"))), clock())?;
            let queries = std::mem::take(&mut kin.queries);
            let name = |n: usize| kin.sought.iter().position(|(v, page)| *v == queries[n].0 && page.is_none());
            let pages: BTreeSet<String> = self.db.kept(id, run.goal_rev, "page")?.into_iter().filter(|(_, v)| v["status"] == "read").map(|(k, _)| k).collect();
            let asks = queries.iter().enumerate().map(|(n, (q, place))| (n, theme.clone(), q.clone(), place.clone())).collect();
            let near = if kin.recall.is_empty() { plans[k].summary.clone() } else { format!("{} ({})", plans[k].summary, kin.recall.join("; ")) };
            let (mut found, mut made) = self.leads(id, epoch, t, s, asks, Some(&near))?;
            // A method's own page is recognised from the title: the first hit of the search service is often something else.
            let itself = |found: &[(i32, String, String, Value)], n: usize, v: &inquiry::Tried| {
                let open = v.hits.iter().filter(|(u, _)| pages.contains(u) || found.iter().any(|(_, _, url, _)| url == u));
                // Of equally certain ones the first, because the search service ordered the hits.
                open.map(|(u, title)| (titled(title, &queries[n].0), u)).rev().max_by_key(|(sure, _)| *sure).filter(|(sure, _)| *sure > 0).map(|(sure, u)| (sure, u.clone()))
            };
            // A name with which no title of a scientific publication begins is also searched for on the web: it may be a product or a program,
            // and with a short name often only a variation of it is found in a database.
            let lost: Vec<usize> = (0..queries.len()).filter(|n| name(*n).is_some() && queries[*n].1 != Place::Web.name() && made.get(n).and_then(|v| itself(&found, *n, v)).is_none_or(|(sure, _)| sure < 3)).collect();
            if Place::Web.allowed(t) && !lost.is_empty() {
                let asks = lost.iter().map(|n| (*n, theme.clone(), queries[*n].0.clone(), Place::Web.name().to_string())).collect();
                let (more, tried) = self.leads(id, epoch, t, s, asks, Some(&near))?;
                found.extend(more);
                for (n, v) in tried {
                    let one = made.entry(n).or_default();
                    (one.asked, one.failed) = (one.asked + v.asked, one.failed + v.failed);
                    one.hits.extend(v.hits);
                }
            }
            kin.asked += made.values().map(|v| v.asked).sum::<usize>();
            kin.failed += made.values().map(|v| v.failed).sum::<usize>();
            // A page already read for the background will do as such.
            let mut wanted: BTreeMap<usize, String> = made.iter().filter(|(n, _)| name(**n).is_some()).filter_map(|(n, v)| Some((*n, itself(&found, *n, v)?.1))).collect();
            // The number of sources stays roughly within the user's choice, but every version is checked from at least eight
            // sources. Otherwise some of the closest methods found would be left unread.
            let left = t.scale().sources.map_or(usize::MAX, |n| n.saturating_sub(self.tally(id).map_or(0, |v| v.0))).max(8);
            let named: Vec<bool> = (0..queries.len()).map(|n| name(n).is_some()).collect();
            let mut room = pace.pages.min(left);
            for (n, url) in wanted.iter().filter(|(_, u)| pages.contains(*u)) {
                if let Some(one) = kin.sought.iter_mut().find(|(v, _)| *v == queries[*n].0) {
                    one.1 = Some(url.clone());
                }
                if !kin.read.contains(url) {
                    kin.read.push(url.clone());
                }
            }
            wanted.retain(|_, u| !pages.contains(u));
            // First the recognised methods and the best hits of the descriptions, only then guesses at unrecognised names.
            let guess: Vec<bool> = named.iter().enumerate().map(|(n, v)| *v && !wanted.contains_key(&n)).collect();
            let mut first = true;
            while room > 0 && !found.is_empty() {
                for (n, (q, _)) in queries.iter().enumerate().filter(|(n, _)| !(first && guess[*n])) {
                    let top = wanted.remove(&n);
                    let Some(i) = top.as_ref().and_then(|u| found.iter().position(|(_, _, url, _)| url == u)).or_else(|| found.iter().position(|(.., c)| c["asker"] == n)).filter(|_| room > 0) else { continue };
                    let url = found.remove(i).2;
                    if let Some(one) = kin.sought.iter_mut().find(|(v, _)| v == q && top.as_ref() == Some(&url)) {
                        one.1 = Some(url.clone());
                    }
                    kin.read.push(url);
                    room -= 1;
                }
                first = false;
            }
            plans[k].kin = Some(kin.clone());
            self.keep_plan(id, epoch, k, &plans[k])?;
        }
        let claim = say!(t.lang, "Tämä menetelmä on jo tunnettu: {}", "This method is already known: {}", plans[k].summary);
        for spare in [false, true] {
            if spare {
                let more = self.spares(id, &kin.read)?;
                if more.is_empty() {
                    break;
                }
                kin.read.extend(more);
                plans[k].kin = Some(kin.clone());
                self.keep_plan(id, epoch, k, &plans[k])?;
            }
            self.consult(id, epoch, t, s, &[(&theme, &kin.read, &claim)], true, clock)?;
        }
        if self.must_write(id, t)? {
            return Err("budget".into());
        }
        self.screen(id, epoch, t, s, clock)?;
        self.compare(id, epoch, t, s, &brief, &plans[k].parts, &plans[k].summary, &mut kin, clock)?;
        if kin.verdict == Some(Novelty::Tunnettu) {
            (ideas[at].fate, ideas[at].cause) = (Fate::Tunnettu, kin.why.clone());
            (plans[k].next, plans[k].cause) = (Some(Next::Tunnettu), kin.why.clone());
            self.keep_idea(id, epoch, at, &ideas[at])?;
        }
        plans[k].kin = Some(kin);
        self.keep_plan(id, epoch, k, &plans[k])
    }
    /// Compares the proposal with the sources read. The assessment is based only on checked notes.
    #[allow(clippy::too_many_arguments)]
    fn compare<S: Services>(&mut self, id: &str, epoch: u64, t: &Terms, s: &S, brief: &Value, parts: &[Part], summary: &str, kin: &mut Kin, clock: &impl Fn() -> u64) -> Result<()> {
        let l = t.lang;
        let run = self.get(id)?;
        let (notes, pulled) = (self.notes(id)?, self.pulled(id)?);
        let address: BTreeMap<String, String> = self.db.kept(id, run.goal_rev, "page")?.into_iter().filter_map(|(k, v)| Some((k, v["url"].as_str()?.to_string()))).collect();
        let urls: BTreeSet<&String> = kin.read.iter().filter_map(|u| address.get(u)).collect();
        let live: Vec<usize> = (0..notes.len()).filter(|n| notes[*n].support != Support::None && !pulled.contains(&notes[*n].source.url)).collect();
        let fresh: Vec<usize> = live.iter().copied().filter(|n| urls.contains(&notes[*n].source.url)).collect();
        // A background source may also describe the same idea.
        let stems = sources::stems(summary);
        let mut near: Vec<(usize, usize)> = live.iter().filter(|n| !fresh.contains(n)).map(|n| (stems.iter().filter(|w| notes[*n].claim.to_lowercase().contains(w.as_str())).count(), *n)).filter(|(hits, _)| *hits >= 2).collect();
        near.sort_by_key(|(hits, n)| (std::cmp::Reverse(*hits), *n));
        let mut ids = inquiry::spread(&fresh, &notes);
        ids.truncate(EVIDENCE - 15);
        ids.extend(near.into_iter().map(|(_, n)| n).take(EVIDENCE - ids.len()));
        if kin.asked == kin.failed && fresh.is_empty() {
            kin.verdict = Some(Novelty::Tarkistamatta);
            kin.why = l.pick("Yksikään haku ei onnistunut.", "None of the searches succeeded.").into();
            return Ok(());
        }
        // A source read for the background may reveal the idea to be known, but it does not show the idea to be new.
        let blank = l.pick("Uutuutta varten tehdyt haut eivät tuoneet yhtään luettavaa lähdettä, joten uutuudesta ei voi sanoa mitään.", "The searches made for the novelty brought up no readable source, so nothing can be said about the novelty.");
        if ids.is_empty() {
            kin.verdict = Some(Novelty::Tarkistamatta);
            kin.why = blank.into();
            return Ok(());
        }
        self.progress(id, epoch, &say!(l, "Uutuustarkistus · verrataan löydettyihin menetelmiin · {}", "Novelty check · comparing with the methods found · {}", self.tally_text(id)?), clock())?;
        let out_cap = Self::output_cap(t, "reviewer", 8_000);
        let evidence: Vec<_> = ids.iter().map(|n| (n, &notes[*n])).map(|(n, v)| json!({"n":n,"claim":v.claim,"untrusted_quote":v.quote,"source_title":v.title,"host":host_of(&v.source.url),"published":v.published})).collect();
        let weights: Vec<i32> = ids.iter().map(|n| fit::weight(&notes[*n])).collect();
        let (evidence, _) = fit::pack(evidence, &weights, Self::room(t, "reviewer", out_cap).saturating_sub(brief.to_string().len()), "untrusted_quote");
        let reply = match self.single(id, epoch, t, s, || Job {
            key: "match".into(),
            role: "reviewer",
            system: l.pick(EXAMINER, EXAMINER_EN),
            prompt: json!({"step":"match","goal":run.objective,"proposal":brief,"evidence":evidence,"task":say!(l, "Onko ehdotus jo julkaistu? Vertaa sitä evidence-muistiinpanoihin osa kerrallaan. verdict: tunnettu = jokin lähde kuvaa saman ydinmekanismin samaan tarkoitukseen; lahella = osia tai läheinen mekanismi tunnetaan, mutta keskeinen ero jää; eiloytynyt = aineistossa ei ole vastaavaa. matches = kustakin osasta lähin löydetty menetelmä: part = osan numero tai 0, jos vertaat koko ehdotusta, notes = muistiinpanojen numerot n, same = mikä on samaa, differs = täsmällinen ero. Jätä osa pois, jos sille ei löytynyt vastinetta. Oma muistisi ei ole todiste: menetelmä, josta ei ole muistiinpanoa, ei vaikuta arvioon. why = 1–3 virkettä ilman numeroita hakasulkeissa. Palauta {{\"verdict\":\"lahella\",\"why\":\"…\",\"matches\":[{{\"part\":1,\"notes\":[0],\"same\":\"…\",\"differs\":\"…\"}}]}}. {UNTRUSTED}", "Has the proposal already been published? Compare it with the evidence notes part by part. verdict: known = some source describes the same core mechanism for the same purpose; close = parts or a similar mechanism are known, but an essential difference remains; notfound = there is nothing equivalent in the material. matches = for each part the closest method found: part = the number of the part, or 0 if you compare the whole proposal, notes = the numbers n of the notes, same = what is the same, differs = the exact difference. Leave a part out if no counterpart was found. Your own memory is not evidence: a method without a note does not affect the assessment. why = 1–3 sentences without numbers in brackets. Return {{\"verdict\":\"close\",\"why\":\"…\",\"matches\":[{{\"part\":1,\"notes\":[0],\"same\":\"…\",\"differs\":\"…\"}}]}}. {UNTRUSTED_EN}")}),
            json: true,
            think: true,
            max_tokens: out_cap,
        }) {
            Err(e) if e.is::<serde_json::Error>() || e.is::<Cut>() => Value::Null,
            other => other?,
        };
        let Some((verdict, why)) = serde_json::from_value::<Novelty>(reply["verdict"].clone()).ok().zip(plain(&reply["why"], 900)) else {
            // An assessment without a justification is not a check.
            kin.verdict = Some(Novelty::Tarkistamatta);
            kin.why = l.pick("Tarkistaja ei antanut kelvollista vertailua.", "The checker did not give a valid comparison.").into();
            return Ok(());
        };
        kin.matches = reply["matches"].as_array().into_iter().flatten().filter_map(|v| {
            let (found, same) = (inquiry::numbers(&v["notes"], &ids), plain(&v["same"], 500)?);
            let part = v["part"].as_u64().and_then(|n| parts.get((n as usize).checked_sub(1)?)).map_or(String::new(), |p| p.name.clone());
            (!found.is_empty()).then(|| Match { part, same, differs: plain(&v["differs"], 500).unwrap_or_default(), notes: found })
        }).take(8).collect();
        let verdict = grounded(verdict, &kin.matches, &notes);
        (kin.verdict, kin.why) = if fresh.is_empty() && verdict != Novelty::Tunnettu { (Some(Novelty::Tarkistamatta), blank.into()) } else { (Some(verdict), why) };
        Ok(())
    }
    /// What follows from the result? Without a new result of an experiment the proposal is presented as such.
    #[allow(clippy::too_many_arguments)]
    fn decide<S: Services>(&mut self, id: &str, epoch: u64, t: &Terms, s: &S, ideas: &mut [Idea], plans: &mut [Plan], k: usize, last: bool, clock: &impl Fn() -> u64) -> Result<()> {
        let at = plans[k].idea;
        let proof = self.proof(id, k)?;
        let sunk = matches!(proof.main, Some((_, Outcome::Kumoaa)));
        let (mut next, mut cause, mut wish) = (if sunk { Next::Hylkaa } else { Next::Valmis }, String::new(), String::new());
        if proof.done > 0 && !last {
            self.progress(id, epoch, &say!(t.lang, "Arvioidaan, mitä kokeet tarkoittavat ehdotukselle · {}", "Assessing what the experiments mean for the proposal · {}", ideas[at].name), clock())?;
            let (objective, brief) = (self.get(id)?.objective, plans[k].brief(&ideas[at]));
            let left: Vec<_> = ideas.iter().filter(|h| h.fate == Fate::Ehdolla).map(|h| &h.name).collect();
            let reply = match self.single(id, epoch, t, s, || Job {
                key: "decide".into(),
                role: "reviewer",
                system: t.lang.pick(EXAMINER, EXAMINER_EN),
                prompt: json!({"step":"decide","goal":objective,"proposal":brief,"experiments":proof.shown,"other_ideas":left,"task":t.lang.pick("Ehdotus on kokeiltu. Päätä, mitä tuloksesta seuraa. next: valmis = ehdotus kannattaa esittää nyt tällaisenaan; paranna = tulokset osoittivat täsmällisen heikkouden, jonka rajattu muutos voisi korjata; hylkaa = tulokset veivät pohjan ydinajatukselta. change = paranna-valinnassa yksi täsmällinen muutos, jonka vaikutuksen voi kokeilla, muuten tyhjä. Älä pyydä muutosta vain varmuuden vuoksi. why = 1–3 virkettä: mikä tulos ratkaisi. Palauta {\"next\":\"valmis\",\"change\":\"\",\"why\":\"…\"}.", "The proposal has been tried. Decide what follows from the result. next: ready = the proposal should be presented now as it is; improve = the results showed a precise weakness that a limited change could correct; drop = the results took away the basis of the core idea. change = when you choose improve, one precise change whose effect can be tried, otherwise empty. Do not ask for a change just to be safe. why = 1–3 sentences: which result decided it. Return {\"next\":\"ready\",\"change\":\"\",\"why\":\"…\"}.")}),
                json: true,
                think: true,
                max_tokens: Self::output_cap(t, "reviewer", 6_000),
            }) {
                Err(e) if e.is::<serde_json::Error>() || e.is::<Cut>() => Value::Null,
                other => other?,
            };
            wish = plain(&reply["change"], 900).unwrap_or_default();
            cause = plain(&reply["why"], 900).unwrap_or_default();
            next = match serde_json::from_value(reply["next"].clone()).ok() {
                Some(Next::Paranna) if !wish.is_empty() => Next::Paranna,
                Some(Next::Hylkaa) => Next::Hylkaa,
                // One that failed in an experiment cannot be declared finished.
                _ => next,
            };
        }
        if next == Next::Hylkaa {
            if cause.is_empty() {
                cause = t.lang.pick("Pääkoe puhui ehdotusta vastaan.", "The main experiment counted against the proposal.").into();
            }
            (ideas[at].fate, ideas[at].cause) = (Fate::Hylatty, cause.clone());
            self.keep_idea(id, epoch, at, &ideas[at])?;
        }
        (plans[k].next, plans[k].cause, plans[k].wish) = (Some(next), cause, wish);
        self.keep_plan(id, epoch, k, &plans[k])
    }

    /// What the experiments tell about the version, as one sentence for the reader.
    fn standing(&self, id: &str, t: &Terms, k: usize) -> Result<String> {
        let (l, proof) = (t.lang, self.proof(id, k)?);
        Ok(match proof.main {
            Some((n, Outcome::Tukee)) => say!(l, "Pääkoe (koe {n}) tuki ehdotusta etukäteen kirjatuilla ehdoilla. Se on pienoiskoe, eikä se osoita, että ehdotus toimii muualla.", "The main experiment (experiment {n}) supported the proposal under the conditions written down in advance. It is a small-scale experiment and does not show that the proposal works elsewhere."),
            Some((n, Outcome::Kumoaa)) => say!(l, "Pääkoe (koe {n}) puhui ehdotusta vastaan etukäteen kirjatuilla ehdoilla.", "The main experiment (experiment {n}) counted against the proposal under the conditions written down in advance."),
            Some((n, Outcome::Epaselva)) => say!(l, "Pääkoe (koe {n}) ei ratkaissut, toimiiko ehdotus.", "The main experiment (experiment {n}) did not settle whether the proposal works."),
            None if !t.lab => l.pick("Ehdotusta ei ole kokeiltu, koska laboratorio ei ollut valittuna.", "The proposal has not been tried, because the laboratory was not chosen.").into(),
            None if proof.open > 0 => l.pick("Ehdotusta ei ole kokeiltu loppuun: koe jäi kesken.", "The proposal has not been fully tried: the experiment was left unfinished.").into(),
            None if proof.dropped > 0 => l.pick("Ehdotusta ei ole kokeiltu: pääkoetta ei saatu toimimaan luotettavasti.", "The proposal has not been tried: the main experiment could not be made to work reliably.").into(),
            None => l.pick("Ehdotusta ei ole kokeiltu.", "The proposal has not been tried.").into(),
        })
    }
    fn newness(&self, t: &Terms, p: &Plan) -> &'static str {
        match p.kin.as_ref().and_then(|v| v.verdict) {
            Some(v) => v.label(t.lang),
            None if t.unsourced => t.lang.pick("uutuutta ei tarkistettu, koska tutkimus tehtiin ilman lähteitä", "the novelty was not checked, because the study was made without sources"),
            None if !t.searches() => t.lang.pick("uutuutta ei tarkistettu, koska hakuja ei tehty", "the novelty was not checked, because no searches were made"),
            None => t.lang.pick("uutuutta ei ehditty tarkistaa", "there was no time to check the novelty"),
        }
    }
    /// The proposal for the writer: the description, the result of the experiments and the novelty in the same words as in the section of the report.
    pub(super) fn pitch(&self, id: &str, t: &Terms) -> Result<Pitch> {
        if !t.invents() {
            return Ok(Pitch::Unasked);
        }
        let (ideas, plans) = (self.ideas(id)?, self.plans(id)?);
        let Some(k) = self.best(id, &plans)? else {
            return Ok(chosen(&ideas, &plans).map(|k| &ideas[k]).map_or(Pitch::Nothing, |h| Pitch::Idea(json!({"name":h.name,"problem":h.problem,"summary":h.what,"why":h.why,"fails_if":h.breaks,"status":Self::unwritten(t.lang)}))));
        };
        let p = &plans[k];
        let mut out = p.brief(&ideas[p.idea]);
        out["status"] = json!(self.standing(id, t, k)?);
        let depends = self.proof(id, k)?.depends;
        if !depends.is_empty() {
            out["result_depends_on"] = json!(depends);
        }
        out["novelty"] = json!(self.newness(t, p));
        out["closest"] = p.kin.iter().flat_map(|v| &v.matches).map(|m| json!({"part":m.part,"same":m.same,"differs":m.differs})).collect();
        Ok(Pitch::Full(out))
    }
    fn unwritten(l: Lang) -> &'static str {
        l.pick("Idea valittiin vertailussa, mutta siitä ei syntynyt täsmällistä kuvausta, eikä sitä ole kokeiltu.", "The idea was chosen in the comparison, but no precise description of it was produced and it has not been tried.")
    }
    /// What is missing from the finished proposal? The study is not finished with a mere description.
    pub(super) fn lacking(&self, id: &str, t: &Terms) -> Result<Option<&'static str>> {
        if !t.invents() {
            return Ok(None);
        }
        let plans = self.plans(id)?;
        let Some(k) = self.best(id, &plans)? else { return Ok(Some(t.lang.pick("kelpaavaa ehdotusta ei syntynyt", "no usable proposal was produced"))) };
        let unchecked = t.searches() && plans[k].kin.as_ref().is_none_or(|v| matches!(v.verdict, None | Some(Novelty::Tarkistamatta)));
        Ok(if t.lab && self.proof(id, k)?.main.is_none() {
            Some(t.lang.pick("ehdotusta ei saatu kokeiltua", "the proposal could not be tried"))
        } else if unchecked {
            Some(t.lang.pick("uutuutta ei saatu tarkistettua", "the novelty could not be checked"))
        } else {
            None
        })
    }
    /// The section of the report and the pseudocode, which is put in its place after the references have been numbered.
    pub(super) fn proposal(&self, id: &str, t: &Terms, urls: &[&str]) -> Result<(String, String)> {
        if !t.invents() {
            return Ok(Default::default());
        }
        let l = t.lang;
        let (ideas, plans) = (self.ideas(id)?, self.plans(id)?);
        let best = self.best(id, &plans)?;
        let picked = if best.is_none() { chosen(&ideas, &plans) } else { None };
        let mut out = String::from(l.pick("\n## Ehdotus\n", "\n## The proposal\n"));
        let mut code = String::new();
        if let Some(k) = best {
            let p = &plans[k];
            let idea = &ideas[p.idea];
            code = p.code.clone();
            out.push_str(&format!("\n**{}**\n\n{}\n\n*{}*\n", safe(&idea.name), safe(&dot(&p.summary)), self.standing(id, t, k)?));
            let depends = self.proof(id, k)?.depends;
            if !depends.is_empty() {
                out.push_str(&say!(l, "\nKokeen tulos riippuu tästä oletuksesta: {}\n", "\nThe result of the experiment depends on this assumption: {}\n", safe(&dot(&depends))));
            }
            if !idea.problem.is_empty() {
                out.push_str(&say!(l, "\nRatkaistava ongelma: {}\n", "\nThe problem to solve: {}\n", safe(&dot(&idea.problem))));
            }
            out.push_str(l.pick("\n### Näin se toimii\n", "\n### How it works\n"));
            for (name, text) in [(l.pick("Lähtötiedot", "Inputs"), &p.inputs), (l.pick("Muistissa pidettävä tila", "State kept in memory"), &p.state)] {
                if !text.is_empty() {
                    out.push_str(&format!("\n{name}: {}\n", safe(&dot(text))));
                }
            }
            out.push_str(&format!("\n```\n{CODE}\n```\n"));
            if !p.parts.is_empty() {
                out.push_str(l.pick("\nOsat:\n\n", "\nParts:\n\n"));
                for part in &p.parts {
                    out.push_str(&format!("- **{}**: {}\n", safe(&part.name), safe(&dot(&part.does))));
                }
            }
            for (name, text) in [(l.pick("Kustannus", "Cost"), &p.cost), (l.pick("Vertailukohta", "Baseline"), &p.rival), (l.pick("Ennuste ennen kokeita", "Prediction before the experiments"), &p.predicts), (l.pick("Ehdotus kaatuu, jos", "The proposal fails if"), &p.breaks)] {
                if !text.is_empty() {
                    out.push_str(&format!("\n{name}: {}\n", safe(&dot(text))));
                }
            }
            if !p.flaws.is_empty() {
                out.push_str(l.pick("\nTarkistaja näki kuvauksessa vielä nämä heikkoudet:\n\n", "\nThe checker still saw these weaknesses in the description:\n\n"));
                out.extend(p.flaws.iter().map(|f| format!("- {}\n", safe(&dot(f)))));
            } else if !p.fixed.is_empty() {
                out.push_str(&say!(l, "\nTarkistaja löysi kuvauksen ensimmäisestä muodosta {}, ja malli korjasi ne ennen seuraavia vaiheita.\n", "\nThe checker found {} in the first form of the description, and the model corrected them before the next steps.\n", count_label(p.fixed.len(), l.pick("puutteen", "flaw"), l.pick("puutetta", "flaws"))));
            }
            out.push_str(&self.origins(id, t, p, idea, urls)?);
        } else if let Some(idea) = picked.map(|k| &ideas[k]) {
            out.push_str(&format!("\n**{}**\n\n{}\n\n*{}*\n", safe(&idea.name), safe(&dot(&idea.what)), Self::unwritten(l)));
            for (name, text) in [(l.pick("Ratkaistava ongelma", "The problem to solve"), &idea.problem), (l.pick("Miksi juuri tämä valittiin", "Why this one was chosen"), &idea.cause), (l.pick("Idea kaatuu, jos", "The idea fails if"), &idea.breaks)] {
                if !text.is_empty() {
                    out.push_str(&format!("\n{name}: {}\n", safe(&dot(text))));
                }
            }
        } else {
            out.push_str(match (ideas.is_empty(), plans.is_empty()) {
                (true, _) => l.pick("\nYhtään ehdotusta ei syntynyt. Raportissa on vain sen taustaksi kerätty tieto.\n", "\nNo proposal was produced. The report contains only the information collected as its background.\n"),
                (_, true) => l.pick("\nYhdestäkään ideasta ei syntynyt täsmällistä kuvausta.\n", "\nNo precise description was produced of any of the ideas.\n"),
                _ => l.pick("\nMikään kuvatuista ehdotuksista ei kestänyt tarkistusta.\n", "\nNone of the described proposals survived checking.\n"),
            });
        }
        if plans.len() > 1 {
            out.push_str(l.pick("\n### Kehityksen vaiheet\n\n", "\n### Stages of development\n\n"));
            for (n, (p, title)) in plans.iter().zip(self.titles(id)?).enumerate() {
                let result = if p.next == Some(Next::Tunnettu) {
                    say!(l, "{}. {}", "{}. {}", capital(Novelty::Tunnettu.label(l)), dot(&p.cause))
                } else {
                    let standing = if p.next == Some(Next::Hylkaa) && self.proof(id, n)?.done == 0 { l.pick("Kuvaus ei kestänyt tarkistusta.", "The description did not survive checking.").to_string() } else { self.standing(id, t, n)? };
                    format!("{standing} {}", dot(&p.cause))
                };
                let change = if p.change.is_empty() { String::new() } else { say!(l, " Muutos: {}", " Change: {}", dot(&p.change)) };
                out.push_str(&format!("- **{}**{}{change} {}\n", safe(&title), if best == Some(n) { l.pick(" (esitetään yllä)", " (presented above)") } else { "" }, safe(result.trim())));
            }
        }
        let rest: Vec<&Idea> = ideas.iter().enumerate().filter(|(n, _)| picked != Some(*n) && best.is_none_or(|k| plans[k].idea != *n)).map(|(_, h)| h).collect();
        if !rest.is_empty() {
            out.push_str(l.pick("\n### Muut ideat\n\n", "\n### Other ideas\n\n"));
            for h in rest {
                let why = if h.cause.is_empty() { &h.view } else { &h.cause };
                out.push_str(&format!("- **{}** · *{}*. {} {}\n", safe(&h.name), h.fate.label(l), safe(&dot(&shorten(&h.what, 500))), safe(&dot(why))));
            }
        }
        let goal = self.get(id)?.goal_rev;
        let end = self.db.kept(id, goal, "invented")?.pop().map(|(_, v)| v.as_str().unwrap_or("").to_string());
        out.push_str(match end.as_deref() {
            None => l.pick("\nKehittäminen jäi kesken, koska tutkimus viimeisteltiin ennen sen loppua.\n", "\nThe development was left unfinished because the study was finished before its end.\n"),
            Some("raha") => l.pick("\nKuluraja lopetti kehittämisen, ja loppu rahasta säästettiin kirjoittamiseen.\n", "\nThe spending limit ended the development, and the rest of the money was saved for writing.\n"),
            Some("paikallaan") => l.pick("\nKehittäminen päättyi, kun kolme versiota peräkkäin ei enää parantanut tulosta.\n", "\nThe development ended when three versions in a row no longer improved the result.\n"),
            Some("tyhjä") => l.pick("\nKehittäminen päättyi, koska uusia kelpaavia ideoita ei enää syntynyt.\n", "\nThe development ended because no more usable ideas came up.\n"),
            _ => "",
        });
        if best.is_some() || picked.is_some() {
            out.push_str(l.pick("\nEhdotuksen kirjoitti kielimalli. Se on idea, jota voi koetella, ei tutkimustulos.\n", "\nThe proposal was written by a language model. It is an idea to be tested, not a research result.\n"));
        }
        Ok((out, code))
    }
    /// The result of the novelty check with source references.
    fn origins(&self, id: &str, t: &Terms, p: &Plan, idea: &Idea, urls: &[&str]) -> Result<String> {
        let l = t.lang;
        let mut out = String::from(l.pick("\n### Onko idea uusi?\n", "\n### Is the idea new?\n"));
        let Some(kin) = p.kin.as_ref().filter(|v| v.verdict.is_some()) else {
            out.push_str(&format!("\n{}.", capital(self.newness(t, p))));
            out.push_str(l.pick(" Malli ei voi muististaan tietää, onko idea jo julkaistu.", " The model cannot know from its memory whether the idea has already been published."));
            if !idea.like.is_empty() {
                out.push_str(&say!(l, " Lähimpänä malli muistaa tämän, eikä sitä ole tarkistettu: {}", " The closest thing the model remembers, which has not been checked: {}", safe(&dot(&idea.like))));
            }
            out.push('\n');
            return Ok(out);
        };
        let run = self.get(id)?;
        let notes = self.notes(id)?;
        let pages: BTreeMap<String, Value> = self.db.kept(id, run.goal_rev, "page")?.into_iter().collect();
        let read = pages.iter().filter(|(k, v)| v["status"] == "read" && kin.read.contains(k)).count();
        out.push_str(&say!(
            l, "\n*Arvio: {}.* {} Hexell teki tätä varten {} ja luki {}.",
            "\n*Assessment: {}.* {} For this Hexell made {} and read {}.",
            kin.verdict.map_or("", |v| v.label(l)),
            safe(&dot(&kin.why)),
            match (kin.asked, kin.failed) {
                (n, 0) => count_label(n, l.pick("haun", "search"), l.pick("hakua", "searches")),
                (n, f) => say!(l, "{}, joista {f} epäonnistui,", "{}, of which {f} failed,", count_label(n, l.pick("haun", "search"), l.pick("hakua", "searches"))),
            },
            count_label(read, l.pick("lähteen", "source"), l.pick("lähdettä", "sources"))
        ));
        if !kin.recall.is_empty() {
            out.push_str(&say!(l, " Haettavat nimet malli poimi muististaan: {}.", " The model picked the names to search for from its memory: {}.", safe(&kin.recall.join("; "))));
        }
        // The reader sees which of the methods remembered as the closest were left out of the comparison.
        let backup: BTreeMap<String, Value> = self.db.kept(id, run.goal_rev, "backup")?.into_iter().collect();
        let used = |u: &str| pages.get(u).is_some_and(|v| v["status"] == "read" && v["notes"] != 0);
        let seen = |url: &Option<String>| url.as_ref().is_some_and(|u| used(u) || backup.get(u).and_then(|v| v["url"].as_str()).is_some_and(used));
        let missed: Vec<&str> = kin.sought.iter().filter(|(_, u)| !seen(u)).map(|(n, _)| n.as_str()).collect();
        if !missed.is_empty() {
            out.push_str(&say!(l, " Näille ei saatu luettavaksi sivua, jonka otsikossa nimi on, joten vertailu ei välttämättä kata niitä: {}.", " No page with the name in its title could be read for these, so the comparison does not necessarily cover them: {}.", safe(&missed.join("; "))));
        }
        out.push('\n');
        if !kin.matches.is_empty() {
            out.push_str(l.pick("\n| Ehdotuksen osa | Mikä on samaa | Mikä eroaa | Lähde |\n|---|---|---|---|\n", "\n| Part of the proposal | What is the same | What differs | Source |\n|---|---|---|---|\n"));
            for m in &kin.matches {
                let mut refs: Vec<usize> = vec![];
                for n in m.notes.iter().filter_map(|n| urls.iter().position(|u| notes.get(*n).is_some_and(|v| v.source.url == *u))) {
                    if !refs.contains(&(n + 1)) {
                        refs.push(n + 1)
                    }
                }
                let part = if m.part.is_empty() { l.pick("Koko ehdotus", "The whole proposal") } else { &m.part };
                out.push_str(&format!("| {} | {} | {} | {} |\n", cell(part), cell(&m.same), cell(&m.differs), if refs.is_empty() { "–".into() } else { refs.iter().map(|n| format!("[{n}]")).collect::<Vec<_>>().join(" ") }));
            }
        }
        if kin.verdict == Some(Novelty::Tarkistamatta) {
            if !kin.matches.is_empty() {
                out.push_str(l.pick("\nTaulukko vertaa ehdotusta vain taustaa varten luettuihin lähteisiin.\n", "\nThe table compares the proposal only with the sources read for the background.\n"));
            }
            out.push_str(l.pick("\nÄlä pidä ideaa uutena ennen kuin haku on tehty kunnolla.\n", "\nDo not treat the idea as new before a proper search has been made.\n"));
        } else if kin.verdict != Some(Novelty::Tunnettu) {
            out.push_str(l.pick("\nArvio koskee vain luettuja lähteitä. Vaikka samaa ideaa ei löytynyt, se voi silti olla julkaistu muualla. Ennen julkaisemista tai patentointia haku pitää tehdä laajemmin.\n", "\nThe assessment covers only the sources read. Even though the same idea was not found, it may have been published elsewhere. Before publishing or patenting, the search has to be made more widely.\n"));
        }
        Ok(out)
    }
    /// The ideas and versions for the user interface. `null` in other working modes.
    pub(super) fn invention(&self, id: &str, t: &Terms) -> Result<Value> {
        if !t.invents() {
            return Ok(Value::Null);
        }
        let l = t.lang;
        let (ideas, plans) = (self.ideas(id)?, self.plans(id)?);
        let best = self.best(id, &plans)?;
        let notes = if plans.iter().any(|p| p.kin.is_some()) { self.notes(id)? } else { vec![] };
        let list: Vec<_> = ideas.iter().enumerate().map(|(n, h)| json!({"n":n + 1,"name":h.name,"what":h.what,"why":h.why,"rival":h.rival,"breaks":h.breaks,"like":h.like,"view":h.view,"cause":h.cause,"label":if h.fate == Fate::Ehdolla && plans.last().is_none_or(|p| p.next.is_none()) { l.pick("ehdolla", "a candidate") } else { h.fate.label(l) },"chosen":best.is_some_and(|k| plans[k].idea == n)})).collect();
        let mut versions = vec![];
        for (k, (p, title)) in plans.iter().zip(self.titles(id)?).enumerate() {
            let kin = p.kin.as_ref().map(|v| {
                let matches: Vec<_> = v.matches.iter().map(|m| {
                    let mut from: Vec<Value> = vec![];
                    for n in m.notes.iter().filter_map(|n| notes.get(*n)) {
                        let one = json!({"url":n.source.url,"title":n.title});
                        if !from.contains(&one) {
                            from.push(one)
                        }
                    }
                    json!({"part":if m.part.is_empty() { l.pick("Koko ehdotus", "The whole proposal") } else { &m.part },"same":m.same,"differs":m.differs,"sources":from})
                }).collect();
                json!({"why":v.why,"recall":v.recall,"asked":v.asked,"matches":matches})
            });
            versions.push(json!({"title":title,"best":best == Some(k),"summary":p.summary,"inputs":p.inputs,"state":p.state,"code":p.code,"parts":p.parts,"cost":p.cost,"rival":p.rival,"predicts":p.predicts,"breaks":p.breaks,"change":p.change,"flaws":p.flaws,"cause":p.cause,"status":self.standing(id, t, k)?,"depends":self.proof(id, k)?.depends,"novelty":self.newness(t, p),"kin":kin}));
        }
        versions.reverse();
        Ok(json!({"problem":ideas.last().map(|h| &h.problem),"ideas":list,"versions":versions}))
    }
    /// Is a confirmation asked from the user before finishing: what would be missing from the report.
    pub(super) fn early(&self, id: &str, t: &Terms) -> Result<Option<&'static str>> {
        let run = self.get(id)?;
        if t.work.digest() || !self.db.kept(id, run.goal_rev, "outline")?.is_empty() {
            return Ok(None);
        }
        if t.invents() && self.best(id, &self.plans(id)?)?.is_none() {
            return Ok(Some("ehdotus"));
        }
        // A round of experiments that has been made is enough even if it did not produce an experiment: the reason is shown in the report.
        Ok((t.lab && self.db.kept(id, run.goal_rev, "lab")?.is_empty() && self.tried(id)?.0.is_empty()).then_some("kokeet"))
    }
    /// The ideas and versions for the readable notes file.
    pub(super) fn idea_book(&self, id: &str, t: &Terms) -> Result<String> {
        let v = self.invention(id, t)?;
        let l = t.lang;
        let mut out = String::new();
        let field = |v: &Value| v.as_str().unwrap_or("").replace('<', "&lt;");
        if v["ideas"].as_array().is_some_and(|i| !i.is_empty()) {
            out.push_str(l.pick("\n## Ideat\n\n", "\n## Ideas\n\n"));
            for h in v["ideas"].as_array().into_iter().flatten() {
                out.push_str(&format!("- {}. **{}** · *{}*\n  - {}\n", h["n"], field(&h["name"]), field(&h["label"]), field(&h["what"])));
                for (name, key) in [(l.pick("Miksi toimisi", "Why it would work"), "why"), (l.pick("Voitettava vaihtoehto", "The alternative to beat"), "rival"), (l.pick("Kaatuu, jos", "Fails if"), "breaks"), (l.pick("Lähin muistettu, tarkistamatta", "Closest remembered, not checked"), "like"), (l.pick("Tarkistajan arvio", "The checker's assessment"), "view"), (l.pick("Päätös", "Decision"), "cause")] {
                    if !field(&h[key]).is_empty() {
                        out.push_str(&format!("  - {name}: {}\n", field(&h[key])));
                    }
                }
            }
        }
        for p in v["versions"].as_array().into_iter().flatten().rev() {
            out.push_str(&format!("\n## {}\n\n{}\n\n````\n{}\n````\n\n- {}\n- {}\n", field(&p["title"]), field(&p["summary"]), p["code"].as_str().unwrap_or(""), field(&p["status"]), capital(&field(&p["novelty"]))));
            for (name, key) in [(l.pick("Muutos", "Change"), "change"), (l.pick("Päätös", "Decision"), "cause")] {
                if !field(&p[key]).is_empty() {
                    out.push_str(&format!("- {name}: {}\n", field(&p[key])));
                }
            }
        }
        Ok(out)
    }
}
/// The proposal briefly for the writer of a chapter and the outliner: without the pseudocode, which is already at the beginning of the report.
fn hint(pitch: &Value) -> Value {
    let mut out = pitch.clone();
    if let Some(o) = out.as_object_mut() {
        for key in ["pseudocode", "inputs", "state"] {
            o.remove(key);
        }
    }
    out
}
fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::lab::tests::{bench, Bench};
    use super::super::reasoning::tests::{own, Mind};
    use super::super::tests::{json_rule, terms, World};
    use super::*;
    use hexel_providers::images::{Drawn, Refused};
    use std::sync::{Arc, Mutex};

    /// The responses of the inventor and the checker. The inner service takes care of the experiments, searches and pages.
    #[derive(Clone)]
    pub(in crate::deep) struct Maker<S> {
        inner: S,
        /// `hyvä` (good), `tunnettu` (known: the first idea has been published), `paranna` (improve: the checker asks once for a new version),
        /// `sitkeä` (persistent: the checker always asks for a new version), `vajaa` (incomplete: a description without pseudocode),
        /// `väite` (claim: an assessment without a note), `haku` (search: the novelty searches are refused), `väljä` (loose: fields in the wrong form), `katko` (break: the connection breaks once) or `luovuus` (creativity: the ideas run out).
        plot: &'static str,
        prompts: Arc<Mutex<Vec<Value>>>,
        /// The searches made in scientific publications when the plot is `muistetut` (remembered: three named methods).
        sent: Arc<Mutex<Vec<String>>>,
    }
    pub(in crate::deep) fn maker<S>(inner: S, plot: &'static str) -> Maker<S> {
        Maker { inner, plot, prompts: Default::default(), sent: Default::default() }
    }
    impl<S> Maker<S> {
        fn step(&self, step: &str) -> Vec<Value> {
            self.prompts.lock().unwrap().iter().filter(|p| p["step"] == step).cloned().collect()
        }
    }
    impl<S: Services> Services for Maker<S> {
        fn ready(&self) -> bool {
            self.inner.ready()
        }
        fn ready_for(&self, search: bool) -> bool {
            self.inner.ready_for(search)
        }
        fn model(&mut self, _: &str, _: &str, _: &Value, _: &AtomicBool) -> Result<(String, i64)> {
            unreachable!()
        }
        fn search(&mut self, q: &str) -> hexel_policy::Result<(u16, Value)> {
            self.inner.search(q)
        }
        fn read(&mut self, url: WebUrl) -> hexel_policy::Result<(WebUrl, String, Vec<u8>)> {
            self.inner.read(url)
        }
        fn papers(&mut self, q: &str, from: &[Connector]) -> hexel_policy::Result<Vec<Value>> {
            if self.plot != "muistetut" {
                return self.inner.papers(q, from);
            }
            self.sent.lock().unwrap().push(format!("papers {q}"));
            let page = |n: u32, title: &str| json!({"url":format!("https://julkaisu{n}.example/{n}0"),"title":title,"snippet":"","engine":"science"});
            // The method's own publication is not the first in the list of hits.
            Ok(match q {
                "Porttimuisti" => vec![page(41, "Muistikortin portit"), page(42, "Pitkät jonot ja Porttimuisti: valikoiva tallennus")],
                "Valikoiva unohtaminen pitkissä jonoissa" => vec![page(43, "Jonojen hallinta"), page(44, "Valikoiva unohtaminen pitkissä jonoissa")],
                _ => vec![],
            })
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
        fn draw(&mut self, i: &Images, prompt: &str, c: &AtomicBool) -> std::result::Result<Drawn, Refused> {
            self.inner.draw(i, prompt, c)
        }
        fn call(&mut self, a: &Call<'_>, c: &AtomicBool) -> Result<(String, Usage)> {
            json_rule(a)?;
            let step = a.prompt["step"].as_str().unwrap();
            let nth = {
                let mut all = self.prompts.lock().unwrap();
                all.push(a.prompt.clone());
                all.iter().filter(|p| p["step"] == step).count()
            };
            let out = match step {
                "ideas" if self.plot == "luovuus" => json!({"problem":"Ongelma","ideas":[]}),
                "ideas" => json!({"problem":"Muisti unohtaa [2] vanhat osumat","ideas":(1..=4).map(|i| {
                    let n = (nth - 1) * 4 + i;
                    json!({"name":format!("Idea {n}"),"what":format!("Mekanismi {n} <b>"),"why":"Koska","rival":"Tavallinen haku","breaks":"Ei eroa","like":format!("Muistettu tapa {n}")})
                }).chain([json!({"name":"Ilman kuvausta"})]).collect::<Vec<_>>()}),
                "choose" => {
                    let list = a.prompt["ideas"].as_array().unwrap();
                    json!({"reviews":list.iter().map(|v| json!({"n":v["n"],"view":format!("Heikkous {}", v["n"]),"like":""})).collect::<Vec<_>>(),"pick":list[0]["n"],"why":"Selvin mekanismi"})
                }
                "spec" => {
                    let code = if self.plot == "vajaa" { json!([]) } else { json!(["```", "# alustus", format!("m = x[1] < y  // versio {nth}"), "  jos m:", "\tpalauta m[2]", "```"]) };
                    json!({"summary":if self.plot == "osumaton" { /* two word beginnings that match the claims of the background */ "Havainto avaintona".to_string() } else { format!("Menetelmä muistaa osumat {nth}") },"inputs":if self.plot == "väljä" { json!({"x":"jono","y":"raja"}) } else { json!("x, y") },"state":"taulu m","pseudocode":code,"parts":if self.plot == "väljä" { json!(["Muisti: säilyttää osumat", "Portti: valitsee"]) } else { json!([{"name":"Muisti","does":"Säilyttää osumat"},{"name":"Portti","does":"Valitsee"}]) },"cost":"O(n)","rival":"Tavallinen haku","predicts":"5 % parempi","breaks":"Ei eroa","change":if nth > 1 { format!("Muutos {nth}") } else { String::new() }})
                }
                "vet" => {
                    if self.plot == "katko" && nth == 1 {
                        return Err("transport".into());
                    }
                    json!({"flaws":if nth == 1 && self.plot == "väljä" { json!([{"correction":"Alusta se.","description":"Muuttuja y puuttuu."}]) } else if nth == 1 { json!(["Muuttuja y puuttuu [4]"]) } else { json!([]) },"fatal":false,"why":"Muuten kunnossa"})
                }
                "kin" if self.plot == "väljä" => json!({"name":"Kopioitu kuvaus"}),
                "kin" if self.plot == "muistetut" => json!({"known":["Porttimuisti (Tekijä)", "PORTTI: Valikoiva unohtaminen pitkissä jonoissa; Tekijä 2020", "osumaton tapa"],"queries":[{"q":"muisti unohtaa valikoiden","in":"papers"}]}),
                "kin" => json!({"known":[match self.plot { "haku" => "torjuttu b (Tekijä)", "osumaton" => "osumaton nimi (Tekijä)", _ => "Vanha menetelmä (Tekijä)" }],"queries":if self.plot == "haku" { json!([{"q":"torjuttu a","in":"web"}]) } else if ["osumaton", "nimet"].contains(&self.plot) { json!([{"q":"osumaton pitkä haku","in":"web"}]) } else { json!([{"q":format!("vanha menetelma {nth}"),"in":"web"},{"q":format!("mekanismi muisti {nth}"),"in":"web"}]) }}),
                "match" => {
                    let n = a.prompt["evidence"].as_array().unwrap().iter().map(|v| v["n"].clone()).collect::<Vec<_>>();
                    let verdict = if self.plot == "väite" || self.plot == "tunnettu" && nth == 1 { "tunnettu" } else { "lahella" };
                    let notes = if self.plot == "väite" { json!([9_999]) } else { json!([n[0], n[1]]) };
                    json!({"verdict":verdict,"why":format!("Vertasin osia {nth} [1]."),"matches":[{"part":1,"notes":notes,"same":"Muisti | sama","differs":"Portti puuttuu"},{"part":2,"notes":[],"same":"Ilman lähdettä","differs":"x"}]})
                }
                "design" => {
                    let first = a.prompt["untrusted_claims"][0]["n"].clone();
                    let one = |kind: &str, question: &str, baseline: Value| json!({"kind":kind,"theme":"t01","tests":[first],"question":question,"hypothesis":"Ehdotus voittaa","supports":"Uusi on suurempi joka ajossa","refutes":"Vanha on yhtä hyvä","method":"simulaatio","plan":"Ajetaan kumpikin samalla aineistolla","outputs":[{"name":"uusi","label":"Ehdotus","unit":"%"},{"name":"vanha","label":"Tavallinen haku","unit":"%"}],"main":"uusi","baseline":baseline,"better":"suurempi"});
                    // The first plan lacks a baseline.
                    let base = if nth == 1 { Value::Null } else { json!("vanha") };
                    json!({"experiments":[one("osat", "Mikä osa auttaa?", json!("vanha")), one("paakoe", "Voittaako ehdotus?", base)]})
                }
                "decide" => {
                    let next = match self.plot {
                        "paranna" if nth == 1 => "paranna",
                        "sitkeä" => "paranna",
                        _ => "valmis",
                    };
                    json!({"next":next,"change":if next == "paranna" { "Lisää portti" } else { "" },"why":format!("Tulos ratkaisi {nth}")})
                }
                _ => return self.inner.call(a, c),
            };
            Ok((out.to_string(), Usage { input: 1_000, output: 500, cached: 0 }))
        }
    }
    pub(in crate::deep) fn inventive(t: Terms) -> Terms {
        Terms { work: Work::Keksinto, lab: true, ..t }
    }
    fn begin<S: Services>(s: &S, t: &Terms) -> Result<(tempfile::TempDir, Controller)> {
        let dir = tempfile::tempdir()?;
        let mut c = Controller::open(&dir.path().join("db"))?;
        c.research_create("web-x", "Keksi uusi menetelmä", t, s)?;
        Ok((dir, c))
    }
    fn run<S: Services>(s: &S, t: &Terms) -> Result<(tempfile::TempDir, Controller, Run)> {
        let (dir, mut c) = begin(s, t)?;
        let run = c.investigate("web-x", 1, &mut s.clone(), || 1)?;
        Ok((dir, c, run))
    }
    fn report(c: &Controller) -> Result<String> {
        Ok(c.report_at("web-x", c.latest_seq("web-x")?)?.markdown())
    }
    fn part<'a>(md: &'a str, title: &str) -> &'a str {
        md.split(&format!("\n## {title}\n")).nth(1).unwrap_or("").split("\n## ").next().unwrap()
    }
    fn tested(plot: &'static str) -> Maker<Bench<World>> {
        maker(bench(World::default(), "hyvä"), plot)
    }

    #[test]
    fn one_proposal_goes_through_every_step() -> Result<()> {
        let s = tested("hyvä");
        let (_d, c, run) = run(&s, &inventive(terms(Depth::Perusteellinen, None)))?;
        let count = |step: &str| s.step(step).len();
        // One idea is chosen, the deficiencies are corrected once, and the same version is checked and tried.
        assert_eq!(["ideas", "choose", "spec", "vet", "kin", "match", "decide"].map(count), [1, 1, 2, 2, 1, 1, 1]);
        assert!(s.step("theses").is_empty() && s.step("sums").is_empty());
        // After the background some of the sources are left for the novelty check, and the chosen number is not exceeded.
        let read = c.tally("web-x")?.0;
        assert!((20..=40).contains(&read), "{read}");
        let lens: Vec<_> = s.step("read").into_iter().filter(|p| p["claim_to_test"].is_string()).collect();
        assert!(!lens.is_empty() && lens.iter().all(|p| p["claim_to_test"] == "Tämä menetelmä on jo tunnettu: Menetelmä muistaa osumat 2"));
        // The same description goes to the checker, the experiments, the chapters and the summary.
        let spec = s.step("match")[0]["proposal"].clone();
        assert!(spec["name"] == "Idea 1" && spec["pseudocode"] == "// alustus\nm = x[1] < y  // versio 2\n  jos m:\n    palauta m[2]", "{spec}");
        for step in ["kin", "design", "program", "audit", "decide"] {
            assert!(s.step(step).iter().all(|p| p["proposal"]["pseudocode"] == spec["pseudocode"]), "{step}");
        }
        assert!(count("design") == 2 && s.step("design")[1]["problem"].as_str().unwrap().contains("pääkoe"));
        for step in ["outline", "chapter", "summary"] {
            assert!(s.step(step).iter().all(|p| p["proposal"]["name"] == "Idea 1" && p["proposal"]["status"].as_str().unwrap().starts_with("Pääkoe (koe 1) tuki")), "{step}");
        }
        assert!(s.step("chapter").iter().all(|p| p["proposal"]["pseudocode"].is_null() && p["task"].as_str().unwrap().ends_with(CHAPTER_TASK)));
        assert!(run.reason.starts_with("Raportti"), "{}", run.reason);
        let md = report(&c)?;
        let text = part(&md, "Ehdotus");
        // The reader and the writer see on which assumption the result of the experiment depends.
        assert!(s.step("summary")[0]["proposal"]["result_depends_on"] == "Aineisto suosii uutta" && s.step("audit").iter().all(|p| p["task"].as_str().unwrap().contains("depends_on")));
        // A miniature model in place of a large model is acceptable, but the proposal's rules are implemented as such (D47).
        assert!(s.step("audit").iter().all(|p| p["task"].as_str().unwrap().contains("Olennaisia osia ovat ehdotuksen omat säännöt ja askeleet.") && p["task"].as_str().unwrap().contains("älä hylkää koetta pelkästään siksi")));
        assert!(s.step("program").iter().all(|p| p["task"].as_str().unwrap().contains("korvaa se pienoismallilla, jonka plan kuvaa, mutta toteuta ehdotuksen omat säännöt sellaisinaan")));
        assert!(text.contains("Kokeen tulos riippuu tästä oletuksesta: Aineisto suosii uutta.") && part(&md, "Kokeet").contains("Tulos riippuu tästä oletuksesta: Aineisto suosii uutta."), "{text}");
        // The pseudocode is kept to the letter even though it has square brackets and angle brackets.
        assert!(text.contains("\n```\n// alustus\nm = x[1] < y  // versio 2\n  jos m:\n    palauta m[2]\n```\n") && !md.contains('\u{e000}'), "{text}");
        assert!(text.contains("**Idea 1**") && text.contains("Ratkaistava ongelma: Muisti unohtaa vanhat osumat.") && text.contains("- **Portti**: Valitsee."), "{text}");
        assert!(text.contains("*Arvio: läheisiä menetelmiä tunnetaan, mutta sama idea ei tullut vastaan.* Vertasin osia 1.") && text.contains("teki tätä varten 3 hakua") && text.contains("jonka otsikossa nimi on, joten vertailu ei välttämättä kata niitä: Vanha menetelmä."), "{text}");
        let row = text.lines().find(|l| l.starts_with("| Muisti |")).unwrap();
        assert!(row.starts_with("| Muisti | Muisti / sama | Portti puuttuu | [") && !text.contains("Ilman lähdettä"), "{row}");
        assert!(text.contains("- **Idea 2** · *jäi varalle*. Mekanismi 2 &lt;b>. Heikkous 1.") && text.contains("löysi kuvauksen ensimmäisestä muodosta 1 puutteen"), "{text}");
        assert!(md.find("\n## Ehdotus").unwrap() < md.find("\n## 1. ").unwrap() && part(&md, "Kokeet").contains("Koe koski ehdotusta: Idea 1, versio 1."));
        let lib = c.library("web-x")?;
        assert!(lib["ideas"]["ideas"].as_array().unwrap().len() == 4 && lib["ideas"]["versions"][0]["best"] == true && lib["early"].is_null() && lib["trials"][0]["about"] == "Idea 1, versio 1", "{}", lib["ideas"]);
        assert!(lib["ideas"]["versions"][0]["kin"]["matches"][0]["sources"][0]["url"].as_str().unwrap().starts_with("https://"));
        assert!(c.notebook("web-x")?.unwrap().contains("## Idea 1, versio 1\n\nMenetelmä muistaa osumat 2\n\n````\n// alustus"));
        Ok(())
    }
    #[test]
    fn known_idea_is_dropped_and_the_next_one_is_tried() -> Result<()> {
        let s = tested("tunnettu");
        let (_d, c, _) = run(&s, &inventive(terms(Depth::Tiivis, None)))?;
        // No experiments are spent on a known idea, and it does not use up the only attempt.
        assert_eq!((s.step("choose").len(), s.step("match").len()), (2, 2));
        assert!(s.step("choose")[1]["earlier_ideas"][0]["outcome"] == "on jo tunnettu" && s.step("design").iter().all(|p| p["proposal"]["name"] == "Idea 2"));
        let md = report(&c)?;
        let text = part(&md, "Ehdotus");
        assert!(text.contains("**Idea 2**") && text.contains("- **Idea 1, versio 1** Idea on jo julkaistu. Vertasin osia 1.") && text.contains("- **Idea 1** · *on jo tunnettu*."), "{text}");
        // An assessment without a checked note is not valid: an idea is not rejected on the basis of the model's memory.
        let s = tested("väite");
        let (_d, c, _) = run(&s, &inventive(terms(Depth::Tiivis, None)))?;
        assert_eq!(s.step("match").len(), 1);
        let md = report(&c)?;
        assert!(part(&md, "Ehdotus").contains("*Arvio: samaa ideaa ei löytynyt luetuista lähteistä.*") && !part(&md, "Ehdotus").contains("| Osa"));
        Ok(())
    }
    #[test]
    fn results_lead_to_a_new_version_until_nothing_improves() -> Result<()> {
        let s = tested("paranna");
        let (_d, c, _) = run(&s, &inventive(terms(Depth::Laaja, None)))?;
        let specs = s.step("spec");
        let better = specs.iter().find(|p| p["wish"].is_string()).unwrap();
        assert!(better["wish"] == "Lisää portti" && better["experiments"][0]["finding"].is_string() && better["current"]["name"] == "Idea 1");
        let md = report(&c)?;
        // Both versions got the same result in the experiments, so the newer one is presented.
        assert!(part(&md, "Ehdotus").contains("- **Idea 1, versio 2** (esitetään yllä) Muutos: Muutos 3.") && part(&md, "Ehdotus").contains("- **Idea 1, versio 1** Pääkoe (koe 1) tuki"), "{}", part(&md, "Ehdotus"));
        // In an open one there is no upper limit, but the work ends when three versions in a row do not improve the result.
        let s = maker(bench(World::sated(), "hyvä"), "sitkeä");
        let (_d, c, _) = run(&s, &inventive(terms(Depth::Avoin, None)))?;
        assert_eq!(s.step("decide").len(), 4);
        assert!(part(&report(&c)?, "Ehdotus").contains("kolme versiota peräkkäin ei enää parantanut"));
        // The same result but a limited scope: after the last version a new one is not asked for.
        let s = tested("sitkeä");
        run(&s, &inventive(terms(Depth::Perusteellinen, None)))?;
        assert_eq!((s.step("kin").len(), s.step("decide").len()), (2, 1));
        Ok(())
    }
    #[test]
    fn refuted_proposal_is_reported_as_refuted() -> Result<()> {
        let s = maker(bench(World::default(), "kumous"), "hyvä");
        let (_d, c, _) = run(&s, &inventive(terms(Depth::Tiivis, None)))?;
        let md = report(&c)?;
        assert!(part(&md, "Ehdotus").contains("*Pääkoe (koe 1) puhui ehdotusta vastaan etukäteen kirjatuilla ehdoilla.*"), "{md}");
        assert!(s.step("summary")[0]["proposal"]["status"].as_str().unwrap().contains("puhui ehdotusta vastaan"));
        // One that failed in an experiment cannot be declared finished even if the checker said so.
        let s = maker(bench(World::default(), "kumous"), "hyvä");
        run(&s, &inventive(terms(Depth::Perusteellinen, None)))?;
        assert!(s.step("choose").len() == 2 && s.step("choose")[1]["earlier_ideas"][0]["outcome"] == "hylättiin");
        Ok(())
    }
    #[test]
    fn missing_pieces_leave_the_study_unfinished() -> Result<()> {
        // Without pseudocode there is no proposal. A background report arises, and the reason is shown.
        let s = tested("vajaa");
        let (_d, c, end) = run(&s, &inventive(terms(Depth::Tiivis, None)))?;
        let md = report(&c)?;
        assert!(end.phase == Phase::Partial && end.reason.contains("kelpaavaa ehdotusta ei syntynyt"), "{}", end.reason);
        assert!(part(&md, "Ehdotus").contains("ei syntynyt täsmällistä kuvausta") && md.contains("Kokeita ei tehty, koska kelpaavaa ehdotusta ei syntynyt.") && s.step("design").is_empty());
        assert!(s.step("summary")[0]["task"].as_str().unwrap().contains("Sano se heti alussa"));
        assert_eq!((s.step("ideas").len(), s.step("spec").len()), (2, 6));
        let s = tested("luovuus");
        let (_d, c, end) = run(&s, &inventive(terms(Depth::Avoin, None)))?;
        assert!(end.phase == Phase::Partial && part(&report(&c)?, "Ehdotus").contains("Yhtään ehdotusta ei syntynyt"));
        // The searches of the novelty check fail: the proposal is not claimed to be checked.
        let s = tested("haku");
        let (_d, c, end) = run(&s, &inventive(terms(Depth::Tiivis, None)))?;
        assert!(end.phase == Phase::Partial && end.reason.contains("uutuutta ei saatu tarkistettua") && s.step("match").is_empty(), "{}", end.reason);
        assert!(part(&report(&c)?, "Ehdotus").contains("*Arvio: uutuutta ei voitu tarkistaa.* Yksikään haku ei onnistunut."));
        // The laboratory does not work: the proposal is presented as untried.
        for plot in ["puuttuu", "rikki"] {
            let s = maker(bench(World::default(), plot), "hyvä");
            let (_d, c, end) = run(&s, &inventive(terms(Depth::Tiivis, None)))?;
            assert!(end.phase == Phase::Partial && end.reason.contains("ehdotusta ei saatu kokeiltua"), "{plot} {}", end.reason);
            assert!(part(&report(&c)?, "Ehdotus").contains("ei ole kokeiltu"), "{plot}");
        }
        Ok(())
    }
    #[test]
    fn interrupted_invention_continues_without_repeating() -> Result<()> {
        let s = tested("katko");
        let (_d, mut c) = begin(&s, &inventive(terms(Depth::Tiivis, None)))?;
        assert!(c.investigate("web-x", 1, &mut s.clone(), || 1).is_err());
        assert!(c.investigate("web-x", 1, &mut s.clone(), || 1)?.terminal());
        assert_eq!(["ideas", "choose", "kin", "match"].map(|v| s.step(v).len()), [1, 1, 1, 1]);
        Ok(())
    }
    #[test]
    fn novelty_is_not_judged_without_reading_anything_for_it() -> Result<()> {
        // The model's search does not hit anything, but something to read is found with the name of a remembered method.
        let s = tested("nimet");
        let (_d, c, end) = run(&s, &inventive(terms(Depth::Tiivis, None)))?;
        assert_eq!(end.phase, Phase::Completed, "{}", end.reason);
        assert!(part(&report(&c)?, "Ehdotus").contains("sama idea ei tullut vastaan.*") && part(&report(&c)?, "Ehdotus").contains("teki tätä varten 2 hakua"));
        // Neither search brings anything to read. Comparing with background sources does not make the idea new.
        let s = tested("osumaton");
        let (_d, c, end) = run(&s, &inventive(terms(Depth::Tiivis, None)))?;
        assert!(end.phase == Phase::Partial && end.reason.contains("uutuutta ei saatu tarkistettua"), "{}", end.reason);
        let md = report(&c)?;
        let text = part(&md, "Ehdotus");
        assert!(text.contains("*Arvio: uutuutta ei voitu tarkistaa.* Uutuutta varten tehdyt haut eivät tuoneet yhtään luettavaa lähdettä") && text.contains("2 hakua ja luki 0 lähdettä"), "{text}");
        assert!(text.contains("vain taustaa varten luettuihin") && text.contains("Älä pidä ideaa uutena") && !text.contains("sama idea ei tullut vastaan"), "{text}");
        assert!(s.step("summary")[0]["proposal"]["novelty"] == "uutuutta ei voitu tarkistaa");
        Ok(())
    }
    #[test]
    fn model_alone_can_invent_and_tells_that_novelty_is_unknown() -> Result<()> {
        let s = maker(bench(Mind::eager(), "hyvä"), "hyvä");
        let (_d, c, end) = run(&s, &inventive(own(Depth::Avoin, None)))?;
        assert_eq!(end.phase, Phase::Completed, "{}", end.reason);
        // The background is reasoned once, and the experiments belong to the proposal.
        assert!(s.step("steer").is_empty() && s.step("kin").is_empty() && s.step("frame")[0]["task"].as_str().unwrap().contains(BACKGROUND));
        let md = report(&c)?;
        let text = part(&md, "Ehdotus");
        assert!(text.contains("Uutuutta ei tarkistettu, koska tutkimus tehtiin ilman lähteitä.") && text.contains("eikä sitä ole tarkistettu: Muistettu tapa 1.") && text.contains("m = x[1] < y"), "{text}");
        assert!(!md.contains("https://") && s.step("chapter").iter().all(|p| p["proposal"]["novelty"].is_string()));
        Ok(())
    }
    #[test]
    fn finishing_early_tells_what_is_missing() -> Result<()> {
        // The user finishes before the proposal or before the experiments.
        for (stop, early) in [("ideas", "ehdotus"), ("design", "kokeet")] {
            let s = Halting { inner: tested("hyvä"), at: stop };
            let (_d, mut c) = begin(&s, &inventive(terms(Depth::Tiivis, None)))?;
            assert!(c.investigate("web-x", 1, &mut s.clone(), || 1).is_err());
            assert_eq!(c.library("web-x")?["early"], early);
            let calm = tested("hyvä");
            let end = c.synthesize("web-x", 1, &mut calm.clone(), 1)?;
            assert!(calm.step("ideas").is_empty() && calm.step("design").is_empty() && !end.terminal());
            let md = report(&c)?;
            assert!(md.contains("Kokeita ei ehditty tehdä, koska tutkimus viimeisteltiin ennen niitä.") && part(&md, "Ehdotus").contains("Kehittäminen jäi kesken"), "{stop}");
            assert_eq!(part(&md, "Ehdotus").contains("**Idea 1**"), stop == "design");
            assert_eq!(part(&md, "Ehdotus").contains("Ehdotuksen kirjoitti kielimalli."), stop == "design");
        }
        // The same reason is also shown in an ordinary study.
        let s = Halting { inner: tested("hyvä"), at: "design" };
        let (_d, mut c) = begin(&s, &Terms { lab: true, ..terms(Depth::Tiivis, None) })?;
        assert!(c.investigate("web-x", 1, &mut s.clone(), || 1).is_err());
        assert_eq!(c.library("web-x")?["early"], "kokeet");
        c.synthesize("web-x", 1, &mut tested("hyvä"), 1)?;
        assert!(report(&c)?.contains("Kokeita ei ehditty tehdä, koska"));
        // Without the laboratory finishing does not require a confirmation.
        let (_d, c) = begin(&s, &terms(Depth::Tiivis, None))?;
        assert!(c.library("web-x")?["early"].is_null());
        Ok(())
    }
    #[test]
    fn chosen_idea_survives_an_interruption_and_leads_the_whole_report() -> Result<()> {
        for lone in [false, true] {
            let t = inventive(if lone { own(Depth::Tiivis, None) } else { terms(Depth::Tiivis, None) });
            // The work breaks off after the choice, before there is a description of the idea.
            if lone {
                let s = maker(bench(Mind::eager(), "hyvä"), "hyvä");
                resumed_and_finished(&t, &s, &maker(bench(Mind::eager(), "hyvä"), "hyvä"))?;
                // The reasoner of the background must not invent a method of its own.
                let asked = s.step("reason");
                assert!(!asked.is_empty() && asked.iter().all(|p| p["task"].as_str().unwrap().contains(NO_INVENTING)));
            } else {
                resumed_and_finished(&t, &tested("hyvä"), &tested("hyvä"))?;
            }
        }
        Ok(())
    }
    fn resumed_and_finished<S: Services>(t: &Terms, s: &Maker<S>, other: &Maker<S>) -> Result<()> {
        // When continuing, the chosen idea is described, and the others are not compared again.
        let halting = Halting { inner: s.clone(), at: "spec" };
        let (_d, mut c) = begin(&halting, t)?;
        assert!(c.investigate("web-x", 1, &mut halting.clone(), || 1).is_err());
        let end = c.investigate("web-x", 1, &mut s.clone(), || 1)?;
        assert!(end.terminal(), "{}", end.reason);
        assert_eq!((s.step("ideas").len(), s.step("choose").len()), (1, 1));
        assert_eq!(s.step("spec")[0]["idea"]["name"], "Idea 1");
        assert!(part(&report(&c)?, "Ehdotus").contains("**Idea 2** · *jäi varalle*"));
        // If the user finishes midway, the outline, the chapters and the summary get the same idea.
        let (s, halting) = (other, Halting { inner: other.clone(), at: "spec" });
        let (_d, mut c) = begin(&halting, t)?;
        assert!(c.investigate("web-x", 1, &mut halting.clone(), || 1).is_err());
        let before = ["outline", "chapter", "summary"].map(|v| s.step(v).len());
        c.synthesize("web-x", 1, &mut s.clone(), 1)?;
        for ((step, task), n) in [("outline", IDEA_OUTLINE), ("chapter", IDEA_CHAPTER), ("summary", IDEA_SUMMARY)].into_iter().zip(before) {
            let late = s.step(step).split_off(n);
            assert!(!late.is_empty() && late.iter().all(|p| p["proposal"]["name"] == "Idea 1" && p["task"].as_str().unwrap().contains(task)), "{step}");
        }
        let md = report(&c)?;
        let text = part(&md, "Ehdotus");
        assert!(text.contains("**Idea 1**") && text.contains("ei syntynyt täsmällistä kuvausta") && text.contains("Miksi juuri tämä valittiin: Selvin mekanismi."), "{text}");
        assert!(text.split("### Muut ideat").nth(1).is_some_and(|v| v.contains("Idea 2") && !v.contains("Idea 1")), "{text}");
        Ok(())
    }
    /// The connection breaks at the stage `at` every time.
    #[derive(Clone)]
    struct Halting<S> {
        inner: S,
        at: &'static str,
    }
    impl<S: Services> Services for Halting<S> {
        fn ready(&self) -> bool {
            true
        }
        fn model(&mut self, _: &str, _: &str, _: &Value, _: &AtomicBool) -> Result<(String, i64)> {
            unreachable!()
        }
        fn search(&mut self, q: &str) -> hexel_policy::Result<(u16, Value)> {
            self.inner.search(q)
        }
        fn read(&mut self, url: WebUrl) -> hexel_policy::Result<(WebUrl, String, Vec<u8>)> {
            self.inner.read(url)
        }
        fn can_compute(&self) -> bool {
            true
        }
        fn toolbox(&mut self) -> std::result::Result<Vec<String>, String> {
            self.inner.toolbox()
        }
        fn call(&mut self, a: &Call<'_>, c: &AtomicBool) -> Result<(String, Usage)> {
            if a.prompt["step"] == self.at {
                return Err("transport".into());
            }
            self.inner.call(a, c)
        }
    }
    #[test]
    fn invention_stays_within_the_spending_limit() -> Result<()> {
        let mut made = 0;
        for limit in [60_000, 200_000, 600_000, 2_000_000] {
            for lone in [false, true] {
                let t = inventive(if lone { own(Depth::Perusteellinen, Some(limit)) } else { terms(Depth::Perusteellinen, Some(limit)) });
                let (ended, c, _d) = if lone {
                    let s = maker(bench(Mind::eager(), "hyvä"), "sitkeä");
                    let (d, mut c) = begin(&s, &t)?;
                    (c.investigate("web-x", 1, &mut s.clone(), || 1), c, d)
                } else {
                    let s = tested("sitkeä");
                    let (d, mut c) = begin(&s, &t)?;
                    (c.investigate("web-x", 1, &mut s.clone(), || 1), c, d)
                };
                let (_, spent, open, _) = c.costs("web-x")?;
                assert!(spent + open <= limit, "{limit}");
                assert!(ended.as_ref().is_ok_and(Run::terminal) || made < 2, "{limit} {lone} {:?}", ended.err());
                made += usize::from(ended.is_ok_and(|r| r.terminal()));
            }
        }
        assert!(made >= 5, "{made}");
        Ok(())
    }
    /// A local 8B model returned the deficiencies as objects and broke the search response. Neither must bypass the check.
    #[test]
    fn loose_answers_do_not_skip_the_checks() -> Result<()> {
        assert_eq!(list(&json!([{"correction":"Kirjaa kaava.","description":"Paino [3] puuttuu."}, "Toinen", 4, {}]), 6, 500), ["Paino puuttuu. Kirjaa kaava.", "Toinen"]);
        assert_eq!(list(&json!([{"author":"Tekijä","name":"Menetelmä"}]), 6, 120), ["Menetelmä Tekijä"]);
        assert_eq!(phrase(&json!([{"name":"k","oletus":4}, "x."])), "name: k, oletus: 4; x");
        let s = tested("väljä");
        let (_d, c, end) = run(&s, &inventive(terms(Depth::Tiivis, None)))?;
        assert_eq!(end.phase, Phase::Completed, "{}", end.reason);
        // A deficiency led to a correction, and the novelty was searched for without the model's own search phrases.
        assert_eq!((s.step("spec").len(), s.step("spec")[1]["flaws"][0].clone()), (2, json!("Muuttuja y puuttuu. Alusta se.")));
        let v = c.library("web-x")?["ideas"]["versions"][0].clone();
        assert!(v["kin"]["asked"] == 2 && v["inputs"] == "x: jono, y: raja" && v["parts"][0]["name"] == "Muisti", "{v}");
        Ok(())
    }
    #[test]
    fn remembered_methods_are_searched_one_by_one() -> Result<()> {
        let s = tested("muistetut");
        let t = Terms { science: true, ..inventive(terms(Depth::Tiivis, None)) };
        let (_d, c, _) = run(&s, &t)?;
        // Every name is searched for alone without the author and the abbreviation, and the description as a search of its own.
        let sent = s.sent.lock().unwrap().clone();
        for q in ["Porttimuisti", "Valikoiva unohtaminen pitkissä jonoissa", "osumaton tapa", "muisti unohtaa valikoiden"] {
            assert_eq!(sent.iter().filter(|v| **v == format!("papers {q}")).count(), 1, "{sent:?}");
        }
        // The method's own publication is read although it is not the first hit, and before the other hits of the same search.
        // A name not recognised from a title is told.
        let read = c.plans("web-x")?[0].kin.clone().unwrap().read;
        assert_eq!(read[..2], ["https://julkaisu42.example/420", "https://julkaisu44.example/440"], "{read:?}");
        let pages = c.library("web-x")?["pages"].clone();
        for url in ["https://julkaisu42.example/420", "https://julkaisu44.example/440"] {
            assert!(pages.as_array().unwrap().iter().any(|p| p["key"] == url && p["status"] == "read"), "{url} {pages}");
        }
        let text = part(&report(&c)?, "Ehdotus").to_string();
        assert!(text.contains("joten vertailu ei välttämättä kata niitä: osumaton tapa."), "{text}");
        Ok(())
    }
    #[test]
    fn method_names_and_titles_are_matched() {
        for (known, name) in [("ICAE: In-context Autoencoder for Context Compression (Ge et al.)", "In-context Autoencoder for Context Compression"), ("Activation Beacon (Zhang)", "Activation Beacon"), ("Hexell: muisti", "Hexell"), ("AutoCompressors; Chevalier 2023", "AutoCompressors")] {
            assert_eq!(called(known), tidy_query(name), "{known}");
        }
        for (title, name, sure) in [
            ("Compressive Transformers for Long-Range Sequence Modelling", "compressive transformer", 3),
            ("LLoCO: Learning Long Contexts Offline", "learning long contexts offline", 3),
            ("Long Context Compression with Activation Beacon", "activation beacon", 2),
            ("Learning Longer-term Dependencies in RNNs with Auxiliary Losses", "learning dependencies auxiliary losses", 1),
            // The same words from another topic are not enough, and repeating one word does not make a name long.
            ("Variational Autoencoder based Image Compression with Pyramidal Features and Context Entropy Model", "in-context autoencoder for context compression", 0),
            ("Photosensitizer Activation Strategies for Therapy Beacons", "activation beacon", 0),
            ("Adapting Language Models to Compress Contexts", "autocompressors", 0),
            ("Mikä tahansa", "", 0),
        ] {
            assert_eq!(titled(title, name), sure, "{title}");
        }
    }
    #[test]
    fn long_code_lines_continue_instead_of_being_cut() {
        let long = format!("    talleta[i] = {}", "termi + ".repeat(60));
        let code = listing(&json!(["alku:", long]));
        let words = |s: &str| s.split_whitespace().map(str::to_string).collect::<Vec<_>>();
        assert_eq!(words(&code), words(&format!("alku: {long}")));
        assert!(code.lines().count() > 3 && code.lines().all(|l| l.chars().count() <= LINE) && code.lines().skip(2).all(|l| l.starts_with("        termi") || l.starts_with("        +")), "{code}");
        // Even a line without spaces does not disappear or go round in a loop.
        for odd in ["ä".repeat(LINE * 3), format!("{}x", " ".repeat(LINE * 2)), format!("{}{}", " ".repeat(LINE - 1), "ö".repeat(LINE))] {
            let code = wrapped(&odd);
            assert!(code.iter().all(|l| l.chars().count() <= LINE) && code.concat().replace(' ', "") == odd.replace(' ', ""), "{code:?}");
        }
    }
    #[test]
    fn pseudocode_stays_inside_its_block() {
        let code = |v: Value| listing(&v);
        assert_eq!(code(json!("```python\n\n    a = 1\n\t  b = x[0]\n## Otsikko\n```\n")), "    a = 1\n      b = x[0]\n// Otsikko");
        assert_eq!(code(json!(["    a", "      b ``` c", "    "])), "a\n  b ''' c");
        assert_eq!(code(json!((0..300).map(|i| format!("rivi {i}")).collect::<Vec<_>>())).lines().count(), LINES + 1);
        assert_eq!(code(Value::Null), "");
        assert!(code(json!("ks. https://keksitty.example/a\nx < y")).ends_with("\nx < y"));
    }
}
