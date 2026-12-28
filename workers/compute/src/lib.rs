use hexel_sandbox::{
    is_shared, lock_search_path, run_python, share_readonly, stage_python_calculator, stage_python_runtime, summarize_artifacts,
    IsolationProof, Limits, Result, RunOutcome, RunSpec, SHARED,
};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

/// A helper program started from the application must not flash a console window.
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub struct ComputeRequest<'a> {
    pub runtime_dir: &'a Path,
    pub script: &'a str,
    pub inputs: &'a [(&'a str, &'a [u8])],
    pub allowed_outputs: &'a [&'a str],
    pub limits: Limits,
}

pub struct ComputeReport {
    pub outcome: RunOutcome,
    pub proof: IsolationProof,
    pub artifacts: BTreeMap<String, Value>,
    pub primary_result: Option<Value>,
}

/// Locate the host Python base installation (via PATH `python.exe` or `py -3`) without a console window.
/// A virtual environment has no standard library of its own, so its base is used instead.
pub fn find_host_python() -> Result<PathBuf> {
    use std::os::windows::process::CommandExt;
    const WHERE: &str = "import sys, os; assert sys.version_info >= (3, 10); sys.stdout.buffer.write(os.path.join(sys.base_prefix, 'python.exe').encode('utf-8'))";
    for (program, first) in [("python", None), ("py", Some("-3"))] {
        let found = std::process::Command::new(program)
            .args(first)
            .args(["-c", WHERE])
            .stdin(std::process::Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .output();
        // Windows' store link starts but is not Python.
        let Some(out) = found.ok().filter(|o| o.status.success()) else { continue };
        let path = PathBuf::from(String::from_utf8_lossy(&out.stdout).trim());
        if path.is_file() {
            return Ok(path);
        }
    }
    Err("python not found".into())
}

/// Is calculation possible on this computer: a finished environment or an installed Python.
pub fn available(runtime: &Path) -> bool {
    runtime.join("hexel-calculator.ok").is_file() || find_host_python().is_ok()
}

/// Compiles the standard library into one file. Run with the computer's own Python only once.
const PACK: &str = r##"import os, py_compile, sys, tempfile, zipfile
src, dst = sys.argv[1:3]
skip = {"site-packages", "test", "tests", "idlelib", "turtledemo", "tkinter", "ensurepip", "lib2to3", "venv", "distutils", "msilib", "pydoc_data", "__pycache__"}
with tempfile.TemporaryDirectory() as tmp, zipfile.ZipFile(dst, "w", zipfile.ZIP_STORED) as z:
    done = os.path.join(tmp, "m.pyc")
    for root, dirs, files in os.walk(src):
        dirs[:] = sorted(d for d in dirs if d not in skip and not os.path.islink(os.path.join(root, d)))
        for f in sorted(files):
            if f.endswith(".py"):
                path = os.path.join(root, f)
                name = os.path.relpath(path, src).replace(os.sep, "/")
                py_compile.compile(path, done, name, doraise=True, invalidation_mode=py_compile.PycInvalidationMode.UNCHECKED_HASH)
                z.write(done, name + "c")
"##;
/// The calculations' own environment into a folder owned by Hexell. The user's Python installation is not changed.
pub fn prepare_calculator(dest_dir: &Path) -> Result<PathBuf> {
    use std::os::windows::process::CommandExt;
    if dest_dir.join("hexel-calculator.ok").is_file() {
        return Ok(dest_dir.to_path_buf());
    }
    let python = find_host_python()?;
    stage_python_calculator(&python, dest_dir, |src, dst| {
        let out = std::process::Command::new(&python)
            .args(["-I", "-c", PACK])
            .args([src, dst])
            .stdin(std::process::Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .output()?;
        if out.status.success() { Ok(()) } else { Err(format!("python library: {}", String::from_utf8_lossy(&out.stderr).lines().last().unwrap_or("")).into()) }
    })
}

/// Stage an isolated runtime directory under a Hexell-owned folder (never touches user Python ACLs).
pub fn prepare_runtime(dest_dir: &Path) -> Result<PathBuf> {
    let host_py = find_host_python()?;
    stage_python_runtime(&host_py, dest_dir)
}

/// Run a Python computation strictly inside Windows AppContainer + Job Object.
/// No arbitrary shell tool; only writes inside the sandbox's output directory.
pub fn execute(req: &ComputeRequest<'_>, cancel: &AtomicBool) -> Result<ComputeReport> {
    let temp = tempfile::Builder::new().prefix("hexel-job-").tempdir()?;
    let output_dir = temp.path().join("output");
    fs::create_dir_all(&output_dir)?;
    execute_into(req, &output_dir, cancel)
}

/// Same sandboxed execution, persisting verified output artifacts into `output_dir`.
pub fn execute_into(
    req: &ComputeRequest<'_>,
    output_dir: &Path,
    cancel: &AtomicBool,
) -> Result<ComputeReport> {
    let temp = tempfile::Builder::new().prefix("hexel-in-").tempdir()?;
    let input_dir = temp.path().join("input");
    fs::create_dir_all(&input_dir)?;
    fs::create_dir_all(output_dir)?;

    fs::write(input_dir.join("script.py"), req.script.as_bytes())?;
    for (name, bytes) in req.inputs {
        if name.contains(['/', '\\', ':']) || name.contains("..") || *name == "script.py" {
            return Err("invalid input name".into());
        }
        fs::write(input_dir.join(name), bytes)?;
    }

    let spec = RunSpec {
        runtime_dir: req.runtime_dir,
        input_dir: &input_dir,
        output_dir,
        script_name: "script.py",
        limits: req.limits.clone(),
        allowed_outputs: Some(req.allowed_outputs),
        require_isolation: true,
    };
    let result = run_python(&spec, cancel)?;
    let primary_result = result
        .artifacts
        .iter()
        .find(|a| a.name == "result.json")
        .and_then(|a| fs::read(&a.path).ok())
        .and_then(|b| serde_json::from_slice(&b).ok());

    Ok(ComputeReport {
        outcome: result.outcome,
        proof: result.proof,
        artifacts: summarize_artifacts(&result.artifacts),
        primary_result,
    })
}

pub fn environment_evidence(report: &ComputeReport) -> Value {
    json!({
        "outcome": format!("{:?}", report.outcome),
        "isolation": report.proof.to_json(),
        "artifacts": report.artifacts,
    })
}

/// The limits of one calculation. They concern a single run, not the length of the study.
fn calculation_limits() -> Limits {
    Limits { memory_limit_bytes: 256 << 20, cpu_time_limit_ms: 15_000, wall_timeout_ms: 30_000, max_active_processes: 1, max_output_files: 1, max_output_bytes: 256 << 10 }
}
/// Runs the function `calculate(v)` with every set of input values from the same random number seed.
const HARNESS: &str = r##"import json, math, os, random, traceback
from decimal import Decimal
from fractions import Fraction
src, out = os.environ["HEXEL_INPUT_DIR"], os.environ["HEXEL_OUTPUT_DIR"]
def told(e):
    at = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename == "laskelma"]
    line = at[-1] if at else getattr(e, "lineno", None)
    return (type(e).__name__ + ": " + str(e) + (f" (rivi {line})" if line else ""))[:400]
def plain(r):
    if not isinstance(r, dict):
        raise TypeError("calculate ei palauttanut sanakirjaa")
    done = {}
    for k, v in list(r.items())[:20]:
        if isinstance(v, bool) or not isinstance(v, (int, float, Fraction, Decimal)):
            raise TypeError(f"{k} ei ole luku")
        v = float(v)
        if not math.isfinite(v):
            raise ValueError(f"{k} ei ole äärellinen luku")
        done[str(k)[:60]] = v
    return done
with open(os.path.join(src, "cases.json"), encoding="utf-8") as f:
    cases = json.load(f)
res = []
try:
    with open(os.path.join(src, "calc.py"), encoding="utf-8") as f:
        space = {"__name__": "laskelma"}
        exec(compile(f.read(), "laskelma", "exec"), space)
    run = space["calculate"]
except BaseException as e:
    res = [{"error": told(e)}] * len(cases)
else:
    for v in cases:
        random.seed(20261224)
        try:
            res.append({"value": plain(run(dict(v)))})
        except BaseException as e:
            res.append({"error": told(e)})
with open(os.path.join(out, "result.json"), "w", encoding="utf-8") as f:
    json.dump(res, f)
"##;
/// Calculates the given cases in isolation: no network, no files of the user, only the standard library.
/// The calculation's own error is with the case (`error`). `Err` means that the environment did not work.
pub fn calculate(runtime: &Path, code: &str, cases: &[Value], cancel: &AtomicBool) -> Result<Vec<Value>> {
    let input = serde_json::to_vec(cases)?;
    let all = |why: &str| Ok(vec![json!({"error": why}); cases.len()]);
    let report = execute(
        &ComputeRequest {
            runtime_dir: runtime,
            script: HARNESS,
            inputs: &[("calc.py", code.as_bytes()), ("cases.json", &input)],
            allowed_outputs: &["result.json"],
            limits: calculation_limits(),
        },
        cancel,
    );
    let report = match report {
        Ok(v) => v,
        Err(e) if ["disallowed output", "unexpected output", "symlink output", "too many output", "output size"].iter().any(|v| e.to_string().starts_with(v)) => {
            return all("laskelma yritti kirjoittaa tiedostoja");
        }
        Err(e) => return Err(e),
    };
    match (report.outcome, report.primary_result) {
        (RunOutcome::Cancelled, _) => Err("cancelled".into()),
        (RunOutcome::Timeout, _) => all("laskelma kesti liian kauan"),
        (RunOutcome::Exited(0), Some(Value::Array(v))) if v.len() == cases.len() => Ok(v),
        _ => all("laskelma keskeytyi: aika tai muisti loppui"),
    }
}

/// The scientific libraries that the laboratory takes into use if they are installed in the computer's Python.
/// `list` tells the versions, `copy` copies the libraries and the parts they need. Nothing is downloaded from the network.
const KIT: &str = r##"import sys
# Files of the current folder must not be loaded as modules. The option -P is missing from Python 3.10.
sys.path[:] = [p for p in sys.path if p]
import importlib.metadata as meta, json, os, re, shutil
WANT = ["numpy", "scipy", "pandas", "scikit-learn", "sympy", "networkx", "statsmodels"]
found, parts = [], {}
def take(name):
    key = re.sub(r"[-_.]+", "-", name).lower()
    if key in parts:
        return True
    try:
        d = meta.distribution(name)
    except meta.PackageNotFoundError:
        return False
    parts[key] = d
    for need in d.requires or []:
        head, _, mark = need.partition(";")
        if "extra" in mark or "python_version <" in mark or ("platform" in mark and "win32" not in mark):
            continue
        # A missing part does not block the others: the library itself tells if it needs it.
        take(re.match(r"[A-Za-z0-9._-]+", head.strip()).group(0))
    return True
for name in WANT:
    if take(name):
        found.append(name + " " + parts[re.sub(r"[-_.]+", "-", name).lower()].version)
if sys.argv[1] == "copy":
    dst = os.path.join(sys.argv[2], "lib")
    os.makedirs(dst, exist_ok=True)
    drop = {".pyx", ".pxd", ".pxi", ".h", ".hpp", ".c", ".cpp", ".lib", ".a", ".pyi", ".pdb"}
    for d in parts.values():
        for f in d.files or []:
            p = f.parts
            if ".." in p or os.path.isabs(str(f)) or f.suffix in drop or any(x in ("tests", "test") for x in p[:-1]):
                continue
            src, out = str(d.locate_file(f)), os.path.join(dst, *p)
            if os.path.isfile(src) and not os.path.islink(src):
                os.makedirs(os.path.dirname(out), exist_ok=True)
                # The modification time is kept so that the files compiled in advance are valid.
                shutil.copyfile(src, out)
                shutil.copystat(src, out)
sys.stdout.buffer.write(json.dumps(["Python " + sys.version.split()[0]] + found).encode())
"##;
const LAB_LIST: &str = "hexel-laboratorio.json";
fn kit(python: &Path, args: &[&OsStr], home: &Path) -> Result<Vec<String>> {
    use std::os::windows::process::CommandExt;
    let out = std::process::Command::new(python).args(["-E", "-c", KIT]).args(args).current_dir(home).stdin(std::process::Stdio::null()).creation_flags(CREATE_NO_WINDOW).output()?;
    if !out.status.success() {
        return Err(format!("python packages: {}", String::from_utf8_lossy(&out.stderr).lines().last().unwrap_or("")).into());
    }
    Ok(serde_json::from_slice(&out.stdout)?)
}
/// The libraries of a finished copy. The mark is written last, so an unfinished copy is not valid.
/// A copy is not valid without the isolated program's read permission either.
fn staged(dest: &Path) -> Option<Vec<String>> {
    is_shared(dest).then(|| serde_json::from_slice(&fs::read(dest.join(LAB_LIST)).ok()?).ok()).flatten()
}
/// The laboratory's libraries with their versions. First is Python's own version. Nothing is copied yet.
pub fn lab_tools(dest: &Path) -> Result<Vec<String>> {
    match (find_host_python(), staged(dest)) {
        (Ok(python), _) => {
            let parent = dest.parent().ok_or("lab parent missing")?;
            fs::create_dir_all(parent)?;
            kit(&python, &[OsStr::new("list")], parent)
        }
        (Err(_), Some(ready)) => Ok(ready),
        (Err(e), None) => Err(e),
    }
}
/// Makes the laboratory's own environment. The copy is made once and again only when the computer's Python or
/// libraries have changed. The user's installation is not changed.
pub fn prepare_lab(dest: &Path) -> Result<Vec<String>> {
    let now = lab_tools(dest)?;
    if staged(dest).as_ref() == Some(&now) {
        return Ok(now);
    }
    let (python, parent) = (find_host_python()?, dest.parent().ok_or("lab parent missing")?);
    if dest.exists() {
        // An unfinished or outdated copy. The folder has only files copied there by Hexell.
        fs::remove_dir_all(dest)?;
    }
    fs::create_dir_all(dest)?;
    share_readonly(dest)?;
    prepare_calculator(dest)?;
    kit(&python, &[OsStr::new("copy"), dest.as_os_str()], parent)?;
    lock_search_path(dest, "library.zip\nDLLs\nlib\n.\n")?;
    fs::write(dest.join(LAB_LIST), serde_json::to_vec(&now)?)?;
    fs::write(dest.join(SHARED), "ok")?;
    Ok(now)
}
/// The limits of one experiment. They concern a single run, not the length of the study.
fn experiment_limits(wall_s: u64) -> Limits {
    Limits { memory_limit_bytes: 2 << 30, cpu_time_limit_ms: wall_s * 4_000, wall_timeout_ms: wall_s * 1_000, max_active_processes: 1, max_output_files: 1, max_output_bytes: 1 << 20 }
}
/// Runs the function `run(seed)` with every seed. The first error or an exceeded time ends the run.
const BENCH: &str = r##"import os
for k in ("OPENBLAS_NUM_THREADS", "OMP_NUM_THREADS", "MKL_NUM_THREADS"):
    os.environ[k] = "4"
os.environ["LOKY_MAX_CPU_COUNT"] = "1"
import inspect, json, math, random, shutil, sys, threading, time, traceback
src, out = os.environ["HEXEL_INPUT_DIR"], os.environ["HEXEL_OUTPUT_DIR"]
with open(os.path.join(src, "plan.json"), encoding="utf-8") as f:
    plan = json.load(f)
with open(os.path.join(src, "koe.py"), encoding="utf-8") as f:
    code = f.read()
# Each line starts with the time from the start of the repeat, and the latest line is remembered so that a slow stage shows.
class Tape:
    encoding = "utf-8"
    def __init__(self):
        self.parts, self.room, self.fresh, self.quiet = [], 12000, True, False
        self.begin()
    def begin(self):
        self.start, self.last, self.line, self.at = time.time(), ("", 0.0), "", 0.0
    def write(self, t):
        # print writes words and spaces separately, so the line is assembled from parts.
        t, now = str(t), time.time() - self.start
        for piece in t.splitlines(True):
            shown = piece
            if self.fresh and piece.strip():
                self.line, self.at = "", round(now, 1)
                shown = f"[{now:.1f} s] " + piece
            self.line += piece.rstrip("\r\n")
            if self.line.strip():
                self.last = (self.line.strip()[:160], self.at)
            self.fresh = piece.endswith("\n")
            if self.room > 0 and not self.quiet:
                self.parts.append(shown[:self.room])
                self.room -= len(shown)
        return len(t)
    def flush(self):
        pass
    def isatty(self):
        return False
tape = Tape()
sys.stdout = sys.stderr = tape
runs, told, once, begun, size = [], {"note": "", "steady": None}, threading.Lock(), time.time(), None
def finish():
    once.acquire()
    for name in os.listdir(out):
        path = os.path.join(out, name)
        try:
            shutil.rmtree(path) if os.path.isdir(path) else os.remove(path)
        except OSError:
            pass
    with open(os.path.join(out, "result.json"), "w", encoding="utf-8") as f:
        json.dump({"runs": list(runs), "print": "".join(tape.parts), "seconds": round(time.time() - begun, 2), **told}, f)
    os._exit(0)
def late():
    told["note"] = f"yksi ajo kesti yli {plan['limit']} sekuntia"
    told["late"] = {"limit": plan["limit"], "done": len(runs), "line": tape.last[0], "at": tape.last[1]}
    if size is not None:
        told["late"]["scale"], told["late"]["settling"] = size, tape.quiet
    finish()
def fault(e):
    at = [f.lineno for f in traceback.extract_tb(e.__traceback__) if f.filename == "koe"]
    line = at[-1] if at else getattr(e, "lineno", None)
    text = code.splitlines()[line - 1].strip()[:160] if line and line <= len(code.splitlines()) else ""
    return (type(e).__name__ + ": " + str(e))[:600] + (f" (rivi {line}: {text})" if line else "")
def plain(r):
    if not isinstance(r, dict):
        raise TypeError("run ei palauttanut sanakirjaa")
    done = {}
    for k, v in list(r.items())[:40]:
        try:
            v = float(v)
        except (TypeError, ValueError):
            continue
        if not math.isfinite(v):
            raise ValueError(f"{k} ei ole äärellinen luku")
        done[str(k)[:60]] = v
    return done
def trial(run, seed, scale=None):
    random.seed(seed)
    if "numpy" in sys.modules:
        sys.modules["numpy"].random.seed(seed)
    clock = threading.Timer(plan["limit"], late)
    clock.daemon = True
    clock.start()
    start = time.time()
    tape.begin()
    value = plain(run(seed) if scale is None else run(seed, scale=scale))
    clock.cancel()
    return value, time.time() - start
# A trial run for a program whose run function has the size scale: the smallest size first, then double for as long
# as the estimated time of the next size fits in a third of the limit. The results and printouts of the trial runs are left out.
def settle(run, seed):
    global size
    goal, size, seen = plan["limit"] / 3, 1 / 64, []
    tape.quiet = True
    try:
        while True:
            try:
                spent = trial(run, seed, size)[1]
            except Exception:
                # Too small a size may crash the program. The full size shows whether the program works at all.
                seen.append([size, None])
                if size >= 1:
                    return 1.0, seen
                size = min(1.0, size * 2)
                continue
            seen.append([size, round(spent, 3)])
            if size >= 1 or spent > goal:
                return size, seen
            before = seen[-2][1] if len(seen) > 1 else None
            # Growth at double the size. A very short run does not tell about growth, so then it is assumed to be quadratic.
            power = min(3.0, max(1.0, math.log2(max(spent, 1e-6) / before))) if before and before >= 0.05 else 2.0
            if spent * 2 ** power > goal:
                return min(1.0, size * 2, size * (goal / max(spent, 1e-6)) ** (1 / power)), seen
            size = min(1.0, size * 2)
    finally:
        tape.quiet = False
seed = plan["seeds"][0]
try:
    clock = threading.Timer(plan["limit"], late)
    clock.daemon = True
    clock.start()
    space = {"__name__": "koe"}
    exec(compile(code, "koe", "exec"), space)
    run = space["run"]
    clock.cancel()
    try:
        scaled = "scale" in inspect.signature(run).parameters
    except (TypeError, ValueError):
        scaled = False
    scale = None
    if scaled:
        scale, told["settle"] = settle(run, plan["seeds"][0])
        scale = size = told["scale"] = round(scale, 4)
    for seed in plan["seeds"]:
        value, spent = trial(run, seed, scale)
        runs.append({"seed": seed, "value": value, "seconds": round(spent, 3)})
        tape.room = 0
    if runs[0]["seconds"] < 10:
        told["steady"] = trial(run, plan["seeds"][0], scale)[0] == runs[0]["value"]
except BaseException as e:
    runs.append({"seed": seed, "error": fault(e)})
finish()
"##;
/// Runs the experiment in isolation with every seed: no network, no files of the user.
/// The experiment's own error is in the result (`error` or `note`). `Err` means that the environment did not work.
pub fn experiment(runtime: &Path, code: &str, seeds: &[u64], limit_s: u64, cancel: &AtomicBool) -> Result<Value> {
    let plan = serde_json::to_vec(&json!({"seeds":seeds,"limit":limit_s}))?;
    let failed = |why: &str| Ok(json!({"runs":[],"print":"","seconds":0,"steady":null,"note":why}));
    let report = execute(
        &ComputeRequest {
            runtime_dir: runtime,
            script: BENCH,
            inputs: &[("koe.py", code.as_bytes()), ("plan.json", &plan)],
            allowed_outputs: &["result.json"],
            // Loading the libraries, the repeats, the checking run of the seed and a margin for ending neatly.
            // The repeats, the check of repeatability and the trial run, whose times together stay under the limit of one repeat.
            limits: experiment_limits(limit_s * (seeds.len() as u64 + 3) + 60),
        },
        cancel,
    );
    let report = match report {
        Ok(v) => v,
        Err(e) if ["disallowed output", "unexpected output", "symlink output", "too many output", "output size"].iter().any(|v| e.to_string().starts_with(v)) => {
            return failed("ohjelma jätti jälkeensä tiedostoja");
        }
        Err(e) => return Err(e),
    };
    match (report.outcome, report.primary_result) {
        (RunOutcome::Cancelled, _) => Err("cancelled".into()),
        (RunOutcome::Timeout, _) => failed("ohjelma kesti liian kauan eikä päättynyt itse"),
        (RunOutcome::Exited(0), Some(v)) if v["runs"].is_array() => Ok(v),
        (RunOutcome::Exited(code), _) => {
            // A general reason is enough for the user. In the log the code tells apart a crash, running out of memory and a start error.
            eprintln!("Koe päättyi koodilla {code:#x}, aikaa {} ms, muistia {} Mt", report.proof.elapsed_ms, report.proof.peak_memory_bytes >> 20);
            failed("ohjelma kaatui: muisti tai aika loppui")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn run(code: &str, cases: Value) -> Vec<Value> {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/tmp/hexel-calculator");
        let runtime = prepare_calculator(&dir).unwrap();
        assert!(available(&runtime));
        calculate(&runtime, code, cases.as_array().unwrap(), &AtomicBool::new(false)).unwrap()
    }
    #[test]
    fn full_runtime_is_staged_without_user_packages() {
        let dir = tempfile::tempdir().unwrap();
        let rt = prepare_runtime(&dir.path().join("rt")).unwrap();
        let locked: Vec<_> = fs::read_dir(&rt).unwrap().filter_map(|e| e.unwrap().file_name().into_string().ok()).filter(|n| n.ends_with("._pth")).collect();
        assert!(locked.len() == 1 && locked[0].starts_with("python3") && locked[0] != "python3._pth", "{locked:?}");
        assert_eq!(fs::read_to_string(rt.join(&locked[0])).unwrap(), "Lib\nDLLs\n.\n");
        assert!(rt.join("Lib/json/__init__.py").is_file() && !rt.join("Lib/site-packages").exists());
    }
    #[test]
    fn calculation_runs_isolated_for_every_case() {
        let cases = json!([{"a": 1, "b": 4}, {"a": 1, "b": 4}, {"a": 1, "b": 0}]);
        let ok = run("import random\nfrom fractions import Fraction\ndef calculate(v):\n    return {'osuus': Fraction(v['a'], v['b']) * 100, 'arpa': random.random()}", cases.clone());
        assert_eq!(ok[0]["value"]["osuus"], 25.0);
        // The same seed: the same result on every run.
        assert_eq!(ok[0], ok[1]);
        assert!(ok[2]["error"].as_str().unwrap().starts_with("ZeroDivisionError") && ok[2]["error"].as_str().unwrap().ends_with("(rivi 4)"), "{}", ok[2]);
        let kept = run("import csv, datetime, decimal, functools, itertools, math, re, statistics, collections, json, heapq, bisect, cmath, operator, string, typing, dataclasses, enum, textwrap\ndef calculate(v):\n    return {'a': statistics.NormalDist().inv_cdf(0.975), 'b': statistics.stdev([1, 2, 4])}", cases.clone());
        assert!((kept[0]["value"]["a"].as_f64().unwrap() - 1.959964).abs() < 1e-5, "{}", kept[0]);
        let error = |code: &str| run(code, cases.clone())[0]["error"].as_str().unwrap().to_string();
        assert!(error("import numpy").starts_with("ModuleNotFoundError"));
        assert!(error("def calculate(v:").starts_with("SyntaxError"));
        assert!(error("x = 1").contains("calculate"));
        assert!(error("def calculate(v):\n    return {'a': float('nan')}").contains("äärellinen"));
        assert!(error("def calculate(v):\n    return 5").contains("sanakirjaa"));
        // The network, the host's files and subprograms are closed, and an extra file is not valid.
        assert!(error("import socket\ndef calculate(v):\n    socket.create_connection(('127.0.0.1', 9), 1)").contains("Error"));
        assert!(error("import os\ndef calculate(v):\n    return {'a': len(os.listdir(r'C:\\Users'))}").starts_with("PermissionError"));
        assert!(error("import subprocess\ndef calculate(v):\n    subprocess.run(['cmd', '/c', 'echo'])").contains("Error"));
        assert_eq!(error("import os\ndef calculate(v):\n    open(os.path.join(os.environ['HEXEL_OUTPUT_DIR'], 'x.txt'), 'w').write('x')\n    return {'a': 1}"), "laskelma yritti kirjoittaa tiedostoja");
        assert_eq!(error("import os\ndef calculate(v):\n    os._exit(3)"), "laskelma keskeytyi: aika tai muisti loppui");
        assert!(error("def calculate(v):\n    return {'a': len('x' * 10**9)}").contains("MemoryError"));
    }
    /// The computer's libraries are included if they are installed. The test also works without them.
    #[test]
    fn experiment_repeats_and_stays_isolated() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/tmp/hexel-laboratorio");
        let tools = prepare_lab(&dir).unwrap();
        assert!(tools[0].starts_with("Python 3."), "{tools:?}");
        let go = |code: &str, seeds: &[u64], limit| experiment(&dir, code, seeds, limit, &AtomicBool::new(false)).unwrap();
        let has = |name: &str| tools.iter().any(|t| t.starts_with(name));
        let numeric = if has("numpy") && has("scipy") { "import numpy as np\nfrom scipy import stats\ndef run(seed):\n    x = np.random.default_rng(seed).normal(size=500)\n    print('otos', len(x))\n    return {'ka': x.mean(), 'p': stats.ttest_1samp(x, 0).pvalue, 'nimi': 'ohitetaan'}" } else { "import random\ndef run(seed):\n    x = [random.gauss(0, 1) for _ in range(500)]\n    print('otos', len(x))\n    return {'ka': sum(x) / 500, 'p': 1}" };
        let v = go(numeric, &[1, 2, 3], 60);
        let runs = v["runs"].as_array().unwrap();
        let print = v["print"].as_str().unwrap();
        assert!(v["scale"].is_null() && v["settle"].is_null(), "{v}");
        assert!(runs.len() == 3 && v["steady"] == true && print.starts_with('[') && print.ends_with(" s] otos 500\n") && print[1..print.len() - 13].parse::<f64>().is_ok_and(|s| s < 5.0), "{v}");
        assert!(runs[0]["value"]["ka"] != runs[1]["value"]["ka"] && runs[0]["value"].get("nimi").is_none());
        // One isolated run at a time is enough for several limits: an error is told with its line.
        let blocked = go("import os, socket, subprocess, sys\ndef shut(f):\n    try:\n        f()\n    except OSError:\n        return 1\n    return 0\ndef run(seed):\n    open('muisti.txt', 'w').write('x')\n    os.makedirs('valit', exist_ok=True)\n    home = os.path.dirname(sys.executable)\n    return {'verkko': shut(lambda: socket.create_connection(('127.0.0.1', 9), 1)), 'tiedostot': shut(lambda: os.listdir(r'C:\\Users')), 'kirjastot': shut(lambda: open(os.path.join(home, 'lib', 'x.py'), 'w')), 'ohjelmat': shut(lambda: subprocess.run(['cmd', '/c', 'echo']))}", &[1], 30);
        assert_eq!(blocked["runs"][0]["value"], json!({"verkko":1.0,"tiedostot":1.0,"kirjastot":1.0,"ohjelmat":1.0}), "{blocked}");
        let error = go("def run(seed):\n    if seed == 2:\n        return {'a': 1 / 0}\n    return {'a': 1}", &[1, 2, 3], 30);
        assert_eq!(error["runs"].as_array().unwrap().len(), 2);
        assert_eq!(error["runs"][1]["error"], "ZeroDivisionError: division by zero (rivi 3: return {'a': 1 / 0})");
        // An exceeded time tells how many repeats were completed and which line was printed last and when.
        let slow = go("import time\ndef run(seed):\n    print('alku', seed)\n    time.sleep(0.5 * seed)\n    print('vaihe', seed)\n    while seed > 1:\n        time.sleep(0.05)\n    return {'a': 1}", &[1, 2], 2);
        let late = &slow["late"];
        assert!(slow["note"].as_str().unwrap().contains("yli 2 sekuntia") && slow["runs"].as_array().unwrap().len() == 1, "{slow}");
        assert!(late["limit"] == 2 && late["done"] == 1 && late["line"] == "vaihe 2" && late["at"].as_f64().is_some_and(|s| (0.9..1.9).contains(&s)), "{slow}");
        assert!(slow["print"].as_str().unwrap().starts_with("[0.") && slow["print"].as_str().unwrap().contains(" s] alku 1\n[0.") && slow["print"].as_str().unwrap().ends_with(" s] vaihe 1\n"), "{slow}");
        // A program that supports a size: the trial run chooses the largest size whose repeat fits in a third of the limit.
        // The time grows directly with the size, so with a limit of 3 seconds the size is about a third.
        let sized = go("import time\ndef run(seed, scale=1.0):\n    time.sleep(3 * scale)\n    print('koko', scale)\n    return {'koko': scale}", &[1, 2, 3], 3);
        let scale = sized["scale"].as_f64().unwrap_or(0.0);
        let runs = sized["runs"].as_array().unwrap();
        assert!((0.25..0.45).contains(&scale) && runs.len() == 3 && runs.iter().all(|r| r["value"]["koko"] == scale), "{sized}");
        assert!(sized["settle"].as_array().is_some_and(|s| s.len() >= 4 && s[0][0] == 0.015625), "{sized}");
        // The outputs of the trial runs are left out: the checker sees only the first actual repeat.
        assert!(sized["print"].as_str().unwrap().ends_with(&format!(" s] koko {scale}\n")) && !sized["print"].as_str().unwrap().contains("0.015625"), "{sized}");
        // A size that is too small crashes the program, but a larger one works.
        let small = go("def run(seed, scale=1.0):\n    n = int(40 * scale)\n    return {'osuus': 10 / n}", &[1, 2, 3], 30);
        assert!(small["scale"] == 1.0 && small["runs"].as_array().unwrap().len() == 3 && small["settle"][0][1].is_null() && small["runs"][0]["value"]["osuus"] == 0.25, "{small}");
        // Even the smallest size exceeds the time: Hexell tells that the time was spent in the trial run.
        let heavy = go("import time\ndef run(seed, scale=1.0):\n    time.sleep(5)\n    return {'a': 1}", &[1, 2, 3], 2);
        assert!(heavy["runs"].as_array().unwrap().is_empty() && heavy["late"]["scale"] == 0.015625 && heavy["late"]["settling"] == true, "{heavy}");
        // A finished environment is valid as such.
        let begun = std::time::Instant::now();
        assert_eq!(prepare_lab(&dir).unwrap(), tools);
        assert!(begun.elapsed().as_secs() < 10);
        // A folder restored from a backup or cache: the files and the mark are there, the read permission is not.
        let path = fs::canonicalize(&dir).unwrap();
        let cleared = std::process::Command::new("icacls").arg(path.to_str().unwrap().trim_start_matches(r"\\?\")).args(["/remove:g", "*S-1-15-2-1"]).output().unwrap();
        assert!(cleared.status.success() && dir.join(SHARED).is_file());
        // First the run gets a temporary permission of its own, then the environment is made again.
        for fresh in [false, true] {
            if fresh {
                assert_eq!(prepare_lab(&dir).unwrap(), tools);
            }
            assert_eq!(is_shared(&dir), fresh);
            let again = go("def run(seed):\n    return {'a': seed}", &[1, 2], 30);
            assert_eq!(again["runs"].as_array().unwrap().len(), 2, "{again}");
        }
    }
}
