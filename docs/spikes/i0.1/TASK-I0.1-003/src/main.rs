//! `dsh-probe` — thin Windows executor for the TASK-I0.1-003 DSH CLI probe.
//!
//! ```text
//! dsh-probe --print-build-info
//! dsh-probe verify --scenario <repeatable-startup|stdio-separation|env-leak-sanitation>
//!                  [--node <node.exe>] [--dsh-bin <bin.js>]
//! ```
//!
//! Each scenario is one self-contained Harness `binary_fingerprint` operation
//! (hard 5 s timeout): it spawns real `node.exe <@deepseek-ai/dsh>/lib/bin.js`
//! processes, performs real Agent Client Protocol `initialize` handshakes over
//! stdio NDJSON, reclaims every child, and prints exactly one compact JSON
//! line on stdout. exit 0 = every assertion passed. `verify` writes nothing.
//!
//! Because a single DSH instance needs ~3.4 s to boot (node startup dominates),
//! the two instances of each scenario run **in parallel**, finishing in ~3.5 s
//! and leaving ~1.5 s of headroom under the 5 s operation timeout.
//!
//! The I0.1 Harness launches adapters with an empty environment. This binary
//! therefore reconstructs, from what Windows itself knows (GetSystemDirectoryW
//! and SHGetFolderPathW), the minimal environment the node child needs, and
//! never echoes any environment dump into its output.

use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

// ── constants ────────────────────────────────────────────────────────────────

const PRODUCT: &str = "dsh-probe";
const VERSION: &str = env!("CARGO_PKG_VERSION");

const PROFILE: &str = "acp";
const EXPECTED_AGENT_NAME: &str = "deepseek-harness-acp";
const EXPECTED_PROTOCOL_VERSION: u64 = 1;
const BAD_PROFILE: &str = "no-such-profile";

const CANARY_ENV_NAME: &str = "MAESTRO_CANARY_SECRET_003";
const CANARY_VALUE: &str = "maestro-sentinel-do-not-leak-003";

/// Per-instance deadline. The Harness kills the whole operation at 5 s, so the
/// two parallel instances must both be reclaimed well before that.
const INSTANCE_DEADLINE_MS: u64 = 4_200;

/// The frozen ACP initialize request (one NDJSON frame).
const INIT_FRAME: &str = "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\
\"params\":{\"protocolVersion\":1,\"clientCapabilities\":{}}}\n";

const USAGE: &str = "\
dsh-probe --print-build-info
dsh-probe verify --scenario <repeatable-startup|stdio-separation|env-leak-sanitation> [--node <node.exe>] [--dsh-bin <bin.js>]";

fn init_frame() -> &'static str {
    INIT_FRAME
}

fn git_sha() -> &'static str {
    option_env!("DSH_PROBE_GIT_SHA").unwrap_or("unknown")
}

fn git_sha_short() -> &'static str {
    option_env!("DSH_PROBE_GIT_SHA_SHORT").unwrap_or("unknown")
}

fn built_at_utc() -> &'static str {
    option_env!("DSH_PROBE_BUILT_AT_UTC").unwrap_or("unknown")
}

// ── entry ────────────────────────────────────────────────────────────────────

fn main() -> std::process::ExitCode {
    // First thing: survive an env-clearing launcher (TASK-I0.1-009 Harness).
    ensure_minimal_win32_environment();

    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(command) = args.first().map(String::as_str) else {
        eprintln!("{USAGE}");
        return std::process::ExitCode::from(2);
    };
    match command {
        "--print-build-info" => {
            println!(
                "{}",
                json!({
                    "product": PRODUCT,
                    "version": VERSION,
                    "git_sha": git_sha(),
                    "git_sha_short": git_sha_short(),
                    "built_at_utc": built_at_utc(),
                })
            );
            std::process::ExitCode::SUCCESS
        }
        "--help" | "-h" | "help" => {
            println!("{USAGE}");
            std::process::ExitCode::SUCCESS
        }
        "verify" => {
            let scenario = flag(&args[1..], "--scenario").unwrap_or_default();
            let node_flag = flag(&args[1..], "--node");
            let bin_flag = flag(&args[1..], "--dsh-bin");
            std::process::ExitCode::from(run_verify(&scenario, node_flag, bin_flag))
        }
        other => {
            eprintln!("unknown command {other}\n{USAGE}");
            std::process::ExitCode::from(2)
        }
    }
}

