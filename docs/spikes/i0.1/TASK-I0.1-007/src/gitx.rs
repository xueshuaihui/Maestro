//! Fixed-executable git invocation (docs/30 §30): every git call resolves one
//! concrete executable and passes a **parameter array** — never a shell
//! string. Config isolation means the probe never inherits the host's global
//! `safe.directory=*` relaxation (plan risk R-2).

use crate::util::minimal_child_env;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Instant;

pub const DEFAULT_GIT_PATH: &str = r"C:\Program Files\Git\cmd\git.exe";

#[derive(Debug, Clone)]
pub struct GitPaths {
    pub exe: String,
    pub source: &'static str,
}

/// Locate git: ① explicit `--git` flag ② the stable Program Files path
/// ③ PATH lookup. A failed probe is reported as a stable error_code — never
/// spoofed.
pub fn locate_git(flag: Option<&str>) -> Result<GitPaths, String> {
    if let Some(exe) = flag {
        if Path::new(exe).is_file() {
            return Ok(GitPaths { exe: exe.to_string(), source: "explicit-flag" });
        }
        return Err("GIT_NOT_FOUND: explicit --git path does not exist".to_string());
    }
    if Path::new(DEFAULT_GIT_PATH).is_file() {
        return Ok(GitPaths {
            exe: DEFAULT_GIT_PATH.to_string(),
            source: "program-files-default",
        });
    }
    if let Some(exe) = which_git_on_path() {
        if Path::new(&exe).is_file() {
            return Ok(GitPaths { exe, source: "path-lookup" });
        }
    }
    Err("GIT_NOT_FOUND: no git executable found (flag / Program Files / PATH)".to_string())
}

fn which_git_on_path() -> Option<String> {
    let path = std::env::var("PATH").ok()?;
    for dir in path.split(';') {
        if dir.is_empty() {
            continue;
        }
        let candidate = PathBuf::from(dir).join("git.exe");
        if candidate.is_file() {
            return Some(candidate.to_string_lossy().into_owned());
        }
    }
    None
}

// ── isolated config environment ──────────────────────────────────────────────

/// Per-run isolated git configuration: an empty HOME plus empty GLOBAL and
/// SYSTEM config files and GIT_CONFIG_NOSYSTEM=1. The host's
/// `safe.directory=*` global setting is therefore *not* inherited by probes.
pub struct GitIsolation {
    pub home: PathBuf,
    pub global_cfg: PathBuf,
    pub system_cfg: PathBuf,
}

impl GitIsolation {
    pub fn create(workspace: &Path) -> std::io::Result<Self> {
        let home = workspace.join("git-home");
        std::fs::create_dir_all(&home)?;
        let global_cfg = workspace.join("empty-global.cfg");
        std::fs::File::create(&global_cfg)?;
        let system_cfg = workspace.join("empty-system.cfg");
        std::fs::File::create(&system_cfg)?;
        Ok(Self { home, global_cfg, system_cfg })
    }

    /// Minimal child environment + git config isolation variables.
    pub fn env_map(&self) -> BTreeMap<String, String> {
        let mut env = minimal_child_env();
        env.insert("HOME".to_string(), self.home.to_string_lossy().into_owned());
        env.insert("GIT_CONFIG_NOSYSTEM".to_string(), "1".to_string());
        env.insert(
            "GIT_CONFIG_GLOBAL".to_string(),
            self.global_cfg.to_string_lossy().into_owned(),
        );
        env.insert(
            "GIT_CONFIG_SYSTEM".to_string(),
            self.system_cfg.to_string_lossy().into_owned(),
        );
        env
    }
}

// ── invocation ───────────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct GitOutcome {
    pub argv_tail: Vec<String>,
    pub exit_code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
    pub spawn_error: Option<String>,
    pub elapsed_ms: u128,
}

impl GitOutcome {
    pub fn ok(&self) -> bool {
        self.spawn_error.is_none() && self.exit_code == Some(0)
    }

    /// First `max` chars of stderr, newlines flattened (evidence, not a dump).
    pub fn stderr_excerpt(&self, max: usize) -> String {
        let flat = self.stderr.replace(['\r', '\n'], " ");
        flat.trim().chars().take(max).collect()
    }

    pub fn stdout_trimmed(&self) -> String {
        self.stdout.trim().to_string()
    }
}

