//! Git worktree operations over a disposable repository (AC-01 / TC-017 and
//! the git layer of AC-02 / TC-030). Every operation goes through
//! `gitx::run_git` — fixed executable, argv array, no shell — with the
//! isolated config environment from `gitx::GitIsolation`.

use crate::gitx::{run_git, GitOutcome, GitPaths};
use crate::util::remove_temp_workspace;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorktreeEntry {
    pub path: String,
    pub head: Option<String>,
    pub branch: Option<String>,
    pub bare: bool,
    pub detached: bool,
}

/// Parse `git worktree list --porcelain` (blocks separated by blank lines).
pub fn parse_worktree_list(text: &str) -> Vec<WorktreeEntry> {
    let mut out: Vec<WorktreeEntry> = Vec::new();
    let mut current: Option<WorktreeEntry> = None;
    for line in text.lines() {
        let line = line.trim_end_matches('\r');
        if line.is_empty() {
            if let Some(entry) = current.take() {
                out.push(entry);
            }
            continue;
        }
        let Some((key, value)) = line.split_once(' ') else {
            // Bare / detached markers carry no value.
            if let Some(entry) = current.as_mut() {
                match line {
                    "bare" => entry.bare = true,
                    "detached" => entry.detached = true,
                    _ => {}
                }
            }
            continue;
        };
        match key {
            "worktree" => {
                if let Some(entry) = current.take() {
                    out.push(entry);
                }
                current = Some(WorktreeEntry {
                    path: value.to_string(),
                    head: None,
                    branch: None,
                    bare: false,
                    detached: false,
                });
            }
            "HEAD" => {
                if let Some(entry) = current.as_mut() {
                    entry.head = Some(value.to_string());
                }
            }
            "branch" => {
                if let Some(entry) = current.as_mut() {
                    entry.branch = Some(value.to_string());
                }
            }
            "bare" => {
                if let Some(entry) = current.as_mut() {
                    entry.bare = true;
                }
            }
            "detached" => {
                if let Some(entry) = current.as_mut() {
                    entry.detached = true;
                }
            }
            _ => {}
        }
    }
    if let Some(entry) = current.take() {
        out.push(entry);
    }
    out
}

/// A disposable repository root plus its isolated git configuration.
pub struct Repo {
    pub git: GitPaths,
    pub env: BTreeMap<String, String>,
    pub root: PathBuf,
}

impl Repo {
    /// Create a temp workspace, `git init` a repo and make one empty commit.
    pub fn create(git: GitPaths, label: &str) -> Result<Self, String> {
        let workspace = crate::util::create_temp_workspace(label)
            .map_err(|e| format!("temp workspace creation failed: {e}"))?;
        let iso = crate::gitx::GitIsolation::create(&workspace)
            .map_err(|e| format!("git isolation setup failed: {e}"))?;
        let env = iso.env_map();
        let root = workspace.join("repo");
        let out = run_git(&git.exe, &env, &workspace, &["init", "-q", "repo"]);
        if !out.ok() {
            return Err(format!("git init failed: {}", out.stderr_excerpt(200)));
        }
        let repo = Self { git, env, root };
        repo.git(&["config", "user.email", "spike@example.invalid"])?;
        repo.git(&["config", "user.name", "worktree-spike"])?;
        let out = repo.git(&["commit", "--allow-empty", "-q", "-m", "spike-init"])?;
        if !out.ok() {
            return Err(format!("empty commit failed: {}", out.stderr_excerpt(200)));
        }
        Ok(repo)
    }

    /// Run git inside the repo with the isolated env.
    pub fn git(&self, args: &[&str]) -> Result<GitOutcome, String> {
        let out = run_git(&self.git.exe, &self.env, &self.root, args);
        if out.spawn_error.is_some() {
            return Err(out.spawn_error.unwrap_or_default());
        }
        Ok(out)
    }

