use hexel_compute::{execute_into, ComputeRequest};
use hexel_sandbox::{Limits, Result, RunOutcome};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::AtomicBool;

fn sha256_bytes(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn sha256_file(path: &Path) -> Result<(u64, String)> {
    let bytes = fs::read(path)?;
    Ok((bytes.len() as u64, sha256_bytes(&bytes)))
}

// ============================================================
// Optional scientific package detection (honest status only)
// ============================================================

pub const OPTIONAL_PACKAGES: [(&str, &str, &str, &str); 16] = [
    ("numpy", "NumPy", "python_pkg", "Numeerinen matriisi- ja taulukkolaskenta"),
    ("scipy", "SciPy", "python_pkg", "Tieteellinen optimointi, integrointi ja tilastot"),
    ("sympy", "SymPy", "python_pkg", "Symbolinen matematiikka"),
    ("pandas", "pandas", "python_pkg", "Taulukkoaineistojen käsittely"),
    ("matplotlib", "Matplotlib", "python_pkg", "Staattinen visualisointi"),
    ("duckdb", "DuckDB", "python_pkg", "Paikallinen analyyttinen SQL-moottori"),
    ("mpmath", "mpmath", "python_pkg", "Mielivaltaisen tarkkuuden laskenta"),
    ("pint", "Pint", "python_pkg", "Fysikaalisten yksiköiden tarkistus"),
    ("networkx", "NetworkX", "python_pkg", "Graafi- ja verkkoanalyysi"),
    ("ortools", "OR-Tools", "python_pkg", "Yhdistelmäoptimointi ja rajoiteratkaisu"),
    ("statsmodels", "statsmodels", "python_pkg", "Tilastomallit ja regressiot"),
    ("scikit-learn", "scikit-learn", "python_pkg", "Koneoppiminen ja validointi"),
    ("simpy", "SimPy", "python_pkg", "Tapahtumapohjainen simulointi"),
    ("z3-solver", "Z3", "python_pkg", "SMT-ratkaisija ja vastaesimerkkien haku"),
    ("lean", "Lean 4", "cli_binary", "Muodollinen todistustarkistin"),
    ("sage", "SageMath", "cli_binary", "Algebrallinen ja symbolinen laskentaympäristö"),
];

pub fn detect_capabilities() -> Vec<Value> {
    let py_versions: BTreeMap<String, String> = Command::new("python")
        .args([
            "-c",
            "import importlib.metadata as m, json
pkgs=['numpy','scipy','sympy','pandas','matplotlib','duckdb','mpmath','pint','networkx','ortools','statsmodels','scikit-learn','simpy','z3-solver']
out={}
for p in pkgs:
    try: out[p]=m.version(p)
    except Exception: pass
print(json.dumps(out))",
        ])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| serde_json::from_slice(&o.stdout).ok())
        .unwrap_or_default();

    let mut out = Vec::new();
    for (pkg, label, kind, purpose) in OPTIONAL_PACKAGES {
        let version = if kind == "python_pkg" {
            py_versions.get(pkg).cloned()
        } else {
            Command::new(pkg)
                .arg("--version")
                .output()
                .ok()
                .filter(|o| o.status.success())
                .map(|o| {
                    String::from_utf8_lossy(&o.stdout)
                        .lines()
                        .next()
                        .unwrap_or("installed")
                        .trim()
                        .to_string()
                })
        };
        let installed = version.is_some();
        out.push(json!({
            "id": pkg,
            "label": label,
            "kind": kind,
            "purpose": purpose,
            "status": if installed { "installed" } else { "unavailable" },
            "version": version,
            "reason": if installed {
                "Löytyy paikallisesta ympäristöstä; eristetty koe ajettava erikseen"
            } else {
                "Ei asennettu. Katso erillinen asennusohje: docs/COMPUTE_PACKAGES.md"
            },
            "auto_install": false,
            "guide": "docs/COMPUTE_PACKAGES.md",
        }));
    }
    out
}

