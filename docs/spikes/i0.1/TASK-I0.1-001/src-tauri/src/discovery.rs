//! Per-task Scenario Adapter discovery (DOC-044 §9).
//!
//! Other I0.1 spike tasks must add scenarios and adapters **inside their own
//! write scope** (`spikes/i0.1/<TASK-ID>/`) without touching Harness Foundation
//! source. They do that with a declarative descriptor:
//!
//! ```text
//! spikes/i0.1/TASK-I0.1-002/adapter.json
//! ```
//!
//! The Harness scans a configurable spike root for `<root>/<TASK-ID>/adapter.json`,
//! and the frontend (`src/lib/discovery.ts`) validates the descriptor against a
//! strict allow-list before registering a generic adapter.
//!
//! Two layers defend the same rules, but they do **not** enforce the same set:
//!  - the descriptor gate in TypeScript (`src/lib/discovery.ts`) is what decides
//!    whether a task may be *registered*: it requires an `adapter.json`
//!    descriptor, rejects the reserved `TASK-I0.1-001` id and validates every
//!    field the descriptor may declare;
//!  - this module validates what a *single operation request* may do: an
//!    allow-listed operation kind, a task id of the `TASK-I0.1-###` shape, a
//!    path that stays inside that task's directory, no shell shims and argv
//!    without shell metacharacters.
//!
//! It is deliberately stateless: `run_builtin_operation` does not require a
//! descriptor file to exist and does not reserve `TASK-I0.1-001`, so a
//! hand-crafted frontend call can run an allow-listed operation inside a task
//! directory without going through the TypeScript registration gate. That is
//! the residue this comment used to deny; the reachable surface is bounded by
//! the rules above (no shell, no traversal, allow-listed kinds only) and the
//! registration/AC-set semantics live in TypeScript.
//!
//! Nothing here ever invokes a shell: `Command::new(<resolved path>)` with an
//! argv vector, no `sh -c`.

use std::fs;
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub const DESCRIPTOR_FILE: &str = "adapter.json";
pub const DESCRIPTOR_MAX_BYTES: u64 = 64 * 1024;
pub const OPERATION_TIMEOUT_MS: u64 = 5_000;
pub const STDOUT_LIMIT: usize = 8 * 1024;
pub const SPIKE_ROOT_ENV: &str = "MAESTRO_SPIKE_ROOT";
/// Built-in operations a descriptor is allowed to ask for. Everything else is
/// `ADAPTER_UNAVAILABLE`-equivalent: refused, never executed.
pub const BUILTIN_OPERATION_KINDS: [&str; 2] = ["binary_fingerprint", "read_text_file"];
/// Interpreter / shim basenames that must never be an operation executable.
pub const FORBIDDEN_EXECUTABLES: [&str; 18] = [
    "sh", "bash", "zsh", "dash", "ksh", "csh", "tcsh", "env", "xargs", "osascript", "python",
    "python3", "perl", "ruby", "node", "npx", "sudo", "open",
];
pub const SHELL_METACHARS: [char; 18] = [
    ';', '&', '|', '$', '`', '<', '>', '\\', '(', ')', '{', '}', '[', ']', '*', '?', '~', '!',
];