    /// Run git inside one of the repo's worktrees.
    pub fn git_in(&self, cwd: &Path, args: &[&str]) -> Result<GitOutcome, String> {
        let out = run_git(&self.git.exe, &self.env, cwd, args);
        if out.spawn_error.is_some() {
            return Err(out.spawn_error.unwrap_or_default());
        }
        Ok(out)
    }

    pub fn workspace(&self) -> &Path {
        self.root.parent().unwrap_or(self.root.as_path())
    }

    /// `git worktree add <path> -b <branch>`.
    pub fn add_worktree_new_branch(&self, path: &Path, branch: &str) -> GitOutcome {
        let path_str = path.to_string_lossy().into_owned();
        self.git(&["worktree", "add", &path_str, "-b", branch])
            .unwrap_or_else(spawn_failed)
    }

    /// `git worktree add <path> <existing-branch>` (conflict path, TC-030).
    pub fn add_worktree_existing_branch(&self, path: &Path, branch: &str) -> GitOutcome {
        let path_str = path.to_string_lossy().into_owned();
        self.git(&["worktree", "add", &path_str, branch])
            .unwrap_or_else(spawn_failed)
    }

    /// `git worktree add <path> -b <branch>` where branch already exists.
    pub fn add_worktree_duplicate_branch(&self, path: &Path, branch: &str) -> GitOutcome {
        self.add_worktree_new_branch(path, branch)
    }

    pub fn worktree_list(&self) -> Result<Vec<WorktreeEntry>, String> {
        let out = self.git(&["worktree", "list", "--porcelain"])?;
        if !out.ok() {
            return Err(format!("worktree list failed: {}", out.stderr_excerpt(200)));
        }
        Ok(parse_worktree_list(&out.stdout))
    }

    /// Write a file in a worktree and commit it (one parallel writer task).
    pub fn write_and_commit(&self, worktree: &Path, file: &str, content: &str) -> GitOutcome {
        let file_path = worktree.join(file);
        if let Err(err) = std::fs::write(&file_path, content) {
            return GitOutcome {
                argv_tail: vec!["(write-file)".to_string(), file.to_string()],
                exit_code: None,
                stdout: String::new(),
                stderr: format!("write failed: {err}"),
                spawn_error: Some(err.to_string()),
                elapsed_ms: 0,
            };
        }
        let cwd = worktree.to_path_buf();
        let _ = self.git_in(&cwd, &["add", file]);
        self.git_in(&cwd, &["commit", "-q", "-m", &format!("spike: write {file}")])
            .unwrap_or_else(spawn_failed)
    }

    /// `git status --porcelain` inside a worktree (dirty observation).
    pub fn status_porcelain(&self, worktree: &Path) -> GitOutcome {
        self.git_in(worktree, &["status", "--porcelain"])
            .unwrap_or_else(spawn_failed)
    }

    /// `git rev-parse HEAD` of the main repo.
    pub fn head_sha(&self) -> Option<String> {
        let out = self.git(&["rev-parse", "HEAD"]).ok()?;
        if out.ok() {
            Some(out.stdout_trimmed())
        } else {
            None
        }
    }

    /// `git worktree remove <path>` (safe mode: refuses dirty worktrees).
    pub fn remove_worktree(&self, path: &Path) -> GitOutcome {
        let path_str = path.to_string_lossy().into_owned();
        self.git(&["worktree", "remove", &path_str])
            .unwrap_or_else(spawn_failed)
    }

    /// Discard modifications AND untracked files in a worktree (recovery
    /// step): `checkout -- .` reverts tracked files, `clean -fd` removes the
    /// untracked ones — both are needed for `worktree remove` to succeed.
    pub fn discard_changes(&self, worktree: &Path) -> GitOutcome {
        let _ = self.git_in(worktree, &["checkout", "--", "."]);
        self.git_in(worktree, &["clean", "-fd"])
            .unwrap_or_else(spawn_failed)
    }

    /// Remove the whole temp workspace (repo + worktrees + isolation files).
    pub fn cleanup(&self) -> bool {
        remove_temp_workspace(self.workspace())
    }
}

