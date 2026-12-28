//! The calculation stage. The model suggests calculations that are not ready-made in the sources. The program makes sure that
//! the input numbers are in the sources, runs the code in isolation and accepts the result only when another model has
//! written the same calculation itself and the results match.
//!
//! The input data, the way of calculating, the code and the result stay in the working memory, not the model's own reasoning.
use super::*;

pub(super) const CALCULATOR: &str = concat!("Olet kokenut tutkija ja tilastotieteilijä. Lasket lähteiden luvuista asioita, joita lähteet eivät itse kerro. Et keksi lukuja: jokainen lähtöluku tulee lähteestä tai on avoimesti merkitty oletus. Et yhdistä lukuja, jotka eivät ole vertailukelpoisia. Kirjoita selitykset suomeksi. Vastaa yhtenä JSON-objektina.", plain!(fi));
pub(super) const CALCULATOR_EN: &str = concat!("You are an experienced researcher and statistician. From the figures in the sources you calculate things the sources do not say themselves. You do not invent figures: every input figure comes from a source or is openly marked as an assumption. You do not combine figures that are not comparable. Write the explanations in English. Answer with one JSON object.", plain!(en));
pub(super) const AUDITOR: &str = concat!("Olet riippumaton tilastotieteilijä, joka tarkistaa toisen tutkijan laskelman tekemällä sen itse alusta asti. Et hyväksy laskutapaa, joka vertaa eri asioita tai antaa harhaanjohtavan tuloksen. Vastaa suomeksi yhtenä JSON-objektina.", plain!(fi));
pub(super) const AUDITOR_EN: &str = concat!("You are an independent statistician who checks another researcher's calculation by doing it from scratch. You do not accept a method that compares different things or gives a misleading result. Answer in English with one JSON object.", plain!(en));
const CODE: &str = "Python 3, vain vakiokirjasto (esim. math, statistics, random, fractions). Funktio calculate(v) saa sanakirjan v, jossa lähtöarvot ovat nimillään, ja palauttaa sanakirjan, jossa on jokaisen outputs-kohdan name ja sen arvo lukuna. Lue luvut aina v:stä, älä kirjoita niitä koodiin. Muunna yksiköt koodissa. Ei tulostusta, tiedostoja eikä verkkoa. Satunnaisluvut on siemennetty valmiiksi.";
const CODE_EN: &str = "Python 3, standard library only (e.g. math, statistics, random, fractions). The function calculate(v) receives a dictionary v that holds the input values by name, and returns a dictionary with the name of every item in outputs and its value as a number. Always read the figures from v, do not write them into the code. Convert units in the code. No printing, files or network. Random numbers are already seeded.";
/// The addition to the instruction for the writer.
pub(super) const SUMS_TASK: &str = " calculations-kohdat ovat Hexellin omia laskelmia lähteiden luvuista. Käytä niitä, kun ne auttavat lukijaa: sano, että kyse on Hexellin laskelmasta, ja mainitse sen numero kentästä calculation, mihin lähteisiin sources [n] ja oletuksiin se nojaa ja miten tulos muuttuu, jos oletus muuttuu. Älä esitä tulosta lähteen omana tuloksena äläkä laske itse uusia lukuja.";
pub(super) const SUMS_TASK_EN: &str = " The calculations are Hexell's own, made from the figures in the sources. Use them when they help the reader: say that it is Hexell's calculation and give its number from the field calculation, which sources [n] and assumptions it rests on and how the result changes if an assumption changes. Do not present the result as the source's own and do not calculate new figures yourself.";
/// The same without sources: the input numbers are the model's own.
pub(super) const OWN_SUMS_TASK: &str = " calculations-kohdat on ajettu ohjelmalla mallin omista luvuista ja oletuksista. Käytä niitä, kun ne auttavat lukijaa: mainitse laskelman numero kentästä calculation, väitteet sources [n], oletukset ja se, miten tulos muuttuu, jos oletus muuttuu. Sano, ettei lähtölukuja ole tarkistettu lähteistä. Älä laske itse uusia lukuja.";
pub(super) const OWN_SUMS_TASK_EN: &str = " The calculations were run by a program on the model's own figures and assumptions. Use them when they help the reader: mention the number of the calculation from the field calculation, the claims in sources [n], the assumptions and how the result changes if an assumption changes. Say that the input figures have not been checked against sources. Do not calculate new figures yourself.";

#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Given {
    name: String,
    label: String,
    value: f64,
    #[serde(default)]
    unit: String,
    /// The position of the note in the list `Controller::notes`, which only grows.
    note: usize,
}
#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Guess {
    name: String,
    label: String,
    value: f64,
    low: f64,
    high: f64,
    #[serde(default)]
    unit: String,
    why: String,
}
#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Output {
    name: String,
    label: String,
    #[serde(default)]
    unit: String,
}
#[derive(Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
enum State {
    /// Suggested or to be corrected. Stays here if the money or the connection runs out midway.
    Kesken,
    Valmis,
    Hylatty,
}
#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Sum {
    question: String,
    method: String,
    caveat: String,
    inputs: Vec<Given>,
    guesses: Vec<Guess>,
    outputs: Vec<Output>,
    code: String,
    state: State,
    /// Has the model already been allowed to correct the calculation once.
    mended: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    problem: Option<String>,
    /// The results in the same order as `outputs`.
    #[serde(default)]
    result: Vec<f64>,
    /// The first result at the lower and upper limit of each assumption.
    #[serde(default)]
    swing: Vec<(f64, f64)>,
}
/// A confirmed calculation for the report: the source numbers are the report's own.
pub(super) struct Counted {
    pub n: usize,
    sum: Sum,
    from: Vec<usize>,
    on: BTreeSet<(String, u64, String)>,
}

