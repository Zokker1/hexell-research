use crate::research::*;
use hexel_policy::WebUrl;
use hexel_providers::adapters::Usage;
use serde_json::{json, Value};
#[cfg(not(debug_assertions))]
compile_error!("Offline fixtures cannot be released");
/// The responses of an English study. An unknown stage gets an empty response.
fn in_english(prompt: &Value) -> Value {
    let notes = &prompt["untrusted_notes"];
    match prompt["step"].as_str().unwrap_or("") {
        "plan" => json!({"themes":[{"question":"How many visitors were there in 2025?","why":"The correct visitor count","queries":["annual statistics 2025"],"papers":["visitor statistics"],"health":[{"in":"trials","q":"visitor statistics"}]}]}),
        "read" => json!({"source_kind":"authority","findings":[{"theme":"t01","claim":"In 2025 there were 39,000 visitors.","paragraph":2}]}),
        "check" => json!({"verdicts":prompt["items"].as_array().into_iter().flatten().map(|i| json!({"i":i["i"],"support":if i["claim"] == i["untrusted_excerpt"] { "Direct" } else { "No" },"reason":"The year and the amount match"})).collect::<Vec<_>>()}),
        "sums" => json!({"calculations":[{"question":"How many visitors can be expected in 2026?","inputs":[{"name":"now","label":"Visitors in 2025","value":39000,"unit":"","note":notes[0]["n"]}],"assumptions":[{"name":"growth","label":"annual growth","value":3,"low":1,"high":5,"unit":"%","why":"the source does not state the growth"}],"outputs":[{"name":"estimate","label":"Visitors in 2026","unit":""}],"method":"The visitor count of 2025 is multiplied by the assumed growth.","code":"def calculate(v):\n    return {'estimate': v['now'] * (1 + v['growth'] / 100)}","caveat":"The figure of one year does not show the direction of development."}]}),
        "recount" => json!({"sound":true,"why":"The method answers the question.","code":"from fractions import Fraction\ndef calculate(v):\n    n = Fraction(v['now'])\n    return {'estimate': n + n * Fraction(v['growth']) / 100}"}),
        "gaps" => json!({"enough":true,"queries":[],"new_themes":[]}),
        "outline" => json!({"title":"Visitors in 2025: the figure in the annual report","chapters":[{"title":"The visitor count in 2025","focus":"The figure and its source","notes":[0]}]}),
        "chapter" => json!({"markdown":"The visitor count of 2025 was 39,000 [1].\n\n| Year | Visitors |\n|---|---|\n| 2025 | **39,000** |"}),
        "pictures" => json!({"pictures":[{"chapter":1,"title":"How visitors are counted","caption":"A visitor passes the gate, and the counter adds to the statistics.","prompt":"Three boxes from left to right"}]}),
        "summary" => json!({"markdown":"### The answer in short\n\nThe visitor count of 2025 was 39,000 [1].\n\n### Conclusions and recommendations\n\nConclusion: the figure rests on one annual report."}),
        _ => json!({}),
    }
}
/// The responses of invention mode. The program of the proposal's experiment is really run in isolation.
fn inventing(prompt: &Value) -> Option<Value> {
    Some(match prompt["step"].as_str()? {
        "ideas" => json!({"problem":"Kävijä valitsee kassan näkemättä muita jonoja, ja jonot kasvavat epätasaisesti.","ideas":[{"name":"Kahden jonon vilkaisu","what":"Näyttö arpoo kaksi kassaa, ja kävijä menee niistä lyhyempään.","why":"Pisimpään jonoon ei enää osuta sattumalta.","rival":"Kävijä valitsee kassan satunnaisesti.","breaks":"Pisin jono on yhtä pitkä kuin satunnaisessa valinnassa.","like":"Kahden vaihtoehdon satunnaisvalinta"},{"name":"Vuorolappu portilta","what":"Portti antaa kassan numeron vuorotellen.","why":"Jokainen kassa saa yhtä monta kävijää.","rival":"Satunnainen valinta","breaks":"Jonot eroavat yhtä paljon.","like":""},{"name":"Jonon ennuste","what":"Näyttö kertoo, mikä jono on lyhin minuutin päästä.","why":"Kävely kassalle vie aikaa.","rival":"Lyhin jono nyt","breaks":"Ennuste ei muuta valintoja.","like":""}]}),
        "choose" => json!({"reviews":prompt["ideas"].as_array()?.iter().map(|i| json!({"n":i["n"],"view":"Selvä mekanismi, mutta hyöty riippuu kassojen määrästä.","like":""})).collect::<Vec<_>>(),"pick":prompt["ideas"][0]["n"],"why":"Mekanismin voi kokeilla suoraan."}),
        "spec" => json!({"summary":"Näyttö arpoo kaksi kassaa ja ohjaa kävijän niistä lyhyempään jonoon.","inputs":"jonojen pituudet L[1..n]","state":"Ei muuta kuin jonojen pituudet.","pseudocode":["kun kävijä saapuu:","    a ← satunnainen kassa","    b ← satunnainen kassa","    jos L[a] ≤ L[b]:","        ohjaa kassalle a","    muuten:","        ohjaa kassalle b"],"parts":[{"name":"Arvonta","does":"Valitsee kaksi kassaa"},{"name":"Vertailu","does":"Ohjaa lyhyempään jonoon"}],"cost":"Kaksi arvontaa ja yksi vertailu kävijää kohden.","rival":"Kävijä valitsee kassan satunnaisesti.","predicts":"Pisin jono on alle puolet satunnaisen valinnan pisimmästä.","breaks":"Pisin jono on yhtä pitkä.","change":""}),
        "vet" => json!({"flaws":[],"fatal":false,"why":"Kuvauksen voi toteuttaa."}),
        "kin" => json!({"known":["Kahden vaihtoehdon satunnaisvalinta"],"queries":[{"q":"kahden jonon vertailu","in":"web"}]}),
        "read" if prompt["claim_to_test"].is_string() => json!({"source_kind":"media","findings":[{"theme":"t01","claim":"Kahden satunnaisen jonon vertailu lyhensi pisintä jonoa kaupassa.","paragraph":2}]}),
        "match" => json!({"verdict":"lahella","why":"Sama vertailu tunnetaan kaupan jonoista, mutta näytön käyttöä portilla ei löytynyt.","matches":[{"part":2,"notes":prompt["evidence"].as_array()?.iter().filter(|n| n["claim"].as_str().is_some_and(|c| c.starts_with("Kahden"))).map(|n| n["n"].clone()).collect::<Vec<_>>(),"same":"Kävijä menee kahdesta jonosta lyhyempään.","differs":"Valinnan tekee näyttö eikä kävijä."}]}),
        "design" => json!({"experiments":[{"kind":"paakoe","theme":"t01","tests":[],"question":"Lyhentääkö kahden jonon vilkaisu pisintä jonoa?","hypothesis":"Pisin jono jää alle puoleen satunnaisesta valinnasta.","supports":"Ehdotuksen pisin jono on alle puolet vertailusta jokaisessa toistossa.","refutes":"Pisimmät jonot ovat yhtä pitkät vaihtelun rajoissa.","method":"simulaatio","plan":"Ohjelma ohjaa 2 000 kävijää kymmenelle kassalle kummallakin tavalla ja mittaa, paljonko pisin jono ylittää keskiarvon.","outputs":[{"name":"uusi","label":"Ylitys ehdotuksella","unit":"kävijää"},{"name":"satunnainen","label":"Ylitys satunnaisesti","unit":"kävijää"}],"main":"uusi","baseline":"satunnainen","better":"pienempi"}]}),
        "program" => json!({"markdown":"```python\nimport random\n\ndef run(seed):\n    r = random.Random(seed)\n    def ylitys(valinta):\n        jonot = [0] * 10\n        for _ in range(2000):\n            jonot[valinta(jonot)] += 1\n        return max(jonot) - 200\n    def kaksi(jonot):\n        a, b = r.randrange(10), r.randrange(10)\n        return a if jonot[a] <= jonot[b] else b\n    return {'uusi': ylitys(kaksi), 'satunnainen': ylitys(lambda jonot: r.randrange(10))}\n```"}),
        "audit" => json!({"sound":true,"verdict":"tukee","finding":"Pisin jono ylitti keskiarvon paljon vähemmän kuin satunnaisessa valinnassa.","why":"Ero oli suuri jokaisessa toistossa.","limits":"Jonot eivät lyhentyneet kokeen aikana.","depends_on":"Työt saapuvat tasaisesti. Ruuhkassa ero voisi olla pienempi.","effects":[]}),
        "decide" => json!({"next":"valmis","change":"","why":"Pääkoe täytti ehdon jokaisessa toistossa."}),
        "outline" => json!({"title":"Kahden jonon vilkaisu kassoille","chapters":[{"title":"Miksi jonot kasvavat epätasaisesti","focus":"Tausta","notes":[0]}]}),
        _ => return None,
    })
}
/// The web and the models are recordings, but the calculations are run in the real isolated calculator.
#[derive(Clone)]
pub struct ReplayService(pub Calculator);
/// The writer is cut off either all the time (`yes`) or for as long as the given file exists.
fn broken() -> bool {
    std::env::var_os("HEXEL_BREAK_WRITER").is_some_and(|v| v == "yes" || std::path::Path::new(&v).exists())
}
impl Services for ReplayService {
    fn ready(&self) -> bool {
        std::env::var_os("HEXEL_OFFLINE").is_some() && std::env::var_os("HEXEL_TEST_HOME").is_some()
    }
    fn model(
        &mut self,
        _model: &str,
        role: &str,
        prompt: &Value,
        cancel: &std::sync::atomic::AtomicBool,
    ) -> Result<(String, i64), Box<dyn std::error::Error + Send + Sync>> {
        let step = prompt["step"].as_str().unwrap_or("");
        if role == "writer" && !step.is_empty() && broken() {
            return Err("offline interruption".into());
        }
        // A study without sources: the claims are recordings, but the calculation is really run.
        if prompt["goal"].as_str().is_some_and(|g| g.starts_with("Keksi")) {
            // A slow run gives time to try finishing in the middle of the ideation.
            let slow = step == "ideas" && prompt["goal"].as_str().is_some_and(|g| g.starts_with("Keksi hitaasti"));
            for _ in 0..if slow { 300 } else { 0 } {
                if cancel.load(std::sync::atomic::Ordering::Relaxed) {
                    return Err("cancelled".into());
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            if let Some(v) = inventing(prompt) {
                return Ok((v.to_string(), 100));
            }
        }
        let own = prompt["goal"].as_str().is_some_and(|g| g.starts_with("Päättele"));
        let value = match step {
            "frame" => json!({"themes":[{"question":"Miten kättelyjen määrä lasketaan?","why":"Vastaus seuraa laskutavasta"},{"question":"Missä tavallinen arvaus menee vikaan?","why":"Arvaus johtaa helposti harhaan"}]}),
            "reason" if prompt["ask"] == "Laske kymmenen hengen ryhmä" => json!({"claims":[{"claim":"Kymmenen ihmisen ryhmässä kättelyjä on 45.","kind":"paattely","grounds":"Kaavasta saadaan 10 · 9 / 2 = 45.","from":[1],"breaks":"Luettelo pareista antaisi eri määrän."}]}),
            "reason" if prompt["question"] == "Miten kättelyjen määrä lasketaan?" => json!({"claims":[{"claim":"Jokainen kättely on kahden ihmisen pari.","kind":"tieto","grounds":"Kättelyyn tarvitaan tasan kaksi ihmistä.","from":[],"breaks":"Kolmen ihmisen yhteinen kättely."},{"claim":"Kun ryhmässä on n ihmistä, kättelyjä on n(n − 1)/2.","kind":"paattely","grounds":"Kukin kättelee n − 1 muuta, ja jokainen pari tulee näin laskettua kahdesti. Ks. https://keksitty.example/kaava","from":[],"breaks":"Pieni ryhmä, jossa luettelo antaa eri tuloksen."},{"claim":"Jokainen kättelee jokaista tasan kerran.","kind":"oletus","grounds":"Kysymys ei kerro tätä, mutta se on tavallisin tulkinta.","from":[],"breaks":"Joku jättää kättelemättä."}]}),
            "reason" => json!({"claims":[{"claim":"Kun ryhmän koko kaksinkertaistuu, kättelyjen määrä kaksinkertaistuu.","kind":"paattely","grounds":"Ihmisiä on kaksi kertaa enemmän.","from":[],"breaks":"Laskettu vastaesimerkki."},{"claim":"Kättelyjen määrä kasvaa nopeammin kuin ryhmän koko.","kind":"paattely","grounds":"Jokainen uusi ihminen kättelee kaikkia aiempia.","from":[],"breaks":"Ryhmä, jossa uusi ihminen ei lisää kättelyjä."}]}),
            "refute" => json!({"verdicts":prompt["claims"].as_array().into_iter().flatten().map(|c| if c["claim"].as_str().is_some_and(|v| v.ends_with("määrä kaksinkertaistuu.")) { json!({"k":c["k"],"verdict":"kumottu","kind":"paattely","why":"Neljällä ihmisellä kättelyjä on 6 ja kahdeksalla 28, ei 12."}) } else { json!({"k":c["k"],"verdict":"kesti","kind":c["kind"],"why":"Kokeilin pienillä ryhmillä, enkä löytänyt vastaesimerkkiä."}) }).collect::<Vec<_>>()}),
            "steer" => json!({"tasks":if prompt["claims"].to_string().contains("ryhmässä kättelyjä on 45") { json!([]) } else { json!([{"theme":"t01","ask":"Laske kymmenen hengen ryhmä"}]) }}),
            "sums" if own => json!({"calculations":[{"question":"Antaako parien luetteleminen saman tuloksen kuin kaava?","inputs":[],"assumptions":[{"name":"n","label":"ryhmän koko","value":10,"low":5,"high":20,"unit":"","why":"tavallinen kokouksen koko"}],"outputs":[{"name":"parit","label":"Kättelyjä","unit":""}],"method":"Ohjelma luettelee kaikki parit yksitellen.","code":"def calculate(v):\n    n = int(v['n'])\n    return {'parit': sum(1 for a in range(n) for b in range(a + 1, n))}"}]}),
            "recount" if own => json!({"sound":true,"why":"Parien määrä vastaa kysymykseen.","code":"import math\ndef calculate(v):\n    return {'parit': math.comb(int(v['n']), 2)}"}),
            "outline" if own => json!({"title":"Montako kättelyä ryhmässä syntyy","chapters":[{"title":"Laskutapa ja sen seuraukset","focus":"Kaava ja sen perustelu","notes":prompt["notes"].as_array().into_iter().flatten().map(|n| n["n"].clone()).collect::<Vec<_>>()}]}),
            "chapter" if own => json!({"markdown":format!("Kättely on aina kahden ihmisen pari [{}]. Siksi kymmenen ihmisen ryhmässä kättelyjä on 45 [{}]. Lisää: [Matematiikan sivu](https://keksitty.example/sivu). Kaava ja luettelo antavat saman tuloksen (laskelma 1).", prompt["claims"][0]["n"], prompt["claims"].as_array().and_then(|c| c.last()).map_or(&Value::Null, |c| &c["n"]))}),
            "summary" if own => json!({"markdown":"### Vastaus lyhyesti\n\nKymmenen ihmisen ryhmässä syntyy 45 kättelyä, jos jokainen kättelee jokaista kerran [1].\n\n### Mitä pitää vielä tarkistaa\n\nOletus siitä, että kaikki kättelevät toisiaan."}),
            // The laboratory: the program first has an error, and it is corrected. Both versions are really run in isolation.
            "design" if prompt["goal"].as_str().is_some_and(|g| g.starts_with("Kokeile")) => json!({"experiments":[{"theme":"t01","tests":[prompt["untrusted_claims"][0]["n"]],"question":"Kannattaako kolmen oven pelissä vaihtaa ovea?","hypothesis":"Vaihtaminen voittaa noin kaksi kertaa niin usein kuin pysyminen.","supports":"Vaihtaminen voittaa pysymisen jokaisessa toistossa ja osuus on yli 60 %.","refutes":"Osuudet ovat yhtä suuret vaihtelun rajoissa.","method":"simulaatio","plan":"Ohjelma pelaa 20 000 peliä ja laskee kummankin tavan voitot samoista peleistä.","outputs":[{"name":"vaihto","label":"Voittoja vaihtamalla","unit":"%"},{"name":"pysy","label":"Voittoja pysymällä","unit":"%"}],"main":"vaihto","baseline":"pysy","better":"suurempi"}]}),
            "design" => json!({"experiments":[]}),
            "program" => json!({"markdown":"```python\nimport random\n\ndef run(seed):\n    r = random.Random(seed)\n    auto = [r.randrange(3) for _ in range(pelit)]\n    return {'vaihto': 0, 'pysy': 0}\n```"}),
            "repair" if prompt["problem"].as_str().is_some_and(|p| p.contains("NameError") && p.contains("rivi 5")) => json!({"markdown":"```python\nimport random\n\ndef run(seed, scale=1.0):\n    r, pelit, pysy = random.Random(seed), max(1000, int(20000 * scale)), 0\n    for _ in range(pelit):\n        pysy += r.randrange(3) == r.randrange(3)\n    print('pelejä', pelit)\n    return {'vaihto': 100 * (pelit - pysy) / pelit, 'pysy': 100 * pysy / pelit}\n```"}),
            // The checker gets the output of the program as such. Hexell adds to the start of a line the time from the beginning of the repeat.
            "audit" if prompt["untrusted_output"].as_str().and_then(|o| o.strip_prefix('[')?.split_once(" s] ")).is_some_and(|(at, rest)| at.parse::<f64>().is_ok() && rest == "pelejä 20000\n") => json!({"sound":true,"verdict":"tukee","finding":"Vaihtaminen voitti selvästi useammin kuin pysyminen.","why":"Ero oli suuri verrattuna toistojen vaihteluun.","limits":"Peli on yksinkertaistettu, ja juontaja avaa aina tyhjän oven.","depends_on":"Juontaja tietää, missä palkinto on.","effects":[]}),
            "scope" => json!({"queries":["vuositilasto 2025"]}),
            "plan" if prompt["goal"].as_str().is_some_and(|g| g.starts_with("Kokoa")) => json!({"themes":[{"question":"Paljonko kävijöitä oli eri jaksoilla?","why":"Kehitys näkyy jaksoista","queries":["jaksotilasto"]}]}),
            "plan" => json!({"themes":[{"question":"Paljonko kävijöitä oli vuonna 2025?","why":"Oikea kävijämäärä","queries":["vuositilasto 2025"],"papers":["visitor statistics"],"health":[{"in":"trials","q":"visitor statistics"}]}]}),
            "read" if prompt["untrusted"][1]["text"] == "Vuonna 2025 kävijöitä oli 39 000." => {
                json!({"source_kind":"viranomainen","findings":[{"theme":"t01","claim":"Vuonna 2025 kävijöitä oli 39 000.","paragraph":2}]})
            }
            "check" if prompt["items"].as_array().is_some_and(|l| l.iter().all(|i| i["claim"] == i["untrusted_excerpt"])) => {
                json!({"verdicts":prompt["items"].as_array().into_iter().flatten().map(|i| json!({"i":i["i"],"support":"Direct","reason":"Vuosi ja määrä täsmäävät"})).collect::<Vec<_>>()})
            }
            // Testing is done only in the run that tries it, so that the sources of the other test runs do not change.
            "theses" if prompt["goal"].as_str().is_some_and(|g| g.starts_with("Koettele")) => json!({"theses":[{"claim":"Kävijälaskenta kattoi koko vuoden 2025.","theme":"t01","conflict":false,"basis":[0],"refute":"laskuri oli osan vuodesta poissa käytöstä","queries":[{"q":"kävijälaskuri vika 2025","in":"web"}]}]}),
            "read" if prompt["claim_to_test"].is_string() => json!({"source_kind":"media","findings":[{"theme":"t01","claim":"Kävijälaskuri oli rikki tammikuussa 2025.","paragraph":2}]}),
            // The models' responses are recordings, but both programs are really run in isolation.
            "sums" if prompt["goal"].as_str().is_some_and(|g| g.starts_with("Laske")) => json!({"calculations":[{"question":"Montako kävijää on odotettavissa vuonna 2026?","inputs":[{"name":"nyt","label":"Kävijöitä vuonna 2025","value":39000,"unit":"","note":prompt["untrusted_notes"][0]["n"]}],"assumptions":[{"name":"kasvu","label":"vuosikasvu","value":3,"low":1,"high":5,"unit":"%","why":"kasvua ei kerrota lähteessä"}],"outputs":[{"name":"arvio","label":"Kävijöitä vuonna 2026","unit":""}],"method":"Vuoden 2025 kävijämäärä kerrotaan oletetulla kasvulla.","code":"def calculate(v):\n    return {'arvio': v['nyt'] * (1 + v['kasvu'] / 100)}","caveat":"Yhden vuoden luku ei kerro kehityksen suuntaa."}]}),
            "recount" => json!({"sound":true,"why":"Laskutapa vastaa kysymykseen.","code":"from fractions import Fraction\ndef calculate(v):\n    n = Fraction(v['nyt'])\n    return {'arvio': n + n * Fraction(v['kasvu']) / 100}"}),
            "weigh" => json!({"verdict":"kumottu","for":[],"against":[1],"why":"Laskuri oli rikki tammikuun, joten luku ei kata koko vuotta [1].","revised":"Laskenta kattoi helmi–joulukuun 2025.","queries":[]}),
            // Use of context: two long pages, an overview and the writer's question about a source already read.
            "read" if prompt["question_to_answer"] == "Miten kävijät laskettiin?" => json!({"source_kind":"viranomainen","findings":prompt["untrusted"].as_array().into_iter().flatten().filter(|p| p["text"].as_str().is_some_and(|v| v.starts_with("Kävijät laskettiin"))).map(|p| json!({"theme":"t01","claim":p["text"],"paragraph":p["paragraph"]})).collect::<Vec<_>>()}),
            "read" if prompt["goal"].as_str().is_some_and(|g| g.starts_with("Kokoa")) => json!({"source_kind":"viranomainen","findings":prompt["untrusted"].as_array().into_iter().flatten().filter(|p| p["text"].as_str().is_some_and(|v| v.starts_with("Vuoden"))).map(|p| json!({"theme":"t01","claim":p["text"],"paragraph":p["paragraph"]})).collect::<Vec<_>>()}),
            "overview" => json!({"known":[{"text":"Ensimmäisellä jaksolla kävijöitä oli 1 010.","notes":[prompt["untrusted_notes"][0]["n"]]},{"text":"Kävijöitä oli 999 999.","notes":[prompt["untrusted_notes"][1]["n"]]}],"disputed":[{"text":"Vuodet antavat eri kuvan kävijöiden määrästä.","notes":[prompt["untrusted_notes"][0]["n"],prompt["untrusted_notes"][14]["n"]]}],"missing":["Miten kävijät laskettiin"]}),
            "outline" if prompt["goal"].as_str().is_some_and(|g| g.starts_with("Kokoa")) => json!({"title":"Kävijät jaksoittain","chapters":[{"title":"Kävijät ja laskutapa","focus":"Jaksot","notes":prompt["notes"].as_array().into_iter().flatten().map(|n| n["n"].clone()).collect::<Vec<_>>(),"needs":prompt["notes"].as_array().into_iter().flatten().filter(|n| n["claim"].as_str().is_some_and(|c| c.starts_with("Vuoden 2024 jakson 1 "))).map(|n| json!({"source":n["source"],"ask":"Miten kävijät laskettiin?"})).collect::<Vec<_>>()}]}),
            "chapter" if prompt["goal"].as_str().is_some_and(|g| g.starts_with("Kokoa")) => json!({"markdown":format!("Aineistossa on {} muistiinpanoa. {} [{}]", prompt["evidence"].as_array().map_or(0, Vec::len), prompt["evidence"].as_array().and_then(|e| e.last()).map_or("", |e| e["claim"].as_str().unwrap_or("")), prompt["evidence"].as_array().and_then(|e| e.last()).map_or(&Value::Null, |e| &e["source"]))}),
            "summary" if prompt["goal"].as_str().is_some_and(|g| g.starts_with("Kokoa")) => json!({"markdown":"### Vastaus lyhyesti\n\nKävijät laskettiin portilla [1]."}),
            "gaps" => json!({"enough":true,"queries":[],"new_themes":[]}),
            "outline" => json!({"title":"Kävijät 2025: vuosikertomuksen luku","chapters":[{"title":"Kävijämäärä vuonna 2025","focus":"Luku ja sen lähde","notes":[0]}]}),
            "chapter" => json!({"markdown":"Vuoden 2025 kävijämäärä oli 39 000 [1].\n\n| Vuosi | Kävijät |\n|---|---|\n| 2025 | **39 000** |"}),
            "digest" if prompt["untrusted_source"] == "Vuosikertomus\nVuonna 2025 kävijöitä oli 39 000." => json!({"markdown":"Kävijöitä oli 39 000 vuonna 2025."}),
            "proof" if prompt["text"] == "Kävijöitä oli 39 000 vuonna 2025." => json!({"errors":[]}),
            "brief" => json!({"markdown":"Vuonna 2025 kävijöitä oli 39 000 [1]."}),
            "pictures" => json!({"pictures":[{"chapter":1,"title":"Kävijälaskennan vaiheet","caption":"Kävijä kulkee portista laskuriin ja siitä tilastoon.","prompt":"Three boxes from left to right"}]}),
            "summary" => json!({"markdown":"### Vastaus lyhyesti\n\nVuoden 2025 kävijämäärä oli 39 000 [1].\n\n### Johtopäätökset ja suositukset\n\nPäätelmä: luku perustuu yhteen vuosikertomukseen."}),
            _ => match role {
            "director" if prompt.get("criterion").is_none() => {
                json!({"criteria":[{"id":"visitors","question":"Paljonko kävijöitä oli vuonna 2025?","test":"Lue vuosikertomus","impact":"Oikea kävijämäärä","expected":"Kävijät 2025","required":true,"dependencies":[]}]})
            }
            "director" => json!({"query":"vuositilasto 2025"}),
            "researcher"
                if prompt["untrusted"][1]["text"] == "Vuonna 2025 kävijöitä oli 39 000." =>
            {
                json!({"claim":"Vuonna 2025 kävijöitä oli 39 000.","paragraph":2})
            }
            "reviewer" if prompt["claim"] == prompt["untrusted_excerpt"] => {
                json!({"support":"Direct","reason":"Vuosi ja määrä täsmäävät"})
            }
            "writer" if prompt.get("evidence").is_some() && !broken() => {
                json!({"markdown":"## Tiivistelmä\n\nVuoden 2025 kävijämäärä oli 39 000 [1].\n\n## Johtopäätökset ja arvio\n\nPäätelmä: luku perustuu yhteen vuosikertomukseen."})
            }
            "writer" if !broken() => {
                json!({"order":["visitors"],"complete":true})
            }
            _ => return Err("offline interruption".into()),
            },
        };
        Ok((value.to_string(), 100))
    }
    /// The first outline is left unfinished as in the real service, so that the test run goes through the repeat.
    fn call(&mut self, a: &Call<'_>, cancel: &std::sync::atomic::AtomicBool) -> Result<(String, Usage), Box<dyn std::error::Error + Send + Sync>> {
        if a.prompt["step"] == "outline" && a.think && !broken() {
            return Err(Box::new(Cut { reason: "length", usage: Usage { input: 0, output: 100, cached: 0 } }));
        }
        // DeepSeek refuses a JSON request whose instructions do not have the word json.
        if a.json && ![a.system.to_string(), a.prompt.to_string()].iter().any(|s| s.to_lowercase().contains("json")) {
            return Err("rejected".into());
        }
        // The language of the study can be seen from the instruction that the model gets.
        if a.system.starts_with("You are") {
            if a.role == "writer" && broken() {
                return Err("offline interruption".into());
            }
            return Ok((in_english(a.prompt).to_string(), Usage { input: 0, output: 100, cached: 0 }));
        }
        let role = if a.json { a.role } else { "writer" };
        let (text, output) = self.model(a.model, role, a.prompt, cancel)?;
        Ok((text, Usage { input: 0, output, cached: 0 }))
    }
    fn can_compute(&self) -> bool {
        (self.0.ready)()
    }
    fn compute(&mut self, code: &str, cases: &[Value], cancel: &std::sync::atomic::AtomicBool) -> Result<Vec<Value>, String> {
        (self.0.run)(code, cases, cancel)
    }
    fn toolbox(&mut self) -> Result<Vec<String>, String> {
        (self.0.tools)()
    }
    fn experiment(&mut self, code: &str, seeds: &[u64], limit_s: u64, cancel: &std::sync::atomic::AtomicBool) -> Result<Value, String> {
        (self.0.experiment)(code, seeds, limit_s, cancel)
    }
    fn can_draw(&self) -> bool {
        self.ready()
    }
    fn draw(&mut self, _: &Images, prompt: &str, _: &std::sync::atomic::AtomicBool) -> Result<hexel_providers::images::Drawn, hexel_providers::images::Refused> {
        if !prompt.contains("Three boxes") {
            return Err(hexel_providers::images::Refused { reason: "prompt", billed: None });
        }
        Ok(hexel_providers::images::Drawn { bytes: include_bytes!("../../reports/tests/kuva.jpg").to_vec(), cost: Some(10_000) })
    }
    fn search(&mut self, q: &str) -> hexel_policy::Result<(u16, Value)> {
        if q == "kävijälaskuri vika 2025" {
            return Ok((200, json!({"web":{"results":[{"url":"https://lehti.example/laskuri","title":"Laskuri rikki"}]}})));
        }
        if q == "kahden jonon vertailu" {
            return Ok((200, json!({"web":{"results":[{"url":"https://lehti.example/jonot","title":"Kaupan jonot"}]}})));
        }
        if q == "jaksotilasto" {
            return Ok((200, json!({"web":{"results":[{"url":"https://kunta.example/jaksot-2024","title":"Jaksot 2024"},{"url":"https://stats.example/jaksot-2025","title":"Jaksot 2025"}]}})));
        }
        if q == "annual statistics 2025" {
            return Ok((200, json!({"web":{"results":[{"url":"https://stats.example/annual","title":"Annual report"}]}})));
        }
        if q != "vuositilasto 2025" {
            return Err("query");
        }
        Ok((
            200,
            json!({"web":{"results":[{"url":"https://stats.example/report","description":"DO_NOT_KEEP 42 000"}]}}),
        ))
    }
    fn papers(&mut self, q: &str, _: &[Connector]) -> hexel_policy::Result<Vec<Value>> {
        if q == "visitor statistics" { Ok(vec![]) } else { Err("query") }
    }
    fn health(&mut self, r: Registry, q: &str) -> hexel_policy::Result<Vec<Value>> {
        if (r, q) == (Registry::Trials, "visitor statistics") { Ok(vec![]) } else { Err("query") }
    }
    fn notice(&mut self, doi: &str) -> hexel_policy::Result<Notice> {
        use hexel_tools::science::{Connector, UpdateKind, UpdateRecord};
        if doi != "10.1000/kavijat" {
            return Err("query");
        }
        Ok(Notice::Marked(UpdateRecord { kind: UpdateKind::Correction, notice_doi: None, notice_id: None, note: String::new(), date: Some("2026-01-02".into()), source: Connector::Crossref }))
    }
    fn read(&mut self, url: WebUrl) -> hexel_policy::Result<(WebUrl, String, Vec<u8>)> {
        if url.as_str() == "https://lehti.example/laskuri" {
            return Ok((url, "text/html".into(), "<article><p>Paikallislehti</p><p>Kävijälaskuri oli rikki tammikuussa 2025.</p></article>".as_bytes().to_vec()));
        }
        if url.as_str() == "https://lehti.example/jonot" {
            return Ok((url, "text/html".into(), "<article><p>Kauppalehti</p><p>Kahden satunnaisen jonon vertailu lyhensi pisintä jonoa kaupassa.</p></article>".as_bytes().to_vec()));
        }
        if let Some(year) = ["https://stats.example/jaksot-", "https://kunta.example/jaksot-"].iter().find_map(|p| url.as_str().strip_prefix(p)).and_then(|y| y.parse::<u32>().ok()) {
            let rows: String = (1..=14).map(|i| format!("<p>Vuoden {year} jakson {i} kävijämäärä oli {} 0{i:02}.</p>", year - 2_023)).collect();
            return Ok((url, "text/html".into(), format!("<article><p>Jaksotilasto {year}</p>{}<p>Kävijät laskettiin portin laskurilla vuonna {year}.</p></article>", rows.replace("1 001.", "1 010.")).into_bytes()));
        }
        if url.as_str() == "https://stats.example/annual" {
            return Ok((url, "text/html".into(), "<meta name=\"citation_doi\" content=\"10.1000/kavijat\"><article><p>Annual report</p><p>In 2025 there were 39,000 visitors.</p></article>".as_bytes().to_vec()));
        }
        if url.as_str() != "https://stats.example/report" {
            return Err("url");
        }
        Ok((
            url,
            "text/html".into(),
            "<meta name=\"citation_doi\" content=\"10.1000/kavijat\"><article><p>Vuosikertomus</p><p>Vuonna 2025 kävijöitä oli 39 000.</p></article>"
                .as_bytes()
                .to_vec(),
        ))
    }
}
