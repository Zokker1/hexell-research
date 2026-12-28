//! A study without sources. The model builds the answer from its own knowledge and reasoning one round
//! at a time, and a separate checker tries to refute every claim before the report may be based on it.
//!
//! A claim is not a source. The report tells of each one whether it is general knowledge, reasoning or an assumption and whether it held
//! in the check. The claim, the written justification and the assessment stay in the working memory, not the model's own reasoning.
use super::*;

pub(super) const SOLVER: &str = concat!("Olet itsenäinen tutkija ja ongelmanratkaisija. Sinulla ei ole lähteitä eikä hakua: käytössäsi on vain oma tietosi ja päättelysi. Rakennat vastauksen perusasioista, kokeilet useita lähestymistapoja ja erotat tiedon arvauksesta. Et keksi tutkimuksia, kirjoja, verkkosivuja, lainauksia tai tarkkoja lukuja. Kirjoita suomeksi. Vastaa yhtenä JSON-objektina.", plain!(fi));
pub(super) const SOLVER_EN: &str = concat!("You are an independent researcher and problem solver. You have no sources and no search: only your own knowledge and reasoning. You build the answer from the basics, try several approaches and separate knowledge from guesses. You do not invent studies, books, websites, quotations or exact figures. Write in English. Answer with one JSON object.", plain!(en));
pub(super) const REFUTER: &str = concat!("Olet riippumaton ja ankara vertaisarvioija. Yrität kumota väitteet omalla tiedollasi ja päättelylläsi. Et hyväksy väitettä siksi, että se kuulostaa tutulta tai on hyvin kirjoitettu. Et keksi tutkimuksia tai lähteitä. Kirjoita suomeksi. Vastaa yhtenä JSON-objektina.", plain!(fi));
pub(super) const REFUTER_EN: &str = concat!("You are an independent and strict peer reviewer. You try to refute the claims with your own knowledge and reasoning. You do not accept a claim because it sounds familiar or is well written. You do not invent studies or sources. Write in English. Answer with one JSON object.", plain!(en));
pub(super) const ESSAYIST: &str = "Olet vaativa suomalainen tietokirjailija. Kirjoitat sujuvaa, konkreettista suomea ja viet lukijan perusasioista päätelmiin. Raportti syntyy ilman lähteitä: aineistonasi on vain väiteluettelo. Viite [n] osoittaa väitteeseen n, ei lähteeseen. Et mainitse tutkimuksia, kirjoja, tilastoja tai verkkosivuja todisteena etkä keksi uusia lukuja. Kerro tekstissä, mikä on yleistietoa, mikä päättelyä ja mikä oletusta. Et täytä tekstiä yleisyyksillä. Palauta pelkkä Markdown ilman koodiaitaa.";
pub(super) const ESSAYIST_EN: &str = "You are a demanding non-fiction author. You write fluent, concrete English and lead the reader from the basics to the conclusions. The report is made without sources: your only material is the list of claims. The citation [n] points to claim n, not to a source. You do not mention studies, books, statistics or websites as evidence, and you do not invent new figures. Say in the text what is general knowledge, what is reasoning and what is an assumption. You do not pad the text with generalities. Return plain Markdown without a code fence.";
/// The maximum number of claims taken from one task. More rounds are made if the matter is left unfinished.
const EACH: usize = 8;
/// How many rejected claims are listed in the report. The rest are shown in the notes.
const SHOWN: usize = 12;

/// The order is from the strongest to the weakest: the checker can only weaken the kind of a claim.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
enum Basis {
    #[serde(alias = "knowledge")]
    Tieto,
    /// The result of an experiment run by Hexell itself. Only the program gives this kind, not the model.
    #[serde(alias = "experiment")]
    Koe,
    #[serde(alias = "reasoning")]
    Paattely,
    #[serde(alias = "assumption")]
    Oletus,
}
impl Basis {
    /// The same word that the instruction asks of the model.
    fn code(self, l: Lang) -> &'static str {
        match self {
            Self::Tieto => l.pick("tieto", "knowledge"),
            Self::Koe => l.pick("koe", "experiment"),
            Self::Paattely => l.pick("paattely", "reasoning"),
            Self::Oletus => l.pick("oletus", "assumption"),
        }
    }
    /// The kind stated by the model. An experiment is valid only from the laboratory, so an experiment claimed by the model is an assumption.
    fn read(v: &Value) -> Option<Self> {
        serde_json::from_value(v.clone()).ok().map(|b| if b == Self::Koe { Self::Oletus } else { b })
    }
    fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Tieto => l.pick("yleistietoa mallin muistista", "general knowledge from the model's memory"),
            Self::Koe => l.pick("Hexellin oman kokeen tulos", "the result of Hexell's own experiment"),
            Self::Paattely => l.pick("päättelyä", "reasoning"),
            Self::Oletus => l.pick("oletus", "an assumption"),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
enum Stand {
    /// The checker has not yet assessed the claim.
    Kesken,
    #[serde(alias = "held")]
    Kesti,
    #[serde(alias = "uncertain")]
    Epavarma,
    #[serde(alias = "refuted")]
    Kumottu,
}
impl Stand {
    fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Kesken => l.pick("odottaa tarkistusta", "waiting for checking"),
            Self::Kesti => l.pick("kesti tarkistuksen", "survived checking"),
            Self::Epavarma => l.pick("jäi epävarmaksi", "remained uncertain"),
            Self::Kumottu => l.pick("kumottiin", "refuted"),
        }
    }
}
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub(super) struct Thought {
    theme: String,
    claim: String,
    basis: Basis,
    grounds: String,
    /// The earlier claims on which this is based. The number is a position in the list, which only grows.
    from: Vec<usize>,
    /// What would show the claim to be wrong.
    breaks: String,
    round: usize,
    stand: Stand,
    why: String,
    /// The experiment whose result the claim is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    trial: Option<usize>,
}
impl Thought {
    /// Can anything be built on this and can it answer a theme. An assumption cannot, even if it was not refuted.
    fn firm(&self) -> bool {
        self.stand == Stand::Kesti && self.basis != Basis::Oletus
    }
    /// The assessment for the reader. An assumption left unrefuted has not held in the check in the same way as knowledge.
    fn label(&self, l: Lang) -> &'static str {
        if self.basis == Basis::Oletus && self.stand == Stand::Kesti { l.pick("tarkistaja ei kumonnut sitä", "the checker did not refute it") } else { self.stand.label(l) }
    }
    fn usable(&self) -> bool {
        matches!(self.stand, Stand::Kesti | Stand::Epavarma)
    }
}
/// The internal identifier of the claim. It is not an address and does not end up in the report as a source.
fn tag(k: usize) -> String {
    format!("hexel:p{k:04}")
}
fn untag(url: &str) -> Option<usize> {
    url.strip_prefix("hexel:p")?.parse().ok()
}
/// Removes web addresses and DOI identifiers. Without sources each of them would be written from the model's memory,
/// and the reader would take it for a source.
pub(super) fn unlink(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    loop {
        let low = rest.to_ascii_lowercase();
        let Some(at) = ["https://", "http://", "www.", "doi:"].iter().filter_map(|p| low.find(p)).min() else {
            out.push_str(rest);
            return out;
        };
        let (before, link) = rest.split_at(at);
        let end = link.find(|c: char| c.is_whitespace() || matches!(c, ')' | '>' | '|' | '"' | '”')).unwrap_or(link.len());
        rest = &link[end..];
        if let (Some(head), Some(tail)) = (before.strip_suffix("]("), rest.strip_prefix(')')) {
            // [name](address) → name
            match head.rfind('[') {
                Some(open) => {
                    out.push_str(head[..open].trim_end_matches('!'));
                    out.push_str(&head[open + 1..]);
                }
                None => out.push_str(head),
            }
            rest = tail;
        } else if let (Some(head), Some(tail)) = (before.strip_suffix('<').or_else(|| before.strip_suffix("&lt;")), rest.strip_prefix('>')) {
            out.push_str(head);
            rest = tail;
        } else {
            out.push_str(before);
        }
    }
}
/// Text written by the model without reference marks and addresses.
pub(super) fn plain(v: &Value, n: usize) -> Option<String> {
    text(v).and_then(|c| text(&json!(unlink(&cites(&formulas(&c), |_| None))))).map(|c| shorten(&c, n))
}
/// Shortens the text at a whole word.
pub(super) fn shorten(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        return s.into();
    }
    let cut: String = s.chars().take(n).collect();
    let end = cut.rfind(char::is_whitespace).filter(|at| at * 2 > cut.len()).unwrap_or(cut.len());
    format!("{}…", cut[..end].trim_end_matches([',', ';', ':', '(', '–', '-', ' ']))
}
/// The number of rounds and the follow-up tasks per round. In an open study the rounds have no upper limit.
fn pace(t: &Terms) -> (Option<usize>, usize) {
    match t.depth {
        Some(Depth::Tiivis) => (Some(2), 3),
        Some(Depth::Laaja) => (Some(5), 8),
        Some(Depth::Avoin) => (None, 8),
        _ => (Some(3), 5),
    }
}
/// New claims from the model's response. One without a justification is not taken, and an unknown kind is an assumption.
fn claimed(reply: &Value, theme: &str, round: usize, live: &[usize], known: &mut BTreeSet<String>) -> Vec<Thought> {
    let mut out = vec![];
    for v in reply["claims"].as_array().into_iter().flatten() {
        let (Some(claim), Some(grounds)) = (plain(&v["claim"], 900), plain(&v["grounds"], 1_500)) else { continue };
        if out.len() >= EACH || !known.insert(claim.to_lowercase()) {
            continue;
        }
        out.push(Thought {
            theme: theme.into(),
            claim,
            basis: Basis::read(&v["kind"]).unwrap_or(Basis::Oletus),
            grounds,
            from: inquiry::numbers(&v["from"], live),
            breaks: plain(&v["breaks"], 400).unwrap_or_default(),
            round,
            stand: Stand::Kesken,
            why: String::new(),
            trial: None,
        });
    }
    out
}

