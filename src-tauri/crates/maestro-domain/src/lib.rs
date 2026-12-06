//! Domain value objects.
//!
//! Deliberately dependency-free (D-K7). Business aggregates (Work Item, Run,
//! Attempt) arrive with TASK-I1.1-003 and later; this crate only pins the
//! version value object the whole workspace shares.

use std::fmt;

/// A semantic version as used by build and protocol metadata.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SemVer {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

/// Why a version string was rejected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VersionError {
    Empty,
    NotThreeSegments,
    NotANumber(String),
}

impl fmt::Display for VersionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            VersionError::Empty => write!(f, "version is empty"),
            VersionError::NotThreeSegments => write!(f, "version must have exactly three segments"),
            VersionError::NotANumber(seg) => write!(f, "version segment is not a number: {seg}"),
        }
    }
}

impl std::error::Error for VersionError {}

impl SemVer {
    /// Parse `MAJOR.MINOR.PATCH`. Leading `v` is not accepted: build metadata
    /// must be machine-comparable, so a `v` prefix is a caller bug, not a style.
    pub fn parse(input: &str) -> Result<Self, VersionError> {
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return Err(VersionError::Empty);
        }
        let parts: Vec<&str> = trimmed.split('.').collect();
        if parts.len() != 3 {
            return Err(VersionError::NotThreeSegments);
        }
        let mut nums = [0u32; 3];
        for (idx, part) in parts.iter().enumerate() {
            nums[idx] = part
                .parse::<u32>()
                .map_err(|_| VersionError::NotANumber((*part).to_string()))?;
        }
        Ok(Self {
            major: nums[0],
            minor: nums[1],
            patch: nums[2],
        })
    }
}

impl fmt::Display for SemVer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_three_segments() {
        assert_eq!(
            SemVer::parse("1.2.3"),
            Ok(SemVer {
                major: 1,
                minor: 2,
                patch: 3
            })
        );
    }

    #[test]
    fn round_trips_through_display() {
        let parsed = SemVer::parse("0.1.0").expect("0.1.0 is valid");
        assert_eq!(parsed.to_string(), "0.1.0");
    }

    #[test]
    fn rejects_empty_version() {
        assert_eq!(SemVer::parse("   "), Err(VersionError::Empty));
    }

    #[test]
    fn rejects_v_prefix() {
        assert_eq!(
            SemVer::parse("v1.2.3"),
            Err(VersionError::NotANumber("v1".to_string()))
        );
    }

    #[test]
    fn rejects_two_segments() {
        assert_eq!(SemVer::parse("1.2"), Err(VersionError::NotThreeSegments));
    }
}