/// A number in the manner of the study's language: 1 234,5 or 1,234.5. Of a result a sensible precision is shown, of an input number all the digits.
pub(super) fn shown(x: f64, exact: bool, l: Lang) -> String {
    let size = x.abs();
    let places = match size {
        _ if exact || size == 0.0 => None,
        v if v >= 1_000.0 => Some(0),
        v if v >= 100.0 => Some(1),
        v if v >= 1.0 => Some(2),
        v => Some((2 - v.log10().floor() as i32).clamp(2, 9) as usize),
    };
    let text = places.map_or_else(|| format!("{x}"), |p| format!("{x:.p$}"));
    let (whole, part) = text.split_once('.').unwrap_or((&text, ""));
    let part = part.trim_end_matches('0');
    let (sign, digits) = whole.strip_prefix('-').map_or(("", whole), |d| ("−", d));
    // A year or another four-digit input number stays together.
    let mut out = String::from(sign);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 && (digits.len() > 4 || !exact) {
            out.push(l.pick('\u{a0}', ','));
        }
        out.push(c);
    }
    if !part.is_empty() {
        out.push(l.pick(',', '.'));
        out.push_str(part);
    }
    if out == "−0" { "0".into() } else { out }
}
pub(super) fn with_unit(x: f64, unit: &str, exact: bool, l: Lang) -> String {
    if unit == "%" && l == Lang::En {
        return format!("{}%", shown(x, exact, l));
    }
    if unit.is_empty() { shown(x, exact, l) } else { format!("{}\u{a0}{unit}", shown(x, exact, l)) }
}
/// The numbers of a text. For an ambiguous notation (39,000) both readings are given.
/// A digit written attached to a letter (B12) is not a quantity.
pub(super) fn numbers_in(text: &str) -> Vec<f64> {
    readings(text).concat()
}
/// Every number of the text as its own item, which has its possible readings.
pub(super) fn readings(text: &str) -> Vec<Vec<f64>> {
    let c: Vec<char> = text.chars().collect();
    let digit = |i: usize| c.get(i).is_some_and(char::is_ascii_digit);
    let group = |i: usize| digit(i) && digit(i + 1) && digit(i + 2) && !digit(i + 3);
    let mut out = vec![];
    let mut i = 0;
    while i < c.len() {
        if !digit(i) {
            i += 1;
            continue;
        }
        let glued = i > 0 && c[i - 1].is_alphabetic();
        let start = i;
        while digit(i) {
            i += 1;
        }
        let mut plain: String = c[start..i].iter().collect();
        // Groups of thousands with spaces: 39 000.
        if plain.len() <= 3 && !plain.starts_with('0') {
            while c.get(i).is_some_and(|v| matches!(v, ' ' | '\u{a0}' | '\u{202f}' | '\u{2009}' | '\'' | '’')) && group(i + 1) {
                plain.extend(&c[i + 1..i + 4]);
                i += 4;
            }
        }
        // Points and commas: 1,5 · 1.234 · 1,234,567.8
        let mut marks: Vec<(char, String)> = vec![];
        while c.get(i).is_some_and(|v| matches!(v, '.' | ',')) && digit(i + 1) {
            let mark = c[i];
            let from = i + 1;
            i = from;
            while digit(i) {
                i += 1;
            }
            marks.push((mark, c[from..i].iter().collect()));
        }
        if glued {
            continue;
        }
        let mut one: Vec<f64> = vec![];
        let mut add = |s: String| one.extend(s.parse::<f64>().ok());
        let thousands = |m: &[(char, String)]| plain.len() <= 3 && !plain.starts_with('0') && m.iter().all(|(v, d)| *v == m[0].0 && d.len() == 3);
        let joined = |m: &[(char, String)]| m.iter().fold(plain.clone(), |a, (_, d)| a + d);
        match marks.split_last() {
            None => add(plain.clone()),
            Some((last, [])) => {
                add(format!("{plain}.{}", last.1));
                if thousands(&marks) {
                    add(joined(&marks));
                }
            }
            Some((last, rest)) => {
                if thousands(&marks) {
                    add(joined(&marks));
                } else if thousands(rest) && last.0 != rest[0].0 {
                    add(format!("{}.{}", joined(rest), last.1));
                } else {
                    // A date or version number: the parts are numbers of their own.
                    add(plain.clone());
                    marks.iter().for_each(|(_, d)| add(d.clone()));
                }
            }
        }
        out.push(one);
    }
    out
}
fn same(a: f64, b: f64, slack: f64) -> bool {
    (a - b).abs() <= slack * a.abs().max(b.abs()) + 1e-12
}
/// The numbers of a note: from the passage of the source and the claim checked from it.
fn figures(n: &Note) -> Vec<f64> {
    let mut out = numbers_in(&n.quote);
    out.extend(numbers_in(&n.claim));
    out
}
/// The numbers written into the code that it is good for the reader to see. Strings and comments are not calculation.
pub(super) fn constants(code: &str) -> Vec<f64> {
    let mut bare = String::new();
    let mut quote: Option<char> = None;
    for line in code.lines() {
        let mut prev = ' ';
        for c in line.chars() {
            match quote {
                Some(q) => {
                    if c == q && prev != '\\' {
                        quote = None;
                    }
                }
                None if c == '#' => break,
                None if c == '"' || c == '\'' => quote = Some(c),
                None => bare.push(if c == '_' && prev.is_ascii_digit() { continue } else if c == ',' { ' ' } else { c }),
            }
            prev = c;
        }
        // A text in triple quotation marks seldom continues over a line in a calculation; a single one never does.
        quote = None;
        bare.push('\n');
    }
    let mut out: Vec<f64> = vec![];
    for w in bare.split(|c: char| !(c.is_alphanumeric() || c == '.' || c == '_')) {
        if let Some(x) = w.parse::<f64>().ok().filter(|x| w.starts_with(|c: char| c.is_ascii_digit() || c == '.') && ![0.0, 1.0, 2.0, 100.0].contains(x)) {
            if !out.contains(&x) {
                out.push(x)
            }
        }
    }
    out
}
pub(super) fn code_of(v: &Value) -> String {
    match v {
        Value::Array(lines) => lines.iter().filter_map(Value::as_str).collect::<Vec<_>>().join("\n"),
        v => v.as_str().unwrap_or("").trim_matches('`').trim_start_matches("python").to_string(),
    }
}
/// The model's suggestion. `None` if it lacks the question, the way of calculating or the code.
fn proposed(v: &Value) -> Option<Sum> {
    let plain = |v: &Value, n: usize| text(v).map(|c| clip(&cites(&c, |_| None), n));
    let name = |v: &Value| v["name"].as_str().unwrap_or("").trim().to_string();
    let label = |v: &Value| plain(&v["label"], 160).unwrap_or_else(|| name(v));
    let unit = |v: &Value| plain(&v["unit"], 30).unwrap_or_default();
    let list = |key: &str| v[key].as_array().cloned().unwrap_or_default();
    let nan = |v: &Value| v.as_f64().unwrap_or(f64::NAN);
    let code = code_of(&v["code"]);
    if code.trim().is_empty() {
        return None;
    }
    Some(Sum {
        question: plain(&v["question"], 300)?,
        method: plain(&v["method"], 900)?,
        caveat: plain(&v["caveat"], 500).unwrap_or_default(),
        inputs: list("inputs").iter().map(|i| Given { name: name(i), label: label(i), value: nan(&i["value"]), unit: unit(i), note: i["note"].as_u64().map_or(usize::MAX, |n| n as usize) }).collect(),
        guesses: list("assumptions").iter().map(|a| Guess { name: name(a), label: label(a), value: nan(&a["value"]), low: nan(&a["low"]), high: nan(&a["high"]), unit: unit(a), why: plain(&a["why"], 300).unwrap_or_default() }).collect(),
        outputs: list("outputs").iter().map(|o| Output { name: name(o), label: label(o), unit: unit(o) }).collect(),
        code,
        state: State::Kesken,
        mended: false,
        problem: None,
        result: vec![],
        swing: vec![],
    })
}
impl Sum {
    /// The conditions that the program checks before anything is run.
    /// Without sources (`own`) a calculation may be based on mere assumptions, for example in a simulation.
    fn flaw(&self, notes: &[Note], live: &[usize], own: bool, l: Lang) -> Option<String> {
        let mut names = BTreeSet::new();
        for n in self.inputs.iter().map(|i| &i.name).chain(self.guesses.iter().map(|g| &g.name)) {
            let good = n.starts_with(|c: char| c.is_ascii_alphabetic()) && n.len() <= 40 && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
            if !good || !names.insert(n) {
                return Some(say!(l, "Lähtöarvon nimi {n:?} ei kelpaa tai toistuu. Käytä kirjaimia a–z, numeroita ja alaviivaa.", "The input name {n:?} is not valid or is repeated. Use the letters a–z, digits and underscores."));
            }
        }
        if self.inputs.is_empty() && !(own && !self.guesses.is_empty()) || self.inputs.len() > 40 || self.guesses.len() > 6 {
            return Some(l.pick("Laskelma tarvitsee 1–40 lähteestä otettua lukua (inputs) ja enintään 6 oletusta (assumptions).", "A calculation needs 1–40 figures taken from the sources (inputs) and at most 6 assumptions (assumptions).").into());
        }
        for i in &self.inputs {
            let Some(n) = Some(i.note).filter(|n| live.contains(n)).and_then(|n| notes.get(n)) else {
                return Some(say!(l, "Luvun {} muistiinpanoa {} ei ole aineistossa.", "The note {1} for the figure {0} is not in the material.", i.name, i.note));
            };
            if !figures(n).iter().any(|v| same(*v, i.value.abs(), 1e-9)) {
                return Some(say!(l, "Lukua {} ({}) ei ole muistiinpanossa {}. Anna luku täsmälleen niin kuin lähde sen kertoo tai siirrä se oletuksiin.", "The figure {} ({}) is not in note {}. Give the figure exactly as the source states it or move it to the assumptions.", i.value, i.name, i.note));
            }
        }
        for g in &self.guesses {
            if !(g.low <= g.value && g.value <= g.high && g.low < g.high && g.low.is_finite() && g.high.is_finite()) || g.why.is_empty() {
                return Some(say!(l, "Oletukselle {} pitää antaa value, sitä pienempi tai yhtä suuri low, suurempi tai yhtä suuri high ja perustelu why.", "The assumption {} needs a value, a low that is smaller or equal, a high that is larger or equal, and a reason in why.", g.name));
            }
        }
        let outputs: BTreeSet<_> = self.outputs.iter().map(|o| &o.name).collect();
        if outputs.is_empty() || outputs.len() != self.outputs.len() || outputs.len() > 6 || outputs.iter().any(|n| n.is_empty()) {
            return Some(l.pick("Laskelmalla pitää olla 1–6 erinimistä tulosta (outputs).", "A calculation must have 1–6 results with different names (outputs).").into());
        }
        (self.code.len() > 12_000).then(|| l.pick("Koodi on liian pitkä.", "The code is too long.").into())
    }
    /// The base case twice and every assumption in turn at its lower and upper limit.
    fn cases(&self) -> Vec<Value> {
        let base: serde_json::Map<String, Value> = self.inputs.iter().map(|i| (i.name.clone(), json!(i.value))).chain(self.guesses.iter().map(|g| (g.name.clone(), json!(g.value)))).collect();
        let mut out = vec![Value::Object(base.clone()); 2];
        for g in &self.guesses {
            for x in [g.low, g.high] {
                let mut v = base.clone();
                v.insert(g.name.clone(), json!(x));
                out.push(Value::Object(v));
            }
        }
        out
    }
    /// The results of the run by case, if every case gave all the results and the base case was repeated the same.
    fn table(&self, replies: &[Value], l: Lang) -> std::result::Result<Vec<Vec<f64>>, String> {
        let mut out = vec![];
        for (k, r) in replies.iter().enumerate() {
            let case = if k < 2 { String::new() } else { say!(l, " (oletus {} rajalla)", " (assumption {} at its limit)", self.guesses[(k - 2) / 2].name) };
            if let Some(e) = r["error"].as_str() {
                return Err(say!(l, "Koodi ei toiminut{case}: {}", "The code did not work{case}: {}", clip(e, 400)));
            }
            let row: Option<Vec<f64>> = self.outputs.iter().map(|o| r["value"][&o.name].as_f64()).collect();
            out.push(row.ok_or_else(|| say!(l, "Koodi ei palauttanut kaikkia tuloksia{case}: {}", "The code did not return all results{case}: {}", self.outputs.iter().map(|o| o.name.as_str()).collect::<Vec<_>>().join(", ")))?);
        }
        if out.len() != self.guesses.len() * 2 + 2 || out[0] != out[1] {
            return Err(l.pick("Sama lasku antoi eri tuloksen eri ajoilla.", "The same calculation gave a different result on different runs.").into());
        }
        Ok(out)
    }
    /// The results in words, the first is the main result of the calculation.
    fn results(&self, l: Lang) -> Vec<String> {
        self.outputs.iter().zip(&self.result).map(|(o, x)| format!("{}: {}", o.label, with_unit(*x, &o.unit, false, l))).collect()
    }
    fn ranges(&self, l: Lang) -> Vec<String> {
        let Some(main) = self.outputs.first() else { return vec![] };
        self.guesses
            .iter()
            .zip(&self.swing)
            .map(|(g, (a, b))| say!(l, "Jos {} on {}–{}, {} on {}–{}.", "If {} is {}–{}, {} is {}–{}.", g.label, shown(g.low, true, l), with_unit(g.high, &g.unit, true, l), main.label, shown(a.min(*b), false, l), with_unit(a.max(*b), &main.unit, false, l)))
            .collect()
    }
}
impl Counted {
    pub fn touches(&self, notes: &[&Note]) -> bool {
        notes.iter().any(|n| self.on.contains(&inquiry::mark(n)))
    }
    pub fn brief(&self, l: Lang) -> Value {
        let s = &self.sum;
        let guesses: Vec<_> = s.guesses.iter().map(|g| format!("{}: {} ({}–{}). {}", g.label, with_unit(g.value, &g.unit, true, l), shown(g.low, true, l), shown(g.high, true, l), g.why)).collect();
        json!({"calculation":self.n,"question":s.question,"results":s.results(l),"method":s.method,"sources":self.from,"assumptions":guesses,"sensitivity":s.ranges(l),"limits":s.caveat})
    }
}
/// The section of the report. The source numbers are still the same as the writer has.
pub(super) fn section(list: &[Counted], dropped: usize, waiting: usize, own: bool, l: Lang) -> String {
    if list.is_empty() && dropped + waiting == 0 {
        return String::new();
    }
    let safe = |s: &str| s.replace('<', "&lt;").replace("![", "[");
    let cell = |s: &str| safe(s).replace('|', "/").replace('\n', " ");
    let mut out = String::from(l.pick("\n## Laskelmat\n", "\n## Calculations\n"));
    if !list.is_empty() {
        out.push_str(if own {
            l.pick("\nHexell ajoi nämä laskelmat ohjelmalla, ja kaksi erikseen kirjoitettua ohjelmaa antoi saman tuloksen. Lähtöluvut ovat mallin omia väitteitä ja oletuksia, eikä niitä ole tarkistettu lähteistä.\n", "\nHexell ran these calculations with a program, and two separately written programs gave the same result. The input figures are the model's own claims and assumptions and have not been checked against sources.\n")
        } else {
            l.pick("\nNämä ovat Hexellin omia laskelmia, eivät lähteiden tuloksia. Ohjelma varmisti, että lähtöluvut löytyvät lähteistä kootuista muistiinpanoista, ja kaksi erikseen kirjoitettua ohjelmaa antoi saman tuloksen. Se ei takaa, että laskutapa tai oletukset sopivat juuri sinun tilanteeseesi.\n", "\nThese are Hexell's own calculations, not results from the sources. The program made sure that the input figures appear in the notes collected from the sources, and two separately written programs gave the same result. That does not guarantee that the method or the assumptions suit your particular situation.\n")
        });
    }
    for h in list {
        let s = &h.sum;
        let results = s.results(l);
        out.push_str(&say!(l, "\n**Laskelma {}. {}**\n\n*Tulos: {}.*", "\n**Calculation {}. {}**\n\n*Result: {}.*", h.n, safe(&s.question), safe(&results[0])));
        for r in &results[1..] {
            out.push_str(&format!(" {}.", safe(r)));
        }
        out.push_str(l.pick("\n\n| Lähtötieto | Arvo | Peruste |\n|---|---|---|\n", "\n\n| Input | Value | Basis |\n|---|---|---|\n"));
        for (i, from) in s.inputs.iter().zip(&h.from) {
            out.push_str(&format!("| {} | {} | [{from}] |\n", cell(&i.label), cell(&with_unit(i.value, &i.unit, true, l))));
        }
        for g in &s.guesses {
            out.push_str(&say!(l, "| {} | {} | Hexellin oletus: {} |\n", "| {} | {} | Hexell's assumption: {} |\n", cell(&g.label), cell(&with_unit(g.value, &g.unit, true, l)), cell(&g.why)));
        }
        let known = constants(&s.code);
        out.push_str(&say!(l, "\nLaskutapa: {}", "\nMethod: {}", safe(&s.method)));
        if !known.is_empty() {
            out.push_str(&say!(l, " Koodin muut luvut: {}.", " Other figures in the code: {}.", known.iter().map(|x| shown(*x, true, l)).collect::<Vec<_>>().join("; ")));
        }
        out.push('\n');
        if !s.guesses.is_empty() {
            out.push_str(&say!(l, "\nHerkkyys: {}\n", "\nSensitivity: {}\n", safe(&s.ranges(l).join(" "))));
        }
        if !s.caveat.is_empty() {
            out.push_str(&say!(l, "\nRajoitus: {}\n", "\nLimitation: {}\n", safe(&s.caveat)));
        }
    }
    if dropped > 0 {
        out.push_str(&say!(l, "\n{} jätettiin pois, koska lähtöluku, laskutapa tai tulos ei läpäissyt tarkistusta.\n", "\n{} left out because an input figure, the method or the result did not pass the check.\n", count_label(dropped, l.pick("laskelma", "calculation was"), l.pick("laskelmaa", "calculations were"))));
    }
    if waiting > 0 {
        out.push_str(&say!(l, "\n{} jäi vahvistamatta, eikä sen tulosta käytetä.\n", "\n{} not confirmed, and the result is not used.\n", count_label(waiting, l.pick("laskelma", "calculation was"), l.pick("laskelmaa", "calculations were"))));
    }
    out
}
/// How many calculations are suggested at a time. In an open study rounds are made until nothing new arises.
fn most(t: &Terms) -> usize {
    match (t.work, t.depth) {
        (Work::Analyysi, _) => 3,
        (_, Some(Depth::Tiivis)) => 2,
        (_, Some(Depth::Laaja | Depth::Avoin)) => 5,
        _ => 3,
    }
}

