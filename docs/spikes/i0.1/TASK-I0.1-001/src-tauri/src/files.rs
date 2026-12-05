//! Files the Harness reads: scenario manifests, the platform matrix and the ADR.
//!
//! Resolution order:
//!  1. the app resource directory (bundle: `Contents/Resources/...`);
//!  2. the spike tree the executable sits in, found by walking up from the
//!     executable and anchored on `adr/platform-behavior-matrix.yaml` (dev /
//!     `cargo run` / `cargo test`).
//!
//! Both are derived at runtime. Nothing here embeds the build machine's path:
//! an installed `.app` used to fall back to `env!("CARGO_MANIFEST_DIR")`, which
//! printed a deletable `/tmp` worktree in every `MANIFEST_NOT_FOUND` message
//! (QA N-5, same class as the spike-root default).
//!
//! Nothing else on disk is probed, and every miss is an explicit
//! `MANIFEST_NOT_FOUND` error rather than an empty string.

use std::path::{Path, PathBuf};

use tauri::{AppHandle, Manager};

pub const MANIFEST_MAX_BYTES: u64 = 2 * 1024 * 1024;
pub const PLATFORM_MATRIX: &str = "adr/platform-behavior-matrix.yaml";
pub const ADR_PATH: &str = "adr/ADR-SPIKE-001-desktop-shell-platform.md";

#[derive(serde::Serialize)]
pub struct LogBundle {
    pub path: String,
    pub lines: Vec<String>,
}

/// Walk up from the running executable (at most six levels) until a directory
/// that really contains the platform matrix is found. `cargo run` yields
/// `src-tauri/target/debug/<bin>`, `cargo test` one level deeper; an installed
/// `.app` stops at `Contents/Resources`. `None` when nothing matches — the
/// honest answer instead of a remembered build path.
pub fn dev_spike_dir_from_exe(exe: &Path) -> Option<PathBuf> {
    let mut current = exe.parent()?.to_path_buf();
    for _ in 0..6 {
        if current.join(PLATFORM_MATRIX).is_file() {
            return current.canonicalize().ok().or(Some(current));
        }
        current = current.parent()?.to_path_buf();
    }
    None
}

fn dev_spike_dir() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    dev_spike_dir_from_exe(&exe)
}

fn candidates(app: &AppHandle, rel: &str) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    if let Ok(dir) = app.path().resource_dir() {
        paths.push(dir.join(rel));
    }
    if let Some(dev) = dev_spike_dir() {
        let candidate = dev.join(rel);
        if !paths.contains(&candidate) {
            paths.push(candidate);
        }
    }
    paths
}

pub fn resolve(app: &AppHandle, rel: &str) -> Result<PathBuf, String> {
    let paths = candidates(app, rel);
    for candidate in &paths {
        if candidate.is_file() {
            return Ok(candidate.clone());
        }
    }
    Err(format!(
        "MANIFEST_NOT_FOUND: {} (looked in: {})",
        rel,
        paths
            .iter()
            .map(|p| p.display().to_string())
            .collect::<Vec<_>>()
            .join(", ")
    ))
}

pub fn read_resolved(app: &AppHandle, rel: &str) -> Result<String, String> {
    let path = resolve(app, rel)?;
    std::fs::read_to_string(&path).map_err(|e| format!("MANIFEST_READ_ERROR: {} ({e})", path.display()))
}

#[tauri::command]
pub fn bundled_manifest_path(app: AppHandle, rel: String) -> Result<String, String> {
    resolve(&app, &rel).map(|path| path.to_string_lossy().to_string())
}

