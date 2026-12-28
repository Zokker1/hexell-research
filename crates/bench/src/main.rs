//! The comparison arms A and B of the benchmark bench from the command line. The key is neither read nor printed: the service layer fetches it
//! from the application's own key store as the application itself does.
//! Usage: hexell-bench <A|B> <openrouter|deepseek> <model> <task.json> <output folder>
use hexel_bench::*;
use hexel_engine::research::Live;
use hexel_providers::adapters::{Profile, Provider};
use hexel_providers::catalog;
use serde_json::{json, Value};
use std::path::Path;
use std::time::Instant;

/// A PDF is parsed in the isolated reader in the same way as in the application.
fn pdf_text(data: &[u8]) -> Option<String> {
    let reader = std::env::current_exe().ok()?;
    let doc = hexel_documents::Selected::from_bytes("pdf", data).and_then(|s| s.parse(&reader)).ok()?;
    let text: Vec<&str> = doc["document"]["regions"].as_array()?.iter().filter_map(|r| r["text"].as_str()).collect();
    let out = text.join("\n");
    (!out.trim().is_empty()).then_some(out)
}

fn run(args: &[String], out: &Path, started: Instant, tally: &mut Tally, info: &mut Value) -> Result<()> {
    let [arm, service, model, task] = args else {
        return Err("usage: hexell-bench <A|B> <openrouter|deepseek> <model> <task.json> <output folder>".into());
    };
    let task: Value = serde_json::from_str(&std::fs::read_to_string(task)?)?;
    let question = task["kysymys"].as_str().ok_or("the question is missing")?;
    let provider = match service.as_str() {
        "openrouter" => Provider::Openrouter,
        "deepseek" => Provider::Deepseek,
        _ => return Err("unknown service".into()),
    };
    let mut profile = Profile { provider, ..Profile::default() };
    if provider == Provider::Openrouter {
        // The backend provider from the same list as in the settings. Several providers are not guessed between.
        let routes = catalog::routes(model)?;
        let [only] = routes.as_slice() else {
            return Err(format!("the model has {} backend providers, the choice is missing", routes.len()).into());
        };
        profile.route = only.slug.clone();
        info["reitti"] = json!(only.slug);
    }
    let specs = catalog::list(&profile)?;
    let spec = catalog::find(&specs, model).ok_or("the model is missing from the list of the service")?;
    let max_tokens = spec.max_output.clamp(1_000, 32_000) as u32;
    let mut live = Live(profile, Some(pdf_text), None, Default::default());
    let (report, material) = match arm.as_str() {
        "A" => (direct(&mut live, model, task["kehote_A"].as_str().ok_or("the prompt is missing")?, question, max_tokens, tally)?, None),
        "B" => simple(&mut live, model, question, max_tokens, tally).map(|(r, m)| (r, Some(m)))?,
        _ => return Err("the arm is A or B".into()),
    };
    std::fs::write(out.join("raportti.md"), report)?;
    if let Some(m) = material {
        std::fs::write(out.join("aineisto.json"), serde_json::to_string_pretty(&m)?)?;
    }
    info["kulu_usd"] = json!(cost_usd(tally.usage, spec.input, spec.output, spec.cached));
    info["kesto_s"] = json!(seconds(started));
    Ok(())
}

fn main() {
    if std::env::args_os().nth(1).is_some_and(|s| s == "--hexel-document") {
        if hexel_documents::worker().is_err() {
            std::process::exit(14)
        }
        return;
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    // Assessment aid: reads the text of a PDF file with the same isolated reader as the application.
    if let [cmd, file] = args.as_slice() {
        if cmd == "pdf" {
            match std::fs::read(file).ok().as_deref().and_then(pdf_text) {
                Some(text) => print!("{text}"),
                None => std::process::exit(3),
            }
            return;
        }
    }
    let Some(out) = args.get(4).map(Path::new) else {
        eprintln!("usage: hexell-bench <A|B> <openrouter|deepseek> <model> <task.json> <output folder>");
        std::process::exit(2)
    };
    let started = Instant::now();
    let mut tally = Tally::default();
    let mut info = json!({});
    let result = run(&args[..4], out, started, &mut tally, &mut info);
    info["vaihe"] = json!(if result.is_ok() { "valmis" } else { "epäonnistui" });
    if let Err(e) = &result {
        info["virhe"] = json!(e.to_string());
        eprintln!("{e}");
    }
    info["kesto_s"] = json!(seconds(started));
    info["kutsut"] = json!(tally.calls);
    info["odotettu_s"] = json!(tally.waited_s);
    info["tokenit"] = json!({"syote": tally.usage.input, "tuotos": tally.usage.output, "valimuisti": tally.usage.cached});
    if info.get("kulu_usd").is_none() {
        // Even the calls of a failed run may cost. The price remains unknown only if the list was not received.
        info["kulu_usd"] = Value::Null;
    }
    let _ = std::fs::write(out.join("tulos.json"), serde_json::to_string_pretty(&info).unwrap_or_default());
    std::process::exit(if result.is_ok() { 0 } else { 1 })
}
