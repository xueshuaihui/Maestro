//! Shared utilities for `worktree-spike` (TASK-I0.1-007): Win32 environment
//! self-healing (TASK-I0.1-002/003 env_clear lesson), minimal child
//! environments, temp-dir management and UTC time formatting.
//!
//! All text output is ASCII/UTF-8; nothing here ever echoes an environment
//! dump or a secret value.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

// ── Win32 environment reconstruction (borrowed from TASK-I0.1-003) ──────────

/// Derive `C:\Windows` from the system directory (pure string logic, tested).
pub fn system_root_from_system_dir(system_dir: &str) -> Option<String> {
    const SUFFIX: &str = "\\system32";
    let lower = system_dir.to_ascii_lowercase();
    let stem = lower.strip_suffix(SUFFIX)?;
    if stem.is_empty() {
        return None;
    }
    Some(system_dir[..stem.len()].to_string())
}

/// Windows-only: restore SystemRoot/windir in *this* process when a launcher
/// stripped the environment. Must run before anything reads these variables.
#[cfg(windows)]
pub fn ensure_minimal_win32_environment() {
    use windows_sys::Win32::System::Environment::SetEnvironmentVariableW;
    use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;

    fn wide(text: &str) -> Vec<u16> {
        use std::os::windows::ffi::OsStrExt;
        let mut out: Vec<u16> = std::ffi::OsStr::new(text).encode_wide().collect();
        out.push(0);
        out
    }

    if std::env::var_os("SystemRoot").is_some() {
        return;
    }
    // SAFETY: `buf` is a writable buffer of `buf.len()` u16s for the duration
    // of the call; `GetSystemDirectoryW` NUL-terminates its output.
    let mut buf = [0u16; 512];
    let len = unsafe { GetSystemDirectoryW(buf.as_mut_ptr(), buf.len() as u32) };
    if len == 0 || len as usize >= buf.len() {
        return;
    }
    let system_dir = String::from_utf16_lossy(&buf[..len as usize]);
    let Some(root) = system_root_from_system_dir(&system_dir) else {
        return;
    };
    // SAFETY: both strings are NUL-terminated UTF-16 buffers that outlive the call.
    unsafe {
        SetEnvironmentVariableW(wide("SystemRoot").as_ptr(), wide(&root).as_ptr());
    }
    if std::env::var_os("windir").is_none() {
        // SAFETY: as above.
        unsafe {
            SetEnvironmentVariableW(wide("windir").as_ptr(), wide(&root).as_ptr());
        }
    }
}

#[cfg(not(windows))]
pub fn ensure_minimal_win32_environment() {}

#[cfg(windows)]
fn system_directory() -> Option<String> {
    use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;
    // SAFETY: `buf` is a writable buffer of `buf.len()` u16s; the API
    // NUL-terminates its output.
    let mut buf = [0u16; 512];
    let len = unsafe { GetSystemDirectoryW(buf.as_mut_ptr(), buf.len() as u32) };
    if len == 0 || len as usize >= buf.len() {
        return None;
    }
    Some(String::from_utf16_lossy(&buf[..len as usize]))
}

#[cfg(not(windows))]
fn system_directory() -> Option<String> {
    None
}

/// Resolve a shell folder without touching the environment (works under an
/// empty process environment, unlike %USERPROFILE% lookups).
#[cfg(windows)]
fn shell_folder(csidl: i32) -> Option<String> {
    use windows_sys::Win32::UI::Shell::SHGetFolderPathW;
    // SAFETY: `buf` is a writable buffer of `buf.len()` u16s for the duration
    // of the call; SHGetFolderPathW NUL-terminates on success.
    let mut buf = [0u16; 1024];
    let hr = unsafe {
        SHGetFolderPathW(std::ptr::null_mut(), csidl, std::ptr::null_mut(), 0, buf.as_mut_ptr())
    };
    if hr < 0 {
        return None;
    }
    let len = buf.iter().position(|&c| c == 0).unwrap_or(0);
    if len == 0 {
        return None;
    }
    Some(String::from_utf16_lossy(&buf[..len]))
}

#[cfg(not(windows))]
fn shell_folder(_csidl: i32) -> Option<String> {
    None
}

fn env_or(name: &str, fallback: Option<String>) -> Option<String> {
    match std::env::var(name) {
        Ok(v) if !v.is_empty() => Some(v),
        _ => fallback.filter(|v| !v.is_empty()),
    }
}

