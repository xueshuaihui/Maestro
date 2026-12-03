//! CLI entry point for the Spike. Every subcommand is a real process talking over a real
//! socket; nothing here simulates transport behaviour.

use std::collections::HashMap;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use serde_json::json;

use maestro_ipc_spike::bench;
use maestro_ipc_spike::client::Client;
use maestro_ipc_spike::endpoint::EndpointPolicy;
use maestro_ipc_spike::rpc::{CONTRACT_VERSION, PRODUCT_VERSION};
use maestro_ipc_spike::server::{Daemon, HandshakeFile, ServerConfig};
use maestro_ipc_spike::transport::TransportKind;

const EXIT_OK: u8 = 0;
const EXIT_USAGE: u8 = 2;
const EXIT_AUTH_REJECTED: u8 = 3;
const EXIT_CONNECT_FAILED: u8 = 4;
const EXIT_PROTOCOL: u8 = 5;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(command) = args.first().cloned() else {
        print_usage();
        return ExitCode::from(EXIT_USAGE);
    };
    let flags: HashMap<String, String> = parse_flags(&args[1..]);

    let code = match command.as_str() {
        "serve" => run_serve(&flags),
        "probe" => run_probe(&flags),
        "bench" => run_bench(&flags),
        "path-check" => run_path_check(&flags),
        "version" => {
            println!(
                "{}",
                json!({"product_version": PRODUCT_VERSION, "contract_version": CONTRACT_VERSION})
            );
            EXIT_OK
        }
        other => {
            eprintln!("unknown command '{other}'");
            print_usage();
            EXIT_USAGE
        }
    };
    ExitCode::from(code)
}

fn print_usage() {
    eprintln!(
        "usage:\n  ipc-spike serve  --runtime DIR [--transport uds|loopback] [--socket-name NAME] \
         [--token-ttl SECS]\n  ipc-spike probe  --runtime DIR [--token-mode ok|wrong|none] \
         [--method METHOD]\n  ipc-spike bench  --runtime DIR [--iterations N] [--transport both|uds|loopback]\n  \
         ipc-spike path-check --runtime DIR\n  ipc-spike version"
    );
}

fn parse_flags(args: &[String]) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let mut index = 0;
    while index < args.len() {
        let current = &args[index];
        if let Some(name) = current.strip_prefix("--") {
            let value = args.get(index + 1).cloned().unwrap_or_default();
            map.insert(name.to_string(), value);
            index += 2;
        } else {
            index += 1;
        }
    }
    map
}

fn required(flags: &HashMap<String, String>, key: &str) -> Result<String, u8> {
    match flags.get(key) {
        Some(value) if !value.is_empty() => Ok(value.clone()),
        _ => {
            eprintln!("missing required flag --{key}");
            Err(EXIT_USAGE)
        }
    }
}

fn run_serve(flags: &HashMap<String, String>) -> u8 {
    let runtime = match required(flags, "runtime") {
        Ok(value) => PathBuf::from(value),
        Err(code) => return code,
    };
    let transport_name = flags
        .get("transport")
        .cloned()
        .unwrap_or_else(|| "uds".to_string());
    let transport = match TransportKind::parse(&transport_name) {
        Ok(value) => value,
        Err(message) => {
            eprintln!("{message}");
            return EXIT_USAGE;
        }
    };
    let mut config = ServerConfig::new(transport, runtime);
    if let Some(name) = flags.get("socket-name") {
        config.socket_name = name.clone();
    }
    if let Some(ttl) = flags.get("token-ttl").and_then(|v| v.parse::<u64>().ok()) {
        config.token_ttl = Duration::from_secs(ttl);
    }

    let daemon = match Daemon::start(&config) {
        Ok(daemon) => daemon,
        Err(error) => {
            eprintln!("failed to start daemon: {error}");
            return EXIT_CONNECT_FAILED;
        }
    };

    println!(
        "{}",
        json!({
            "ready": true,
            "transport": daemon.handshake.transport,
            "endpoint": daemon.handshake.endpoint,
            "handshake_path": daemon.handshake_path.display().to_string(),
            "contract_version": daemon.handshake.contract_version,
        })
    );

    // Default lifetime is bounded so a leaked test daemon cannot outlive the run.
    let lifetime = flags
        .get("duration")
        .and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(30);
    let deadline = std::time::Instant::now() + Duration::from_secs(lifetime);
    let mut daemon = daemon;
    while std::time::Instant::now() < deadline && !daemon.is_shutdown() {
        std::thread::sleep(Duration::from_millis(25));
    }
    daemon.stop();
    EXIT_OK
}

