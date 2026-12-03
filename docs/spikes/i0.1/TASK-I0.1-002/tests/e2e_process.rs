//! Cross-process acceptance: a *separate OS process* (not a second connection in the same
//! process) must be refused when it does not hold the daemon token.
//!
//! This is the closest constructible proxy for "非授权本机进程连接被拒" on a host where a
//! second local UID is unavailable: the peer is genuinely another process with its own PID,
//! but it shares the test user's UID. The cross-UID case is recorded as BLOCKED.

mod common;

use std::process::{Child, Command, Stdio};
use std::time::Duration;

use common::wait_for_path;

const EXIT_AUTH_REJECTED: i32 = 3;
const EXIT_OK: i32 = 0;

struct ServerGuard {
    child: Child,
}

impl Drop for ServerGuard {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn start_server(runtime: &std::path::Path, extra: &[&str]) -> ServerGuard {
    let bin = env!("CARGO_BIN_EXE_ipc-spike");
    let mut command = Command::new(bin);
    command
        .arg("serve")
        .arg("--runtime")
        .arg(runtime)
        .arg("--transport")
        .arg("uds")
        .arg("--duration")
        .arg("30")
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    for arg in extra {
        command.arg(arg);
    }
    let child = command.spawn().expect("spawn daemon process");
    assert!(
        wait_for_path(&runtime.join("handshake.json"), Duration::from_secs(10)),
        "daemon process did not publish a handshake file"
    );
    ServerGuard { child }
}

fn probe(runtime: &std::path::Path, token_mode: &str) -> (i32, String, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_ipc-spike"))
        .arg("probe")
        .arg("--runtime")
        .arg(runtime)
        .arg("--token-mode")
        .arg(token_mode)
        .output()
        .expect("run probe");
    (
        output.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&output.stdout).to_string(),
        String::from_utf8_lossy(&output.stderr).to_string(),
    )
}

#[test]
fn separate_process_without_valid_token_is_refused() {
    let runtime = common::temp_runtime("e2e-auth");
    let _server = start_server(&runtime, &[]);

    let (code, stdout, stderr) = probe(&runtime, "none");
    assert_eq!(code, EXIT_AUTH_REJECTED, "missing token exit code: {stderr}");
    assert!(
        stdout.contains("UNAUTHENTICATED"),
        "expected UNAUTHENTICATED, got: {stdout}"
    );

    let (code, stdout, stderr) = probe(&runtime, "wrong");
    assert_eq!(code, EXIT_AUTH_REJECTED, "wrong token exit code: {stderr}");
    assert!(
        stdout.contains("UNAUTHENTICATED"),
        "expected UNAUTHENTICATED, got: {stdout}"
    );

    let (code, stdout, stderr) = probe(&runtime, "ok");
    assert_eq!(code, EXIT_OK, "valid token exit code: {stderr}");
    assert!(
        stdout.contains("\"contract_version\":\"1.4.0\""),
        "expected a contract-conformant version payload, got: {stdout}"
    );

    let _ = std::fs::remove_dir_all(&runtime);
}

#[test]
fn separate_process_with_expired_token_is_refused() {
    let runtime = common::temp_runtime("e2e-expired");
    let _server = start_server(&runtime, &["--token-ttl", "0"]);

    let (code, stdout, stderr) = probe(&runtime, "ok");
    assert_eq!(code, EXIT_AUTH_REJECTED, "expired token exit code: {stderr}");
    assert!(
        stdout.contains("TOKEN_EXPIRED"),
        "expected TOKEN_EXPIRED, got: {stdout}"
    );

    let _ = std::fs::remove_dir_all(&runtime);
}

#[test]
fn named_pipe_transport_reports_unsupported_on_this_os() {
    let runtime = common::temp_runtime("e2e-pipe");
    let output = Command::new(env!("CARGO_BIN_EXE_ipc-spike"))
        .arg("serve")
        .arg("--runtime")
        .arg(&runtime)
        .arg("--transport")
        .arg("named-pipe")
        .arg("--duration")
        .arg("1")
        .output()
        .expect("run serve");
    assert_ne!(output.status.code(), Some(EXIT_OK));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("named pipe") || stderr.contains("Named Pipe"),
        "expected an explicit unsupported message, got: {stderr}"
    );
    let _ = std::fs::remove_dir_all(&runtime);
}
