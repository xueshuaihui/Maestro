//! Persisted run metadata and the verifier-driven evidence bundle.
//!
//! DOC-044 §9 item 6 requires the Harness to *save* screenshots/recordings and
//! verification metadata references. Results used to live only in React state.
//!
//! Two commands implement that honestly:
//!  - `record_run_metadata` writes one JSON file per run under
//!    `<app data dir>/runs/` (atomic tmp+rename), so the metadata survives a
//!    window reload or a crash;
//!  - `export_evidence_bundle` writes `run-metadata.json` into a directory the
//!    verifier picked and copies the screenshots/recordings the verifier
//!    selected into `evidence/` inside it.
//!
//! The Harness never captures screenshots or recordings itself: it has no such
//! capability, and this module only copies files that already exist and were
//! chosen in a native file picker. Everything it cannot copy is reported in
//! `skipped` instead of disappearing.

use std::fs;
use std::path::{Path, PathBuf};

use tauri::AppHandle;

pub const RUNS_DIR: &str = "runs";
pub const METADATA_FILE: &str = "run-metadata.json";
pub const EVIDENCE_SUBDIR: &str = "evidence";
pub const METADATA_MAX_BYTES: u64 = 512 * 1024;
pub const ARTIFACT_MAX_BYTES: u64 = 512 * 1024 * 1024;
pub const MAX_ARTIFACTS: usize = 32;
pub const ARTIFACT_EXTENSIONS: [&str; 10] = [
    "png", "jpg", "jpeg", "gif", "heic", "mov", "mp4", "m4v", "txt", "log",
];