#[derive(Debug, Clone, serde::Serialize)]
pub struct DescriptorSource {
    pub task_id: String,
    pub path: String,
    pub text: String,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct DiscoveryListing {
    /// Directory that was scanned (canonical when possible).
    pub root: String,
    /// How the root was chosen: "explicit" | "env" | "default".
    pub source: String,
    pub descriptors: Vec<DescriptorSource>,
    /// Directories that were skipped, with the reason. Never silent.
    pub skipped: Vec<String>,
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
pub struct BuiltinOperationRequest {
    pub task_id: String,
    pub operation: String,
    pub kind: String,
    pub executable: Option<String>,
    #[serde(default)]
    pub argv: Vec<String>,
    pub relative_path: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct BuiltinOperationResult {
    pub kind: String,
    pub command_display: String,
    pub exit_code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
    pub bytes: usize,
    pub truncated: bool,
}

/// `docs/spikes/i0.1` captured at compile time, so the dev/default run works
/// without configuration. The installed `.app` keeps the same path (the spike
/// lives in the repository, not in the bundle).
pub fn compiled_default_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

pub fn resolve_root(explicit: Option<&str>) -> Result<(PathBuf, String), String> {
    let (raw, source) = match explicit {
        Some(value) if !value.trim().is_empty() => (PathBuf::from(value.trim()), "explicit"),
        _ => match std::env::var(SPIKE_ROOT_ENV) {
            Ok(value) if !value.trim().is_empty() => (PathBuf::from(value.trim()), "env"),
            _ => (compiled_default_root(), "default"),
        },
    };
    if !raw.is_absolute() {
        return Err(format!(
            "SPIKE_ROOT_INVALID: {source} root '{}' must be an absolute directory",
            raw.display()
        ));
    }
    let canonical = raw
        .canonicalize()
        .map_err(|e| format!("SPIKE_ROOT_INVALID: {} ({e})", raw.display()))?;
    if !canonical.is_dir() {
        return Err(format!("SPIKE_ROOT_INVALID: {} is not a directory", canonical.display()));
    }
    Ok((canonical, source.to_string()))
}

pub fn is_task_dir_name(name: &str) -> bool {
    let Some(rest) = name.strip_prefix("TASK-I0.1-") else {
        return false;
    };
    rest.len() == 3 && rest.chars().all(|c| c.is_ascii_digit())
}

/// Scan `<root>/<TASK-ID>/adapter.json`. Only the descriptor text is returned;
/// validation happens in `src/lib/discovery.ts` (single implementation shared by
/// UI, tests and the IPC gate).
pub fn scan(root: &Path) -> Result<DiscoveryListing, String> {
    let entries = fs::read_dir(root)
        .map_err(|e| format!("SPIKE_ROOT_UNREADABLE: {} ({e})", root.display()))?;

    let mut descriptors = Vec::new();
    let mut skipped = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if !path.is_dir() {
            continue;
        }
        if !is_task_dir_name(&name) {
            skipped.push(format!("{name}: not a TASK-I0.1-### directory"));
            continue;
        }
        let descriptor = path.join(DESCRIPTOR_FILE);
        if !descriptor.is_file() {
            skipped.push(format!("{name}: no {DESCRIPTOR_FILE}"));
            continue;
        }
        let meta = match fs::metadata(&descriptor) {
            Ok(meta) => meta,
            Err(e) => {
                skipped.push(format!("{name}: {DESCRIPTOR_FILE} unreadable ({e})"));
                continue;
            }
        };
        if meta.len() > DESCRIPTOR_MAX_BYTES {
            skipped.push(format!(
                "{name}: {DESCRIPTOR_FILE} is {} bytes (limit {DESCRIPTOR_MAX_BYTES})",
                meta.len()
            ));
            continue;
        }
        match fs::read_to_string(&descriptor) {
            Ok(text) => descriptors.push(DescriptorSource {
                task_id: name,
                path: descriptor.to_string_lossy().to_string(),
                text: text.clone(),
            }),
            Err(e) => skipped.push(format!("{name}: {DESCRIPTOR_FILE} not UTF-8 readable ({e})")),
        }
    }
    descriptors.sort_by(|a, b| a.task_id.cmp(&b.task_id));
    skipped.sort();
    Ok(DiscoveryListing {
        root: root.to_string_lossy().to_string(),
        source: "scan".to_string(),
        descriptors,
        skipped,
    })
}

/// Relative paths only, no traversal, no absolute path, no `~`, no backslash.
pub fn validate_relative(raw: &str) -> Result<(), String> {
    if raw.trim().is_empty() {
        return Err("PATH_EMPTY".to_string());
    }
    if raw.len() > 512 {
        return Err("PATH_TOO_LONG".to_string());
    }
    let path = Path::new(raw);
    if path.is_absolute() {
        return Err(format!("PATH_ABSOLUTE: {raw}"));
    }
    if raw.starts_with('~') {
        return Err(format!("PATH_HOME_SHORTCUT: {raw}"));
    }
    if raw.contains('\\') || raw.contains('\0') {
        return Err(format!("PATH_ILLEGAL_CHAR: {raw}"));
    }
    for component in path.components() {
        match component {
            Component::Normal(_) => {}
            Component::CurDir => return Err(format!("PATH_DOT_SEGMENT: {raw}")),
            Component::ParentDir => return Err(format!("PATH_TRAVERSAL: {raw}")),
            Component::RootDir | Component::Prefix(_) => return Err(format!("PATH_ABSOLUTE: {raw}")),
        }
    }
    Ok(())
}

pub fn validate_argv(argv: &[String]) -> Result<(), String> {
    if argv.len() > 16 {
        return Err(format!("ARGV_TOO_LONG: {} args", argv.len()));
    }
    for arg in argv {
        if arg.len() > 512 {
            return Err("ARGV_ELEMENT_TOO_LONG".to_string());
        }
        if arg.chars().any(|c| c.is_control() || SHELL_METACHARS.contains(&c)) {
            return Err(format!("ARGV_SHELL_METACHAR: {arg}"));
        }
        let basename = Path::new(arg)
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_default();
        if FORBIDDEN_EXECUTABLES.contains(&basename.as_str()) {
            return Err(format!("ARGV_SHELL_SHIM: {arg}"));
        }
    }
    Ok(())
}

fn resolve_inside(task_dir_canonical: &Path, relative: &str) -> Result<PathBuf, String> {
    validate_relative(relative)?;
    let joined = task_dir_canonical.join(relative);
    let canonical = joined
        .canonicalize()
        .map_err(|e| format!("FILE_NOT_FOUND: {} ({e})", joined.display()))?;
    if !canonical.starts_with(task_dir_canonical) {
        return Err(format!(
            "PATH_ESCAPES_TASK_SCOPE: {} is outside {}",
            canonical.display(),
            task_dir_canonical.display()
        ));
    }
    Ok(canonical)
}

fn run_with_timeout(path: &Path, argv: &[String]) -> Result<(Option<i32>, String, String, bool), String> {
    let mut child = Command::new(path)
        .args(argv)
        .env_clear()
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("OPERATION_SPAWN_FAILED: {} ({e})", path.display()))?;

    let deadline = Instant::now() + Duration::from_millis(OPERATION_TIMEOUT_MS);
    loop {
        match child.try_wait().map_err(|e| format!("OPERATION_WAIT_FAILED: {e}"))? {
            Some(status) => {
                let mut stdout = String::new();
                let mut stderr = String::new();
                if let Some(mut out) = child.stdout.take() {
                    let _ = out.read_to_string(&mut stdout);
                }
                if let Some(mut err) = child.stderr.take() {
                    let _ = err.read_to_string(&mut stderr);
                }
                return Ok((status.code(), stdout, stderr, false));
            }
            None if Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                return Ok((None, String::new(), String::new(), true));
            }
            None => std::thread::sleep(Duration::from_millis(25)),
        }
    }
}

