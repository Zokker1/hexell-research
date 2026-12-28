use super::*;
#[cfg(feature = "fixture")]
use hexel_engine::fixture::ReplayService as Live;
#[cfg(not(feature = "fixture"))]
use hexel_engine::research::Live;
use hexel_engine::research::{Calculator, Engine, Images, Terms};
use hexel_engine::{say, Lang};
use hexel_providers::adapters::Profile as ProviderProfile;
use serde_json::{json, Value};
fn service(_profile: ProviderProfile, _engine: Engine) -> Live {
    #[cfg(feature = "fixture")]
    {
        Live(CALCULATOR)
    }
    #[cfg(not(feature = "fixture"))]
    {
        Live(_profile, Some(pdf_text), Some(CALCULATOR), _engine)
    }
}
/// The calculator's folder in the application's own data. The user's Python installation is not touched.
static HOME: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
pub fn calculator_home(path: std::path::PathBuf) {
    let _ = HOME.set(path);
}
const CALCULATOR: Calculator = Calculator { ready: can_compute, run: compute, tools, experiment };
/// A positive result is remembered. A missing Python is checked again because the user may install it.
fn can_compute() -> bool {
    static FOUND: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    use std::sync::atomic::Ordering::Relaxed;
    if !FOUND.load(Relaxed) {
        FOUND.store(HOME.get().is_some_and(|h| hexel_compute::available(h)), Relaxed);
    }
    FOUND.load(Relaxed)
}
/// One calculation at a time: the isolation gives and removes the permission to the same calculator folder.
fn compute(code: &str, cases: &[Value], cancel: &std::sync::atomic::AtomicBool) -> Result<Vec<Value>, String> {
    static ONE: Mutex<()> = Mutex::new(());
    let _turn = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let runtime = hexel_compute::prepare_calculator(HOME.get().ok_or("laskimen kansio puuttuu")?).map_err(|e| e.to_string())?;
    hexel_compute::calculate(&runtime, code, cases, cancel).map_err(|e| e.to_string())
}
/// The laboratory's folder is beside the calculator. The libraries are copied there only for the first experiment.
fn lab() -> Result<std::path::PathBuf, String> {
    Ok(HOME.get().ok_or("laboratorion kansio puuttuu")?.with_file_name("laboratorio"))
}
fn tools() -> Result<Vec<String>, String> {
    hexel_compute::lab_tools(&lab()?).map_err(|e| e.to_string())
}
/// At most two experiments at the same time even if several studies are in progress: an experiment may use 2 GB of memory.
fn experiment(code: &str, seeds: &[u64], limit_s: u64, cancel: &std::sync::atomic::AtomicBool) -> Result<Value, String> {
    use std::sync::{atomic::Ordering::Relaxed, Condvar};
    static READY: Mutex<bool> = Mutex::new(false);
    static BUSY: (Mutex<usize>, Condvar) = (Mutex::new(0), Condvar::new());
    struct Turn;
    impl Drop for Turn {
        fn drop(&mut self) {
            *BUSY.0.lock().unwrap_or_else(|e| e.into_inner()) -= 1;
            BUSY.1.notify_one();
        }
    }
    let mut busy = BUSY.0.lock().unwrap_or_else(|e| e.into_inner());
    while *busy >= 2 {
        if cancel.load(Relaxed) {
            return Err("cancelled".into());
        }
        busy = BUSY.1.wait_timeout(busy, std::time::Duration::from_millis(200)).unwrap_or_else(|e| e.into_inner()).0;
    }
    *busy += 1;
    drop(busy);
    let _turn = Turn;
    let dir = lab()?;
    {
        // Once at launch: the libraries of the computer may have changed.
        let mut ready = READY.lock().unwrap_or_else(|e| e.into_inner());
        if !*ready {
            hexel_compute::prepare_lab(&dir).map_err(|e| e.to_string())?;
            *ready = true;
        }
    }
    hexel_compute::experiment(&dir, code, seeds, limit_s, cancel).map_err(|e| e.to_string())
}
/// The text of a PDF source from the isolated reader. A long page is divided into paragraphs that can be cited.
#[cfg_attr(feature = "fixture", allow(dead_code))]
fn pdf_text(data: &[u8]) -> Option<String> {
    let reader = std::env::current_exe().ok()?;
    let doc = hexel_documents::Selected::from_bytes("pdf", data)
        .and_then(|s| s.parse(&reader))
        .ok()?;
    let mut out = String::new();
    for r in doc["document"]["regions"].as_array()? {
        for part in paragraphs(r["text"].as_str().unwrap_or("")) {
            out.push_str(&part);
            out.push('\n');
        }
    }
    (!out.trim().is_empty()).then_some(out)
}
fn paragraphs(text: &str) -> Vec<String> {
    let mut out = vec![];
    let mut cur = String::new();
    for word in text.split_whitespace() {
        cur.push_str(word);
        let ended = word.ends_with(['.', '!', '?', ':']);
        if cur.len() > 1_200 || ended && cur.len() > 500 {
            out.push(std::mem::take(&mut cur));
        } else {
            cur.push(' ');
        }
    }
    if !cur.trim().is_empty() {
        out.push(cur.trim().into());
    }
    out
}
#[test]
fn pdf_paragraphs() {
    let long = "Tämä on virke numero yksi. ".repeat(60);
    let p = paragraphs(&long);
    assert!(p.len() > 2 && p.iter().all(|s| s.len() < 1_300 && s.ends_with('.')));
    assert_eq!(p.join(" "), long.trim());
    assert!(paragraphs("  \n ").is_empty());
}
/// The service's models with their limits and prices, so that the user does not have to enter them.
#[tauri::command]
pub async fn model_catalog(profile: ProviderProfile, model: Option<String>) -> Result<Vec<hexel_providers::catalog::Spec>, String> {
    use hexel_providers::catalog;
    // The application test without a network (mode models) gets an OpenRouter list that has free and paid models.
    if cfg!(feature = "fixture") && std::env::var_os("HEXEL_FIXTURE_CATALOG").is_some() && profile.provider == hexel_providers::adapters::Provider::Openrouter {
        let spec = |model: &str, price: i64| catalog::Spec { model: model.into(), context: 131_072, max_output: 16_384, input: price, output: 4 * price, cached: None, thinking: None, source: "OpenRouterin julkinen malliluettelo".into() };
        return Ok(vec![spec("kolmas/kallis", 3_000_000), spec("tekija/malli:free", 0), spec("tekija/iso", 1_000_000), spec("toinen/nopea:free", 0), spec("toinen/pieni", 100_000)]);
    }
    tauri::async_runtime::spawn_blocking(move || {
        let mut all = catalog::list(&profile)?;
        // The user's model name may be another spelling of the name in the list.
        if let Some(name) = model.filter(|m| !m.is_empty() && !all.iter().any(|s| s.model == *m)) {
            all.extend(catalog::builtin(profile.provider, &name).or_else(|| catalog::find(&all, &name)));
        }
        Ok(all)
    })
        .await
        .map_err(|_| "Yhteysvirhe")?
        .map_err(|e: &'static str| match e {
            "transport" => "Palveluun ei saada yhteyttä".into(),
            other => other.to_string(),
        })
}
/// Have the model key and the keys of the search services been saved, and can the computer calculate? The keys are not returned.
#[tauri::command(async)]
pub fn key_status(profile: ProviderProfile) -> Value {
    let online = std::env::var_os("HEXEL_OFFLINE").is_none();
    json!({
        "model": profile.local() || online && profile.key().is_ok_and(|v| v.exists()),
        // The text model has a key of its own. Otherwise OpenRouter uses the one saved for pictures.
        "own": online && profile.vault().is_ok_and(|v| v.exists()),
        "brave": cfg!(feature = "fixture") || online && Engine::Brave.vault().exists(),
        "tavily": cfg!(feature = "fixture") || online && Engine::Tavily.vault().exists(),
        "compute": can_compute(),
        "pictures": cfg!(feature = "fixture") || online && hexel_providers::vault::Vault::pictures().exists(),
    })
}
/// The model's backend providers in OpenRouter. Public information, does not require a key.
#[tauri::command]
pub async fn model_routes(model: String) -> Result<Vec<hexel_providers::catalog::Route>, String> {
    if cfg!(feature = "fixture") {
        return Ok(vec![hexel_providers::catalog::Route { slug: "tarjoaja".into(), name: "Tarjoaja".into() }]);
    }
    tauri::async_runtime::spawn_blocking(move || hexel_providers::catalog::routes(&model))
        .await
        .map_err(|_| "Yhteysvirhe")?
        .map_err(String::from)
}
/// The account's free model requests today. Costs nothing and uses no requests.
#[tauri::command]
pub async fn free_quota(profile: ProviderProfile) -> Result<Option<hexel_providers::catalog::Quota>, String> {
    if cfg!(feature = "fixture") {
        return Ok(Some(hexel_providers::catalog::Quota { used: 3, limit: 50 }));
    }
    tauri::async_runtime::spawn_blocking(move || hexel_providers::catalog::quota(&profile))
        .await
        .map_err(|_| "Yhteysvirhe")?
        .map_err(String::from)
}
#[tauri::command]
pub fn picture_key(secret: Option<String>) -> Result<(), String> {
    user_vault()?;
    let vault = hexel_providers::vault::Vault::pictures();
    match secret {
        Some(key) => vault.set(&key),
        None => vault.delete(),
    }
    .map_err(String::from)
}
/// The image model's current price (micro-USD / picture) from OpenRouter's public catalogue. Does not require a key.
#[tauri::command]
pub async fn picture_price(model: String) -> Result<Option<i64>, String> {
    tauri::async_runtime::spawn_blocking(move || hexel_providers::images::listing(&model).map(|v| hexel_providers::images::price(&v)))
        .await
        .map_err(|_| "Yhteysvirhe")?
        .map_err(String::from)
}
/// One picture of the report for the view.
#[tauri::command]
pub fn picture_get(db: Db<'_>, id: String, name: String) -> Result<String, String> {
    let (kind, data) = db.lock().map_err(|_| "Lukittu")?.picture_data(&id, &name).map_err(|_| "Kuvaa ei löytynyt")?;
    Ok(format!("data:image/{kind};base64,{data}"))
}
/// Pictures requested by the user for a finished report. Makes paid requests only from this press.
#[tauri::command]
pub async fn picture_add(
    state: tauri::State<'_, Profile>,
    ws: tauri::State<'_, crate::workspace::Workspace>,
    id: String,
    images: Images,
    wish: String,
) -> Result<usize, String> {
    let path = state.0.with_file_name("library.sqlite");
    let root = ws.root();
    tauri::async_runtime::spawn_blocking(move || {
        let mut c = Store::open(&path).map_err(|_| "Tietokanta")?;
        let terms = c.terms(&id).map_err(|_| "Tuntematon tutkimus")?;
        let made = c.add_pictures(&id, &images, &wish, &service(terms.profile.clone(), terms.engine)).map_err(|e| match e.to_string() {
            s if s.ends_with('.') => s,
            _ => "Kuvien teko keskeytyi.".into(),
        })?;
        resave(&c, root, &id);
        Ok(made)
    })
    .await
    .map_err(|_| "Kuvien teko keskeytyi.".to_string())?
}
#[tauri::command]
pub fn picture_remove(db: Db<'_>, ws: tauri::State<'_, crate::workspace::Workspace>, id: String, key: usize) -> Result<bool, String> {
    let mut c = db.lock().map_err(|_| "Lukittu")?;
    let gone = c.picture_remove(&id, key).map_err(|_| "Kuvaa ei voitu poistaa")?;
    resave(&c, ws.root(), &id);
    Ok(gone)
}
/// Updates the report of the working folder when the pictures changed.
fn resave(c: &Store, root: Option<std::path::PathBuf>, id: &str) {
    let Some(root) = root else { return };
    let saved = c
        .get(id)
        .map_err(|e| e.to_string())
        .and_then(|r| crate::workspace::run_dir(&root, id, &r.objective, now()))
        .and_then(|dir| save_latest(c, id, &dir));
    if let Err(e) = saved {
        eprintln!("Työkansio {id}: {e}");
    }
}
/// Opens the source in the default browser. Only an https address that has a domain is valid.
#[tauri::command]
pub fn open_link(url: String) -> Result<(), String> {
    let target = safe_link(&url).ok_or("Osoitetta ei voi avata")?;
    std::process::Command::new("explorer.exe")
        .arg(target)
        .spawn()
        .map(|_| ())
        .map_err(|_| "Selain ei käynnistynyt".into())
}
fn safe_link(url: &str) -> Option<String> {
    let u = https_url(url)?;
    let s = u.to_string();
    (!s.contains(['"', '\'', '\\', ' ', '^', '`'])).then_some(s)
}
fn https_url(url: &str) -> Option<tauri::Url> {
    let u = tauri::Url::parse(url).ok()?;
    (u.scheme() == "https" && u.domain().is_some() && u.username().is_empty() && u.password().is_none())
        .then_some(u)
}
#[test]
fn links() {
    assert!(safe_link("https://example.org/a?b=c&d=1").is_some());
    for bad in ["http://example.org", "file:///C:/Windows/system32/calc.exe", "calc.exe", "https://a@example.org", "https://127.0.0.1/"] {
        assert!(safe_link(bad).is_none(), "{bad}");
    }
}
/// The collected notes, the sources read and the searches.
#[tauri::command]
pub fn library_get(db: Db<'_>, id: String) -> Result<Value, String> {
    db.lock()
        .map_err(|_| "Lukittu")?
        .library(&id)
        .map_err(|_| "Muistiinpanoja ei voitu lukea".into())
}
#[tauri::command]
pub fn adapter_key(profile: ProviderProfile, secret: Option<String>) -> Result<(), String> {
    user_vault()?;
    let vault = profile.vault()?;
    match secret {
        Some(key) => vault.set(&key),
        None => vault.delete(),
    }
    .map_err(String::from)
}
#[tauri::command]
pub fn adapter_info(profile: ProviderProfile, model: String) -> Result<Value, String> {
    let url = profile.endpoint(&model)?;
    let configured = profile.local() || user_vault().is_ok() && profile.key()?.exists();
    Ok(
        json!({"endpoint":url.as_str(),"model":model,"configured":configured,"native":profile.native_tools()}),
    )
}
#[tauri::command]
pub fn search_key(engine: Engine, secret: Option<String>) -> Result<(), String> {
    user_vault()?;
    let vault = engine.vault();
    match secret {
        Some(key) => vault.set(&key),
        None => vault.delete(),
    }
    .map_err(String::from)
}
/// The folder of the study in the working folder, if the user has chosen one.
pub fn run_folder(ws: &crate::workspace::Workspace, c: &Store, id: &str) -> Result<Option<std::path::PathBuf>, String> {
    let Some(root) = ws.root() else { return Ok(None) };
    let objective = c.get(id).map_err(|_| "Tuntematon tutkimus")?.objective;
    crate::workspace::run_dir(&root, id, &objective, now()).map(Some)
}
/// Writes the newest report to the working folder (raportti.md is always replaced with the newest).
pub fn save_latest(c: &Store, id: &str, dir: &std::path::Path) -> Result<std::path::PathBuf, String> {
    let seq = c.latest_seq(id).map_err(|_| "Versio puuttuu")?;
    let report = c.report_at(id, seq).map_err(|_| "Raporttia ei löytynyt")?;
    save_pictures(&report, &dir.join(picture_folder(report.lang)))?;
    let l = c.lang(id);
    let path = dir.join(l.pick("raportti.md", "report.md"));
    crate::workspace::write_replace(&path, report.markdown().as_bytes())?;
    if let Some(notes) = c.notebook(id).map_err(|_| "Muistiinpanoja ei voitu lukea")? {
        crate::workspace::write_replace(&dir.join(l.pick("muistiinpanot.md", "notes.md")), notes.as_bytes())?;
    }
    save_programs(&c.library(id).map_err(|_| "Kokeita ei voitu lukea")?, &dir.join(l.pick("kokeet", "experiments")), l)?;
    // The requested PDF and Word files are made when the report is finished.
    let run = c.get(id).map_err(|_| "Tuntematon tutkimus")?;
    if run.terminal() {
        if let Ok(terms) = c.terms(id) {
            for format in terms.files(&run.objective) {
                let (ext, bytes) = render(&report, id, format)?;
                let name = say!(l, "raportti.{ext}", "report.{ext}");
                crate::workspace::write_replace(&dir.join(&name), &bytes)
                    .map_err(|_| format!("{name} on auki toisessa ohjelmassa tai kansioon ei voi kirjoittaa"))?;
            }
        }
    }
    Ok(path)
}
use hexel_engine::picture_folder;
/// The programs of the accepted experiments beside the report, so that the experiment can be repeated by oneself.
fn save_programs(library: &Value, dir: &std::path::Path, l: Lang) -> Result<(), String> {
    for h in library["trials"].as_array().into_iter().flatten().filter(|h| h["done"] == true) {
        std::fs::create_dir_all(dir).map_err(|_| "Kokeiden kansiota ei voitu luoda")?;
        let line = |v: &Value| v.as_str().unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" ");
        let tools: Vec<_> = h["tools"].as_array().into_iter().flatten().map(&line).collect();
        let seeds = h["repeats"].as_u64().unwrap_or(1);
        let text = say!(
            l,
            "# Koe {}. {}\n# Tulos: {}\n# Ympäristö: {}\n# Hexell ajoi tämän eristettynä siemenluvuilla 1–{seeds}. Lue ohjelma läpi ennen kuin ajat sen itse.\n\n{}\n\nif __name__ == \"__main__\":\n    for seed in range(1, {}):\n        print(seed, run(seed))\n",
            "# Experiment {}. {}\n# Result: {}\n# Environment: {}\n# Hexell ran this in isolation with the seeds 1–{seeds}. Read the program through before you run it yourself.\n\n{}\n\nif __name__ == \"__main__\":\n    for seed in range(1, {}):\n        print(seed, run(seed))\n",
            h["n"], line(&h["question"]), line(&h["finding"]), tools.join(", "), h["code"].as_str().unwrap_or("").trim_end(), seeds + 1
        );
        let path = dir.join(say!(l, "koe-{}.py", "experiment-{}.py", h["n"]));
        if std::fs::read(&path).ok().as_deref() != Some(text.as_bytes()) {
            crate::workspace::write_replace(&path, text.as_bytes())?;
        }
    }
    Ok(())
}
/// Writes the pictures of the report beside the Markdown file. An unchanged file is not touched.
fn save_pictures(report: &hexel_engine::Report, dir: &std::path::Path) -> Result<(), String> {
    if !report.pictures.is_empty() {
        std::fs::create_dir_all(dir).map_err(|_| "Kuvien kansiota ei voitu luoda")?;
    }
    for p in &report.pictures {
        let path = dir.join(&p.name);
        if std::fs::read(&path).ok().as_deref() != Some(&p.bytes) {
            crate::workspace::write_replace(&path, &p.bytes)?;
        }
    }
    Ok(())
}
fn render(report: &hexel_engine::Report, id: &str, format: &str) -> Result<(&'static str, Vec<u8>), String> {
    Ok(match format {
        "html" => ("html", report.html().into_bytes()),
        "pdf" => ("pdf", report.pdf()),
        "docx" => ("docx", report.docx().map_err(|_| "DOCX-vienti epäonnistui")?),
        "xlsx" => ("xlsx", report.xlsx().map_err(|_| "XLSX-vienti epäonnistui")?),
        "csv" => ("csv", report.csv().into_bytes()),
        "json" => (
            "json",
            serde_json::to_vec_pretty(&report.json()).map_err(|_| "JSON-vienti epäonnistui")?,
        ),
        "bundle" => (
            "zip",
            report
                .repro_bundle(id, &[])
                .map_err(|_| "Toistopaketti epäonnistui")?,
        ),
        _ => return Err("Tuntematon vientimuoto".into()),
    })
}
/// The reason shown to the user for why the work was interrupted.
fn cause(detail: &str, l: Lang) -> String {
    match detail {
        "budget" => l.pick("Kuluraja ei riitä seuraavaan varaukseen", "The spending limit is not enough for the next step").to_string(),
        "quota" => l.pick("Hakukiintiö tai palvelun käyttöraja tuli vastaan", "The search quota or a usage limit of the service was reached").to_string(),
        "unauthorized" => l.pick("Palvelu hylkäsi avaimen. Tarkista avain asetuksista ja jatka.", "The service rejected the key. Check the key in the settings and continue.").to_string(),
        "search key" => l.pick("Hakupalvelu hylkäsi avaimen. Tarkista verkkohaun avain asetuksista ja jatka.", "The search service rejected the key. Check the web search key in the settings and continue.").to_string(),
        "search limit" => l.pick("Hakupalvelun kiintiö tai kuluraja on täynnä. Kerätty tieto on tallessa. Jatka, kun kiintiö on uusiutunut, tai aloita uusi tutkimus ilman verkkohakua.", "The quota or spending limit of the search service has been used up. The information collected is saved. Continue when the quota has been renewed, or start a new study without web search.").to_string(),
        "balance" => l.pick("Mallipalvelun saldo tai käyttöraja on täynnä. Lisää saldoa palvelussa ja jatka.", "The balance or usage limit of the model service has run out. Add balance in the service and continue.").to_string(),
        "daily" => l.pick("Ilmaisen mallin päivän pyynnöt on käytetty. Kiintiö nollautuu kello 2 yöllä Suomen talviaikaa (kesäaikana kello 3). Kerätty tieto on tallessa, jatka silloin.", "Today\'s requests of the free model have been used. The quota resets at 00:00 UTC. The information collected is saved, continue then.").to_string(),
        "crowded" => l.pick("Ilmainen malli on niin ruuhkainen, ettei se vastannut noin tuntiin. Kerätty tieto on tallessa, jatka myöhemmin.", "The free model is so overloaded that it did not answer for about an hour. The information collected is saved, continue later.").to_string(),
        "training" => l.pick("OpenRouter-tilisi tietosuoja-asetus estää tämän mallin, koska sen tarjoaja saa käyttää lähetettyjä tekstejä koulutukseen. Voit sallia sen osoitteessa openrouter.ai/settings/privacy ja jatkaa, tai aloittaa uuden tutkimuksen toisella mallilla.", "The privacy setting of your OpenRouter account blocks this model, because its provider may use the texts sent to it for training. You can allow it at openrouter.ai/settings/privacy and continue, or start a new research with another model.").to_string(),
        // A study keeps the model and permission of the moment it was started (D52), so a change of settings does not help to continue.
        "unavailable" => l.pick("Mallin tarjoaja ei juuri nyt palvele tätä mallia, joten mallipalvelu torjui pyynnön. Vika on palvelun päässä eikä asetuksissasi. Tutkimus käyttää aloitushetken mallia: jatka myöhemmin, kun malli toimii taas, tai aloita uusi tutkimus toisella mallilla. Kerätty tieto on tallessa.", "The provider of this model is not serving it right now, so the model service declined the request. The fault is on the service's side, not in your settings. The research keeps the model it started with: continue later when the model works again, or start a new research with another model. The information collected is saved.").to_string(),
        "rejected" => l.pick("Mallipalvelu ei hyväksynyt pyyntöä. Tutkimus käyttää aloitushetken mallia, joten asetusten muutos koskee vain uusia tutkimuksia. Aloita uusi tutkimus toisella mallilla tai jatka myöhemmin. Kerätty tieto on tallessa.", "The model service did not accept the request. The research keeps the model it started with, so a change in the settings applies only to new research. Start a new research with another model or continue later. The information collected is saved.").to_string(),
        "transport" | "stream" | "unknown billing" => l.pick("Yhteys mallipalveluun katkesi. Kerätty tieto on tallessa, voit jatkaa.", "The connection to the model service was lost. The information collected is saved, and you can continue.").to_string(),
        "incomplete" => l.pick("Mallin vastaus katkesi, eikä palvelu ilmoittanut sen hintaa. Siksi pyyntöä ei toistettu itsestään. Kerätty tieto on tallessa, voit jatkaa.", "The model\'s reply was cut off, and the service did not report its price. That is why the request was not repeated by itself. The information collected is saved, and you can continue.").to_string(),
        "Tarvitaan uusi hakutapa" => l.pick("Uusi hakutapa tai tarkennus tarvitaan", "A new way of searching or a more precise question is needed").to_string(),
        _ => say!(
            l,
            "Työ keskeytyi: {}",
            "The work was interrupted: {}",
            detail.chars().take(300).collect::<String>()
        ),
    }
}
pub fn launch(path: std::path::PathBuf, id: String, epoch: u64, out: Option<std::path::PathBuf>) {
    std::thread::spawn(move || {
        let Ok(mut worker) = Store::open(&path) else {
            return;
        };
        let Ok(terms) = worker.terms(&id) else { return };
        let l = terms.lang;
        let result = worker.investigate(&id, epoch, &mut service(terms.profile.clone(), terms.engine), now);
        if let Err(error) = &result {
            let detail = error.to_string();
            let reason = cause(&detail, l);
            eprintln!("Tutkimus {id}: {detail}");
            let _ = worker.hold(&id, epoch, &reason, now());
        }
        if let Some(dir) = out {
            if let Err(e) = save_latest(&worker, &id, &dir) {
                eprintln!("Työkansio: {e}");
            }
        }
    });
}
/// Finishing: writes a summary of the evidence so far and ends the run.
pub fn finalize(path: std::path::PathBuf, id: String, epoch: u64, root: Option<std::path::PathBuf>) {
    std::thread::spawn(move || {
        let Ok(mut worker) = Store::open(&path) else {
            return;
        };
        let Ok(terms) = worker.terms(&id) else { return };
        if let Err(e) = worker.synthesize(&id, epoch, &mut service(terms.profile.clone(), terms.engine), now()) {
            eprintln!("Yhteenveto {id}: {e}");
            // A broken-off writing is shown to the user, and it can be requested again.
            let l = terms.lang;
            let why = say!(l, "Raportin kirjoittaminen keskeytyi. {}", "Writing the report was interrupted. {}", cause(&e.to_string(), l));
            if let Err(e) = worker.halt(&id, &format!("halt-{epoch}"), epoch, &why, now()) {
                eprintln!("Yhteenveto {id}: {e}");
            }
            return;
        }
        match worker.finish_pictures(&id, &service(terms.profile.clone(), terms.engine), now()) {
            Ok(_) => {}
            Err(e) => eprintln!("Kuvat {id}: {e}"),
        }
        resave(&worker, root, &id);
    });
}
#[tauri::command]
pub fn research_start(
    db: Db<'_>,
    state: tauri::State<'_, Profile>,
    id: String,
    objective: String,
    terms: Terms,
    doc: tauri::State<'_, Document>,
    attachment: Option<(String, usize, bool)>,
    ws: tauri::State<'_, crate::workspace::Workspace>,
) -> Result<(), String> {
    if id.len() != 40
        || !id.starts_with("web-")
        || !id[4..].bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')
    {
        return Err("Tunniste".into());
    }
    let selected = if let Some((version, index, approved)) = attachment {
        let data = doc.0.lock().map_err(|_| "Lukittu")?;
        Some(
            hexel_documents::permitted(&data, &version, index, approved)
                .map_err(|e| e.to_string())?,
        )
    } else {
        None
    };
    let mut controller = db.lock().map_err(|_| "Lukittu")?;
    let r = controller
        .research_create(&id, &objective, &terms, &service(terms.profile.clone(), terms.engine))
        .map_err(|e| e.to_string())?;
    if let Some((locator, body)) = selected {
        if controller
            .attach(&id, r.epoch, locator, body, &terms)
            .is_err()
        {
            let _ = controller.hold(&id, r.epoch, terms.lang.pick("Liitteen tallennus epäonnistui", "The attachment could not be saved"), now());
            return Err("Liitteen tallennus epäonnistui".into());
        }
    }
    let out = run_folder(&ws, &controller, &id)?;
    drop(controller);
    launch(state.0.with_file_name("library.sqlite"), id, r.epoch, out);
    Ok(())
}
#[tauri::command]
pub async fn source_get(
    state: tauri::State<'_, Profile>,
    id: String,
    seq: i64,
    key: String,
    index: usize,
) -> Result<String, String> {
    if seq <= 0 {
        return Err("Versio".into());
    }
    let path = state.0.with_file_name("library.sqlite");
    tauri::async_runtime::spawn_blocking(move || {
        let c = Store::open(&path).map_err(|_| "Tietokanta")?;
        c.reread(&id, seq, &key, index, &mut service(Default::default(), Default::default()))
            .map_err(|_| "Alkuperäinen sivu on muuttunut tai siihen ei saada yhteyttä".to_string())
    })
    .await
    .map_err(|_| "Luku epäonnistui")?
}
#[tauri::command]
pub fn report_get(db: Db<'_>, id: String, seq: i64, older: Option<i64>) -> Result<Value, String> {
    if seq <= 0 || older.is_some_and(|s| s <= 0) {
        return Err("Virheellinen versio".into());
    }
    let c = db.lock().map_err(|_| "Lukittu")?;
    let report = c.report_at(&id, seq).map_err(|_| "Raporttia ei löytynyt")?;
    let changed = older
        .and_then(|n| c.report_at(&id, n).ok())
        .map(|r| report.changes(&r));
    let sections:Vec<_>=report.order.iter().filter_map(|k|report.sections.get(k).map(|p|json!({"key":k,"heading":p.heading,"claim":p.claim,"version":p.version,"open":p.open,"sources":p.sources,"notes":p.notes}))).collect();
    let cost = c.costs(&id).map_err(|_| "Kulut eivät saatavilla")?;
    let tokens = c.tokens(&id).map_err(|_| "Kulut eivät saatavilla")?;
    Ok(
        json!({"pictures":c.picture_list(&id).map_err(|_| "Kuvia ei voitu lukea")?,"sections":sections,"synthesis":report.synthesis,"partial":report.partial,"unsourced":report.unsourced,"lang":report.lang,"markdown":report.markdown(),"changed":changed,"cost":cost,"tokens":tokens,"limit":c.terms(&id).ok().map(|t|t.limit)}),
    )
}
#[tauri::command]
pub fn report_export(
    db: Db<'_>,
    state: tauri::State<'_, Profile>,
    ws: tauri::State<'_, crate::workspace::Workspace>,
    id: String,
    seq: i64,
) -> Result<String, String> {
    if seq <= 0
        || id.len() != 40
        || !id.starts_with("web-")
        || !id[4..].bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')
    {
        return Err("Tunniste".into());
    }
    let c = db.lock().map_err(|_| "Lukittu")?;
    let report = c.report_at(&id, seq).map_err(|_| "Versio puuttuu")?;
    let mut body = report.markdown();
    // The application's own folder is shared by all studies, so the pictures get a folder of their own.
    let (path, pictures) = match run_folder(&ws, &c, &id)? {
        Some(dir) => (dir.join(say!(c.lang(&id), "raportti-v{seq}.md", "report-v{seq}.md")), dir.join(picture_folder(report.lang))),
        None => {
            let folder = picture_folder(report.lang);
            let own = format!("{id}-{folder}");
            body = body.replace(&format!("]({folder}/"), &format!("]({own}/"));
            (state.0.with_file_name(format!("{id}-{seq}.md")), state.0.with_file_name(own))
        }
    };
    drop(c);
    save_pictures(&report, &pictures)?;
    crate::workspace::write_new(&path, body.as_bytes()).map(|p| p.display().to_string())
}
#[tauri::command]
pub fn report_export_format(
    db: Db<'_>,
    state: tauri::State<'_, Profile>,
    ws: tauri::State<'_, crate::workspace::Workspace>,
    id: String,
    seq: i64,
    format: String,
) -> Result<String, String> {
    if seq <= 0
        || id.len() != 40
        || !id.starts_with("web-")
        || !id[4..].bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')
    {
        return Err("Tunniste".into());
    }
    let c = db.lock().map_err(|_| "Lukittu")?;
    let report = c.report_at(&id, seq).map_err(|_| "Versio puuttuu")?;
    let folder = run_folder(&ws, &c, &id)?;
    drop(c);
    let (ext, bytes) = render(&report, &id, &format)?;
    let path = match folder {
        Some(dir) => dir.join(say!(report.lang, "raportti-v{seq}.{ext}", "report-v{seq}.{ext}")),
        None => state.0.with_file_name(format!("{id}-{seq}.{ext}")),
    };
    crate::workspace::write_new(&path, &bytes).map(|p| p.display().to_string())
}
#[tauri::command]
pub fn run_delete(db: Db<'_>, id: String, confirmation: String) -> Result<String, String> {
    let receipt = db
        .lock()
        .map_err(|_| "Lukittu")?
        .delete_run(&id, &confirmation)
        .map_err(|e| if e.to_string() == "running" { "Tutkimus on käynnissä. Pidä tauko tai lopeta se ennen poistamista." } else { "Vahvistus ei täsmää tai tutkimusta ei voitu poistaa" })?;
    Ok(receipt.note)
}

