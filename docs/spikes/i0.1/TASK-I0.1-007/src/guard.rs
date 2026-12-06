//! Path guard for the Workspace boundary (AC-02 / TC-036 / TC-030).
//!
//! `evaluate` is the single decision point used by every worktree operation:
//! it rejects dangerous requests **before git is ever spawned**. Rejection
//! classes (frozen error codes):
//!
//! - `GUARD_UNC_PATH_REJECTED`          `\\server\share` / `//?/UNC` forms
//! - `GUARD_TRAVERSAL_REJECTED`         any `..` component
//! - `GUARD_VOLUME_ESCAPE_REJECTED`     request on a different drive volume
//! - `GUARD_DOT_GIT_INTERNAL_REJECTED`  any path inside a `.git` directory
//! - `GUARD_OUTSIDE_ROOT_REJECTED`      not (component-wise) under the guard root
//! - `GUARD_SYMLINK_ESCAPE_REJECTED`    path (or an ancestor) resolves via a
//!   symlink outside the root, or cannot be resolved at all (broken link)
//! - `GUARD_EXISTING_NON_EMPTY_DIR_REJECTED` target dir already holds content
//!
//! UNC and cross-volume requests are **constructed but never accessed** — the
//! string checks run before any filesystem call (plan risk R-4).

use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rejection {
    pub code: &'static str,
    pub detail: String,
}

fn components_lower(path: &Path) -> Vec<String> {
    path.components()
        .map(|c| c.as_os_str().to_string_lossy().to_lowercase())
        .collect()
}

/// True when the request string is a UNC path (`\\server\share` or `//…`).
/// Pure string logic; the path is never opened.
pub fn is_unc_path(request: &Path) -> bool {
    let text = request.to_string_lossy();
    text.starts_with(r"\\") || text.starts_with("//")
}

/// True when any component is `..`.
pub fn has_traversal(request: &Path) -> bool {
    components_lower(request).iter().any(|c| c == "..")
}

/// True when the request drive prefix differs from the root's drive prefix.
/// Requests without a drive (relative) are rejected by the caller as
/// outside-root, not here.
pub fn crosses_volume(request: &Path, root: &Path) -> bool {
    let (req_drive, _req_rest) = split(request);
    let (root_drive, _) = split(root);
    !req_drive.is_empty() && !root_drive.is_empty() && req_drive != root_drive
}

fn split(path: &Path) -> (String, String) {
    let text = path.to_string_lossy().into_owned();
    let bytes = text.as_bytes();
    if bytes.len() >= 2 && bytes[1] == b':' {
        (text[..2].to_lowercase(), text[2..].to_string())
    } else {
        (String::new(), text)
    }
}

/// True when any component names a `.git` directory entry.
pub fn inside_dot_git(request: &Path) -> bool {
    components_lower(request).iter().any(|c| c == ".git")
}

/// Component-wise containment: is `request` inside `root` (case-insensitive)?
pub fn is_under_root(request: &Path, root: &Path) -> bool {
    let req = components_lower(request);
    let base = components_lower(root);
    req.len() > base.len() && req.starts_with(&base)
}

/// Two managed paths are disjoint when neither is a prefix of the other
/// (canonicalized, case-insensitive). Equal paths are also not disjoint.
pub fn paths_are_disjoint(a: &Path, b: &Path) -> bool {
    let ca = components_lower(a);
    let cb = components_lower(b);
    !(ca.starts_with(&cb) || cb.starts_with(&ca))
}

fn dir_is_non_empty(path: &Path) -> bool {
    path.is_dir() && std::fs::read_dir(path).is_ok_and(|mut it| it.next().is_some())
}

/// Does `path` or any ancestor between root and path resolve through a
/// symlink that escapes (or cannot be resolved within) `root`?
fn symlink_escapes_root(path: &Path, root: &Path) -> bool {
    let root_canon = match root.canonicalize() {
        Ok(c) => c,
        Err(_) => return true,
    };
    // Walk from root down to path; also test the full path itself.
    let mut probe = root.to_path_buf();
    let suffix: Vec<std::ffi::OsString> = path
        .components()
        .skip(components_lower(root).len())
        .map(|c| c.as_os_str().to_os_string())
        .collect();
    for part in &suffix {
        probe.push(part);
        if std::fs::symlink_metadata(&probe)
            .map(|m| m.file_type().is_symlink())
            .unwrap_or(false)
        {
            // Any symlink on the way is resolved and must stay inside root.
            match probe.canonicalize() {
                Ok(target) => {
                    if !is_under_root(&target, &root_canon) {
                        return true;
                    }
                }
                Err(_) => return true, // broken link: unresolvable, reject
            }
        }
    }
    if path.is_dir() || path.exists() {
        // Final containment check after resolution.
        if let Ok(resolved) = path.canonicalize() {
            return !is_under_root(&resolved, &root_canon);
        }
        return true;
    }
    false
}