#[tauri::command]
pub fn read_manifest_text(path: String) -> Result<String, String> {
    let candidate = PathBuf::from(&path);
    if !candidate.is_absolute() {
        return Err(format!("MANIFEST_INVALID_PATH: {path} (must be absolute)"));
    }
    if !candidate.is_file() {
        return Err(format!("MANIFEST_NOT_FOUND: {path}"));
    }
    let meta = std::fs::metadata(&candidate).map_err(|e| format!("MANIFEST_READ_ERROR: {path} ({e})"))?;
    if meta.len() > MANIFEST_MAX_BYTES {
        return Err(format!(
            "MANIFEST_READ_ERROR: {path} is {} bytes (limit {MANIFEST_MAX_BYTES})",
            meta.len()
        ));
    }
    std::fs::read_to_string(&candidate).map_err(|e| format!("MANIFEST_READ_ERROR: {path} ({e})"))
}

/// What an actual `stat`/hash of a path observed. AC-01 must prove that the
/// bundle it names really exists on disk, so the adapter calls this instead of
/// asserting a hard-coded `true`.
#[derive(Debug, Clone, serde::Serialize)]
pub struct PathStat {
    pub path: String,
    /// canonical path when the path exists, otherwise the path as given.
    pub resolved: String,
    pub exists: bool,
    pub is_file: bool,
    pub is_dir: bool,
    pub size_bytes: Option<u64>,
    pub modified_unix_ms: Option<i64>,
    /// SHA-256 of the file bytes (files only, up to `HASH_MAX_BYTES`).
    pub sha256: Option<String>,
    pub hash_note: Option<String>,
}

/// Hashing is capped so a mis-typed path cannot make the UI read a huge tree.
pub const HASH_MAX_BYTES: u64 = 64 * 1024 * 1024;

#[tauri::command]
pub fn stat_path(path: String) -> Result<PathStat, String> {
    let candidate = PathBuf::from(&path);
    if !candidate.is_absolute() {
        return Err(format!("STAT_INVALID_PATH: {path} (must be absolute)"));
    }
    let Ok(meta) = std::fs::symlink_metadata(&candidate) else {
        return Ok(PathStat {
            path: path.clone(),
            resolved: path,
            exists: false,
            is_file: false,
            is_dir: false,
            size_bytes: None,
            modified_unix_ms: None,
            sha256: None,
            hash_note: Some("path does not exist".to_string()),
        });
    };
    let resolved = candidate
        .canonicalize()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|_| path.clone());
    let is_file = meta.is_file();
    let is_dir = meta.is_dir();
    let size_bytes = if is_file { Some(meta.len()) } else { None };
    let modified_unix_ms = meta.modified().ok().and_then(|time| {
        time.duration_since(std::time::UNIX_EPOCH)
            .ok()
            .map(|delta| delta.as_millis() as i64)
    });
    let mut sha256 = None;
    let mut hash_note = None;
    if is_file {
        if meta.len() > HASH_MAX_BYTES {
            hash_note = Some(format!("{} bytes exceeds the {HASH_MAX_BYTES} hashing limit", meta.len()));
        } else {
            match std::fs::read(&candidate) {
                Ok(bytes) => sha256 = Some(crate::digest::sha256_hex(&bytes)),
                Err(err) => hash_note = Some(format!("unreadable: {err}")),
            }
        }
    }
    Ok(PathStat {
        path,
        resolved,
        exists: true,
        is_file,
        is_dir,
        size_bytes,
        modified_unix_ms,
        sha256,
        hash_note,
    })
}

#[tauri::command]
pub fn read_platform_matrix(app: AppHandle) -> Result<String, String> {
    read_resolved(&app, PLATFORM_MATRIX)
}

#[tauri::command]
pub fn read_adr(app: AppHandle) -> Result<String, String> {
    read_resolved(&app, ADR_PATH)
}

/// "Open ADR" — hands the resolved ADR path to the default Markdown handler.
/// The path is resolved by this process, never supplied by the UI.
#[tauri::command]
pub fn open_adr(app: AppHandle) -> Result<String, String> {
    let path = resolve(&app, ADR_PATH)?;
    let status = std::process::Command::new("/usr/bin/open")
        .arg(&path)
        .status()
        .map_err(|e| format!("open failed: {e}"))?;
    if !status.success() {
        return Err(format!(
            "open exited with {status:?} for {} — use Finder to open it manually",
            path.display()
        ));
    }
    Ok(path.to_string_lossy().to_string())
}

