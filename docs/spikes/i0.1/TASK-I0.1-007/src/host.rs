//! DSH ACP Host probe (AC-03). Reuses the measured facts of the merged
//! TASK-I0.1-003 spike: node/@deepseek-ai/dsh location order, the frozen ACP
//! initialize frame, and the ~3.4 s single-instance startup (hence two
//! parallel instances per scenario; internal deadline 4.8 s under the Harness
//! 5 s operation timeout).
//!
//! Honesty boundary: without an authenticated session nothing that requires a
//! real prompt/session may be claimed — those capabilities stay `unknown` in
//! the matrix (`evidence_source=not_measured_no_authenticated_session`).

use crate::util::line_count;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

pub const PROFILE: &str = "acp";
pub const EXPECTED_AGENT_NAME: &str = "deepseek-harness-acp";
pub const EXPECTED_PROTOCOL_VERSION: u64 = 1;

/// Per-instance deadline (Harness kills the operation at 5 s).
pub const HANDSHAKE_DEADLINE_MS: u64 = 4_800;

/// The frozen ACP initialize request (one NDJSON frame).
pub const INIT_FRAME: &str = "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\
\"params\":{\"protocolVersion\":1,\"clientCapabilities\":{}}}\n";

#[derive(Debug, Clone)]
pub struct DshPaths {
    pub node: String,
    pub bin_js: String,
    pub source: &'static str,
}

/// Numeric sort key for version-ish directory names ("22.23.4-6" -> [22,23,4,6]).
pub fn version_key(name: &str) -> Vec<u32> {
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

/// Locate node.exe + `@deepseek-ai/dsh/lib/bin.js`:
/// ① WorkBuddy embedded node (highest version dir) ② system nodejs + npm
/// global. `--node`/`--dsh-bin` override both. Failure is explicit.
pub fn locate_dsh(node_flag: Option<&str>, bin_flag: Option<&str>) -> Result<DshPaths, String> {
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
    let Some(profile) = crate::util::user_profile_dir() else {
        return Err("DSH_NOT_FOUND: USERPROFILE unavailable".to_string());
    };
    // Candidate 1: WorkBuddy embedded node.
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
    Err("DSH_NOT_FOUND: no candidate node.exe + @deepseek-ai/dsh/lib/bin.js found".to_string())
}

// ── handshake runner ─────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct HandshakeOutcome {
    pub exit_code: Option<i32>,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
    pub spawn_error: Option<String>,
    pub timed_out: bool,
    pub elapsed_ms: u128,
}