#[tauri::command]
pub fn workspace_get(ws: tauri::State<'_, crate::workspace::Workspace>) -> Option<String> {
    ws.root().map(|p| p.display().to_string())
}
#[tauri::command]
pub async fn workspace_pick(ws: tauri::State<'_, crate::workspace::Workspace>) -> Result<Option<String>, String> {
    let picked = tauri::async_runtime::spawn_blocking(hexel_documents::pick_folder)
        .await
        .map_err(|_| "Kansionvalinta ei käynnistynyt")?
        .map_err(|e| e.to_string())?;
    Ok(ws.set(Some(picked))?.map(|p| p.display().to_string()))
}
#[tauri::command]
pub fn workspace_set(ws: tauri::State<'_, crate::workspace::Workspace>, path: Option<String>) -> Result<Option<String>, String> {
    Ok(ws.set(path.map(std::path::PathBuf::from))?.map(|p| p.display().to_string()))
}
/// Opens the working folder (or the study's own folder) in File Explorer.
#[tauri::command]
pub fn workspace_open(db: Db<'_>, ws: tauri::State<'_, crate::workspace::Workspace>, id: Option<String>) -> Result<String, String> {
    let dir = match id {
        Some(id) => {
            let c = db.lock().map_err(|_| "Lukittu".to_string())?;
            run_folder(&ws, &c, &id)?
        }
        None => ws.root(),
    }
    .ok_or("Työkansiota ei ole valittu")?;
    std::process::Command::new("explorer.exe")
        .arg(&dir)
        .spawn()
        .map_err(|_| "Resurssienhallinta ei käynnistynyt")?;
    Ok(dir.display().to_string())
}
/// Saves the newest report to the working folder at once.
#[tauri::command]
pub fn workspace_save(db: Db<'_>, ws: tauri::State<'_, crate::workspace::Workspace>, id: String) -> Result<String, String> {
    let c = db.lock().map_err(|_| "Lukittu")?;
    let dir = run_folder(&ws, &c, &id)?.ok_or("Työkansiota ei ole valittu")?;
    save_latest(&c, &id, &dir).map(|p| p.display().to_string())
}