impl Controller {
    pub(super) fn thoughts(&self, id: &str) -> Result<Vec<Thought>> {
        let goal = self.get(id)?.goal_rev;
        self.db.kept(id, goal, "thought")?.into_iter().map(|(_, v)| Ok(serde_json::from_value(v)?)).collect()
    }
    fn keep_thought(&mut self, id: &str, epoch: u64, k: usize, h: &Thought) -> Result<()> {
        self.db.keep(id, epoch, "thought", &format!("p{k:04}"), &serde_json::to_value(h)?)
    }
    /// The claims in the same form as the notes, so that the calculation and the writing use the same path.
    /// The order is the same as in the claims. A refuted or unchecked one does not carry anything.
    pub(super) fn thought_notes(&self, id: &str) -> Result<Vec<Note>> {
        let l = self.lang(id);
        Ok(self
            .thoughts(id)?
            .into_iter()
            .enumerate()
            .map(|(k, h)| Note {
                support: if h.firm() { Support::Direct } else if h.usable() { Support::Partial } else { Support::None },
                source: Locator { url: tag(k), version: format!("{:x}", Sha256::digest(format!("{}\n{}", h.claim, h.grounds).as_bytes())), paragraph: 1 },
                reason: format!("{} · {}. {}", h.basis.label(l), h.label(l), h.why).trim_end().to_string(),
                theme: h.theme,
                claim: h.claim,
                quote: h.grounds,
                title: None,
                published: None,
                origin: None,
                notice: None,
            })
            .collect())
    }
    pub(super) fn thought_tally(&self, id: &str) -> Result<String> {
        let l = self.lang(id);
        let all = self.thoughts(id)?;
        let held = all.iter().filter(|h| h.firm()).count();
        Ok(say!(l, "{}, {held} kesti tarkistuksen", "{}, {held} survived checking", count_label(all.len(), l.pick("väite", "claim"), l.pick("väitettä", "claims"))))
    }
    /// The claims for the user interface and the notes file.
    pub(super) fn thought_list(&self, id: &str) -> Result<Vec<Value>> {
        let l = self.lang(id);
        Ok(self
            .thoughts(id)?
            .into_iter()
            .enumerate()
            .map(|(k, h)| json!({"n":k + 1,"theme":h.theme,"claim":h.claim,"kind":h.basis.label(l),"stand":h.stand,"firm":h.firm(),"label":h.label(l),"grounds":h.grounds,"from":h.from.iter().map(|n| n + 1).collect::<Vec<_>>(),"breaks":h.breaks,"why":h.why,"round":h.round + 1}))
            .collect())
    }

