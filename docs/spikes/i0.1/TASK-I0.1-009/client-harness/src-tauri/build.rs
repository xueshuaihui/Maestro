use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn cmd(cwd: &str, program: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(program).args(args).current_dir(cwd).output().ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if text.is_empty() {
        None
    } else {
        Some(text)
    }
}

/// Portable UTC stamp used when `date -u` (macOS/BSD) is unavailable on Windows.
/// Pure integer civil-from-days conversion; no crate and no locale dependency.
fn utc_now() -> String {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    let secs = millis.div_euclid(1000);
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    format!(
        "{year:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60
    )
}

/// A real object id, never empty and never the all-zero placeholder.
fn is_valid_sha(value: &str) -> bool {
    let trimmed = value.trim();
    (trimmed.len() == 40 || trimmed.len() == 64)
        && trimmed.bytes().all(|b| b.is_ascii_hexdigit())
        && trimmed.bytes().any(|b| b != b'0')
}

/// Walk up from `src-tauri/` to the repository root: in a worktree `.git` is a
/// *file* (`gitdir: …`), not a directory, so `src-tauri/.git/HEAD` never exists.
fn find_repo_root(start: &Path) -> Option<PathBuf> {
    start
        .ancestors()
        .find(|dir| dir.join(".git").exists())
        .map(Path::to_path_buf)
}

/// Resolve the real gitdir: a `.git/` directory for a normal clone, or the
/// `gitdir:` pointer for a linked worktree / submodule.
fn resolve_git_dir(repo_root: &Path) -> Option<PathBuf> {
    let dot_git = repo_root.join(".git");
    if dot_git.is_dir() {
        return Some(dot_git);
    }
    let text = fs::read_to_string(&dot_git).ok()?;
    let pointer = text.trim().strip_prefix("gitdir:")?.trim();
    if pointer.is_empty() {
        return None;
    }
    let path = Path::new(pointer);
    Some(if path.is_absolute() {
        path.to_path_buf()
    } else {
        repo_root.join(path)
    })
}

/// Resolve a loose ref from `<gitdir>/<ref>`, then from `packed-refs`.
/// Kept pure so the resolution can be unit tested without touching a repo.
fn sha_from_ref(
    reference: &str,
    loose_value: Option<&str>,
    packed_refs: Option<&str>,
) -> Option<String> {
    if let Some(sha) = loose_value.map(str::trim) {
        if is_valid_sha(sha) {
            return Some(sha.to_ascii_lowercase());
        }
    }
    let packed = packed_refs?;
    for line in packed.lines() {
        if line.starts_with('#') || line.starts_with('^') {
            continue;
        }
        let mut fields = line.split_whitespace();
        let (Some(sha), Some(name)) = (fields.next(), fields.next()) else {
            continue;
        };
        if name == reference && is_valid_sha(sha) {
            return Some(sha.to_ascii_lowercase());
        }
    }
    None
}

/// Read HEAD at build time. Detached HEAD stores the object id directly;
/// an attached HEAD stores `ref: refs/heads/...` which may be loose or packed.
fn sha_from_head(head_text: &str, git_dir: &Path) -> Option<String> {
    let text = head_text.trim();
    if is_valid_sha(text) {
        return Some(text.to_ascii_lowercase());
    }
    let reference = text.strip_prefix("ref: ")?.trim();
    if reference.is_empty()
        || !Path::new(reference)
            .components()
            .all(|c| matches!(c, Component::Normal(_)))
    {
        return None;
    }
    let loose = fs::read_to_string(git_dir.join(reference)).ok();
    let packed = fs::read_to_string(git_dir.join("packed-refs")).ok();
    sha_from_ref(reference, loose.as_deref(), packed.as_deref())
}

