//! IPC boundary. No transport yet: this task pins the method allow-list so an
//! unknown method can never be dispatched (fail-closed).
//!
//! Dependency-free (D-K7); serialisation lands with the real IPC contract in
//! TASK-I1.1-004.

use std::fmt;

/// Methods the daemon is allowed to answer in this baseline.
///
/// Names come from `contracts/commands.yaml` (the machine contract), not from
/// local invention: `cli.healthCheck` and `system.getVersion` are the only two
/// methods in the allow-list for this scaffold.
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