fn run_probe(flags: &HashMap<String, String>) -> u8 {
    let runtime = match required(flags, "runtime") {
        Ok(value) => PathBuf::from(value),
        Err(code) => return code,
    };
    let handshake_path = HandshakeFile::path_in(&runtime);
    let handshake = match HandshakeFile::load(&handshake_path) {
        Ok(value) => value,
        Err(error) => {
            eprintln!("cannot read handshake {}: {error}", handshake_path.display());
            return EXIT_CONNECT_FAILED;
        }
    };

    let mode = flags
        .get("token-mode")
        .cloned()
        .unwrap_or_else(|| "ok".to_string());
    let token = match mode.as_str() {
        "ok" => handshake.token.clone(),
        "none" => String::new(),
        "wrong" => {
            let mut chars: Vec<char> = handshake.token.chars().collect();
            if let Some(first) = chars.first_mut() {
                *first = if *first == 'a' { 'b' } else { 'a' };
            }
            chars.into_iter().collect()
        }
        other => {
            eprintln!("unknown token mode '{other}'");
            return EXIT_USAGE;
        }
    };

    let mut client = match Client::connect(&handshake) {
        Ok(client) => client,
        Err(error) => {
            eprintln!("connect failed: {error}");
            return EXIT_CONNECT_FAILED;
        }
    };
    if client.set_read_timeout(Some(Duration::from_secs(5))).is_err() {
        return EXIT_CONNECT_FAILED;
    }

    match client.authenticate(&token) {
        Ok(auth_result) => {
            let method = flags
                .get("method")
                .cloned()
                .unwrap_or_else(|| "system.getVersion".to_string());
            match client.call(&method, json!({})) {
                Ok(value) => {
                    println!(
                        "{}",
                        json!({
                            "authenticated": true,
                            "token_mode": mode,
                            "session_id": auth_result.get("session_id").cloned(),
                            "method": method,
                            "result": value
                        })
                    );
                    EXIT_OK
                }
                Err(error) => {
                    eprintln!("command failed: {error}");
                    EXIT_PROTOCOL
                }
            }
        }
        Err(maestro_ipc_spike::client::ClientError::Rpc { code, message }) => {
            println!(
                "{}",
                json!({"authenticated": false, "token_mode": mode, "code": code, "message": message})
            );
            EXIT_AUTH_REJECTED
        }
        Err(error) => {
            eprintln!("handshake failed: {error}");
            EXIT_PROTOCOL
        }
    }
}

fn run_bench(flags: &HashMap<String, String>) -> u8 {
    let runtime = match required(flags, "runtime") {
        Ok(value) => PathBuf::from(value),
        Err(code) => return code,
    };
    let iterations = flags
        .get("iterations")
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(2_000);
    let warmup = flags
        .get("warmup")
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(200);
    let auth_samples = flags
        .get("auth-samples")
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(200);
    let selection = flags
        .get("transport")
        .cloned()
        .unwrap_or_else(|| "both".to_string());

    let transports: Vec<TransportKind> = match selection.as_str() {
        "both" => vec![TransportKind::Uds, TransportKind::Loopback],
        "uds" => vec![TransportKind::Uds],
        "loopback" => vec![TransportKind::Loopback],
        "named-pipe" => vec![TransportKind::NamedPipe],
        other => {
            eprintln!("unknown transport '{other}'");
            return EXIT_USAGE;
        }
    };

    let mut outcomes = Vec::new();
    let mut unsupported = Vec::new();
    for (index, transport) in transports.iter().enumerate() {
        let dir = runtime.join(format!("{}-{}", transport.as_str(), index));
        match bench::benchmark(*transport, &dir, iterations, warmup, auth_samples) {
            Ok(outcome) => outcomes.push(outcome.to_json()),
            Err(message) => unsupported.push(json!({
                "transport": transport.as_str(),
                "status": "UNSUPPORTED",
                "reason": message
            })),
        }
    }

    println!(
        "{}",
        serde_json::to_string_pretty(&json!({
            "iterations": iterations,
            "warmup": warmup,
            "auth_samples": auth_samples,
            "results": outcomes,
            "unsupported": unsupported
        }))
        .unwrap_or_default()
    );
    EXIT_OK
}

fn run_path_check(flags: &HashMap<String, String>) -> u8 {
    let runtime = match required(flags, "runtime") {
        Ok(value) => PathBuf::from(value),
        Err(code) => return code,
    };
    let policy = match EndpointPolicy::new(&runtime) {
        Ok(policy) => policy,
        Err(error) => {
            eprintln!("cannot prepare runtime dir: {error}");
            return EXIT_CONNECT_FAILED;
        }
    };
    let outside = runtime.join("outside-target");
    let _ = std::fs::create_dir_all(&outside);
    let link = policy.root().join("escape-link");
    let _ = std::os::unix::fs::symlink(&outside, &link);

    let cases = vec![
        ("plain", "maestro-ipc.sock"),
        ("parent_traversal", "../evil.sock"),
        ("nested_traversal", "sub/../../evil.sock"),
        ("absolute", "/tmp/evil.sock"),
        ("unc", r"\\server\share\evil.sock"),
        ("volume", r"C:\Windows\evil.sock"),
        ("symlink_escape", "escape-link/evil.sock"),
    ];

    let mut results = Vec::new();
    for (name, requested) in cases {
        let outcome = policy.resolve(requested);
        results.push(json!({
            "case": name,
            "requested": requested,
            "accepted": outcome.is_ok(),
            "resolved_or_error": match outcome {
                Ok(path) => path.display().to_string(),
                Err(error) => error.to_string(),
            }
        }));
    }
    println!(
        "{}",
        serde_json::to_string_pretty(&json!({"runtime_dir": policy.root().display().to_string(), "cases": results}))
            .unwrap_or_default()
    );
    let _ = std::fs::remove_file(&link);
    EXIT_OK
}
