#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#[cfg(test)]
mod english;
mod research;
mod workspace;
use hexel_engine::Controller as Store;
use std::sync::Mutex;
use tauri::Manager;
#[tauri::command]
fn run_list(db: tauri::State<'_, Mutex<Store>>) -> Result<Vec<String>, String> {
    db.lock()
        .map_err(|_| "Tietokanta lukittu")?
        .list()
        .map_err(|_| "Kirjastoa ei voitu avata".into())
}

#[tauri::command]
fn app_info() -> serde_json::Value {
    serde_json::json!({"version":hexel_core::VERSION,"schema":1,"capabilities":["local"],"network":false})
}
#[tauri::command]
fn zoom_set(window: tauri::WebviewWindow, factor: f64) -> Result<(), String> {
    if !(0.5..=3.0).contains(&factor) {
        return Err("Koko voi olla 50–300 %".into());
    }
    window
        .set_zoom(factor)
        .map_err(|_| "Kokoa ei voitu muuttaa".into())
}
use hexel_core::{Event, Lang, Phase, Run};
fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
type Db<'a> = tauri::State<'a, Mutex<Store>>;
#[tauri::command]
fn run_create(db: Db<'_>, id: String, objective: String, lang: Option<Lang>) -> Result<Run, String> {
    if objective.trim().is_empty() || id.len() != 36 || id.starts_with("web-") {
        return Err("Anna tutkimuskysymys".into());
    }
    db.lock()
        .map_err(|_| "Lukittu")?
        .create_in(lang.unwrap_or_default(), &id, &objective, None)
        .map_err(|_| "Tallennus epäonnistui".into())
}
#[tauri::command]
fn run_snapshot(db: Db<'_>, id: String) -> Result<Run, String> {
    db.lock()
        .map_err(|_| "Lukittu")?
        .get(&id)
        .map(|run| Run { graph: None, ..run })
        .map_err(|_| "Tuntematon tutkimus".into())
}
#[tauri::command]
fn run_command(
    state: tauri::State<'_, Profile>,
    ws: tauri::State<'_, workspace::Workspace>,
    db: Db<'_>,
    id: String,
    key: String,
    action: Event,
) -> Result<Run, String> {
    match &action {
        Event::Stop
        | Event::Pause
        | Event::Resume
        | Event::Finish { .. }
        | Event::Compose
        | Event::Extend { .. } => {}
        Event::Steer { retain, .. } if retain.is_empty() => {}
        _ => return Err("Ei sallittu".into()),
    }
    let mut c = db.lock().map_err(|_| "Lukittu")?;
    let old = c.get(&id).map_err(|_| "Tuntematon tutkimus")?;
    let run = if matches!(action, Event::Compose) { c.complete_report(&id, &key, now()) } else { c.apply(&id, &key, action, now()) }
        .map_err(|_| "Toimintoa ei voitu tehdä nykyisessä tilassa")?;
    if id.starts_with("web-") && run.phase == Phase::Finalizing && run.epoch != old.epoch {
        drop(c);
        research::finalize(state.0.with_file_name("library.sqlite"), id, run.epoch, ws.root());
        return Ok(run);
    }
    if id.starts_with("web-") && run.accepts_work() && run.epoch != old.epoch {
        let out = research::run_folder(&ws, &c, &id).ok().flatten();
        drop(c);
        research::launch(state.0.with_file_name("library.sqlite"), id, run.epoch, out);
    }
    Ok(run)
}
#[tauri::command]
fn run_events(db: Db<'_>, id: String, after: i64) -> Result<Vec<(i64, serde_json::Value)>, String> {
    let c = db.lock().map_err(|_| "Lukittu")?;
    let restarts = c.restarts(&id).map_err(|_| "Tapahtumien luku epäonnistui")?;
    c.events(&id, after)
        .map(|rows| {
            // The user interface reads the report separately. The whole report is not transferred in every event.
            rows.into_iter()
                .map(|(seq, mut run)| {
                    if let Some(o) = run.as_object_mut() {
                        o.remove("graph");
                        if restarts.contains(&seq) {
                            o.insert("restart".into(), true.into());
                        }
                    }
                    (seq, run)
                })
                .collect()
        })
        .map_err(|_| "Tapahtumien luku epäonnistui".into())
}
fn demo_tick(store: &mut Store) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let time = now();
    for id in store.list()? {
        let r = store.get(&id)?;
        let (first, fixed) = (r.lang.pick("Alkuperäinen julkaisu", "Original publication"), r.lang.pick("Korjaus", "Correction"));
        if r.terminal() {
            continue;
        }
        let event = if r.finish_by.or(r.deadline).is_some_and(|d| time >= d) {
            Event::Tick
        } else if id.starts_with("web-") {
            continue;
        } else if time.saturating_sub(r.observed_at) < 4 {
            continue;
        } else if r.phase == Phase::Reviewing {
            Event::Review {
                accepted: r.facts.contains_key(fixed)
                    && r.facts.contains_key(first)
                    && r.facts.contains_key("root"),
            }
        } else if r.accepts_work() {
            if let Some(q) = r.questions.first() {
                let text = match q.as_str() {
                    "root" => r.lang.pick("Demoaineisto sisältää kaksi versiota samasta tilastosta.", "The demo material contains two versions of the same statistic."),
                    q if q == first => r.lang.pick("Ensimmäinen julkaisu ilmoittaa 42 000 kävijää.", "The first publication reports 42,000 visitors."),
                    _ => r.lang.pick("Korjaus alentaa luvun 39 000 kävijään. Erotus on 3 000.", "The correction lowers the figure to 39,000 visitors. The difference is 3,000."),
                };
                Event::Finding {
                    id: q.clone(),
                    epoch: r.epoch,
                    text: text.into(),
                }
            } else if !r.facts.contains_key(first) {
                Event::Question {
                    id: first.into(),
                }
            } else if !r.facts.contains_key(fixed) {
                Event::Question {
                    id: fixed.into(),
                }
            } else {
                Event::Propose
            }
        } else {
            continue;
        };
        store.apply(&id, &format!("demo-{}-{}", r.epoch, r.rev), event, time)?;
    }
    Ok(())
}
struct Profile(std::path::PathBuf);
#[tauri::command]
fn profile_save(
    state: tauri::State<'_, Profile>,
    roles: std::collections::BTreeMap<String, String>,
) -> Result<(), String> {
    if roles.len() != 4
        || !["director", "researcher", "reviewer", "writer"]
            .iter()
            .all(|r| {
                roles.get(*r).is_some_and(|m| {
                    !m.is_empty()
                        && m.len() < 128
                        && m.bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
                })
            })
    {
        return Err("Tarkista mallien nimet".into());
    }
    let tmp = state.0.with_extension("tmp");
    std::fs::write(&tmp, serde_json::to_vec(&roles).unwrap())
        .and_then(|_| std::fs::rename(tmp, &state.0))
        .map_err(|_| "Profiilin tallennus epäonnistui".into())
}
#[tauri::command]
fn profile_get(state: tauri::State<'_, Profile>) -> Result<serde_json::Value, String> {
    if !state.0.exists() {
        return Ok(
            serde_json::json!({"director":"deepseek-flash","researcher":"deepseek-flash","reviewer":"deepseek-flash","writer":"deepseek-flash"}),
        );
    }
    serde_json::from_slice(&std::fs::read(&state.0).map_err(|_| "Profiilin luku epäonnistui")?)
        .map_err(|_| "Virheellinen profiili".into())
}
fn user_vault() -> Result<hexel_providers::vault::Vault, String> {
    if std::env::var_os("HEXEL_OFFLINE").is_some() {
        return Err("Offline-testi".into());
    }
    Ok(hexel_providers::vault::Vault::deepseek())
}
#[tauri::command]
fn secret_set(secret: String) -> Result<(), String> {
    user_vault()?.set(&secret).map_err(String::from)
}
#[tauri::command]
fn secret_delete() -> Result<(), String> {
    user_vault()?.delete().map_err(String::from)
}
#[tauri::command]
fn provider_list() -> serde_json::Value {
    hexel_providers::public_status(user_vault().is_ok_and(|v| v.exists()))
}
#[tauri::command]
async fn provider_models() -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(hexel_providers::models)
        .await
        .map_err(|_| "Yhteysvirhe")?
        .map_err(String::from)
}
#[tauri::command]
fn tool_list() -> Vec<serde_json::Value> {
    let flag = std::sync::atomic::AtomicBool::new(false);
    hexel_tools::Context {
        run: "demo",
        epoch: 0,
        rights: &[hexel_tools::Right::Local],
        cancelled: &flag,
    }
    .search("")
}
#[tauri::command]
fn science_list() -> Vec<serde_json::Value> {
    hexel_tools::science::capabilities()
}
#[tauri::command]
fn data_market_list() -> Vec<serde_json::Value> {
    hexel_tools::data::capabilities()
}
#[tauri::command]
fn compute_list() -> Vec<serde_json::Value> {
    hexel_experiments::capabilities()
}
#[tauri::command]
fn extensions_list() -> Vec<serde_json::Value> {
    hexel_tools::mcp::extension_capabilities()
}
struct Document(Mutex<serde_json::Value>);
#[tauri::command]
async fn document_pick(doc: tauri::State<'_, Document>) -> Result<serde_json::Value, String> {
    let v =
        tauri::async_runtime::spawn_blocking(|| -> hexel_documents::Result<serde_json::Value> {
            let selected = hexel_documents::Selected::pick()?;
            selected.parse(&std::env::current_exe()?)
        })
        .await
        .map_err(|_| "Lukija ei käynnistynyt")?
        .map_err(|e| e.to_string())?;
    *doc.0.lock().map_err(|_| "Lukittu")? = v.clone();
    Ok(v)
}
#[tauri::command]
fn document_clear(doc: tauri::State<'_, Document>) -> Result<(), String> {
    *doc.0.lock().map_err(|_| "Lukittu")? = serde_json::Value::Null;
    Ok(())
}
fn main() {
    if std::env::args_os()
        .nth(1)
        .is_some_and(|s| s == "--hexel-document")
    {
        if hexel_documents::worker().is_err() {
            std::process::exit(14)
        }
        return;
    }
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            app_info,
            document_pick,
            document_clear,
            research::research_start,
            research::report_get,
            research::source_get,
            research::report_export,
            research::report_export_format,
            research::run_delete,
            research::model_catalog,
            research::key_status,
            research::library_get,
            research::open_link,
            research::search_key,
            research::picture_key,
            research::picture_price,
            research::model_routes,
            research::free_quota,
            research::picture_get,
            research::picture_add,
            research::picture_remove,
            research::adapter_key,
            research::adapter_info,
            research::workspace_get,
            research::workspace_pick,
            research::workspace_set,
            research::workspace_open,
            research::workspace_save,
            tool_list,
            science_list,
            data_market_list,
            compute_list,
            extensions_list,
            profile_save,
            profile_get,
            run_list,
            zoom_set,
            run_create,
            run_snapshot,
            run_events,
            run_command,
            secret_set,
            secret_delete,
            provider_list,
            provider_models
        ])
        .setup(|app| {
            #[cfg_attr(not(debug_assertions), allow(unused_mut))]
            let mut home = app.path().app_local_data_dir()?;
            #[cfg(debug_assertions)]
            if let Some(path) = std::env::var_os("HEXEL_TEST_HOME") {
                home = path.into();
            }
            std::fs::create_dir_all(&home)?;
            research::calculator_home(home.join("laskin"));
            let mut store = Store::open(&home.join("library.sqlite"))
                .map_err(|e| std::io::Error::other(e.to_string()))?;
            store
                .recover(now())
                .map_err(|e| std::io::Error::other(e.to_string()))?;
            app.manage(Document(Mutex::new(serde_json::Value::Null)));
            app.manage(Profile(home.join("deepseek.json")));
            app.manage(workspace::Workspace::load(&home));
            app.manage(Mutex::new(store));
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                // The raportti.md of the working folder is always updated when the study gets a new version.
                let mut written: std::collections::HashMap<String, i64> = Default::default();
                let mut turn = 0u32;
                loop {
                    std::thread::sleep(std::time::Duration::from_millis(500));
                    let db = handle.state::<Mutex<Store>>();
                    let Ok(mut store) = db.lock() else { continue };
                    if let Err(e) = demo_tick(&mut store) {
                        eprintln!("Demo: {e}")
                    }
                    turn += 1;
                    if turn % 4 != 0 {
                        continue;
                    }
                    let ws = handle.state::<workspace::Workspace>();
                    if ws.root().is_none() {
                        continue;
                    }
                    for id in store.list().unwrap_or_default() {
                        if !id.starts_with("web-") {
                            continue;
                        }
                        let Ok(seq) = store.latest_seq(&id) else { continue };
                        if written.get(&id) == Some(&seq) {
                            continue;
                        }
                        // Old studies that have already ended are not written to the working folder again.
                        if !written.contains_key(&id) && store.get(&id).is_ok_and(|r| r.terminal()) {
                            continue;
                        }
                        let saved = research::run_folder(&ws, &store, &id)
                            .and_then(|d| d.ok_or_else(|| "Ei työkansiota".to_string()))
                            .and_then(|d| research::save_latest(&store, &id, &d));
                        match saved {
                            Ok(_) => {
                                written.insert(id, seq);
                            }
                            Err(e) => eprintln!("Työkansio {id}: {e}"),
                        }
                    }
                }
            });
            let win = app.get_webview_window("main").unwrap();
            win.set_title("Hexell Research")?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("Windows-sovelluksen käynnistys epäonnistui");
}
#[test]
fn version_matches() {
    assert_eq!(app_info()["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(app_info()["network"], false);
}
