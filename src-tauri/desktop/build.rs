use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn extract_schema_version(schema: &str) -> String {
    let prefix = "\"title\": \"Maestro IPC Contract ";
    let start = schema
        .find(prefix)
        .unwrap_or_else(|| panic!("contracts/ipc.schema.json title is missing"))
        + prefix.len();
    let rest = &schema[start..];
    let end = rest
        .find('"')
        .unwrap_or_else(|| panic!("unterminated contract title"));
    let version = rest[..end].to_string();
    assert!(!version.is_empty(), "empty contract version");
    version
}

fn extract_db_schema_version(migrations: &Path) -> String {
    let mut latest: Option<(u32, String)> = None;
    for entry in fs::read_dir(migrations).expect("migrations directory is missing") {
        let entry = entry.expect("cannot read migrations entry");
        let name = entry.file_name().to_string_lossy().into_owned();
        let digits: String = name.chars().take_while(|c| c.is_ascii_digit()).collect();
        let Ok(number) = digits.parse::<u32>() else {
            continue;
        };
        let stem = name.trim_end_matches(".sql");
        let tail = stem.split_once('_').map(|(_, tail)| tail).unwrap_or("");
        // A published migration name encodes its target version in the final
        // `v1_<minor>` segment: `0005_v1_4_to_v1_5.sql` reaches 1.5.0. Emit a
        // real semver (not the `v1.4.to.v1.5` descriptor) so the build stamp
        // stays comparable with `schema_meta.schema_version`.
        let version = match tail {
            "initial" => "1.2.0".to_string(),
            other if other.starts_with("v1_") => {
                let target = other.rsplit("_to_").next().unwrap_or(other);
                let mut parts = target.strip_prefix("v1_").unwrap_or(target).split('_');
                let minor = parts.next().unwrap_or("");
                let patch = parts.next().unwrap_or("0");
                format!("1.{minor}.{patch}")
            }
            _ => continue,
        };
        if latest.as_ref().is_none_or(|(seen, _)| number > *seen) {
            latest = Some((number, version));
        }
    }
    let (_, version) = latest.unwrap_or_else(|| panic!("no schema version found in migrations"));
    version
}

fn git_commit(root: &Path) -> String {
    let output = Command::new("git")
        .args(["rev-parse", "HEAD"])
        .current_dir(root)
        .output()
        .expect("git is required to build a real, traceable desktop client");
    assert!(
        output.status.success(),
        "git rev-parse HEAD failed; refusing to build without a real commit"
    );
    let commit = String::from_utf8(output.stdout).expect("git output is not UTF-8");
    let commit = commit.trim().to_string();
    assert!(
        commit.len() >= 7 && commit.chars().all(|c| c.is_ascii_hexdigit()),
        "git HEAD is not a full hex SHA: {commit}"
    );
    commit
}

/// Where git stores HEAD / refs / packed-refs for this checkout.
///
/// A linked worktree (like the Maestro orchestration worktrees) keeps a *file*
/// at `<repo>/.git` containing `gitdir: <absolute path>`; the real HEAD lives
/// in that gitdir and the branch ref lives in the common dir. Both must be
/// registered as `cargo:rerun-if-changed` dependencies, otherwise a new commit
/// leaves the previously cached `MAESTRO_COMMIT` in the release exe.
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
            let raw = fs::read_to_string(&dot_git).ok()?;
            let ptr = raw.trim().strip_prefix("gitdir:")?.trim().to_string();
            let path = PathBuf::from(ptr);
            if path.is_absolute() {
                path
            } else {
                dot_git.parent()?.join(path)
            }
        };
        let common = fs::read_to_string(git_dir.join("commondir"))
            .ok()
            .map(|raw| {
                let path = PathBuf::from(raw.trim());
                if path.is_absolute() {
                    path
                } else {
                    git_dir.join(path)
                }
            })
            .filter(|path| path.exists());
        Some(Self { git_dir, common })
    }

    /// Paths whose bytes change on every commit (HEAD itself, its ref, and
    /// packed-refs) — these are the real rebuild triggers for build identity.
    fn rerun_paths(&self) -> Vec<PathBuf> {
        let mut watched = vec![self.git_dir.join("HEAD")];
        if let Ok(head) = fs::read_to_string(self.git_dir.join("HEAD")) {
            if let Some(rest) = head.trim().strip_prefix("ref:") {
                let ref_name = rest.trim();
                for base in std::iter::once(&self.git_dir).chain(self.common.as_ref()) {
                    watched.push(base.join(ref_name));
                }
                if let Some(common) = &self.common {
                    watched.push(common.join("packed-refs"));
                }
            }
        }
        watched.retain(|path| path.exists());
        watched
    }
}