fn flag(args: &[String], name: &str) -> Option<String> {
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        if arg == name {
            return iter.next().cloned();
        }
        if let Some(value) = arg.strip_prefix(&format!("{name}=")) {
            return Some(value.to_string());
        }
    }
    None
}

// ── DSH / node discovery ─────────────────────────────────────────────────────

#[derive(Debug, Clone)]
struct DshPaths {
    node: String,
    bin_js: String,
    source: &'static str,
}

/// Numeric sort key for version-ish directory names ("22.23.4-6" -> [22,23,4,6]).
fn version_key(name: &str) -> Vec<u32> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for c in name.chars() {
        if c.is_ascii_digit() {
            cur.push(c);
        } else if !cur.is_empty() {
            out.push(cur.parse::<u32>().unwrap_or(0));
            cur.clear();
        }
    }
    if !cur.is_empty() {
        out.push(cur.parse::<u32>().unwrap_or(0));
    }
    if out.is_empty() {
        out.push(0);
    }
    out
}

fn split_drive(path: &str) -> (String, String) {
    let bytes = path.as_bytes();
    if bytes.len() >= 2 && bytes[1] == b':' {
        (path[..2].to_string(), path[2..].to_string())
    } else {
        (String::new(), path.to_string())
    }
}

/// Locate node.exe and `@deepseek-ai/dsh/lib/bin.js`. A failed probe is
/// reported as `available=false` with a stable error_code — never a null, and
/// never a spoofed success.
fn locate_dsh(node_flag: Option<&str>, bin_flag: Option<&str>) -> Result<DshPaths, String> {
    if let (Some(node), Some(bin)) = (node_flag, bin_flag) {
        if Path::new(node).is_file() && Path::new(bin).is_file() {
            return Ok(DshPaths {
                node: node.to_string(),
                bin_js: bin.to_string(),
                source: "explicit-flags",
            });
        }
        return Err("DSH_NOT_FOUND: explicit --node/--dsh-bin paths do not exist".to_string());
    }

    let userprofile = user_profile_dir();
    if let Some(profile) = userprofile {
        // Candidate 1: WorkBuddy embedded node (highest version directory wins).
        let versions = PathBuf::from(&profile)
            .join(".workbuddy")
            .join("binaries")
            .join("node")
            .join("versions");
        if versions.is_dir() {
            let mut best: Option<PathBuf> = None;
            if let Ok(entries) = std::fs::read_dir(&versions) {
                for entry in entries.flatten() {
                    let dir = entry.path();
                    if dir.is_dir() && dir.join("node.exe").is_file() {
                        let better = match &best {
                            Some(current) => {
                                version_key(&dir.file_name().unwrap_or_default().to_string_lossy())
                                    > version_key(
                                        &current.file_name().unwrap_or_default().to_string_lossy(),
                                    )
                            }
                            None => true,
                        };
                        if better {
                            best = Some(dir);
                        }
                    }
                }
            }
            if let Some(dir) = best {
                let bin_js = dir
                    .join("node_modules")
                    .join("@deepseek-ai")
                    .join("dsh")
                    .join("lib")
                    .join("bin.js");
                if bin_js.is_file() {
                    return Ok(DshPaths {
                        node: dir.join("node.exe").to_string_lossy().into_owned(),
                        bin_js: bin_js.to_string_lossy().into_owned(),
                        source: "workbuddy-embedded",
                    });
                }
            }
        }
        // Candidate 2: system node + npm-global dsh.
        let system_node = PathBuf::from(r"C:\Program Files\nodejs\node.exe");
        let npm_bin = PathBuf::from(&profile)
            .join("AppData")
            .join("Roaming")
            .join("npm")
            .join("node_modules")
            .join("@deepseek-ai")
            .join("dsh")
            .join("lib")
            .join("bin.js");
        if system_node.is_file() && npm_bin.is_file() {
            return Ok(DshPaths {
                node: system_node.to_string_lossy().into_owned(),
                bin_js: npm_bin.to_string_lossy().into_owned(),
                source: "system-npm",
            });
        }
    }
    Err("DSH_NOT_FOUND: no candidate node.exe + @deepseek-ai/dsh/lib/bin.js found".to_string())
}

