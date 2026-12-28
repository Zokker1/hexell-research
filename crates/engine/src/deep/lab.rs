//! The laboratory. The model plans an experiment, writes a program for it and corrects it until it works.
//! Hexell runs the program in isolation many times, and another model assesses the result against the experiment's own conditions,
//! recorded in advance. The result takes the study forward: the next experiment may continue from the previous one.
//!
//! The plan of the experiment, the program, the results and the assessment stay in the working memory, not the model's own reasoning.
use super::methods::{guide, methods};
use super::reasoning::plain;
use super::*;

pub(super) const EXPERIMENTER: &str = concat!("Olet kokenut kokeellinen tutkija ja ohjelmoija. Suunnittelet pieniä, ratkaisevia tietokonekokeita ja kirjoitat niihin toimivan ohjelman. Päätät etukäteen, mikä tulos kumoaisi oletuksesi, ja vertaat aina yksinkertaiseen vaihtoehtoon. Et keksi tuloksia: vain ajettu ohjelma tuottaa ne. Kirjoita selitykset suomeksi. Vastaa yhtenä JSON-objektina.", plain!(fi));
pub(super) const EXPERIMENTER_EN: &str = concat!("You are an experienced experimental researcher and programmer. You design small, decisive computer experiments and write a working program for them. You decide in advance which result would refute your hypothesis, and you always compare with a simple alternative. You do not invent results: only a program that has been run produces them. Write the explanations in English. Answer with one JSON object.", plain!(en));
const CODER: &str = "Olet kokenut kokeellinen tutkija ja ohjelmoija. Kirjoitat pieniä, ratkaisevia tietokonekokeita, joiden ohjelma toimii heti. Vertaat aina reilusti yksinkertaiseen vaihtoehtoon. Et keksi tuloksia: vain ajettu ohjelma tuottaa ne. Kommentoi ohjelmaa lyhyesti suomeksi.";
const CODER_EN: &str = "You are an experienced experimental researcher and programmer. You write small, decisive computer experiments whose program works at once. You always compare fairly with a simple alternative. You do not invent results: only a program that has been run produces them. Comment the program briefly in English.";
pub(super) const REFEREE: &str = concat!("Olet riippumaton ja ankara vertaisarvioija, joka tarkastaa toisen tutkijan tietokonekokeen. Etsit virheen, joka tekisi tuloksesta näennäisen: väärin ohjelmoitu mittari, epäreilu vertailu, tiedon vuotaminen testiin, liian vähän toistoja, sattuma tai liian laaja päätelmä. Arvioit tuloksen vain etukäteen kirjattuja ehtoja vasten. Vastaa suomeksi yhtenä JSON-objektina.", plain!(fi));
pub(super) const REFEREE_EN: &str = concat!("You are an independent and strict peer reviewer who examines another researcher's computer experiment. You look for the error that would make the result an illusion: a wrongly programmed measure, an unfair comparison, information leaking into the test, too few repeats, chance or too broad a conclusion. You judge the result only against the conditions written down in advance. Answer in English with one JSON object.", plain!(en));
/// The addition to the instruction for the writer.
pub(super) const LAB_TASK: &str = " experiments-kohdat ovat Hexellin itse ajamia tietokonekokeita. Käytä niitä, kun ne auttavat lukijaa: mainitse kokeen numero (esim. koe 1), mitä kokeiltiin, mihin verrattiin, tulos ja sen vaihtelu ja mitä koe ei osoita. Käytä vain results-kohdan lukuja. Jos arvio on epäselvä, älä esitä koetta tukena. Älä kutsu koetta lähteeksi tai todistukseksi.";
pub(super) const LAB_TASK_EN: &str = " The experiments are computer experiments that Hexell ran itself. Use them when they help the reader: mention the number of the experiment (e.g. experiment 1), what was tried, what it was compared with, the result and its variation, and what the experiment does not show. Use only the figures in results. If the assessment is unclear, do not present the experiment as support. Do not call an experiment a source or a proof.";
/// The maximum length of one program in characters.
const LONGEST: usize = 30_000;
/// How many experiments are run at the same time. Each uses several cores and its own memory.
const AT_ONCE: usize = 2;

