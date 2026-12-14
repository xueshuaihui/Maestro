//! Real SQLite execution layer (TASK-I1.1-005).
//!
//! Scope: connection policy, migration loading / verification / application, and
//! consistent backup + restore. It deliberately contains no IPC commands, no GUI
//! and no process supervision — those belong to TASK-I1.1-016 and TASK-I1.1-003.
//!
//! Three facts shape the code, each one measured rather than assumed:
//!
//! 1. **`PRAGMA` is per connection, never persistent.** `foreign_keys` defaults to
//!    OFF on every new connection even when `contracts/schema.sql` opens with
//!    `PRAGMA foreign_keys = ON;`. Every connection is therefore configured in
//!    [`Db::open`]. `PRAGMA foreign_keys = ON` is also a *setter* that returns no
//!    rows, so it must be executed and then read back separately.
//! 2. **Migrations are not uniform.** `0002`/`0003`/`0004` open with their own
//!    `BEGIN IMMEDIATE;` while `0001` has none. Wrapping a self-transacting script
//!    in another transaction fails with "cannot start a transaction within a
//!    transaction", so [`migrations::MigrationRunner`] detects the two shapes and
//!    has a test for each.
//! 3. **A backup is not a file copy.** Under WAL, committed data can live only in
//!    the `-wal` sidecar; a copy of the main `.db` file silently loses it. Only
//!    the SQLite online backup API produces a consistent snapshot, and
//!    [`backup::BackupStore`] uses it in both directions (snapshot out, restore
//!    in) so a restore never has to juggle files while `-wal`/`-shm` exist.

mod backup;
mod connection;
mod events;
mod idempotency;
mod migrations;
mod outbox;
#[cfg(test)]
mod test_support;

pub use backup::{BackupId, BackupMetadata, BackupRecord, BackupStore, RestoreOutcome};
pub use connection::{Db, DbConfig};
pub use events::{
    AppendRecord, EventRepository, EventRowsPage, NewEvent, StoredEvent, EVENT_ID_PREFIX,
    PAGE_LIMIT,
};
pub use idempotency::{
    BeginOutcome, CommandIdempotencyRepository, CommandIdempotencyRow, CONFLICT_CODE,
};
pub use migrations::{
    latest_published_version, load_migrations, AppliedMigration, MigrationFile, MigrationReport,
    MigrationRunner, WaivedMigration, PUBLISHED_MIGRATIONS,
};
pub use outbox::{
    EnqueueRecord, NewOutbox, OutboxRepository, OutboxRow, PROJECTION_LIMIT, STATE_DELIVERED,
    STATE_DISPATCH_UNKNOWN, STATE_PENDING, STATE_PROCESSING,
};

use std::fmt;

/// Stable error codes.
///
/// These strings are part of the surface the daemon and the diagnostics screen
/// will report (TASK-I1.1-016). They must not change silently: a caller that
/// branches on a code has to keep working after a refactor here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum DbErrorCode {
    /// The database file could not be created or opened.
    OpenFailed,
    /// A required `PRAGMA` did not take the value it must have.
    PragmaFailed,
    /// The migration directory does not form a valid manifest.
    ManifestInvalid,
    /// An already-applied migration changed on disk.
    ChecksumMismatch,
    /// Applying a migration failed; nothing was committed.
    MigrationFailed,
    /// The migration ran but a post-condition did not hold.
    PostCheckFailed,
    /// Another thread panicked while holding the connection lock.
    LockPoisoned,
    /// A snapshot could not be produced.
    BackupFailed,
    /// The requested backup id has no record on disk.
    BackupNotFound,
    /// A backup with that id already exists; ids are never overwritten.
    BackupAlreadyExists,
    /// The backup's schema version is not the one the caller expects.
    RestoreVersionMismatch,
    /// Restoring a snapshot failed. The live database was rolled back to the
    /// safety snapshot taken first, or — if that rollback could not be proven —
    /// marked unstartable rather than left at an unexpected version.
    RestoreFailed,
    /// The database is marked unstartable and must be restored from a snapshot.
    /// [`Db::open`] refuses it and [`MigrationRunner::migrate`] refuses it; a
    /// verified [`BackupStore::restore`] clears the marker.
    Unstartable,
    /// An append could not be committed. Nothing was written: the insert and the
    /// outbox enqueue share one transaction.
    EventAppendFailed,
    /// Reading a bounded event page failed.
    EventReadFailed,
    /// An outbox transition failed (claim, reclaim, deliver or terminal).
    OutboxFailed,
    /// A `command_idempotency` read or write failed.
    IdempotencyFailed,
    /// The caller's request violates the implementation's own bounds (for
    /// example a negative `after_cursor` or an empty identity field). Rejected
    /// before any read or write.
    InvalidRequest,
}