// ── environment reconstruction ───────────────────────────────────────────────

/// Derive `C:\Windows` from the system directory (pure string logic, tested).
fn system_root_from_system_dir(system_dir: &str) -> Option<String> {
    const SUFFIX: &str = "\\system32";
    let lower = system_dir.to_ascii_lowercase();
    let stem = lower.strip_suffix(SUFFIX)?;
    if stem.is_empty() {
        return None;
    }
    Some(system_dir[..stem.len()].to_string())
}

/// Windows-only: restore SystemRoot/windir in *this* process when a launcher
/// stripped the environment. We only tell the process what Windows already
/// knows. Must run before any subsystem that reads these variables directly.
#[cfg(windows)]
fn ensure_minimal_win32_environment() {
    use windows_sys::Win32::System::Environment::SetEnvironmentVariableW;
    use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;

    fn wide(text: &str) -> Vec<u16> {
        use std::os::windows::ffi::OsStrExt;
        let mut out: Vec<u16> = std::ffi::OsStr::new(text).encode_wide().collect();
        out.push(0);
        out
    }

    if std::env::var_os("SystemRoot").is_some() {
        return;
    }
    // SAFETY: `buf` is a writable buffer of `buf.len()` u16s for the duration
    // of the call; `GetSystemDirectoryW` NUL-terminates its output.
    let mut buf = [0u16; 512];
    let len = unsafe { GetSystemDirectoryW(buf.as_mut_ptr(), buf.len() as u32) };
    if len == 0 || len as usize >= buf.len() {
        return;
    }
    let system_dir = String::from_utf16_lossy(&buf[..len as usize]);
    let Some(root) = system_root_from_system_dir(&system_dir) else {
        return;
    };
    // SAFETY: both strings are NUL-terminated UTF-16 buffers that outlive the call.
    unsafe {
        SetEnvironmentVariableW(wide("SystemRoot").as_ptr(), wide(&root).as_ptr());
    }
    if std::env::var_os("windir").is_none() {
        // SAFETY: as above.
        unsafe {
            SetEnvironmentVariableW(wide("windir").as_ptr(), wide(&root).as_ptr());
        }
    }
}

#[cfg(not(windows))]
fn ensure_minimal_win32_environment() {}

#[cfg(windows)]
fn system_directory() -> Option<String> {
    use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;
    // SAFETY: `buf` is a writable buffer of `buf.len()` u16s; the API
    // NUL-terminates its output.
    let mut buf = [0u16; 512];
    let len = unsafe { GetSystemDirectoryW(buf.as_mut_ptr(), buf.len() as u32) };
    if len == 0 || len as usize >= buf.len() {
        return None;
    }
    Some(String::from_utf16_lossy(&buf[..len as usize]))
}

#[cfg(not(windows))]
fn system_directory() -> Option<String> {
    None
}

/// Resolve a shell folder without touching the environment (works under an
/// empty process environment, unlike %USERPROFILE% lookups).
#[cfg(windows)]
fn shell_folder(csidl: i32) -> Option<String> {
    use windows_sys::Win32::UI::Shell::SHGetFolderPathW;
    // SAFETY: `buf` is a writable buffer of `buf.len()` u16s for the duration
    // of the call; SHGetFolderPathW NUL-terminates on success.
    let mut buf = [0u16; 1024];
    let hr = unsafe {
        SHGetFolderPathW(std::ptr::null_mut(), csidl, std::ptr::null_mut(), 0, buf.as_mut_ptr())
    };
    if hr < 0 {
        return None;
    }
    let len = buf.iter().position(|&c| c == 0).unwrap_or(0);
    if len == 0 {
        return None;
    }
    Some(String::from_utf16_lossy(&buf[..len]))
}

#[cfg(not(windows))]
fn shell_folder(_csidl: i32) -> Option<String> {
    None
}

fn env_or(name: &str, fallback: Option<String>) -> Option<String> {
    match std::env::var(name) {
        Ok(v) if !v.is_empty() => Some(v),
        _ => fallback.filter(|v| !v.is_empty()),
    }
}