fn truncate(text: &str) -> (String, bool) {
    if text.len() <= STDOUT_LIMIT {
        return (text.to_string(), false);
    }
    let mut end = STDOUT_LIMIT;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    (text[..end].to_string(), true)
}

pub fn run_operation(
    root: &Path,
    request: &BuiltinOperationRequest,
) -> Result<BuiltinOperationResult, String> {
    if !is_task_dir_name(&request.task_id) {
        return Err(format!("OPERATION_UNKNOWN_TASK: {}", request.task_id));
    }
    if !BUILTIN_OPERATION_KINDS.contains(&request.kind.as_str()) {
        return Err(format!("OPERATION_NOT_ALLOWED: kind={}", request.kind));
    }
    if request.operation.len() > 64
        || !request
            .operation
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-')
    {
        return Err(format!("OPERATION_INVALID_NAME: {}", request.operation));
    }

    let task_dir = root.join(&request.task_id);
    let task_dir = task_dir
        .canonicalize()
        .map_err(|e| format!("OPERATION_UNKNOWN_TASK: {} ({e})", task_dir.display()))?;

    match request.kind.as_str() {
        "binary_fingerprint" => {
            let executable = request
                .executable
                .as_deref()
                .ok_or_else(|| "OPERATION_MISSING_EXECUTABLE".to_string())?;
            let basename = Path::new(executable)
                .file_name()
                .map(|name| name.to_string_lossy().to_string())
                .unwrap_or_default();
            if FORBIDDEN_EXECUTABLES.contains(&basename.as_str()) {
                return Err(format!("OPERATION_SHELL_SHIM: {executable}"));
            }
            validate_argv(&request.argv)?;
            let path = resolve_inside(&task_dir, executable)?;
            if !path.is_file() {
                return Err(format!("OPERATION_NOT_A_FILE: {}", path.display()));
            }
            let (code, stdout, stderr, killed) = run_with_timeout(&path, &request.argv)?;
            let (stdout, truncated) = truncate(&stdout);
            let (stderr, stderr_truncated) = truncate(&stderr);
            let bytes = stdout.len() + stderr.len();
            Ok(BuiltinOperationResult {
                kind: request.kind.clone(),
                command_display: format!("{} {}", path.display(), request.argv.join(" ")),
                exit_code: code,
                stdout,
                stderr,
                bytes,
                truncated: truncated || stderr_truncated || killed,
            })
        }
        "read_text_file" => {
            let relative = request
                .relative_path
                .as_deref()
                .ok_or_else(|| "OPERATION_MISSING_PATH".to_string())?;
            let path = resolve_inside(&task_dir, relative)?;
            if !path.is_file() {
                return Err(format!("OPERATION_NOT_A_FILE: {}", path.display()));
            }
            let meta = fs::metadata(&path).map_err(|e| format!("OPERATION_READ_FAILED: {e}"))?;
            if meta.len() > DESCRIPTOR_MAX_BYTES {
                return Err(format!("OPERATION_FILE_TOO_LARGE: {} bytes", meta.len()));
            }
            let text = fs::read_to_string(&path)
                .map_err(|e| format!("OPERATION_READ_FAILED: {} ({e})", path.display()))?;
            let (stdout, truncated) = truncate(&text);
            Ok(BuiltinOperationResult {
                kind: request.kind.clone(),
                command_display: format!("read {}", path.display()),
                exit_code: Some(0),
                stdout,
                stderr: String::new(),
                bytes: text.len(),
                truncated,
            })
        }
        other => Err(format!("OPERATION_NOT_ALLOWED: kind={other}")),
    }
}

