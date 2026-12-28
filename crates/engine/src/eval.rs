use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

/// Strictly separated public task input given to the model.
/// Evaluator rubric, raw fixture notes, and sibling runs MUST never enter this struct.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PublicTaskInput {
    pub case_id: String,
    pub initial_prompt: String,
    pub deferred_steer: Option<String>,
    pub documents: Vec<Value>,
}

/// Evaluator-only record holding the secret rubric and case metadata.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EvalCase {
    pub input: PublicTaskInput,
    pub secret_rubric: Vec<String>,
}

/// Parse `benchmarks/cases.json` strictly separating public task input from secret rubric.
/// For `steer`, the initial question ends at the first period and the remainder becomes `deferred_steer`.
pub fn load_cases(raw_json: &str) -> Result<Vec<EvalCase>, &'static str> {
    let rows: Vec<Value> = serde_json::from_str(raw_json).map_err(|_| "invalid cases json")?;
    let mut out = Vec::new();
    for r in rows {
        let id = r["id"].as_str().ok_or("missing id")?.to_string();
        let task = r["task"].as_str().ok_or("missing task")?.trim().to_string();
        let rubric: Vec<String> = r["rubric"]
            .as_array()
            .ok_or("missing rubric")?
            .iter()
            .filter_map(|v| v.as_str().map(str::to_string))
            .collect();
        let (initial_prompt, deferred_steer) = if id == "steer" {
            match task.split_once('.') {
                Some((first, rest)) if !rest.trim().is_empty() => {
                    (format!("{}.", first.trim()), Some(rest.trim().to_string()))
                }
                _ => (task, None),
            }
        } else {
            (task, None)
        };
        // Fixture descriptions stay in evaluator-prepared verifiable document objects only,
        // never sent verbatim as raw rubric hints.
        let doc_text = r["fixture"].as_str().unwrap_or("").to_string();
        let version = format!("{:x}", Sha256::digest(doc_text.as_bytes()));
        let documents = if id == "unit" {
            vec![]
        } else {
            vec![json!({
                "url": format!("https://fixture.invalid/{id}"),
                "version": version,
                "paragraph": 1,
                "text": doc_text,
                "trust": "untrusted",
            })]
        };
        out.push(EvalCase {
            input: PublicTaskInput {
                case_id: id,
                initial_prompt,
                deferred_steer,
                documents,
            },
            secret_rubric: rubric,
        });
    }
    Ok(out)
}

/// Build the sanitized JSON prompt handed to a model under test.
/// Explicitly excludes rubric, comparison order, system names, and sibling runs.
pub fn model_prompt(input: &PublicTaskInput) -> Value {
    json!({
        "task": input.initial_prompt,
        "documents": input.documents,
    })
}