pub fn capabilities() -> Vec<Value> {
    let mut list = vec![json!({
        "id": "python-sandbox",
        "label": "Python 3.12 (AppContainer)",
        "kind": "sandbox_runtime",
        "purpose": "Eristetty numeerinen, tilastollinen ja symbolinen vakiokirjastolaskenta sekä SVG-visualisointi",
        "status": "configured",
        "version": "3.12",
        "reason": "Todellinen Windows AppContainer- ja Job Object -eristys (T18)",
        "auto_install": false,
        "guide": "docs/COMPUTE_PACKAGES.md",
    })];
    list.extend(detect_capabilities());
    list
}

// ============================================================
// Mathematical & formal verification verdicts
// ============================================================

/// Strictly distinguishes proof, counterexample, solver unknown, missing checker, and sample tests.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MathVerdict {
    Verified { method: String, detail: String },
    Counterexample { assignment: Value, detail: String },
    Unknown { solver: String, reason: String },
    Unavailable { tool: String, reason: String },
    SampleCheck { passed: usize, note: String },
}

impl MathVerdict {
    pub fn is_proof(&self) -> bool {
        matches!(self, Self::Verified { .. })
    }

    pub fn to_json(&self) -> Value {
        match self {
            Self::Verified { method, detail } => {
                json!({"status": "verified", "is_proof": true, "method": method, "detail": detail})
            }
            Self::Counterexample { assignment, detail } => {
                json!({"status": "counterexample", "is_proof": false, "assignment": assignment, "detail": detail})
            }
            Self::Unknown { solver, reason } => {
                json!({"status": "unknown", "is_proof": false, "solver": solver, "reason": reason})
            }
            Self::Unavailable { tool, reason } => {
                json!({"status": "unavailable", "is_proof": false, "tool": tool, "reason": reason})
            }
            Self::SampleCheck { passed, note } => {
                json!({"status": "sample_check", "is_proof": false, "passed": passed, "note": note})
            }
        }
    }
}

/// Interpret a Z3 solver response envelope strictly:
/// `unsat` (negated claim unsatisfiable) -> Verified (noting formalization correspondence)
/// `sat` -> Counterexample (model extracted)
/// `unknown` -> Unknown (NEVER treated as verified!)
pub fn parse_z3_response(resp: &Value) -> MathVerdict {
    match resp["result"].as_str() {
        Some("unsat") => MathVerdict::Verified {
            method: "z3".into(),
            detail: "Negaatio toteutumaton (unsat). Varmista väitteen ja formalisaation vastaavuus."
                .into(),
        },
        Some("sat") => MathVerdict::Counterexample {
            assignment: resp["model"].clone(),
            detail: "Z3 löysi vastaesimerkin (sat).".into(),
        },
        Some("unknown") => MathVerdict::Unknown {
            solver: "z3".into(),
            reason: resp["reason"]
                .as_str()
                .unwrap_or("ratkaisija palautti unknown")
                .into(),
        },
        _ => MathVerdict::Unavailable {
            tool: "z3".into(),
            reason: resp["error"]
                .as_str()
                .unwrap_or("Z3 ei ole käytettävissä tai vastaus oli virheellinen")
                .into(),
        },
    }
}

/// Interpret Lean 4 availability/output honestly: missing binary MUST remain Unavailable.
pub fn parse_lean_result(installed: bool, exit_ok: bool, output: &str) -> MathVerdict {
    if !installed {
        return MathVerdict::Unavailable {
            tool: "lean4".into(),
            reason: "Lean 4 ei ole asennettu. Todistusta ei ole tarkistettu.".into(),
        };
    }
    if exit_ok && !output.contains("sorry") {
        MathVerdict::Verified {
            method: "lean4".into(),
            detail: "Lean 4 tarkisti todistuksen ilman sorry-merkintää.".into(),
        }
    } else if output.contains("sorry") {
        MathVerdict::Unknown {
            solver: "lean4".into(),
            reason: "Todistus sisältää keskeneräisen sorry-kohdan.".into(),
        }
    } else {
        MathVerdict::Unknown {
            solver: "lean4".into(),
            reason: format!("Lean 4 hylkäsi tai keskeytti tarkistuksen: {}", output.trim()),
        }
    }
}