#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Measure {
    name: String,
    label: String,
    #[serde(default)]
    unit: String,
}
#[derive(Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
enum State {
    /// The program is missing or it must be corrected.
    Ohjelma,
    Ajo,
    Tarkastus,
    Valmis,
    Hylatty,
}
#[derive(Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Outcome {
    Tukee,
    Kumoaa,
    Epaselva,
}
impl Outcome {
    fn label(self, l: Lang) -> &'static str {
        match self {
            Self::Tukee => l.pick("tulos tukee oletusta", "the result supports the hypothesis"),
            Self::Kumoaa => l.pick("tulos puhuu oletusta vastaan", "the result counts against the hypothesis"),
            Self::Epaselva => l.pick("tulos jäi epäselväksi", "the result was inconclusive"),
        }
    }
}
/// One attempt: the identifier of the program and how the attempt ended.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Attempt {
    mark: String,
    outcome: String,
}
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub(super) struct Trial {
    theme: String,
    /// On which round the experiment was planned. In invention mode the same as the position of the proposal's version.
    round: usize,
    /// The main experiment compares the whole proposal with the simplest alternative. Only in invention mode.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    main: bool,
    question: String,
    hypothesis: String,
    /// The conditions recorded in advance. They are not changed after the result has been seen.
    supports: String,
    refutes: String,
    method: String,
    plan: String,
    /// The measures, the first is the main result of the experiment.
    outputs: Vec<Measure>,
    /// The measure with which the main result is compared.
    baseline: Option<String>,
    /// Is a larger or a smaller main result better.
    better: String,
    /// The claims or notes that the experiment concerns.
    tests: Vec<usize>,
    /// An earlier experiment from whose program this one continues.
    base: Option<usize>,
    state: State,
    #[serde(default)]
    code: String,
    #[serde(default)]
    problem: Option<String>,
    #[serde(default)]
    log: Vec<Attempt>,
    /// Has the author already been told that the attempts repeat the same thing.
    #[serde(default)]
    nudged: bool,
    /// How many times the checker has returned the experiment.
    #[serde(default)]
    returned: usize,
    /// The results of the accepted program by repeat.
    #[serde(default)]
    runs: Vec<BTreeMap<String, f64>>,
    /// Did the same seed give the same result. `None` if there was not enough time to try it.
    #[serde(default)]
    steady: Option<bool>,
    #[serde(default)]
    print: String,
    #[serde(default)]
    seconds: f64,
    #[serde(default)]
    verdict: Option<Outcome>,
    #[serde(default)]
    finding: String,
    #[serde(default)]
    why: String,
    #[serde(default)]
    limits: String,
    /// The assumption built into the material or the setup on which the result depends most.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    depends: String,
    /// What the result means for each claim.
    #[serde(default)]
    effects: Vec<(usize, Outcome)>,
    #[serde(default)]
    tools: Vec<String>,
    /// The size at which the accepted run was made when the program supports a size: 1 is the full experiment. Hexell chooses it with a trial run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    scale: Option<f64>,
}
/// The results of a measure: the mean and the range.
struct Stat {
    mean: f64,
    low: f64,
    high: f64,
}
/// A finished experiment for the report.
pub(super) struct Shown {
    n: usize,
    trial: Trial,
    on: BTreeSet<(String, u64, String)>,
    /// The version of the proposal that the experiment concerns. Empty in other working modes.
    about: String,
}
/// What the experiments tell about one version of the proposal.
#[derive(Default)]
pub(super) struct Proof {
    /// The number and assessment of the main experiment.
    pub main: Option<(usize, Outcome)>,
    /// The assumption on which the result of the main experiment depends.
    pub depends: String,
    /// The finished experiments for the writer and the assessor.
    pub shown: Vec<Value>,
    pub done: usize,
    pub open: usize,
    pub dropped: usize,
}
/// The reason for the rejection is given to the author in full: a deficiency cut short would be left uncorrected.
const WHY: usize = 2_000;
/// Experiments per round, the number of rounds with sources and the attempts of one experiment.
/// In an open study the rounds have no upper limit. The limit of one experiment prevents getting stuck in it.
fn scale(t: &Terms) -> (usize, Option<usize>, usize) {
    match t.depth {
        Some(Depth::Tiivis) => (1, Some(1), 6),
        Some(Depth::Laaja) => (3, Some(2), 10),
        Some(Depth::Avoin) => (3, None, 20),
        _ => (2, Some(1), 8),
    }
}
/// The number of repeats and the maximum time of one repeat in seconds.
fn effort(t: &Terms) -> (u64, u64) {
    match t.depth {
        Some(Depth::Tiivis) => (3, 45),
        Some(Depth::Laaja | Depth::Avoin) => (7, 120),
        _ => (5, 60),
    }
}
/// The model's suggestion. `None` if it lacks something without which the result cannot be assessed fairly.
fn proposed(v: &Value, live: &[usize], done: &[Trial], themes: &[String], round: usize) -> Option<Trial> {
    let mut outputs: Vec<Measure> = vec![];
    for o in v["outputs"].as_array().into_iter().flatten().take(8) {
        let name = o["name"].as_str().unwrap_or("").trim().to_string();
        let good = name.starts_with(|c: char| c.is_ascii_alphabetic()) && name.len() <= 40 && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        if good && !outputs.iter().any(|m| m.name == name) {
            outputs.push(Measure { label: plain(&o["label"], 120).unwrap_or_else(|| name.clone()), unit: plain(&o["unit"], 24).unwrap_or_default(), name });
        }
    }
    let main = v["main"].as_str().unwrap_or("").trim();
    let at = outputs.iter().position(|m| m.name == main).unwrap_or(0);
    if outputs.is_empty() {
        return None;
    }
    outputs[..=at].rotate_right(1);
    let baseline = v["baseline"].as_str().map(str::trim).filter(|b| outputs[1..].iter().any(|m| m.name == *b)).map(str::to_string);
    let theme = v["theme"].as_str().unwrap_or("").to_string();
    Some(Trial {
        theme: if themes.contains(&theme) { theme } else { themes.first()?.clone() },
        round,
        main: false,
        question: plain(&v["question"], 300)?,
        hypothesis: plain(&v["hypothesis"], 500)?,
        supports: plain(&v["supports"], 400)?,
        refutes: plain(&v["refutes"], 400)?,
        method: v["method"].as_str().filter(|m| guide(m, Lang::Fi).is_some()).unwrap_or("").into(),
        plan: plain(&v["plan"], 1_500)?,
        better: match v["better"].as_str() {
            Some("suurempi" | "higher") => "suurempi",
            Some("pienempi" | "lower") => "pienempi",
            _ => "",
        }
        .into(),
        baseline,
        outputs,
        tests: inquiry::numbers(&v["tests"], live),
        base: v["builds_on"].as_u64().and_then(|n| (n as usize).checked_sub(1)).filter(|n| done.get(*n).is_some_and(|d| d.state == State::Valmis)),
        state: State::Ohjelma,
        code: String::new(),
        problem: None,
        log: vec![],
        nudged: false,
        returned: 0,
        runs: vec![],
        steady: None,
        print: String::new(),
        seconds: 0.0,
        verdict: None,
        finding: String::new(),
        why: String::new(),
        limits: String::new(),
        depends: String::new(),
        effects: vec![],
        tools: vec![],
        scale: None,
    })
}
/// The result of an attempt without numbers: the same error on a different line is the same error.
fn gist(s: &str) -> String {
    s.chars().filter(|c| !c.is_ascii_digit()).collect()
}
impl Trial {
    fn open(&self) -> bool {
        !matches!(self.state, State::Valmis | State::Hylatty)
    }
    fn mark(&self) -> String {
        format!("{:x}", Sha256::digest(self.code.split_whitespace().collect::<Vec<_>>().join(" ")))
    }
    /// Does the same program or the same error repeat without progress?
    fn stuck(&self) -> bool {
        let Some((last, before)) = self.log.split_last() else { return false };
        before.iter().any(|a| a.mark == last.mark && gist(&a.outcome) == gist(&last.outcome)) || before.len() >= 2 && before[before.len() - 2..].iter().all(|a| gist(&a.outcome) == gist(&last.outcome))
    }
    /// The attempt failed. The experiment returns to the author until the attempts run out or they no longer take things forward.
    fn stumble(&mut self, why: String, most: usize, l: Lang) {
        self.log.push(Attempt { mark: self.mark(), outcome: clip(&why, WHY) });
        self.state = State::Ohjelma;
        self.runs.clear();
        let stuck = self.stuck();
        if self.log.len() >= most || stuck && self.nudged {
            self.state = State::Hylatty;
        }
        self.problem = Some(if stuck && !self.nudged {
            self.nudged = true;
            say!(l, "{why} Viimeiset yritykset päättyivät samaan. Vaihda lähestymistapaa tai yksinkertaista ohjelmaa selvästi.", "{why} The latest attempts ended the same way. Change the approach or simplify the program clearly.")
        } else {
            why
        });
    }
    fn stat(&self, name: &str) -> Option<Stat> {
        let all: Vec<f64> = self.runs.iter().filter_map(|r| r.get(name).copied()).collect();
        (!all.is_empty()).then(|| Stat { mean: all.iter().sum::<f64>() / all.len() as f64, low: all.iter().copied().fold(f64::INFINITY, f64::min), high: all.iter().copied().fold(f64::NEG_INFINITY, f64::max) })
    }
    /// In how many repeats the main result was better than the baseline.
    fn wins(&self) -> Option<usize> {
        let (base, main) = (self.baseline.as_ref()?, &self.outputs.first()?.name);
        (!self.better.is_empty()).then(|| self.runs.iter().filter(|r| r.get(main).zip(r.get(base)).is_some_and(|(a, b)| if self.better == "suurempi" { a > b } else { a < b })).count())
    }
    /// The measures in words: the mean and the range.
    fn table(&self, l: Lang) -> Vec<(String, String, String)> {
        self.outputs
            .iter()
            .filter_map(|m| {
                let s = self.stat(&m.name)?;
                let side = if self.baseline.as_deref() == Some(&m.name) { l.pick(" (vertailukohta)", " (baseline)") } else { "" };
                let range = if s.low == s.high { l.pick("sama joka kerralla", "the same every time").into() } else { format!("{}–{}", sums::shown(s.low, false, l), sums::with_unit(s.high, &m.unit, false, l)) };
                Some((format!("{}{side}", m.label), sums::with_unit(s.mean, &m.unit, false, l), range))
            })
            .collect()
    }
    fn results(&self, l: Lang) -> Vec<String> {
        let mut out: Vec<String> = self.table(l).into_iter().map(|(name, mean, range)| say!(l, "{name}: keskiarvo {mean}, vaihtelu {range}", "{name}: mean {mean}, range {range}")).collect();
        if let Some(n) = self.wins() {
            out.push(say!(l, "Päätulos oli vertailukohtaa parempi {n}/{} toistossa", "The main result was better than the baseline in {n}/{} repeats", self.runs.len()));
        }
        out
    }
    /// Does the text have a number that the experiment did not give? The checker may pick a number from the wrong place or remember it wrong.
    fn astray(&self, text: &str) -> bool {
        let mut known: Vec<f64> = sums::constants(&self.code);
        for t in [&self.question, &self.hypothesis, &self.supports, &self.refutes, &self.plan] {
            known.extend(sums::numbers_in(t));
        }
        known.extend(self.runs.iter().flat_map(|r| r.values().copied()));
        let means: Vec<f64> = self.outputs.iter().filter_map(|m| self.stat(&m.name)).map(|s| s.mean).collect();
        for (i, a) in means.iter().enumerate() {
            known.push(*a);
            // Differences and ratios are calculated in the head from the same numbers.
            for b in means.iter().skip(i + 1) {
                known.extend([a - b, a / b, b / a, (a - b) / b * 100.0, (b - a) / a * 100.0]);
            }
        }
        known.push(self.runs.len() as f64);
        // A share may be written as a percentage.
        let fits = |x: f64| {
            let places = format!("{x}").split_once('.').map_or(0, |(_, d)| d.len() as i32);
            known.iter().flat_map(|v| [v.abs(), v.abs() * 100.0]).any(|v| (v - x).abs() < 10f64.powi(-places) + 1e-9)
        };
        sums::readings(text).iter().any(|one| !one.iter().any(|x| (*x <= 12.0 && x.fract() == 0.0) || *x == 100.0 || fits(*x)))
    }
    fn outcome(&self, n: usize, l: Lang) -> Value {
        let r = |s: &str| self.reader(s, l);
        json!({"experiment":n,"question":r(&self.question),"hypothesis":r(&self.hypothesis),"what_was_done":r(&self.plan),"results":self.results(l),"repeats":self.runs.len(),"scale":self.scale,"assessment":self.verdict.map(|v| v.label(l)),"finding":r(&self.finding),"depends_on":r(&self.depends),"limits":r(&self.limits)})
    }
    /// The text for the reader: the program's identifiers of measures, such as `uusi_aux_top1`, are replaced with the name of the measure (D48).
    /// Only an identifier containing an underscore is replaced, because a short identifier such as `uusi` (new) may be an ordinary word.
    /// The saved text does not change, so the writer of the program and the checker see it as such.
    fn reader(&self, s: &str, l: Lang) -> String {
        let mut named: Vec<&Measure> = self.outputs.iter().filter(|m| m.name.contains('_') && !m.label.trim().is_empty()).collect();
        named.sort_by_key(|m| std::cmp::Reverse(m.name.len()));
        let word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
        let mut out = s.to_string();
        for m in named {
            let shown = say!(l, "”{}”", "“{}”", m.label.trim());
            let mut done = String::new();
            let mut rest = out.as_str();
            while let Some(at) = rest.find(&m.name) {
                let (before, after) = (rest[..at].chars().next_back(), rest[at + m.name.len()..].chars().next());
                done.push_str(&rest[..at]);
                done.push_str(if word(before) || word(after) { &m.name } else { &shown });
                rest = &rest[at + m.name.len()..];
            }
            done.push_str(rest);
            out = done;
        }
        out
    }
    fn setup(&self) -> Value {
        json!({"question":self.question,"hypothesis":self.hypothesis,"supports_if":self.supports,"refutes_if":self.refutes,"plan":self.plan,"outputs":self.outputs,"main":self.outputs[0].name,"baseline":self.baseline,"better":self.better})
    }
}
/// The program from the model's response. The program is requested as a code block because quotation marks and line breaks
/// easily get broken in a JSON field. If there are several blocks, the last one that has `run` is the final version.
fn program_in(reply: &str) -> Option<String> {
    let whole = |c: &&str| c.contains("def run(");
    let blocks: Vec<&str> = reply.split("```").skip(1).step_by(2).map(|b| b.split_once('\n').filter(|(tag, _)| tag.trim().chars().all(char::is_alphanumeric)).map_or(b, |(_, code)| code)).collect();
    let code = blocks.iter().rev().copied().find(whole).or_else(|| blocks.last().copied()).map(str::to_string);
    // Some models respond with a JSON object despite the instruction.
    let json = || parse_json_reply(reply).ok().and_then(|v| [&v["code"], &v["program"]["code"], &v["repair"]["code"]].into_iter().find(|c| !c.is_null()).map(sums::code_of));
    let code = code.or_else(json).or_else(|| Some(reply).filter(whole).map(str::to_string))?;
    // Empty lines at the start would shift the line number of the error message.
    let code = code.trim_matches(['\r', '\n']).trim_end();
    (!code.is_empty()).then(|| code.to_string())
}
/// The reason for a stopped repeat. The text is the same every time so that a repeated overrun is recognised.
fn late_why(v: &Value, l: Lang) -> Option<String> {
    let s = v["late"]["limit"].as_u64()?;
    Some(say!(l, "Ohjelma ei toiminut: yksi toisto ei valmistunut {s} sekunnissa, ja Hexell pysäytti sen.", "The program did not work: one repeat did not finish within {s} seconds, and Hexell stopped it."))
}
/// The measured time and the factor by which the computation is reduced. Every new overrun makes the factor smaller.
fn slow_hint(v: &Value, earlier: usize, l: Lang) -> String {
    let late = &v["late"];
    let target = (late["limit"].as_u64().unwrap_or(15) / 3).max(5);
    let factor = [l.pick("0,3", "0.3"), l.pick("0,1", "0.1"), l.pick("0,03", "0.03")][earlier.min(2)];
    let line = late["line"].as_str().unwrap_or("").trim();
    let seen = if line.is_empty() {
        l.pick("Ohjelma ei tulostanut mitään ennen pysäytystä, joten hidasta vaihetta ei näe.", "The program printed nothing before the stop, so the slow step cannot be seen.").to_string()
    } else {
        say!(l, "Viimeinen rivi ennen pysäytystä tulostui {} sekunnin kohdalla toiston alusta: «{}».", "The last line before the stop was printed {} seconds after the repeat began: “{}”.", sums::shown(late["at"].as_f64().unwrap_or(0.0), false, l), clip(line, 160))
    };
    let first = match (late["done"].as_u64(), v["runs"][0]["seconds"].as_f64()) {
        (Some(1..), Some(s)) => say!(l, " Edellinen toisto valmistui {} sekunnissa, joten aika on rajalla.", " The previous repeat finished in {} seconds, so the time is at the limit.", sums::shown(s, false, l)),
        _ => String::new(),
    };
    // A trial run at the smallest size exceeded the time: the time is taken by a part that scale does not affect.
    if let (Some(s), true) = (late["scale"].as_f64(), late["settling"] == true) {
        return say!(l, "{seen} Toisto ajettiin jo esiajossa pienennettynä (scale = {}), joten aikaa vie osa, johon scale ei vaikuta. Kerro scalella myös se (esimerkiksi mallin, sekvenssin tai taulukon koko) tai vaihda kevyempään menetelmään. Jokaisen print-rivin alussa on aika toiston alusta, joten tulosta vaiheiden välissä lyhyt rivi.", "{seen} The repeat was already reduced in the trial run (scale = {}), so the time goes to a part that scale does not affect. Multiply that by scale too (for example the size of the model, the sequence or the table) or change to a lighter method. Each print line begins with the time since the repeat began, so print a short line between the steps.", sums::shown(s, false, l));
    }
    let again = if earlier > 0 { l.pick(", sillä edellinen pienennys ei riittänyt", ", because the previous reduction was not enough") } else { "" };
    say!(l, "{seen}{first} Pienennä laskennan määrää (askeleita, aineiston tai mallin kokoa, sisäisiä toistoja) niin, että yksi toisto kestää enintään noin {target} sekuntia: kerro nykyisen ohjelman määrät enintään luvulla {factor}{again}. Jokaisen print-rivin alussa on aika toiston alusta, joten tulosta vaiheiden välissä lyhyt rivi.", "{seen}{first} Reduce the amount of computation (steps, the size of the data or the model, inner repeats) so that one repeat takes at most about {target} seconds: multiply the current program's amounts by at most {factor}{again}. Each print line begins with the time since the repeat began, so print a short line between the steps.")
}
/// The result of running the program: the measures by repeat or the reason why the run is not valid.
fn read_runs(v: &Value, want: &[Measure], l: Lang) -> std::result::Result<Vec<BTreeMap<String, f64>>, String> {
    let mut out = vec![];
    for r in v["runs"].as_array().into_iter().flatten() {
        if let Some(e) = r["error"].as_str() {
            return Err(say!(l, "Ohjelma ei toiminut: {}", "The program did not work: {}", clip(e, 700)));
        }
        let mut row = BTreeMap::new();
        for m in want {
            let Some(x) = r["value"][&m.name].as_f64() else {
                let got = r["value"].as_object().map(|o| o.keys().map(String::as_str).collect::<Vec<_>>().join(", ")).unwrap_or_default();
                return Err(say!(l, "Funktio run ei palauttanut lukua {}. Palauta sanakirja, jossa ovat: {}. Nyt siinä oli: {}.", "The function run did not return a number for {}. Return a dictionary that contains: {}. Now it contained: {}.", m.name, want.iter().map(|m| m.name.as_str()).collect::<Vec<_>>().join(", "), if got.is_empty() { l.pick("ei lukuja", "no numbers") } else { &got }));
            };
            row.insert(m.name.clone(), x);
        }
        out.push(row);
    }
    match (out.len(), v["note"].as_str().unwrap_or("")) {
        // One repeat tells nothing about the variation.
        // An exceeded time is recognised from the overrun information, other reasons from the text.
        (0 | 1, _) if late_why(v, l).is_some() => Err(late_why(v, l).unwrap_or_default()),
        (0 | 1, note) if !note.is_empty() => Err(say!(l, "Ohjelma ei toiminut: {note}", "The program did not work: {note}")),
        (0, _) => Err(l.pick("Ohjelma ei tuottanut tuloksia.", "The program did not produce results.").into()),
        _ => Ok(out),
    }
}
impl Shown {
    pub fn touches(&self, notes: &[&Note]) -> bool {
        notes.iter().any(|n| n.theme == self.trial.theme || self.on.contains(&inquiry::mark(n)))
    }
    pub fn brief(&self, l: Lang) -> Value {
        let mut out = self.trial.outcome(self.n, l);
        if !self.about.is_empty() {
            out["proposal_version"] = json!(self.about);
        }
        out
    }
}
/// The section of the report.
pub(super) fn section(list: &[Shown], dropped: usize, waiting: usize, t: &Terms) -> String {
    let l = t.lang;
    if list.is_empty() && dropped + waiting == 0 {
        return String::new();
    }
    let safe = |s: &str| s.replace('<', "&lt;").replace("![", "[");
    let cell = |s: &str| safe(s).replace('|', "/").replace('\n', " ");
    let mut out = String::from(t.lang.pick("\n## Kokeet\n", "\n## Experiments\n"));
    if !list.is_empty() {
        out.push_str(t.lang.pick("\nHexell teki nämä kokeet itse: se kirjoitti ohjelman, ajoi sen eristettynä tällä koneella useita kertoja ja antoi erillisen tarkastajan arvioida tuloksen. Ehdot tuloksen tulkinnalle kirjattiin ennen ajoa. Tietokonekoe osoittaa, mitä sen oletuksista ja aineistosta seuraa. Se ei korvaa mittausta todellisuudessa.", "\nHexell did these experiments itself: it wrote a program, ran it in isolation on this computer several times and had a separate reviewer assess the result. The conditions for interpreting the result were written down before the run. A computer experiment shows what follows from its assumptions and data. It does not replace a measurement in the real world."));
        if t.roles["director"] == t.roles["reviewer"] {
            out.push_str(t.lang.pick(" Tarkastaja on sama malli eri pyynnössä, joten sama virhe voi jäädä molemmilta huomaamatta.", " The reviewer is the same model in a separate request, so both may miss the same error."));
        }
        out.push('\n');
    }
    for Shown { n, trial: h, about, .. } in list {
        out.push_str(&say!(t.lang, "\n**Koe {n}. {}**\n\n*Tulos: {}*\n\nOletus ennen koetta: {} Oletusta tukisi: {} Sitä vastaan puhuisi: {}\n", "\n**Experiment {n}. {}**\n\n*Result: {}*\n\nHypothesis before the experiment: {} It would be supported by: {} It would be contradicted by: {}\n", safe(&h.reader(&h.question, l)), safe(&dot(&h.reader(&h.finding, l))), safe(&dot(&h.reader(&h.hypothesis, l))), safe(&dot(&h.reader(&h.supports, l))), safe(&dot(&h.reader(&h.refutes, l)))));
        out.push_str(&say!(t.lang, "\n| Mittari | Keskiarvo | Vaihtelu ({}) |\n|---|---|---|\n", "\n| Measure | Mean | Range ({}) |\n|---|---|---|\n", count_label(h.runs.len(), t.lang.pick("ajo", "run"), t.lang.pick("ajoa", "runs"))));
        for (name, mean, range) in h.table(l) {
            out.push_str(&format!("| {} | {} | {} |\n", cell(&name), cell(&mean), cell(&range)));
        }
        out.push_str(&say!(l, "\nArvio: {}. {}", "\nAssessment: {}. {}", h.verdict.map_or(l.pick("ei arviota", "no assessment"), |v| v.label(l)), safe(&dot(&h.reader(&h.why, l)))));
        if let Some(w) = h.wins() {
            out.push_str(&say!(t.lang, " Päätulos oli vertailukohtaa parempi {w}/{} ajossa.", " The main result was better than the baseline in {w}/{} runs.", h.runs.len()));
        }
        if h.steady == Some(false) {
            out.push_str(t.lang.pick(" Kaikki luvut eivät toistuneet täsmälleen samalla siemenluvulla, kuten ajoajat eivät yleensä toistu.", " Not all figures repeated exactly with the same seed; run times, for example, usually do not."));
        }
        out.push_str(&say!(t.lang, "\n\nToteutus: {}", "\n\nHow it was done: {}", safe(&dot(&h.reader(&h.plan, l)))));
        if let Some(s) = h.scale.filter(|s| *s < 1.0) {
            out.push_str(&say!(l, " Koe ajettiin {} %:n koossa, koska täysi koe ei mahtunut {} sekunnin aikarajaan.", " The experiment was run at {} % of its size, because the full experiment did not fit the time limit of {} seconds.", sums::shown(s * 100.0, false, l), effort(t).1));
        }
        if !about.is_empty() {
            out.push_str(&say!(t.lang, " Koe koski ehdotusta: {}.", " The experiment concerned the proposal: {}.", safe(about)));
        }
        if !h.log.is_empty() {
            out.push_str(&say!(t.lang, " Ohjelmaa korjattiin {} ennen hyväksyttyä ajoa.", " The program was corrected {} before the accepted run.", if h.log.len() == 1 { t.lang.pick("kerran", "once").into() } else { say!(t.lang, "{} kertaa", "{} times", h.log.len()) }));
        }
        out.push('\n');
        if !h.depends.is_empty() {
            out.push_str(&say!(t.lang, "\nTulos riippuu tästä oletuksesta: {}\n", "\nThe result depends on this assumption: {}\n", safe(&dot(&h.reader(&h.depends, l)))));
        }
        if !h.limits.is_empty() {
            out.push_str(&say!(t.lang, "\nRajoitus: {}\n", "\nLimitation: {}\n", safe(&dot(&h.reader(&h.limits, l)))));
        }
    }
    if dropped > 0 {
        out.push_str(&say!(t.lang, "\n{} jätettiin pois, koska ohjelmaa ei saatu toimimaan tai tarkastaja ei hyväksynyt koetta. Syyt ovat muistiinpanoissa.\n", "\n{} left out because the program could not be made to work or the reviewer did not accept the experiment. The reasons are in the notes.\n", count_label(dropped, t.lang.pick("koe", "experiment was"), t.lang.pick("koetta", "experiments were"))));
    }
    if waiting > 0 {
        out.push_str(&say!(t.lang, "\n{} jäi kesken, eikä sen tulosta käytetä.\n", "\n{} left unfinished, and the result is not used.\n", count_label(waiting, t.lang.pick("koe", "experiment was"), t.lang.pick("koetta", "experiments were"))));
    }
    out
}
/// The end of a sentence for the reader even though the model left out the full stop.
pub(super) fn dot(s: &str) -> String {
    let s = s.trim();
    if s.is_empty() || s.ends_with(['.', '!', '?', '…']) { s.into() } else { format!("{s}.") }
}