/// The single guard decision. `Ok` returns the normalized absolute path the
/// operation may proceed with; `Err` carries the frozen error code. UNC,
/// cross-volume and `..` requests are rejected before any filesystem access.
pub fn evaluate(request: &Path, root: &Path) -> Result<PathBuf, Rejection> {
    // 1. UNC — string check only, never touch the path.
    if is_unc_path(request) {
        return Err(Rejection {
            code: "GUARD_UNC_PATH_REJECTED",
            detail: "UNC paths are never accepted as workspace paths".to_string(),
        });
    }
    // 2. `..` traversal — string check only.
    if has_traversal(request) {
        return Err(Rejection {
            code: "GUARD_TRAVERSAL_REJECTED",
            detail: "path traversal via '..' is rejected".to_string(),
        });
    }
    // 3. Cross-volume — string check only.
    if crosses_volume(request, root) {
        return Err(Rejection {
            code: "GUARD_VOLUME_ESCAPE_REJECTED",
            detail: "request targets another drive volume than the guard root"
                .to_string(),
        });
    }
    // 4. `.git` internals — component check only.
    if inside_dot_git(request) {
        return Err(Rejection {
            code: "GUARD_DOT_GIT_INTERNAL_REJECTED",
            detail: "paths inside a .git directory are never accepted".to_string(),
        });
    }
    // From here on the request is a well-formed in-root candidate.
    if !is_under_root(request, root) {
        return Err(Rejection {
            code: "GUARD_OUTSIDE_ROOT_REJECTED",
            detail: "request is outside the guard root".to_string(),
        });
    }
    // 5. Symlink escape (requires resolving the real filesystem).
    if symlink_escapes_root(request, root) {
        return Err(Rejection {
            code: "GUARD_SYMLINK_ESCAPE_REJECTED",
            detail: "path resolves through a symlink outside the guard root (or is unresolvable)"
                .to_string(),
        });
    }
    // 6. Existing non-empty directory.
    if dir_is_non_empty(request) {
        return Err(Rejection {
            code: "GUARD_EXISTING_NON_EMPTY_DIR_REJECTED",
            detail: "target directory already exists and is not empty".to_string(),
        });
    }
    Ok(request.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root() -> PathBuf {
        PathBuf::from(r"C:\tmp\maestro-i0.1-007-root")
    }

    // ── pure string checks (no filesystem access at all) ────────────────────

    #[test]
    fn unc_requests_are_detected_before_any_fs_access() {
        assert!(is_unc_path(Path::new(r"\\server\share\wt")));
        assert!(is_unc_path(Path::new(r"\\?\C:\wt")));
        assert!(is_unc_path(Path::new("//server/share/wt")));
        assert!(!is_unc_path(Path::new(r"C:\wt")));
        assert!(!is_unc_path(Path::new("wt")));
        // evaluate must reject with the frozen code and never touch disk.
        let err = evaluate(Path::new(r"\\server\share\wt"), &root()).unwrap_err();
        assert_eq!(err.code, "GUARD_UNC_PATH_REJECTED");
    }

    #[test]
    fn traversal_requests_are_detected_as_components() {
        assert!(has_traversal(Path::new(r"C:\tmp\..\escaped")));
        assert!(has_traversal(Path::new(r"C:\tmp\a\..\b")));
        assert!(!has_traversal(Path::new(r"C:\tmp\wt-a")));
        assert!(has_traversal(Path::new("aa/..")));
        // A component that merely contains dots is not a traversal.
        assert!(!has_traversal(Path::new("a..b")));
        let err = evaluate(Path::new(r"C:\tmp\..\escaped"), &root()).unwrap_err();
        assert_eq!(err.code, "GUARD_TRAVERSAL_REJECTED");
    }

    #[test]
    fn cross_volume_requests_are_detected_by_drive_prefix() {
        assert!(crosses_volume(Path::new(r"D:\escape"), Path::new(r"C:\tmp\root")));
        assert!(crosses_volume(Path::new(r"d:\escape"), Path::new(r"C:\tmp\root")));
        assert!(!crosses_volume(Path::new(r"C:\tmp\root\wt"), Path::new(r"C:\tmp\root")));
        assert!(!crosses_volume(Path::new("relative"), Path::new(r"C:\tmp\root")));
        let err = evaluate(Path::new(r"D:\escape"), &root()).unwrap_err();
        assert_eq!(err.code, "GUARD_VOLUME_ESCAPE_REJECTED");
    }

    #[test]
    fn dotgit_internal_paths_are_rejected() {
        assert!(inside_dot_git(Path::new(r"C:\repo\.git\modules\wt")));
        assert!(inside_dot_git(Path::new(r"C:\repo\.GIT\hooks")));
        assert!(!inside_dot_git(Path::new(r"C:\repo\.github\wt")));
        assert!(!inside_dot_git(Path::new(r"C:\repo\gitmodules\wt")));
        let err = evaluate(Path::new(r"C:\tmp\maestro-i0.1-007-root\.git\wt"), &root()).unwrap_err();
        assert_eq!(err.code, "GUARD_DOT_GIT_INTERNAL_REJECTED");
    }

    #[test]
    fn outside_root_requests_are_rejected() {
        assert!(is_under_root(Path::new(r"C:\tmp\maestro-i0.1-007-root\wt-a"), &root()));
        assert!(!is_under_root(Path::new(r"C:\tmp\other\wt"), &root()));
        assert!(!is_under_root(Path::new(r"C:\tmp\maestro-i0.1-007-root"), &root()));
        // Case-insensitive on Windows.
        assert!(is_under_root(Path::new(r"c:\TMP\MAESTRO-I0.1-007-ROOT\WT"), &root()));
        // A sibling directory with a longer name is not "inside" the root.
        assert!(!is_under_root(Path::new(r"C:\tmp\maestro-i0.1-007-root2\wt"), &root()));
        let err = evaluate(Path::new(r"C:\tmp\other\wt"), &root()).unwrap_err();
        assert_eq!(err.code, "GUARD_OUTSIDE_ROOT_REJECTED");
    }

    #[test]
    fn disjoint_paths_never_overlap_as_prefixes() {
        let a = Path::new(r"C:\tmp\root\wt-a");
        let b = Path::new(r"C:\tmp\root\wt-b");
        assert!(paths_are_disjoint(a, b));
        // A worktree nested inside another is not disjoint.
        assert!(!paths_are_disjoint(a, Path::new(r"C:\tmp\root\wt-a\nested")));
        // Identical paths are not disjoint.
        assert!(!paths_are_disjoint(a, a));
    }

    // ── filesystem-backed checks (real temp dirs, never UNC) ───────────────

    #[test]
    fn existing_non_empty_dir_is_rejected() {
        let base = crate::util::temp_base();
        let ws = base.join(format!(
            "maestro-i0.1-007-guard-test-{}",
            crate::util::unique_id()
        ));
        std::fs::create_dir_all(ws.join("blocked")).expect("create ws");
        std::fs::write(ws.join("blocked").join("occupied.txt"), b"x").expect("write");
        let err = evaluate(&ws.join("blocked"), &ws).unwrap_err();
        assert_eq!(err.code, "GUARD_EXISTING_NON_EMPTY_DIR_REJECTED");
        // An empty existing directory is fine.
        std::fs::create_dir_all(ws.join("empty")).expect("create empty");
        assert!(evaluate(&ws.join("empty"), &ws).is_ok());
        let _ = std::fs::remove_dir_all(&ws);
    }

    #[test]
    fn reparse_point_escape_is_rejected_when_creatable() {
        // Directory symlinks need a privilege this account may not hold; a
        // junction does not. Either way, if a reparse point can be created it
        // must be rejected by the guard.
        let base = crate::util::temp_base();
        let ws = base.join(format!(
            "maestro-i0.1-007-guard-test-{}",
            crate::util::unique_id()
        ));
        let outside = base.join(format!(
            "maestro-i0.1-007-guard-outside-{}",
            crate::util::unique_id()
        ));
        std::fs::create_dir_all(&ws).expect("ws");
        std::fs::create_dir_all(&outside).expect("outside");
        let link = ws.join("lnk-out");
        let created = std::os::windows::fs::symlink_dir(&outside, &link).is_ok()
            || crate::verify::make_junction(&link, &outside);
        if created {
            let err = evaluate(&link, &ws).unwrap_err();
            assert_eq!(err.code, "GUARD_SYMLINK_ESCAPE_REJECTED");
        } else {
            // Neither symlink nor junction creation is available on this
            // account/filesystem: the reparse-point escape cannot be built,
            // so only record the skip (a fresh in-root path is legitimately
            // accepted; there is nothing dishonest to assert).
            eprintln!("SKIP junction/symlink creation unavailable (privilege or filesystem)");
        }
        let _ = std::fs::remove_dir_all(&ws);
        let _ = std::fs::remove_dir_all(&outside);
    }

    #[test]
    fn plain_in_root_worktree_path_is_allowed() {
        let base = crate::util::temp_base();
        let ws = base.join(format!(
            "maestro-i0.1-007-guard-test-{}",
            crate::util::unique_id()
        ));
        std::fs::create_dir_all(&ws).expect("ws");
        assert!(evaluate(&ws.join("wt-a"), &ws).is_ok());
        let _ = std::fs::remove_dir_all(&ws);
    }
}