/// Run git with a **fixed executable + argv array** (no shell, no string
/// concatenation into a command line). Captures stdout/stderr/exit code.
pub fn run_git(
    git_exe: &str,
    env: &BTreeMap<String, String>,
    cwd: &Path,
    args: &[&str],
) -> GitOutcome {
    let started = Instant::now();
    let argv_tail: Vec<String> = args.iter().map(|a| (*a).to_string()).collect();
    let mut command = Command::new(git_exe);
    command
        .args(args)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .env_clear()
        .envs(env);

    let output = match command.output() {
        Ok(output) => output,
        Err(err) => {
            return GitOutcome {
                argv_tail,
                exit_code: None,
                stdout: String::new(),
                stderr: String::new(),
                spawn_error: Some(err.to_string()),
                elapsed_ms: started.elapsed().as_millis(),
            };
        }
    };
    GitOutcome {
        argv_tail,
        exit_code: output.status.code(),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        spawn_error: None,
        elapsed_ms: started.elapsed().as_millis(),
    }
}

/// `git --version` (e.g. "git version 2.56.1.windows.2").
pub fn git_version(git_exe: &str, env: &BTreeMap<String, String>) -> String {
    let out = run_git(git_exe, env, Path::new("."), &["--version"]);
    if out.ok() {
        out.stdout_trimmed()
    } else {
        format!("unknown (spawn_error={:?})", out.spawn_error)
    }
}

// ── host config observation (risk R-2) ───────────────────────────────────────

/// Pure parser: does a git-config text relax ownership checks with
/// `safe.directory = *` in its `[safe]` section? (Observation only — probes
/// themselves never inherit this.)
pub fn config_has_safe_directory_all(config_text: &str) -> bool {
    let mut in_safe = false;
    for line in config_text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            let header = line.trim_start_matches('[').trim_end_matches(']').trim();
            in_safe = header.eq_ignore_ascii_case("safe");
            continue;
        }
        if !in_safe {
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            if key.trim().eq_ignore_ascii_case("directory")
                && value.trim() == "*"
            {
                return true;
            }
        }
    }
    false
}

/// Read the host's real `%USERPROFILE%\.gitconfig` (an explicit observation
/// read, not config inheritance) and report whether `safe.directory=*` is set.
/// `None` = file unreadable (observation not available).
pub fn observe_host_global_safe_directory() -> Option<bool> {
    let profile = crate::util::user_profile_dir()?;
    let path = PathBuf::from(profile).join(".gitconfig");
    let text = std::fs::read_to_string(path).ok()?;
    Some(config_has_safe_directory_all(&text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safe_directory_wildcard_is_detected_in_global_config() {
        let text = "[init]\n\tdefaultBranch = main\n[safe]\n\tdirectory = *\n[core]\n\tautocrlf = true\n";
        assert!(config_has_safe_directory_all(text));
    }

    #[test]
    fn safe_directory_without_wildcard_is_not_detected() {
        let text = "[safe]\n\tdirectory = C:/trusted\n";
        assert!(!config_has_safe_directory_all(text));
        assert!(!config_has_safe_directory_all(""));
    }

    #[test]
    fn safe_directory_other_section_is_ignored() {
        // "directory = *" under [core] is not a safe.directory entry.
        let text = "[core]\n\tdirectory = *\n";
        assert!(!config_has_safe_directory_all(text));
    }

    #[test]
    fn locate_git_reports_failure_without_spoofing() {
        let err = locate_git(Some(r"Z:\no\git.exe")).unwrap_err();
        assert!(err.starts_with("GIT_NOT_FOUND"));
    }

    #[test]
    fn git_outcome_stderr_excerpt_flattens_newlines() {
        let outcome = GitOutcome {
            argv_tail: vec![],
            exit_code: Some(128),
            stdout: String::new(),
            stderr: "fatal: 'feat/a' is\r\nalready used by worktree\r\n".to_string(),
            spawn_error: None,
            elapsed_ms: 1,
        };
        let excerpt = outcome.stderr_excerpt(80);
        assert!(!excerpt.contains('\n'));
        assert!(excerpt.contains("already used by worktree"));
        assert_eq!(outcome.stdout_trimmed(), "");
    }

    #[test]
    fn isolated_env_sets_config_overrides() {
        let ws = crate::util::temp_base().join(format!(
            "maestro-i0.1-007-gitx-test-{}",
            crate::util::unique_id()
        ));
        let iso = GitIsolation::create(&ws).expect("isolation");
        let env = iso.env_map();
        assert_eq!(env.get("GIT_CONFIG_NOSYSTEM").map(String::as_str), Some("1"));
        assert!(env.get("GIT_CONFIG_GLOBAL").is_some_and(|v| Path::new(v).is_file()));
        assert!(env.get("GIT_CONFIG_SYSTEM").is_some_and(|v| Path::new(v).is_file()));
        assert!(env.get("HOME").is_some_and(|v| Path::new(v).is_dir()));
        let _ = std::fs::remove_dir_all(&ws);
    }
}
