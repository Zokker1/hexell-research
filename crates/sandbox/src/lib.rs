use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fs;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

fn wide(s: &OsStr) -> Vec<u16> {
    s.encode_wide().chain([0]).collect()
}

#[repr(C)]
struct SandboxConfig {
    unique_name: *const u16,
    runtime_dir: *const u16,
    exe_path: *const u16,
    input_dir: *const u16,
    output_dir: *const u16,
    script_path: *const u16,
    memory_limit_bytes: u64,
    cpu_time_limit_ms: u64,
    wall_timeout_ms: u64,
    max_active_processes: u32,
    require_isolation: u32,
    shared_runtime: u32,
    cancel_flag: *const AtomicI32,
}

#[repr(C)]
#[derive(Default)]
struct SandboxReport {
    status: u32,
    error_code: u32,
    exit_code: u32,
    app_container: u32,
    capability_count: u32,
    in_job: u32,
    sid_matched: u32,
    active_processes_after: u32,
    elapsed_ms: u64,
    peak_memory_bytes: u64,
}

extern "C" {
    fn hexel_sandbox_is_appcontainer() -> bool;
    fn hexel_sandbox_pid_alive(pid: u32) -> bool;
    fn hexel_sandbox_share(path: *const u16) -> bool;
    fn hexel_sandbox_is_shared(path: *const u16) -> bool;
    fn hexel_sandbox_run(cfg: *const SandboxConfig, out: *mut SandboxReport);
}

pub fn is_appcontainer() -> bool {
    unsafe { hexel_sandbox_is_appcontainer() }
}

pub fn is_pid_alive(pid: u32) -> bool {
    unsafe { hexel_sandbox_pid_alive(pid) }
}

/// The mark of a finished runtime environment whose read permission was given to app containers when the folder was created.
pub const SHARED: &str = "hexel-shared.ok";
/// Gives isolated programs read permission to an empty folder owned by Hexell. The files copied there
/// inherit the permission. No write permission is given, and the user's folders are not touched.
pub fn share_readonly(dir: &Path) -> Result<()> {
    if fs::read_dir(dir)?.next().is_some() {
        return Err("shared runtime must start empty".into());
    }
    let path = wide(dir.as_os_str());
    if unsafe { hexel_sandbox_share(path.as_ptr()) } { Ok(()) } else { Err("shared runtime acl".into()) }
}
/// Is the shared environment still readable from an app container. The mark file is not enough: a restored folder
/// keeps the files but loses the permission, and the program then does not start.
pub fn is_shared(dir: &Path) -> bool {
    dir.join(SHARED).is_file() && [dir.to_path_buf(), dir.join("python.exe")].iter().all(|p| unsafe { hexel_sandbox_is_shared(wide(p.as_os_str()).as_ptr()) })
}

#[derive(Clone, Debug)]
pub struct Limits {
    pub memory_limit_bytes: u64,
    pub cpu_time_limit_ms: u64,
    pub wall_timeout_ms: u64,
    pub max_active_processes: u32,
    pub max_output_files: usize,
    pub max_output_bytes: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            memory_limit_bytes: 512 << 20,
            cpu_time_limit_ms: 15_000,
            wall_timeout_ms: 30_000,
            max_active_processes: 4,
            max_output_files: 16,
            max_output_bytes: 16 << 20,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RunOutcome {
    Exited(u32),
    Cancelled,
    Timeout,
}

#[derive(Clone, Debug)]
pub struct IsolationProof {
    pub app_container: bool,
    pub capability_count: u32,
    pub in_job: bool,
    pub sid_matched: bool,
    pub active_processes_after: u32,
    pub elapsed_ms: u64,
    pub peak_memory_bytes: u64,
    pub python_exe_sha256: String,
}

impl IsolationProof {
    pub fn to_json(&self) -> Value {
        json!({
            "app_container": self.app_container,
            "capability_count": self.capability_count,
            "in_job": self.in_job,
            "sid_matched": self.sid_matched,
            "active_processes_after": self.active_processes_after,
            "elapsed_ms": self.elapsed_ms,
            "peak_memory_bytes": self.peak_memory_bytes,
            "python_exe_sha256": self.python_exe_sha256,
        })
    }
}

#[derive(Clone, Debug)]
pub struct OutputArtifact {
    pub name: String,
    pub path: PathBuf,
    pub size: u64,
    pub sha256: String,
}

#[derive(Clone, Debug)]
pub struct SandboxResult {
    pub outcome: RunOutcome,
    pub proof: IsolationProof,
    pub artifacts: Vec<OutputArtifact>,
}

pub struct RunSpec<'a> {
    pub runtime_dir: &'a Path,
    pub input_dir: &'a Path,
    pub output_dir: &'a Path,
    pub script_name: &'a str,
    pub limits: Limits,
    pub allowed_outputs: Option<&'a [&'a str]>,
    pub require_isolation: bool,
}

