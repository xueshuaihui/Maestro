//! Infrastructure layer.
//!
//! Two layers live here:
//!
//! - the **migration manifest gate** (D-K8, TC-035 baseline layer): filenames are
//!   parsed, versions must be strictly increasing, duplicates are rejected and
//!   every entry must carry a non-empty checksum;
//! - the **real SQLite execution layer** ([`sqlite`], TASK-I1.1-005): checksum
//!   verification against file bytes, atomic application of the published
//!   migrations, consistent backup/restore and `schema_version` reporting.
//!
//! The gate registers checksums but never hashes anything; comparing a recorded
//! checksum with the file it claims to describe is [`sqlite::MigrationRunner`]'s
//! job, and it is what makes an in-place edit of a published migration fail
//! loudly instead of silently building a different history.

pub mod sqlite;

use std::collections::BTreeMap;
use std::fmt;

/// The baseline migration shipped with the scaffold.
pub const BASELINE_MIGRATION: &str = include_str!("../migrations/0001_baseline.sql");

/// One parsed migration file name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigrationEntry {
    pub version: u32,
    pub name: String,
    pub checksum: String,
}

/// Why a migration directory is not shippable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ManifestError {
    BadFileName(String),
    BadVersion(String),
    ZeroVersion,
    EmptyManifest,
    DuplicateVersion(u32),
    OutOfOrder { previous: u32, next: u32 },
    EmptyChecksum(u32),
}

impl fmt::Display for ManifestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ManifestError::BadFileName(n) => {
                write!(f, "migration file name is not NNNN_name.sql: {n}")
            }
            ManifestError::BadVersion(n) => write!(f, "migration version is not a number: {n}"),
            ManifestError::ZeroVersion => write!(f, "migration version 0 is reserved"),
            ManifestError::EmptyManifest => write!(f, "migration manifest must not be empty"),
            ManifestError::DuplicateVersion(v) => write!(f, "duplicate migration version: {v:04}"),
            ManifestError::OutOfOrder { previous, next } => {
                write!(
                    f,
                    "migrations must be strictly increasing: {previous:04} before {next:04}"
                )
            }
            ManifestError::EmptyChecksum(v) => write!(f, "migration {v:04} has an empty checksum"),
        }
    }
}

impl std::error::Error for ManifestError {}

impl MigrationEntry {
    /// `0001_baseline.sql` -> `{ version: 1, name: "baseline" }`.
    pub fn parse(file_name: &str, checksum: impl Into<String>) -> Result<Self, ManifestError> {
        let checksum = checksum.into();
        let stem = file_name
            .strip_suffix(".sql")
            .ok_or_else(|| ManifestError::BadFileName(file_name.to_string()))?;
        let (prefix, name) = stem
            .split_once('_')
            .ok_or_else(|| ManifestError::BadFileName(file_name.to_string()))?;
        if prefix.len() != 4 || name.is_empty() {
            return Err(ManifestError::BadFileName(file_name.to_string()));
        }
        if !prefix.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err(ManifestError::BadVersion(prefix.to_string()));
        }
        let version = prefix
            .parse::<u32>()
            .map_err(|_| ManifestError::BadVersion(prefix.to_string()))?;
        if version == 0 {
            return Err(ManifestError::ZeroVersion);
        }
        if checksum.trim().is_empty() {
            return Err(ManifestError::EmptyChecksum(version));
        }
        Ok(Self {
            version,
            name: name.to_string(),
            checksum,
        })
    }
}

/// Validated, ordered set of migrations.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MigrationManifest {
    entries: Vec<MigrationEntry>,
}

