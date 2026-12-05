//! The spike root the user last chose, persisted across restarts (QA N-5).
//!
//! The shipped `.app` must never fall back to a path that only existed on the
//! build machine: a worktree under `/tmp` is deleted, and then every scenario
//! that needs `<spike-root>/../../tasks/tasks.yaml` would block with
//! `AC_SET_UNVERIFIED` for no visible reason. The documented resolution order
//! lives in `discovery::resolve_root_from`; this module owns only step (b), the
//! persisted choice:
//!
//! ```text
//! ~/Library/Application Support/com.maestro.spike.i0.1-001/spike-root.json
//! ```
//!
//! `MAESTRO_CONFIG_DIR` overrides the directory (tests, and anyone running
//! several harnesses side by side); nothing else in the app reads it.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const CONFIG_FILE: &str = "spike-root.json";
pub const CONFIG_DIR_ENV: &str = "MAESTRO_CONFIG_DIR";
/// Must stay identical to `tauri.conf.json`'s `identifier`.
pub const BUNDLE_IDENTIFIER: &str = "com.maestro.spike.i0.1-001";

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SavedSpikeRoot {
    /// Canonical absolute path of the directory the user picked.
    pub spike_root: String,
    pub saved_at_unix_ms: u64,
}

/// `$MAESTRO_CONFIG_DIR`, else `~/Library/Application Support/<bundle id>`.
///
/// `None` only when `HOME` is unset as well; the caller then reports the
/// "not set" state instead of guessing a directory.
pub fn default_dir() -> Option<PathBuf> {
    if let Some(override_dir) = std::env::var_os(CONFIG_DIR_ENV) {
        let value = override_dir.to_string_lossy().trim().to_string();
        if !value.is_empty() {
            return Some(PathBuf::from(value));
        }
    }
    let home = std::env::var_os("HOME")?;
    if home.is_empty() {
        return None;
    }
    Some(
        PathBuf::from(home)
            .join("Library")
            .join("Application Support")
            .join(BUNDLE_IDENTIFIER),
    )
}

pub fn config_path(dir: &Path) -> PathBuf {
    dir.join(CONFIG_FILE)
}

/// Read the persisted choice. A missing or malformed file is simply "no choice
/// remembered" — it never aborts discovery, and the caller says so in its note.
pub fn read(dir: &Path) -> Option<SavedSpikeRoot> {
    let text = fs::read_to_string(config_path(dir)).ok()?;
    let parsed: SavedSpikeRoot = serde_json::from_str(&text).ok()?;
    if parsed.spike_root.trim().is_empty() {
        return None;
    }
    Some(parsed)
}

/// Persist `root` atomically (write + rename) so a crash cannot leave a
/// half-written file that would silently drop the user's choice.
pub fn write(dir: &Path, root: &Path) -> Result<PathBuf, String> {
    fs::create_dir_all(dir)
        .map_err(|e| format!("SPIKE_ROOT_CONFIG_UNWRITABLE: {} ({e})", dir.display()))?;
    let payload = SavedSpikeRoot {
        spike_root: root.to_string_lossy().to_string(),
        saved_at_unix_ms: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|delta| delta.as_millis() as u64)
            .unwrap_or(0),
    };
    let text = serde_json::to_string_pretty(&payload)
        .map_err(|e| format!("SPIKE_ROOT_CONFIG_UNWRITABLE: {e}"))?;
    let path = config_path(dir);
    let temporary = dir.join(format!("{CONFIG_FILE}.tmp"));
    fs::write(&temporary, text.as_bytes())
        .and_then(|_| fs::rename(&temporary, &path))
        .map_err(|e| format!("SPIKE_ROOT_CONFIG_UNWRITABLE: {} ({e})", path.display()))?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "maestro-spike-config-{tag}-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|delta| delta.as_nanos())
                .unwrap_or(0)
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_saved_root_round_trips_and_survives_a_restart() {
        let dir = temp_dir("round-trip");
        let root = temp_dir("chosen");
        assert!(read(&dir).is_none(), "nothing is remembered before the first choice");

        let path = write(&dir, &root).unwrap();
        assert_eq!(path, config_path(&dir));
        let saved = read(&dir).expect("the choice must be readable after a write");
        assert_eq!(saved.spike_root, root.to_string_lossy());
        assert!(saved.saved_at_unix_ms > 0);
        assert!(!dir.join(format!("{CONFIG_FILE}.tmp")).exists(), "the temporary file must be renamed away");
        let _ = fs::remove_dir_all(&dir);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_malformed_config_is_treated_as_no_choice_instead_of_aborting() {
        let dir = temp_dir("malformed");
        fs::write(config_path(&dir), "{not json").unwrap();
        assert!(read(&dir).is_none());
        fs::write(config_path(&dir), "{\"spike_root\":\"   \",\"saved_at_unix_ms\":1}").unwrap();
        assert!(read(&dir).is_none(), "a blank path is not a choice");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn default_dir_follows_home_and_the_bundle_identifier() {
        // Not the process env: `default_dir` is exercised through HOME only when
        // MAESTRO_CONFIG_DIR is unset, which is the shipped configuration.
        if std::env::var_os(CONFIG_DIR_ENV).is_none() {
            let dir = default_dir().expect("HOME is set in this environment");
            assert!(
                dir.ends_with(Path::new("Application Support").join(BUNDLE_IDENTIFIER)),
                "{}",
                dir.display()
            );
        }
    }
}