pub fn user_profile_dir() -> Option<String> {
    #[cfg(windows)]
    {
        const CSIDL_PROFILE: i32 = 0x0028;
        env_or("USERPROFILE", shell_folder(CSIDL_PROFILE))
    }
    #[cfg(not(windows))]
    {
        env_or("USERPROFILE", None)
    }
}

fn local_app_data_dir() -> Option<String> {
    #[cfg(windows)]
    {
        const CSIDL_LOCAL_APPDATA: i32 = 0x001C;
        env_or("LOCALAPPDATA", shell_folder(CSIDL_LOCAL_APPDATA))
    }
    #[cfg(not(windows))]
    {
        env_or("LOCALAPPDATA", None)
    }
}

fn roaming_app_data_dir() -> Option<String> {
    #[cfg(windows)]
    {
        const CSIDL_APPDATA: i32 = 0x001A;
        env_or("APPDATA", shell_folder(CSIDL_APPDATA))
    }
    #[cfg(not(windows))]
    {
        env_or("APPDATA", None)
    }
}

pub fn split_drive(path: &str) -> (String, String) {
    let bytes = path.as_bytes();
    if bytes.len() >= 2 && bytes[1] == b':' {
        (path[..2].to_string(), path[2..].to_string())
    } else {
        (String::new(), path.to_string())
    }
}

fn system_root() -> String {
    if let Some(dir) = system_directory() {
        if let Some(root) = system_root_from_system_dir(&dir) {
            return root;
        }
    }
    std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_string())
}

/// The minimal environment git/node children need (002/003 env_clear lesson).
/// Git additionally gets HOME + isolated GIT_CONFIG_* overrides (see gitx.rs).
pub fn minimal_child_env() -> BTreeMap<String, String> {
    let mut env = BTreeMap::new();
    let root = system_root();
    env.insert("SYSTEMROOT".to_string(), root.clone());
    let (drive, _) = split_drive(&root);
    env.insert(
        "SYSTEMDRIVE".to_string(),
        if drive.is_empty() { "C:".to_string() } else { drive },
    );
    env.insert(
        "COMSPEC".to_string(),
        std::env::var("COMSPEC").unwrap_or_else(|_| format!("{root}\\System32\\cmd.exe")),
    );
    env.insert("PATH".to_string(), format!("{root};{root}\\System32"));

    if let Some(profile) = user_profile_dir() {
        env.insert("USERPROFILE".to_string(), profile.clone());
        let (home_drive, home_path) = split_drive(&profile);
        if !home_drive.is_empty() {
            env.insert("HOMEDRIVE".to_string(), home_drive);
            env.insert("HOMEPATH".to_string(), home_path);
        }
    }
    if let Some(local) = local_app_data_dir() {
        env.insert("LOCALAPPDATA".to_string(), local.clone());
    }
    if let Some(roaming) = roaming_app_data_dir() {
        env.insert("APPDATA".to_string(), roaming);
    }
    // TEMP/TMP: prefer <LOCALAPPDATA>\Temp when it exists, otherwise derive
    // from USERPROFILE (never %SystemRoot%, which a non-admin cannot write).
    let temp = temp_base();
    env.insert("TEMP".to_string(), temp.to_string_lossy().into_owned());
    env.insert("TMP".to_string(), temp.to_string_lossy().into_owned());
    env
}

// ── temp directory management ────────────────────────────────────────────────

/// Writable temp base: %LOCALAPPDATA%\Temp when present, else std::env::temp_dir.
pub fn temp_base() -> PathBuf {
    let local = local_app_data_dir().map(|l| PathBuf::from(l).join("Temp"));
    if let Some(dir) = local {
        if dir.is_dir() {
            return dir;
        }
    }
    if let Some(profile) = user_profile_dir() {
        let dir = PathBuf::from(&profile)
            .join("AppData")
            .join("Local")
            .join("Temp");
        if dir.is_dir() {
            return dir;
        }
    }
    std::env::temp_dir()
}

/// Stable-ish unique id without external crates: pid + boot-relative nanos.
pub fn unique_id() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{}-{:x}", std::process::id(), nanos)
}

/// Create `<temp_base>/maestro-i0.1-007-<label>-<id>`.
pub fn create_temp_workspace(label: &str) -> std::io::Result<PathBuf> {
    let dir = temp_base().join(format!("maestro-i0.1-007-{label}-{}", unique_id()));
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

/// Best-effort recursive removal (verify is read-only *outside* its temp root).
pub fn remove_temp_workspace(dir: &Path) -> bool {
    if dir
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.starts_with("maestro-i0.1-007-"))
    {
        std::fs::remove_dir_all(dir).is_ok()
    } else {
        false
    }
}