#[derive(Debug, Clone, serde::Deserialize)]
pub struct ExportRequest {
    pub metadata_json: String,
    pub artifacts: Vec<String>,
    pub destination: String,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct CopiedArtifact {
    pub source: String,
    pub target: String,
    pub bytes: u64,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct ExportReport {
    pub destination: String,
    pub metadata_path: String,
    pub metadata_bytes: usize,
    pub copied: Vec<CopiedArtifact>,
    /// Files that were not copied, with the reason. Never silent.
    pub skipped: Vec<String>,
    pub note: String,
}

fn validate_metadata_json(payload: &str) -> Result<serde_json::Value, String> {
    if payload.len() as u64 > METADATA_MAX_BYTES {
        return Err(format!("RUN_METADATA_TOO_LARGE: {} bytes", payload.len()));
    }
    let value: serde_json::Value =
        serde_json::from_str(payload).map_err(|e| format!("RUN_METADATA_INVALID_JSON: {e}"))?;
    if !value.is_object() {
        return Err("RUN_METADATA_NOT_AN_OBJECT".to_string());
    }
    Ok(value)
}

pub fn write_run_metadata(data_dir: &Path, payload: &str) -> Result<PathBuf, String> {
    // Parse first: a malformed record must fail loudly, never half-write.
    validate_metadata_json(payload)?;
    let runs = data_dir.join(RUNS_DIR);
    fs::create_dir_all(&runs).map_err(|e| format!("RUN_METADATA_DIR_FAILED: {} ({e})", runs.display()))?;
    let stamp = crate::daemon::now_ms();
    let path = runs.join(format!("run-{}-{}.json", stamp, std::process::id()));
    let tmp = runs.join(format!(".run-{}-{}.tmp", stamp, std::process::id()));
    fs::write(&tmp, payload.as_bytes()).map_err(|e| format!("RUN_METADATA_WRITE_FAILED: {e}"))?;
    crate::platform::replace_atomic(&tmp, &path).map_err(|e| format!("RUN_METADATA_WRITE_FAILED: {e}"))?;
    Ok(path)
}

fn unique_target(dir: &Path, file_name: &str) -> PathBuf {
    let mut candidate = dir.join(file_name);
    if !candidate.exists() {
        return candidate;
    }
    let stem = Path::new(file_name)
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "artifact".to_string());
    let extension = Path::new(file_name)
        .extension()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    for index in 1..1000 {
        let name = if extension.is_empty() {
            format!("{stem}-{index}")
        } else {
            format!("{stem}-{index}.{extension}")
        };
        candidate = dir.join(name);
        if !candidate.exists() {
            return candidate;
        }
    }
    candidate
}

pub fn export_bundle(request: &ExportRequest) -> Result<ExportReport, String> {
    let destination = PathBuf::from(request.destination.trim());
    if !destination.is_absolute() {
        return Err(format!(
            "EXPORT_DESTINATION_INVALID: '{}' must be an absolute directory",
            request.destination
        ));
    }
    let destination = destination
        .canonicalize()
        .map_err(|e| format!("EXPORT_DESTINATION_INVALID: {} ({e})", destination.display()))?;
    if !destination.is_dir() {
        return Err(format!("EXPORT_DESTINATION_INVALID: {} is not a directory", destination.display()));
    }

    validate_metadata_json(&request.metadata_json)?;

    if request.artifacts.len() > MAX_ARTIFACTS {
        return Err(format!(
            "EXPORT_TOO_MANY_ARTIFACTS: {} (limit {MAX_ARTIFACTS})",
            request.artifacts.len()
        ));
    }

    let evidence_dir = destination.join(EVIDENCE_SUBDIR);
    fs::create_dir_all(&evidence_dir)
        .map_err(|e| format!("EXPORT_EVIDENCE_DIR_FAILED: {} ({e})", evidence_dir.display()))?;

    let metadata_path = destination.join(METADATA_FILE);
    fs::write(&metadata_path, request.metadata_json.as_bytes())
        .map_err(|e| format!("EXPORT_METADATA_WRITE_FAILED: {} ({e})", metadata_path.display()))?;

    let mut copied = Vec::new();
    let mut skipped = Vec::new();
    for raw in &request.artifacts {
        let source = PathBuf::from(raw.trim());
        if !source.is_absolute() {
            skipped.push(format!("{raw}: not an absolute path"));
            continue;
        }
        let source = match source.canonicalize() {
            Ok(path) => path,
            Err(e) => {
                skipped.push(format!("{raw}: cannot resolve ({e})"));
                continue;
            }
        };
        if !source.is_file() {
            skipped.push(format!("{raw}: not a regular file"));
            continue;
        }
        let extension = source
            .extension()
            .map(|value| value.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        if !ARTIFACT_EXTENSIONS.contains(&extension.as_str()) {
            skipped.push(format!("{raw}: extension '{extension}' is not an accepted evidence type"));
            continue;
        }
        let meta = match fs::metadata(&source) {
            Ok(meta) => meta,
            Err(e) => {
                skipped.push(format!("{raw}: cannot stat ({e})"));
                continue;
            }
        };
        if meta.len() > ARTIFACT_MAX_BYTES {
            skipped.push(format!("{raw}: {} bytes exceeds the {ARTIFACT_MAX_BYTES} byte limit", meta.len()));
            continue;
        }
        let file_name = source
            .file_name()
            .map(|value| value.to_string_lossy().to_string())
            .unwrap_or_else(|| "artifact".to_string());
        let target = unique_target(&evidence_dir, &file_name);
        match fs::copy(&source, &target) {
            Ok(bytes) => copied.push(CopiedArtifact {
                source: source.to_string_lossy().to_string(),
                target: target.to_string_lossy().to_string(),
                bytes,
            }),
            Err(e) => skipped.push(format!("{raw}: copy failed ({e})")),
        }
    }

    Ok(ExportReport {
        destination: destination.to_string_lossy().to_string(),
        metadata_path: metadata_path.to_string_lossy().to_string(),
        metadata_bytes: request.metadata_json.len(),
        copied,
        skipped,
        note: "the harness did not capture these files; they were supplied by the verifier through the native file picker".to_string(),
    })
}

#[tauri::command]
pub fn record_run_metadata(app: AppHandle, payload: String) -> Result<String, String> {
    let data_dir = crate::build_info::data_dir(&app);
    write_run_metadata(&data_dir, &payload).map(|path| path.to_string_lossy().to_string())
}

#[tauri::command]
pub fn export_evidence_bundle(request: ExportRequest) -> Result<ExportReport, String> {
    export_bundle(&request)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("maestro-evidence-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_file(path: &Path, bytes: &[u8]) {
        let mut file = fs::File::create(path).unwrap();
        file.write_all(bytes).unwrap();
    }

    #[test]
    fn run_metadata_is_persisted_under_the_data_dir() {
        let dir = temp_dir("run");
        let payload = r#"{"scenario_id":"CLIENT-TASK-I0.1-001-01","status":"HARNESS_OBSERVED"}"#;
        let path = write_run_metadata(&dir, payload).unwrap();
        assert!(path.starts_with(dir.join(RUNS_DIR)), "{}", path.display());
        assert!(path.extension().map(|e| e == "json").unwrap_or(false));
        let read_back = fs::read_to_string(&path).unwrap();
        assert_eq!(read_back, payload);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn malformed_or_oversized_metadata_is_refused_and_nothing_is_written() {
        let dir = temp_dir("run-bad");
        assert!(write_run_metadata(&dir, "{not json").unwrap_err().starts_with("RUN_METADATA_INVALID_JSON"));
        assert!(write_run_metadata(&dir, "[]").unwrap_err().starts_with("RUN_METADATA_NOT_AN_OBJECT"));
        assert!(!dir.join(RUNS_DIR).join("run.json").exists());
        let huge = format!("{{\"x\":\"{}\"}}", "a".repeat((METADATA_MAX_BYTES as usize) + 10));
        assert!(write_run_metadata(&dir, &huge).unwrap_err().starts_with("RUN_METADATA_TOO_LARGE"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn export_writes_metadata_and_copies_verifier_supplied_files() {
        let dir = temp_dir("export");
        let source_dir = temp_dir("export-src");
        let shot = source_dir.join("01-window.png");
        let clip = source_dir.join("02-tray.mov");
        write_file(&shot, b"png-bytes");
        write_file(&clip, b"mov-bytes");

        let request = ExportRequest {
            metadata_json: r#"{"schema":"maestro.spike.harness.run-metadata/1","runs":[]}"#.to_string(),
            artifacts: vec![
                shot.to_string_lossy().to_string(),
                clip.to_string_lossy().to_string(),
            ],
            destination: dir.to_string_lossy().to_string(),
        };
        let report = export_bundle(&request).unwrap();
        assert_eq!(report.copied.len(), 2);
        assert!(report.skipped.is_empty());
        assert!(Path::new(&report.metadata_path).is_file());
        assert_eq!(fs::read(Path::new(&report.metadata_path)).unwrap().len(), request.metadata_json.len());
        let canonical_dest = Path::new(&report.destination).to_path_buf();
        for copied in &report.copied {
            assert!(Path::new(&copied.target).starts_with(canonical_dest.join(EVIDENCE_SUBDIR)));
            assert!(Path::new(&copied.target).is_file());
        }
        assert!(report.note.contains("did not capture"));

        // Exporting again must not overwrite the first copy.
        let again = export_bundle(&request).unwrap();
        assert_ne!(again.copied[0].target, report.copied[0].target);
        let _ = fs::remove_dir_all(&dir);
        let _ = fs::remove_dir_all(&source_dir);
    }

    #[test]
    fn export_refuses_bad_destinations_and_reports_unusable_artifacts() {
        let dir = temp_dir("export-bad");
        let relative = ExportRequest {
            metadata_json: "{}".to_string(),
            artifacts: vec![],
            destination: "relative/path".to_string(),
        };
        assert!(export_bundle(&relative).unwrap_err().starts_with("EXPORT_DESTINATION_INVALID"));

        let bad_json = ExportRequest {
            metadata_json: "not json".to_string(),
            artifacts: vec![],
            destination: dir.to_string_lossy().to_string(),
        };
        assert!(export_bundle(&bad_json).unwrap_err().starts_with("RUN_METADATA_INVALID_JSON"));

        let pdf = dir.join("notes.pdf");
        write_file(&pdf, b"%PDF-1.4");
        let missing_shot = dir.join("no-such-shot.png");
        let missing = ExportRequest {
            metadata_json: "{}".to_string(),
            artifacts: vec![
                missing_shot.to_string_lossy().to_string(),
                "relative.png".to_string(),
                pdf.to_string_lossy().to_string(),
            ],
            destination: dir.to_string_lossy().to_string(),
        };
        let report = export_bundle(&missing).unwrap();
        assert!(report.copied.is_empty());
        assert_eq!(report.skipped.len(), 3);
        assert!(report.skipped.iter().any(|s| s.contains("cannot resolve")));
        assert!(report.skipped.iter().any(|s| s.contains("not an absolute path")));
        assert!(report.skipped.iter().any(|s| s.contains("not an accepted evidence type")));
        let _ = fs::remove_dir_all(&dir);
    }
}
