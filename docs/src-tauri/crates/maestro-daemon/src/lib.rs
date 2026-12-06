//! Daemon configuration. No supervisor loop yet; this task pins and validates
//! the concurrency ceiling so no later task can quietly raise it past the
//! documented value.
//!
//! Dependency-free (D-K7).

use std::fmt;

/// Documented maximum number of concurrent child runs per controller.
pub const MAX_CONCURRENT_RUNS: usize = 4;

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
    fn default_matches_the_documented_ceiling() {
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