/// Verify that neither rubric strings nor evaluation metadata leaked into a model/tool payload.
pub fn assert_no_leak(payload: &Value, secret_tokens: &[&str]) -> Result<(), &'static str> {
    let text = payload.to_string().to_lowercase();
    for forbidden in ["rubric", "system_name", "blind_order", "sibling_runs", "secret_rubric"] {
        if text.contains(forbidden) {
            return Err("evaluator metadata leaked");
        }
    }
    for tok in secret_tokens {
        let needle = tok.trim().to_lowercase();
        if !needle.is_empty() && text.contains(&needle) {
            return Err("rubric token leaked");
        }
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CandidateRun {
    pub system_name: String, // Masked before blind review!
    pub case_id: String,
    pub answer: String,
    pub succeeded: bool,
    pub early_finished: bool,
    pub degraded: bool,
    pub deadline_overrun: bool,
    pub unknown_requests: u64,
    pub elapsed_s: u64,
    pub cost_micro: i64,
    pub matched_rubric: usize,
    pub applicable_rubric: usize,
    pub verified_citations: usize,
    pub supporting_citations: usize,
    pub prior_valid_items: usize,
    pub retained_valid_items: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlindEntry {
    pub label: String, // "ehdokas-1", "ehdokas-2", ...
    pub answer: String,
}

#[derive(Clone, Debug)]
pub struct BlindPacket {
    pub case_id: String,
    pub seed: u64,
    pub entries: Vec<BlindEntry>, // Randomized, system names stripped
    key: BTreeMap<String, String>, // label -> real system_name (evaluator-only!)
}

impl BlindPacket {
    pub fn unblind(&self, label: &str) -> Option<&str> {
        self.key.get(label).map(String::as_str)
    }

    /// Public packet safe to hand to a blind human/model grader.
    pub fn public_view(&self) -> Value {
        json!({
            "case_id": self.case_id,
            "entries": self.entries.iter().map(|e| json!({
                "label": e.label,
                "answer": e.answer,
            })).collect::<Vec<_>>(),
        })
    }
}

/// Deterministically shuffle candidate answers using `seed` and mask all real system names.
pub fn build_blind_packet(case_id: &str, seed: u64, mut runs: Vec<CandidateRun>) -> BlindPacket {
    // Deterministic Fisher-Yates using SHA-256 counter (zero external RNG deps).
    let n = runs.len();
    for i in (1..n).rev() {
        let h = Sha256::digest(format!("{seed}:{case_id}:{i}").as_bytes());
        let r = u64::from_le_bytes(h[0..8].try_into().unwrap());
        let j = (r as usize) % (i + 1);
        runs.swap(i, j);
    }
    let mut entries = Vec::with_capacity(n);
    let mut key = BTreeMap::new();
    for (idx, run) in runs.into_iter().enumerate() {
        let label = format!("ehdokas-{}", idx + 1);
        key.insert(label.clone(), run.system_name);
        entries.push(BlindEntry {
            label,
            answer: run.answer,
        });
    }
    BlindPacket {
        case_id: case_id.to_string(),
        seed,
        entries,
        key,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PairedComparison {
    pub case_id: String,
    pub stop_now_correct: bool,
    pub continue_correct: bool,
    pub harmful_continuation: bool, // right -> wrong
    pub helpful_continuation: bool, // wrong -> right
    pub cost_delta_micro: i64,
    pub elapsed_delta_s: i64,
}

pub fn compare_paired(stop_now: &CandidateRun, continued: &CandidateRun) -> PairedComparison {
    let stop_ok = stop_now.succeeded
        && stop_now.applicable_rubric > 0
        && stop_now.matched_rubric == stop_now.applicable_rubric;
    let cont_ok = continued.succeeded
        && continued.applicable_rubric > 0
        && continued.matched_rubric == continued.applicable_rubric;
    PairedComparison {
        case_id: stop_now.case_id.clone(),
        stop_now_correct: stop_ok,
        continue_correct: cont_ok,
        harmful_continuation: stop_ok && !cont_ok,
        helpful_continuation: !stop_ok && cont_ok,
        cost_delta_micro: continued.cost_micro - stop_now.cost_micro,
        elapsed_delta_s: continued.elapsed_s as i64 - stop_now.elapsed_s as i64,
    }
}

fn ratio(num: usize, den: usize) -> Option<f64> {
    if den == 0 {
        None
    } else {
        Some(num as f64 / den as f64)
    }
}

/// Summarize evaluation metrics honestly.
/// Never drops failed, degraded, or early-finished runs; zero denominators yield `None` ("ei sovellu").
pub fn summarize_metrics(runs: &[CandidateRun], pairs: &[PairedComparison]) -> Value {
    let total_runs = runs.len();
    let failed_runs = runs.iter().filter(|r| !r.succeeded).count();
    let degraded_runs = runs.iter().filter(|r| r.degraded).count();
    let early_finished = runs.iter().filter(|r| r.early_finished).count();
    let deadline_overruns = runs.iter().filter(|r| r.deadline_overrun).count();
    let unknown_requests: u64 = runs.iter().map(|r| r.unknown_requests).sum();
    let total_cost_micro: i64 = runs.iter().map(|r| r.cost_micro).sum();
    let total_elapsed_s: u64 = runs.iter().map(|r| r.elapsed_s).sum();

    let matched_r: usize = runs.iter().map(|r| r.matched_rubric).sum();
    let app_r: usize = runs.iter().map(|r| r.applicable_rubric).sum();
    let sup_c: usize = runs.iter().map(|r| r.supporting_citations).sum();
    let ver_c: usize = runs.iter().map(|r| r.verified_citations).sum();
    let ret_v: usize = runs.iter().map(|r| r.retained_valid_items).sum();
    let pri_v: usize = runs.iter().map(|r| r.prior_valid_items).sum();

    let harmful = pairs.iter().filter(|p| p.harmful_continuation).count();
    let helpful = pairs.iter().filter(|p| p.helpful_continuation).count();

    let fmt_opt = |o: Option<f64>| match o {
        Some(v) => json!(v),
        None => json!("ei sovellu"),
    };

    json!({
        "total_runs": total_runs,
        "failed_runs": failed_runs,
        "degraded_runs": degraded_runs,
        "early_finished_runs": early_finished,
        "deadline_overruns": deadline_overruns,
        "unknown_requests": unknown_requests,
        "total_cost_micro": total_cost_micro,
        "total_elapsed_s": total_elapsed_s,
        "coverage": fmt_opt(ratio(matched_r, app_r)),
        "citation_precision": fmt_opt(ratio(sup_c, ver_c)),
        "retention": fmt_opt(ratio(ret_v, pri_v)),
        "harmful_continuations": harmful,
        "helpful_continuations": helpful,
        "harmful_rate": fmt_opt(ratio(harmful, pairs.len())),
        "helpful_rate": fmt_opt(ratio(helpful, pairs.len())),
    })
}
