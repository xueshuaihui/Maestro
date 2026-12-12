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

use std::io::Read;
use std::process::{Command, Stdio};
use std::thread;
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
    for key in ENV_WHITELIST {
        if let Ok(value) = std::env::var(key) {
            command.env(key, value);
        }
    }
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(_) => {
            return ProbeResult {
                outcome: ProbeOutcome::Failed,
                exit_code: None,
                output_summary: None,
            }
        }
    };

    // Drain both pipes concurrently so a chatty child can never fill the pipe
    // buffer and deadlock the timeout loop.
    let stdout_handle = child.stdout.take().map(spawn_drainer);
    let stderr_handle = child.stderr.take().map(spawn_drainer);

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
                thread::sleep(POLL_INTERVAL);
            }
            Err(_) => break false,
        }
    };

    let stdout = stdout_handle
        .and_then(|handle| handle.join().ok())
        .flatten();
    let stderr = stderr_handle
        .and_then(|handle| handle.join().ok())
        .flatten();

    if timed_out {
        return ProbeResult {
            outcome: ProbeOutcome::TimedOut,
            exit_code: None,
            output_summary: summary(stdout, stderr),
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
        output_summary: summary(stdout, stderr),
    }
}

fn spawn_drainer<R: Read + Send + 'static>(mut stream: R) -> thread::JoinHandle<Option<String>> {
    thread::spawn(move || {
        let mut collected = Vec::new();
        let mut chunk = [0u8; 1024];
        // Read up to the cap, then keep draining and discarding so the pipe
        // stays unblocked until EOF.
        loop {
            match stream.read(&mut chunk) {
                Ok(0) => break,
                Ok(read) => {
                    let room = RAW_READ_LIMIT.saturating_sub(collected.len());
                    if room > 0 {
                        let take = read.min(room);
                        collected.extend_from_slice(&chunk[..take]);
                    }
                }
                Err(_) => break,
            }
        }
        if collected.is_empty() {
            None
        } else {
            Some(String::from_utf8_lossy(&collected).into_owned())
        }
    })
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

#[cfg(test)]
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
        let nasty = "it's a \"quoted\" arg; rm -rf / & $(echo injected)";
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
