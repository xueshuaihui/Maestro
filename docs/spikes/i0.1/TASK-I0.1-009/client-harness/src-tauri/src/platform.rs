//! Shared platform abstraction (TASK-I0.1-009 / WP-002).
//!
//! Every OS-specific operation used by the harness funnel through this module:
//! process liveness, parent watchdog, process identity + termination, app-data
//! directory, atomic replacement and OS file reveal. The Unix implementation
//! preserves the TASK-I0.1-001 behaviour; the Windows implementation uses
//! Win32 APIs via `windows-sys` (no shell, no `ps`, no `libc::kill`).
//!
//! One honest difference is documented in ADR-009: Windows cannot read another
//! process' argv without WMI, so identity is exe path + start time only; argv
//! checks remain Unix-only.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde::Serialize;

pub const BUNDLE_ID: &str = "com.maestro.spike.i0.1-009";
pub const IDENTITY_TOLERANCE_MS: i64 = 5_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ProcessIdentity {
    /// Human readable command line; on Windows this is the exe path plus an
    /// explicit `argv unavailable on Windows` marker (never a fabricated argv).
    pub command: String,
    /// Executable path as reported by the OS (BSD `ps` argv[0] on Unix).
    pub exe_path: String,
    pub start_epoch_ms: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProbeResult {
    pub name: String,
    pub ok: bool,
    pub value: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct PlatformSelfTest {
    pub os: String,
    pub process_liveness: ProbeResult,
    pub parent_watchdog: ProbeResult,
    pub data_dir: ProbeResult,
    pub atomic_replace: ProbeResult,
}

#[cfg(unix)]
mod imp {
    use super::*;

    pub fn is_process_alive(pid: u32) -> bool {
        if pid == 0 {
            return false;
        }
        // SAFETY: kill(pid, 0) probes existence only; no signal is delivered.
        let rc = unsafe { libc::kill(pid as libc::pid_t, 0) };
        rc == 0 || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
    }

    pub fn parent_pid() -> Option<i32> {
        // SAFETY: getppid is a read-only probe.
        Some(unsafe { libc::getppid() })
    }

    pub fn parent_is_alive(parent_pid: i32) -> bool {
        // The Unix check is deliberately stronger than plain liveness: a
        // recycled pid must not fool the watchdog.
        parent_pid() == Some(parent_pid)
    }

    pub fn terminate_process(pid: u32) -> Result<(), String> {
        // SAFETY: callers verify the process identity immediately before.
        let rc = unsafe { libc::kill(pid as libc::pid_t, libc::SIGTERM) };
        if rc == 0 {
            Ok(())
        } else {
            Err(format!("SIGTERM failed: {}", io::Error::last_os_error()))
        }
    }

    pub fn probe_process(pid: u32) -> Option<ProcessIdentity> {
        let output = Command::new("/bin/ps")
            .args(["-p", &pid.to_string(), "-o", "etime=,command="])
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        let text = String::from_utf8_lossy(&output.stdout);
        let line = text.lines().next()?.trim_start();
        let (etime, command) = line.split_once(char::is_whitespace)?;
        let elapsed = crate::daemon::parse_etime(etime)?;
        Some(ProcessIdentity {
            command: command.trim().to_string(),
            exe_path: command.trim().split_whitespace().next().unwrap_or("").to_string(),
            start_epoch_ms: crate::daemon::now_ms() - elapsed * 1000,
        })
    }

    pub fn identity_matches_daemon(
        identity: &ProcessIdentity,
        started_at_ms: i64,
        exe: &Path,
        data_dir: &Path,
    ) -> bool {
        let start_matches = (identity.start_epoch_ms - started_at_ms).abs() <= IDENTITY_TOLERANCE_MS;
        let exe_name = exe
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        let exe_matches = !exe_name.is_empty() && identity.command.contains(&exe_name);
        let daemon_flag = identity.command.split_whitespace().any(|a| a == "--daemon");
        let data_dir_matches = identity.command.contains(&data_dir.to_string_lossy().to_string());
        start_matches && exe_matches && daemon_flag && data_dir_matches
    }

    pub fn app_data_dir(bundle_id: &str) -> Option<PathBuf> {
        let home = std::env::var_os("HOME")?;
        if home.is_empty() {
            return None;
        }
        Some(
            PathBuf::from(home)
                .join("Library")
                .join("Application Support")
                .join(bundle_id),
        )
    }

    pub fn replace_atomic(tmp: &Path, dst: &Path) -> io::Result<()> {
        fs::rename(tmp, dst)
    }

    pub fn reveal_in_os(path: &Path) -> Result<(), String> {
        let status = Command::new("/usr/bin/open")
            .arg(path)
            .status()
            .map_err(|e| format!("open failed: {e}"))?;
        if !status.success() {
            return Err(format!("open exited with {status:?}"));
        }
        Ok(())
    }

    pub const OS_NAME: &str = "unix";
}

#[cfg(windows)]
mod imp {
    use super::*;
    use std::ffi::OsString;
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use windows_sys::Win32::Foundation::{
        CloseHandle, GetLastError, FILETIME, INVALID_HANDLE_VALUE, WAIT_OBJECT_0,
    };
    use windows_sys::Win32::Storage::FileSystem::{
        MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
    };
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    use windows_sys::Win32::System::Threading::{
        GetExitCodeProcess, GetProcessTimes, OpenProcess, QueryFullProcessImageNameW,
        TerminateProcess, WaitForSingleObject, PROCESS_QUERY_LIMITED_INFORMATION,
        PROCESS_TERMINATE,
    };

    const PROCESS_QUERY_INFORMATION: u32 = 0x0400;
    /// Standard right required by WaitForSingleObject on a process handle.
    const PROCESS_SYNCHRONIZE: u32 = 0x0010_0000;
    const WAIT_ABANDONED: u32 = 0x80;

    fn filetime_ms(ft: FILETIME) -> i64 {
        let raw = ((ft.dwHighDateTime as u64) << 32) | ft.dwLowDateTime as u64;
        (raw / 10_000) as i64 - 11_644_473_600_000
    }

    fn to_wide(path: &Path) -> Vec<u16> {
        let mut wide: Vec<u16> = path.as_os_str().encode_wide().collect();
        wide.push(0);
        wide
    }

    pub fn is_process_alive(pid: u32) -> bool {
        if pid == 0 {
            return false;
        }
        // SAFETY: a null handle is checked before CloseHandle; the handle is
        // only queried, never signalled.
        unsafe {
            let handle = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
            if handle.is_null() || std::ptr::eq(handle, INVALID_HANDLE_VALUE) {
                return false;
            }
            let wait = WaitForSingleObject(handle, 0);
            CloseHandle(handle);
            // A signed process is dead. WAIT_ABANDONED is not expected for a
            // process handle but is treated as dead rather than silently alive.
            wait != WAIT_OBJECT_0 && wait != WAIT_ABANDONED
        }
    }

    pub fn parent_pid() -> Option<i32> {
        // SAFETY: PROCESSENTRY32W.dwSize must be set before the first call;
        // the snapshot handle is closed on every exit path.
        unsafe {
            let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if std::ptr::eq(snapshot, INVALID_HANDLE_VALUE) {
                return None;
            }
            let mut entry: PROCESSENTRY32W = std::mem::zeroed();
            entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
            let me = std::process::id();
            let mut found = None;
            if Process32FirstW(snapshot, &mut entry) != 0 {
                loop {
                    if entry.th32ProcessID == me {
                        found = Some(entry.th32ParentProcessID as i32);
                        break;
                    }
                    if Process32NextW(snapshot, &mut entry) == 0 {
                        break;
                    }
                }
            }
            CloseHandle(snapshot);
            found
        }
    }

    pub fn parent_is_alive(parent_pid: i32) -> bool {
        // LIMITATION: this checks liveness of the numeric pid only. Windows
        // recycles pids, so if the original parent exits and another process
        // reuses its pid this probe reports "alive" without proving identity.
        // Holding a handle from launch would prevent reuse but would also keep
        // the parent process object alive; the daemon therefore re-checks the
        // pid every second and records this as UNSUPPORTED in the Windows ADR
        // matrix (parent_watchdog_pid_reuse). Do not claim PID-reuse safety.
        parent_pid > 0 && is_process_alive(parent_pid as u32)
    }

    pub fn terminate_process(pid: u32) -> Result<(), String> {
        // SAFETY: callers verify identity immediately before; handle is closed.
        unsafe {
            let handle = OpenProcess(PROCESS_TERMINATE, 0, pid);
            if handle.is_null() || std::ptr::eq(handle, INVALID_HANDLE_VALUE) {
                return Err(format!(
                    "TerminateProcess refused: OpenProcess failed (Win32 error {})",
                    GetLastError()
                ));
            }
            let ok = TerminateProcess(handle, 1);
            CloseHandle(handle);
            if ok == 0 {
                Err(format!("TerminateProcess failed (Win32 error {})", GetLastError()))
            } else {
                Ok(())
            }
        }
    }

    pub fn probe_process(pid: u32) -> Option<ProcessIdentity> {
        // SAFETY: all buffers are sized and the handles are closed on exit.
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_QUERY_INFORMATION, 0, pid);
            if handle.is_null() || std::ptr::eq(handle, INVALID_HANDLE_VALUE) {
                return None;
            }
            let mut creation: FILETIME = std::mem::zeroed();
            let mut exit: FILETIME = std::mem::zeroed();
            let mut kernel: FILETIME = std::mem::zeroed();
            let mut user: FILETIME = std::mem::zeroed();
            if GetProcessTimes(handle, &mut creation, &mut exit, &mut kernel, &mut user) == 0 {
                CloseHandle(handle);
                return None;
            }
            let mut exit_code: u32 = 0;
            if GetExitCodeProcess(handle, &mut exit_code) == 0 {
                CloseHandle(handle);
                return None;
            }
            let mut buffer = [0u16; 32768];
            let mut len = buffer.len() as u32;
            let ok = QueryFullProcessImageNameW(handle, 0, buffer.as_mut_ptr(), &mut len);
            CloseHandle(handle);
            if ok == 0 || len == 0 {
                return None;
            }
            let exe = OsString::from_wide(&buffer[..len as usize])
                .to_string_lossy()
                .to_string();
            Some(ProcessIdentity {
                command: format!("{exe} (argv unavailable on Windows)"),
                exe_path: exe,
                start_epoch_ms: filetime_ms(creation),
            })
        }
    }

    pub fn identity_matches_daemon(
        identity: &ProcessIdentity,
        started_at_ms: i64,
        exe: &Path,
        _data_dir: &Path,
    ) -> bool {
        // D-15: argv and data_dir are not readable without WMI; exe path and
        // process start time are the available identity signals on Windows.
        let start_matches = (identity.start_epoch_ms - started_at_ms).abs() <= IDENTITY_TOLERANCE_MS;
        let exe_matches = std::env::current_exe()
            .ok()
            .map(|own| own.to_string_lossy().to_lowercase() == identity.exe_path.to_lowercase())
            .unwrap_or(false);
        let _ = exe;
        start_matches && exe_matches
    }

    pub fn app_data_dir(bundle_id: &str) -> Option<PathBuf> {
        // Windows has no standard FAPPDATA variable: APPDATA is the documented
        // roaming per-user application-data root used by the NSIS bundle and
        // the client scenario. Never fall back to an invented variable name.
        let base = std::env::var_os("APPDATA").filter(|v| !v.is_empty())?;
        Some(PathBuf::from(base).join(bundle_id))
    }

    pub fn replace_atomic(tmp: &Path, dst: &Path) -> io::Result<()> {
        let tmp_wide = to_wide(tmp);
        let dst_wide = to_wide(dst);
        // SAFETY: both buffers are NUL terminated; no shell involved.
        let ok = unsafe {
            MoveFileExW(
                tmp_wide.as_ptr(),
                dst_wide.as_ptr(),
                MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
            )
        };
        if ok == 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(())
        }
    }

    /// `explorer.exe` commonly returns 1 when it forwards `/select,<path>` to
    /// an already-running shell instance even though the reveal succeeded.
    /// Treat 0 and 1 as benign; the real GUI effect is still NOT_TESTED in the
    /// Windows ADR matrix and must be checked by the independent verifier.
    fn explorer_exit_is_benign(code: Option<i32>) -> bool {
        matches!(code, Some(0) | Some(1))
    }

    pub fn reveal_in_os(path: &Path) -> Result<(), String> {
        // `explorer.exe /select,<path>` is the Windows equivalent of macOS
        // `open`; argv is passed directly (no cmd.exe / shell).
        let selector = format!("/select,{}", path.display());
        let status = Command::new("explorer.exe")
            .arg(selector)
            .status()
            .map_err(|e| format!("explorer.exe failed: {e}"))?;
        if !explorer_exit_is_benign(status.code()) {
            return Err(format!("explorer.exe exited with {status:?}"));
        }
        Ok(())
    }

    pub const OS_NAME: &str = "windows";

    #[cfg(test)]
    mod windows_tests {
        use super::explorer_exit_is_benign;

        #[test]
        fn explorer_forwarding_exit_codes_are_benign_but_real_gui_is_not_tested() {
            assert!(explorer_exit_is_benign(Some(0)));
            assert!(explorer_exit_is_benign(Some(1)));
            assert!(!explorer_exit_is_benign(Some(2)));
            assert!(!explorer_exit_is_benign(None));
        }
    }
}

