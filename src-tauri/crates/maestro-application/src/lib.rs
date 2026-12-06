//! Application layer. Pure rules; no IO, no adapters.
//!
//! Dependency-free (D-K7). `BuildInfo` is the first real use case because every
//! later task needs a trustworthy, validated build identity.

use std::fmt;

/// Release channel a build may claim.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    Dev,
    Beta,
    Stable,
}

/// Why a build descriptor was rejected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BuildInfoError {
    EmptyName,
    EmptyVersion,
    UnknownChannel(String),
}

impl fmt::Display for BuildInfoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BuildInfoError::EmptyName => write!(f, "build name is empty"),
            BuildInfoError::EmptyVersion => write!(f, "build version is empty"),
            BuildInfoError::UnknownChannel(c) => write!(f, "unknown release channel: {c}"),
        }
    }
}

impl std::error::Error for BuildInfoError {}

/// Validated build identity. Construction is the only way in, so an invalid
/// channel can never reach the IPC surface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildInfo {
    name: String,
    version: String,
    channel: Channel,
}

impl Channel {
    pub fn parse(input: &str) -> Result<Self, BuildInfoError> {
        match input {
            "dev" => Ok(Channel::Dev),
            "beta" => Ok(Channel::Beta),
            "stable" => Ok(Channel::Stable),
            other => Err(BuildInfoError::UnknownChannel(other.to_string())),
        }
    }
}

impl BuildInfo {
    pub fn new(
        name: impl Into<String>,
        version: impl Into<String>,
        channel: Channel,
    ) -> Result<Self, BuildInfoError> {
        let name = name.into();
        if name.trim().is_empty() {
            return Err(BuildInfoError::EmptyName);
        }
        let version = version.into();
        if version.trim().is_empty() {
            return Err(BuildInfoError::EmptyVersion);
        }
        Ok(Self {
            name,
            version,
            channel,
        })
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn version(&self) -> &str {
        &self.version
    }

    pub fn channel(&self) -> Channel {
        self.channel
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_a_valid_descriptor() {
        let info = BuildInfo::new("maestro", "0.1.0", Channel::Dev).expect("valid");
        assert_eq!(info.name(), "maestro");
        assert_eq!(info.version(), "0.1.0");
    }

    #[test]
    fn rejects_blank_name() {
        assert_eq!(
            BuildInfo::new("  ", "0.1.0", Channel::Dev),
            Err(BuildInfoError::EmptyName)
        );
    }

    #[test]
    fn rejects_blank_version() {
        assert_eq!(
            BuildInfo::new("maestro", "", Channel::Dev),
            Err(BuildInfoError::EmptyVersion)
        );
    }

    #[test]
    fn rejects_unknown_channel() {
        assert_eq!(
            Channel::parse("nightly"),
            Err(BuildInfoError::UnknownChannel("nightly".to_string()))
        );
    }
}
