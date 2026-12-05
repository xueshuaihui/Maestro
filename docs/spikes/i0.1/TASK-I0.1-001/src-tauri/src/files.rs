//! Files the Harness reads: scenario manifests, the platform matrix and the ADR.
//!
//! Resolution order:
//!  1. the app resource directory (bundle: `Contents/Resources/...`);
//!  2. the spike directory captured at compile time (dev / `cargo run`).
//!
//! Nothing else on disk is probed, and every miss is an explicit
//! `MANIFEST_NOT_FOUND` error rather than an empty string.

use std::path::PathBuf;

use tauri::{AppHandle, Manager};

pub const MANIFEST_MAX_BYTES: u64 = 2 * 1024 * 1024;
pub const PLATFORM_MATRIX: &str = "adr/platform-behavior-matrix.yaml";
pub const ADR_PATH: &str = "adr/ADR-SPIKE-001-desktop-shell-platform.md";

#[derive(serde::Serialize)]
pub struct LogBundle {
    pub path: String,
    pub lines: Vec<String>,
}

fn candidates(app: &AppHandle, rel: &str) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    if let Ok(dir) = app.path().resource_dir() {
        paths.push(dir.join(rel));
    }
    let dev = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join(rel);
    paths.push(dev);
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
}
