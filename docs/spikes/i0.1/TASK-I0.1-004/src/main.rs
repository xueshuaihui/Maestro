//! Tiny CLI used by the I0.1 Harness adapter (DOC-044 §9) and by ad-hoc probes.
//!
//! `--print-build-info` is deterministic and reads only committed fixtures.
//! `--probe <version>` performs a live initialize handshake against the host
//! CLI and prints the raw NDJSON response; it never sends a prompt.

use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

use acp_probe::{capability_snapshot, negotiation_from_fixture, print_build_info};

const V1_FIXTURE: &[u8] = include_bytes!("../fixtures/initialize-v1-request-response.json");
const V2_FIXTURE: &[u8] = include_bytes!("../fixtures/initialize-v2-request-response.json");

fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("--print-build-info") => {
            println!("{}", print_build_info(V1_FIXTURE, V2_FIXTURE));
            Ok(())
        }
        Some("--snapshot") => {
            let raw = String::from_utf8_lossy(V1_FIXTURE);
            let negotiation = negotiation_from_fixture(&raw)?;
            println!("{}", serde_json::to_string_pretty(&capability_snapshot(&negotiation))
                .map_err(|err| format!("SNAPSHOT_SERIALIZE_FAILED: {err}"))?);
            Ok(())
        }
        Some("--probe") => {
            let version: u64 = args
                .next()
                .ok_or_else(|| "PROBE_MISSING_VERSION (expected 1 or 2)".to_owned())?
                .parse()
                .map_err(|_| "PROBE_VERSION_INVALID".to_owned())?;
            if version != 1 && version != 2 {
                return Err("PROBE_VERSION_UNSUPPORTED".to_owned());
            }
            let host = std::env::var("ACP_PROBE_HOST")
                .unwrap_or_else(|_| "/Users/xuesh/.local/bin/codebuddy".to_owned());
            let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".to_owned());
            let path = std::env::var("PATH").unwrap_or_default();
            let tmpdir = std::env::var("TMPDIR").unwrap_or_else(|_| "/tmp".to_owned());
            let mut child = Command::new(host)
                .arg("--acp")
                .env_clear()
                .env("HOME", home)
                .env("PATH", path)
                .env("TMPDIR", tmpdir)
                .env("TERM", "dumb")
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|err| format!("PROBE_HOST_SPAWN_FAILED: {err}"))?;
            let request = serde_json::json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "initialize",
                "params": {
                    "protocolVersion": version,
                    "clientCapabilities": {"fs": {"readTextFile": true, "writeTextFile": true}, "terminal": true},
                    "clientInfo": {"name": "maestro-spike-i0.1-004", "version": acp_probe::CRATE_VERSION},
                },
            });
            let mut stdin = child.stdin.take().ok_or_else(|| "PROBE_HOST_NO_STDIN".to_owned())?;
            writeln!(stdin, "{request}")
                .map_err(|err| format!("PROBE_HOST_WRITE_FAILED: {err}"))?;
            // Keep stdin open: the host treats EOF as a disconnect and may drop
            // the queued initialize response before it is written.
            let stdout = child.stdout.take().ok_or_else(|| "PROBE_HOST_NO_STDOUT".to_owned())?;
            let (sender, receiver) = mpsc::channel();
            std::thread::spawn(move || {
                let mut line = String::new();
                let result = BufReader::new(stdout).read_line(&mut line);
                let _ = sender.send((line, result));
            });
            let (line, read_result) = receiver
                .recv_timeout(Duration::from_secs(8))
                .map_err(|_| "PROBE_HOST_INITIALIZE_TIMEOUT".to_owned())?;
            read_result.map_err(|err| format!("PROBE_HOST_READ_FAILED: {err}"))?;
            drop(stdin);
            let _ = child.kill();
            if line.trim().is_empty() {
                return Err("PROBE_HOST_NO_INITIALIZE_RESPONSE".to_owned());
            }
            println!("{}", line.trim());
            Ok(())
        }
        Some(other) => Err(format!("UNKNOWN_COMMAND: {other}")),
        None => Err("MISSING_COMMAND: use --print-build-info, --snapshot or --probe <1|2>".to_owned()),
    }
}