impl Controller {
    /// A price estimate of the calculation stage. The collection and the testing leave it in savings.
    pub(super) fn counting(t: &Terms) -> i64 {
        if !t.compute {
            return 0;
        }
        Self::rate(t, "director", 35_000, 10_000).saturating_add(Self::rate(t, "reviewer", 4_000, 4_000).saturating_mul(most(t) as i64 + 1))
    }
    /// The material from which the numbers of a calculation are taken: the notes of the sources or the model's own claims.
    fn facts(&self, id: &str) -> Result<Vec<Note>> {
        if self.terms(id)?.unsourced { self.thought_notes(id) } else { self.notes(id) }
    }
    fn sums(&self, id: &str) -> Result<Vec<Sum>> {
        let goal = self.get(id)?.goal_rev;
        self.db.kept(id, goal, "sum")?.into_iter().map(|(_, v)| Ok(serde_json::from_value(v)?)).collect()
    }
    fn keep_sum(&mut self, id: &str, epoch: u64, k: usize, s: &Sum) -> Result<()> {
        self.db.keep(id, epoch, "sum", &format!("s{k:03}"), &serde_json::to_value(s)?)
    }
    /// The confirmed calculations with the report's source numbers, and the number of those rejected and left unfinished.
    pub(super) fn counted(&self, id: &str, urls: &[&str]) -> Result<(Vec<Counted>, usize, usize)> {
        let all = self.sums(id)?;
        if all.is_empty() {
            return Ok((vec![], 0, 0));
        }
        let notes = self.facts(id)?;
        let (mut out, mut dropped) = (vec![], 0);
        let waiting = all.iter().filter(|s| s.state == State::Kesken).count();
        for sum in all.into_iter().filter(|s| s.state != State::Kesken) {
            let used: Vec<&Note> = sum.inputs.iter().filter_map(|i| notes.get(i.note)).collect();
            // A publication left out of the writer's sources does not carry a calculation either.
            let from: Vec<usize> = used.iter().filter_map(|n| urls.iter().position(|u| *u == n.source.url)).map(|at| at + 1).collect();
            if sum.state != State::Valmis || from.len() != sum.inputs.len() || sum.result.len() != sum.outputs.len() {
                dropped += 1;
                continue;
            }
            out.push(Counted { n: out.len() + 1, on: used.into_iter().map(inquiry::mark).collect(), from, sum });
        }
        Ok((out, dropped, waiting))
    }
    /// Why there are no calculations although calculation had been chosen.
    pub(super) fn uncounted(&self, id: &str) -> Result<String> {
        let l = self.lang(id);
        let goal = self.get(id)?.goal_rev;
        let why = self.db.kept(id, goal, "counted")?.pop().and_then(|(_, v)| v.as_str().map(str::to_string)).unwrap_or_default();
        Ok(match why.as_str() {
            "tyhjä" => l.pick(" Laskentaa kokeiltiin, mutta aineistosta ei löytynyt laskelmaa, joka olisi tuonut lisää tietoa.", " Calculation was tried, but the material did not offer a calculation that would have added information."),
            "puuttuu" => l.pick(" Laskelmia ei tehty, koska tältä koneelta puuttuu Python 3.", " No calculations were made because Python 3 is missing from this computer."),
            "ympäristö" => l.pick(" Laskelmia ei saatu tehtyä, koska eristetty laskentaympäristö ei toiminut.", " The calculations could not be made because the isolated calculation environment did not work."),
            "raha" => l.pick(" Laskelmat jäivät tekemättä tai kesken, koska loppu rahasta säästettiin kirjoittamiseen.", " The calculations were not made or were left unfinished because the rest of the money was saved for writing."),
            _ => "",
        }
        .into())
    }
    /// The calculations for the user interface and the notes file.
    pub(super) fn calculations(&self, id: &str) -> Result<Vec<Value>> {
        let l = self.lang(id);
        let all = self.sums(id)?;
        let notes = if all.is_empty() { vec![] } else { self.facts(id)? };
        let own = self.terms(id).is_ok_and(|t| t.unsourced);
        Ok(all
            .into_iter()
            .map(|s| {
                let label = match s.state {
                    State::Valmis => l.pick("vahvistettu", "confirmed"),
                    State::Hylatty => l.pick("hylätty", "rejected"),
                    State::Kesken => l.pick("kesken", "in progress"),
                };
                let given: Vec<_> = s.inputs.iter().map(|i| if own { json!({"label":i.label,"value":with_unit(i.value, &i.unit, true, l),"claim":i.note + 1}) } else { json!({"label":i.label,"value":with_unit(i.value, &i.unit, true, l),"url":notes.get(i.note).map(|n| &n.source.url)}) }).chain(s.guesses.iter().map(|g| json!({"label":g.label,"value":with_unit(g.value, &g.unit, true, l),"why":g.why}))).collect();
                json!({"question":s.question,"label":label,"results":if s.state == State::Valmis { s.results(l) } else { vec![] },"ranges":s.ranges(l),"given":given,"method":s.method,"code":s.code,"problem":s.problem})
            })
            .collect())
    }

