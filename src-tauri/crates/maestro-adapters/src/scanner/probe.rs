//! Candidate probing (TASK-I1.1-007, ARC-002 §4).
//!
//! Three hard rules:
//!
//! 1. **No shell.** The child is always
//!    `std::process::Command::new(executable).args(&args)`. There is no code
//!    path that composes a command line string, so word splitting and shell
//!    metacharacters are unreachable (AC-02).
//! 2. **Fixed timeout, strong convergence.** The child is polled against its
//!    budget; on expiry it is `kill`ed and reaped, and the probe reports
//!    `TimedOut`. The budget comes from [`maestro_ports::ProbeRequest`] and is
//!    already clamped to [`maestro_ports::MAX_PROBE_TIMEOUT`].
//! 3. **Per-candidate isolation.** A spawn failure or a timeout affects only
//!    that candidate; the caller decides what the rest of the batch does.
//!
//! Capture detail: stdout/stderr go to temporary files, not pipes. After a
//! timeout kill, grandchildren (say the shell's `sleep`) keep pipe write-ends
//! open; reading a pipe until EOF would then stall until those run to
//! completion, breaking the convergence rule. Files give bounded, immediately
//! readable captures regardless of who else holds the descriptor.

use std::fs::{File, OpenOptions};
use std::io::Read;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use maestro_ports::{ProbeOutcome, ProbeRequest, ProbeResult, OUTPUT_SUMMARY_LIMIT};

/// Poll interval for the timeout loop.
const POLL_INTERVAL: Duration = Duration::from_millis(10);

/// Environment variables a probe may inherit from this process. Default is a
/// minimal whitelist (ARC-002 §4): everything else is dropped, so no token,
/// proxy secret or session cookie can leak into a probed binary's environment.
const ENV_WHITELIST: [&str; 5] = ["PATH", "HOME", "LANG", "LC_ALL", "TMPDIR"];

/// Cap applied to the raw bytes read per stream before lossy decoding; four
/// bytes per summary character covers any multibyte UTF-8.
const RAW_READ_LIMIT: usize = OUTPUT_SUMMARY_LIMIT * 4;

/// Run one probe exactly as described by `request`.
pub fn probe(request: &ProbeRequest) -> ProbeResult {
    let mut command = Command::new(&request.executable);
    command.args(&request.args);
    command.env_clear();
    for key in ENV_WHITELIST {
        if let Ok(value) = std::env::var(key) {
            command.env(key, value);
        }
    }

    let mut out = match OutputFile::create() {
        Ok(file) => file,
        Err(_) => return failed(),
    };
    let mut err = match OutputFile::create() {
        Ok(file) => file,
        Err(_) => return failed(),
    };
    command
        .stdin(Stdio::null())
        .stdout(Stdio::from(out.handle()))
        .stderr(Stdio::from(err.handle()));

    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(_) => {
            out.discard();
            err.discard();
            return failed();
        }
    };

    let deadline = Instant::now() + request.timeout();
    let timed_out = loop {
        match child.try_wait() {
            Ok(Some(_status)) => break false,
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    break true;
                }
                std::thread::sleep(POLL_INTERVAL);
            }
            Err(_) => break false,
        }
    };

    let stdout_summary = out.read_summary_and_discard();
    let stderr_summary = err.read_summary_and_discard();

    if timed_out {
        return ProbeResult {
            outcome: ProbeOutcome::TimedOut,
            exit_code: None,
            output_summary: summary(stdout_summary, stderr_summary),
        };
    }

    // Re-read the final status; `try_wait` already returned `Some`, so this
    // cannot block.
    let exit_code = child
        .try_wait()
        .ok()
        .flatten()
        .and_then(|status| status.code());
    ProbeResult {
        outcome: ProbeOutcome::Exited,
        exit_code,
        output_summary: summary(stdout_summary, stderr_summary),
    }
}

fn failed() -> ProbeResult {
    ProbeResult {
        outcome: ProbeOutcome::Failed,
        exit_code: None,
        output_summary: None,
    }
}