/// Run an exact symbolic polynomial identity check inside the Windows AppContainer sandbox.
/// Uses exact `fractions.Fraction` coefficient equality — finds a concrete counterexample if unequal.
pub fn check_polynomial_identity_sandboxed(
    runtime_dir: &Path,
    lhs_coeffs: &[&str],
    rhs_coeffs: &[&str],
) -> Result<MathVerdict> {
    let input = json!({"lhs": lhs_coeffs, "rhs": rhs_coeffs}).to_string();
    let script = r#"import fractions, json, os
with open(os.path.join(os.environ["HEXEL_INPUT_DIR"], "data.json"), "r", encoding="utf-8") as f:
    p = json.load(f)
lhs = [fractions.Fraction(x) for x in p["lhs"]]
rhs = [fractions.Fraction(x) for x in p["rhs"]]
n = max(len(lhs), len(rhs))
lhs += [fractions.Fraction(0)] * (n - len(lhs))
rhs += [fractions.Fraction(0)] * (n - len(rhs))
diff = [a - b for a, b in zip(lhs, rhs)]
def eval_poly(cs, x):
    acc = fractions.Fraction(0)
    for deg, c in enumerate(cs):
        acc += c * (x ** deg)
    return acc
if all(d == 0 for d in diff):
    out = {"status": "verified", "method": "exact_polynomial_coefficients", "detail": "Kaikki polynomin kertoimet täsmäävät eksaktisti."}
else:
    found = None
    for cand in range(-20, 21):
        x = fractions.Fraction(cand)
        if eval_poly(diff, x) != 0:
            found = {"x": str(x), "lhs": str(eval_poly(lhs, x)), "rhs": str(eval_poly(rhs, x))}
            break
    out = {"status": "counterexample", "assignment": found, "detail": "Polynomikertoimet eroavat toisistaan."}
with open(os.path.join(os.environ["HEXEL_OUTPUT_DIR"], "result.json"), "w", encoding="utf-8") as f:
    json.dump(out, f, sort_keys=True)
"#;
    let rep = hexel_compute::execute(
        &ComputeRequest {
            runtime_dir,
            script,
            inputs: &[("data.json", input.as_bytes())],
            allowed_outputs: &["result.json"],
            limits: Limits::default(),
        },
        &AtomicBool::new(false),
    )?;
    if rep.outcome != RunOutcome::Exited(0) {
        return Err(format!("math check failed: {:?}", rep.outcome).into());
    }
    let v = rep.primary_result.ok_or("missing result")?;
    Ok(match v["status"].as_str() {
        Some("verified") => MathVerdict::Verified {
            method: v["method"].as_str().unwrap_or("symbolic").into(),
            detail: v["detail"].as_str().unwrap_or("").into(),
        },
        Some("counterexample") => MathVerdict::Counterexample {
            assignment: v["assignment"].clone(),
            detail: v["detail"].as_str().unwrap_or("").into(),
        },
        _ => MathVerdict::Unknown {
            solver: "python-symbolic".into(),
            reason: "unexpected output".into(),
        },
    })
}

// ============================================================
// Reproducible experiments, replay, visualization, and lineage
// ============================================================