fn sha256_file(path: &Path) -> Result<(u64, String)> {
    let bytes = fs::read(path)?;
    Ok((bytes.len() as u64, format!("{:x}", Sha256::digest(&bytes))))
}

fn copy_dir_filtered(src: &Path, dst: &Path, skip_top: &[&str]) -> Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if skip_top.iter().any(|s| s.eq_ignore_ascii_case(&name_str)) {
            continue;
        }
        let meta = fs::symlink_metadata(entry.path())?;
        if meta.file_type().is_symlink() || meta.file_attributes() & 0x400 != 0 {
            continue;
        }
        let target = dst.join(&name);
        if meta.is_dir() {
            copy_dir_filtered(&entry.path(), &target, &[])?;
        } else if meta.is_file() {
            fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

fn stage_program(src_dir: &Path, dest_dir: &Path) -> Result<()> {
    fs::create_dir_all(dest_dir)?;
    for entry in fs::read_dir(src_dir)? {
        let entry = entry?;
        let name = entry.file_name();
        let lower = name.to_string_lossy().to_ascii_lowercase();
        let meta = fs::symlink_metadata(entry.path())?;
        if meta.is_file()
            && (lower == "python.exe" || lower.ends_with(".dll"))
        {
            fs::copy(entry.path(), dest_dir.join(&name))?;
        }
    }
    Ok(())
}

/// Lock Python search path strictly to the staged runtime directory. The file is named after the version DLL.
pub fn lock_search_path(dest_dir: &Path, paths: &str) -> Result<()> {
    let version = fs::read_dir(dest_dir)?
        .filter_map(|e| Some(e.ok()?.file_name().to_str()?.to_ascii_lowercase()))
        .find_map(|n| n.strip_suffix(".dll").filter(|v| v.len() > 7 && v.strip_prefix("python3").is_some_and(|d| d.bytes().all(|b| b.is_ascii_digit()))).map(str::to_string))
        .ok_or("python version missing")?;
    fs::write(dest_dir.join(format!("{version}._pth")), paths)?;
    Ok(())
}

/// A small environment for calculations: the program, the necessary extensions and the standard library as one file
/// (`pack` makes it). The access right is given and removed file by file, so a small number
/// of files shortens every calculation by seconds.
pub fn stage_python_calculator(python_exe: &Path, dest_dir: &Path, pack: impl Fn(&Path, &Path) -> Result<()>) -> Result<PathBuf> {
    let src_dir = python_exe.parent().ok_or("python parent missing")?;
    let marker = dest_dir.join("hexel-calculator.ok");
    if marker.is_file() && dest_dir.join("python.exe").is_file() {
        return Ok(dest_dir.to_path_buf());
    }
    stage_program(src_dir, dest_dir)?;
    let skip = ["_test", "_ctypes_test", "xxlimited", "tcl", "tk", "_tkinter", "zlib1", "libcrypto", "libssl", "_ssl", "_hashlib", "sqlite3", "_sqlite3"];
    fs::create_dir_all(dest_dir.join("DLLs"))?;
    for entry in fs::read_dir(src_dir.join("DLLs"))? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        if (name.ends_with(".pyd") || name.ends_with(".dll")) && !skip.iter().any(|s| name.starts_with(s)) && fs::symlink_metadata(entry.path())?.is_file() {
            fs::copy(entry.path(), dest_dir.join("DLLs").join(entry.file_name()))?;
        }
    }
    pack(&src_dir.join("Lib"), &dest_dir.join("library.zip"))?;
    lock_search_path(dest_dir, "library.zip\nDLLs\n.\n")?;
    fs::write(&marker, "ok")?;
    Ok(dest_dir.to_path_buf())
}