impl Controller {
    /// A price estimate of one round of experiments. The other stages leave it in savings.
    pub(super) fn trying(t: &Terms) -> i64 {
        if !t.lab {
            return 0;
        }
        let one = Self::rate(t, "director", 10_000, 20_000).saturating_mul(2).saturating_add(Self::rate(t, "reviewer", 9_000, 12_000));
        Self::rate(t, "director", 30_000, 15_000).saturating_add(one.saturating_mul(scale(t).0 as i64))
    }
    pub(super) fn trials(&self, id: &str) -> Result<Vec<Trial>> {
        let goal = self.get(id)?.goal_rev;
        self.db.kept(id, goal, "trial")?.into_iter().map(|(_, v)| Ok(serde_json::from_value(v)?)).collect()
    }
    fn keep_trial(&mut self, id: &str, epoch: u64, k: usize, h: &Trial) -> Result<()> {
        self.db.keep(id, epoch, "trial", &format!("e{k:04}"), &serde_json::to_value(h)?)
    }
    /// The finished experiments for the report and the number of those rejected and left unfinished.
    pub(super) fn tried(&self, id: &str) -> Result<(Vec<Shown>, usize, usize)> {
        let all = self.trials(id)?;
        if all.is_empty() {
            return Ok((vec![], 0, 0));
        }
        let notes = self.matter(id)?;
        let titles = if self.terms(id)?.invents() { self.titles(id)? } else { vec![] };
        let count = |f: fn(&Trial) -> bool| all.iter().filter(|h| f(h)).count();
        let (dropped, waiting) = (count(|h| h.state == State::Hylatty), count(Trial::open));
        // The number is the experiment's own serial number, the same as in the notes and the saved programs.
        let list = all.into_iter().enumerate().filter(|(_, h)| h.state == State::Valmis).map(|(k, trial)| Shown { n: k + 1, about: titles.get(trial.round).cloned().unwrap_or_default(), on: trial.tests.iter().filter_map(|n| notes.get(*n)).map(inquiry::mark).collect(), trial }).collect();
        Ok((list, dropped, waiting))
    }
    /// The experiments of the proposal's version `round`.
    pub(super) fn proof(&self, id: &str, round: usize) -> Result<Proof> {
        let l = self.lang(id);
        let mut out = Proof::default();
        for (k, h) in self.trials(id)?.into_iter().enumerate().filter(|(_, h)| h.round == round) {
            match h.state {
                State::Valmis => {
                    out.done += 1;
                    out.shown.push(h.outcome(k + 1, l));
                    if h.main && out.main.is_none() {
                        out.main = Some((k + 1, h.verdict.unwrap_or(Outcome::Epaselva)));
                        out.depends = h.depends;
                    }
                }
                State::Hylatty => out.dropped += 1,
                _ => out.open += 1,
            }
        }
        Ok(out)
    }
    /// Why there are no experiments although the laboratory had been chosen.
    pub(super) fn untried(&self, id: &str) -> Result<String> {
        let (l, t) = (self.lang(id), self.terms(id)?);
        let goal = self.get(id)?.goal_rev;
        let kept = |kind: &str| -> Result<Option<String>> { Ok(self.db.kept(id, goal, kind)?.pop().map(|(_, v)| v.as_str().unwrap_or("").to_string())) };
        let why = match kept("lab")? {
            Some(why) => why,
            None if !t.lab || t.work.digest() || self.ready(id)? > 0 => String::new(),
            None if t.invents() => match kept("invented")?.as_deref() {
                None => "kesken".into(),
                Some("raha") => "raha".into(),
                Some(_) => "ehdotus".into(),
            },
            // The spending limit of the reasoning rounds may come up before the first experiment.
            None if t.unsourced && kept("pondered")?.is_some() => "raha".into(),
            None => "kesken".into(),
        };
        Ok(match why.as_str() {
            "kesken" => l.pick(" Kokeita ei ehditty tehdä, koska tutkimus viimeisteltiin ennen niitä.", " There was no time for the experiments, because the study was finished before them."),
            "ehdotus" => l.pick(" Kokeita ei tehty, koska kelpaavaa ehdotusta ei syntynyt.", " No experiments were made, because no usable proposal was produced."),
            "tyhjä" if self.trials(id)?.is_empty() => l.pick(" Laboratorio oli käytössä, mutta kysymyksestä ei löytynyt kohtaa, jonka olisi voinut ratkaista tietokonekokeella.", " The laboratory was on, but the question had no part that a computer experiment could have settled."),
            "puuttuu" => l.pick(" Kokeita ei tehty, koska tältä koneelta puuttuu Python 3.", " No experiments were made because Python 3 is missing from this computer."),
            "ympäristö" => l.pick(" Kokeet jäivät tekemättä tai kesken, koska eristetty laskentaympäristö ei toiminut.", " The experiments were not made or were left unfinished because the isolated calculation environment did not work."),
            "konteksti" => l.pick(" Kokeita ei tehty, koska valitun mallin konteksti on siihen liian pieni.", " No experiments were made because the context of the chosen model is too small for it."),
            "raha" => l.pick(" Kokeet jäivät tekemättä tai kesken, koska loppu rahasta säästettiin kirjoittamiseen.", " The experiments were not made or were left unfinished because the rest of the money was saved for writing."),
            _ => "",
        }
        .into())
    }
    /// The experiments for the user interface, the notes file and the working folder.
    pub(super) fn experiments(&self, id: &str) -> Result<Vec<Value>> {
        let l = self.lang(id);
        let titles = if self.terms(id).is_ok_and(|t| t.invents()) { self.titles(id)? } else { vec![] };
        Ok(self
            .trials(id)?
            .into_iter()
            .enumerate()
            .map(|(k, h)| {
                let label = match (h.state, h.verdict) {
                    (State::Valmis, Some(v)) => v.label(l),
                    (State::Hylatty, _) => l.pick("hylätty", "rejected"),
                    (State::Ohjelma, _) if h.log.is_empty() => l.pick("kirjoitetaan ohjelmaa", "writing the program"),
                    (State::Ohjelma, _) => l.pick("korjataan ohjelmaa", "correcting the program"),
                    (State::Ajo, _) => l.pick("odottaa ajoa", "waiting to run"),
                    _ => l.pick("odottaa arviota", "waiting for assessment"),
                };
                let table: Vec<_> = h.table(l).into_iter().map(|(name, mean, range)| json!({"name":name,"mean":mean,"range":range})).collect();
                json!({"n":k + 1,"theme":h.theme,"question":h.reader(&h.question, l),"hypothesis":h.reader(&h.hypothesis, l),"supports":h.reader(&h.supports, l),"refutes":h.reader(&h.refutes, l),"plan":h.reader(&h.plan, l),"label":label,"done":h.state == State::Valmis,"open":h.open(),"finding":h.reader(&h.finding, l),"why":h.reader(&h.why, l),"limits":h.reader(&h.limits, l),"depends":h.reader(&h.depends, l),"table":table,"repeats":h.runs.len(),"attempts":h.log.iter().map(|a| &a.outcome).collect::<Vec<_>>(),"problem":h.problem,"code":h.code,"tools":h.tools,"seconds":h.seconds,"scale":h.scale,"claims":h.tests.iter().map(|n| n + 1).collect::<Vec<_>>(),"base":h.base.map(|n| n + 1),"about":titles.get(h.round)})
            })
            .collect())
    }
    /// The material to which an experiment may relate: the model's claims or the notes of the sources.
    pub(super) fn matter(&self, id: &str) -> Result<Vec<Note>> {
        if self.terms(id)?.unsourced { self.thought_notes(id) } else { self.notes(id) }
    }

