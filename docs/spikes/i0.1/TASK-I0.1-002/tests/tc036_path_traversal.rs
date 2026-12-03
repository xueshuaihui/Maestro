//! TC-036 — Path Traversal: `..` / symlink / UNC / volume escapes are refused before bind.
//!
//! The daemon is started with hostile `socket_name` values. The assertion is not only that
//! start-up fails, but that no socket file is created outside the runtime directory.

mod common;

use std::path::Path;

use maestro_ipc_spike::endpoint::{EndpointError, EndpointPolicy};
use maestro_ipc_spike::server::{Daemon, ServerConfig, StartError};
use maestro_ipc_spike::transport::TransportKind;

use common::temp_runtime;

fn start_with_socket_name(runtime: &Path, name: &str) -> Result<Daemon, StartError> {
    let mut config = ServerConfig::new(TransportKind::Uds, runtime);
    config.socket_name = name.to_string();
    Daemon::start(&config)
}

#[test]
fn parent_traversal_is_refused_before_bind() {
    let runtime = temp_runtime("tc036-dotdot");
    let escape_target = runtime
        .parent()
        .expect("parent")
        .join("maestro-tc036-escape.sock");
    let _ = std::fs::remove_file(&escape_target);

    let error = start_with_socket_name(&runtime, "../maestro-tc036-escape.sock")
        .expect_err("traversal must be refused");
    match error {
        StartError::Endpoint(EndpointError::Traversal) => {}
        other => panic!("expected EndpointError::Traversal, got {other:?}"),
    }
    assert!(
        !escape_target.exists(),
        "no socket file may be created outside the runtime directory"
    );
    let _ = std::fs::remove_dir_all(&runtime);
}

#[test]
fn absolute_and_unc_paths_are_refused() {
    let runtime = temp_runtime("tc036-absolute");
    for name in ["/tmp/maestro-tc036-absolute.sock", r"\\server\share\evil.sock"] {
        let error = start_with_socket_name(&runtime, name).expect_err("must be refused");
        match error {
            StartError::Endpoint(EndpointError::AbsoluteOrUnc) => {}
            other => panic!("expected AbsoluteOrUnc for {name}, got {other:?}"),
        }
    }
    assert!(!Path::new("/tmp/maestro-tc036-absolute.sock").exists());
    let _ = std::fs::remove_dir_all(&runtime);
}

#[test]
fn symlinked_ancestor_cannot_redirect_the_socket() {
    let runtime = temp_runtime("tc036-symlink");
    let outside = temp_runtime("tc036-symlink-target");
    std::fs::create_dir_all(&runtime).expect("runtime");
    std::fs::create_dir_all(&outside).expect("outside");
    std::os::unix::fs::symlink(&outside, runtime.join("link")).expect("symlink");

    let error = start_with_socket_name(&runtime, "link/evil.sock").expect_err("must be refused");
    match error {
        StartError::Endpoint(EndpointError::SymlinkedAncestor) => {}
        other => panic!("expected SymlinkedAncestor, got {other:?}"),
    }
    assert!(
        !outside.join("evil.sock").exists(),
        "the socket must never be created behind a symlink"
    );
    let _ = std::fs::remove_dir_all(&runtime);
    let _ = std::fs::remove_dir_all(&outside);
}

#[test]
fn plain_socket_name_is_accepted_and_stays_inside_runtime_dir() {
    let runtime = temp_runtime("tc036-plain");
    let mut daemon = Daemon::start(&ServerConfig::new(TransportKind::Uds, &runtime)).expect("start");
    let socket = runtime.join("maestro-ipc.sock");
    assert!(socket.exists());
    assert_eq!(
        std::fs::canonicalize(runtime.join("maestro-ipc.sock"))
            .expect("canonical")
            .parent()
            .expect("parent"),
        std::fs::canonicalize(&runtime).expect("canonical dir")
    );
    daemon.stop();
    assert!(!socket.exists(), "stop() must clean up the socket file");
    let _ = std::fs::remove_dir_all(&runtime);
}

#[test]
fn resolver_rejects_dot_segments_and_nul_bytes() {
    let runtime = temp_runtime("tc036-resolver");
    let policy = EndpointPolicy::new(&runtime).expect("policy");
    assert_eq!(policy.resolve("./sock"), Err(EndpointError::Traversal));
    assert_eq!(policy.resolve("a\0b"), Err(EndpointError::AbsoluteOrUnc));
    assert_eq!(policy.resolve("   "), Err(EndpointError::Empty));
    let _ = std::fs::remove_dir_all(&runtime);
}
