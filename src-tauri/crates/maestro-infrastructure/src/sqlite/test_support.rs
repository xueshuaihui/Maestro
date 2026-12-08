//! Test-only helpers.
//!
//! The database tests must run against real files (WAL sidecars, restore by
//! replacement and "did the file survive a failure" are the subject), so they
//! need a real directory. They do **not** need a crate for that: a `Drop`
//! implementation already gives cleanup on the success path and on panic, which is
//! the only thing `tempfile` would have added. Keeping it local means the
//! dependency graph stays at the crates the product actually needs — the whole
//! reason this task's dependency policy is auditable.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static COUNTER: AtomicU64 = AtomicU64::new(0);

/// A uniquely named directory under the system temp root, removed on drop.
pub(crate) struct TempDir {
    path: PathBuf,
}

impl TempDir {
    pub(crate) fn new() -> Self {
        let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|elapsed| elapsed.as_nanos())
            .unwrap_or(0);
        let path = std::env::temp_dir().join(format!(
            "maestro-infra-test-{}-{nanos}-{unique}",
            std::process::id()
        ));
        std::fs::create_dir_all(&path)
            .unwrap_or_else(|error| panic!("cannot create {}: {error}", path.display()));
        Self { path }
    }

    pub(crate) fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        // Best effort: a leftover directory in the temp root must never turn a
        // passing test into a failing one.
        let _ = std::fs::remove_dir_all(&self.path);
    }
}
