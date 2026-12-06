//! `ipc-spike` command line.
//!
//! ```text
//! ipc-spike --print-build-info
//! ipc-spike daemon  --transport <pipe|tcp|unix> --token-ttl-secs <n> [--session <id>] [--parent-pid <n>]
//! ipc-spike verify  --scenario <auth-reject|command-rpc-event-stream|transport-decision> [--write-fixtures]
//! ipc-spike client  --session <id> --op <auth|ping|describe|subscribe|unauthorized> [--token <t>]
//! ```
//!
//! `verify` writes nothing to the repo by default: it prints exactly one JSON
//! line on stdout and leaves `fixtures/` untouched, so a Harness/Verifier run
//! never dirties the working tree. Pass `--write-fixtures` to explicitly
//! refresh the fixture snapshots.

use std::process::ExitCode;

use serde_json::json;

use ipc_spike::build_info;
use ipc_spike::client::{self, Client};
use ipc_spike::server::{self, DaemonConfig};
use ipc_spike::transport::Transport;
use ipc_spike::util::{format_utc, hex, now_unix, random_bytes};
use ipc_spike::verify;

const USAGE: &str = "\
ipc-spike --print-build-info
ipc-spike daemon  --transport <pipe|tcp|unix> --token-ttl-secs <n> [--session <id>] [--parent-pid <n>]
ipc-spike verify  --scenario <auth-reject|command-rpc-event-stream|transport-decision> [--write-fixtures]
ipc-spike client  --session <id> --op <auth|ping|describe|subscribe|unauthorized> [--resume-from <seq>] [--hold-ms <n>] [--token <token>]";