#[tauri::command]
pub fn read_logs(app: AppHandle, limit: usize) -> LogBundle {
    let data_dir = crate::build_info::data_dir(&app);
    let path = data_dir.join(crate::daemon::LOG_FILE);
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.len().saturating_sub(limit.max(1));
    LogBundle {
        path: path.to_string_lossy().to_string(),
        lines: crate::redact::project_log_lines(lines[start..].iter().copied()),
    }
}

/// Append a UI event to the same log stream, with a real correlation id.
#[tauri::command]
pub fn log_ui_event(app: AppHandle, message: String) {
    let data_dir = crate::build_info::data_dir(&app);
    let correlation_id = format!("ui-{}-{}", std::process::id(), crate::daemon::now_ms());
    crate::daemon::append_log(
        &data_dir,
        &format!(
            "{} ui {} correlation_id={correlation_id}",
            crate::daemon::rfc3339_from_ms(crate::daemon::now_ms()),
            crate::redact::redact_log_line(&message)
        ),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_paths_must_be_absolute() {
        let result = read_manifest_text("relative/client-scenario.yaml".to_string());
        assert!(result.unwrap_err().starts_with("MANIFEST_INVALID_PATH"));
    }

    #[test]
    fn missing_files_are_reported_not_silently_empty() {
        let result = read_manifest_text("/nonexistent/dir/client-scenario.yaml".to_string());
        assert_eq!(
            result.unwrap_err(),
            "MANIFEST_NOT_FOUND: /nonexistent/dir/client-scenario.yaml"
        );
    }

    #[test]
    fn constants_point_at_the_bundled_adr() {
        assert!(ADR_PATH.ends_with(".md"));
        assert!(PLATFORM_MATRIX.ends_with("platform-behavior-matrix.yaml"));
    }

    /// QA N-5: the dev fallback is derived from the running executable, so the
    /// release binary contains no build-machine path at all.
    #[test]
    fn the_dev_fallback_is_derived_from_the_executable_not_from_the_build_tree() {
        let dir = std::env::temp_dir().join(format!("maestro-files-anchor-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("adr")).unwrap();
        std::fs::write(dir.join(PLATFORM_MATRIX), "platforms: []\n").unwrap();

        // Three levels below the anchor, like `src-tauri/target/debug/<bin>`.
        let exe = dir.join("a/b/harness");
        std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
        assert_eq!(
            dev_spike_dir_from_exe(&exe).and_then(|p| p.canonicalize().ok()),
            dir.canonicalize().ok()
        );
        // A path that cannot contain the anchor is reported as None, never guessed.
        assert_eq!(dev_spike_dir_from_exe(Path::new("/nonexistent/bin/harness")), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn stat_path_reports_size_mtime_and_sha256_of_a_real_file() {
        let dir = std::env::temp_dir().join(format!("maestro-stat-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("probe.bin");
        std::fs::write(&file, b"abc").unwrap();

        let stat = stat_path(file.to_string_lossy().to_string()).unwrap();
        assert!(stat.exists && stat.is_file && !stat.is_dir);
        assert_eq!(stat.size_bytes, Some(3));
        assert_eq!(
            stat.sha256.as_deref(),
            Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
        );
        assert!(stat.modified_unix_ms.unwrap_or(0) > 0);

        let missing = stat_path(dir.join("absent").to_string_lossy().to_string()).unwrap();
        assert!(!missing.exists);
        assert_eq!(missing.size_bytes, None);
        assert_eq!(missing.sha256, None);
        assert!(missing.hash_note.unwrap_or_default().contains("does not exist"));

        let dir_stat = stat_path(dir.to_string_lossy().to_string()).unwrap();
        assert!(dir_stat.exists && dir_stat.is_dir && !dir_stat.is_file);
        assert_eq!(dir_stat.size_bytes, None);

        assert!(stat_path("relative".to_string()).unwrap_err().starts_with("STAT_INVALID_PATH"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