impl DbErrorCode {
    /// The stable wire representation.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::OpenFailed => "DB_OPEN_FAILED",
            Self::PragmaFailed => "DB_PRAGMA_FAILED",
            Self::ManifestInvalid => "DB_MIGRATION_MANIFEST_INVALID",
            Self::ChecksumMismatch => "DB_MIGRATION_CHECKSUM_MISMATCH",
            Self::MigrationFailed => "DB_MIGRATION_FAILED",
            Self::PostCheckFailed => "DB_MIGRATION_POSTCHECK_FAILED",
            Self::LockPoisoned => "DB_LOCK_POISONED",
            Self::BackupFailed => "DB_BACKUP_FAILED",
            Self::BackupNotFound => "DB_BACKUP_NOT_FOUND",
            Self::BackupAlreadyExists => "DB_BACKUP_ALREADY_EXISTS",
            Self::RestoreVersionMismatch => "DB_RESTORE_VERSION_MISMATCH",
            Self::RestoreFailed => "DB_RESTORE_FAILED",
            Self::Unstartable => "DB_UNSTARTABLE",
            Self::EventAppendFailed => "DB_EVENT_APPEND_FAILED",
            Self::EventReadFailed => "DB_EVENT_READ_FAILED",
            Self::OutboxFailed => "DB_OUTBOX_FAILED",
            Self::IdempotencyFailed => "DB_IDEMPOTENCY_FAILED",
            Self::InvalidRequest => "DB_INVALID_REQUEST",
        }
    }
}

/// A database-layer failure carrying a stable code and a human-readable cause.
///
/// Deliberately not an enum: the code is the contract, the message is for humans,
/// and every call site needs to attach its own context. A failure from an
/// operation the caller asked for is never dropped silently — including a
/// rollback that itself failed, which is appended to the original message rather
/// than discarded. (Best-effort cleanup, such as removing a snapshot's empty
/// sidecar, has no caller-facing result and is documented where it happens.)
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DbError {
    code: DbErrorCode,
    message: String,
}

impl DbError {
    pub fn new(code: DbErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }

    /// Wrap a `rusqlite` failure with the operation that produced it.
    pub fn sqlite(code: DbErrorCode, context: &str, error: impl fmt::Display) -> Self {
        Self::new(code, format!("{context}: {error}"))
    }

    pub fn code(&self) -> DbErrorCode {
        self.code
    }

    pub fn message(&self) -> &str {
        &self.message
    }
}

impl fmt::Display for DbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}] {}", self.code.as_str(), self.message)
    }
}

impl std::error::Error for DbError {}

/// Lowercase hex SHA-256 of `bytes`.
pub(crate) fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    format!("{:x}", hasher.finalize())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_codes_are_unique_and_stable() {
        let codes = [
            DbErrorCode::OpenFailed,
            DbErrorCode::PragmaFailed,
            DbErrorCode::ManifestInvalid,
            DbErrorCode::ChecksumMismatch,
            DbErrorCode::MigrationFailed,
            DbErrorCode::PostCheckFailed,
            DbErrorCode::LockPoisoned,
            DbErrorCode::BackupFailed,
            DbErrorCode::BackupNotFound,
            DbErrorCode::BackupAlreadyExists,
            DbErrorCode::RestoreVersionMismatch,
            DbErrorCode::RestoreFailed,
            DbErrorCode::Unstartable,
            DbErrorCode::EventAppendFailed,
            DbErrorCode::EventReadFailed,
            DbErrorCode::OutboxFailed,
            DbErrorCode::IdempotencyFailed,
            DbErrorCode::InvalidRequest,
        ];
        let mut seen = std::collections::BTreeSet::new();
        for code in codes {
            assert!(code.as_str().starts_with("DB_"), "{:?}", code);
            assert!(seen.insert(code.as_str()), "duplicate code {:?}", code);
        }
        assert_eq!(codes.len(), seen.len());
    }

    #[test]
    fn display_carries_code_and_message() {
        let err = DbError::new(DbErrorCode::Unstartable, "restore the snapshot");
        assert_eq!(err.to_string(), "[DB_UNSTARTABLE] restore the snapshot");
        assert_eq!(err.code(), DbErrorCode::Unstartable);
    }

    #[test]
    fn sha256_matches_the_known_vector() {
        // SHA-256("abc") — the canonical NIST test vector.
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