/// Stage a clean, read-only Python runtime copy excluding site-packages/tests/GUI libs.
/// Never modifies the ACLs of the user's host Python installation!
pub fn stage_python_runtime(python_exe: &Path, dest_dir: &Path) -> Result<PathBuf> {
    let src_dir = python_exe.parent().ok_or("python parent missing")?;
    let exe_dst = dest_dir.join("python.exe");
    let marker = dest_dir.join("hexel-runtime.ok");
    if marker.is_file() && exe_dst.is_file() {
        return Ok(dest_dir.to_path_buf());
    }
    stage_program(src_dir, dest_dir)?;
    if src_dir.join("DLLs").is_dir() {
        copy_dir_filtered(&src_dir.join("DLLs"), &dest_dir.join("DLLs"), &[])?;
    }
    if src_dir.join("Lib").is_dir() {
        copy_dir_filtered(
            &src_dir.join("Lib"),
            &dest_dir.join("Lib"),
            &[
                "site-packages",
                "test",
                "idlelib",
                "turtledemo",
                "tkinter",
                "ensurepip",
                "__pycache__",
            ],
        )?;
    }
    lock_search_path(dest_dir, "Lib\nDLLs\n.\n")?;
    fs::write(&marker, "ok")?;
    Ok(dest_dir.to_path_buf())
}