fn spawn_failed(err: String) -> GitOutcome {
    GitOutcome {
        argv_tail: Vec::new(),
        exit_code: None,
        stdout: String::new(),
        stderr: err.clone(),
        spawn_error: Some(err),
        elapsed_ms: 0,
    }
}

/// Run two writer closures on two threads (AC-01 parallel writes).
pub fn parallel_two_writers<T, F1, F2>(f1: F1, f2: F2) -> (T, T)
where
    T: Send,
    F1: FnOnce() -> T + Send,
    F2: FnOnce() -> T + Send,
{
    // Scoped threads: both writers may borrow `&Repo` for the duration.
    // Result order matches (f1, f2).
    std::thread::scope(|s| {
        let handle = s.spawn(f1);
        let second = f2();
        let first = handle.join().expect("writer thread panicked");
        (first, second)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn porcelain_list_parses_standard_blocks() {
        let text = "worktree C:/tmp/repo\nHEAD a1b2c3d4\nbranch refs/heads/main\n\nworktree C:/tmp/wt-a\nHEAD a1b2c3d4\nbranch refs/heads/feat/a\n\n";
        let entries = parse_worktree_list(text);
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].path, "C:/tmp/repo");
        assert_eq!(entries[0].branch.as_deref(), Some("refs/heads/main"));
        assert_eq!(entries[1].path, "C:/tmp/wt-a");
        assert_eq!(entries[1].branch.as_deref(), Some("refs/heads/feat/a"));
        assert!(!entries[0].bare && !entries[0].detached);
    }

    #[test]
    fn porcelain_list_parses_bare_and_detached() {
        let text = "worktree C:/tmp/bare\nbare\n\nworktree C:/tmp/wt\nHEAD deadbeef\ndetached\n\n";
        let entries = parse_worktree_list(text);
        assert_eq!(entries.len(), 2);
        assert!(entries[0].bare);
        assert!(entries[1].detached);
        assert!(entries[1].branch.is_none());
    }

    #[test]
    fn porcelain_list_survives_empty_and_garbage() {
        assert!(parse_worktree_list("").is_empty());
        assert!(parse_worktree_list("\n\n").is_empty());
        let entries = parse_worktree_list("garbage line\n");
        assert!(entries.is_empty());
    }

    #[test]
    fn parallel_two_writers_preserves_argument_order() {
        let (a, b) = parallel_two_writers(|| 1 + 1, || 2 + 2);
        assert_eq!(a, 2);
        assert_eq!(b, 4);
    }

    /// Real git: worktree add/list/remove + conflict exit codes (TC-030 basis).
    /// Skip is explicit when no git executable exists on this machine.
    #[test]
    fn real_git_worktree_matrix_measured_when_git_present() {
        let git = match crate::gitx::locate_git(None) {
            Ok(git) => git,
            Err(err) => {
                eprintln!("SKIP git integration: no git executable ({err})");
                return;
            }
        };
        let repo = Repo::create(git, "worktree-unit").expect("repo");
        let ws = repo.workspace().to_path_buf();

        // Add + list + remove happy path.
        let wt_a = ws.join("wt-a");
        let add = repo.add_worktree_new_branch(&wt_a, "feat/a");
        assert!(add.ok(), "add failed: {}", add.stderr_excerpt(200));
        let entries = repo.worktree_list().expect("list");
        assert!(entries.iter().any(|e| e.branch.as_deref() == Some("refs/heads/feat/a")));

        // Conflict: branch already checked out in another worktree.
        let refused = repo.add_worktree_existing_branch(&ws.join("wt-dup"), "feat/a");
        assert!(!refused.ok());
        assert_eq!(refused.exit_code, Some(128));
        assert!(refused.stderr.contains("already used by worktree"));

        // Conflict: -b with an existing branch name (measured exit recorded).
        let dup = repo.add_worktree_duplicate_branch(&ws.join("wt-new"), "feat/a");
        assert!(!dup.ok());
        assert!(dup.stderr.contains("already exists"));

        assert!(repo.remove_worktree(&wt_a).ok());
        assert!(repo.cleanup());
    }
}