/// Spawn one node/DSH process with `cwd` set (process-level cwd acceptance is
/// the measurement: handshake success under the chosen cwd), write the frozen
/// initialize frame, read stdio to EOF — under a hard deadline.
pub fn run_handshake(
    dsh: &DshPaths,
    cwd: &Path,
    env: &BTreeMap<String, String>,
) -> HandshakeOutcome {
    let started = Instant::now();
    let deadline = started + Duration::from_millis(HANDSHAKE_DEADLINE_MS);

    let mut command = Command::new(&dsh.node);
    command
        .args([&dsh.bin_js, "--profile", PROFILE])
        .current_dir(cwd)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .env_clear()
        .envs(env);

    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(err) => {
            return HandshakeOutcome {
                exit_code: None,
                stdout: Vec::new(),
                stderr: Vec::new(),
                spawn_error: Some(err.to_string()),
                timed_out: false,
                elapsed_ms: started.elapsed().as_millis(),
            };
        }
    };

    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(INIT_FRAME.as_bytes());
    }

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
    HandshakeOutcome {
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
pub fn parse_response(stdout: &[u8]) -> Option<Value> {
    let first_line = stdout.split(|&b| b == b'\n').next()?;
    serde_json::from_slice(first_line).ok()
}

/// A handshake "succeeded" when: process ran, exited 0, stderr empty, stdout
/// was exactly one valid NDJSON response with the expected identity.
pub fn handshake_ok(outcome: &HandshakeOutcome, response: &Option<Value>) -> bool {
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

/// Run two handshake closures in parallel (both DSH boots overlap so the pair
/// fits the 5 s operation window).
pub fn parallel_two_handshakes<T, F1, F2>(f1: F1, f2: F2) -> (T, T)
where
    T: Send,
    F1: FnOnce() -> T + Send,
    F2: FnOnce() -> T + Send,
{
    // Scoped threads so borrowed envs/cwds are allowed. Result order (f1, f2).
    std::thread::scope(|s| {
        let handle = s.spawn(f1);
        let second = f2();
        let first = handle.join().expect("handshake thread panicked");
        (first, second)
    })
}

/// Agent identity summary for NDJSON output.
pub fn agent_summary(response: &Option<Value>) -> Value {
    json!({
        "protocol_version": response.as_ref()
            .and_then(|v| v.pointer("/result/protocolVersion"))
            .and_then(Value::as_u64),
        "agent_name": response.as_ref()
            .and_then(|v| v.pointer("/result/agentInfo/name"))
            .and_then(Value::as_str),
        "agent_version": response.as_ref()
            .and_then(|v| v.pointer("/result/agentInfo/version"))
            .and_then(Value::as_str),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn init_frame_is_single_valid_ndjson_line() {
        let frame = INIT_FRAME.as_bytes();
        assert!(frame.ends_with(b"\n"));
        assert_eq!(frame.iter().filter(|&&b| b == b'\n').count(), 1);
        let parsed: Value =
            serde_json::from_slice(&frame[..frame.len() - 1]).expect("frame must be valid JSON");
        assert_eq!(parsed["method"], "initialize");
        assert_eq!(parsed["params"]["protocolVersion"], 1);
    }

    #[test]
    fn parse_response_extracts_agent_identity() {
        let stdout = br#"{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":1,"agentInfo":{"name":"deepseek-harness-acp","version":"0.0.1"},"agentCapabilities":{"sessionCapabilities":{"close":true,"list":true,"resume":true}}}}"#;
        let response = parse_response(stdout).expect("must parse");
        assert_eq!(
            response.pointer("/result/agentInfo/name").unwrap(),
            "deepseek-harness-acp"
        );
        assert_eq!(response.pointer("/result/protocolVersion").unwrap(), 1);
        assert!(parse_response(b"not json").is_none());
    }

    fn plain_outcome() -> HandshakeOutcome {
        HandshakeOutcome {
            exit_code: Some(0),
            stdout: br#"{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":1,"agentInfo":{"name":"deepseek-harness-acp","version":"0.0.1"}}}"#
                .to_vec(),
            stderr: Vec::new(),
            spawn_error: None,
            timed_out: false,
            elapsed_ms: 1,
        }
    }

    #[test]
    fn handshake_ok_accepts_well_formed_and_rejects_bad_shapes() {
        let outcome = plain_outcome();
        let response = parse_response(&outcome.stdout);
        assert!(handshake_ok(&outcome, &response));
        // Wrong agent name.
        let wrong = Some(json!({"id": 1, "result": {"protocolVersion": 1,
            "agentInfo": {"name": "someone-else"}}}));
        assert!(!handshake_ok(&outcome, &wrong));
        // Wrong protocol version.
        let wrong_version = Some(json!({"id": 1, "result": {"protocolVersion": 2,
            "agentInfo": {"name": EXPECTED_AGENT_NAME}}}));
        assert!(!handshake_ok(&outcome, &wrong_version));
        // Non-zero exit.
        let bad_exit = HandshakeOutcome { exit_code: Some(1), ..plain_outcome() };
        assert!(!handshake_ok(&bad_exit, &response));
        // Timed out.
        let timed = HandshakeOutcome { timed_out: true, ..plain_outcome() };
        assert!(!handshake_ok(&timed, &response));
        // Noisy stderr.
        let noisy = HandshakeOutcome { stderr: b"err".to_vec(), ..plain_outcome() };
        assert!(!handshake_ok(&noisy, &response));
        // Two stdout lines are not a single response.
        let two = HandshakeOutcome { stdout: b"{}\n{}\n".to_vec(), ..plain_outcome() };
        assert!(!handshake_ok(&two, &response));
    }

    /// Requires a real DSH install. When DSH is absent this test is an
    /// explicit SKIP (machine A has no DSH per D-6) — never a fake PASS.
    #[test]
    fn locate_dsh_finds_a_real_install_when_present() {
        match locate_dsh(None, None) {
            Ok(paths) => {
                assert!(Path::new(&paths.node).is_file());
                assert!(Path::new(&paths.bin_js).is_file());
                assert!(matches!(
                    paths.source,
                    "workbuddy-embedded" | "system-npm" | "explicit-flags"
                ));
            }
            Err(err) => {
                eprintln!("SKIP host test: DSH unavailable on this machine ({err})");
            }
        }
    }
}

#[cfg(test)]
mod smoke {
    use super::*;
    use crate::util::minimal_child_env;

    /// Real DSH smoke test: one spawn -> initialize -> exit cycle with cwd
    /// set. Explicit SKIP when DSH is unavailable (machine A, D-6).
    #[test]
    fn real_handshake_with_cwd_smoke() {
        let dsh = match locate_dsh(None, None) {
            Ok(dsh) => dsh,
            Err(err) => {
                eprintln!("SKIP real DSH smoke test: DSH unavailable ({err})");
                return;
            }
        };
        let cwd = crate::util::create_temp_workspace("host-smoke").expect("cwd");
        let env = minimal_child_env();
        let outcome = run_handshake(&dsh, &cwd, &env);
        eprintln!(
            "smoke: exit={:?} timed_out={} spawn_error={:?} stdout_bytes={} stderr_bytes={} elapsed={}ms",
            outcome.exit_code, outcome.timed_out, outcome.spawn_error,
            outcome.stdout.len(), outcome.stderr.len(), outcome.elapsed_ms
        );
        eprintln!("stdout: {}", String::from_utf8_lossy(&outcome.stdout));
        if !outcome.stderr.is_empty() {
            eprintln!("stderr: {}", String::from_utf8_lossy(&outcome.stderr));
        }
        let response = parse_response(&outcome.stdout);
        assert!(handshake_ok(&outcome, &response), "real handshake must succeed");
        assert!(response.as_ref().unwrap().pointer("/result/agentCapabilities").is_some());
        crate::util::remove_temp_workspace(&cwd);
    }
}