fn user_profile_dir() -> Option<String> {
    #[cfg(windows)]
    {
        const CSIDL_PROFILE: i32 = 0x0028;
        env_or("USERPROFILE", shell_folder(CSIDL_PROFILE))
    }
    #[cfg(not(windows))]
    {
        env_or("USERPROFILE", None)
    }
}

fn local_app_data_dir() -> Option<String> {
    #[cfg(windows)]
    {
        const CSIDL_LOCAL_APPDATA: i32 = 0x001C;
        env_or("LOCALAPPDATA", shell_folder(CSIDL_LOCAL_APPDATA))
    }
    #[cfg(not(windows))]
    {
        env_or("LOCALAPPDATA", None)
    }
}

fn roaming_app_data_dir() -> Option<String> {
    #[cfg(windows)]
    {
        const CSIDL_APPDATA: i32 = 0x001A;
        env_or("APPDATA", shell_folder(CSIDL_APPDATA))
    }
    #[cfg(not(windows))]
    {
        env_or("APPDATA", None)
    }
}

fn system_root() -> String {
    if let Some(dir) = system_directory() {
        if let Some(root) = system_root_from_system_dir(&dir) {
            return root;
        }
    }
    std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_string())
}

/// The minimal environment node/DSH need (TASK-I0.1-002 env_clear lesson).
/// `inject_canary` adds the AC-03 sentinel variable to the child environment.
fn minimal_child_env(inject_canary: bool) -> BTreeMap<String, String> {
    let mut env = BTreeMap::new();
    let root = system_root();
    env.insert("SYSTEMROOT".to_string(), root.clone());
    let (drive, _) = split_drive(&root);
    env.insert(
        "SYSTEMDRIVE".to_string(),
        if drive.is_empty() { "C:".to_string() } else { drive },
    );
    env.insert(
        "COMSPEC".to_string(),
        std::env::var("COMSPEC").unwrap_or_else(|_| format!("{root}\\System32\\cmd.exe")),
    );
    env.insert("PATH".to_string(), format!("{root};{root}\\System32"));

    if let Some(profile) = user_profile_dir() {
        env.insert("USERPROFILE".to_string(), profile.clone());
        let (home_drive, home_path) = split_drive(&profile);
        if !home_drive.is_empty() {
            env.insert("HOMEDRIVE".to_string(), home_drive);
            env.insert("HOMEPATH".to_string(), home_path);
        }
    }
    if let Some(local) = local_app_data_dir() {
        env.insert("LOCALAPPDATA".to_string(), local.clone());
    }
    if let Some(roaming) = roaming_app_data_dir() {
        env.insert("APPDATA".to_string(), roaming);
    }
    // TEMP/TMP: prefer <LOCALAPPDATA>\Temp when it exists, otherwise derive
    // from USERPROFILE (never %SystemRoot%, which a non-admin cannot write).
    let temp = local_app_data_dir()
        .map(|local| PathBuf::from(local).join("Temp"))
        .or_else(|| {
            user_profile_dir()
                .map(|p| PathBuf::from(p).join("AppData").join("Local").join("Temp"))
        })
        .filter(|p| p.is_dir())
        .unwrap_or_else(|| PathBuf::from(&root).join("Temp"));
    env.insert("TEMP".to_string(), temp.to_string_lossy().into_owned());
    env.insert("TMP".to_string(), temp.to_string_lossy().into_owned());

    if inject_canary {
        env.insert(CANARY_ENV_NAME.to_string(), CANARY_VALUE.to_string());
    }
    env
}

// ── instance runner ──────────────────────────────────────────────────────────

#[derive(Clone)]
struct InstanceOutcome {
    exit_code: Option<i32>,
    stdout: Vec<u8>,
    stderr: Vec<u8>,
    spawn_error: Option<String>,
    timed_out: bool,
    elapsed_ms: u128,
}

impl InstanceOutcome {
    fn stderr_tail(&self) -> String {
        let text = String::from_utf8_lossy(&self.stderr);
        let trimmed = text.trim_end_matches(['\r', '\n']);
        trimmed
            .rsplit('\n')
            .next()
            .unwrap_or("")
            .trim_end_matches('\r')
            .to_string()
    }
}