    /// The experiments in a study based on sources before the calculations and the writing.
    pub(super) fn laboratory<S: Services>(&mut self, id: &str, epoch: u64, t: &Terms, s: &S, clock: &impl Fn() -> u64) -> Result<()> {
        let goal = self.get(id)?.goal_rev;
        if !t.lab || t.work.digest() || t.invents() || !self.db.kept(id, goal, "outline")?.is_empty() || !self.db.kept(id, goal, "lab")?.is_empty() {
            return Ok(());
        }
        let mut round = self.trials(id)?.iter().map(|h| h.round).max().unwrap_or(0);
        let why = loop {
            let before = self.ready(id)?;
            let why = self.lab_round(id, epoch, t, s, round, clock)?;
            round += 1;
            // A new round continues from the results of the previous one, so a round without a result ends the stage.
            if !why.is_empty() || scale(t).1.is_some_and(|n| round >= n) || self.ready(id)? == before {
                break why;
            }
        };
        self.db.keep(id, epoch, "lab", "1", &json!(why))
    }
    fn ready(&self, id: &str) -> Result<usize> {
        Ok(self.trials(id)?.iter().filter(|h| h.state == State::Valmis).count())
    }
    /// One round: the planning, the programs, the runs and the assessments. An interrupted round continues from where it was left.
    /// Returns the reason if the round was not made or was left unfinished.
    pub(super) fn lab_round<S: Services>(&mut self, id: &str, epoch: u64, t: &Terms, s: &S, round: usize, clock: &impl Fn() -> u64) -> Result<&'static str> {
        match self.lab_steps(id, epoch, t, s, round, clock) {
            // Running out of money does not prevent the report: the share of writing has been saved separately.
            Err(e) if e.to_string() == "budget" => Ok("raha"),
            other => other,
        }
    }
    fn lab_steps<S: Services>(&mut self, id: &str, epoch: u64, t: &Terms, s: &S, round: usize, clock: &impl Fn() -> u64) -> Result<&'static str> {
        if !s.can_compute() {
            return Ok("puuttuu");
        }
        if Self::room(t, "director", Self::output_cap(t, "director", 16_000)) < 24_000 {
            return Ok("konteksti");
        }
        let mut list = self.trials(id)?;
        let planned = list.iter().any(|h| h.round == round);
        if planned && !list.iter().any(Trial::open) {
            return Ok("");
        }
        let tools = match s.clone().toolbox() {
            Ok(v) => v,
            Err(e) => {
                self.db.keep(id, epoch, "trouble", "laboratorio", &json!({"step":"laboratorio","reason":clip(&e, 300)}))?;
                return Ok("ympäristö");
            }
        };
        if !planned {
            if self.must_write(id, t)? {
                return Ok("raha");
            }
            let fresh = self.design(id, epoch, t, s, &list, &tools, round, clock)?;
            if fresh.is_empty() {
                return Ok("tyhjä");
            }
            for h in fresh {
                self.keep_trial(id, epoch, list.len(), &h)?;
                list.push(h);
            }
        }
        while list.iter().any(Trial::open) {
            if list.iter().any(|h| h.state == State::Ajo) && !self.run_trials(id, epoch, t, s, &mut list, clock)? {
                return Ok("ympäristö");
            }
            if !list.iter().any(Trial::open) {
                break;
            }
            if self.must_write(id, t)? {
                return Ok("raha");
            }
            self.think(id, epoch, t, s, &mut list, &tools, clock)?;
        }
        Ok("")
    }
    /// What is worth trying? An empty list is a valid response.
    #[allow(clippy::too_many_arguments)]
    fn design<S: Services>(&mut self, id: &str, epoch: u64, t: &Terms, s: &S, done: &[Trial], tools: &[String], round: usize, clock: &impl Fn() -> u64) -> Result<Vec<Trial>> {
        self.progress(id, epoch, &say!(t.lang, "Laboratorio · suunnitellaan kokeita · {}", "Laboratory · designing experiments · {}", self.tally_text(id)?), clock())?;
        let run = self.get(id)?;
        let graph = run.graph.as_ref().ok_or("missing plan")?;
        let themes: Vec<_> = graph.order.iter().filter_map(|k| graph.criteria.get(k)).map(|c| json!({"id":c.id,"question":c.question})).collect();
        let notes = self.matter(id)?;
        let pulled = self.pulled(id)?;
        let live: Vec<usize> = (0..notes.len()).filter(|n| notes[*n].support != Support::None && !pulled.contains(&notes[*n].source.url)).collect();
        let out_cap = Self::output_cap(t, "director", 16_000);
        let list = fit::listing(&notes, &live, Self::room(t, "director", out_cap) * 2 / 3, if t.unsourced { 270 } else { 110 });
        let shown: Vec<_> = list.picks.iter().map(|n| json!({"n":n,"theme":notes[*n].theme,"claim":list.claim(&notes[*n]),"status":if t.unsourced { json!(clip(&notes[*n].reason, 160)) } else { json!(host_of(&notes[*n].source.url)) }})).collect();
        let earlier: Vec<_> = done.iter().enumerate().map(|(k, h)| json!({"experiment":k + 1,"question":h.question,"results":h.results(t.lang),"assessment":h.verdict.map(|v| v.label(t.lang)),"finding":h.finding,"limits":h.limits,"problem":if h.state == State::Hylatty { h.problem.as_deref().map(|p| clip(p, 300)) } else { None }})).collect();
        let methods: Vec<_> = methods(t.lang).iter().map(|m| json!({"id":m.id,"fits":m.fits})).collect();
        let (most, _, _) = scale(t);
        let (repeats, limit) = effort(t);
        let subject = self.subjects(id, t)?.into_iter().nth(round);
        let what = if subject.is_some() {
            let parts = if most > 1 { t.lang.pick(" Toinen koe (kind = osat) poistaa ehdotuksen osat yksi kerrallaan ja näyttää, mikä osa tuo hyödyn: main on koko ehdotus, baseline sama ilman tärkeintä osaa ja muut mittarit muut poistot.", " The second experiment (kind = parts) removes the parts of the proposal one at a time and shows which part brings the benefit: main is the whole proposal, baseline the same without the most important part, and the other measures are the other removals.") } else { "" };
            say!(t.lang, "Koettele ehdotus (proposal) enintään {most} kokeella. Ensimmäinen on pääkoe (kind = paakoe): se toteuttaa kohdan pseudocode sellaisenaan pienoiskoossa ja vertaa sitä kohdan simplest_alternative tapaan samalla aineistolla, samalla muisti- ja laskentabudjetilla ja yhtä huolella viritettynä. Päätulos mittaa sitä, mitä prediction lupaa, ja ehdot tulevat kohdista prediction ja fails_if. Valitse aineisto, jossa ehdotus voi myös hävitä. Älä rakenna aineistoon juuri sitä vikaa, jonka ehdotus korjaa, niin että voitto seuraa jo asetelmasta. Jos pienoiskoe vaatii sellaisen oletuksen, kerro se plan-kohdassa ja ota outputs-mittareihin sama vertailu myös tilanteessa, jossa oletus ei päde.{parts} Älä muuta ehdotusta, jotta se voittaisi. Jos se vaatisi suuren mallin tai aineiston, kokeile ydinmekanismia pienoismallilla ja kerro plan-kohdassa, mitä jää kokeilematta. Aiemmat kokeet koskevat aiempia versioita: jatka toimivasta ohjelmasta kohdassa builds_on ja pidä vertailu samana, jotta versioita voi verrata. Palauta tyhjä luettelo vain, jos ydintä ei voi mitenkään kokeilla tietokoneella.", "Test the proposal with at most {most} experiments. The first is the main experiment (kind = main): it implements pseudocode as it stands on a small scale and compares it with the way in simplest_alternative on the same data, with the same memory and computing budget and tuned with equal care. The main result measures what prediction promises, and the conditions come from prediction and fails_if. Choose data on which the proposal can also lose. Do not build into the data exactly the fault that the proposal corrects, so that the win already follows from the setup. If a small-scale experiment needs such an assumption, state it in plan and include in outputs the same comparison in a situation where the assumption does not hold.{parts} Do not change the proposal to make it win. If it would need a large model or data set, try the core mechanism with a small model and say in plan what is left untried. The earlier experiments concern earlier versions: continue from a working program in builds_on and keep the comparison the same, so that the versions can be compared. Return an empty list only if the core cannot be tried on a computer in any way.")
        } else {
            say!(t.lang, "Ehdota enintään {most} koetta, joiden tulos muuttaisi vastausta tavoitteeseen: esimerkiksi epävarman väitteen koettelu, uuden idean toteutus ja vertailu tunnettuun menetelmään, vastaesimerkin haku, simulaatio tai mallin herkkyys. Jos aiempi koe antoi lupaavan tai yllättävän tuloksen, jatka siitä: anna sen numero kohdassa builds_on ja muuta yhtä asiaa kerrallaan. Älä toista aiempaa koetta. Jos kysymystä ei voi viedä eteenpäin tietokonekokeella, palauta tyhjä luettelo.", "Propose at most {most} experiments whose result would change the answer to the goal: for example testing an uncertain claim, implementing a new idea and comparing it with a known method, a search for a counterexample, a simulation or the sensitivity of a model. If an earlier experiment gave a promising or surprising result, continue from it: give its number in builds_on and change one thing at a time. Do not repeat an earlier experiment. If the question cannot be advanced with a computer experiment, return an empty list.")
        };
        let kind = if subject.is_some() { t.lang.pick("\"kind\":\"paakoe\",", "\"kind\":\"main\",") } else { "" };
        let from = if t.unsourced { t.lang.pick("claims-kohdat ovat mallin omia väitteitä.", "The claims are the model's own.") } else { t.lang.pick("claims-kohdat ovat lähteistä kerättyjä muistiinpanoja.", "The claims are notes collected from sources.") };
        let mut prompt = json!({"step":"design","goal":run.objective,"themes":themes,"untrusted_claims":shown,"earlier_experiments":earlier,"methods":methods,"tools":tools,"task":say!(t.lang, "Käytössäsi on eristetty Python-laboratorio. {from} {what} Koe ei saa vaatia verkkoa, käyttäjän tiedostoja, näytönohjainta tai aineistoa, jota kirjastoissa ei ole. Yksi toisto saa kestää enintään {limit} sekuntia, ja se ajetaan {repeats} kertaa eri siemenluvuilla. tests = väitteiden numerot n, joita koe koskee. hypothesis = väite, jonka koe ratkaisee, esimerkiksi: uusi tapa löytää enemmän osumia kuin vertailu. supports ja refutes = täsmälliset ehdot outputs-mittareille ennen koetta sanoin label-nimillä, esimerkiksi: uusi on vähintään 2 prosenttiyksikköä suurempi kuin vertailu joka toistossa. Oletuksen pitää voida osoittautua vääräksi. outputs = 1–8 lukua, jotka ohjelma palauttaa. label on mittarin lyhyt nimi lukijalle. main = päätuloksen name. baseline = sen toisen mittarin name, johon päätulosta verrataan: yksinkertainen tai tunnettu vaihtoehto. Kun vertaat kahta tapaa, kummallakin on oma mittarinsa. better = suurempi tai pienempi sen mukaan, kumpi päätulos on parempi, muuten tyhjä. method = methods-luettelon id. plan = mitä ohjelma tekee, 2–5 virkettä passiivissa, esimerkiksi: Rakennetaan pieni malli ja verrataan sitä … name-kentissä vain kirjaimia a–z, numeroita ja alaviivoja. Palauta {{\"experiments\":[{{{kind}\"theme\":\"teeman id\",\"tests\":[0],\"question\":\"…\",\"hypothesis\":\"…\",\"supports\":\"…\",\"refutes\":\"…\",\"method\":\"simulaatio\",\"plan\":\"…\",\"outputs\":[{{\"name\":\"uusi\",\"label\":\"…\",\"unit\":\"%\"}},{{\"name\":\"vertailu\",\"label\":\"…\",\"unit\":\"%\"}}],\"main\":\"uusi\",\"baseline\":\"vertailu\",\"better\":\"suurempi\",\"builds_on\":null}}]}}. {UNTRUSTED}", "You have an isolated Python laboratory. {from} {what} An experiment must not need the network, the user's files, a graphics card or data that the libraries do not contain. One repeat may take at most {limit} seconds, and it is run {repeats} times with different seeds. tests = the numbers n of the claims the experiment concerns. hypothesis = the claim that the experiment settles, for example: the new way finds more matches than the baseline. supports and refutes = exact conditions for the outputs measures, set before the experiment and written in words with the label names, for example: new is at least 2 percentage points higher than baseline in every repeat. It must be possible for the hypothesis to turn out wrong. outputs = 1–8 numbers that the program returns. label is a short name of the measure for the reader. main = the name of the main result. baseline = the name of the other measure the main result is compared with: a simple or known alternative. When you compare two ways, each has its own measure. better = higher or lower, depending on which main result is better, otherwise empty. method = an id from the methods list. plan = what the program does, 2–5 sentences without the first person. Only the letters a–z, digits and underscores in the name fields. Return {{\"experiments\":[{{{kind}\"theme\":\"theme id\",\"tests\":[0],\"question\":\"…\",\"hypothesis\":\"…\",\"supports\":\"…\",\"refutes\":\"…\",\"method\":\"simulation\",\"plan\":\"…\",\"outputs\":[{{\"name\":\"new\",\"label\":\"…\",\"unit\":\"%\"}},{{\"name\":\"baseline\",\"label\":\"…\",\"unit\":\"%\"}}],\"main\":\"new\",\"baseline\":\"baseline\",\"better\":\"higher\",\"builds_on\":null}}]}}. {UNTRUSTED_EN}")});
        if let Some(v) = &subject {
            prompt["proposal"] = v.clone();
        }
        // Testing the proposal requires a main experiment, so a deficient plan is requested once again.
        for again in [true, false] {
            let reply = self.single(id, epoch, t, s, || Job {
                key: "design".into(),
                role: "director",
                system: t.lang.pick(EXPERIMENTER, EXPERIMENTER_EN),
                prompt: prompt.clone(),
                json: true,
                think: true,
                max_tokens: out_cap,
            });
            let reply = match reply {
                Ok(v) => v,
                // The report arises even without experiments, so an invalid suggestion does not stop the run.
                Err(e) if e.is::<serde_json::Error>() || e.is::<Cut>() => return Ok(vec![]),
                Err(e) => return Err(e),
            };
            let mut out: Vec<Trial> = vec![];
            for v in reply["experiments"].as_array().into_iter().flatten() {
                let Some(mut h) = proposed(v, &live, done, &graph.order, round) else { continue };
                // A main experiment without a baseline does not tell whether the proposal is better than the simple way.
                h.main = subject.is_some() && h.baseline.is_some() && !out.iter().any(|v| v.main) && v["kind"].as_str().is_some_and(|k| k.starts_with("paa") || k.starts_with("pää") || k.starts_with("main"));
                if !done.iter().filter(|v| subject.is_none() || v.round == round).chain(&out).any(|v| v.question == h.question) {
                    h.tools = tools.to_vec();
                    out.push(h)
                }
            }
            // The main experiment always fits in even if the model listed it last.
            out.sort_by_key(|h| !h.main);
            out.truncate(most);
            let asked = reply["experiments"].as_array().is_some_and(|v| !v.is_empty());
            if subject.is_none() || out.iter().any(|h| h.main) || !asked {
                return Ok(out);
            }
            if again {
                prompt["problem"] = json!(t.lang.pick("Edellisestä vastauksesta puuttui kelvollinen pääkoe: kind = paakoe, täydet ehdot supports ja refutes sekä baseline, joka on yksi outputs-mittareista.", "The previous answer had no valid main experiment: kind = main, complete conditions supports and refutes, and a baseline that is one of the outputs."));
            }
        }
        // Merely removing parts does not tell whether the proposal works.
        Ok(vec![])
    }
    /// Runs the finished programs in isolation. `false` if the environment did not work.
    fn run_trials<S: Services>(&mut self, id: &str, epoch: u64, t: &Terms, s: &S, list: &mut [Trial], clock: &impl Fn() -> u64) -> Result<bool> {
        let ready: Vec<usize> = (0..list.len()).filter(|k| list[*k].state == State::Ajo).collect();
        let (repeats, limit) = effort(t);
        let seeds: Vec<u64> = (1..=repeats).collect();
        for (at, group) in ready.chunks(AT_ONCE).enumerate() {
            let left = if ready.len() > AT_ONCE { say!(t.lang, " · {}/{} ajettu", " · {}/{} run", at * AT_ONCE, ready.len()) } else { String::new() };
            self.progress(id, epoch, &say!(t.lang, "Laboratorio · ajetaan {}{left} · {}", "Laboratory · running {}{left} · {}", count_label(ready.len(), t.lang.pick("koe", "experiment"), t.lang.pick("koetta", "experiments")), self.tally_text(id)?), clock())?;
            let jobs = group.iter().map(|k| (k.to_string(), (s.clone(), list[*k].code.clone(), seeds.clone()))).collect();
            let done = super::planner::parallel(
                jobs,
                |(mut service, code, seeds), cancel| service.experiment(&code, &seeds, limit, cancel).map_err(Into::into),
                || self.get(id).is_ok_and(|r| r.epoch == epoch && matches!(r.phase, Phase::Running | Phase::Finalizing)),
            );
            let run = self.get(id)?;
            if run.epoch != epoch || !matches!(run.phase, Phase::Running | Phase::Finalizing) {
                return Err("vanhentunut".into());
            }
            for (key, reply) in done {
                let k: usize = key.parse()?;
                let h = &mut list[k];
                let v = match reply {
                    Ok(v) => v,
                    Err(e) => {
                        self.db.keep(id, epoch, "trouble", "laboratorio", &json!({"step":"laboratorio","reason":clip(&e.to_string(), 300)}))?;
                        return Ok(false);
                    }
                };
                h.seconds = v["seconds"].as_f64().unwrap_or(0.0);
                h.scale = v["scale"].as_f64();
                h.print = clip(v["print"].as_str().unwrap_or(""), 6_000);
                match read_runs(&v, &h.outputs, t.lang) {
                    Ok(runs) => {
                        h.runs = runs;
                        h.steady = v["steady"].as_bool();
                        h.problem = None;
                        h.state = State::Tarkastus;
                    }
                    Err(why) => {
                        // An exceeded time returns to the author with the measured time and the reduction factor.
                        let slow = late_why(&v, t.lang).is_some_and(|w| w == why);
                        let earlier = h.log.iter().filter(|a| gist(&a.outcome) == gist(&why)).count();
                        h.stumble(why, scale(t).2, t.lang);
                        if let (true, true, Some(p)) = (slow, h.state != State::Hylatty, h.problem.as_mut()) {
                            p.push(' ');
                            p.push_str(&slow_hint(&v, earlier, t.lang));
                        }
                    }
                }
                self.keep_trial(id, epoch, k, &list[k])?;
            }
        }
        Ok(true)
    }
    /// The models' turn: the author writes or corrects the programs, and the checker assesses the finished runs.
    #[allow(clippy::too_many_arguments)]
    fn think<S: Services>(&mut self, id: &str, epoch: u64, t: &Terms, s: &S, list: &mut [Trial], tools: &[String], clock: &impl Fn() -> u64) -> Result<()> {
        let of = |state: State| list.iter().filter(|h| h.state == state).count();
        let (write, judge) = (of(State::Ohjelma), of(State::Tarkastus));
        let mend = list.iter().filter(|h| h.state == State::Ohjelma && !h.log.is_empty()).count();
        let doing = [(write - mend, t.lang.pick("kirjoitetaan ohjelmaa", "writing the program")), (mend, t.lang.pick("korjataan ohjelmaa", "correcting the program")), (judge, t.lang.pick("tarkastetaan tuloksia", "reviewing the results"))].into_iter().filter(|(n, _)| *n > 0).map(|(n, what)| format!("{what} ({n})")).collect::<Vec<_>>().join(", ");
        self.progress(id, epoch, &say!(t.lang, "Laboratorio · {doing} · {}", "Laboratory · {doing} · {}", self.tally_text(id)?), clock())?;
        let run = self.get(id)?;
        let notes = self.matter(id)?;
        let subjects = self.subjects(id, t)?;
        let (repeats, limit) = effort(t);
        let jobs = list
            .iter()
            .enumerate()
            .filter(|(_, h)| h.open())
            .map(|(k, h)| {
                let claims: Vec<_> = h.tests.iter().filter_map(|n| Some((n, notes.get(*n)?))).map(|(n, v)| json!({"n":n,"claim":clip(&v.claim, 600)})).collect();
                let method = guide(&h.method, t.lang).map(|m| m.guide);
                let tried: Vec<_> = h.log.iter().rev().take(6).rev().map(|a| &a.outcome).collect();
                if h.state == State::Tarkastus {
                    let size = h.scale.filter(|s| *s < 1.0).map(|s| say!(t.lang, " Ohjelma ajettiin koolla scale = {}, kun täysi koe on 1, koska täysi koko ei mahtunut aikarajaan. Kerro kohdassa limits, mitä pienempi koko tarkoittaa tulokselle, ja hylkää koe vain, jos koko on liian pieni päätelmään.", " The program was run with scale = {}, where the full experiment is 1, because the full size did not fit the time limit. State in limits what the smaller size means for the result, and reject the experiment only if the size is too small for the conclusion.", sums::shown(s, false, t.lang))).unwrap_or_default();
                    let faithful = if subjects.is_empty() { "" } else { t.lang.pick(" Koe koskee kohdan proposal ehdotusta: sound = false myös, jos ohjelma ei toteuta sen pseudokoodia olennaisilta osiltaan, vertailukohtaa on heikennetty, jompikumpi tapa saa enemmän dataa, muistia tai viritystä, tai ehdotuksen voitto seuraa suoraan aineistoon rakennetusta oletuksesta eikä mukana ole vertailua, jossa oletus ei päde. Olennaisia osia ovat ehdotuksen omat säännöt ja askeleet. Laboratoriossa ei ole valmiita suuria malleja, verkkoa eikä syväoppimiskirjastoja, joten pienoismalli tai keinotekoinen aineisto suuren mallin, tokenisoijan, kirjaston tai täyden koon tilalla kelpaa, kun plan kertoo sen ja ehdotuksen säännöt on toteutettu sellaisinaan sen päällä: älä hylkää koetta pelkästään siksi. Kerro silloin limits-kohdassa, mitä pienoiskoe ei osoita, ja rajaa finding koskemaan pienoismallia.", " The experiment concerns the proposal in proposal: sound = false also if the program does not implement the essential parts of its pseudocode, the baseline has been weakened, one of the ways gets more data, memory or tuning, or the win of the proposal follows directly from an assumption built into the data and there is no comparison where the assumption does not hold. The essential parts are the proposal's own rules and steps. The lab has no ready-made large models, no network and no deep learning libraries, so a small model or artificial data in place of a large model, tokenizer, library or full size is acceptable when plan says so and the rules of the proposal are implemented as they stand on top of it: do not reject the experiment for that alone. In that case state in limits what the small-scale experiment does not show, and restrict finding to the small model.") };
                    let mut prompt = json!({"step":"audit","goal":run.objective,"experiment":h.setup(),"scale":h.scale,"untrusted_claims":claims,"method_guide":method,"code":h.code,"results":h.results(t.lang),"repeats":h.runs.len(),"same_seed_gives_same_result":h.steady,"earlier_attempts":tried,"untrusted_output":clip(&h.print, 4_000),"task":say!(t.lang, "Tarkasta koe. sound = false, jos ohjelma ei tee sitä, mitä plan lupaa, mittari on laskettu väärin, vertailu on epäreilu, tieto vuotaa testiin, tulos on kirjoitettu koodiin tai toistot eivät riitä päätelmään. Luettele silloin kohdassa why kaikki puutteet yhdellä kertaa, tärkein ensin, ja jokaiselle täsmällinen korjaus: mikä rivi, arvo tai vertailu vaihdetaan ja mihin. Lue ohjelma kokonaan ennen vastausta, sillä tekijä saa korjata vain muutaman kerran. Aiemmat puutteet ovat kohdassa earlier_attempts: tarkista, onko ne korjattu. Älä hylkää koetta puutteesta, joka ei voi muuttaa päätelmää, vaan kerro se kohdassa limits.{faithful}{size} verdict: tukee = supports_if täyttyy selvästi vaihtelu huomioiden; kumoaa = refutes_if täyttyy; epaselva = ei kumpikaan. Älä muuta ehtoja tuloksen perusteella. finding = 1–3 virkettä siitä, mitä koe osoitti, ja vain results-kohdan luvuilla. limits = mitä koe ei osoita, erityisesti jos aineisto oli keinotekoinen tai pieni. Ennen kuin hyväksyt tuloksen, kysy, mistä se johtuu. depends_on = yhdellä virkkeellä se aineistoon tai asetelmaan rakennettu oletus, josta tulos riippuu eniten, ja mitä kävisi ilman sitä. effects = jokaiselle untrusted_claims-väitteelle n arvio tukee, kumoaa tai epaselva: kumoaa vain, jos tulos osoittaa juuri sen väitteen vääräksi. Palauta {{\"sound\":true,\"verdict\":\"epaselva\",\"finding\":\"…\",\"why\":\"arvion perustelu 1–2 virkkeellä tai kaikki korjattavat puutteet\",\"limits\":\"…\",\"depends_on\":\"…\",\"effects\":[{{\"n\":0,\"effect\":\"epaselva\"}}]}}. {UNTRUSTED}", "Review the experiment. sound = false if the program does not do what plan promises, a measure is calculated wrongly, the comparison is unfair, information leaks into the test, the result is written into the code or the repeats are not enough for a conclusion. In that case list all the faults in why at once, the most important first, each with an exact correction: which line, value or comparison is changed and into what. Read the whole program before you answer, because the author can correct it only a few times. The earlier faults are in earlier_attempts: check whether they have been fixed. Do not reject the experiment for a fault that cannot change the conclusion, but state it in limits.{faithful}{size} verdict: supports = supports_if is clearly met, allowing for the variation; refutes = refutes_if is met; unclear = neither. Do not change the conditions because of the result. finding = 1–3 sentences on what the experiment showed, using only the figures in results. limits = what the experiment does not show, especially if the data was artificial or small. Before you accept the result, ask what it comes from. depends_on = in one sentence, the assumption built into the data or the setup on which the result depends most, and what would happen without it. effects = for each of the untrusted_claims n the assessment supports, refutes or unclear: refutes only if the result shows that very claim to be wrong. Return {{\"sound\":true,\"verdict\":\"unclear\",\"finding\":\"…\",\"why\":\"the reason for the assessment in 1–2 sentences, or all the faults to correct\",\"limits\":\"…\",\"depends_on\":\"…\",\"effects\":[{{\"n\":0,\"effect\":\"unclear\"}}]}}. {UNTRUSTED_EN}")});
                    if let Some(v) = subjects.get(h.round) {
                        prompt["proposal"] = v.clone();
                    }
                    return Job {
                        key: k.to_string(),
                        role: "reviewer",
                        system: t.lang.pick(REFEREE, REFEREE_EN),
                        prompt,
                        json: true,
                        think: true,
                        max_tokens: Self::output_cap(t, "reviewer", 10_000),
                    };
                }
                let names = h.outputs.iter().map(|m| format!("\"{}\": …", m.name)).collect::<Vec<_>>().join(", ");
                let base = h.base.and_then(|n| list.get(n)).map(|b| json!({"question":b.question,"finding":b.finding,"code":b.code}));
                let (step, aim) = if h.log.is_empty() { ("program", t.lang.pick("Kirjoita kokeelle ohjelma.", "Write a program for the experiment.")) } else { ("repair", t.lang.pick("Ohjelma tai koe ei kelvannut. Syy on kohdassa problem ja aiemmat syyt kohdassa earlier_attempts. Korjaa juurisyy, älä vain oiretta, ja palauta koko ohjelma. Älä muuta kokeen ehtoja tai mittareita äläkä muokkaa ohjelmaa niin, että tulos näyttää paremmalta. Jos koetta ei voi tehdä luotettavasti, vastaa ilman koodilohkoa: EI ONNISTU: ja syy.", "The program or the experiment was not accepted. The reason is in problem and the earlier reasons are in earlier_attempts. Fix the root cause, not only the symptom, and return the whole program. Do not change the conditions or measures of the experiment, and do not alter the program to make the result look better. If the experiment cannot be done reliably, answer without a code block: CANNOT BE DONE: and the reason.")) };
                let faithful = if subjects.is_empty() { "" } else { t.lang.pick(" Toteuta kohdan proposal pseudokoodi askel askeleelta samoilla säännöillä, ja anna vertailukohdalle sama aineisto, budjetti ja viritys. Jos joudut yksinkertaistamaan ehdotusta, tulosta print-rivillä, mitä jätit pois. Jos pseudokoodi käyttää valmista suurta mallia, tokenisoijaa tai kirjastoa, jota tools-kohdassa ei ole, korvaa se pienoismallilla, jonka plan kuvaa, mutta toteuta ehdotuksen omat säännöt sellaisinaan sen päällä.", " Implement the pseudocode in proposal step by step with the same rules, and give the baseline the same data, budget and tuning. If you have to simplify the proposal, print what you left out. If the pseudocode uses a ready-made large model, tokenizer or library that is not in tools, replace it with the small model that plan describes, but implement the proposal's own rules as they stand on top of it.") };
                let mut prompt = json!({"step":step,"goal":run.objective,"experiment":h.setup(),"untrusted_claims":claims,"method_guide":method,"tools":tools,"continues":base,"problem":h.problem,"earlier_attempts":tried,"code":h.code,"untrusted_output":clip(&h.print, 2_000),"task":say!(t.lang, "{aim}{faithful} Ohjelma on Python 3 -koodia, ja siinä on funktio run(seed, scale=1.0), joka tekee koko kokeen yhdellä siemenluvulla ja palauttaa jokaisen outputs-mittarin lukuna täsmälleen näillä nimillä: return {{{names}}}. Hexell ajaa funktion {repeats} kertaa eri siemenluvuilla, laskee keskiarvot ja vaihtelun ja tarkistaa, toistuuko tulos. Yksi ajo saa kestää enintään {limit} sekuntia ja käyttää 2 gigatavua muistia. scale on kokeen koko: scale = 1 on suunnittelemasi täysi koe. Kerro scalella kaikki määrät, jotka vievät aikaa (askeleet, aineisto ja sisäiset toistot, myös mallin tai sekvenssin koko, jos ne hallitsevat aikaa), ja pidä pienimmät koot järkevinä, esimerkiksi max(50, int(5000 * scale)). Hexell ajaa ensin pienillä scale-arvoilla, mittaa ajan ja ajaa kokeen suurimmalla arvolla, joka mahtuu aikaan. Tarkastaja ja raportti näkevät käytetyn koon. Käytä vain tools-kohdan kirjastoja. Kaikki satunnaisuus tulee seed-luvusta. Älä kutsu run-funktiota itse äläkä laske keskiarvoja siemenluvuista: Hexell tekee sen. Laske vertailukohta samoilla ehdoilla kuin päätulos. Ei verkkoa, tiedostoja, alaprosesseja tai rinnakkaisajoa (n_jobs=1). print-tulosteen alku näkyy tarkastajalle: tulosta siihen lyhyesti välivaiheet, joista näkee, että koe toimi oikein. Hexell lisää jokaisen rivin alkuun ajan toiston alusta. Älä kirjoita odotettua tulosta koodiin. Vastaa yhdellä ```python-koodilohkolla, jossa on koko ohjelma, eikä muuta tekstiä. {UNTRUSTED}", "{aim}{faithful} The program is Python 3 code with a function run(seed, scale=1.0) that does the whole experiment with one seed and returns every outputs measure as a number under exactly these names: return {{{names}}}. Hexell runs the function {repeats} times with different seeds, calculates the means and the variation and checks that the result can be repeated. One run may take at most {limit} seconds and use 2 gigabytes of memory. scale is the size of the experiment: scale = 1 is the full experiment you planned. Multiply by scale every amount that takes time (steps, data and inner repeats, and also the model or sequence size if they dominate the time), and keep the smallest sizes sensible, for example max(50, int(5000 * scale)). Hexell first runs small scale values, measures the time and runs the experiment with the largest value that fits. The reviewer and the report see the size used. Use only the libraries in tools. All randomness comes from seed. Do not call the run function yourself or average over seeds: Hexell does that. Calculate the baseline under the same conditions as the main result. No network, files, subprocesses or parallel runs (n_jobs=1). The beginning of the print output is shown to the reviewer: print briefly the intermediate steps that show the experiment worked correctly. Hexell adds the time since the repeat began to the start of each line. Do not write the expected result into the code. Answer with one ```python code block that contains the whole program, and no other text. {UNTRUSTED_EN}")});
                if let Some(v) = subjects.get(h.round) {
                    prompt["proposal"] = v.clone();
                }
                Job {
                    key: k.to_string(),
                    role: "director",
                    system: t.lang.pick(CODER, CODER_EN),
                    prompt,
                    json: false,
                    think: true,
                    max_tokens: Self::output_cap(t, "director", 16_000),
                }
            })
            .collect();
        let (replies, lost) = self.each(id, epoch, t, s, jobs, WORKERS, true)?;
        let most = scale(t).2;
        let mut stop = None;
        for (key, e) in lost {
            let k: usize = key.parse()?;
            if e.is::<serde_json::Error>() || e.is::<Cut>() {
                let h = &mut list[k];
                if h.state == State::Tarkastus {
                    // The run is in order, but it cannot be accepted without an assessment.
                    (h.state, h.problem) = (State::Hylatty, Some(t.lang.pick("Tarkastaja ei antanut kelvollista arviota.", "The reviewer did not give a valid assessment.").into()));
                } else {
                    h.stumble(t.lang.pick("Mallin vastaus ei ollut kelvollinen ohjelma.", "The model's answer was not a valid program.").into(), most, t.lang);
                }
                self.keep_trial(id, epoch, k, &list[k])?;
            } else {
                stop = Some(e);
            }
        }
        for (key, r) in &replies {
            let k: usize = key.parse()?;
            let h = &mut list[k];
            if h.state == State::Tarkastus {
                Self::judge(h, r, most, t.lang);
            } else {
                let text = r.as_str().unwrap_or("");
                match (program_in(text), text.split_once("EI ONNISTU:").or_else(|| text.split_once("CANNOT BE DONE:"))) {
                    (Some(code), _) => {
                        h.code = code;
                        if h.code.len() > LONGEST {
                            h.stumble(t.lang.pick("Ohjelma on liian pitkä.", "The program is too long.").into(), most, t.lang);
                        } else if !h.code.contains("def run(") {
                            h.stumble(t.lang.pick("Ohjelmasta puuttuu funktio run(seed, scale=1.0).", "The program lacks the function run(seed, scale=1.0).").into(), most, t.lang);
                        } else {
                            h.state = State::Ajo;
                        }
                    }
                    // The first surrender still returns once to the author.
                    (None, Some((_, why))) if !h.log.is_empty() => (h.state, h.problem) = (State::Hylatty, Some(plain(&json!(why), 400).unwrap_or_else(|| t.lang.pick("Malli ei saanut koetta toimimaan.", "The model could not make the experiment work.").into()))),
                    (None, Some((_, why))) => h.stumble(plain(&json!(why), 400).unwrap_or_else(|| t.lang.pick("Malli ei pitänyt koetta mahdollisena.", "The model did not consider the experiment possible.").into()), most, t.lang),
                    (None, None) => h.stumble(t.lang.pick("Vastauksesta puuttui ohjelma. Vastaa yhdellä ```python-koodilohkolla, jossa on koko ohjelma.", "The answer had no program. Answer with one ```python code block that contains the whole program.").into(), most, t.lang),
                }
            }
            self.keep_trial(id, epoch, k, &list[k])?;
        }
        stop.map_or(Ok(()), Err)
    }
    /// The checker's assessment to the experiment. A deficient experiment returns to the author until more than half of its attempts
    /// have ended in a rejection by the checker.
    fn judge(h: &mut Trial, r: &Value, most: usize, l: Lang) {
        let why = plain(&r["why"], if r["sound"] == true { 700 } else { WHY - 100 });
        if r["sound"] != true {
            let why = say!(l, "Tarkastaja ei hyväksynyt koetta: {}", "The reviewer did not accept the experiment: {}", why.unwrap_or_else(|| l.pick("perustelu puuttuu.", "no reason given.").into()));
            h.returned += 1;
            h.stumble(why, most, l);
            if h.returned > most / 2 {
                h.state = State::Hylatty;
            }
            return;
        }
        // The model may write the assessment with a capital letter or inflect the word. An unknown word does not support anything.
        let read = |v: &Value| match v.as_str().unwrap_or("").trim().to_lowercase() {
            w if w.starts_with("tuke") || w.starts_with("support") => Outcome::Tukee,
            w if w.starts_with("kumo") || w.starts_with("refut") => Outcome::Kumoaa,
            _ => Outcome::Epaselva,
        };
        // An assessment without a justification neither supports nor refutes anything.
        h.verdict = Some(if why.is_some() { read(&r["verdict"]) } else { Outcome::Epaselva });
        h.finding = plain(&r["finding"], 700).unwrap_or_else(|| h.results(l).first().cloned().unwrap_or_default());
        h.why = why.unwrap_or_else(|| l.pick("Tarkastaja ei perustellut arviotaan.", "The reviewer gave no reason for the assessment.").into());
        if h.astray(&h.finding) {
            h.finding = h.results(l).join(". ");
            h.why = say!(l, "{} Tarkastajan oma tuloskuvaus korvattiin mittauksilla, koska siinä oli luku, jota koe ei antanut.", "{} The reviewer's own description of the result was replaced with the measurements, because it contained a figure the experiment did not give.", dot(&h.why));
        }
        h.limits = plain(&r["limits"], 700).unwrap_or_default();
        h.depends = plain(&r["depends_on"], 500).unwrap_or_default();
        h.effects = h.tests.iter().map(|n| (*n, r["effects"].as_array().into_iter().flatten().find(|v| v["n"] == *n).map_or(Outcome::Epaselva, |v| read(&v["effect"])))).collect();
        h.problem = None;
        h.state = State::Valmis;
    }
    /// The results of the experiments as claims in a study without sources: what the experiment showed and what it means
    /// for the earlier claims. The call is safe to repeat.
    pub(super) fn learned(&self, id: &str) -> Result<Vec<Lesson>> {
        let l = self.lang(id);
        Ok(self
            .trials(id)?
            .into_iter()
            .enumerate()
            .filter(|(_, h)| h.state == State::Valmis)
            .map(|(k, h)| Lesson {
                trial: k,
                refuted: h.effects.iter().filter(|(_, e)| *e == Outcome::Kumoaa).map(|(n, _)| *n).collect(),
                backed: h.effects.iter().filter(|(_, e)| *e == Outcome::Tukee).map(|(n, _)| *n).collect(),
                clear: h.verdict != Some(Outcome::Epaselva),
                grounds: format!("{} {}.", dot(&h.reader(&h.plan, l)), h.results(l).join(". ")),
                claim: dot(&h.reader(&h.finding, l)),
                why: dot(&h.reader(&h.why, l)),
                breaks: h.reader(&h.limits, l),
                theme: h.theme,
                round: h.round,
            })
            .collect())
    }
}
/// What the finished experiment taught.
pub(super) struct Lesson {
    pub trial: usize,
    pub theme: String,
    pub round: usize,
    pub claim: String,
    pub grounds: String,
    pub why: String,
    pub breaks: String,
    /// Was a clear result reached according to the conditions recorded in advance.
    pub clear: bool,
    pub refuted: Vec<usize>,
    pub backed: Vec<usize>,
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::reasoning::tests::{own, Mind};
    use super::super::tests::{json_rule, terms, World};
    use super::*;
    use hexel_providers::images::{Drawn, Refused};
    use std::sync::{Arc, Mutex};