#[derive(Clone, Debug, PartialEq)]
pub struct ExperimentRecord {
    pub experiment_id: String,
    pub parent_id: Option<String>,
    pub seed: u64,
    pub tolerance: f64,
    pub code_sha256: String,
    pub input_sha256: String,
    pub python_exe_sha256: String,
    pub result_json: Value,
    pub artifacts: BTreeMap<String, Value>,
    pub work_dir: PathBuf,
    pub isolation: Value,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ReplayStatus {
    Matched { max_diff: f64 },
    Diverged { field: String, diff: f64 },
    InputChanged { old_experiment: String, new_experiment: String },
}

/// Seeded statistical bootstrap + safe SVG chart generation executed inside Windows AppContainer.
pub const STATS_AND_CHART_SCRIPT: &str = r##"import json, os, random, statistics

def esc(s):
    return (str(s).replace("&", "&amp;").replace("<", "&lt;")
            .replace(">", "&gt;").replace('"', "&quot;").replace("'", "&#39;"))

with open(os.path.join(os.environ["HEXEL_INPUT_DIR"], "data.json"), "r", encoding="utf-8") as f:
    payload = json.load(f)

values = [float(x) for x in payload["values"]]
seed = int(payload["seed"])
iters = int(payload.get("iterations", 500))
unit = str(payload.get("unit", ""))

rng = random.Random(seed)
means = []
for _ in range(iters):
    sample = [rng.choice(values) for _ in range(len(values))]
    means.append(statistics.mean(sample))
means.sort()

res = {
    "seed": seed,
    "iterations": iters,
    "unit": unit,
    "count": len(values),
    "mean": statistics.mean(values),
    "median": statistics.median(values),
    "bootstrap_mean": statistics.mean(means),
    "ci95_low": means[int(0.025 * (len(means) - 1))],
    "ci95_high": means[int(0.975 * (len(means) - 1))],
}

# Build safe standalone SVG bar chart (no scripts, no external resources).
w, h, pad = 480, 200, 32
vmax = max(abs(x) for x in values) if values else 1.0
if vmax == 0:
    vmax = 1.0
bw = max(8, (w - 2 * pad) // max(1, len(values)) - 6)
bars = []
for i, val in enumerate(values):
    bh = int((abs(val) / vmax) * (h - 2 * pad))
    x = pad + i * (bw + 6)
    y = h - pad - bh
    bars.append(f'<rect x="{x}" y="{y}" width="{bw}" height="{bh}" fill="#2b6cb0"/>')
    bars.append(f'<text x="{x + bw // 2}" y="{h - 10}" font-size="10" text-anchor="middle">{esc(val)}</text>')
svg = (
    f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}">'
    f'<title>{esc("Koe " + unit)}</title>'
    f'<rect width="{w}" height="{h}" fill="#ffffff"/>'
    f'<line x1="{pad}" y1="{h - pad}" x2="{w - pad}" y2="{h - pad}" stroke="#333333"/>'
    + "".join(bars)
    + "</svg>"
)

out_dir = os.environ["HEXEL_OUTPUT_DIR"]
with open(os.path.join(out_dir, "result.json"), "w", encoding="utf-8") as f:
    json.dump(res, f, sort_keys=True)
with open(os.path.join(out_dir, "chart.svg"), "w", encoding="utf-8") as f:
    f.write(svg)
"##;

pub fn run_experiment(
    runtime_dir: &Path,
    work_dir: &Path,
    script: &str,
    input_bytes: &[u8],
    seed: u64,
    tolerance: f64,
    parent_id: Option<String>,
) -> Result<ExperimentRecord> {
    fs::create_dir_all(work_dir)?;
    let code_sha256 = sha256_bytes(script.as_bytes());
    let input_sha256 = sha256_bytes(input_bytes);
    let exp_seed_str = format!("{code_sha256}:{input_sha256}:{seed}");
    let experiment_id = format!("exp-{}", &sha256_bytes(exp_seed_str.as_bytes())[..16]);

    // Persist exact script and input inside experiment folder for full lineage.
    fs::write(work_dir.join("script.py"), script.as_bytes())?;
    fs::write(work_dir.join("data.json"), input_bytes)?;

    let out_dir = work_dir.join("output");
    fs::create_dir_all(&out_dir)?;

    let rep = execute_into(
        &ComputeRequest {
            runtime_dir,
            script,
            inputs: &[("data.json", input_bytes)],
            allowed_outputs: &["result.json", "chart.svg"],
            limits: Limits::default(),
        },
        &out_dir,
        &AtomicBool::new(false),
    )?;
    if rep.outcome != RunOutcome::Exited(0) {
        return Err(format!("experiment failed: {:?}", rep.outcome).into());
    }
    let result_json = rep.primary_result.ok_or("missing result.json")?;
    let manifest = json!({
        "experiment_id": experiment_id,
        "parent_id": parent_id,
        "seed": seed,
        "tolerance": tolerance,
        "code_sha256": code_sha256,
        "input_sha256": input_sha256,
        "python_exe_sha256": rep.proof.python_exe_sha256,
        "artifacts": rep.artifacts,
        "isolation": rep.proof.to_json(),
    });
    fs::write(
        work_dir.join("manifest.json"),
        serde_json::to_vec_pretty(&manifest)?,
    )?;

    Ok(ExperimentRecord {
        experiment_id,
        parent_id,
        seed,
        tolerance,
        code_sha256,
        input_sha256,
        python_exe_sha256: rep.proof.python_exe_sha256.clone(),
        result_json,
        artifacts: rep.artifacts,
        work_dir: work_dir.to_path_buf(),
        isolation: rep.proof.to_json(),
    })
}

pub fn compare_replay(old: &ExperimentRecord, new: &ExperimentRecord) -> ReplayStatus {
    if old.input_sha256 != new.input_sha256 || old.code_sha256 != new.code_sha256 {
        return ReplayStatus::InputChanged {
            old_experiment: old.experiment_id.clone(),
            new_experiment: new.experiment_id.clone(),
        };
    }
    let mut max_diff = 0.0f64;
    for field in ["mean", "median", "bootstrap_mean", "ci95_low", "ci95_high"] {
        if let (Some(a), Some(b)) = (old.result_json[field].as_f64(), new.result_json[field].as_f64())
        {
            let diff = (a - b).abs();
            if diff > old.tolerance {
                return ReplayStatus::Diverged {
                    field: field.into(),
                    diff,
                };
            }
            if diff > max_diff {
                max_diff = diff;
            }
        }
    }
    ReplayStatus::Matched { max_diff }
}

/// Verify complete SHA-256 lineage of script, input, result, and chart against the experiment manifest.
pub fn verify_lineage(record: &ExperimentRecord) -> Result<bool> {
    let (_, code_hash) = sha256_file(&record.work_dir.join("script.py"))?;
    let (_, input_hash) = sha256_file(&record.work_dir.join("data.json"))?;
    if code_hash != record.code_sha256 || input_hash != record.input_sha256 {
        return Ok(false);
    }
    for (name, meta) in &record.artifacts {
        let path = record.work_dir.join("output").join(name);
        if !path.is_file() {
            return Ok(false);
        }
        let (size, hash) = sha256_file(&path)?;
        if meta["size"].as_u64() != Some(size) || meta["sha256"].as_str() != Some(hash.as_str()) {
            return Ok(false);
        }
    }
    let manifest_bytes = fs::read(record.work_dir.join("manifest.json"))?;
    let manifest: Value = serde_json::from_slice(&manifest_bytes)?;
    Ok(manifest["experiment_id"] == record.experiment_id
        && manifest["code_sha256"] == record.code_sha256
        && manifest["input_sha256"] == record.input_sha256)
}

#[cfg(test)]
fn shared_runtime() -> PathBuf {
    static STAGE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _g = STAGE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/tmp/hexel-pyrt-312");
    hexel_compute::prepare_runtime(&dir).expect("stage isolated python runtime")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replay() {
        let rt = shared_runtime();
        let d1 = tempfile::tempdir().unwrap();
        let d2 = tempfile::tempdir().unwrap();
        let d3 = tempfile::tempdir().unwrap();

        let input_v1 = json!({"values": [10, 12, 15, 18, 20, 22], "seed": 42, "iterations": 300, "unit": "kpl"}).to_string();
        let exp1 = run_experiment(
            &rt,
            d1.path(),
            STATS_AND_CHART_SCRIPT,
            input_v1.as_bytes(),
            42,
            1e-9,
            None,
        )
        .unwrap();
        let exp2 = run_experiment(
            &rt,
            d2.path(),
            STATS_AND_CHART_SCRIPT,
            input_v1.as_bytes(),
            42,
            1e-9,
            Some(exp1.experiment_id.clone()),
        )
        .unwrap();
        assert_eq!(exp1.experiment_id, exp2.experiment_id);
        assert_eq!(
            compare_replay(&exp1, &exp2),
            ReplayStatus::Matched { max_diff: 0.0 }
        );

        // Changed dataset produces a distinct experiment version linked to the prior one.
        let input_v2 = json!({"values": [10, 12, 15, 18, 20, 40], "seed": 42, "iterations": 300, "unit": "kpl"}).to_string();
        let exp3 = run_experiment(
            &rt,
            d3.path(),
            STATS_AND_CHART_SCRIPT,
            input_v2.as_bytes(),
            42,
            1e-9,
            Some(exp1.experiment_id.clone()),
        )
        .unwrap();
        assert_ne!(exp1.experiment_id, exp3.experiment_id);
        assert_eq!(exp3.parent_id.as_deref(), Some(exp1.experiment_id.as_str()));
        assert!(matches!(
            compare_replay(&exp1, &exp3),
            ReplayStatus::InputChanged { .. }
        ));
        println!("REPLAY_OK {} -> {}", exp1.experiment_id, exp3.experiment_id);
    }

    #[test]
    fn math() {
        let rt = shared_runtime();
        // 1. Exact symbolic identity verified inside Windows AppContainer: (x + 1)^2 == 1 + 2x + x^2.
        let v_ok =
            check_polynomial_identity_sandboxed(&rt, &["1", "2", "1"], &["1", "2", "1"]).unwrap();
        assert!(v_ok.is_proof());
        assert_eq!(v_ok.to_json()["status"], "verified");

        // 2. False identity yields concrete counterexample: (x + 1)^2 != 1 + x^2.
        let v_ce =
            check_polynomial_identity_sandboxed(&rt, &["1", "2", "1"], &["1", "0", "1"]).unwrap();
        assert!(!v_ce.is_proof());
        assert_eq!(v_ce.to_json()["status"], "counterexample");
        assert!(v_ce.to_json()["assignment"]["x"].is_string());

        // 3. Z3 `unknown` MUST remain Unknown (never Verified or Refuted).
        let z3_unk = parse_z3_response(&json!({"result": "unknown", "reason": "timeout"}));
        assert!(!z3_unk.is_proof());
        assert_eq!(z3_unk.to_json()["status"], "unknown");
        let z3_sat = parse_z3_response(&json!({"result": "sat", "model": {"x": 1}}));
        assert_eq!(z3_sat.to_json()["status"], "counterexample");
        let z3_unsat = parse_z3_response(&json!({"result": "unsat"}));
        assert!(z3_unsat.is_proof());

        // 4. Missing Lean 4 checker MUST remain Unavailable (never silently accepted).
        let lean_missing = parse_lean_result(false, false, "");
        assert!(!lean_missing.is_proof());
        assert_eq!(lean_missing.to_json()["status"], "unavailable");
        let lean_sorry = parse_lean_result(true, true, "theorem t : True := by sorry");
        assert!(!lean_sorry.is_proof());
        assert_eq!(lean_sorry.to_json()["status"], "unknown");

        // 5. Sample checks are never labeled formal proofs.
        let sample = MathVerdict::SampleCheck {
            passed: 100,
            note: "esimerkkihavainto ei ole todistus".into(),
        };
        assert!(!sample.is_proof());

        // 6. Optional package capability detection reports honest status for all 16 tools.
        let caps = capabilities();
        assert_eq!(caps.len(), 17); // python-sandbox + 16 optional packages
        assert_eq!(caps[0]["status"], "configured");
        println!("MATH_OK verified+counterexample+z3_unknown+lean_missing+caps={}", caps.len());
    }

    #[test]
    fn artifacts() {
        let rt = shared_runtime();
        let dir = tempfile::tempdir().unwrap();
        let input = json!({"values": [5, 10, 15, 20], "seed": 7, "iterations": 200, "unit": "EUR"}).to_string();
        let rec = run_experiment(
            &rt,
            dir.path(),
            STATS_AND_CHART_SCRIPT,
            input.as_bytes(),
            7,
            1e-9,
            None,
        )
        .unwrap();

        assert!(rec.artifacts.contains_key("result.json"));
        assert!(rec.artifacts.contains_key("chart.svg"));
        assert!(verify_lineage(&rec).unwrap());

        // Verify safe standalone SVG (no scripts or external references).
        let svg = fs::read_to_string(dir.path().join("output/chart.svg")).unwrap();
        assert!(svg.starts_with("<svg"));
        assert!(svg.contains("<rect"));
        assert!(!svg.to_lowercase().contains("<script"));
        assert!(!svg.to_lowercase().contains("http://example"));
        assert!(!svg.to_lowercase().contains("onload="));

        // Tampering with the chart breaks lineage verification!
        fs::write(dir.path().join("output/chart.svg"), "<svg/>").unwrap();
        assert!(!verify_lineage(&rec).unwrap());
        println!("ARTIFACTS_OK lineage verified and tamper detected");
    }
}