/// Spawn one node/DSH process, write `stdin_frame` to stdin (then close it),
/// read stdout/stderr to EOF, and wait for exit — all under a hard deadline.
fn run_instance(
    node: &str,
    bin_js: &str,
    argv: &[&str],
    stdin_frame: &[u8],
    env: &BTreeMap<String, String>,
) -> InstanceOutcome {
    let started = Instant::now();
    let deadline = started + Duration::from_millis(INSTANCE_DEADLINE_MS);

    let mut command = Command::new(node);
    command
        .args([bin_js])
        .args(argv)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .env_clear()
        .envs(env);

    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(err) => {
            return InstanceOutcome {
                exit_code: None,
                stdout: Vec::new(),
                stderr: Vec::new(),
                spawn_error: Some(err.to_string()),
                timed_out: false,
                elapsed_ms: started.elapsed().as_millis(),
            };
        }
    };

    // Write the frame and close stdin so a serving DSH exits cleanly.
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(stdin_frame);
        // Dropping closes the pipe.
    }

    // Reader threads own the pipes; they terminate at EOF, which is
    // guaranteed once the process is dead (kill below when needed).
    let stdout_handle = child.stdout.take().map(pipes_to_end);
    let stderr_handle = child.stderr.take().map(pipes_to_end);

    let mut exit_code = None;
    let mut timed_out = false;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                exit_code = status.code();
                break;
            }
            Ok(None) => {
                if Instant::now() >= deadline {
                    timed_out = true;
                    break;
                }
                thread::sleep(Duration::from_millis(10));
            }
            Err(_) => break,
        }
    }
    if timed_out || exit_code.is_none() {
        let _ = child.kill();
        let _ = child.wait();
    }

    let stdout = stdout_handle.and_then(|h| h.join().ok()).unwrap_or_default();
    let stderr = stderr_handle.and_then(|h| h.join().ok()).unwrap_or_default();
    InstanceOutcome {
        exit_code,
        stdout,
        stderr,
        spawn_error: None,
        timed_out,
        elapsed_ms: started.elapsed().as_millis(),
    }
}

fn pipes_to_end<T: Read + Send + 'static>(mut pipe: T) -> thread::JoinHandle<Vec<u8>> {
    thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = pipe.read_to_end(&mut buf);
        buf
    })
}

/// Parse the first NDJSON response frame (never panics on garbage).
fn parse_response(stdout: &[u8]) -> Option<Value> {
    let first_line = stdout.split(|&b| b == b'\n').next()?;
    serde_json::from_slice(first_line).ok()
}

fn line_count(stdout: &[u8]) -> usize {
    let newlines = stdout.iter().filter(|&&b| b == b'\n').count();
    let trailing = stdout.last().map(|&b| b != b'\n').unwrap_or(false);
    newlines + usize::from(trailing)
}

fn contains(bytes: &[u8], needle: &[u8]) -> bool {
    bytes.windows(needle.len()).any(|w| w == needle)
}

// ── scenarios (two parallel instances each) ──────────────────────────────────

fn handshake_instance(dsh: &DshPaths, inject_canary: bool) -> (InstanceOutcome, Option<Value>) {
    let env = minimal_child_env(inject_canary);
    let outcome =
        run_instance(&dsh.node, &dsh.bin_js, &["--profile", PROFILE], init_frame().as_bytes(), &env);
    let response = parse_response(&outcome.stdout);
    (outcome, response)
}

fn handshake_ok(outcome: &InstanceOutcome, response: &Option<Value>) -> bool {
    outcome.spawn_error.is_none()
        && !outcome.timed_out
        && outcome.exit_code == Some(0)
        && outcome.stderr.is_empty()
        && line_count(&outcome.stdout) == 1
        && match response {
            Some(value) => {
                value.get("id").and_then(Value::as_u64) == Some(1)
                    && value.pointer("/result/protocolVersion").and_then(Value::as_u64)
                        == Some(EXPECTED_PROTOCOL_VERSION)
                    && value.pointer("/result/agentInfo/name").and_then(Value::as_str)
                        == Some(EXPECTED_AGENT_NAME)
            }
            None => false,
        }
}

fn agent_of(response: &Option<Value>) -> String {
    response
        .as_ref()
        .and_then(|v| v.pointer("/result/agentInfo/name"))
        .and_then(Value::as_str)
        .unwrap_or("(none)")
        .to_string()
}