#[tauri::command]
pub fn spike_root(root: Option<String>) -> Result<DiscoveryListing, String> {
    let (path, source) = resolve_root(root.as_deref())?;
    let mut listing = scan(&path)?;
    listing.source = source;
    Ok(listing)
}

#[tauri::command]
pub fn run_builtin_operation(
    root: Option<String>,
    request: BuiltinOperationRequest,
) -> Result<BuiltinOperationResult, String> {
    let (path, _source) = resolve_root(root.as_deref())?;
    run_operation(&path, &request)
}

/// Repo task registry, resolved relative to the *live* spike root:
/// `<spike-root>/../../tasks/tasks.yaml`. The task's real acceptance set is the
/// authority for `acceptance_ref`, so the frontend can reject `AC-99` instead of
/// accepting anything that merely matches `^AC-[0-9]{2}$`.
pub const TASK_REGISTRY_RELATIVE: &str = "../../tasks/tasks.yaml";
pub const TASK_REGISTRY_MAX_BYTES: u64 = 8 * 1024 * 1024;

#[tauri::command]
pub fn read_task_registry(root: Option<String>) -> Result<String, String> {
    let (path, _source) = resolve_root(root.as_deref())
        .map_err(|err| format!("TASK_REGISTRY_UNVERIFIED: {err}"))?;
    let candidate = path.join(TASK_REGISTRY_RELATIVE);
    let resolved = candidate
        .canonicalize()
        .map_err(|err| format!("TASK_REGISTRY_UNVERIFIED: {} ({err})", candidate.display()))?;
    if !resolved.is_file() {
        return Err(format!(
            "TASK_REGISTRY_UNVERIFIED: {} is not a file",
            resolved.display()
        ));
    }
    let meta = fs::metadata(&resolved)
        .map_err(|err| format!("TASK_REGISTRY_UNVERIFIED: {} ({err})", resolved.display()))?;
    if meta.len() > TASK_REGISTRY_MAX_BYTES {
        return Err(format!(
            "TASK_REGISTRY_UNVERIFIED: {} is {} bytes (limit {TASK_REGISTRY_MAX_BYTES})",
            resolved.display(),
            meta.len()
        ));
    }
    fs::read_to_string(&resolved)
        .map_err(|err| format!("TASK_REGISTRY_UNVERIFIED: {} ({err})", resolved.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("maestro-discovery-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write(path: &Path, text: &str) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        let mut file = fs::File::create(path).unwrap();
        file.write_all(text.as_bytes()).unwrap();
    }

    #[test]
    fn scans_a_descriptor_that_arrived_after_the_build() {
        let root = temp_dir("scan");
        write(&root.join("TASK-I0.1-002/adapter.json"), "{\"task_id\":\"TASK-I0.1-002\"}");
        write(&root.join("TASK-I0.1-003/adapter.json"), "{\"task_id\":\"TASK-I0.1-003\"}");
        write(&root.join("TASK-I0.1-004/README.md"), "no descriptor");
        write(&root.join("random/adapter.json"), "{}");

        let listing = scan(&root).unwrap();
        let ids: Vec<&str> = listing.descriptors.iter().map(|d| d.task_id.as_str()).collect();
        assert_eq!(ids, ["TASK-I0.1-002", "TASK-I0.1-003"]);
        assert!(listing
            .descriptors
            .iter()
            .all(|d| d.path.ends_with("adapter.json") && d.text.contains("task_id")));
        assert!(listing.skipped.iter().any(|s| s.contains("TASK-I0.1-004") && s.contains("no adapter.json")));
        assert!(listing.skipped.iter().any(|s| s.contains("random")));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn task_directory_names_are_strict() {
        assert!(is_task_dir_name("TASK-I0.1-002"));
        assert!(is_task_dir_name("TASK-I0.1-007"));
        assert!(!is_task_dir_name("TASK-I0.1-0021"));
        assert!(!is_task_dir_name("TASK-I0.1-ab2"));
        assert!(!is_task_dir_name("TASK-I1.1-002"));
        assert!(!is_task_dir_name("TASK-I0.1-001 "));
    }

    #[test]
    fn relative_paths_cannot_traverse_or_go_absolute() {
        assert!(validate_relative("client-scenario.yaml").is_ok());
        assert!(validate_relative("fixtures/manifests/x.yaml").is_ok());
        for bad in ["/etc/passwd", "../outside.json", "a/../../b", "~/x", "a\\b"] {
            assert!(validate_relative(bad).is_err(), "{bad} must be refused");
        }
    }

    #[test]
    fn argv_with_shell_metacharacters_or_shims_is_refused() {
        assert!(validate_argv(&["--print-build-info".to_string()]).is_ok());
        assert!(validate_argv(&["--data-dir".to_string(), "/tmp/x".to_string()]).is_ok());
        for bad in ["a;rm -rf /", "$(whoami)", "a|b", "`id`", "a>b", "a&b", "sh", "/bin/zsh"] {
            assert!(validate_argv(&[bad.to_string()]).is_err(), "{bad} must be refused");
        }
    }

    #[test]
    fn unknown_operation_kind_is_refused_before_any_spawn() {
        let root = temp_dir("kind");
        write(&root.join("TASK-I0.1-002/adapter.json"), "{}");
        let request = BuiltinOperationRequest {
            task_id: "TASK-I0.1-002".to_string(),
            operation: "op".to_string(),
            kind: "exec_anything".to_string(),
            executable: Some("run.sh".to_string()),
            argv: vec![],
            relative_path: None,
        };
        let error = run_operation(&root, &request).unwrap_err();
        assert!(error.starts_with("OPERATION_NOT_ALLOWED"), "{error}");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn traversal_and_shim_executables_are_refused() {
        let root = temp_dir("refuse");
        write(&root.join("TASK-I0.1-002/adapter.json"), "{}");
        write(&root.join("TASK-I0.1-002/ok.sh"), "#!/bin/sh\nexit 0\n");
        let base = BuiltinOperationRequest {
            task_id: "TASK-I0.1-002".to_string(),
            operation: "op".to_string(),
            kind: "binary_fingerprint".to_string(),
            executable: Some("../TASK-I0.1-001/adapter.json".to_string()),
            argv: vec![],
            relative_path: None,
        };
        assert!(run_operation(&root, &base).unwrap_err().contains("PATH_TRAVERSAL"));

        let shim = BuiltinOperationRequest { executable: Some("sh".to_string()), ..base.clone() };
        assert!(run_operation(&root, &shim).unwrap_err().contains("OPERATION_SHELL_SHIM"));

        let missing = BuiltinOperationRequest {
            executable: Some("nope".to_string()),
            ..base
        };
        assert!(run_operation(&root, &missing).is_err());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn an_allowlisted_operation_really_runs_with_no_shell() {
        let root = temp_dir("run");
        write(&root.join("TASK-I0.1-002/adapter.json"), "{}");
        write(&root.join("TASK-I0.1-002/probe.sh"), "#!/bin/sh\necho hello-from-002\n");
        let probe = root.join("TASK-I0.1-002/probe.sh");
        // Directly invoked with a shebang is not a shell wrapper: the harness
        // never passes -c and never composes a command string.
        fs::set_permissions(&probe, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();

        let request = BuiltinOperationRequest {
            task_id: "TASK-I0.1-002".to_string(),
            operation: "probe".to_string(),
            kind: "binary_fingerprint".to_string(),
            executable: Some("probe.sh".to_string()),
            argv: vec![],
            relative_path: None,
        };
        let result = run_operation(&root, &request).unwrap();
        assert_eq!(result.exit_code, Some(0));
        assert!(result.stdout.contains("hello-from-002"));
        assert!(!result.truncated);

        let read = BuiltinOperationRequest {
            kind: "read_text_file".to_string(),
            executable: None,
            relative_path: Some("adapter.json".to_string()),
            ..request
        };
        let text = run_operation(&root, &read).unwrap();
        assert_eq!(text.stdout, "{}");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn task_registry_is_resolved_relative_to_the_spike_root() {
        let base = temp_dir("registry");
        let spike_root = base.join("spikes/i0.1");
        fs::create_dir_all(&spike_root).unwrap();
        write(
            &base.join("tasks/tasks.yaml"),
            "tasks:\n- task_id: TASK-I0.1-001\n  acceptance_criteria_items: [a, b, c, d]\n",
        );
        let text = read_task_registry(Some(spike_root.to_string_lossy().to_string())).unwrap();
        assert!(text.contains("TASK-I0.1-001"), "{text}");

        // No registry at <root>/../../tasks/tasks.yaml ⇒ explicit, never empty.
        let empty_root = temp_dir("registry-missing");
        let error = read_task_registry(Some(empty_root.to_string_lossy().to_string())).unwrap_err();
        assert!(error.starts_with("TASK_REGISTRY_UNVERIFIED"), "{error}");
        assert!(
            resolve_root(Some("relative/path")).is_err(),
            "a relative spike root must never be accepted"
        );
        let _ = fs::remove_dir_all(&base);
        let _ = fs::remove_dir_all(&empty_root);
    }

    #[test]
    fn default_root_is_the_spike_tree_and_env_wins() {
        let default = compiled_default_root();
        assert!(default.to_string_lossy().contains("TASK-I0.1-001/src-tauri"));
        std::env::set_var(SPIKE_ROOT_ENV, "/tmp");
        let (resolved, source) = resolve_root(None).unwrap();
        assert_eq!(source, "env");
        assert!(resolved.ends_with("tmp"), "{}", resolved.display());
        std::env::remove_var(SPIKE_ROOT_ENV);
        let (resolved, source) = resolve_root(None).unwrap();
        assert_eq!(source, "default");
        assert!(resolved.ends_with(Path::new("spikes/i0.1")), "{}", resolved.display());
        assert!(resolved.is_dir());
        assert!(resolve_root(Some("relative/path")).is_err());
    }
}