// ── UTC time formatting ──────────────────────────────────────────────────────

pub fn now_utc() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    format_utc(secs)
}

pub fn format_utc(secs: i64) -> String {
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
    // civil year.
    (y + i64::from(m <= 2), m, d)
}

// ── byte helpers ─────────────────────────────────────────────────────────────

pub fn line_count(stdout: &[u8]) -> usize {
    let newlines = stdout.iter().filter(|&&b| b == b'\n').count();
    let trailing = stdout.last().map(|&b| b != b'\n').unwrap_or(false);
    newlines + usize::from(trailing)
}

pub fn contains(bytes: &[u8], needle: &[u8]) -> bool {
    bytes.windows(needle.len()).any(|w| w == needle)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_root_is_derived_from_the_system_directory() {
        assert_eq!(
            system_root_from_system_dir(r"C:\Windows\System32").as_deref(),
            Some(r"C:\Windows")
        );
        assert_eq!(
            system_root_from_system_dir(r"C:\wInDoWs\SYSTEM32").as_deref(),
            Some(r"C:\wInDoWs")
        );
        assert_eq!(system_root_from_system_dir(r"\System32"), None);
        assert_eq!(system_root_from_system_dir(r"C:\Windows"), None);
        assert_eq!(system_root_from_system_dir(""), None);
    }

    #[test]
    fn split_drive_extracts_drive_and_rest() {
        assert_eq!(
            split_drive(r"C:\Users\x"),
            (r"C:".to_string(), r"\Users\x".to_string())
        );
        assert_eq!(split_drive(r"\Users\x"), (String::new(), r"\Users\x".to_string()));
        assert_eq!(split_drive(""), (String::new(), String::new()));
    }

    #[test]
    fn utc_formatting_matches_known_epoch() {
        // 0 -> 1970-01-01T00:00:00Z
        assert_eq!(format_utc(0), "1970-01-01T00:00:00Z");
        // 2026-12-06T00:00:00Z = 1796515200
        assert_eq!(format_utc(1_796_515_200), "2026-12-06T00:00:00Z");
        // Leap-year boundary: 2024-02-29T12:00:00Z = 1709208000
        assert_eq!(format_utc(1_709_208_000), "2024-02-29T12:00:00Z");
    }

    #[test]
    fn temp_workspace_lifecycle_round_trips() {
        let dir = create_temp_workspace("unit-test").expect("create");
        assert!(dir.is_dir());
        let name = dir.file_name().unwrap_or_default().to_string_lossy().into_owned();
        assert!(name.starts_with("maestro-i0.1-007-"));
        assert!(remove_temp_workspace(&dir));
        assert!(!dir.exists());
        // Guard: never remove anything that is not our own prefix.
        assert!(!remove_temp_workspace(Path::new(r"C:\Windows")));
        assert!(!remove_temp_workspace(Path::new("relative-path")));
    }

    #[test]
    fn line_count_counts_newlines_and_trailing_chunk() {
        assert_eq!(line_count(b""), 0);
        assert_eq!(line_count(b"x\n"), 1);
        assert_eq!(line_count(b"x\ny"), 2);
        assert_eq!(line_count(b"x\ny\n"), 2);
    }

    #[test]
    fn contains_finds_needle_and_survives_short_haystacks() {
        assert!(contains(b"secret here", b"secret"));
        assert!(!contains(b"clean", b"secret"));
        assert!(!contains(b"", b"secret"));
    }

    #[cfg(windows)]
    #[test]
    fn minimal_child_env_has_the_required_vars() {
        ensure_minimal_win32_environment();
        let env = minimal_child_env();
        for key in ["SYSTEMROOT", "SYSTEMDRIVE", "COMSPEC", "PATH", "TEMP", "TMP"] {
            assert!(
                env.get(key).is_some_and(|v| !v.is_empty()),
                "missing {key}"
            );
        }
        if let Some(profile) = env.get("USERPROFILE") {
            let (drive, rest) = split_drive(profile);
            assert!(!drive.is_empty());
            assert!(rest.starts_with('\\'));
            assert_eq!(env.get("HOMEDRIVE").map(String::as_str), Some(drive.as_str()));
        }
    }
}
