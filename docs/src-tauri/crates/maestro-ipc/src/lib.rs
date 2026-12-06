//! IPC boundary. No transport yet: this task pins the method allow-list so an
//! unknown method can never be dispatched (fail-closed).
//!
//! Dependency-free (D-K7); serialisation lands with the real IPC contract in
//! TASK-I1.1-004.

use std::fmt;

/// Methods the daemon is allowed to answer in this baseline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IpcMethod {
    Health,
    BuildInfo,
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
            "health" => Ok(IpcMethod::Health),
            "build.info" => Ok(IpcMethod::BuildInfo),
            other => Err(IpcError::UnknownMethod(other.to_string())),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            IpcMethod::Health => "health",
            IpcMethod::BuildInfo => "build.info",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_allow_listed_methods() {
        assert_eq!(IpcMethod::parse("health"), Ok(IpcMethod::Health));
        assert_eq!(IpcMethod::parse("build.info"), Ok(IpcMethod::BuildInfo));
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
