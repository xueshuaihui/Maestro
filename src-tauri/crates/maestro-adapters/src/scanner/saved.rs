//! Caller-supplied saved / manual paths (TASK-I1.1-007, ARC-002 §2).
//!
//! A saved path is included only when it names an existing, executable file;
//! everything else (empty, relative, missing, not a file, not executable) is
//! skipped so a stale saved entry can never turn into a bogus probe. Paths are
//! taken verbatim — spaces and quotes are data, never shell syntax.

use std::fs;
use std::path::Path;

use maestro_ports::{CandidateOrigin, ScanCandidate};

/// Collect the valid saved paths as candidates, in input order.
pub fn collect(saved_paths: &[String]) -> Vec<ScanCandidate> {
    let mut candidates = Vec::new();
    for raw in saved_paths {
        let trimmed = raw.trim();
        if trimmed.is_empty() || !is_absolute_path(trimmed) {
            continue;
        }
        let path = Path::new(trimmed);
        if !path.is_file() || !is_executable(path) {
            continue;
        }
        candidates.push(ScanCandidate::new(trimmed, CandidateOrigin::SavedPath));
    }
    candidates
}

fn is_absolute_path(path: &str) -> bool {
    Path::new(path).is_absolute()
}

#[cfg(unix)]
fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    match fs::metadata(path) {
        Ok(metadata) => metadata.permissions().mode() & 0o111 != 0,
        Err(_) => false,
    }
}

#[cfg(windows)]
fn is_executable(_path: &Path) -> bool {
    true
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;

    fn fixture_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "maestro-scanner-saved-{}-{}",
            name,
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create saved fixture dir");
        dir
    }

    #[test]
    fn existing_executables_become_saved_candidates() {
        let dir = fixture_dir("valid");
        let path = dir.join("my-cli");
        fs::write(&path, "#!/bin/sh\nexit 0\n").expect("write fixture");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("chmod fixture");

        let candidates = collect(&[path.to_string_lossy().into_owned()]);
        assert_eq!(candidates.len(), 1);
        assert_eq!(candidates[0].origin, CandidateOrigin::SavedPath);
        assert_eq!(candidates[0].path, path.to_string_lossy());
    }

    #[test]
    fn missing_relative_and_non_executable_paths_are_skipped() {
        let dir = fixture_dir("invalid");
        let not_exec = dir.join("noexec");
        fs::write(&not_exec, "plain").expect("write fixture");

        let candidates = collect(&[
            "  ".to_string(),
            "relative/tool".to_string(),
            "/definitely/missing/tool".to_string(),
            not_exec.to_string_lossy().into_owned(),
        ]);
        assert!(candidates.is_empty());
    }

    #[test]
    fn a_saved_path_with_spaces_and_quotes_is_taken_verbatim() {
        let dir = fixture_dir("maestro 007 'spaced'");
        let path = dir.join("claude");
        fs::write(&path, "#!/bin/sh\nexit 0\n").expect("write fixture");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("chmod fixture");

        let candidates = collect(&[path.to_string_lossy().into_owned()]);
        assert_eq!(candidates.len(), 1);
        assert!(candidates[0].path.contains("maestro 007 'spaced'"));
    }
}
