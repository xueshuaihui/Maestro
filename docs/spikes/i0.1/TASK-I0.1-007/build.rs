//! Build metadata for `worktree-spike` (TASK-I0.1-007).
//!
//! Same contract as the TASK-I0.1-002/003 spikes: the baked git revision must
//! be the HEAD of the *build* checkout. Linked worktrees (`.git` is a file
//! containing `gitdir: ...`) are handled both by asking git and, if git is
//! unavailable, by resolving the pointer by hand. Only paths that really
//! exist are handed to `cargo:rerun-if-changed`, so a later commit forces a
//! rebuild and a fresh SHA.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=SOURCE_DATE_EPOCH");

    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default());

    let sha = git_head_sha(&manifest_dir).unwrap_or_else(|| "unknown".to_string());
    let built_at = build_time_utc();

    println!("cargo:rustc-env=WT_SPIKE_GIT_SHA={sha}");
    println!(
        "cargo:rustc-env=WT_SPIKE_GIT_SHA_SHORT={}",
        &sha[..sha.len().min(7)]
    );
    println!("cargo:rustc-env=WT_SPIKE_BUILT_AT_UTC={built_at}");
}

fn git_head_sha(dir: &Path) -> Option<String> {
    // Cargo only re-runs this script when a declared path changes, so every
    // path that carries HEAD must be registered below.
    let layout = GitLayout::resolve(dir);
    if let Some(layout) = &layout {
        layout.declare_rerun();
    }

    // Preferred: ask git itself (works for linked worktrees and packed refs).
    if let Ok(out) = Command::new("git")
        .args(["rev-parse", "HEAD"])
        .current_dir(dir)
        .output()
    {
        if out.status.success() {
            let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if text.len() >= 7 {
                return Some(text);
            }
        }
    }

    // Fallback: resolve `.git` (file or directory) by hand.
    let layout = layout?;
    let head = std::fs::read_to_string(layout.git_dir.join("HEAD")).ok()?;
    let head = head.trim();
    if let Some(rest) = head.strip_prefix("ref:") {
        let refp = rest.trim();
        // A linked worktree keeps HEAD in its own git dir but the branch ref
        // in the common dir.
        for base in std::iter::once(&layout.git_dir).chain(layout.common.as_ref()) {
            let direct = base.join(refp);
            if let Ok(v) = std::fs::read_to_string(&direct) {
                return Some(v.trim().to_string());
            }
        }
        if let Some(common) = &layout.common {
            let packed = common.join("packed-refs");
            if let Ok(v) = std::fs::read_to_string(&packed) {
                for line in v.lines() {
                    if let Some((refname, shavalue)) = line.split_once(' ') {
                        if refname.trim() == refp {
                            return Some(shavalue.trim().to_string());
                        }
                    }
                }
            }
        }
        None
    } else if head.len() >= 7 {
        // detached HEAD
        Some(head.to_string())
    } else {
        None
    }
}

/// Where git keeps HEAD / refs / packed-refs in this checkout.
struct GitLayout {
    git_dir: PathBuf,
    common: Option<PathBuf>,
}

impl GitLayout {
    fn resolve(start: &Path) -> Option<Self> {
        let dot_git = find_dot_git(start)?;
        let git_dir = if dot_git.is_dir() {
            dot_git
        } else {
            let raw = std::fs::read_to_string(&dot_git).ok()?;
            let ptr = raw.trim().strip_prefix("gitdir:")?.trim().to_string();
            let p = PathBuf::from(ptr);
            if p.is_absolute() {
                p
            } else {
                dot_git.parent()?.join(p)
            }
        };
        let common = std::fs::read_to_string(git_dir.join("commondir"))
            .ok()
            .map(|raw| {
                let c = PathBuf::from(raw.trim());
                if c.is_absolute() {
                    c
                } else {
                    git_dir.join(c)
                }
            })
            .filter(|c| c.exists());
        Some(Self { git_dir, common })
    }

    /// Register every path that carries HEAD so a commit forces a rebuild.
    fn declare_rerun(&self) {
        let mut watched: Vec<PathBuf> = vec![self.git_dir.join("HEAD")];
        if let Ok(head) = std::fs::read_to_string(self.git_dir.join("HEAD")) {
            if let Some(rest) = head.trim().strip_prefix("ref:") {
                let refp = rest.trim();
                for base in std::iter::once(&self.git_dir).chain(self.common.as_ref()) {
                    watched.push(base.join(refp));
                }
                if let Some(common) = &self.common {
                    watched.push(common.join("packed-refs"));
                }
            }
        }
        for path in watched {
            if path.exists() {
                println!("cargo:rerun-if-changed={}", path.display());
            }
        }
    }
}

fn find_dot_git(start: &Path) -> Option<PathBuf> {
    let mut cur = Some(start);
    let mut hops = 0;
    while let Some(dir) = cur {
        if hops > 8 {
            return None;
        }
        let candidate = dir.join(".git");
        if candidate.exists() {
            return Some(candidate);
        }
        cur = dir.parent();
        hops += 1;
    }
    None
}

fn build_time_utc() -> String {
    let secs = match std::env::var("SOURCE_DATE_EPOCH") {
        Ok(v) => v.trim().parse::<i64>().unwrap_or(0),
        Err(_) => SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0),
    };
    format_utc(secs)
}

fn format_utc(secs: i64) -> String {
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
        y,
        m,
        d,
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60
    )
}

fn civil_from_days(z0: i64) -> (i64, u32, u32) {
    let days = z0 + 719_468;
    let era = if days >= 0 { days } else { days - 146_096 } / 146_097;
    // Correct civil-from-days algorithm (Howard Hinnant).
    let doe = days - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    // Hinnant's March-based era: January/February belong to the previous
    // civil year (latent bug inherited from the 002/003 build.rs, fixed here).
    (y + i64::from(m <= 2), m, d)
}