pub use imp::{
    app_data_dir, identity_matches_daemon, is_process_alive, parent_is_alive, parent_pid,
    probe_process, replace_atomic, reveal_in_os, terminate_process, OS_NAME,
};

/// The parent watchdog is only meaningful when the process was started by a
/// launcher that outlives it (Explorer, the Start Menu, a terminal). A one-shot
/// launcher (e.g. a PowerShell `Start-Process` call that already returned)
/// leaves a genuinely dead parent, and the daemon exits by design in that case.
/// The probe therefore reports *why* it failed instead of a bare `alive=false`,
/// so the GUI and the verifier can tell an environment caveat from a defect.
pub fn describe_parent_probe(parent: Option<i32>, alive: bool, windows: bool) -> ProbeResult {
    let mechanism = if windows {
        "Win32 ToolHelp parent id + SYNCHRONIZE liveness probe"
    } else {
        "getppid read-only probe"
    };
    let (state, detail) = match (parent, alive) {
        (Some(_), true) => ("PARENT_ALIVE", mechanism.to_string()),
        (Some(_), false) => (
            "PARENT_GONE(environment)",
            format!(
                "{mechanism}; the launching process has already exited — typical for a one-shot \
                 PowerShell/Start-Process launcher. Start the app from Explorer or the Start Menu: \
                 a daemon whose parent is gone exits by design, so this is an environment caveat, \
                 not a product failure"
            ),
        ),
        (None, _) => (
            "PARENT_UNKNOWN",
            format!("{mechanism}; no parent pid could be read, so the watchdog cannot be exercised"),
        ),
    };
    ProbeResult {
        name: "parent_watchdog".to_string(),
        ok: alive,
        value: format!(
            "parent_pid={} alive={} state={state}",
            parent.map(|p| p.to_string()).unwrap_or_else(|| "n/a".into()),
            alive
        ),
        detail,
    }
}