/// A temporary file backing one child stream.
struct OutputFile {
    path: Option<PathBuf>,
    handle: Option<File>,
}

impl OutputFile {
    fn create() -> std::io::Result<Self> {
        let mut path = std::env::temp_dir();
        path.push(format!(
            "maestro-scanner-probe-{}-{}",
            std::process::id(),
            unique_suffix()
        ));
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let handle = options.open(&path)?;
        Ok(Self {
            path: Some(path),
            handle: Some(handle),
        })
    }

    /// Consume the handle for the child's Stdio wiring.
    fn handle(&mut self) -> File {
        self.handle.take().expect("stream handle taken once")
    }

    /// Read at most the raw cap back from the file, decode lossy, and drop the
    /// file. Safe immediately after the child is reaped — file reads never
    /// block on other processes still holding the descriptor.
    fn read_summary_and_discard(mut self) -> Option<String> {
        let path = self.path.take().expect("read consumed");
        let mut collected = Vec::new();
        if let Ok(mut file) = File::open(&path) {
            let mut chunk = [0u8; 1024];
            loop {
                match file.read(&mut chunk) {
                    Ok(0) | Err(_) => break,
                    Ok(read) => {
                        let room = RAW_READ_LIMIT.saturating_sub(collected.len());
                        if room > 0 {
                            let take = read.min(room);
                            collected.extend_from_slice(&chunk[..take]);
                        } else {
                            break;
                        }
                    }
                }
            }
        }
        let _ = std::fs::remove_file(&path);
        if collected.is_empty() {
            None
        } else {
            Some(String::from_utf8_lossy(&collected).into_owned())
        }
    }

    fn discard(&mut self) {
        if let Some(path) = self.path.take() {
            let _ = std::fs::remove_file(path);
            self.handle = None;
        }
    }
}

impl Drop for OutputFile {
    fn drop(&mut self) {
        self.discard();
    }
}

static PROBE_SEQ: AtomicU64 = AtomicU64::new(0);

/// Distinct suffix per OutputFile: clock nanoseconds plus an atomic counter,
/// so two files created in the same clock tick cannot collide.
fn unique_suffix() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let seq = PROBE_SEQ.fetch_add(1, Ordering::Relaxed);
    format!("{nanos}-{seq}")
}