fn main() {
    println!("cargo:rerun-if-changed=tauri.conf.json");
    println!("cargo:rerun-if-changed=src");
    println!("cargo:rerun-if-changed=build.rs");

    let manifest_dir = PathBuf::from(
        std::env::var("CARGO_MANIFEST_DIR").unwrap_or_else(|_| ".".to_string()),
    );
    let repo_root = find_repo_root(&manifest_dir).unwrap_or_else(|| manifest_dir.clone());
    let git_dir = resolve_git_dir(&repo_root);

    // Watch the *real* HEAD (and its packed-refs backing store) so a new
    // commit always reruns this build script and re-bakes GIT_SHA. Watching
    // `src-tauri/.git/HEAD` silently did nothing in a linked worktree.
    println!(
        "cargo:rerun-if-changed={}",
        repo_root.join(".git").display()
    );
    if let Some(dir) = &git_dir {
        let head = dir.join("HEAD");
        println!("cargo:rerun-if-changed={}", head.display());
        // An attached HEAD keeps the same `ref: …` text across commits, so
        // watching HEAD alone is not enough: also watch the resolved ref file.
        if let Ok(head_text) = fs::read_to_string(&head) {
            if let Some(reference) = head_text.trim().strip_prefix("ref: ") {
                let loose_ref = dir.join(reference.trim());
                println!("cargo:rerun-if-changed={}", loose_ref.display());
            }
        }
        let packed = dir.join("packed-refs");
        if packed.exists() {
            println!("cargo:rerun-if-changed={}", packed.display());
        }
    }

    // The git SHA is embedded so the UI, install.ps1 and the evidence package
    // all report the same build identity. A missing/invalid SHA is a build
    // error, never "unknown": AC-04 binding must not silently go stale.
    let sha = git_dir
        .as_ref()
        .and_then(|dir| fs::read_to_string(dir.join("HEAD")).ok())
        .and_then(|head| sha_from_head(&head, git_dir.as_ref()?))
        .or_else(|| cmd(&repo_root.to_string_lossy(), "git", &["rev-parse", "HEAD"]))
        .filter(|value| is_valid_sha(value))
        .unwrap_or_else(|| {
            panic!("MAESTRO_GIT_SHA: cannot resolve a non-empty, non-zero HEAD object id")
        })
        .to_ascii_lowercase();
    println!("cargo:rustc-env=MAESTRO_GIT_SHA={sha}");

    // NOTE (nit, not a semantic change): `MAESTRO_BUILD_TIME` — surfaced to the
    // UI/evidence as `built_at_utc` — is the *commit* time (%cI of HEAD), not
    // the wall-clock time of this build. It is deterministic per commit, which
    // is why `--print-build-info` stays stable across rebuilds of the same HEAD.
    let built_at = cmd(&repo_root.to_string_lossy(), "git", &["log", "-1", "--format=%cI"])
        .or_else(|| cmd(&repo_root.to_string_lossy(), "date", &["-u", "+%Y-%m-%dT%H:%M:%SZ"]))
        .unwrap_or_else(utc_now);
    println!("cargo:rustc-env=MAESTRO_BUILD_TIME={built_at}");

    tauri_build::build();
}

#[cfg(test)]
mod tests {
    use super::{is_valid_sha, sha_from_head, sha_from_ref, utc_now};
    use std::fs;
    use std::path::PathBuf;

    #[test]
    fn stamp_is_rfc3339_utc() {
        let stamp = utc_now();
        assert_eq!(stamp.len(), 20);
        assert!(stamp.ends_with('Z'));
        assert!(stamp.chars().nth(4) == Some('-'));
    }

    #[test]
    fn rejects_empty_or_zero_sha() {
        assert!(!is_valid_sha(""));
        assert!(!is_valid_sha("0000000000000000000000000000000000000000"));
        assert!(!is_valid_sha("not-a-sha"));
        assert!(is_valid_sha("8b1d4f6a0c2e9f7b5d3a1c0e2f4b6d8a0c9e7f52"));
    }

    #[test]
    fn resolves_loose_and_packed_refs() {
        let sha = "8b1d4f6a0c2e9f7b5d3a1c0e2f4b6d8a0c9e7f52";
        assert_eq!(
            sha_from_ref("refs/heads/main", Some("  deadbeef  "), None),
            None
        );
        assert_eq!(
            sha_from_ref("refs/heads/main", Some(sha), None).as_deref(),
            Some(sha)
        );
        let packed = format!(
            "# pack-refs with: peeled fully-peeled sorted\n{sha} refs/heads/impl/TASK-I0.1-009\n"
        );
        assert_eq!(
            sha_from_ref("refs/heads/impl/TASK-I0.1-009", None, Some(&packed)).as_deref(),
            Some(sha)
        );
    }

    #[test]
    fn reads_detached_head_and_rejects_zero_head() {
        // Unique temp dir avoids parallel-test collisions; no repository needed.
        let dir = std::env::temp_dir().join(format!(
            "maestro-build-head-test-{}-{}",
            std::process::id(),
            "detached"
        ));
        let _ = fs::create_dir_all(&dir);
        let sha = "8b1d4f6a0c2e9f7b5d3a1c0e2f4b6d8a0c9e7f52";
        assert_eq!(sha_from_head(sha, &dir).as_deref(), Some(sha));
        assert_eq!(
            sha_from_head("0000000000000000000000000000000000000000", &dir),
            None
        );
        assert_eq!(sha_from_head("ref: ../../evil", &dir), None);
        let _ = fs::remove_dir_all(PathBuf::from(&dir));
    }
}
