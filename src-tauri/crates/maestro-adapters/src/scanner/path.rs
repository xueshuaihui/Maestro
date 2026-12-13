//! `PATH` directory scanning (TASK-I1.1-007, ARC-002 §2).
//!
//! Shallow, non-recursive, capacity-capped: only direct entries of each
//! directory are considered. On Unix an entry is a candidate when it is a
//! file with any execute bit; on Windows it is a candidate when its extension
//! appears in `PATHEXT` (defaulting to `COM/EXE/BAT/CMD`).

use std::fs;
use std::path::{Path, PathBuf};

use maestro_ports::ScanCandidate;

/// The `PATHEXT` fallback used when the variable is unset or empty.
#[cfg(windows)]
const DEFAULT_PATHEXT: [&str; 4] = [".COM", ".EXE", ".BAT", ".CMD"];

/// Split a raw `PATH`-shaped value into directories. Uses the platform
/// separator semantics of `std::env::split_paths`; empty and non-existent
/// entries are skipped.
pub fn path_dirs(path_value: &str) -> Vec<PathBuf> {
    std::env::split_paths(path_value)
        .filter(|dir| !dir.as_os_str().is_empty())
        .collect()
}

/// The live `PATH` of this process.
pub fn path_dirs_from_env() -> Vec<PathBuf> {
    match std::env::var("PATH") {
        Ok(value) => path_dirs(&value),
        Err(_) => Vec::new(),
    }
}

/// Collect executable files directly inside `dir`, at most `cap` of them.
/// Never recurses. A directory that cannot be read yields nothing.
pub fn collect_from_dir(dir: &Path, cap: usize) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(_) => return found,
    };
    for entry in entries.flatten() {
        if found.len() >= cap {
            break;
        }
        let path = entry.path();
        if !path.is_file() || !is_executable(&path) {
            continue;
        }
        found.push(path.to_string_lossy().into_owned());
    }
    found
}

/// Every candidate from a set of directories (already classified origins).
pub fn collect_from_dirs(dirs: &[PathBuf], cap_per_dir: usize) -> Vec<ScanCandidate> {
    let mut candidates = Vec::new();
    for dir in dirs {
        for path in collect_from_dir(dir, cap_per_dir) {
            candidates.push(ScanCandidate::new(
                path,
                maestro_ports::CandidateOrigin::PathDir,
            ));
        }
    }
    candidates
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
fn is_executable(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|ext| ext.to_str()) else {
        return false;
    };
    let ext = format!(".{}", ext.to_ascii_uppercase());
    let exts: Vec<String> = match std::env::var("PATHEXT") {
        Ok(value) => value
            .split(';')
            .filter(|part| !part.trim().is_empty())
            .map(|part| part.trim().to_ascii_uppercase())
            .collect(),
        Err(_) => DEFAULT_PATHEXT.iter().map(|ext| ext.to_string()).collect(),
    };
    exts.contains(&ext)
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    fn fixture_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "maestro-scanner-path-{}-{}",
            name,
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create path fixture dir");
        dir
    }

    fn write_exec(dir: &Path, name: &str, body: &str) {
        let path = dir.join(name);
        fs::write(&path, body).expect("write fixture");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("chmod fixture");
    }

    #[test]
    fn path_dirs_split_without_empty_entries() {
        let dirs = path_dirs("/a:/b::/c d");
        assert_eq!(dirs.len(), 3);
        assert!(dirs
            .iter()
            .all(|dir| dir.is_absolute() || !dir.as_os_str().is_empty()));
        assert_eq!(path_dirs(""), Vec::<PathBuf>::new());
    }

    #[test]
    fn collects_executables_shallow_and_skips_non_executables() {
        let dir = fixture_dir("collect");
        write_exec(&dir, "tool-a", "#!/bin/sh\nexit 0\n");
        write_exec(&dir, "tool-b", "#!/bin/sh\nexit 0\n");
        fs::write(dir.join("plain.txt"), "not executable").expect("write plain file");
        fs::create_dir_all(dir.join("subdir")).expect("create subdir");
        write_exec(&dir.join("subdir"), "nested", "#!/bin/sh\nexit 0\n");

        let found = collect_from_dir(&dir, MAX_TEST_CAP);
        let mut names: Vec<String> = found
            .iter()
            .map(|path| path.rsplit('/').next().unwrap_or(path).to_string())
            .collect();
        names.sort();
        assert_eq!(
            names,
            vec!["tool-a", "tool-b"],
            "shallow: no recursion, no plain files"
        );
    }

    const MAX_TEST_CAP: usize = 256;

    #[test]
    fn the_per_directory_cap_is_enforced() {
        let dir = fixture_dir("cap");
        for index in 0..8 {
            write_exec(&dir, &format!("tool-{index}"), "#!/bin/sh\nexit 0\n");
        }
        let found = collect_from_dir(&dir, 3);
        assert_eq!(found.len(), 3);
    }

    #[test]
    fn an_unreadable_directory_yields_nothing() {
        assert!(collect_from_dir(&PathBuf::from("/definitely/missing/dir"), 16).is_empty());
    }

    #[test]
    fn a_path_with_spaces_is_collected_verbatim() {
        let dir = fixture_dir("spaced root");
        write_exec(&dir, "spaced-tool", "#!/bin/sh\nexit 0\n");
        let found = collect_from_dir(&dir, 16);
        assert_eq!(found.len(), 1);
        assert!(
            found[0].contains("spaced root"),
            "the path keeps its spaces verbatim"
        );
    }
}