fn attempt_json(index: usize, outcome: &InstanceOutcome, response: &Option<Value>) -> Value {
    json!({
        "index": index,
        "ok": handshake_ok(outcome, response),
        "agent": agent_of(response),
        "protocol_version": response.as_ref()
            .and_then(|v| v.pointer("/result/protocolVersion"))
            .and_then(Value::as_u64),
        "exit_code": outcome.exit_code,
        "timed_out": outcome.timed_out,
        "elapsed_ms": outcome.elapsed_ms,
    })
}

/// Run two closures on two threads and join both. Used by every scenario so
/// the pair of ~3.4 s DSH boots fits inside the 5 s operation timeout.
fn parallel_two<T, F1, F2>(f1: F1, f2: F2) -> (T, T)
where
    T: Send + 'static,
    F1: FnOnce() -> T + Send + 'static,
    F2: FnOnce() -> T + Send + 'static,
{
    let handle = thread::spawn(f1);
    let left = f2();
    let right = handle.join().expect("scenario thread panicked");
    (left, right)
}

fn scenario_repeatable_startup(dsh: &DshPaths) -> Value {
    let d1 = dsh.clone();
    let d2 = dsh.clone();
    let (a, b) = parallel_two(
        move || handshake_instance(&d1, false),
        move || handshake_instance(&d2, false),
    );
    let attempts = vec![
        attempt_json(1, &a.0, &a.1),
        attempt_json(2, &b.0, &b.1),
    ];
    let repeatable = attempts.iter().all(|a| a["ok"] == json!(true));
    json!({
        "scenario": "repeatable-startup",
        "ok": repeatable,
        "repeatable": repeatable,
        "attempts": attempts,
    })
}

fn scenario_stdio_separation(dsh: &DshPaths) -> Value {
    // Instance A: success path. Instance B: failure path (bad profile), run
    // concurrently so both finish inside the 5 s operation window. The two
    // closures return different shapes, so this scenario drives the two
    // threads directly instead of going through `parallel_two`.
    let d1 = dsh.clone();
    let d2 = dsh.clone();
    let good_handle = thread::spawn(move || handshake_instance(&d1, false));
    let env = minimal_child_env(false);
    let bad = run_instance(
        &d2.node,
        &d2.bin_js,
        &["--profile", BAD_PROFILE, "--help"],
        b"",
        &env,
    );
    let (good, good_response) = good_handle.join().expect("success-path thread panicked");
    let success_path = json!({
        "ok": handshake_ok(&good, &good_response),
        "stdout_lines": line_count(&good.stdout),
        "valid_ndjson": good_response.is_some(),
        "agent": agent_of(&good_response),
        "exit_code": good.exit_code,
        "stderr_bytes": good.stderr.len(),
    });
    let failure_path = json!({
        "ok": bad.exit_code == Some(1) && !bad.stderr.is_empty() && bad.stdout.is_empty(),
        "exit_code": bad.exit_code,
        "stdout_bytes": bad.stdout.len(),
        "stderr_bytes": bad.stderr.len(),
        "stderr_last_line": bad.stderr_tail(),
    });
    json!({
        "scenario": "stdio-separation",
        "ok": success_path["ok"] == json!(true) && failure_path["ok"] == json!(true),
        "success_path": success_path,
        "failure_path": failure_path,
    })
}

fn scenario_env_leak_sanitation(dsh: &DshPaths) -> Value {
    let d1 = dsh.clone();
    let d2 = dsh.clone();
    let (a, b) = parallel_two(
        move || handshake_instance(&d1, true),
        move || handshake_instance(&d2, true),
    );
    let needle = CANARY_VALUE.as_bytes();
    let canary_found = [&a.0, &b.0]
        .iter()
        .any(|o| contains(&o.stdout, needle) || contains(&o.stderr, needle));
    let attempts = vec![
        attempt_json(1, &a.0, &a.1),
        attempt_json(2, &b.0, &b.1),
    ];
    json!({
        "scenario": "env-leak-sanitation",
        "ok": !canary_found && attempts.iter().all(|a| a["ok"] == json!(true)),
        "canary_found": canary_found,
        "canary_env_name": CANARY_ENV_NAME,
        "attempts": attempts,
    })
}

// ── verify command ───────────────────────────────────────────────────────────

