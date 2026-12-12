//! Daemon configuration. No supervisor loop yet; this task pins and validates
//! the concurrency ceiling so no later task can quietly raise it past the
//! documented value.
//!
//! Dependency-free (D-K7).

use std::fmt;

/// Frozen three-entry supervisor seam and its real baseline implementation.
/// TASK-I1.1-003 implements the single-instance/crash core behind this trait.
pub mod supervisor;

/// Multi-platform discovery providers (TASK-I1.1-013).
///
/// This is the only module in the workspace that enumerates the file system for
/// agent clients. Every read goes through one bounded walker; see
/// [`discovery::providers`].
pub mod discovery;

/// Documented maximum number of concurrent child runs per controller.
///
/// Source of truth: `docs/05_系统总体架构.md:80` — "默认最大并发 Agent Attempt
/// 3（还受 Employee Lease 限制）". This value must not be raised without a D2
/// change against that architecture document.
pub const MAX_CONCURRENT_RUNS: usize = 3;

/// Why a daemon configuration was rejected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigError {
    ZeroConcurrency,
    AboveCeiling { requested: usize, ceiling: usize },
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConfigError::ZeroConcurrency => write!(f, "concurrency must be at least 1"),
            ConfigError::AboveCeiling { requested, ceiling } => {
                write!(f, "concurrency {requested} exceeds ceiling {ceiling}")
            }
        }
    }
}

impl std::error::Error for ConfigError {}

/// Validated daemon configuration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DaemonConfig {
    max_concurrent_runs: usize,
}

impl DaemonConfig {
    pub fn new(max_concurrent_runs: usize) -> Result<Self, ConfigError> {
        if max_concurrent_runs == 0 {
            return Err(ConfigError::ZeroConcurrency);
        }
        if max_concurrent_runs > MAX_CONCURRENT_RUNS {
            return Err(ConfigError::AboveCeiling {
                requested: max_concurrent_runs,
                ceiling: MAX_CONCURRENT_RUNS,
            });
        }
        Ok(Self {
            max_concurrent_runs,
        })
    }

    pub fn max_concurrent_runs(&self) -> usize {
        self.max_concurrent_runs
    }
}

impl Default for DaemonConfig {
    fn default() -> Self {
        Self {
            max_concurrent_runs: MAX_CONCURRENT_RUNS,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ceiling_matches_the_architecture_document() {
        // docs/05_系统总体架构.md:80 pins the default at 3 concurrent Agent
        // Attempts. Changing this assertion is a D2 decision against that
        // document, not a local edit.
        assert_eq!(MAX_CONCURRENT_RUNS, 3);
        assert_eq!(
            DaemonConfig::default().max_concurrent_runs(),
            MAX_CONCURRENT_RUNS
        );
    }

    #[test]
    fn rejects_zero() {
        assert_eq!(DaemonConfig::new(0), Err(ConfigError::ZeroConcurrency));
    }

    #[test]
    fn rejects_above_ceiling() {
        assert_eq!(
            DaemonConfig::new(MAX_CONCURRENT_RUNS + 1),
            Err(ConfigError::AboveCeiling {
                requested: MAX_CONCURRENT_RUNS + 1,
                ceiling: MAX_CONCURRENT_RUNS
            })
        );
    }
}