fn find_dot_git(start: &Path) -> Option<PathBuf> {
    let mut current = Some(start);
    let mut hops = 0;
    while let Some(dir) = current {
        if hops > 8 {
            return None;
        }
        let candidate = dir.join(".git");
        if candidate.exists() {
            return Some(candidate);
        }
        current = dir.parent();
        hops += 1;
    }
    None
}

fn main() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let repo_root = manifest_dir.join("../..");
    let schema_path = repo_root.join("contracts/ipc.schema.json");
    let schema = fs::read_to_string(&schema_path).expect("cannot read contracts/ipc.schema.json");
    let contract_version = extract_schema_version(&schema);
    let db_schema_version = extract_db_schema_version(&repo_root.join("migrations"));
    let commit = git_commit(&repo_root);
    let build_seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock is before UNIX epoch")
        .as_secs();
    let short_commit = &commit[..7];
    let build_id = format!("{build_seconds:x}-{short_commit}");

    println!("cargo:rustc-env=MAESTRO_COMMIT={commit}");
    println!("cargo:rustc-env=MAESTRO_CONTRACT_VERSION={contract_version}");
    println!("cargo:rustc-env=MAESTRO_DB_SCHEMA_VERSION={db_schema_version}");
    println!("cargo:rustc-env=MAESTRO_BUILD_ID={build_id}");

    let mut rerun_conditions: Vec<String> = vec![
        "cargo:rerun-if-changed=build.rs".to_string(),
        format!("cargo:rerun-if-changed={}", schema_path.display()),
        format!(
            "cargo:rerun-if-changed={}",
            repo_root.join("migrations").display()
        ),
    ];

    // Real HEAD dependency: a commit must invalidate the cached build script
    // output so the embedded commit/build id match the built revision.
    let layout = GitLayout::resolve(&repo_root).expect("cannot resolve git layout for rerun");
    let head_paths = layout.rerun_paths();
    assert!(
        head_paths.iter().any(|path| path.ends_with("HEAD")),
        "git HEAD is missing from build-script rerun dependencies"
    );
    for path in head_paths {
        let directive = format!("cargo:rerun-if-changed={}", path.display());
        println!("{directive}");
        rerun_conditions.push(directive);
    }

    // Expose the recorded directives to the crate's unit test so it can assert
    // that the HEAD path really is a rerun condition (no hardcoded SHA here).
    println!(
        "cargo:rustc-env=MAESTRO_RERUN_CONDITIONS={}",
        rerun_conditions.join("|")
    );

    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&[
            "system.getStatus",
            "system.getVersion",
            "system.shutdown",
            "db.getStatus",
            "db.migrate",
            "db.backup",
            "db.restore",
            "event.replay",
            "cli.scan",
            "cli.list",
            "agentClient.list",
            "workItem.create",
            "workItem.list",
            "workItem.setStatus",
            "role.create",
            "role.list",
            "role.get",
            "role.publish",
            "role.updateDraft",
            "team.create",
            "team.list",
            "team.get",
            "team.publish",
            "employee.create",
            "employee.list",
            "employee.get",
            "employee.disable",
            "workflow.create",
            "workflow.list",
            "workflow.get",
            "workflow.publish",
            "workflow.validate",
            "iteration.create",
            "iteration.list",
            "iteration.get",
            "iteration.transition",
            "developmentTask.createBatch",
            "developmentTask.list",
            "developmentTask.get",
            "developmentTask.claim",
            "developmentTask.transition",
            "developmentTask.releaseClaim",
            "repository.add",
            "repository.list",
            "repository.get",
            "workspace.create",
            "workspace.list",
            "workspace.get",
            "workspace.capture",
            "workspace.remove",
            "artifact.register",
            "artifact.list",
            "artifact.get",
            "artifact.open",
            "handoff.list",
            "handoff.get",
            "handoff.accept",
            "handoff.consume",
            "defect.create",
            "defect.get",
            "defect.list",
            "defect.triage",
            "rework.createCycle",
            "rework.get",
            "rework.list",
            "rework.transition",
            "execution.createPlan",
            "execution.validatePlan",
            "execution.createRun",
            "workflowRun.cancel",
            "execution.dispatchPrompt",
            "workflowRun.list",
            "executionLog.list",
            "builtinJob.adopt",
            "builtinJob.list",
            "team.removeMember",
            "workItem.bindRevisions",
            "workflow.setNodeRole",
            "cli.register",
            "workflow.updateDraft",
            "workflow.deprecate",
            "builtinWorkflow.list",
            "builtinWorkflow.adopt",
        ]),
    ))
    .expect("tauri build setup failed");
}