impl MigrationManifest {
    /// Build a manifest, rejecting duplicates and non-increasing versions.
    pub fn build(entries: Vec<MigrationEntry>) -> Result<Self, ManifestError> {
        if entries.is_empty() {
            return Err(ManifestError::EmptyManifest);
        }
        let mut seen: BTreeMap<u32, &MigrationEntry> = BTreeMap::new();
        for entry in &entries {
            if seen.insert(entry.version, entry).is_some() {
                return Err(ManifestError::DuplicateVersion(entry.version));
            }
        }
        let mut previous = None;
        for entry in &entries {
            if let Some(prev) = previous {
                if entry.version <= prev {
                    return Err(ManifestError::OutOfOrder {
                        previous: prev,
                        next: entry.version,
                    });
                }
            }
            previous = Some(entry.version);
        }
        Ok(Self { entries })
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn versions(&self) -> Vec<u32> {
        self.entries.iter().map(|e| e.version).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str) -> MigrationEntry {
        MigrationEntry::parse(name, "sha256:deadbeef").expect("valid name")
    }

    #[test]
    fn baseline_migration_declares_schema_version() {
        assert!(BASELINE_MIGRATION.contains("schema_version"));
    }

    #[test]
    fn parses_a_valid_file_name() {
        let parsed = entry("0001_baseline.sql");
        assert_eq!(parsed.version, 1);
        assert_eq!(parsed.name, "baseline");
    }

    #[test]
    fn rejects_missing_sql_suffix() {
        assert_eq!(
            MigrationEntry::parse("0001_baseline.txt", "sha256:x"),
            Err(ManifestError::BadFileName("0001_baseline.txt".to_string()))
        );
    }

    #[test]
    fn rejects_non_numeric_prefix() {
        assert_eq!(
            MigrationEntry::parse("abcd_baseline.sql", "sha256:x"),
            Err(ManifestError::BadVersion("abcd".to_string()))
        );
    }

    #[test]
    fn rejects_short_prefix() {
        assert_eq!(
            MigrationEntry::parse("12_baseline.sql", "sha256:x"),
            Err(ManifestError::BadFileName("12_baseline.sql".to_string()))
        );
    }

    #[test]
    fn rejects_signed_prefix_even_when_it_parses_as_a_number() {
        // `u32::from_str("+001")` is Ok(1); the manifest must reject it because
        // the file name grammar is digits-only, not "anything Rust can parse".
        assert_eq!(
            MigrationEntry::parse("+001_x.sql", "sha256:x"),
            Err(ManifestError::BadVersion("+001".to_string()))
        );
    }

    #[test]
    fn rejects_version_zero() {
        assert_eq!(
            MigrationEntry::parse("0000_x.sql", "sha256:x"),
            Err(ManifestError::ZeroVersion)
        );
    }

    #[test]
    fn rejects_empty_checksum() {
        assert_eq!(
            MigrationEntry::parse("0001_baseline.sql", "  "),
            Err(ManifestError::EmptyChecksum(1))
        );
    }

    #[test]
    fn rejects_an_empty_manifest() {
        assert_eq!(
            MigrationManifest::build(vec![]),
            Err(ManifestError::EmptyManifest)
        );
    }

    #[test]
    fn rejects_duplicate_versions() {
        let err = MigrationManifest::build(vec![entry("0001_a.sql"), entry("0001_b.sql")])
            .expect_err("duplicate must be rejected");
        assert_eq!(err, ManifestError::DuplicateVersion(1));
    }

    #[test]
    fn rejects_out_of_order_versions() {
        let err = MigrationManifest::build(vec![entry("0002_b.sql"), entry("0001_a.sql")])
            .expect_err("out of order must be rejected");
        assert_eq!(
            err,
            ManifestError::OutOfOrder {
                previous: 2,
                next: 1
            }
        );
    }

    #[test]
    fn accepts_a_strictly_increasing_manifest() {
        let manifest = MigrationManifest::build(vec![entry("0001_a.sql"), entry("0002_b.sql")])
            .expect("valid");
        assert_eq!(manifest.len(), 2);
        assert_eq!(manifest.versions(), vec![1, 2]);
    }
}