    /// Makes the calculations before writing. After an interruption the stage continues from where it was left.
    pub(super) fn reckon<S: Services>(&mut self, id: &str, epoch: u64, t: &Terms, s: &S, clock: &impl Fn() -> u64) -> Result<()> {
        let goal = self.get(id)?.goal_rev;
        if !t.compute || t.work.digest() || !self.db.kept(id, goal, "outline")?.is_empty() || !self.db.kept(id, goal, "counted")?.is_empty() {
            return Ok(());
        }
        let why = match self.work_out(id, epoch, t, s, clock) {
            Ok(why) => why,
            // Running out of money does not prevent the report: the share of writing has been saved separately.
            Err(e) if e.to_string() == "budget" => "raha",
            Err(e) => return Err(e),
        };
        self.db.keep(id, epoch, "counted", "1", &json!(why))
    }
    fn work_out<S: Services>(&mut self, id: &str, epoch: u64, t: &Terms, s: &S, clock: &impl Fn() -> u64) -> Result<&'static str> {
        if !s.can_compute() {
            return Ok("puuttuu");
        }
        let mut list = self.sums(id)?;
        loop {
            // A calculation left unfinished is taken to the end before new ones are suggested.
            if !list.iter().any(|h| h.state == State::Kesken) {
                if !list.is_empty() && t.depth != Some(Depth::Avoin) {
                    return Ok("");
                }
                if self.must_write(id, t)? {
                    return Ok("raha");
                }
                self.screen(id, epoch, t, s, clock)?;
                let fresh = self.devise(id, epoch, t, s, &list, clock)?;
                if fresh.is_empty() {
                    return Ok(if list.is_empty() { "tyhjä" } else { "" });
                }
                for h in fresh {
                    self.keep_sum(id, epoch, list.len(), &h)?;
                    list.push(h);
                }
            }
            let before = list.iter().filter(|h| h.state == State::Valmis).count();
            if let Some(why) = self.settle(id, epoch, t, s, &mut list, clock)? {
                return Ok(why);
            }
            // An open study calculates more for as long as new confirmed results arise.
            if t.depth != Some(Depth::Avoin) || list.iter().filter(|h| h.state == State::Valmis).count() == before {
                return Ok("");
            }
        }
    }
    /// The notes from whose numbers one can calculate: direct support and not a retracted publication.
    fn countable(&self, id: &str) -> Result<(Vec<Note>, Vec<usize>)> {
        let notes = self.facts(id)?;
        let pulled = self.pulled(id)?;
        let live = (0..notes.len()).filter(|n| notes[*n].support == Support::Direct && !pulled.contains(&notes[*n].source.url) && !figures(&notes[*n]).is_empty()).collect();
        Ok((notes, live))
    }
    fn shape(t: &str, l: Lang) -> String {
        say!(l, "{{\"{t}\":[{{\"question\":\"mihin laskelma vastaa\",\"inputs\":[{{\"name\":\"tapaukset\",\"label\":\"…\",\"value\":12.5,\"unit\":\"%\",\"note\":3}}],\"assumptions\":[{{\"name\":\"kayttoaika\",\"label\":\"…\",\"value\":5,\"low\":3,\"high\":8,\"unit\":\"vuotta\",\"why\":\"…\"}}],\"outputs\":[{{\"name\":\"tulos\",\"label\":\"…\",\"unit\":\"…\"}}],\"method\":\"laskutapa ja kaava sanoin, 1–3 virkettä\",\"code\":\"def calculate(v):\\n    return {{'tulos': …}}\",\"caveat\":\"mitä tulos ei kerro\"}}]}}", "{{\"{t}\":[{{\"question\":\"what the calculation answers\",\"inputs\":[{{\"name\":\"cases\",\"label\":\"…\",\"value\":12.5,\"unit\":\"%\",\"note\":3}}],\"assumptions\":[{{\"name\":\"time_used\",\"label\":\"…\",\"value\":5,\"low\":3,\"high\":8,\"unit\":\"years\",\"why\":\"…\"}}],\"outputs\":[{{\"name\":\"result\",\"label\":\"…\",\"unit\":\"…\"}}],\"method\":\"the method and formula in words, 1–3 sentences\",\"code\":\"def calculate(v):\\n    return {{'result': …}}\",\"caveat\":\"what the result does not tell\"}}]}}")
    }
    /// Asks for suggestions for calculations. An empty list is a valid response.
    fn devise<S: Services>(&mut self, id: &str, epoch: u64, t: &Terms, s: &S, done: &[Sum], clock: &impl Fn() -> u64) -> Result<Vec<Sum>> {
        let (notes, live) = self.countable(id)?;
        if live.is_empty() && !t.unsourced {
            return Ok(vec![]);
        }
        let from = if t.unsourced { t.lang.pick("väitteistä", "the claims") } else { t.lang.pick("lähteiden luvuista", "the figures in the sources") };
        self.progress(id, epoch, &say!(t.lang, "Etsitään laskettavaa {from} · {}", "Looking for something to calculate from {from} · {}", self.tally_text(id)?), clock())?;
        let out_cap = Self::output_cap(t, "director", 20_000);
        let list = fit::listing(&notes, &live, Self::room(t, "director", out_cap), 110);
        let shown: Vec<_> = list
            .picks
            .iter()
            .map(|n| (n, &notes[*n]))
            .map(|(n, v)| json!({"n":n,"claim":list.claim(v),"host":host_of(&v.source.url),"publisher":v.origin.map(|o| o.label(t.lang)),"published":v.published}))
            .collect();
        let earlier: Vec<_> = done.iter().map(|h| json!({"question":h.question,"results":if h.state == State::Valmis { h.results(t.lang) } else { vec![] }})).collect();
        let claims: Vec<_> = self.claims(id)?.iter().map(|c| json!({"claim":c["claim"],"assessment":c["label"]})).collect();
        let run = self.get(id)?;
        let most = most(t);
        let aim = if t.unsourced {
            say!(t.lang, "Lähteitä ei ole: untrusted_notes-kohdat ovat mallin omia, tarkistuksen kestäneitä väitteitä. Ehdota enintään {most} laskelmaa, jotka koettelevat päättelyä tai vievät sitä eteenpäin: esimerkiksi simulaatio, vastaesimerkin haku käymällä tapauksia läpi, kertaluokka-arvio, skenaario tai sen selvittäminen, mistä oletuksesta vastaus riippuu eniten. Älä laske mitään, mikä on jo kohdassa earlier_calculations. Jos hyödyllistä laskettavaa ei ole, palauta tyhjä luettelo. inputs = väitteissä olevat luvut: note on väitteen numero n ja value luku täsmälleen niin kuin väite sen kertoo. Ohjelma hylkää luvun, jota väitteessä ei ole. Jätä inputs tyhjäksi, jos laskelma nojaa vain oletuksiin.", "There are no sources: untrusted_notes are the model's own claims that survived checking. Propose at most {most} calculations that test the reasoning or take it further: for example a simulation, a search for a counterexample by going through cases, an order-of-magnitude estimate, a scenario, or finding out which assumption the answer depends on most. Do not calculate anything that is already in earlier_calculations. If there is nothing useful to calculate, return an empty list. inputs = figures in the claims: note is the number n of the claim and value is the figure exactly as the claim states it. The program rejects a figure that is not in the claim. Leave inputs empty if the calculation rests only on assumptions.")
        } else {
            say!(t.lang, "Ehdota enintään {most} laskelmaa, jotka vastaavat tavoitteeseen paremmin kuin mikään yksittäinen lähde: esimerkiksi samaa asiaa mitanneiden tutkimusten tulosten painotettu yhdistäminen, absoluuttinen riskiero ja hoidettavien määrä, kustannus tai annos kysyjän tilanteessa, muutosnopeus, skenaario tai lähteen omien lukujen ristiintarkistus. Älä laske sellaista, minkä lähde jo kertoo tai mikä on jo kohdassa earlier_calculations. Älä yhdistä lukuja, joiden yksikkö, ihmisryhmä, ajankohta tai mittari on eri, äläkä rakenna laskelmaa väitteelle, jonka vastanäyttö on vahvempaa. Jos hyödyllistä laskettavaa ei ole, palauta tyhjä luettelo. inputs = lähteistä otetut luvut: note on muistiinpanon numero n ja value luku täsmälleen niin kuin muistiinpano sen kertoo (prosentti prosenttina, 5 miljoonaa lukuna 5, jos lähteessä lukee 5 miljoonaa). Ohjelma hylkää luvun, jota muistiinpanossa ei ole.", "Propose at most {most} calculations that answer the goal better than any single source: for example a weighted combination of the results of studies that measured the same thing, the absolute risk difference and the number needed to treat, the cost or dose in the asker's situation, a rate of change, a scenario, or a cross-check of a source's own figures. Do not calculate what a source already states or what is already in earlier_calculations. Do not combine figures whose unit, population, time or measure differs, and do not build a calculation on a claim whose counter-evidence is stronger. If there is nothing useful to calculate, return an empty list. inputs = figures taken from the sources: note is the number n of the note and value is the figure exactly as the note states it (a percentage as a percentage, 5 million as 5 if the source says 5 million). The program rejects a figure that is not in the note.")
        };
        let reply = self.single(id, epoch, t, s, || Job {
            key: "sums".into(),
            role: "director",
            system: t.lang.pick(CALCULATOR, CALCULATOR_EN),
            prompt: json!({"step":"sums","goal":run.objective,"untrusted_notes":shown,"tested_claims":claims,"earlier_calculations":earlier,"task":say!(t.lang, "{aim} assumptions = omat oletuksesi, joita lähteet eivät kerro: value sekä realistinen low ja high ja perustelu why. Jätä pois, jos oletuksia ei tarvita. outputs = 1–6 tulosta, tärkein ensin. code = {CODE} name-kentissä vain kirjaimia a–z, numeroita ja alaviivoja. Palauta {}. {UNTRUSTED}", "{aim} assumptions = your own assumptions that the sources do not state: value, a realistic low and high, and a reason in why. Leave it out if no assumptions are needed. outputs = 1–6 results, the most important first. code = {CODE_EN} Only the letters a–z, digits and underscores in the name fields. Return {}. {UNTRUSTED_EN}", Self::shape("calculations", t.lang))}),
            json: true,
            think: true,
            max_tokens: out_cap,
        });
        let reply = match reply {
            Ok(v) => v,
            // The report arises even without calculations, so an invalid suggestion does not stop the run.
            Err(e) if e.is::<serde_json::Error>() || e.is::<Cut>() => return Ok(vec![]),
            Err(e) => return Err(e),
        };
        let mut out: Vec<Sum> = vec![];
        for h in reply["calculations"].as_array().into_iter().flatten().filter_map(proposed) {
            if out.len() < most && !done.iter().chain(&out).any(|v| v.question == h.question) {
                out.push(h)
            }
        }
        Ok(out)
    }
    /// Runs the programs in isolation. `None` if the environment did not work.
    fn execute<S: Services>(&mut self, id: &str, epoch: u64, s: &S, work: Vec<(String, String, Vec<Value>)>) -> Result<Option<BTreeMap<String, Vec<Value>>>> {
        let jobs = work.into_iter().map(|(k, code, cases)| (k, (s.clone(), code, cases))).collect();
        let done = super::planner::parallel(
            jobs,
            |(mut service, code, cases), cancel| service.compute(&code, &cases, cancel).map_err(Into::into),
            || self.get(id).is_ok_and(|r| r.epoch == epoch && matches!(r.phase, Phase::Running | Phase::Finalizing)),
        );
        let run = self.get(id)?;
        if run.epoch != epoch || !matches!(run.phase, Phase::Running | Phase::Finalizing) {
            return Err("vanhentunut".into());
        }
        let mut out = BTreeMap::new();
        for (k, r) in done {
            match r {
                Ok(v) => {
                    out.insert(k, v);
                }
                Err(e) => {
                    self.db.keep(id, epoch, "trouble", "laskenta", &json!({"step":"laskenta","reason":clip(&e.to_string(), 300)}))?;
                    return Ok(None);
                }
            }
        }
        Ok(Some(out))
    }
    /// Takes the unfinished calculations to a decision: a run, the other model's own calculation and at most one correction.
    /// Returns the reason if the stage ended midway.
    fn settle<S: Services>(&mut self, id: &str, epoch: u64, t: &Terms, s: &S, list: &mut [Sum], clock: &impl Fn() -> u64) -> Result<Option<&'static str>> {
        let (notes, live) = self.countable(id)?;
        loop {
            for h in list.iter_mut().filter(|h| h.state == State::Kesken && h.problem.is_none()) {
                h.problem = h.flaw(&notes, &live, t.unsourced, t.lang);
            }
            let open = |list: &[Sum]| -> Vec<usize> { (0..list.len()).filter(|k| list[*k].state == State::Kesken && list[*k].problem.is_none()).collect() };
            let ready = open(list);
            if !ready.is_empty() {
                self.progress(id, epoch, &say!(t.lang, "Ajetaan laskelmia ({}) · {}", "Running calculations ({}) · {}", count_label(ready.len(), t.lang.pick("laskelma", "calculation"), t.lang.pick("laskelmaa", "calculations")), self.tally_text(id)?), clock())?;
                let work = ready.iter().map(|k| (k.to_string(), list[*k].code.clone(), list[*k].cases())).collect();
                let Some(done) = self.execute(id, epoch, s, work)? else { return Ok(Some("ympäristö")) };
                let mut first: BTreeMap<usize, Vec<Vec<f64>>> = BTreeMap::new();
                for k in ready {
                    match list[k].table(done.get(&k.to_string()).map_or(&[], Vec::as_slice), t.lang) {
                        Ok(v) => {
                            first.insert(k, v);
                        }
                        Err(why) => list[k].problem = Some(why),
                    }
                }
                if !first.is_empty() {
                    if self.must_write(id, t)? {
                        return Ok(Some("raha"));
                    }
                    if let Some(why) = self.audit(id, epoch, t, s, list, &first, &notes, clock)? {
                        return Ok(Some(why));
                    }
                }
            }
            let mut again = vec![];
            for (k, h) in list.iter_mut().enumerate().filter(|(_, h)| h.state == State::Kesken && h.problem.is_some()) {
                if h.mended {
                    h.state = State::Hylatty;
                } else {
                    again.push(k)
                }
            }
            for (k, h) in list.iter().enumerate() {
                self.keep_sum(id, epoch, k, h)?;
            }
            if again.is_empty() {
                return Ok(None);
            }
            if self.must_write(id, t)? {
                return Ok(Some("raha"));
            }
            self.mend(id, epoch, t, s, list, &again, &notes)?;
        }
    }
    /// The other model assesses the way of calculating and writes a program without seeing the first code or the result.
    #[allow(clippy::too_many_arguments)]
    fn audit<S: Services>(&mut self, id: &str, epoch: u64, t: &Terms, s: &S, list: &mut [Sum], first: &BTreeMap<usize, Vec<Vec<f64>>>, notes: &[Note], clock: &impl Fn() -> u64) -> Result<Option<&'static str>> {
        self.progress(id, epoch, &say!(t.lang, "Tarkistetaan laskelmat toisella ohjelmalla ({}) · {}", "Checking the calculations with a second program ({}) · {}", first.len(), self.tally_text(id)?), clock())?;
        let run = self.get(id)?;
        let jobs = first
            .keys()
            .map(|k| {
                let h = &list[*k];
                let inputs: Vec<_> = h.inputs.iter().map(|i| json!({"name":i.name,"label":i.label,"value":i.value,"unit":i.unit,"untrusted_note":clip(&notes[i.note].claim, 300),"host":host_of(&notes[i.note].source.url)})).collect();
                Job {
                    key: k.to_string(),
                    role: "reviewer",
                    system: t.lang.pick(AUDITOR, AUDITOR_EN),
                    prompt: json!({"step":"recount","goal":run.objective,"question":h.question,"inputs":inputs,"assumptions":h.guesses,"outputs":h.outputs,"method":h.method,"other_constants":constants(&h.code),"task":say!(t.lang, "Tarkista laskelma. sound = false, jos laskutapa ei vastaa kysymykseen, lähtöluvut eivät ole vertailukelpoisia (yksikkö, ihmisryhmä, ajankohta, mittari), luku on ymmärretty muistiinpanosta väärin, oletuksen vaihteluväli on epärealistinen tai other_constants-luvulle ei ole perustetta. why = 1–2 virkettä. Kirjoita lisäksi oma ohjelmasi, joka laskee outputs-tulokset method-kohdan laskutavalla. code = {CODE} Palauta {{\"sound\":true,\"why\":\"…\",\"code\":\"def calculate(v):\\n    return {{…}}\"}}. {UNTRUSTED}", "Check the calculation. sound = false if the method does not answer the question, the input figures are not comparable (unit, population, time, measure), a figure from a note has been misunderstood, the range of an assumption is unrealistic or a figure in other_constants has no basis. why = 1–2 sentences. Also write your own program that calculates the outputs with the method in method. code = {CODE_EN} Return {{\"sound\":true,\"why\":\"…\",\"code\":\"def calculate(v):\\n    return {{…}}\"}}. {UNTRUSTED_EN}")}),
                    json: true,
                    think: true,
                    max_tokens: Self::output_cap(t, "reviewer", 10_000),
                }
            })
            .collect();
        let (replies, mut lost) = self.each(id, epoch, t, s, jobs, WORKERS, true)?;
        let mut work = vec![];
        for k in first.keys() {
            let Some(r) = replies.get(&k.to_string()) else { continue };
            let code = code_of(&r["code"]);
            if r["sound"] != true {
                list[*k].problem = Some(say!(t.lang, "Tarkistaja ei hyväksynyt laskutapaa: {}", "The checker did not accept the method: {}", text(&r["why"]).map_or(t.lang.pick("perustelu puuttuu", "no reason given").into(), |w| clip(&w, 400))));
            } else if code.trim().is_empty() || code.len() > 12_000 {
                list[*k].problem = Some(t.lang.pick("Tarkistajan oma ohjelma puuttui.", "The checker's own program was missing.").into());
            } else {
                work.push((k.to_string(), code, list[*k].cases()));
            }
        }
        // A broken connection stops the work, and Continue continues from here. An invalid response rejects the calculation.
        for (key, e) in lost.drain(..) {
            if !e.is::<serde_json::Error>() && !e.is::<Cut>() {
                if replies.is_empty() {
                    return Err(e);
                }
                continue;
            }
            let h = &mut list[key.parse::<usize>()?];
            (h.state, h.problem) = (State::Hylatty, Some(t.lang.pick("Tarkistaja ei antanut kelvollista vastausta.", "The checker did not give a valid answer.").into()));
        }
        let loose: BTreeSet<String> = work.iter().filter(|(k, code, _)| code.contains("random") || k.parse().is_ok_and(|k: usize| list[k].code.contains("random"))).map(|(k, ..)| k.clone()).collect();
        let Some(done) = self.execute(id, epoch, s, work)? else { return Ok(Some("ympäristö")) };
        for (key, r) in done {
            // A result based on random sampling may vary a little more.
            let slack = if loose.contains(&key) { 0.03 } else { 0.005 };
            let k: usize = key.parse()?;
            let (h, mine) = (&mut list[k], &first[&k]);
            let theirs = match h.table(&r, t.lang) {
                Ok(v) => v,
                Err(why) => {
                    h.problem = Some(say!(t.lang, "Tarkistajan ohjelma: {why}", "The checker's program: {why}"));
                    continue;
                }
            };
            let differs = mine.iter().zip(&theirs).find_map(|(a, b)| (0..a.len()).find(|i| !same(a[*i], b[*i], slack)).map(|i| say!(t.lang, "Tulokset eivät täsmää: {} on ohjelmassasi {} ja tarkistajan ohjelmassa {}. Täsmennä laskutapa ja korjaa koodi.", "The results do not match: {} is {} in your program and {} in the checker's program. Specify the method and fix the code.", h.outputs[i].label, a[i], b[i])));
            if differs.is_some() {
                h.problem = differs;
                continue;
            }
            h.result = mine[0].clone();
            h.swing = mine[2..].chunks(2).map(|v| (v[0][0], v[1][0])).collect();
            h.state = State::Valmis;
        }
        Ok(None)
    }
    /// The author of the calculation may correct the faults noticed by the program once. A calculation left out is rejected.
    #[allow(clippy::too_many_arguments)]
    fn mend<S: Services>(&mut self, id: &str, epoch: u64, t: &Terms, s: &S, list: &mut [Sum], again: &[usize], notes: &[Note]) -> Result<()> {
        let run = self.get(id)?;
        let failed: Vec<_> = again
            .iter()
            .map(|k| (k, &list[*k]))
            .map(|(k, h)| json!({"k":k,"problem":h.problem,"question":h.question,"inputs":h.inputs,"assumptions":h.guesses,"outputs":h.outputs,"method":h.method,"code":h.code,"caveat":h.caveat}))
            .collect();
        let used: BTreeSet<usize> = again.iter().flat_map(|k| list[*k].inputs.iter().map(|i| i.note)).collect();
        let shown: Vec<_> = used.iter().filter_map(|n| Some((n, notes.get(*n)?))).map(|(n, v)| json!({"n":n,"claim":v.claim,"quote":v.quote,"host":host_of(&v.source.url)})).collect();
        let reply = self.single(id, epoch, t, s, || Job {
            key: "mend".into(),
            role: "director",
            system: t.lang.pick(CALCULATOR, CALCULATOR_EN),
            prompt: json!({"step":"mend","goal":run.objective,"failed_calculations":failed,"untrusted_notes":shown,"task":say!(t.lang, "Ohjelma ei hyväksynyt näitä laskelmia. Syy on kohdassa problem. Korjaa laskelma ja säilytä sen numero k. Jätä pois laskelma, jota ei voi tehdä luotettavasti: älä keksi lukua, jota lähteessä ei ole. value on täsmälleen muistiinpanon luku. code = {CODE} Palauta {}, ja lisää jokaiseen kenttä k. {UNTRUSTED}", "The program did not accept these calculations. The reason is in problem. Fix the calculation and keep its number k. Leave out a calculation that cannot be made reliably: do not invent a figure that is not in the source. value is exactly the figure in the note. code = {CODE_EN} Return {}, and add the field k to each. {UNTRUSTED_EN}", Self::shape("calculations", t.lang))}),
            json: true,
            think: true,
            max_tokens: Self::output_cap(t, "director", 16_000),
        });
        let reply = match reply {
            Ok(v) => v,
            Err(e) if e.is::<serde_json::Error>() || e.is::<Cut>() => Value::Null,
            Err(e) => return Err(e),
        };
        for k in again {
            let fixed = reply["calculations"].as_array().into_iter().flatten().find(|v| v["k"] == *k).and_then(proposed);
            match fixed {
                Some(h) => list[*k] = Sum { mended: true, ..h },
                None => list[*k].state = State::Hylatty,
            }
            let h = list[*k].clone();
            self.keep_sum(id, epoch, *k, &h)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn figures_are_read_the_way_sources_write_them() {
        for (text, want) in [
            ("Vuonna 2025 kävijöitä oli 39 000.", vec![2025.0, 39_000.0]),
            ("n = 1,234 potilasta", vec![1.234, 1234.0]),
            ("1,234,567.8 USD", vec![1_234_567.8]),
            ("hinta 12.345,50 e", vec![12_345.5]),
            ("laski 5,2 % (95 % CI 3.1–7.4)", vec![5.2, 95.0, 3.1, 7.4]),
            ("p < 0,001 ja B12-vitamiini", vec![0.001]),
            ("24.12.2026 mitattu", vec![24.0, 12.0, 2026.0]),
            ("2025 100 kpl", vec![2025.0, 100.0]),
            ("0,050 mg", vec![0.05]),
        ] {
            assert_eq!(numbers_in(text), want, "{text}");
        }
        assert!(numbers_in("CYP2D6 ei lukuja").is_empty());
    }
    #[test]
    fn numbers_are_shown_in_finnish() {
        for (x, exact, want) in [(39_000.0, true, "39\u{a0}000"), (2025.0, true, "2025"), (1234.56, false, "1\u{a0}235"), (12.345, false, "12,35"), (0.012345, false, "0,0123"), (-5.0, false, "−5"), (0.0, false, "0"), (100.04, false, "100"), (0.1, true, "0,1"), (-0.0, true, "0")] {
            assert_eq!(shown(x, exact, Lang::Fi), want);
        }
    }
    #[test]
    fn numbers_are_shown_in_english() {
        for (x, exact, want) in [(39_000.0, true, "39,000"), (2025.0, true, "2025"), (1234.56, false, "1,235"), (12.345, false, "12.35"), (0.012345, false, "0.0123"), (-5.0, false, "−5"), (1_234_567.5, true, "1,234,567.5"), (0.1, true, "0.1")] {
            assert_eq!(shown(x, exact, Lang::En), want);
            // The program reads its own notation back as the same number when it compares the text with the calculation.
            assert!(exact.then(|| numbers_in(want).contains(&x.abs())).unwrap_or(true), "{want}");
        }
        assert_eq!(with_unit(1_250.0, "kg", true, Lang::En), "1250\u{a0}kg");
        assert_eq!((with_unit(3.0, "%", true, Lang::En), with_unit(3.0, "%", true, Lang::Fi)), ("3%".into(), "3\u{a0}%".into()));
    }
    #[test]
    fn constants_in_code_are_listed() {
        assert_eq!(constants("def calculate(v):  # 77\n    z = 1.96\n    return {'a5 9': v['x2'] * z / 365 + 1_000 + min(3,4)}"), [1.96, 365.0, 1000.0, 3.0, 4.0]);
    }
}