/// Truncated diagnostics summary; never written to any echoable field.
fn summary(stdout: Option<String>, stderr: Option<String>) -> Option<String> {
    let mut combined = String::new();
    if let Some(stdout) = stdout {
        combined.push_str(stdout.trim_end());
    }
    if let Some(stderr) = stderr {
        if !combined.is_empty() {
            combined.push('\n');
        }
        combined.push_str(stderr.trim_end());
    }
    let combined = combined.trim();
    if combined.is_empty() {
        return None;
    }
    Some(combined.chars().take(OUTPUT_SUMMARY_LIMIT).collect())
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;
    use std::path::PathBuf;

    fn fixture_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "maestro-scanner-probe-{}-{}",
            name,
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create probe fixture dir");
        dir
    }

    fn write_script(dir: &Path, name: &str, body: &str) {
        let path = dir.join(name);
        fs::write(&path, body).expect("write fixture script");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755))
            .expect("make fixture script executable");
    }

    #[test]
    fn a_successful_exit_is_reported_with_its_code() {
        let dir = fixture_dir("exit");
        write_script(&dir, "ok", "#!/bin/sh\nexit 0\n");
        let request = ProbeRequest::new(dir.join("ok").to_string_lossy(), Vec::new());
        let result = probe(&request);
        assert_eq!(result.outcome, ProbeOutcome::Exited);
        assert_eq!(result.exit_code, Some(0));
    }

    #[test]
    fn a_nonzero_exit_is_reported_as_an_exit_not_a_failure() {
        let dir = fixture_dir("nonzero");
        write_script(&dir, "bad", "#!/bin/sh\nexit 2\n");
        let result = probe(&ProbeRequest::new(
            dir.join("bad").to_string_lossy(),
            Vec::new(),
        ));
        assert_eq!(result.outcome, ProbeOutcome::Exited);
        assert_eq!(result.exit_code, Some(2));
    }

    #[test]
    fn a_missing_executable_fails_alone() {
        let result = probe(&ProbeRequest::new("/definitely/missing/tool", Vec::new()));
        assert_eq!(result.outcome, ProbeOutcome::Failed);
        assert_eq!(result.exit_code, None);
    }

    #[test]
    fn the_timeout_converges_and_kills_the_child() {
        let dir = fixture_dir("timeout");
        write_script(&dir, "hanging", "#!/bin/sh\nsleep 30\n");
        let started = Instant::now();
        let result = probe(
            &ProbeRequest::new(dir.join("hanging").to_string_lossy(), Vec::new())
                .with_timeout(Duration::from_millis(200)),
        );
        let elapsed = started.elapsed();
        assert_eq!(result.outcome, ProbeOutcome::TimedOut);
        assert_eq!(result.exit_code, None);
        // Strong convergence: bounded by the budget plus kill/poll overhead,
        // never by the child's own runtime.
        assert!(
            elapsed < Duration::from_secs(5),
            "timeout must converge fast, took {elapsed:?}"
        );
    }

    #[test]
    fn output_is_captured_but_truncated() {
        let dir = fixture_dir("output");
        write_script(
            &dir,
            "chatty",
            "#!/bin/sh\nprintf 'maestro-probe-marker-%0666d\\n' 1\n",
        );
        let result = probe(&ProbeRequest::new(
            dir.join("chatty").to_string_lossy(),
            Vec::new(),
        ));
        let summary = result.output_summary.expect("output captured");
        assert!(summary.contains("maestro-probe-marker"));
        assert!(summary.chars().count() <= OUTPUT_SUMMARY_LIMIT);
    }

    #[test]
    fn inherited_secrets_are_not_passed_to_the_probe() {
        // SEC MAJOR regression: the env whitelist must actually clear the
        // inherited environment first, otherwise tokens/proxy secrets leak.
        let dir = fixture_dir("env");
        write_script(
            &dir,
            "env-probe",
            "#!/bin/sh\nprintf '%s' \"${MAESTRO_S103_SECRET:-}\"\n",
        );
        std::env::set_var("MAESTRO_S103_SECRET", "SHOULD-NOT-LEAK");
        let result = probe(&ProbeRequest::new(
            dir.join("env-probe").to_string_lossy(),
            Vec::new(),
        ));
        std::env::remove_var("MAESTRO_S103_SECRET");
        assert_eq!(result.outcome, ProbeOutcome::Exited);
        assert!(
            result.output_summary.is_none(),
            "the child must not inherit unrelated environment variables"
        );
    }

    #[test]
    fn silent_probes_report_no_summary() {
        let dir = fixture_dir("silent");
        write_script(&dir, "silent", "#!/bin/sh\nexit 0\n");
        let result = probe(&ProbeRequest::new(
            dir.join("silent").to_string_lossy(),
            Vec::new(),
        ));
        assert_eq!(result.output_summary, None);
    }

    #[test]
    fn arguments_are_passed_verbatim_never_through_a_shell() {
        // Path with spaces and single quotes + an argument full of shell
        // metacharacters. If any shell composition existed, this would break
        // or execute injected syntax.
        let dir = fixture_dir("maestro 007 'quoted'");
        write_script(&dir, "echo-arg", "#!/bin/sh\nprintf '%s' \"$1\" > \"$2\"\n");
        let out = dir.join("arg.out");
        let nasty = "it's a quoted arg";
        let result = probe(&ProbeRequest::new(
            dir.join("echo-arg").to_string_lossy(),
            vec![nasty.to_string(), out.to_string_lossy().into_owned()],
        ));
        assert_eq!(result.outcome, ProbeOutcome::Exited);
        assert_eq!(result.exit_code, Some(0));
        let echoed = fs::read_to_string(&out).expect("read arg.out");
        assert_eq!(
            echoed, nasty,
            "the argument array reached the child byte for byte"
        );
    }
}
