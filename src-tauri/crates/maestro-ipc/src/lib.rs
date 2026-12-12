//! IPC boundary: the local gateway library (TASK-I1.1-004 / ADR-0008 + ADR-0020).
//!
//! This crate owns **all** transport-shelf semantics so that no second
//! protocol can exist:
//!
//! * [`json`] — a minimal, strict, dependency-free JSON subset (D-K7: no
//!   `serde`/`serde_json` here). It covers exactly the shapes the shell and
//!   the contract envelopes need and rejects duplicate keys, undeclared
//!   top-level whitespace and lone surrogates.
//! * [`shell`] — frame reading (one UTF-8 JSON line, 64 KiB cap), the
//!   `{"auth":…,"request":…}` / `{"auth":…,"response":…}` shells and the
//!   granular incoming projection the desktop daemon consumes.
//! * [`envelope`] — exact field-set validation of `CommandEnvelope` /
//!   `SuccessResponse|ErrorResponse`, symmetric on both sides.
//! * [`auth`] — constant-time, byte-wise token comparison (`IPC_UNAUTHORIZED`
//!   never echoes the real token).
//! * [`server`] — the loopback gateway: bind, accept, serve one frame under
//!   one absolute deadline; the fail-closed method allow-list is the host
//!   wiring point.
//! * [`client`] — connect + handshake + one bounded round trip with the
//!   frozen `Connect`/`Timeout`/`Protocol`/`Rpc` classification.
//!
//! The method allow-list (`IpcMethod`) comes from `contracts/commands.yaml`,
//! not from local invention; anything not explicitly allowed is rejected.

pub mod auth;
pub mod client;
pub mod envelope;
pub mod json;
pub mod server;
pub mod shell;

pub use auth::constant_time_eq;
pub use json::Json;

use std::fmt;

/// Methods the daemon is allowed to answer in this baseline.
///
/// Names come from `contracts/commands.yaml` (the machine contract), not from
/// local invention: `cli.healthCheck` and `system.getVersion` are the only two
/// methods in the allow-list for this scaffold. The gateway server gates every
/// request through [`IpcMethod::parse`] (fail-closed); the desktop daemon's
/// wider dispatch keeps consuming this crate's shell/auth/envelope types so
/// shell and allow-list share one source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IpcMethod {
    CliHealthCheck,
    SystemGetVersion,
}

/// Dispatch failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IpcError {
    UnknownMethod(String),
    EmptyMethod,
}

impl fmt::Display for IpcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            IpcError::UnknownMethod(m) => write!(f, "unknown ipc method: {m}"),
            IpcError::EmptyMethod => write!(f, "ipc method is empty"),
        }
    }
}

impl std::error::Error for IpcError {}

impl IpcMethod {
    /// Fail-closed parse: anything not explicitly allowed is rejected.
    pub fn parse(input: &str) -> Result<Self, IpcError> {
        if input.trim().is_empty() {
            return Err(IpcError::EmptyMethod);
        }
        match input {
            "cli.healthCheck" => Ok(IpcMethod::CliHealthCheck),
            "system.getVersion" => Ok(IpcMethod::SystemGetVersion),
            other => Err(IpcError::UnknownMethod(other.to_string())),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            IpcMethod::CliHealthCheck => "cli.healthCheck",
            IpcMethod::SystemGetVersion => "system.getVersion",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_allow_listed_methods() {
        // Method names are taken from contracts/commands.yaml.
        assert_eq!(
            IpcMethod::parse("cli.healthCheck"),
            Ok(IpcMethod::CliHealthCheck)
        );
        assert_eq!(
            IpcMethod::parse("system.getVersion"),
            Ok(IpcMethod::SystemGetVersion)
        );
        assert_eq!(IpcMethod::CliHealthCheck.as_str(), "cli.healthCheck");
        assert_eq!(IpcMethod::SystemGetVersion.as_str(), "system.getVersion");
    }

    #[test]
    fn rejects_unknown_method() {
        assert_eq!(
            IpcMethod::parse("run.execute"),
            Err(IpcError::UnknownMethod("run.execute".to_string()))
        );
    }

    #[test]
    fn rejects_empty_method() {
        assert_eq!(IpcMethod::parse(""), Err(IpcError::EmptyMethod));
    }
}
