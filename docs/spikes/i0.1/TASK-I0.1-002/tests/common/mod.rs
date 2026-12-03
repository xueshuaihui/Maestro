//! Shared helpers for the Spike integration tests.
#![allow(dead_code)]

use std::path::PathBuf;
use std::time::{Duration, Instant};

use maestro_ipc_spike::server::{Daemon, ServerConfig};
use maestro_ipc_spike::transport::TransportKind;

/// Fresh runtime directory for one test.
pub fn temp_runtime(tag: &str) -> PathBuf {
    // Short deliberately: a UNIX socket path must stay under the OS `sun_path` limit
    // (104 bytes incl. NUL on macOS), and the temp dir alone can be ~48 bytes.
    std::env::temp_dir().join(format!(
        "misp-{}-{}",
        tag,
        maestro_ipc_spike::util::random_hex(3)
    ))
}

/// Start a daemon on the given transport with the default 120 s token TTL.
pub fn start_daemon(tag: &str, transport: TransportKind) -> (Daemon, PathBuf) {
    let runtime = temp_runtime(tag);
    let mut config = ServerConfig::new(transport, runtime.clone());
    config.token_ttl = Duration::from_secs(120);
    let daemon = Daemon::start(&config).expect("daemon start");
    (daemon, runtime)
}

/// Start a daemon with a caller-chosen token TTL (used for expiry paths).
pub fn start_daemon_with_ttl(tag: &str, transport: TransportKind, ttl: Duration) -> (Daemon, PathBuf) {
    let runtime = temp_runtime(tag);
    let mut config = ServerConfig::new(transport, runtime.clone());
    config.token_ttl = ttl;
    let daemon = Daemon::start(&config).expect("daemon start");
    (daemon, runtime)
}

/// Wait until `path` exists, up to `budget`.
pub fn wait_for_path(path: &std::path::Path, budget: Duration) -> bool {
    let deadline = Instant::now() + budget;
    while Instant::now() < deadline {
        if path.exists() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    path.exists()
}