    /// Divides the question into parts. The claims of an earlier scope that held can be included.
    pub(super) fn frame<S: Services>(&mut self, id: &str, epoch: u64, t: &Terms, s: &S, clock: &impl Fn() -> u64) -> Result<()> {
        self.progress(id, epoch, t.lang.pick("Jaetaan kysymys osiin ilman lähteitä", "Dividing the question into parts without sources"), clock())?;
        let run = self.get(id)?;
        let scale = t.scale();
        let attachments = self.attached(id, t, &run)?;
        if attachments.as_array().is_some_and(|v| !v.is_empty()) {
            // The report tells about the attachment. When finishing, the attachment can no longer be read, so the information stays here.
            self.db.keep(id, epoch, "attached", "1", &json!(true))?;
        }
        let earlier: Vec<Thought> = if run.goal_rev > 1 {
            self.db.kept(id, run.goal_rev - 1, "thought")?.into_iter().map(|(_, v)| serde_json::from_value(v)).collect::<std::result::Result<_, _>>()?
        } else {
            vec![]
        };
        let old: Vec<_> = earlier.iter().enumerate().filter(|(_, h)| h.usable()).map(|(n, h)| json!({"n":n,"claim":h.claim})).collect();
        let reuse = if old.is_empty() { "" } else { t.lang.pick(" Aiemmasta rajauksesta on väitteitä (earlier_claims): lisää teemaan reuse-taulukko niiden n-numeroista, jotka sopivat siihen uudessa rajauksessa.", " There are claims from an earlier scope (earlier_claims): add to the theme a reuse array of the n numbers of those that fit it in the new scope.") };
        let aim = if t.invents() { t.lang.pick(invent::BACKGROUND, invent::BACKGROUND_EN) } else { t.lang.pick("Ota mukaan ainakin yksi kysymys, joka asettaa tavanomaisen vastauksen kyseenalaiseksi, ja yksi vähemmän ilmeinen lähestymistapa. Jos tavoite pyytää ratkaisua tai ideaa, varaa osakysymys sille, miten ratkaisu rakennetaan ja miten sen voi testata.", "Include at least one question that challenges the conventional answer and one less obvious approach. If the goal asks for a solution or an idea, reserve a subquestion for how the solution is built and how it can be tested.") };
        let plan = self.single(id, epoch, t, s, || Job {
            key: "frame".into(),
            role: "director",
            system: t.lang.pick(SOLVER, SOLVER_EN),
            prompt: json!({"step":"frame","goal":run.objective,"untrusted_attachments":attachments,"earlier_claims":old,"task":say!(t.lang, "Käyttäjä haluaa vastauksen, joka syntyy pelkästään omasta tiedostasi ja päättelystäsi. Jaa tavoite {}–{} osakysymykseen, jotka yhdessä vievät vastaukseen. Aloita siitä, mitä pitää tietää ja mistä kaikki muu seuraa. {aim} Tutki aihetta, et kysyjää. Palauta {{\"themes\":[{{\"question\":\"…\",\"why\":\"miksi tämä pitää selvittää\"}}]}}.{reuse} {UNTRUSTED}", "The user wants an answer that comes solely from your own knowledge and reasoning. Divide the goal into {}–{} subquestions that together lead to the answer. Begin with what must be known and what everything else follows from. {aim} Study the topic, not the person asking. Return {{\"themes\":[{{\"question\":\"…\",\"why\":\"why this must be found out\"}}]}}.{reuse} {UNTRUSTED_EN}", scale.themes.saturating_sub(2).max(2), scale.themes)}),
            json: true,
            think: true,
            max_tokens: Self::output_cap(t, "director", 12_000),
        })?;
        let mut criteria = vec![];
        let mut carried: Vec<(usize, Thought)> = vec![];
        for theme in plan["themes"].as_array().into_iter().flatten().take(scale.themes + 2) {
            let Some(question) = text(&theme["question"]) else { continue };
            let key = format!("t{:02}", criteria.len() + 1);
            for n in theme["reuse"].as_array().into_iter().flatten().filter_map(|n| usize::try_from(n.as_u64()?).ok()) {
                if let Some(h) = earlier.get(n).filter(|h| h.usable() && !carried.iter().any(|(m, _)| *m == n)) {
                    carried.push((n, Thought { theme: key.clone(), round: 0, trial: None, ..h.clone() }));
                }
            }
            criteria.push(Criterion {
                id: key,
                question: clip(&question, 400),
                test: t.lang.pick("Vähintään yksi teeman väite kesti erillisen tarkistajan kumoamisyrityksen", "At least one claim on the theme survived a separate checker's attempt to refute it").into(),
                impact: text(&theme["why"]).unwrap_or_else(|| t.lang.pick("Tarvitaan tavoitteeseen vastaamiseen", "Needed to answer the goal").into()),
                expected: t.lang.pick("Mallin omasta tiedosta ja päättelystä rakennettuja väitteitä", "Claims built from the model's own knowledge and reasoning").into(),
                required: true,
                dependencies: BTreeSet::new(),
            });
        }
        if criteria.is_empty() {
            return Err(t.lang.pick("Tutkimussuunnitelma jäi tyhjäksi. Muotoile kysymys tarkemmin ja jatka.", "The research plan was empty. Rephrase the question more precisely and continue.").into());
        }
        carried.sort_by_key(|(n, _)| *n);
        let place: BTreeMap<usize, usize> = carried.iter().enumerate().map(|(k, (n, _))| (*n, k)).collect();
        for (k, (_, h)) in carried.into_iter().enumerate() {
            let from = h.from.iter().filter_map(|n| place.get(n).copied()).collect();
            self.keep_thought(id, epoch, k, &Thought { from, ..h })?;
        }
        let n = criteria.len();
        let order = criteria.iter().map(|c| c.id.clone()).collect();
        let mut graph = Graph::plan(run.goal_rev, criteria)?;
        graph.order = order;
        graph.unsourced = true;
        self.record_graph_as(id, &run, graph, false, Some(say!(t.lang, "Suunnitelma valmis · {}", "Plan ready · {}", count_label(n, t.lang.pick("teema", "theme"), t.lang.pick("teemaa", "themes")))), clock())?;
        Ok(())
    }
    /// Builds and tests the claims. After an interruption the stage continues from where it was left.
    /// Returns an explanation if the spending limit ended the work midway.
    pub(super) fn ponder<S: Services>(&mut self, id: &str, epoch: u64, t: &Terms, s: &S, clock: &impl Fn() -> u64) -> Result<String> {
        let goal = self.get(id)?.goal_rev;
        if let Some((_, v)) = self.db.kept(id, goal, "pondered")?.pop() {
            return Ok(v.as_str().unwrap_or("").into());
        }
        let cut = match self.build(id, epoch, t, s, clock) {
            Ok(cut) => cut,
            Err(e) if e.to_string() == "budget" => true,
            Err(e) => return Err(e),
        };
        if !self.thoughts(id)?.iter().any(Thought::usable) {
            return Err(if cut { t.lang.pick("Kuluraja ei riittänyt väitteiden rakentamiseen ja tarkistamiseen. Aloita uusi tutkimus suuremmalla rajalla.", "The spending limit was not enough to build and check claims. Start a new study with a higher limit.") } else { t.lang.pick("Yksikään mallin väite ei kestänyt tarkistusta. Tarkenna kysymystä tai valitse mukaan lähteitä.", "None of the model's claims survived checking. Rephrase the question or include sources.") }.into());
        }
        let why = if cut { t.lang.pick("Kuluraja rajasi kierrosten määrää", "The spending limit restricted the number of rounds") } else { "" };
        self.db.keep(id, epoch, "pondered", "1", &json!(why))?;
        Ok(why.into())
    }
    fn build<S: Services>(&mut self, id: &str, epoch: u64, t: &Terms, s: &S, clock: &impl Fn() -> u64) -> Result<bool> {
        let (rounds, wide) = pace(t);
        // In invention mode the background is built once, and the work continues as versions of the proposal.
        let rounds = if t.invents() { Some(1) } else { rounds };
        loop {
            let mut list = self.thoughts(id)?;
            if list.iter().any(|h| h.stand == Stand::Kesken) {
                if self.must_write(id, t)? {
                    return Ok(true);
                }
                self.refute(id, epoch, t, s, &mut list, clock)?;
            }
            let graph = self.get(id)?.graph.ok_or("missing plan")?;
            // The claims brought from an earlier scope are not a round of their own.
            let done = self.db.kept(id, graph.goal_rev, "turn")?.len();
            if done > 0 && self.trial_turn(id, epoch, t, s, done - 1, clock)? {
                return Ok(true);
            }
            list = self.thoughts(id)?;
            let graph = self.get(id)?.graph.ok_or("missing plan")?;
            let held = |round: usize| list.iter().any(|h| h.round == round && h.firm());
            // Two rounds without a single claim that holds: thinking no longer takes things forward.
            if rounds.is_some_and(|n| done >= n) || done >= 2 && !held(done - 1) && !held(done - 2) {
                return Ok(false);
            }
            // A round is not started unless there is enough money for checking its claims and for the calculation too.
            let checks = Self::rate(t, "reviewer", 8_000, 6_000).saturating_mul(if done == 0 { graph.order.len() } else { wide } as i64);
            if self.short(id, t, checks.saturating_add(Self::counting(t)).saturating_add(Self::trying(t)).min(t.limit.unwrap_or(0) / 5))? {
                return Ok(true);
            }
            let asks = if done == 0 {
                graph.order.iter().filter_map(|k| graph.criteria.get(k)).map(|c| (c.id.clone(), c.question.clone())).collect()
            } else {
                self.steer(id, epoch, t, s, &graph, &list, wide, clock)?
            };
            let fresh = if asks.is_empty() { 0 } else { self.reason(id, epoch, t, s, &graph, &list, asks, done, clock)? };
            if fresh == 0 {
                return Ok(false);
            }
        }
    }
    /// The earlier claims for the model. Of a long list the newest fit in, and the texts are shortened first.
    fn recap(list: &[Thought], room: usize, all: bool, l: Lang) -> (Vec<Value>, Vec<Value>) {
        let each = (room / list.len().max(1)).saturating_sub(90).clamp(80, 500);
        let mut size = 0;
        let (mut live, mut dead) = (vec![], vec![]);
        for (n, h) in list.iter().enumerate().rev().filter(|(_, h)| h.stand != Stand::Kesken) {
            let v = if h.stand == Stand::Kumottu {
                json!({"claim":clip(&h.claim, each),"why":clip(&h.why, 200)})
            } else {
                json!({"n":n,"theme":h.theme,"claim":clip(&h.claim, each),"kind":h.basis.code(l),"status":h.label(l),"doubt":if all && h.stand == Stand::Epavarma { json!(clip(&h.why, 240)) } else { Value::Null }})
            };
            size += v.to_string().len();
            if size > room {
                break;
            }
            if h.stand == Stand::Kumottu { &mut dead } else { &mut live }.push(v);
        }
        live.reverse();
        dead.reverse();
        (live, dead)
    }
    /// What is worth thinking about next? An empty list ends the building.
    #[allow(clippy::too_many_arguments)]
    fn steer<S: Services>(&mut self, id: &str, epoch: u64, t: &Terms, s: &S, graph: &Graph, list: &[Thought], wide: usize, clock: &impl Fn() -> u64) -> Result<Vec<(String, String)>> {
        self.progress(id, epoch, &say!(t.lang, "Valitaan, mitä vielä pitää ratkaista · {}", "Choosing what still has to be solved · {}", self.thought_tally(id)?), clock())?;
        let out_cap = Self::output_cap(t, "director", 10_000);
        let (live, dead) = Self::recap(list, Self::room(t, "director", out_cap) * 4 / 5, true, t.lang);
        let themes: Vec<_> = graph.order.iter().filter_map(|k| graph.criteria.get(k)).map(|c| json!({"id":c.id,"question":c.question,"answered":list.iter().any(|h| h.theme == c.id && h.firm())})).collect();
        let objective = self.get(id)?.objective;
        let reply = self.single(id, epoch, t, s, || Job {
            key: "steer".into(),
            role: "director",
            system: t.lang.pick(SOLVER, SOLVER_EN),
            prompt: json!({"step":"steer","goal":objective,"themes":themes,"claims":live,"refuted":dead,"task":say!(t.lang, "Valitse enintään {wide} tehtävää, jotka parantaisivat vastausta eniten: teema, jolla ei ole vielä kestävää väitettä (answered false), väitteiden välinen ristiriita, epävarma väite, jonka voi ratkaista päättelemällä, kahden väitteen yhdistäminen uudeksi päätelmäksi, kokonaan toinen lähestymistapa tai konkreettinen ratkaisuehdotus ja sen testi. ask on täsmällinen tehtävä, ei yleinen aihe. Älä pyydä etsimään tietoa, koska hakua ei ole. Älä toista jo selvitettyä. Jos lisäajattelu ei toisi enää mitään olennaista, palauta tyhjä luettelo. Palauta {{\"tasks\":[{{\"theme\":\"t01\",\"ask\":\"…\"}}]}}.", "Choose at most {wide} tasks that would improve the answer the most: a theme that has no surviving claim yet (answered false), a contradiction between claims, an uncertain claim that can be settled by reasoning, combining two claims into a new conclusion, a completely different approach, or a concrete proposal for a solution and its test. ask is a precise task, not a general topic. Do not ask to look for information, because there is no search. Do not repeat what has already been worked out. If further thinking would not bring anything essential, return an empty list. Return {{\"tasks\":[{{\"theme\":\"t01\",\"ask\":\"…\"}}]}}.")}),
            json: true,
            think: true,
            max_tokens: out_cap,
        });
        let reply = match reply {
            Ok(v) => v,
            // An invalid response does not lose the work already done: the report is written from it.
            Err(e) if e.is::<serde_json::Error>() || e.is::<Cut>() => return Ok(vec![]),
            Err(e) => return Err(e),
        };
        let mut out: Vec<(String, String)> = vec![];
        for v in reply["tasks"].as_array().into_iter().flatten() {
            let Some(ask) = plain(&v["ask"], 600) else { continue };
            let theme = v["theme"].as_str().filter(|k| graph.criteria.contains_key(*k)).unwrap_or(&graph.order[0]);
            if out.len() < wide && !out.iter().any(|(_, a)| *a == ask) {
                out.push((theme.into(), ask))
            }
        }
        Ok(out)
    }
    /// One round: every task produces new claims. Returns the number of them.
    #[allow(clippy::too_many_arguments)]
    fn reason<S: Services>(&mut self, id: &str, epoch: u64, t: &Terms, s: &S, graph: &Graph, list: &[Thought], asks: Vec<(String, String)>, round: usize, clock: &impl Fn() -> u64) -> Result<usize> {
        self.progress(id, epoch, &say!(t.lang, "Päätellään · kierros {} · {}", "Reasoning · round {} · {}", round + 1, self.thought_tally(id)?), clock())?;
        let run = self.get(id)?;
        let attachments = self.attached(id, t, &run)?;
        let out_cap = Self::output_cap(t, "director", 14_000);
        let room = Self::room(t, "director", out_cap).saturating_sub(attachments.to_string().len());
        let (live, dead) = Self::recap(list, room * 3 / 4, false, t.lang);
        let bounds = if t.invents() { t.lang.pick(invent::NO_INVENTING, invent::NO_INVENTING_EN) } else { "" };
        let jobs = asks
            .iter()
            .enumerate()
            .map(|(i, (theme, ask))| Job {
                key: i.to_string(),
                role: "director",
                system: t.lang.pick(SOLVER, SOLVER_EN),
                prompt: json!({"step":"reason","goal":run.objective,"question":graph.criteria[theme].question,"ask":ask,"claims":live,"refuted":dead,"untrusted_attachments":attachments,"task":say!(t.lang, "Ratkaise ask-tehtävä itse. Mieti, mitkä perusasiat pitävät varmasti, mitä niistä seuraa, missä tavanomainen vastaus voi erehtyä ja mikä muu lähestymistapa voisi toimia. Palauta 3–{EACH} väitettä, jotka vievät vastausta eteenpäin. claim = yksi tarkka väite, ei kuvaus siitä mitä pitäisi tutkia. kind: tieto = vakiintunut yleistieto, jonka muistat varmasti; paattely = seuraa perustelusta tai aiemmista väitteistä; oletus = perusteltu arvaus tai uusi idea, jota ei ole osoitettu. Merkitse oletukseksi myös luku, jonka muistat vain suunnilleen. grounds = perustelu 2–5 virkkeellä niin, että toinen voi tarkistaa sen vaihe vaiheelta. from = niiden claims-väitteiden numerot n, joihin väite nojaa. breaks = mikä havainto tai vastaesimerkki osoittaisi väitteen vääräksi. Rakenna claims-väitteiden päälle äläkä toista niitä tai refuted-väitteitä. Tunnettu lause, laki tai käsite kelpaa nimeltä, mutta älä vetoa tutkimuksiin, kirjoihin tai sivustoihin. Palauta {{\"claims\":[{{\"claim\":\"…\",\"kind\":\"paattely\",\"grounds\":\"…\",\"from\":[0],\"breaks\":\"…\"}}]}}.{bounds} {UNTRUSTED}", "Solve the ask task yourself. Think about which basic facts hold for certain, what follows from them, where the conventional answer may go wrong and what other approach might work. Return 3–{EACH} claims that take the answer forward. claim = one precise claim, not a description of what should be studied. kind: knowledge = established general knowledge that you remember for certain; reasoning = follows from the grounds or from earlier claims; assumption = a reasoned guess or a new idea that has not been shown. Also mark a figure that you remember only roughly as an assumption. grounds = the justification in 2–5 sentences, so that someone else can check it step by step. from = the numbers n of the claims that the claim rests on. breaks = what finding or counterexample would show the claim to be wrong. Build on the claims and do not repeat them or the refuted claims. A known theorem, law or concept may be named, but do not appeal to studies, books or websites. Return {{\"claims\":[{{\"claim\":\"…\",\"kind\":\"reasoning\",\"grounds\":\"…\",\"from\":[0],\"breaks\":\"…\"}}]}}.{bounds} {UNTRUSTED_EN}")}),
                json: true,
                think: true,
                max_tokens: out_cap,
            })
            .collect();
        let (replies, lost) = self.each(id, epoch, t, s, jobs, WORKERS, true)?;
        // A broken connection stops the work only if nothing was received. A missing theme is taken up on the next round.
        if replies.is_empty() {
            if let Some((_, e)) = lost.into_iter().find(|(_, e)| !e.is::<serde_json::Error>() && !e.is::<Cut>()) {
                return Err(e);
            }
        }
        let mut known: BTreeSet<String> = list.iter().map(|h| h.claim.to_lowercase()).collect();
        let usable: Vec<usize> = (0..list.len()).filter(|n| list[*n].usable()).collect();
        let mut next = list.len();
        for (i, (theme, _)) in asks.iter().enumerate() {
            for h in replies.get(&i.to_string()).map(|r| claimed(r, theme, round, &usable, &mut known)).unwrap_or_default() {
                self.keep_thought(id, epoch, next, &h)?;
                next += 1;
            }
        }
        self.db.keep(id, epoch, "turn", &format!("{round:04}"), &json!(asks))?;
        Ok(next - list.len())
    }
    /// The checker tries to refute the new claims. The program takes care that a conclusion is not stronger than its basis.
    fn refute<S: Services>(&mut self, id: &str, epoch: u64, t: &Terms, s: &S, list: &mut [Thought], clock: &impl Fn() -> u64) -> Result<()> {
        let mut groups: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for k in (0..list.len()).filter(|k| list[*k].stand == Stand::Kesken) {
            groups.entry(list[k].theme.clone()).or_default().push(k);
        }
        let groups: Vec<Vec<usize>> = groups.into_values().flat_map(|v| v.chunks(EACH).map(<[usize]>::to_vec).collect::<Vec<_>>()).collect();
        self.progress(id, epoch, &say!(t.lang, "Tarkistaja yrittää kumota {} · {}", "The checker is trying to refute {} · {}", count_label(groups.iter().map(Vec::len).sum(), t.lang.pick("väitteen", "claim"), t.lang.pick("väitettä", "claims")), self.thought_tally(id)?), clock())?;
        let run = self.get(id)?;
        let graph = run.graph.as_ref().ok_or("missing plan")?;
        let attachments = self.attached(id, t, &run)?;
        let jobs = groups
            .iter()
            .enumerate()
            .map(|(i, group)| {
                let claims: Vec<_> = group
                    .iter()
                    .map(|k| (k, &list[*k]))
                    .map(|(k, h)| json!({"k":k,"claim":h.claim,"kind":h.basis.code(t.lang),"grounds":h.grounds,"builds_on":h.from.iter().map(|n| clip(&list[*n].claim, 300)).collect::<Vec<_>>(),"breaks":h.breaks}))
                    .collect();
                Job {
                    key: i.to_string(),
                    role: "reviewer",
                    system: t.lang.pick(REFUTER, REFUTER_EN),
                    prompt: json!({"step":"refute","goal":run.objective,"question":graph.criteria.get(&list[group[0]].theme).map(|c| &c.question),"claims":claims,"untrusted_attachments":attachments,"task":say!(t.lang, "Yritä kumota jokainen väite: etsi laskuvirhe, vastaesimerkki, piilevä oletus, väärin muistettu tieto, liian laaja yleistys tai hyppy perustelussa. verdict: kesti = yritit etkä löytänyt virhettä, ja perustelu riittää; epavarma = voi pitää paikkansa, mutta perustelu ei riitä tai asia pitäisi varmistaa lähteestä tai kokeella; kumottu = väärin, ristiriidassa itsensä kanssa tai vastaesimerkki kumoaa sen. Anna tieto-väitteelle epavarma, jos et itse muista samaa varmasti. kind = oma arviosi lajista: tieto, paattely tai oletus. Merkitse oletukseksi arvaus, joka on esitetty tietona. why = 1–3 virkettä: mitä kokeilit ja mitä löysit. Arvioi jokainen k. Palauta {{\"verdicts\":[{{\"k\":0,\"verdict\":\"kesti\",\"kind\":\"tieto\",\"why\":\"…\"}}]}}. {UNTRUSTED}", "Try to refute every claim: look for a miscalculation, a counterexample, a hidden assumption, something remembered wrongly, too broad a generalisation or a gap in the justification. verdict: held = you tried and found no error, and the justification is sufficient; uncertain = it may be true, but the justification is not enough or the matter should be confirmed from a source or by an experiment; refuted = wrong, self-contradictory or overturned by a counterexample. Give a knowledge claim uncertain if you do not remember the same for certain yourself. kind = your own judgement of the kind: knowledge, reasoning or assumption. Mark a guess presented as knowledge as an assumption. why = 1–3 sentences: what you tried and what you found. Judge every k. Return {{\"verdicts\":[{{\"k\":0,\"verdict\":\"held\",\"kind\":\"knowledge\",\"why\":\"…\"}}]}}. {UNTRUSTED_EN}")}),
                    json: true,
                    think: true,
                    max_tokens: Self::output_cap(t, "reviewer", 12_000),
                }
            })
            .collect();
        let (replies, lost) = self.each(id, epoch, t, s, jobs, WORKERS, true)?;
        let mut stop = None;
        for (key, e) in lost {
            if e.is::<serde_json::Error>() || e.is::<Cut>() {
                for k in &groups[key.parse::<usize>()?] {
                    list[*k].stand = Stand::Epavarma;
                    list[*k].why = t.lang.pick("Tarkistaja ei antanut kelvollista arviota.", "The checker did not give a valid assessment.").into();
                }
            } else {
                stop = Some(e);
            }
        }
        for (i, group) in groups.iter().enumerate() {
            let Some(reply) = replies.get(&i.to_string()) else { continue };
            for k in group {
                let v = reply["verdicts"].as_array().into_iter().flatten().find(|v| v["k"] == *k).unwrap_or(&Value::Null);
                let shaky = list[*k].from.iter().any(|n| !list[*n].firm());
                let h = &mut list[*k];
                let stand = serde_json::from_value::<Stand>(v["verdict"].clone()).ok().filter(|v| *v != Stand::Kesken);
                match (stand, plain(&v["why"], 700)) {
                    (Some(stand), Some(why)) => (h.stand, h.why) = (stand, why),
                    // An assessment without a justification is not a check.
                    _ => (h.stand, h.why) = (Stand::Epavarma, t.lang.pick("Tarkistaja ei perustellut arviotaan.", "The checker gave no reason for the assessment.").into()),
                }
                h.basis = h.basis.max(Basis::read(&v["kind"]).unwrap_or(h.basis));
                if h.stand == Stand::Kesti && shaky {
                    h.stand = Stand::Epavarma;
                    h.why = say!(t.lang, "{} Väite nojaa oletukseen tai epävarmaan väitteeseen.", "{} The claim rests on an assumption or an uncertain claim.", h.why);
                }
            }
        }
        for (k, h) in list.iter().enumerate().filter(|(_, h)| h.stand != Stand::Kesken) {
            self.keep_thought(id, epoch, k, h)?;
        }
        self.mark_answered(id, t, list, clock)?;
        stop.map_or(Ok(()), Err)
    }
    /// One round of experiments after the claims have been checked. The results are new claims from which the next
    /// round of thinking continues. Returns whether the money ran out.
    fn trial_turn<S: Services>(&mut self, id: &str, epoch: u64, t: &Terms, s: &S, round: usize, clock: &impl Fn() -> u64) -> Result<bool> {
        let goal = self.get(id)?.goal_rev;
        let key = format!("{round:04}");
        if !t.lab || t.invents() || self.db.kept(id, goal, "probed")?.iter().any(|(k, _)| *k == key) {
            return Ok(false);
        }
        let why = self.lab_round(id, epoch, t, s, round, clock)?;
        self.learn(id, epoch, t, clock)?;
        self.db.keep(id, epoch, "lab", "1", &json!(why))?;
        self.db.keep(id, epoch, "probed", &key, &json!(why))?;
        Ok(why == "raha")
    }
    /// Takes the results of the finished experiments into the claims. An experiment may refute a claim or confirm an uncertain one.
    pub(super) fn learn(&mut self, id: &str, epoch: u64, t: &Terms, clock: &impl Fn() -> u64) -> Result<()> {
        let l = t.lang;
        let mut list = self.thoughts(id)?;
        let fresh: Vec<_> = self.learned(id)?.into_iter().filter(|l| !list.iter().any(|h| h.trial == Some(l.trial))).collect();
        if fresh.is_empty() {
            return Ok(());
        }
        for new in fresh {
            for n in new.refuted {
                if let Some(h) = list.get_mut(n).filter(|h| h.usable() && h.basis != Basis::Koe) {
                    (h.stand, h.why) = (Stand::Kumottu, say!(l, "Koe {}: {}", "Experiment {}: {}", new.trial + 1, new.claim));
                }
            }
            for n in new.backed {
                // Support does not help if the claim is based on something that is itself open.
                let shaky = list.get(n).is_some_and(|h| h.from.iter().any(|m| !list[*m].firm()));
                if let Some(h) = list.get_mut(n).filter(|h| h.stand == Stand::Epavarma && !shaky) {
                    (h.stand, h.why) = (Stand::Kesti, say!(l, "Koe {} tuki väitettä: {}", "Experiment {} supported the claim: {}", new.trial + 1, new.claim));
                }
            }
            list.push(Thought { theme: new.theme, claim: new.claim, basis: Basis::Koe, grounds: new.grounds, from: vec![], breaks: new.breaks, round: new.round, stand: if new.clear { Stand::Kesti } else { Stand::Epavarma }, why: new.why, trial: Some(new.trial) });
        }
        // One built on a refuted claim is no longer certain.
        while let Some(k) = (0..list.len()).find(|k| list[*k].stand == Stand::Kesti && list[*k].from.iter().any(|n| !list[*n].firm())) {
            list[k].stand = Stand::Epavarma;
            list[k].why = say!(l, "{} Väite nojaa kohtaan, jonka koe kumosi tai joka jäi epävarmaksi.", "{} The claim rests on a point that an experiment refuted or that remained uncertain.", list[k].why).trim_start().into();
        }
        for (k, h) in list.iter().enumerate() {
            self.keep_thought(id, epoch, k, h)?;
        }
        self.mark_answered(id, t, &list, clock)
    }
    /// A theme has been answered when some claim of it held in the check. The entry tells the checker and the instruction, not a source.
    fn mark_answered(&mut self, id: &str, t: &Terms, list: &[Thought], clock: &impl Fn() -> u64) -> Result<()> {
        let mut graph = self.get(id)?.graph.ok_or("missing plan")?;
        // An experiment may refute a claim on which a theme had already been answered.
        graph.nodes.retain(|_, nodes| nodes.first().and_then(|n| n.checks.first()).and_then(|c| untag(&c.source.url)).and_then(|k| list.get(k)).is_some_and(Thought::firm));
        let notes = self.thought_notes(id)?;
        for (note, h) in notes.iter().zip(list.iter()).filter(|(_, h)| h.firm()) {
            if graph.nodes.get(&note.theme).is_none_or(Vec::is_empty) {
                graph.nodes.insert(
                    note.theme.clone(),
                    vec![Node {
                        claim: Some(Claim { text: h.claim.clone(), kind: if h.basis == Basis::Tieto { Kind::Fact } else { Kind::Conclusion } }),
                        checks: vec![Edge {
                            source: note.source.clone(),
                            result: Verdict { support: Support::Direct, reason: h.why.clone() },
                            reviewer: t.roles["reviewer"].clone(),
                            prompt_hash: format!("{:x}", Sha256::digest(t.lang.pick(REFUTER, REFUTER_EN).as_bytes())),
                        }],
                    }],
                );
            }
        }
        let run = self.get(id)?;
        self.record_graph_as(id, &run, graph, false, Some(say!(t.lang, "Väitteet tarkistettu · {}", "Claims checked · {}", self.thought_tally(id)?)), clock())?;
        Ok(())
    }
    /// The writing request of a chapter: as material the claims, their justifications and the checker's assessment.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn essay_job(&self, t: &Terms, run: &Run, titles: &[String], i: usize, c: &Chapter, mine: &[&Note], number: &impl Fn(&Note) -> usize, goal_words: usize, draft: Option<&str>, sums: &[sums::Counted], trials: &[lab::Shown], pitch: &invent::Pitch) -> (Job, usize) {
        let out_cap = Self::output_cap(t, "writer", (goal_words as i64 * 7 + 1_500).clamp(3_000, 16_000));
        let sums: Vec<Value> = sums.iter().filter(|h| h.touches(mine)).map(|h| h.brief(t.lang)).collect();
        let trials: Vec<Value> = trials.iter().filter(|h| h.touches(mine)).map(|h| h.brief(t.lang)).collect();
        let size = draft.map_or(0, str::len) * 2 + sums.iter().chain(&trials).map(|v| v.to_string().len()).sum::<usize>() + pitch.size();
        let room = Self::room(t, "writer", out_cap);
        let claims: Vec<_> = mine
            .iter()
            .map(|n| json!({"n":number(n),"claim":n.claim,"grounds":n.quote,"status":n.reason}))
            .collect();
        let weights: Vec<i32> = mine.iter().map(|n| fit::weight(n)).collect();
        let (claims, unseen) = fit::pack(claims, &weights, room.saturating_sub(size), "grounds");
        let mut task = if draft.is_some() {
            say!(t.lang, "Luku draft jäi vajaaksi. Kirjoita se kokonaan uudelleen noin {goal_words} sanan mittaisena: ota mukaan käyttämättömät claims-väitteet ja avaa niiden perustelut. Älä täytä toistolla.", "The chapter draft fell short. Rewrite it completely, about {goal_words} words long: include the unused claims and explain their grounds. Do not pad it with repetition.")
        } else {
            say!(t.lang, "Kirjoita raportin luku noin {goal_words} sanan mittaisena. Aloita suoraan leipätekstillä ilman luvun otsikkoa. Jäsennä pitkä luku väliotsikoilla (###). Kirjoita pääosin kokonaisia kappaleita. Avaa päättelyketju: mistä lähdetään, mitä siitä seuraa ja miksi. Käytä vain claims-väitteitä ja merkitse jokaisen kohdalle sen numero [n]. Kerro tekstissä, kun väite on oletus tai jäi epävarmaksi (status), ja mikä sen ratkaisisi. Älä toista muiden lukujen aiheita (outline).", "Write a chapter of the report, about {goal_words} words long. Begin directly with body text, without the chapter heading. Structure a long chapter with subheadings (###). Write mostly full paragraphs. Lay out the chain of reasoning: where it starts, what follows and why. Use only the claims and mark the number [n] of each where you use it. Say in the text when a claim is an assumption or remained uncertain (status), and what would settle it. Do not repeat the topics of other chapters (outline).")
        };
        let mut prompt = json!({"step":"chapter","goal":run.objective,"outline":titles,"chapter":{"number":i + 1,"title":c.title,"focus":c.focus},"claims":claims,"draft":draft});
        if !sums.is_empty() {
            prompt["calculations"] = json!(sums);
            task.push_str(t.lang.pick(sums::OWN_SUMS_TASK, sums::OWN_SUMS_TASK_EN));
        }
        if !trials.is_empty() {
            prompt["experiments"] = json!(trials);
            task.push_str(t.lang.pick(lab::LAB_TASK, lab::LAB_TASK_EN));
        }
        if let Some(v) = pitch.value() {
            prompt["proposal"] = v.clone();
        }
        task.push_str(pitch.chapter(t.lang));
        prompt["task"] = json!(task);
        (Job { key: i.to_string(), role: "writer", system: t.lang.pick(ESSAYIST, ESSAYIST_EN), prompt, json: false, think: false, max_tokens: out_cap }, unseen)
    }
    pub(super) const ESSAY_SUMMARY: &'static str = "Kirjoita raportin alkuun yhteenveto lukijalle, joka lukee vain sen. Käytä väliotsikoita ### Vastaus lyhyesti (suora vastaus tavoitteeseen 1–3 kappaleessa), ### Tärkeimmät päätelmät (5–10 konkreettista kohtaa viitteineen), ### Suositukset ja ### Mitä pitää vielä tarkistaa (oletukset ja epävarmat kohdat, jotka voisivat muuttaa vastausta, ja millä tiedolla tai kokeella ne ratkeavat). Käytä vain chapters-tekstien tietoja ja säilytä niiden viitenumerot [n].";
    pub(super) const ESSAY_SUMMARY_EN: &'static str = "Write the summary that opens the report, for a reader who reads nothing else. Use the subheadings ### The short answer (a direct answer to the goal in 1–3 paragraphs), ### Key conclusions (5–10 concrete points with citations), ### Recommendations and ### What still needs checking (assumptions and uncertain points that could change the answer, and what information or experiment would settle them). Use only the information in the chapters texts and keep their citation numbers [n].";
    /// The final parts of the report without a list of sources: open themes, rejected claims, working method and list of claims.
    pub(super) fn essay_tail(&self, id: &str, t: &Terms, graph: &Graph, body: &str, urls: &[&str]) -> Result<String> {
        let l = t.lang;
        let all = self.thoughts(id)?;
        let run = self.get(id)?;
        let safe = |s: &str| s.replace('<', "&lt;").replace("![", "[");
        // The reference numbers in order of appearance. The claims on which the cited ones are based are also included.
        let mut order: Vec<usize> = vec![];
        let mut out = cites(&unlink(body), |n| {
            let k = untag(urls.get(n.checked_sub(1)?)?)?;
            Some(order.iter().position(|v| *v == k).unwrap_or_else(|| {
                order.push(k);
                order.len() - 1
            }) + 1)
        });
        let mut at = 0;
        while let Some(k) = order.get(at).copied() {
            for n in &all[k].from {
                if !order.contains(n) {
                    order.push(*n)
                }
            }
            at += 1;
        }
        if !run.questions.is_empty() {
            out.push_str(t.lang.pick("\n## Avoimeksi jäi\n\nNäissä teemoissa mikään väite ei kestänyt tarkistusta varmana:\n\n", "\n## What remained open\n\nNo claim on these themes survived checking as certain:\n\n"));
            for c in run.questions.iter().filter_map(|k| graph.criteria.get(k)) {
                out.push_str(&format!("- {}\n", safe(&c.question)));
            }
        }
        // The results of the experiments are included as claims, but the model did not reason them.
        let made = |h: &&Thought| h.basis != Basis::Koe;
        let count = |s: Stand| all.iter().filter(made).filter(|h| h.stand == s).count();
        let (unsure, dead, waiting) = (count(Stand::Epavarma), count(Stand::Kumottu), count(Stand::Kesken));
        let held = all.iter().filter(made).filter(|h| h.firm()).count();
        let trials = all.iter().filter(|h| h.basis == Basis::Koe).count();
        let guesses = count(Stand::Kesti) - held;
        if dead > 0 {
            let who = if t.lab { t.lang.pick("Tarkistaja tai Hexellin oma koe", "The checker or Hexell's own experiment") } else { t.lang.pick("Tarkistaja", "The checker") };
            out.push_str(&say!(t.lang, "\n## Hylätyt väitteet\n\n{who} kumosi nämä mallin väitteet, eikä raportti nojaa niihin:\n\n", "\n## Rejected claims\n\n{who} refuted these claims of the model, and the report does not rest on them:\n\n"));
            for h in all.iter().filter(|h| h.stand == Stand::Kumottu).take(SHOWN) {
                out.push_str(&say!(t.lang, "- {} *Miksi hylättiin:* {}\n", "- {} *Why it was rejected:* {}\n", safe(&h.claim), safe(&h.why)));
            }
            if dead > SHOWN {
                out.push_str(&say!(t.lang, "\nLoput {} ovat muistiinpanoissa.\n", "\nThe remaining {} are in the notes.\n", dead - SHOWN));
            }
        }
        let same = t.roles["director"] == t.roles["reviewer"];
        let attached = !self.db.kept(id, run.goal_rev, "attached")?.is_empty();
        out.push_str(&say!(
            t.lang, "\n## Miten tutkimus tehtiin\n\nTämä raportti on tehty ilman lähteitä: verkkohakua, tietokantoja tai verkkosivuja ei käytetty.{} Malli {} kirjoitti {} {} kierroksella omasta tiedostaan ja päättelystään, ja erillinen tarkistaja yritti kumota ne. {held} kesti, {unsure} jäi epävarmaksi ja {dead} kumottiin.{}{} {} Kestänyt väite tarkoittaa, ettei tarkistaja löytänyt virhettä. Se ei todista väitettä oikeaksi, ja mallin tieto voi olla vanhentunutta tai väärin muistettua.{}\n\n## {}\n\n", 
            "\n## How the study was done\n\nThis report was made without sources: no web search, databases or websites were used.{} The model {} wrote {} in {} from its own knowledge and reasoning, and a separate checker tried to refute them. {held} survived, {unsure} remained uncertain and {dead} were refuted.{}{} {} A surviving claim means that the checker did not find an error. It does not prove the claim right, and the model's knowledge may be outdated or misremembered.{}\n\n## {}\n\n",
            if attached { t.lang.pick(" Mallilla oli käytössään liittämäsi kohta.", " The model had the passage you attached.") } else { "" },
            safe(&t.roles["director"]),
            count_label(all.len() - trials, t.lang.pick("väitteen", "claim"), t.lang.pick("väitettä", "claims")),
            self.db.kept(id, run.goal_rev, "turn")?.len().max(1),
            match guesses {
                0 => String::new(),
                1 => t.lang.pick(" Lisäksi yksi väite on oletus, jota tarkistaja ei kumonnut mutta jota ei ole osoitettu.", " In addition, one claim is an assumption that the checker did not refute but that has not been shown.").into(),
                n => say!(t.lang, " Lisäksi {n} väitettä on oletuksia, joita tarkistaja ei kumonnut mutta joita ei ole osoitettu.", " In addition, {n} claims are assumptions that the checker did not refute but that have not been shown."),
            },
            if waiting > 0 { say!(t.lang, " {} jäi tarkistamatta, eikä niitä käytetty.", " {} left unchecked and not used.", count_label(waiting, t.lang.pick("väite", "claim was"), t.lang.pick("väitettä", "claims were"))) } else { String::new() },
            if same { t.lang.pick("Tarkistaja on sama malli eri pyynnössä, joten sama virhe voi jäädä molemmilta huomaamatta.", "The checker is the same model in a separate request, so both may miss the same error.").to_string() } else { say!(t.lang, "Tarkistaja on eri malli ({}).", "The checker is a different model ({}).", safe(&t.roles["reviewer"])) },
            match trials {
                0 => String::new(),
                1 => t.lang.pick(" Väitteenä on mukana myös yhden kokeen tulos.", " The result of one experiment is also included as a claim.").into(),
                n => say!(t.lang, " Väitteinä ovat mukana myös {n} kokeen tulokset.", " The results of {n} experiments are also included as claims."),
            } + &self.uncounted(id)? + &self.untried(id)?,
            hexel_reports::claims(l),
        ));
        for (i, k) in order.iter().enumerate() {
            let h = &all[*k];
            let from: Vec<_> = h.from.iter().filter_map(|n| order.iter().position(|v| v == n)).map(|n| format!("[{}]", n + 1)).collect();
            out.push_str(&format!(
                "{}. {} **{}, {}.** {}{}\n",
                i + 1,
                safe(&h.claim),
                capital(h.basis.label(l)),
                h.label(l),
                safe(&h.grounds),
                if from.is_empty() { String::new() } else { format!(" {} {}.", leans(from.len(), l), from.join(" ")) }
            ));
        }
        Ok(out)
    }
    /// The claims for the readable notes file.
    pub(super) fn thought_book(&self, id: &str, graph: Option<&Graph>) -> Result<String> {
        let l = self.lang(id);
        let all = self.thought_list(id)?;
        let safe = |v: &Value| v.as_str().unwrap_or("").replace('<', "&lt;");
        let mut out = String::from(l.pick("\nTutkimus tehtiin ilman lähteitä. Nämä ovat mallin omia väitteitä ja tarkistajan arviot niistä.\n", "\nThe study was made without sources. These are the model's own claims and the checker's assessments of them.\n"));
        for c in graph.into_iter().flat_map(|g| g.order.iter().filter_map(|k| g.criteria.get(k))) {
            let mine: Vec<_> = all.iter().filter(|h| h["theme"] == c.id).collect();
            out.push_str(&format!("\n## {} ({})\n\n", c.question.replace('<', "&lt;"), mine.len()));
            for h in mine {
                out.push_str(&say!(l, "- {}. {} *({}, {})*\n  - Perustelu: {}\n", "- {}. {} *({}, {})*\n  - Grounds: {}\n", h["n"], safe(&h["claim"]), safe(&h["kind"]), safe(&h["label"]), safe(&h["grounds"])));
                let from: Vec<_> = h["from"].as_array().into_iter().flatten().map(Value::to_string).collect();
                for (name, text) in [(leans(from.len(), l), from.join(", ")), (l.pick("Tarkistajan arvio", "The checker's assessment"), safe(&h["why"])), (l.pick("Väärä, jos", "Wrong if"), safe(&h["breaks"]))] {
                    if !text.is_empty() {
                        out.push_str(&format!("  - {name}: {text}\n"));
                    }
                }
            }
        }
        Ok(out)
    }
}
fn leans(n: usize, l: Lang) -> &'static str {
    if n == 1 { l.pick("Nojaa väitteeseen", "Rests on claim") } else { l.pick("Nojaa väitteisiin", "Rests on claims") }
}
fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    /// A model without a network: a search or the reading of a page fails the test.
    #[derive(Clone, Default)]
    pub(in crate::deep) struct Mind {
        prompts: Arc<Mutex<Vec<Value>>>,
        /// How many times the planner thinks up more tasks.
        ideas: usize,
        /// The checker refutes everything.
        harsh: bool,
        /// The checker's connection breaks the first time.
        torn: bool,
        /// The claims of the first theme are mere assumptions.
        guess: bool,
    }
    impl Mind {
        /// The planner always thinks up more tasks.
        pub(in crate::deep) fn eager() -> Self {
            Self { ideas: 99, ..Default::default() }
        }
        fn step(&self, step: &str) -> Vec<Value> {
            self.prompts.lock().unwrap().iter().filter(|p| p["step"] == step).cloned().collect()
        }
    }
    impl Services for Mind {
        fn ready(&self) -> bool {
            false
        }
        fn ready_for(&self, search: bool) -> bool {
            !search
        }
        fn model(&mut self, _: &str, _: &str, _: &Value, _: &AtomicBool) -> Result<(String, i64)> {
            unreachable!()
        }
        fn search(&mut self, q: &str) -> hexel_policy::Result<(u16, Value)> {
            panic!("haku {q}")
        }
        fn read(&mut self, url: WebUrl) -> hexel_policy::Result<(WebUrl, String, Vec<u8>)> {
            panic!("luku {url}")
        }
        fn can_compute(&self) -> bool {
            true
        }
        fn compute(&mut self, _: &str, cases: &[Value], _: &AtomicBool) -> std::result::Result<Vec<Value>, String> {
            Ok(cases.iter().map(|v| json!({"value":{"tulos":v["x"].as_f64().unwrap() * 2.0}})).collect())
        }
        fn call(&mut self, a: &Call<'_>, _: &AtomicBool) -> Result<(String, Usage)> {
            super::super::tests::json_rule(a)?;
            let step = a.prompt["step"].as_str().unwrap();
            let nth = {
                let mut all = self.prompts.lock().unwrap();
                all.push(a.prompt.clone());
                all.iter().filter(|p| p["step"] == step).count()
            };
            let out = match step {
                "frame" => {
                    let old = !a.prompt["earlier_claims"].as_array().unwrap().is_empty();
                    json!({"themes":(1..=4).map(|i| json!({"question":format!("Osa {i}"),"why":"syy","reuse":if old && i == 2 { json!([1, 0, 999]) } else { json!([]) }})).collect::<Vec<_>>()}).to_string()
                }
                "reason" => {
                    // The number comes from the task because the order of parallel requests varies.
                    let ask = a.prompt["ask"].as_str().unwrap();
                    let at: usize = ask.rsplit(' ').next().unwrap().parse().unwrap();
                    let nth = if ask.starts_with("Osa") { at } else { at * 10 + usize::from(ask.starts_with("Kokeile")) };
                    let first = a.prompt["claims"][0]["n"].clone();
                    let kind = if self.guess && a.prompt["question"] == "Osa 1" { "oletus" } else { "tieto" };
                    let one = |name: &str, kind: &str, from: Value| json!({"claim":format!("{name} {nth} [4]"),"kind":kind,"grounds":format!("Peruste {nth}, ks. https://keksitty.example/{nth} tarkemmin."),"from":from,"breaks":"Mittaus näyttäisi muuta."});
                    json!({"claims":[one("Varma", kind, json!([999])), one("Arvaus", "oletus", json!([])), one("Virhe", "paattely", json!([])), one("Jatko", if kind == "tieto" { "paattely" } else { kind }, json!([first])), one("Unohtunut", "tieto", json!([])), {"claim":"Toisto","kind":"oletus","grounds":"sama"}]}).to_string()
                }
                "refute" => {
                    if self.torn && nth <= 4 {
                        return Err("transport".into());
                    }
                    let v: Vec<_> = a.prompt["claims"].as_array().unwrap().iter().filter(|c| !c["claim"].as_str().unwrap().starts_with("Unohtunut")).map(|c| {
                        let name = c["claim"].as_str().unwrap();
                        json!({"k":c["k"],"verdict":if self.harsh || name.starts_with("Virhe") { "kumottu" } else { "kesti" },"kind":"tieto","why":format!("Kokeilin kohtaa {name}.")})
                    }).collect();
                    json!({"verdicts":v}).to_string()
                }
                "steer" => {
                    let more = if nth <= self.ideas { json!([{"theme":"t03","ask":format!("Yhdistä {nth}")}, {"theme":"t99","ask":format!("Kokeile {nth}")}]) } else { json!([]) };
                    json!({"tasks":more}).to_string()
                }
                "sums" => json!({"calculations":[
                    {"question":"Kuinka herkkä tulos on?","inputs":[],"assumptions":[{"name":"x","label":"alkuarvo","value":4,"low":2,"high":6,"why":"arvio"}],"outputs":[{"name":"tulos","label":"Kaksinkertainen"}],"method":"Kerrotaan kahdella.","code":"def calculate(v): return {}"},
                    {"question":"Väitteestä","inputs":[{"name":"x","label":"väitteen luku","value":a.prompt["untrusted_notes"][0]["claim"].as_str().unwrap().rsplit(' ').next().unwrap().parse::<f64>().unwrap(),"note":a.prompt["untrusted_notes"][0]["n"]}],"outputs":[{"name":"tulos","label":"Tulos"}],"method":"Kerrotaan kahdella.","code":"def calculate(v): return {}"}]}).to_string(),
                "recount" => json!({"sound":true,"why":"Oikein.","code":"toinen"}).to_string(),
                "outline" => {
                    let n = a.prompt["notes"].as_array().unwrap().len();
                    json!({"title":"Oma päättely","chapters":[{"title":"Perusta","notes":(0..n).step_by(2).collect::<Vec<_>>()},{"title":"Seuraukset","notes":(1..n).step_by(2).collect::<Vec<_>>()}]}).to_string()
                }
                "chapter" => {
                    // The last claim is cited only at the end, and the model makes up a link.
                    let c = a.prompt["claims"].as_array().unwrap();
                    format!("Teksti nojaa väitteeseen [{}] ja [Nature](https://nature.example/x). {} [999]", c[c.len() - 1]["n"], "sana ".repeat(1_200))
                }
                "summary" => "### Vastaus lyhyesti\nVastaus [1].".into(),
                other => panic!("{other}"),
            };
            Ok((out, Usage { input: 1_000, output: 500, cached: 0 }))
        }
    }
    pub(in crate::deep) fn own(depth: Depth, limit: Option<i64>) -> Terms {
        Terms { unsourced: true, sources: Some(BTreeSet::new()), ..super::super::tests::terms(depth, limit) }
    }
    fn start(m: &Mind, t: &Terms) -> Result<(tempfile::TempDir, Controller)> {
        let dir = tempfile::tempdir()?;
        let mut c = Controller::open(&dir.path().join("db"))?;
        c.research_create("web-x", "Pitkä aihe", t, m)?;
        Ok((dir, c))
    }
    fn report(c: &Controller) -> Result<hexel_reports::Report> {
        c.report_at("web-x", c.latest_seq("web-x")?)
    }

    #[test]
    fn answer_is_built_from_the_models_own_claims() -> Result<()> {
        let m = Mind { ideas: 99, ..Default::default() };
        let (_d, mut c) = start(&m, &own(Depth::Perusteellinen, None))?;
        let run = c.investigate("web-x", 1, &mut m.clone(), || 1)?;
        assert_eq!(run.phase, Phase::Completed, "{}", run.reason);
        assert_eq!(run.reason, "Raportti valmis · 41 väitettä, 16 kesti tarkistuksen");
        // Three rounds: four parts and twice two follow-up tasks. An unknown theme is directed to the first one.
        assert_eq!((m.step("frame").len(), m.step("reason").len(), m.step("steer").len()), (1, 8, 2));
        let all = c.thoughts("web-x")?;
        assert!(all.iter().filter(|h| h.claim == "Toisto").count() == 1 && all.iter().all(|h| !h.grounds.contains("keksitty") && !h.claim.contains('[')));
        // The checker cannot raise an assumption to knowledge, and an assessment left without a justification is not a check.
        for h in &all {
            let name = h.claim.split(' ').next().unwrap();
            let want = match name {
                "Virhe" => (Basis::Paattely, Stand::Kumottu),
                "Arvaus" | "Toisto" => (Basis::Oletus, Stand::Kesti),
                "Unohtunut" => (Basis::Tieto, Stand::Epavarma),
                "Jatko" => (Basis::Paattely, Stand::Kesti),
                _ => (Basis::Tieto, Stand::Kesti),
            };
            assert_eq!((h.basis, h.stand), want, "{}", h.claim);
        }
        // A later round may be based only on claims that were not refuted, and it knows the refuted ones.
        let later = m.step("reason").pop().unwrap();
        assert!(!later["claims"].to_string().contains("Virhe") && later["refuted"].to_string().contains("Virhe"));
        assert!(m.step("chapter").iter().all(|p| !p["claims"].to_string().contains("Virhe") && p["evidence"].is_null()));
        let r = report(&c)?;
        let md = r.markdown();
        assert!(r.unsourced && r.sections.values().all(|s| s.sources.is_empty() && !s.open));
        assert!(md.contains("**Tämä raportti on tehty ilman lähteitä.") && md.contains("# Teemojen päätelmät"));
        for never in ["https://", "hexel:p", "Lähdeluettelo", "lähteistä kerätystä", "[999]", "luettu lähde"] {
            assert!(!md.contains(never), "{never}");
        }
        assert!(md.contains("[Nature]") == false && md.contains("ja Nature."));
        assert!(md.contains("## Hylätyt väitteet") && md.contains("- Virhe 1 *Miksi hylättiin:* Kokeilin kohtaa Virhe 1."));
        assert!(md.contains("Tarkistaja on sama malli eri pyynnössä") && md.contains("kirjoitti 41 väitettä 3 kierroksella") && md.contains("16 kesti, 8 jäi epävarmaksi ja 8 kumottiin. Lisäksi 9 väitettä on oletuksia"));
        // A cited claim also brings into the list the claim on which it is based.
        let list = md.split("## Päättelyn väitteet").nth(1).unwrap();
        assert!(list.contains("\n1. Varma 1 **Yleistietoa mallin muistista, kesti tarkistuksen.** Peruste 1, ks. tarkemmin."), "{list}");
        let lib = c.library("web-x")?;
        assert!(lib["unsourced"] == true && lib["thoughts"].as_array().unwrap().len() == 41 && lib["pages"] == json!([]) && lib["notes"] == json!([]));
        let book = c.notebook("web-x")?.unwrap();
        assert!(book.contains("ilman lähteitä") && book.contains("Tarkistajan arvio: Kokeilin kohtaa Virhe 1.") && !book.contains("Luetut lähteet"));
        Ok(())
    }
    #[test]
    fn conclusion_is_never_stronger_than_its_base() -> Result<()> {
        let m = Mind { guess: true, ideas: 1, ..Default::default() };
        let (_d, mut c) = start(&m, &own(Depth::Tiivis, None))?;
        let run = c.investigate("web-x", 1, &mut m.clone(), || 1)?;
        // A mere assumption does not answer a theme even if it was not refuted: the theme stays open and the state tells it.
        assert!(run.phase == Phase::Partial && run.questions.contains("t01") && run.questions.len() == 1, "{}", run.reason);
        let all = c.thoughts("web-x")?;
        let (at, next) = all.iter().enumerate().find(|(_, h)| h.round == 1 && h.claim.starts_with("Jatko")).unwrap();
        assert!(next.from == [0] && all[0].basis == Basis::Oletus && at > 20);
        assert!(next.stand == Stand::Epavarma && next.why.ends_with("Väite nojaa oletukseen tai epävarmaan väitteeseen."));
        assert!(report(&c)?.markdown().contains("mikään väite ei kestänyt tarkistusta varmana:\n\n- Osa 1\n"));
        Ok(())
    }
    #[test]
    fn broken_connection_continues_without_repeating_paid_work() -> Result<()> {
        let m = Mind { torn: true, ..Default::default() };
        let (_d, mut c) = start(&m, &own(Depth::Tiivis, None))?;
        assert!(c.investigate("web-x", 1, &mut m.clone(), || 1).is_err());
        assert_eq!((m.step("reason").len(), m.step("refute").len()), (4, 4));
        assert!(c.investigate("web-x", 1, &mut m.clone(), || 1)?.terminal());
        assert_eq!((m.step("frame").len(), m.step("reason").len(), m.step("refute").len()), (1, 4, 8));
        Ok(())
    }
    #[test]
    fn open_study_thinks_until_nothing_new_and_failed_claims_give_no_report() -> Result<()> {
        // In an open one there is no cap on rounds: the work ends when the planner no longer thinks up tasks.
        let m = Mind { ideas: 14, ..Default::default() };
        let (_d, mut c) = start(&m, &own(Depth::Avoin, None))?;
        assert!(c.investigate("web-x", 1, &mut m.clone(), || 1)?.phase == Phase::Completed);
        assert_eq!(m.step("steer").len(), 15);
        // If nothing holds, the work ends and no report is written.
        let m = Mind { ideas: 99, harsh: true, ..Default::default() };
        let (_d, mut c) = start(&m, &own(Depth::Avoin, None))?;
        let e = c.investigate("web-x", 1, &mut m.clone(), || 1);
        // The forgotten claims remain uncertain, so a report arises from them but all the themes stay open.
        assert!(e.is_ok_and(|r| r.phase == Phase::Partial && r.questions.len() == 4));
        assert_eq!((m.step("steer").len(), m.step("outline").len()), (1, 1));
        Ok(())
    }
    #[test]
    fn finishing_early_uses_only_checked_claims() -> Result<()> {
        // The checker did not have time to assess anything: no report is written from unchecked claims.
        let m = Mind { torn: true, ..Default::default() };
        let (_d, mut c) = start(&m, &own(Depth::Tiivis, None))?;
        assert!(c.investigate("web-x", 1, &mut m.clone(), || 1).is_err());
        let run = c.apply("web-x", "f", Event::Finish { within_s: 900 }, 10)?;
        let _ = c.synthesize("web-x", run.epoch, &mut m.clone(), 11);
        assert!(m.step("outline").is_empty() && m.step("chapter").is_empty());
        // Work left unfinished but checked is written as a report.
        let m = Mind { ideas: 99, ..Default::default() };
        let (_d, mut c) = start(&m, &own(Depth::Avoin, None))?;
        let t = own(Depth::Avoin, None);
        c.attach("web-x", 1, "Muistio, kohta 1".into(), "Liitteen teksti".into(), &t)?;
        c.frame("web-x", 1, &t, &m.clone(), &|| 1)?;
        c.build("web-x", 1, &Terms { depth: Some(Depth::Tiivis), ..t }, &m.clone(), &|| 1)?;
        let run = c.apply("web-x", "f", Event::Finish { within_s: 900 }, 10)?;
        assert!(c.synthesize("web-x", run.epoch, &mut m.clone(), 11)?.terminal());
        let md = report(&c)?.markdown();
        assert!(md.contains("## Päättelyn väitteet") && md.contains("Mallilla oli käytössään liittämäsi kohta."));
        assert!(m.step("reason").iter().chain(&m.step("refute")).all(|p| p["untrusted_attachments"].to_string().contains("Liitteen teksti")));
        Ok(())
    }
    #[test]
    fn spending_limit_is_kept_and_the_report_is_written() -> Result<()> {
        let mut made = 0;
        for limit in [20_000, 60_000, 120_000, 300_000, 1_000_000, 3_000_000] {
            let m = Mind { ideas: 99, ..Default::default() };
            let (_d, mut c) = start(&m, &Terms { compute: true, ..own(Depth::Perusteellinen, Some(limit)) })?;
            let ended = c.investigate("web-x", 1, &mut m.clone(), || 1);
            let (_, spent, open, _) = c.costs("web-x")?;
            assert!(spent + open <= limit);
            // A larger limit never takes away a report that a smaller one gave.
            assert!(ended.as_ref().is_ok_and(Run::terminal) || made == 0, "{limit} {:?}", ended.err());
            made += usize::from(ended.is_ok_and(|r| r.terminal()));
        }
        assert!(made >= 2, "{made}");
        Ok(())
    }
    #[test]
    fn calculations_may_start_from_claims_and_guesses() -> Result<()> {
        let m = Mind::default();
        let (_d, mut c) = start(&m, &Terms { compute: true, ..own(Depth::Tiivis, None) })?;
        assert!(c.investigate("web-x", 1, &mut m.clone(), || 1)?.terminal());
        let md = report(&c)?.markdown();
        assert!(md.contains("Lähtöluvut ovat mallin omia väitteitä ja oletuksia") && md.contains("*Tulos: Kaksinkertainen: 8.*") && md.contains("**Laskelma 2. Väitteestä**"), "{md}");
        // Assumptions are not valid as a note for the input numbers of a calculation.
        assert!(!m.step("sums")[0]["untrusted_notes"].to_string().contains("Arvaus"));
        let sums = c.library("web-x")?["sums"].clone();
        assert!(sums[1]["given"][0]["claim"] == 1 && sums[1]["given"][0]["url"].is_null());
        assert!(c.notebook("web-x")?.unwrap().contains("· väite 1\n"));
        Ok(())
    }
    #[test]
    fn new_direction_keeps_claims_that_held() -> Result<()> {
        let m = Mind::default();
        let (_d, mut c) = start(&m, &own(Depth::Tiivis, None))?;
        let t = own(Depth::Tiivis, None);
        let s = m.clone();
        c.frame("web-x", 1, &t, &s, &|| 1)?;
        c.build("web-x", 1, &t, &s, &|| 1)?;
        let run = c.apply("web-x", "steer", Event::Steer { text: "Uusi rajaus".into(), retain: BTreeSet::new() }, 5)?;
        assert!(c.investigate("web-x", run.epoch, &mut m.clone(), || 6)?.terminal());
        let all = c.thoughts("web-x")?;
        assert!(all[0].claim == "Varma 1" && all[0].theme == "t02" && all[0].stand == Stand::Kesti);
        // The earlier claims do not replace the first round.
        assert_eq!(m.step("reason").len(), 8);
        Ok(())
    }
    #[test]
    fn sources_are_never_dropped_by_accident() {
        assert!(own(Depth::Tiivis, None).validate().is_ok());
        let link = || vec!["https://a.example/1".to_string()];
        for bad in [
            Terms { unsourced: false, ..own(Depth::Tiivis, None) },
            Terms { links: link(), ..own(Depth::Tiivis, None) },
            Terms { sources: Some([Feed::Papers].into()), ..own(Depth::Tiivis, None) },
            Terms { sources: None, ..own(Depth::Tiivis, None) },
            Terms { work: Work::Analyysi, ..own(Depth::Tiivis, None) },
            Terms { depth: None, ..own(Depth::Tiivis, None) },
        ] {
            assert!(bad.validate().is_err());
        }
    }

    #[test]
    fn invented_addresses_are_removed() {
        assert_eq!(unlink("Ks. [Nature](https://nature.example/a_(1)) ja <https://b.example/x>, loppu."), "Ks. Nature) ja , loppu.");
        assert_eq!(unlink("Avaa WWW.keksitty.example/x tai doi:10.1000/1 | solu\nrivi 2"), "Avaa  tai  | solu\nrivi 2");
        assert_eq!(unlink("![kuva](http://a.example/k.png)"), "kuva");
        assert_eq!(unlink("Ei osoitteita: http ja [1]"), "Ei osoitteita: http ja [1]");
    }
    #[test]
    fn claims_need_grounds_and_unknown_kind_is_a_guess() {
        let reply = json!({"claims":[
            {"claim":"Vesi kiehuu 100 asteessa [3].","kind":"tieto","grounds":"Määritelmä normaalipaineessa.","from":[0, 7]},
            {"claim":"vesi kiehuu 100 asteessa.","kind":"tieto","grounds":"Toisto"},
            {"claim":"Ilman perustelua","kind":"tieto"},
            {"claim":"Outo laji","kind":"fakta","grounds":"x"},
        ]});
        let got = claimed(&reply, "t01", 0, &[0], &mut BTreeSet::new());
        assert_eq!(got.iter().map(|h| (h.claim.as_str(), h.basis, h.from.len())).collect::<Vec<_>>(), [("Vesi kiehuu 100 asteessa.", Basis::Tieto, 1), ("Outo laji", Basis::Oletus, 0)]);
    }
}