fn main() -> ExitCode {
    // First thing, before any Winsock/COM call: when the launcher stripped the
    // environment (TASK-I0.1-009 Harness runs adapters with `env_clear()`),
    // restore SystemRoot/windir from GetSystemDirectoryW so WSAStartup and
    // friends behave the way they do in any normal Win32 process.
    ipc_spike::util::ensure_minimal_win32_environment();

    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(command) = args.first().map(String::as_str) else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };

    match command {
        "--print-build-info" => {
            build_info::print();
            ExitCode::SUCCESS
        }
        "--help" | "-h" | "help" => {
            println!("{USAGE}");
            ExitCode::SUCCESS
        }
        "daemon" => ExitCode::from(run_daemon(&args[1..]) as u8),
        "verify" => {
            let scenario = flag(&args[1..], "--scenario").unwrap_or_default();
            // Read-only by default; fixtures are only rewritten on the explicit
            // opt-in so a verifier run cannot modify tracked files.
            let write_fixtures = has_flag(&args[1..], "--write-fixtures");
            ExitCode::from(verify::run(&scenario, write_fixtures) as u8)
        }
        "client" => ExitCode::from(run_client(&args[1..]) as u8),
        other => {
            eprintln!("unknown command {other}\n{USAGE}");
            ExitCode::from(2)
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

fn has_flag(args: &[String], name: &str) -> bool {
    args.iter().any(|arg| {
        arg == name || arg.strip_prefix(&format!("{name}=")).map(|v| v == "true").unwrap_or(false)
    })
}

fn run_daemon(args: &[String]) -> i32 {
    let transport_name = flag(args, "--transport").unwrap_or_else(|| "pipe".to_string());
    let Some(transport) = Transport::parse(&transport_name) else {
        eprintln!(
            "{}",
            json!({
                "ok": false,
                "error_code": "TRANSPORT_UNSUPPORTED",
                "detail": format!("unknown transport {transport_name}"),
            })
        );
        return 2;
    };
    let ttl_secs = flag(args, "--token-ttl-secs")
        .and_then(|v| v.parse::<i64>().ok())
        .unwrap_or(30);
    let session = flag(args, "--session").unwrap_or_else(|| {
        format!(
            "{}-{}",
            std::process::id(),
            hex(&random_bytes(4))
        )
    });
    let parent_pid = flag(args, "--parent-pid").and_then(|v| v.parse::<u32>().ok());
    let mut config = DaemonConfig::new(transport, &session, ttl_secs);
    config.parent_pid = parent_pid;
    server::run_daemon(config)
}

fn run_client(args: &[String]) -> i32 {
    let session = flag(args, "--session").unwrap_or_default();
    let op = flag(args, "--op").unwrap_or_else(|| "ping".to_string());
    if session.is_empty() {
        eprintln!("{}", json!({"ok": false, "detail": "--session is required"}));
        return 2;
    }
    let Some(handshake) = client::read_handshake(&session) else {
        eprintln!(
            "{}",
            json!({
                "ok": false,
                "error_code": "DAEMON_START_FAILED",
                "detail": format!("no handshake for session {session}; is the daemon running?"),
            })
        );
        return 2;
    };
    let Some(transport) = handshake["transport"]
        .as_str()
        .and_then(Transport::parse)
    else {
        eprintln!("{}", json!({"ok": false, "detail": "handshake has no transport"}));
        return 2;
    };
    let endpoint = handshake["endpoint"].as_str().unwrap_or("").to_string();
    let key_hex = handshake["key_hex"].as_str().unwrap_or("");
    let Some(key) = ipc_spike::util::unhex(key_hex) else {
        eprintln!("{}", json!({"ok": false, "detail": "handshake key_hex is not hex"}));
        return 2;
    };

    let mut c = match Client::connect(transport, &endpoint) {
        Ok(c) => c,
        Err(err) => {
            eprintln!("{}", json!({"ok": false, "error_code": err.code, "detail": err.detail}));
            return 1;
        }
    };

    let result = match op.as_str() {
        "unauthorized" => {
            // Deliberately no handshake: this is the "peer without a token" probe.
            let _ = c.send_raw(&json!({
                "op": "command",
                "correlation_id": "client-unauthorized",
                "method": "ping",
            }));
            let answer = c.read_one().ok().flatten();
            json!({
                "op": "unauthorized",
                "client_pid": std::process::id(),
                "answer": answer,
            })
        }
        other => {
            let token_text = flag(args, "--token")
                .unwrap_or_else(|| Client::token_from_key(&key, 30));
            let auth = c.auth(&token_text);
            match auth {
                Ok(auth) if auth["type"] == "auth_ok" => {
                    let mut out = json!({
                        "op": other,
                        "client_pid": std::process::id(),
                        "daemon_reported_peer_pid": auth["peer_pid"],
                        "auth": auth,
                    });
                    match other {
                        "auth" => {}
                        "ping" => out["response"] = c.request("ping", "client-ping").unwrap_or(json!(null)),
                        "describe" => {
                            out["response"] =
                                c.request("describe", "client-describe").unwrap_or(json!(null))
                        }
                        "subscribe" => {
                            let resume_from = flag(args, "--resume-from")
                                .and_then(|v| v.parse::<u64>().ok())
                                .unwrap_or(0);
                            out["subscribe"] = c
                                .subscribe("client-sub", resume_from)
                                .unwrap_or(json!(null));
                            let target = out["subscribe"]["upto_seq"].as_u64().unwrap_or(0);
                            let _ = c.wait_for_seq(target);
                            out["events"] = json!(c.events_seqs());
                            // --hold-ms keeps reading so a live publisher has a
                            // subscriber that is definitely consuming frames.
                            let hold = flag(args, "--hold-ms")
                                .and_then(|v| v.parse::<u64>().ok())
                                .unwrap_or(0);
                            if hold > 0 {
                                let deadline =
                                    std::time::Instant::now() + std::time::Duration::from_millis(hold);
                                while std::time::Instant::now() < deadline {
                                    if c.read_one_more().is_none() {
                                        break;
                                    }
                                }
                                out["events"] = json!(c.events_seqs());
                            }
                        }
                        unexpected => {
                            eprintln!(
                                "{}",
                                json!({"ok": false, "detail": format!("unknown op {unexpected}")})
                            );
                            return 2;
                        }
                    }
                    out
                }
                Ok(auth) => json!({"op": other, "rejected": true, "answer": auth}),
                Err(err) => json!({"ok": false, "error_code": err.code, "detail": err.detail}),
            }
        }
    };
    println!(
        "{}",
        json!({
            "at_utc": format_utc(now_unix()),
            "session": session,
            "transport": transport.as_str(),
            "result": result,
        })
    );
    0
}