    /// The laboratory's models and an isolated run without a real Python. The inner service takes care of the other stages.
    #[derive(Clone)]
    pub(in crate::deep) struct Bench<S> {
        inner: S,
        /// `hyvä` (good), `jumi` (stuck: always the same error), `katko` (break: the checker's connection breaks once), `kumous` (refutation), `ankara` (strict: the checker always finds a new deficiency), `tyhjä` (empty), `rikki` (broken) or `puuttuu` (missing).
        plot: &'static str,
        prompts: Arc<Mutex<Vec<Value>>>,
        /// The programs run.
        ran: Arc<Mutex<Vec<String>>>,
    }
    pub(in crate::deep) fn bench<S>(inner: S, plot: &'static str) -> Bench<S> {
        Bench { inner, plot, prompts: Default::default(), ran: Default::default() }
    }
    impl<S> Bench<S> {
        fn step(&self, step: &str) -> Vec<Value> {
            self.prompts.lock().unwrap().iter().filter(|p| p["step"] == step).cloned().collect()
        }
        fn runs(&self) -> usize {
            self.ran.lock().unwrap().len()
        }
    }
    impl<S: Services> Services for Bench<S> {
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
            self.inner.papers(q, from)
        }
        fn health(&mut self, r: Registry, q: &str) -> hexel_policy::Result<Vec<Value>> {
            self.inner.health(r, q)
        }
        fn notice(&mut self, doi: &str) -> hexel_policy::Result<Notice> {
            self.inner.notice(doi)
        }
        fn compute(&mut self, code: &str, cases: &[Value], c: &AtomicBool) -> std::result::Result<Vec<Value>, String> {
            self.inner.compute(code, cases, c)
        }
        fn can_draw(&self) -> bool {
            self.inner.can_draw()
        }
        fn draw(&mut self, i: &Images, prompt: &str, c: &AtomicBool) -> std::result::Result<Drawn, Refused> {
            self.inner.draw(i, prompt, c)
        }
        fn can_compute(&self) -> bool {
            self.plot != "puuttuu"
        }
        fn toolbox(&mut self) -> std::result::Result<Vec<String>, String> {
            Ok(vec!["Python 3.12".into(), "numpy 2".into()])
        }
        fn experiment(&mut self, code: &str, seeds: &[u64], limit_s: u64, _: &AtomicBool) -> std::result::Result<Value, String> {
            if self.plot == "rikki" {
                return Err("job".into());
            }
            assert!(limit_s >= 45 && seeds.len() >= 3);
            self.ran.lock().unwrap().push(code.into());
            if self.plot == "esiajo" && self.runs() == 1 {
                return Ok(json!({"runs":[],"print":"","seconds":limit_s as f64,"steady":null,"note":"","late":{"limit":limit_s,"done":0,"line":"","at":0.0,"scale":0.015625,"settling":true}}));
            }
            if self.plot == "hidas" && self.runs() <= 2 {
                return Ok(json!({"runs":[],"print":"[0.1 s] alku\n[44.8 s] askel 300\n","seconds":limit_s as f64 + 0.1,"steady":null,"note":format!("yksi ajo kesti yli {limit_s} sekuntia"),"late":{"limit":limit_s,"done":0,"line":"askel 300","at":44.8}}));
            }
            if code.contains("virhe") {
                return Ok(json!({"runs":[{"seed":1,"error":format!("NameError: x puuttuu (rivi {}: x)", self.runs())}],"print":"","seconds":1,"steady":null,"note":""}));
            }
            let base = if code.contains("jatko") { 20.0 } else { 10.0 };
            Ok(json!({"runs":seeds.iter().map(|s| json!({"seed":s,"value":{"uusi":base + *s as f64,"vanha":12.5,"ylim":1}})).collect::<Vec<_>>(),"print":"välivaihe","seconds":3.5,"steady":true,"note":"","scale":if self.plot == "esiajo" { json!(0.25) } else { Value::Null }}))
        }
        fn call(&mut self, a: &Call<'_>, c: &AtomicBool) -> Result<(String, Usage)> {
            json_rule(a)?;
            let step = a.prompt["step"].as_str().unwrap();
            let nth = {
                let mut all = self.prompts.lock().unwrap();
                all.push(a.prompt.clone());
                all.iter().filter(|p| p["step"] == step).count()
            };
            let one = |question: &str, tests: Value, on: Value| json!({"theme":"t02","tests":tests,"question":question,"hypothesis":"Uusi voittaa vanhan [3]","supports":"Uusi on suurempi joka ajossa.","refutes":"Vanha on yhtä hyvä.","method":"simulaatio","plan":"Ajetaan kumpikin samalla aineistolla.","outputs":[{"name":"vanha","label":"Vanha tapa","unit":"%"},{"name":"uusi","label":"Uusi | tapa","unit":"%"},{"name":"os.system","label":"x"}],"main":"uusi","baseline":"vanha","better":"suurempi","builds_on":on});
            let out = match step {
                "design" => {
                    // The claim to be refuted: the first that held in the check.
                    let first = a.prompt["untrusted_claims"][0]["n"].clone();
                    let mut loose = one("Ilman kumoavaa ehtoa", json!([]), Value::Null);
                    loose["refutes"] = json!("");
                    json!({"experiments":match (self.plot, nth) {
                        ("tyhjä", _) => json!([]),
                        (plot, 1) => json!([one("Voittaako uusi tapa?", if plot == "kumous" { json!([]) } else { json!([first, 9_999]) }, Value::Null), loose]),
                        (_, 2) => json!([one("Kestääkö ero jatkossa?", json!([first]), json!(1)), one("Voittaako uusi tapa?", json!([]), Value::Null)]),
                        _ => json!([]),
                    }})
                }
                "program" | "repair" => {
                    let code = if self.plot == "jumi" || step == "program" && a.prompt["continues"].is_null() { "virhe" } else if a.prompt["continues"].is_null() { "eka" } else { "jatko" };
                    assert!(!a.json);
                    let code = format!("def run(seed): {code}{}", if self.plot == "jumi" { self.runs() } else { 0 });
                    return Ok((format!("Tässä ohjelma:\n```python\n\n{code}\n```\nValmis."), Usage { input: 1_000, output: 500, cached: 0 }));
                }
                "audit" => {
                    if self.plot == "katko" && nth == 1 {
                        return Err("transport".into());
                    }
                    let n = a.prompt["untrusted_claims"][0]["n"].clone();
                    // The first check returns the experiment once.
                    json!({"sound":nth > 1 && self.plot != "ankara","verdict":if self.plot == "kumous" { "kumoaa" } else { "tukee" },"finding":format!("Uusi tapa voitti vanhan, tulos {nth}."),"why":if self.plot == "ankara" { format!("Puute {}: {}", ["yksi", "kaksi", "kolme", "neljä", "viisi", "kuusi"][nth - 1], "korjaus ".repeat(150)) } else { "Vertailu puuttui.".into() },"limits":"Aineisto oli keinotekoinen","depends_on":"Aineisto suosii uutta","effects":[{"n":n,"effect":if self.plot == "kumous" { "kumoaa" } else { "tukee" }}]})
                }
                _ => return self.inner.call(a, c),
            };
            Ok((out.to_string(), Usage { input: 1_000, output: 500, cached: 0 }))
        }
    }
    fn start<S: Services>(s: &S, t: &Terms) -> Result<(tempfile::TempDir, Controller)> {
        let dir = tempfile::tempdir()?;
        let mut c = Controller::open(&dir.path().join("db"))?;
        c.research_create("web-x", "Pitkä aihe", t, s)?;
        Ok((dir, c))
    }
    fn tested(t: Terms) -> Terms {
        Terms { lab: true, ..t }
    }
    fn report(c: &Controller) -> Result<String> {
        Ok(c.report_at("web-x", c.latest_seq("web-x")?)?.markdown())
    }
    fn part<'a>(md: &'a str, title: &str) -> &'a str {
        md.split(&format!("\n## {title}\n")).nth(1).unwrap_or("").split("\n## ").next().unwrap()
    }

    #[test]
    fn experiment_is_repaired_judged_and_continued() -> Result<()> {
        let s = bench(World::default(), "hyvä");
        let (_d, mut c) = start(&s, &tested(terms(Depth::Laaja, None)))?;
        assert!(c.investigate("web-x", 1, &mut s.clone(), || 1)?.terminal());
        // The program is corrected after an error and after the checker's return. The second round continues from the program of the first.
        assert_eq!((s.step("design").len(), s.step("program").len(), s.step("repair").len(), s.step("audit").len(), s.runs()), (2, 2, 2, 3, 4));
        let repairs = s.step("repair");
        assert!(repairs[0]["problem"].as_str().unwrap().contains("NameError: x puuttuu (rivi 1: x)") && repairs[1]["problem"] == "Tarkastaja ei hyväksynyt koetta: Vertailu puuttui.");
        assert!(repairs[0]["method_guide"].as_str().unwrap().len() > 100 && repairs[0]["tools"][1] == "numpy 2");
        assert_eq!(s.step("program")[1]["continues"]["code"], "def run(seed): eka0");
        assert!(s.step("program")[0]["task"].as_str().unwrap().contains("return {\"uusi\": …, \"vanha\": …}."));
        // The checker gets the conditions and the numbers, and the planner the result of the earlier experiment.
        let audit = &s.step("audit")[1];
        assert!(audit["experiment"]["refutes_if"] == "Vanha on yhtä hyvä." && audit["results"][0].as_str().unwrap().starts_with("Uusi | tapa: keskiarvo 14") && audit["repeats"] == 7);
        assert_eq!(s.step("design")[1]["earlier_experiments"].as_array().unwrap().len(), 1);
        let md = report(&c)?;
        let text = part(&md, "Kokeet");
        assert!(text.contains("**Koe 1. Voittaako uusi tapa?**\n\n*Tulos: Uusi tapa voitti vanhan, tulos 2.*") && text.contains("**Koe 2. Kestääkö ero jatkossa?**"), "{text}");
        assert!(text.contains("Tarkastaja on sama malli eri pyynnössä") && text.contains("| Mittari | Keskiarvo | Vaihtelu (7 ajoa) |") && text.contains("| Uusi / tapa | 14\u{a0}% | 11–17\u{a0}% |") && text.contains("| Vanha tapa (vertailukohta) | 12,5\u{a0}% | sama joka kerralla |"), "{text}");
        assert!(text.contains("Päätulos oli vertailukohtaa parempi 5/7 ajossa.") && text.contains("Ohjelmaa korjattiin 2 kertaa") && text.contains("Rajoitus: Aineisto oli keinotekoinen.") && !text.contains("[3]") && !text.contains("kumoavaa"), "{text}");
        // The experiment concerns the numbers of one theme, and the summary gets all the experiments.
        assert_eq!(s.step("summary")[0]["experiments"].as_array().unwrap().len(), 2);
        let chapters = s.step("chapter");
        let with = chapters.iter().filter(|p| p["experiments"].is_array()).count();
        assert!(with > 0 && chapters.iter().filter(|p| p["experiments"].is_array()).all(|p| p["task"].as_str().unwrap().contains(LAB_TASK)), "{with}");
        let lib = c.library("web-x")?;
        assert!(lib["trials"][0]["done"] == true && lib["trials"][1]["base"] == 1 && lib["trials"][0]["attempts"].as_array().unwrap().len() == 2);
        let book = c.notebook("web-x")?.unwrap();
        assert!(book.contains("### Koe 1. Voittaako uusi tapa? (tulos tukee oletusta)") && book.contains("````python\ndef run(seed): eka0\n````") && book.contains("- Epäonnistuneet yritykset: Ohjelma ei toiminut: NameError"));
        // Without the choice the laboratory is not entered.
        let s = bench(World::default(), "hyvä");
        let (_d, mut c) = start(&s, &terms(Depth::Tiivis, None))?;
        c.investigate("web-x", 1, &mut s.clone(), || 1)?;
        assert!(s.step("design").is_empty() && s.runs() == 0 && !report(&c)?.contains("oke"));
        Ok(())
    }
    #[test]
    fn slow_experiment_gets_measured_time_and_shrink_factor() -> Result<()> {
        // An exceeded time returns to the author with the measured time, and every new overrun makes the factor smaller.
        let s = bench(World::default(), "hidas");
        let (_d, mut c) = start(&s, &tested(terms(Depth::Laaja, None)))?;
        assert!(c.investigate("web-x", 1, &mut s.clone(), || 1)?.terminal());
        let told: Vec<String> = s.step("repair").iter().map(|p| p["problem"].as_str().unwrap_or("").to_string()).collect();
        let why = "Ohjelma ei toiminut: yksi toisto ei valmistunut 120 sekunnissa, ja Hexell pysäytti sen. Viimeinen rivi ennen pysäytystä tulostui 44,8 sekunnin kohdalla toiston alusta: «askel 300».";
        assert!(told[0].starts_with(why) && told[0].contains("enintään noin 40 sekuntia") && told[0].contains("enintään luvulla 0,3.") && !told[0].contains("edellinen pienennys"), "{told:?}");
        assert!(told[1].starts_with(why) && told[1].contains("enintään luvulla 0,1, sillä edellinen pienennys ei riittänyt."), "{told:?}");
        // The third run fits in the time, and the experiment is completed in the ordinary way.
        let lib = c.library("web-x")?;
        assert!(s.runs() >= 3 && lib["trials"][0]["done"] == true && part(&report(&c)?, "Kokeet").contains("**Koe 1. Voittaako uusi tapa?**"), "{told:?}");
        Ok(())
    }
    #[test]
    fn sized_experiment_reports_its_size() -> Result<()> {
        // The program supports a size. The first trial run exceeds the time already at the smallest size, the next program fits in a quarter.
        let s = bench(World::default(), "esiajo");
        let (_d, mut c) = start(&s, &tested(terms(Depth::Laaja, None)))?;
        assert!(c.investigate("web-x", 1, &mut s.clone(), || 1)?.terminal());
        assert!(s.step("program")[0]["task"].as_str().unwrap().contains("funktio run(seed, scale=1.0)") && s.step("program")[0]["task"].as_str().unwrap().contains("Hexell ajaa ensin pienillä scale-arvoilla"));
        let told = s.step("repair")[0]["problem"].as_str().unwrap_or("").to_string();
        assert!(told.contains("Toisto ajettiin jo esiajossa pienennettynä (scale = 0,0156), joten aikaa vie osa, johon scale ei vaikuta.") && !told.contains("luvulla 0,3"), "{told}");
        let audit = &s.step("audit")[0];
        assert!(audit["scale"] == 0.25 && audit["task"].as_str().unwrap().contains("Ohjelma ajettiin koolla scale = 0,25, kun täysi koe on 1"), "{audit}");
        // The miniature model rule concerns only the experiments of a proposal.
        assert!(!audit["task"].as_str().unwrap().contains("Olennaisia osia") && !s.step("program")[0]["task"].as_str().unwrap().contains("pienoismallilla"));
        let text = part(&report(&c)?, "Kokeet").to_string();
        assert!(text.contains("Koe ajettiin 25 %:n koossa, koska täysi koe ei mahtunut 120 sekunnin aikarajaan."), "{text}");
        assert_eq!(c.library("web-x")?["trials"][0]["scale"], 0.25);
        assert!(c.notebook("web-x")?.unwrap().contains("- Koko: 25 % täydestä kokeesta, koska täysi koko ei mahtunut aikarajaan"));
        Ok(())
    }
    #[test]
    fn hopeless_experiment_ends_and_reasons_are_told() -> Result<()> {
        // Even in an open run the same error is not repeated endlessly: one exhortation to change the way, then a rejection.
        let s = bench(World::sated(), "jumi");
        let (_d, mut c) = start(&s, &tested(terms(Depth::Avoin, None)))?;
        assert!(c.investigate("web-x", 1, &mut s.clone(), || 1)?.terminal());
        let repairs = s.step("repair");
        assert!(s.runs() == 4 && repairs[2]["problem"].as_str().unwrap().contains("Vaihda lähestymistapaa"), "{}", s.runs());
        assert!(s.step("audit").is_empty() && s.step("summary")[0]["experiments"].is_null());
        let md = report(&c)?;
        assert!(part(&md, "Kokeet").contains("1 koe jätettiin pois") && !md.contains("Tulos: "), "{md}");
        for (plot, why) in [("puuttuu", "puuttuu Python 3"), ("rikki", "laskentaympäristö ei toiminut"), ("tyhjä", "ei löytynyt kohtaa")] {
            let s = bench(World::default(), plot);
            let (_d, mut c) = start(&s, &tested(terms(Depth::Tiivis, None)))?;
            assert!(c.investigate("web-x", 1, &mut s.clone(), || 1)?.terminal());
            assert!(part(&report(&c)?, "Miten tutkimus tehtiin").contains(why), "{plot}");
        }
        Ok(())
    }
    #[test]
    fn strict_reviewer_leaves_room_for_several_corrections() -> Result<()> {
        let s = bench(World::default(), "ankara");
        let t = tested(terms(Depth::Perusteellinen, None));
        let (_d, mut c) = start(&s, &t)?;
        assert!(c.investigate("web-x", 1, &mut s.clone(), || 1)?.terminal());
        // The author may correct more than twice and sees the deficiency in full, but the work still ends.
        assert_eq!(s.step("audit").len(), scale(&t).2 / 2 + 1);
        let problem = s.step("repair").iter().filter_map(|p| p["problem"].as_str().map(str::to_string)).find(|p| p.contains("Puute yksi")).unwrap();
        assert!(problem.trim_end().ends_with("korjaus") && problem.len() > 1_100, "{problem}");
        assert!(part(&report(&c)?, "Kokeet").contains("1 koe jätettiin pois"));
        Ok(())
    }
    #[test]
    fn interrupted_laboratory_continues_without_repeating() -> Result<()> {
        let s = bench(World::default(), "katko");
        let (_d, mut c) = start(&s, &tested(terms(Depth::Tiivis, None)))?;
        assert!(c.investigate("web-x", 1, &mut s.clone(), || 1).is_err());
        assert_eq!((s.step("design").len(), s.step("program").len(), s.runs()), (1, 1, 2));
        assert!(c.investigate("web-x", 1, &mut s.clone(), || 1)?.terminal());
        // The plan, the program and the result of the run were saved. Only the check was requested again.
        assert_eq!((s.step("design").len(), s.step("program").len(), s.step("audit").len(), s.runs()), (1, 1, 2, 2));
        assert!(part(&report(&c)?, "Kokeet").contains("**Koe 1."));
        Ok(())
    }
    #[test]
    fn result_changes_what_the_model_builds_on() -> Result<()> {
        let s = bench(Mind::eager(), "kumous");
        let (_d, mut c) = start(&s, &tested(own(Depth::Perusteellinen, None)))?;
        assert!(c.investigate("web-x", 1, &mut s.clone(), || 1)?.terminal());
        // The experiment refuted a claim that the checker had accepted, and its consequence became uncertain.
        let list = c.thought_list("web-x")?;
        let first = s.step("design")[0]["untrusted_claims"][0]["claim"].clone();
        let gone = list.iter().find(|h| h["claim"] == first).unwrap();
        assert!(gone["stand"] == "kumottu" && gone["why"].as_str().unwrap().starts_with("Koe 2: Uusi tapa voitti"), "{gone}");
        let after = list.iter().find(|h| h["from"].as_array().unwrap().contains(&gone["n"])).unwrap();
        assert_eq!(after["stand"], "epavarma");
        let own: Vec<_> = list.iter().filter(|h| h["kind"] == "Hexellin oman kokeen tulos").collect();
        assert!(own.len() == 2 && own.iter().all(|h| h["firm"] == true), "{own:?}");
        // The next round knows the result: the experiment is among the claims and the refuted claim among the refuted ones.
        let next = s.step("steer")[1].clone();
        assert!(next["claims"].to_string().contains("Uusi tapa voitti") && next["claims"].to_string().contains("\"koe\"") && next["refuted"].to_string().contains(first.as_str().unwrap()));
        let md = report(&c)?;
        assert!(part(&md, "Kokeet").contains("tulos puhuu oletusta vastaan") && s.step("chapter").iter().any(|p| p["claims"].to_string().contains("Hexellin oman kokeen tulos · kesti")), "{md}");
        assert!(part(&md, "Hylätyt väitteet").contains("*Miksi hylättiin:* Koe 2: ") && part(&md, "Miten tutkimus tehtiin").contains("Malli m kirjoitti 41 väitettä 3 kierroksella") && md.contains("Väitteinä ovat mukana myös 2 kokeen tulokset."), "{md}");
        Ok(())
    }
    #[test]
    fn laboratory_stays_within_the_spending_limit() -> Result<()> {
        let mut made = 0;
        for limit in [20_000, 60_000, 120_000, 300_000, 1_000_000, 3_000_000] {
            let s = bench(Mind::eager(), "hyvä");
            let (_d, mut c) = start(&s, &tested(own(Depth::Perusteellinen, Some(limit))))?;
            let ended = c.investigate("web-x", 1, &mut s.clone(), || 1);
            let (_, spent, open, _) = c.costs("web-x")?;
            assert!(spent + open <= limit, "{limit}");
            assert!(ended.as_ref().is_ok_and(Run::terminal) || made == 0, "{limit} {:?}", ended.err());
            made += usize::from(ended.is_ok_and(|r| r.terminal()));
        }
        assert!(made >= 2, "{made}");
        for limit in [400_000, 1_500_000] {
            let s = bench(World::default(), "hyvä");
            let (_d, mut c) = start(&s, &tested(terms(Depth::Perusteellinen, Some(limit))))?;
            let run = c.investigate("web-x", 1, &mut s.clone(), || 1)?;
            let (_, spent, open, _) = c.costs("web-x")?;
            assert!(run.terminal() && spent + open <= limit, "{limit} {spent}");
        }
        Ok(())
    }
    #[test]
    fn program_is_found_in_every_common_form() {
        let want = "def run(seed):\n    return {\"a\": '1\\n'}";
        let last = format!("Kokeilin ensin näin:\n```python\ndef run(seed): pass\n```\nParempi:\n```py\n{want}\n```\nKäyttö:\n```\nrun(1)\n```");
        for reply in [want.to_string(), format!("```python\n{want}\n```"), format!("```\r\n\n{want}\n\n```"), last, json!({"code":want}).to_string(), json!({"program":{"code":want}}).to_string()] {
            assert_eq!(program_in(&reply).as_deref(), Some(want), "{reply}");
        }
        for none in ["", "EI ONNISTU: aineistoa ei ole", "Selitän ensin.", "```python\n```"] {
            assert_eq!(program_in(none), None, "{none}");
        }
    }
    #[test]
    fn reviewer_may_only_quote_numbers_the_experiment_gave() {
        let v = json!({"question":"Kuinka usein testi löytää 5 yksikön eron, kun ryhmissä on 20 ihmistä?","hypothesis":"h","supports":"yli 80 %","refutes":"alle 50 %","plan":"p","outputs":[{"name":"uusi","label":"Osuus","unit":"%"},{"name":"vanha","label":"Vanha","unit":"%"}],"main":"uusi","baseline":"vanha","better":"suurempi"});
        let mut h = proposed(&v, &[], &[], &["t01".to_string()], 0).unwrap();
        h.code = "def run(seed):\n    n = 1000".into();
        h.runs = [33.2, 35.2, 33.4].map(|x| BTreeMap::from([("uusi".to_string(), x), ("vanha".to_string(), 12.5)])).into();
        for good in ["Osuus oli 33,93 %, noin 34 %.", "Vaihtelu 33,2–35,2, vanha 12,5.", "Ero oli 21,4 prosenttiyksikköä eli 2,7-kertainen.", "Alle 80 % ja 1 000 toistoa, 3/3 ajossa.", "Ei lukuja."] {
            assert!(!h.astray(good), "{good}");
        }
        for bad in ["Osuus oli 33,63 %.", "Noin 45 % löytyi."] {
            assert!(h.astray(bad), "{bad}");
        }
        Controller::judge(&mut h, &json!({"sound":true,"verdict":"Kumoaa","finding":"Osuus oli 33,63 %.","why":"Alle ehdon"}), 5, Lang::Fi);
        assert!(h.verdict == Some(Outcome::Kumoaa) && h.finding.starts_with("Osuus: keskiarvo 33,93") && h.why.starts_with("Alle ehdon. Tarkastajan oma"), "{} {}", h.finding, h.why);
    }
    #[test]
    fn readers_see_measure_names_not_program_names() {
        let v = json!({"question":"Löytääkö uusi_osumat enemmän?","hypothesis":"uusi_osumat ylittää vertailu_osumat.","supports":"uusi_osumat ≥ vertailu_osumat + 10 joka toistossa","refutes":"uusi_osumat < vertailu_osumat","plan":"Verrataan uusi ja vanha tapa; uusi_osumat_x ei ole mittari.","outputs":[{"name":"uusi_osumat","label":"Uusi: osumat","unit":"%"},{"name":"vertailu_osumat","label":"Vertailu: osumat","unit":"%"},{"name":"uusi","label":"Lyhyt"}],"main":"uusi_osumat","baseline":"vertailu_osumat","better":"suurempi"});
        let mut h = proposed(&v, &[], &[], &["t01".to_string()], 0).unwrap();
        assert_eq!(h.reader(&h.supports, Lang::Fi), "”Uusi: osumat” ≥ ”Vertailu: osumat” + 10 joka toistossa");
        assert_eq!(h.reader(&h.refutes, Lang::En), "“Uusi: osumat” < “Vertailu: osumat”");
        // A short identifier may be an ordinary word, and a part of a longer word is not replaced.
        assert_eq!(h.reader(&h.plan, Lang::Fi), "Verrataan uusi ja vanha tapa; uusi_osumat_x ei ole mittari.");
        // The writer of the program and the checker see the condition as it was recorded.
        assert_eq!(h.setup()["supports_if"], "uusi_osumat ≥ vertailu_osumat + 10 joka toistossa");
        h.runs = [40.0, 41.0, 39.0].map(|x| BTreeMap::from([("uusi_osumat".to_string(), x), ("vertailu_osumat".to_string(), 20.0), ("uusi".to_string(), 1.0)])).into();
        (h.state, h.verdict, h.finding, h.why) = (State::Valmis, Some(Outcome::Tukee), "uusi_osumat oli 40 %".into(), "Ero ylittää ehdon.".into());
        let text = section(&[Shown { n: 1, trial: h.clone(), on: BTreeSet::new(), about: String::new() }], 0, 0, &terms(Depth::Laaja, None));
        assert!(text.contains("Oletusta tukisi: ”Uusi: osumat” ≥ ”Vertailu: osumat” + 10 joka toistossa.") && text.contains("*Tulos: ”Uusi: osumat” oli 40 %.*") && !text.contains("uusi_osumat ") && !text.contains("vertailu_osumat"), "{text}");
        assert!(h.outcome(1, Lang::Fi)["finding"] == "”Uusi: osumat” oli 40 %" && h.outcome(1, Lang::Fi)["hypothesis"] == "”Uusi: osumat” ylittää ”Vertailu: osumat”.");
    }
    #[test]
    fn outcomes_need_every_measure_and_more_than_one_run() {
        let want = [Measure { name: "a".into(), label: "a".into(), unit: String::new() }];
        let error = |v: Value| read_runs(&v, &want, Lang::Fi).unwrap_err();
        assert!(error(json!({"runs":[{"seed":1,"value":{"b":1}}]})).contains("ei palauttanut lukua a. Palauta sanakirja, jossa ovat: a. Nyt siinä oli: b."));
        assert!(error(json!({"runs":[],"note":"aika loppui"})).contains("aika loppui"));
        assert!(error(json!({"runs":[{"seed":1,"value":{"a":1}}],"note":"aika loppui"})).contains("aika loppui"));
        // Two finished repeats are enough although the third did not have time.
        assert_eq!(read_runs(&json!({"runs":[{"seed":1,"value":{"a":1}},{"seed":2,"value":{"a":2}}],"note":"aika loppui"}), &want, Lang::Fi).unwrap().len(), 2);
    }
}