fn run_verify(scenario: &str, node_flag: Option<String>, bin_flag: Option<String>) -> u8 {
    if !matches!(
        scenario,
        "repeatable-startup" | "stdio-separation" | "env-leak-sanitation"
    ) {
        eprintln!(
            "{}",
            json!({"ok": false, "error_code": "SCENARIO_UNKNOWN",
                   "detail": "use one of: repeatable-startup, stdio-separation, env-leak-sanitation"})
        );
        return 2;
    }
    let dsh = match locate_dsh(node_flag.as_deref(), bin_flag.as_deref()) {
        Ok(dsh) => dsh,
        Err(detail) => {
            println!(
                "{}",
                json!({"scenario": scenario, "ok": false, "available": false,
                       "error_code": "DSH_NOT_FOUND", "detail": detail})
            );
            return 1;
        }
    };
    let result = match scenario {
        "repeatable-startup" => scenario_repeatable_startup(&dsh),
        "stdio-separation" => scenario_stdio_separation(&dsh),
        _ => scenario_env_leak_sanitation(&dsh),
    };
    let mut result = result;
    // Where the executor found node + dsh (evidence, never an env dump).
    result["discovery_source"] = json!(dsh.source);
    println!("{result}");
    u8::from(result["ok"] != json!(true))
}

