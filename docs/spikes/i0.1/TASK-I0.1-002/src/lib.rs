//! `ipc-spike` — TASK-I0.1-002 daemon IPC transport / ACL / short-lived token spike.
//!
//! Everything in here is exercised by the `verify` subcommand against a real
//! local daemon child process; nothing is simulated. See `README.md`.

pub mod acl;
pub mod bench;
pub mod build_info;
pub mod client;
pub mod server;
pub mod token;
pub mod transport;
pub mod util;
pub mod verify;

/// Stable error codes produced by this spike (kept in one place so the
/// verifier can assert on them instead of free text).
pub mod error_code {
    pub const AUTH_REQUIRED: &str = "AUTH_REQUIRED";
    pub const AUTH_INVALID: &str = "AUTH_INVALID";
    pub const AUTH_EXPIRED: &str = "AUTH_EXPIRED";
    pub const BAD_FRAME: &str = "BAD_FRAME";
    pub const UNKNOWN_METHOD: &str = "UNKNOWN_METHOD";
    pub const UNKNOWN_OP: &str = "UNKNOWN_OP";
    pub const TRANSPORT_UNSUPPORTED: &str = "TRANSPORT_UNSUPPORTED";
    pub const WINSOCK_UNAVAILABLE: &str = "WINSOCK_UNAVAILABLE";
    pub const UNIX_SOCKET_UNSUPPORTED: &str = "UNIX_SOCKET_UNSUPPORTED";
    pub const TCP_PORT_IN_USE: &str = "TCP_PORT_IN_USE";
    pub const UNIX_SOCKET_PATH_IN_USE: &str = "UNIX_SOCKET_PATH_IN_USE";
    pub const PIPE_INSTANCE_LIMIT: &str = "PIPE_INSTANCE_LIMIT";
    pub const PIPE_CREATE_FAILED: &str = "PIPE_CREATE_FAILED";
    pub const DACL_BUILD_FAILED: &str = "DACL_BUILD_FAILED";
    pub const HANDSHAKE_FILE_FAILED: &str = "HANDSHAKE_FILE_FAILED";
    pub const SCENARIO_TIMEOUT: &str = "SCENARIO_TIMEOUT";
    pub const CONNECT_FAILED: &str = "CONNECT_FAILED";
    pub const DAEMON_START_FAILED: &str = "DAEMON_START_FAILED";
}