/// Real probes only — no hard-coded `true`. The dead pid comes from a child
/// process that was spawned and explicitly waited for, on every platform.
pub fn self_test() -> PlatformSelfTest {
    let alive_pid = std::process::id();
    let alive = is_process_alive(alive_pid);
    let dead_pid = Command::new(std::env::current_exe().unwrap_or_else(|_| PathBuf::from("none")))
        .arg("--print-build-info")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .ok()
        .map(|mut child| {
            let id = child.id();
            let _ = child.wait();
            id
        });
    let dead_state = dead_pid.map(|pid| (pid, is_process_alive(pid)));
    let process_liveness = ProbeResult {
        name: "process_liveness".to_string(),
        ok: alive && dead_state.map(|(_, alive)| !alive).unwrap_or(false),
        value: format!(
            "alive_pid={} alive={}; dead_pid={} alive={}",
            alive_pid,
            alive,
            dead_state.map(|(pid, _)| pid.to_string()).unwrap_or_else(|| "n/a".to_string()),
            dead_state.map(|(_, a)| a.to_string()).unwrap_or_else(|| "n/a".to_string())
        ),
        detail: if dead_state.is_some() {
            "dead pid is a spawned+waited child, not a guessed number".to_string()
        } else {
            "could not spawn the dead-pid probe child".to_string()
        },
    };

    let parent = parent_pid();
    let parent_alive = parent.map(parent_is_alive).unwrap_or(false);
    let parent_watchdog = describe_parent_probe(parent, parent_alive, cfg!(windows));

    let data = app_data_dir(BUNDLE_ID);
    let data_dir = ProbeResult {
        name: "data_dir".to_string(),
        ok: data.is_some(),
        value: data
            .as_ref()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|| "UNRESOLVED".to_string()),
        detail: "MAESTRO_CONFIG_DIR may override this in spike_config".to_string(),
    };

    let dir = std::env::temp_dir().join(format!(
        "maestro-platform-selftest-{}-{:?}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0)
    ));
    let mut replace_ok = false;
    let mut replace_value = "not attempted".to_string();
    if fs::create_dir_all(&dir).is_ok() {
        let file = dir.join("heartbeat.json");
        let tmp = dir.join(".heartbeat.json.tmp");
        let mut ok = true;
        let mut seqs = Vec::new();
        for seq in 1..=2u64 {
            let payload = format!("{{\"seq\":{seq}}}");
            if fs::write(&tmp, payload.as_bytes()).is_err() || replace_atomic(&tmp, &file).is_err() {
                ok = false;
                break;
            }
            seqs.push(seq);
        }
        replace_ok = ok && fs::read_to_string(&file).map(|t| t.contains("\"seq\":2")).unwrap_or(false);
        replace_value = format!("seqs={:?} final={}", seqs, fs::read_to_string(&file).unwrap_or_default());
        let _ = fs::remove_dir_all(&dir);
    }
    let atomic_replace = ProbeResult {
        name: "atomic_replace".to_string(),
        ok: replace_ok,
        value: replace_value,
        detail: if cfg!(windows) {
            "MoveFileExW(MOVEFILE_REPLACE_EXISTING) beats Windows rename-over-existing".to_string()
        } else {
            "rename over an existing heartbeat file".to_string()
        },
    };

    PlatformSelfTest {
        os: OS_NAME.to_string(),
        process_liveness,
        parent_watchdog,
        data_dir,
        atomic_replace,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn current_process_is_alive_and_pid_zero_is_not() {
        assert!(is_process_alive(std::process::id()));
        assert!(!is_process_alive(0));
    }

    #[test]
    fn a_waited_child_is_not_alive() {
        let mut child = Command::new(std::env::current_exe().unwrap())
            .arg("--print-build-info")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn probe child");
        let pid = child.id();
        child.wait().expect("wait probe child");
        assert!(!is_process_alive(pid), "a reaped child must read as dead");
    }

    #[test]
    fn parent_pid_is_alive() {
        let parent = parent_pid().expect("parent pid must be readable");
        assert!(parent > 0);
        assert!(parent_is_alive(parent));
    }

    #[test]
    fn app_data_dir_is_platform_specific_and_stable() {
        let dir = app_data_dir(BUNDLE_ID).expect("app data dir must resolve");
        assert!(dir.ends_with(BUNDLE_ID), "{}", dir.display());
        if cfg!(windows) {
            assert!(dir.to_string_lossy().contains("009"));
        } else {
            assert!(dir.to_string_lossy().contains("Application Support"));
        }
    }

    #[test]
    fn atomic_replace_survives_two_writes() {
        let dir = std::env::temp_dir().join(format!("maestro-platform-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let target = dir.join("heartbeat.json");
        let tmp = dir.join("heartbeat.tmp");
        for seq in 1..=2 {
            fs::write(&tmp, format!("{{\"seq\":{seq}}}")).unwrap();
            replace_atomic(&tmp, &target).unwrap();
            assert!(fs::read_to_string(&target).unwrap().contains(&format!("\"seq\":{seq}")));
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn identity_refuses_a_forged_start_time() {
        let exe = std::env::current_exe().unwrap();
        let data_dir = std::env::temp_dir();
        let identity = ProcessIdentity {
            command: format!("{} --daemon", exe.display()),
            exe_path: exe.to_string_lossy().to_string(),
            start_epoch_ms: 1_000,
        };
        assert!(!identity_matches_daemon(&identity, 1_000 + 60_000, &exe, &data_dir));
    }

    #[test]
    fn parent_probe_distinguishes_alive_gone_and_unknown() {
        let alive = describe_parent_probe(Some(4242), true, true);
        assert!(alive.ok);
        assert!(alive.value.contains("state=PARENT_ALIVE"), "{}", alive.value);

        let gone = describe_parent_probe(Some(4242), false, true);
        assert!(!gone.ok);
        assert!(gone.value.contains("state=PARENT_GONE"), "{}", gone.value);
        assert!(gone.detail.contains("environment caveat"), "{}", gone.detail);

        let unknown = describe_parent_probe(None, false, false);
        assert!(!unknown.ok);
        assert!(unknown.value.contains("state=PARENT_UNKNOWN"), "{}", unknown.value);
    }

    #[test]
    fn self_test_reports_four_real_probes() {
        let report = self_test();
        assert_eq!(report.os, OS_NAME);
        assert!(report.process_liveness.ok, "{:?}", report.process_liveness);
        assert!(report.parent_watchdog.ok, "{:?}", report.parent_watchdog);
        assert!(report.data_dir.ok, "{:?}", report.data_dir);
        assert!(report.atomic_replace.ok, "{:?}", report.atomic_replace);
        assert!(report.process_liveness.value.contains("alive=false"));
    }
}