// ── tests ────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_root_is_derived_from_the_system_directory() {
        assert_eq!(
            system_root_from_system_dir(r"C:\Windows\System32").as_deref(),
            Some(r"C:\Windows")
        );
        assert_eq!(
            system_root_from_system_dir(r"C:\wInDoWs\SYSTEM32").as_deref(),
            Some(r"C:\wInDoWs")
        );
        assert_eq!(system_root_from_system_dir(r"\System32"), None);
        assert_eq!(system_root_from_system_dir(r"C:\Windows"), None);
        assert_eq!(system_root_from_system_dir(""), None);
    }

    #[test]
    fn version_keys_sort_numerically() {
        let mut names = vec!["v22.9.1", "22.23.4-6", "10.0.0"];
        names.sort_by_key(|n| version_key(n));
        assert_eq!(names, vec!["10.0.0", "v22.9.1", "22.23.4-6"]);
    }

    #[test]
    fn version_key_never_empty() {
        assert_eq!(version_key(""), vec![0]);
        assert_eq!(version_key("abc"), vec![0]);
        assert_eq!(version_key("22.23.4-6"), vec![22, 23, 4, 6]);
    }

    #[test]
    fn split_drive_extracts_drive_and_rest() {
        assert_eq!(split_drive(r"C:\Users\x"), (r"C:".to_string(), r"\Users\x".to_string()));
        assert_eq!(split_drive(r"\Users\x"), (String::new(), r"\Users\x".to_string()));
        assert_eq!(split_drive(""), (String::new(), String::new()));
    }

    #[test]
    fn init_frame_is_single_valid_ndjson_line() {
        let frame = init_frame().as_bytes();
        assert!(frame.ends_with(b"\n"));
        assert_eq!(frame.iter().filter(|&&b| b == b'\n').count(), 1);
        let parsed: Value = serde_json::from_slice(&frame[..frame.len() - 1])
            .expect("frame must be valid JSON");
        assert_eq!(parsed["method"], "initialize");
        assert_eq!(parsed["params"]["protocolVersion"], 1);
    }

    #[test]
    fn parse_response_extracts_agent_identity() {
        let stdout = br#"{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":1,"agentInfo":{"name":"deepseek-harness-acp","version":"0.0.1"},"authMethods":[]}}"#;
        let response = parse_response(stdout).expect("must parse");
        assert_eq!(
            response.pointer("/result/agentInfo/name").unwrap(),
            "deepseek-harness-acp"
        );
        assert_eq!(response.pointer("/result/protocolVersion").unwrap(), 1);
        assert!(parse_response(b"not json").is_none());
    }

    fn plain_outcome() -> InstanceOutcome {
        InstanceOutcome {
            exit_code: Some(0),
            stdout: br#"{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":1,"agentInfo":{"name":"deepseek-harness-acp","version":"0.0.1"},"authMethods":[]}}"#
                .to_vec(),
            stderr: Vec::new(),
            spawn_error: None,
            timed_out: false,
            elapsed_ms: 1,
        }
    }

    #[test]
    fn handshake_ok_accepts_a_well_formed_response() {
        let outcome = plain_outcome();
        let response = parse_response(&outcome.stdout);
        assert!(handshake_ok(&outcome, &response));
    }

    #[test]
    fn handshake_ok_rejects_bad_shapes() {
        let good_response = Some(parse_response(&plain_outcome().stdout).unwrap());
        // Garbage stdout.
        let garbage = InstanceOutcome { stdout: b"garbage\n".to_vec(), ..plain_outcome() };
        assert!(!handshake_ok(&garbage, &None));
        // Non-zero exit.
        let bad_exit = InstanceOutcome { exit_code: Some(1), ..plain_outcome() };
        assert!(!handshake_ok(&bad_exit, &good_response));
        // Wrong agent name.
        let wrong_agent = Some(json!({"id": 1, "result": {
            "protocolVersion": 1,
            "agentInfo": {"name": "someone-else"}}}));
        assert!(!handshake_ok(&plain_outcome(), &wrong_agent));
        // Two stdout lines are not a single response.
        let two_lines = InstanceOutcome { stdout: b"{}\n{}\n".to_vec(), ..plain_outcome() };
        assert!(!handshake_ok(&two_lines, &good_response));
        // Stderr must stay empty on the success path.
        let noisy = InstanceOutcome { stderr: b"err".to_vec(), ..plain_outcome() };
        assert!(!handshake_ok(&noisy, &good_response));
        // Wrong protocol version.
        let wrong_version = Some(json!({"id": 1, "result": {
            "protocolVersion": 2,
            "agentInfo": {"name": EXPECTED_AGENT_NAME}}}));
        assert!(!handshake_ok(&plain_outcome(), &wrong_version));
    }

    #[test]
    fn line_count_counts_newlines_and_trailing_chunk() {
        assert_eq!(line_count(b""), 0);
        assert_eq!(line_count(b"x\n"), 1);
        assert_eq!(line_count(b"x\ny"), 2);
        assert_eq!(line_count(b"x\ny\n"), 2);
    }

    #[test]
    fn canary_is_injected_on_request_and_absent_by_default() {
        let plain = minimal_child_env(false);
        assert!(!plain.contains_key(CANARY_ENV_NAME));
        let injected = minimal_child_env(true);
        assert_eq!(
            injected.get(CANARY_ENV_NAME).map(String::as_str),
            Some(CANARY_VALUE)
        );
    }

    #[cfg(windows)]
    #[test]
    fn minimal_child_env_has_the_required_vars() {
        ensure_minimal_win32_environment();
        let env = minimal_child_env(false);
        for key in ["SYSTEMROOT", "SYSTEMDRIVE", "COMSPEC", "PATH", "TEMP", "TMP"] {
            assert!(env.get(key).map(|v| !v.is_empty()).unwrap_or(false), "missing {key}");
        }
        if let Some(profile) = env.get("USERPROFILE") {
            let (drive, rest) = split_drive(profile);
            assert!(!drive.is_empty());
            assert!(rest.starts_with('\\'));
            assert_eq!(env.get("HOMEDRIVE").map(String::as_str), Some(drive.as_str()));
        }
        // The child PATH stays minimal: system root + system32 only.
        let path = env.get("PATH").unwrap();
        assert!(path.to_ascii_lowercase().ends_with("\\system32"));
        assert!(!path.contains("node_modules"));
    }

    #[test]
    fn locate_dsh_reports_failure_without_spoofing() {
        let err = locate_dsh(
            Some(r"Z:\no\node.exe"),
            Some(r"Z:\no\bin.js"),
        )
        .unwrap_err();
        assert!(err.starts_with("DSH_NOT_FOUND"));
    }

    #[test]
    fn contains_finds_needle_and_survives_short_haystacks() {
        assert!(contains(b"secret here", b"secret"));
        assert!(!contains(b"clean", b"secret"));
        assert!(!contains(b"", b"secret"));
    }

    #[test]
    fn stderr_tail_extracts_the_last_line() {
        let outcome = InstanceOutcome {
            stderr: b"error: first\r\nNode.js v22.23.4\n".to_vec(),
            ..plain_outcome()
        };
        assert_eq!(outcome.stderr_tail(), "Node.js v22.23.4");
    }
}
