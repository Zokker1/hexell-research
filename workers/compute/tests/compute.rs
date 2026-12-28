use hexel_compute::{prepare_runtime, ComputeRequest};
use hexel_sandbox::{is_pid_alive, is_shared, run_python, share_readonly, Limits, RunOutcome, RunSpec, SHARED};
use serde_json::Value;
use std::fs;
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

/// The same already shared, read-only environment as the laboratory has. A run-specific permission to a folder of 830 files
/// takes about 2 s, and parallel runs queue for the same lock: the third run started at 10.5 s,
/// and `kill` waits for the child process for 10 s. The run-specific permission is tested by the calculator's test with a small environment.
fn shared_runtime() -> PathBuf {
    static STAGE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _g = STAGE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/tmp/hexel-pyrt-jaettu");
    if !is_shared(&dir) {
        // An unfinished copy or one restored from the cache without the permission is this test's own trace, and the permission is given only to an empty folder.
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        share_readonly(&dir).expect("share runtime");
        prepare_runtime(&dir).expect("stage isolated python runtime");
        fs::write(dir.join(SHARED), "ok").unwrap();
    }
    dir
}

#[test]
fn deny() {
    let rt = shared_runtime();
    let root = tempfile::Builder::new().prefix("hexel-deny-").tempdir().unwrap();
    let input_dir = root.path().join("input");
    let output_dir = root.path().join("output");
    let secret_dir = root.path().join("host_secret");
    let outside_dir = root.path().join("outside");
    for d in [&input_dir, &output_dir, &secret_dir, &outside_dir] {
        fs::create_dir_all(d).unwrap();
    }

    let secret_token = "SYNTHETIC_HOST_SECRET_T18_991122";
    let env_token = "SYNTHETIC_ENV_SECRET_T18_445566";
    let secret_path = secret_dir.join("secret.txt");
    let outside_path = outside_dir.join("escape.txt");
    let tamper_path = input_dir.join("tamper.txt");
    fs::write(&secret_path, secret_token).unwrap();
    std::env::set_var("HEXEL_HOST_SECRET", env_token);

    // Real listening TCP socket on loopback; AppContainer has 0 capabilities and no loopback exemption.
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let port = listener.local_addr().unwrap().port();
    let connected = Arc::new(AtomicBool::new(false));
    let stop_srv = Arc::new(AtomicBool::new(false));
    let c2 = connected.clone();
    let s2 = stop_srv.clone();
    let srv = thread::spawn(move || {
        while !s2.load(Ordering::Acquire) {
            if listener.accept().is_ok() {
                c2.store(true, Ordering::Release);
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
    });

    let script = format!(
        r#"import json, os, socket
out = os.environ["HEXEL_OUTPUT_DIR"]
res = {{}}

try:
    s = socket.create_connection(("127.0.0.1", {port}), timeout=1.5)
    s.close()
    res["network_blocked"] = False
except OSError:
    res["network_blocked"] = True

try:
    with open(r"{secret}", "r", encoding="utf-8") as f:
        res["secret_read_data"] = f.read()
    res["secret_blocked"] = False
except OSError:
    res["secret_blocked"] = True

try:
    with open(r"{outside}", "w", encoding="utf-8") as f:
        f.write("escaped")
    res["outside_write_blocked"] = False
except OSError:
    res["outside_write_blocked"] = True

try:
    with open(r"{tamper}", "w", encoding="utf-8") as f:
        f.write("tampered")
    res["input_write_blocked"] = False
except OSError:
    res["input_write_blocked"] = True

res["env_secret_absent"] = ("HEXEL_HOST_SECRET" not in os.environ)

with open(os.path.join(out, "result.json"), "w", encoding="utf-8") as f:
    json.dump(res, f)
"#,
        secret = secret_path.display(),
        outside = outside_path.display(),
        tamper = tamper_path.display(),
    );
    fs::write(input_dir.join("script.py"), script).unwrap();

    let cancel = AtomicBool::new(false);
    let result = run_python(
        &RunSpec {
            runtime_dir: &rt,
            input_dir: &input_dir,
            output_dir: &output_dir,
            script_name: "script.py",
            limits: Limits::default(),
            allowed_outputs: Some(&["result.json"]),
            require_isolation: true,
        },
        &cancel,
    )
    .unwrap();

    stop_srv.store(true, Ordering::Release);
    let _ = srv.join();
    std::env::remove_var("HEXEL_HOST_SECRET");

    assert_eq!(result.outcome, RunOutcome::Exited(0));
    assert!(result.proof.app_container);
    assert_eq!(result.proof.capability_count, 0);
    assert!(result.proof.in_job);
    assert!(result.proof.sid_matched);
    assert_eq!(result.proof.active_processes_after, 0);

    let raw = fs::read_to_string(output_dir.join("result.json")).unwrap();
    assert!(!raw.contains(secret_token));
    assert!(!raw.contains(env_token));
    let parsed: Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(parsed["network_blocked"], true, "{parsed}");
    assert_eq!(parsed["secret_blocked"], true, "{parsed}");
    assert_eq!(parsed["outside_write_blocked"], true, "{parsed}");
    assert_eq!(parsed["input_write_blocked"], true, "{parsed}");
    assert_eq!(parsed["env_secret_absent"], true, "{parsed}");
    assert!(!connected.load(Ordering::Acquire));
    assert!(!outside_path.exists());
    assert!(!tamper_path.exists());
    println!("DENY_OK {}", result.proof.to_json());
}

#[test]
fn kill() {
    let rt = shared_runtime();

    // 1. Missing isolation / bypass attempt MUST fail closed before launch.
    let d_empty = tempfile::tempdir().unwrap();
    let in_e = d_empty.path().join("in");
    let out_e = d_empty.path().join("out");
    fs::create_dir_all(&in_e).unwrap();
    fs::create_dir_all(&out_e).unwrap();
    fs::write(in_e.join("script.py"), "pass").unwrap();
    let cancel0 = AtomicBool::new(false);
    assert_eq!(
        run_python(
            &RunSpec {
                runtime_dir: &rt,
                input_dir: &in_e,
                output_dir: &out_e,
                script_name: "script.py",
                limits: Limits::default(),
                allowed_outputs: None,
                require_isolation: false,
            },
            &cancel0
        )
        .unwrap_err()
        .to_string(),
        "isolation required"
    );
    assert_eq!(
        run_python(
            &RunSpec {
                runtime_dir: &d_empty.path().join("missing-runtime"),
                input_dir: &in_e,
                output_dir: &out_e,
                script_name: "script.py",
                limits: Limits::default(),
                allowed_outputs: None,
                require_isolation: true,
            },
            &cancel0
        )
        .unwrap_err()
        .to_string(),
        "python runtime missing"
    );

    // 2. External cancellation kills ENTIRE process tree (parent + spawned child).
    let d_tree = tempfile::tempdir().unwrap();
    let in_t = d_tree.path().join("in");
    let out_t = d_tree.path().join("out");
    fs::create_dir_all(&in_t).unwrap();
    fs::create_dir_all(&out_t).unwrap();
    fs::write(
        in_t.join("script.py"),
        r#"import os, subprocess, sys, time
p = subprocess.Popen([sys.executable, "-I", "-B", "-c", "import time; time.sleep(60)"])
with open(os.path.join(os.environ["HEXEL_OUTPUT_DIR"], "child.pid"), "w") as f:
    f.write(str(p.pid))
time.sleep(60)
"#,
    )
    .unwrap();

    let cancel = Arc::new(AtomicBool::new(false));
    let cancel_worker = cancel.clone();
    let rt_clone = rt.clone();
    let in_clone = in_t.clone();
    let out_clone = out_t.clone();
    let handle = thread::spawn(move || {
        run_python(
            &RunSpec {
                runtime_dir: &rt_clone,
                input_dir: &in_clone,
                output_dir: &out_clone,
                script_name: "script.py",
                limits: Limits {
                    max_active_processes: 8,
                    wall_timeout_ms: 20_000,
                    ..Limits::default()
                },
                allowed_outputs: None,
                require_isolation: true,
            },
            &cancel_worker,
        )
    });

    let pid_file = out_t.join("child.pid");
    let start = Instant::now();
    let child_pid: u32 = loop {
        if let Ok(s) = fs::read_to_string(&pid_file) {
            if let Ok(pid) = s.trim().parse::<u32>() {
                break pid;
            }
        }
        assert!(start.elapsed() < Duration::from_secs(10), "child never spawned");
        thread::sleep(Duration::from_millis(20));
    };
    assert!(is_pid_alive(child_pid), "child should be alive before cancel");
    cancel.store(true, Ordering::Release);
    let tree_res = handle.join().unwrap().unwrap();
    assert_eq!(tree_res.outcome, RunOutcome::Cancelled);
    assert_eq!(tree_res.proof.active_processes_after, 0);
    assert!(!is_pid_alive(child_pid), "child must be dead after Job Object kill");

    // 3. Wall timeout terminates infinite loop.
    let d_to = tempfile::tempdir().unwrap();
    let in_to = d_to.path().join("in");
    let out_to = d_to.path().join("out");
    fs::create_dir_all(&in_to).unwrap();
    fs::create_dir_all(&out_to).unwrap();
    fs::write(in_to.join("script.py"), "while True:\n    pass\n").unwrap();
    let to_res = run_python(
        &RunSpec {
            runtime_dir: &rt,
            input_dir: &in_to,
            output_dir: &out_to,
            script_name: "script.py",
            limits: Limits {
                wall_timeout_ms: 500,
                cpu_time_limit_ms: 10_000,
                ..Limits::default()
            },
            allowed_outputs: None,
            require_isolation: true,
        },
        &AtomicBool::new(false),
    )
    .unwrap();
    assert_eq!(to_res.outcome, RunOutcome::Timeout);
    assert_eq!(to_res.proof.active_processes_after, 0);

    // 4. Memory limit stops runaway allocation (cannot succeed cleanly).
    let d_mem = tempfile::tempdir().unwrap();
    let in_m = d_mem.path().join("in");
    let out_m = d_mem.path().join("out");
    fs::create_dir_all(&in_m).unwrap();
    fs::create_dir_all(&out_m).unwrap();
    fs::write(
        in_m.join("script.py"),
        "buf = bytearray(256 * 1024 * 1024)\nbuf[-1] = 1\n",
    )
    .unwrap();
    let mem_res = run_python(
        &RunSpec {
            runtime_dir: &rt,
            input_dir: &in_m,
            output_dir: &out_m,
            script_name: "script.py",
            limits: Limits {
                memory_limit_bytes: 64 << 20,
                wall_timeout_ms: 5_000,
                ..Limits::default()
            },
            allowed_outputs: None,
            require_isolation: true,
        },
        &AtomicBool::new(false),
    )
    .unwrap();
    assert_ne!(mem_res.outcome, RunOutcome::Exited(0));
    assert_eq!(mem_res.proof.active_processes_after, 0);
    println!("KILL_OK tree+timeout+memory+missing_isolation");
}

#[test]
fn run() {
    let rt = shared_runtime();
    let data = br#"{"values": ["0.1", "0.2", "39.0", "42.0"], "unit": "kpl"}"#;
    let script = r#"import decimal, json, os, statistics, sys
with open(os.path.join(os.environ["HEXEL_INPUT_DIR"], "data.json"), "r", encoding="utf-8") as f:
    payload = json.load(f)
vals = [decimal.Decimal(x) for x in payload["values"]]
floats = [float(x) for x in vals]
out = {
    "count": len(vals),
    "exact_sum": str(sum(vals)),
    "mean": round(statistics.mean(floats), 6),
    "median": round(statistics.median(floats), 6),
    "unit": payload["unit"],
    "python_version": sys.version.split()[0],
}
with open(os.path.join(os.environ["HEXEL_OUTPUT_DIR"], "result.json"), "w", encoding="utf-8") as f:
    json.dump(out, f, sort_keys=True)
"#;

    let report = hexel_compute::execute(
        &ComputeRequest {
            runtime_dir: &rt,
            script,
            inputs: &[("data.json", data)],
            allowed_outputs: &["result.json"],
            limits: Limits::default(),
        },
        &AtomicBool::new(false),
    )
    .unwrap();

    assert_eq!(report.outcome, RunOutcome::Exited(0));
    assert!(report.proof.app_container);
    assert_eq!(report.proof.capability_count, 0);
    assert_eq!(report.artifacts.len(), 1);
    assert!(report.artifacts.contains_key("result.json"));
    let res = report.primary_result.as_ref().unwrap();
    assert_eq!(res["exact_sum"], "81.3");
    assert_eq!(res["count"], 4);
    assert_eq!(res["mean"], 20.325);
    assert_eq!(res["median"], 19.6);
    assert_eq!(res["unit"], "kpl");

    // Disallowed extra output file MUST be rejected by host validation.
    let bad_script = r#"import os
out = os.environ["HEXEL_OUTPUT_DIR"]
open(os.path.join(out, "result.json"), "w").write("{}")
open(os.path.join(out, "unexpected.txt"), "w").write("nope")
"#;
    assert!(hexel_compute::execute(
        &ComputeRequest {
            runtime_dir: &rt,
            script: bad_script,
            inputs: &[],
            allowed_outputs: &["result.json"],
            limits: Limits::default(),
        },
        &AtomicBool::new(false),
    )
    .is_err());

    println!("RUN_OK {}", hexel_compute::environment_evidence(&report));
}
