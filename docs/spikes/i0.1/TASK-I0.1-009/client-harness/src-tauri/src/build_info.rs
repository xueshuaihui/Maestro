//! Build identity of the running binary.
//!
//! Values come from build time (`build.rs` embeds the git SHA and a UTC build
//! stamp) and from the live process (bundle path, app-data dir). Nothing here
//! is derived from the frontend, so the UI cannot invent a version.

use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};

pub const PRODUCT_NAME: &str = "Maestro Spike Harness I0.1-009";
pub const BUNDLE_ID: &str = crate::platform::BUNDLE_ID;
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const GIT_SHA: &str = env!("MAESTRO_GIT_SHA");
pub const BUILT_AT_UTC: &str = env!("MAESTRO_BUILD_TIME");

#[derive(Debug, Clone, Serialize)]
pub struct BuildInfo {
    pub version: String,
    pub git_sha: String,
    pub git_sha_short: String,
    pub bundle_id: String,
    pub built_at_utc: String,
    pub app_path: Option<String>,
    /// Absolute path of the running executable (`std::env::current_exe`).
    pub executable_path: Option<String>,
    pub data_dir: String,
}

pub fn short_sha(sha: &str) -> String {
    let trimmed = sha.trim();
    if trimmed.is_empty() || trimmed == "unknown" {
        return "unknown".to_string();
    }
    trimmed.chars().take(7).collect()
}

/// Walk up from the executable until a `*.app` directory is found.
///
/// `cargo run` yields `target/debug/<bin>`, i.e. no bundle, and then the honest
/// answer is `None` rather than a guessed path.
pub fn bundle_path_from_exe(exe: &Path) -> Option<PathBuf> {
    let mut current = exe.parent()?;
    loop {
        if current.extension().map(|ext| ext == "app").unwrap_or(false) {
            return Some(current.to_path_buf());
        }
        current = current.parent()?;
    }
}

pub fn data_dir(app: &AppHandle) -> PathBuf {
    app.path()
        .app_data_dir()
        .ok()
        .or_else(|| crate::platform::app_data_dir(BUNDLE_ID))
        .unwrap_or_else(|| std::env::temp_dir().join(crate::platform::BUNDLE_ID))
}

pub fn build_info(app: &AppHandle) -> BuildInfo {
    let exe = std::env::current_exe().ok();
    let executable_path = exe
        .as_ref()
        .map(|path| path.to_string_lossy().to_string());
    let app_path = exe
        .as_ref()
        .and_then(|path| bundle_path_from_exe(path))
        .map(|path| path.to_string_lossy().to_string());
    BuildInfo {
        version: VERSION.to_string(),
        git_sha: GIT_SHA.to_string(),
        git_sha_short: short_sha(GIT_SHA),
        bundle_id: BUNDLE_ID.to_string(),
        built_at_utc: BUILT_AT_UTC.to_string(),
        app_path,
        executable_path,
        data_dir: data_dir(app).to_string_lossy().to_string(),
    }
}

/// Machine readable fingerprint printed by `--print-build-info`.
pub fn fingerprint_json() -> String {
    serde_json::json!({
        "product": PRODUCT_NAME,
        "version": VERSION,
        "git_sha": GIT_SHA,
        "git_sha_short": short_sha(GIT_SHA),
        "built_at_utc": BUILT_AT_UTC,
    })
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_sha_truncates_to_seven_and_keeps_unknown_honest() {
        assert_eq!(short_sha("3df7cd2aabbccddeeff0011223344556677889900"), "3df7cd2");
        assert_eq!(short_sha("abc123"), "abc123");
        assert_eq!(short_sha(""), "unknown");
        assert_eq!(short_sha("unknown"), "unknown");
        assert_eq!(short_sha("  3df7cd2aabb  "), "3df7cd2");
    }

    #[test]
    fn bundle_path_is_derived_from_the_executable_only_for_apps() {
        let exe = Path::new("/Applications/Maestro Spike Harness I0.1-009.app/Contents/MacOS/harness");
        assert_eq!(
            bundle_path_from_exe(exe).unwrap().to_string_lossy(),
            "/Applications/Maestro Spike Harness I0.1-009.app"
        );
        assert_eq!(bundle_path_from_exe(&std::env::temp_dir().join("target/debug/harness")), None);
    }

    #[test]
    fn embedded_identity_is_never_empty() {
        assert!(!VERSION.is_empty());
        assert!(!GIT_SHA.is_empty());
        assert!(fingerprint_json().contains("\"version\""));
    }
}