fn validate_outputs(
    output_dir: &Path,
    allowed: Option<&[&str]>,
    max_files: usize,
    max_bytes: u64,
) -> Result<Vec<OutputArtifact>> {
    let mut artifacts = Vec::new();
    let mut total_bytes = 0u64;
    for entry in fs::read_dir(output_dir)? {
        let entry = entry?;
        let meta = fs::symlink_metadata(entry.path())?;
        if meta.file_type().is_symlink() || meta.file_attributes() & 0x400 != 0 {
            return Err("symlink output rejected".into());
        }
        if meta.is_dir() {
            return Err("unexpected output directory".into());
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if let Some(list) = allowed {
            if !list.iter().any(|a| *a == name) {
                return Err(format!("disallowed output file: {name}").into());
            }
        }
        artifacts.push(OutputArtifact {
            name,
            path: entry.path(),
            size: 0,
            sha256: String::new(),
        });
    }
    if artifacts.len() > max_files {
        return Err("too many output files".into());
    }
    artifacts.sort_by(|a, b| a.name.cmp(&b.name));
    for art in &mut artifacts {
        let (size, sha) = sha256_file(&art.path)?;
        total_bytes = total_bytes
            .checked_add(size)
            .ok_or("output size overflow")?;
        if total_bytes > max_bytes {
            return Err("output size limit exceeded".into());
        }
        art.size = size;
        art.sha256 = sha;
    }
    Ok(artifacts)
}

/// Execute a Python script strictly inside a Windows AppContainer + Job Object.
/// Refuses to run without isolation (`require_isolation == false` is always rejected).
pub fn run_python(spec: &RunSpec<'_>, cancel: &AtomicBool) -> Result<SandboxResult> {
    if !spec.require_isolation {
        return Err("isolation required".into());
    }
    if spec.script_name.contains(['/', '\\', ':']) || spec.script_name.contains("..") {
        return Err("invalid script name".into());
    }
    let exe_path = spec.runtime_dir.join("python.exe");
    if !exe_path.is_file() {
        return Err("python runtime missing".into());
    }
    let script_path = spec.input_dir.join(spec.script_name);
    if !script_path.is_file() {
        return Err("script missing".into());
    }
    let (_, python_exe_sha256) = sha256_file(&exe_path)?;

    let unique = format!(
        "Hexel.Compute.{}.{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    );
    let w_unique = wide(OsStr::new(&unique));
    let w_runtime = wide(spec.runtime_dir.as_os_str());
    let w_exe = wide(exe_path.as_os_str());
    let w_input = wide(spec.input_dir.as_os_str());
    let w_output = wide(spec.output_dir.as_os_str());
    let w_script = wide(script_path.as_os_str());

    let native_cancel = AtomicI32::new(if cancel.load(Ordering::Acquire) { 1 } else { 0 });
    let stop_bridge = AtomicBool::new(false);
    let report = thread::scope(|s| {
        let cancel_ref = &native_cancel;
        let stop_ref = &stop_bridge;
        let bridge = s.spawn(move || {
            while !stop_ref.load(Ordering::Acquire) {
                if cancel.load(Ordering::Acquire) {
                    cancel_ref.store(1, Ordering::Release);
                    break;
                }
                thread::sleep(Duration::from_millis(10));
            }
        });
        let cfg = SandboxConfig {
            unique_name: w_unique.as_ptr(),
            runtime_dir: w_runtime.as_ptr(),
            exe_path: w_exe.as_ptr(),
            input_dir: w_input.as_ptr(),
            output_dir: w_output.as_ptr(),
            script_path: w_script.as_ptr(),
            memory_limit_bytes: spec.limits.memory_limit_bytes,
            cpu_time_limit_ms: spec.limits.cpu_time_limit_ms,
            wall_timeout_ms: spec.limits.wall_timeout_ms,
            max_active_processes: spec.limits.max_active_processes,
            require_isolation: 1,
            // Without the shared permission the run gets a permission of its own, removed after the run.
            shared_runtime: is_shared(spec.runtime_dir) as u32,
            cancel_flag: &native_cancel,
        };
        let mut rep = SandboxReport::default();
        unsafe { hexel_sandbox_run(&cfg, &mut rep) };
        stop_bridge.store(true, Ordering::Release);
        let _ = bridge.join();
        rep
    });

    if report.status == 1 {
        return Err(format!("sandbox failed (error {})", report.error_code).into());
    }
    if report.app_container != 1
        || report.capability_count != 0
        || report.in_job != 1
        || report.sid_matched != 1
    {
        return Err("isolation verification failed".into());
    }

    let outcome = match report.status {
        0 => RunOutcome::Exited(report.exit_code),
        2 => RunOutcome::Cancelled,
        3 => RunOutcome::Timeout,
        _ => return Err("unknown sandbox status".into()),
    };

    let artifacts = if matches!(outcome, RunOutcome::Exited(0)) {
        validate_outputs(
            spec.output_dir,
            spec.allowed_outputs,
            spec.limits.max_output_files,
            spec.limits.max_output_bytes,
        )?
    } else {
        vec![]
    };

    Ok(SandboxResult {
        outcome,
        proof: IsolationProof {
            app_container: true,
            capability_count: report.capability_count,
            in_job: true,
            sid_matched: true,
            active_processes_after: report.active_processes_after,
            elapsed_ms: report.elapsed_ms,
            peak_memory_bytes: report.peak_memory_bytes,
            python_exe_sha256,
        },
        artifacts,
    })
}

pub fn summarize_artifacts(artifacts: &[OutputArtifact]) -> BTreeMap<String, Value> {
    artifacts
        .iter()
        .map(|a| (a.name.clone(), json!({"size": a.size, "sha256": a.sha256})))
        .collect()
}
