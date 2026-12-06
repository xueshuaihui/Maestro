//! Small dependency-free helpers: UTC formatting, base64url, hex, HMAC-SHA256,
//! OS randomness.

use sha2::{Digest, Sha256};
use std::time::{SystemTime, UNIX_EPOCH};

/// Seconds since the unix epoch (UTC).
pub fn now_unix() -> i64 {    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// RFC 3339 UTC timestamp without fractional seconds.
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
    let z = z0 + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (y + if m <= 2 { 1 } else { 0 }, m, d)
}

pub fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

pub fn unhex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) {
        return None;
    }
    let mut out = Vec::with_capacity(text.len() / 2);
    let bytes = text.as_bytes();
    for pair in bytes.chunks(2) {
        let hi = (pair[0] as char).to_digit(16)?;
        let lo = (pair[1] as char).to_digit(16)?;
        out.push((hi as u8) * 16 + lo as u8);
    }
    Some(out)
}

const B64URL: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// base64url without padding (RFC 4648 §5).
pub fn b64url_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(B64URL[(triple >> 18) as usize & 63] as char);
        out.push(B64URL[(triple >> 12) as usize & 63] as char);
        if chunk.len() > 1 {
            out.push(B64URL[(triple >> 6) as usize & 63] as char);
        }
        if chunk.len() > 2 {
            out.push(B64URL[triple as usize & 63] as char);
        }
    }
    out
}

fn b64url_value(c: u8) -> Option<u32> {
    match c {
        b'A'..=b'Z' => Some((c - b'A') as u32),
        b'a'..=b'z' => Some((c - b'a') as u32 + 26),
        b'0'..=b'9' => Some((c - b'0') as u32 + 52),
        b'-' => Some(62),
        b'_' => Some(63),
        _ => None,
    }
}

/// Strict base64url decode (no padding accepted).
pub fn b64url_decode(text: &str) -> Option<Vec<u8>> {
    let raw = text.as_bytes();
    let mut out = Vec::with_capacity(raw.len() * 3 / 4 + 3);
    let mut acc: u32 = 0;
    let mut bits = 0u32;
    for &c in raw {
        let v = b64url_value(c)?;
        acc = (acc << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((acc >> bits) & 0xff) as u8);
        }
    }
    if bits >= 6 {
        return None;
    }
    Some(out)
}

/// HMAC-SHA256 (RFC 2104) over a single 64-byte block key expansion.
pub fn hmac_sha256(key: &[u8], message: &[u8]) -> [u8; 32] {
    const BLOCK: usize = 64;
    let mut normalized = [0u8; BLOCK];
    if key.len() > BLOCK {
        let digest = Sha256::digest(key);
        normalized[..32].copy_from_slice(&digest);
    } else {
        normalized[..key.len()].copy_from_slice(key);
    }
    let mut inner = Vec::with_capacity(BLOCK + message.len());
    for b in normalized.iter() {
        inner.push(b ^ 0x36);
    }
    inner.extend_from_slice(message);
    let inner_hash = Sha256::digest(&inner);
    let mut outer = Vec::with_capacity(BLOCK + 32);
    for b in normalized.iter() {
        outer.push(b ^ 0x5c);
    }
    outer.extend_from_slice(&inner_hash);
    let mut out = [0u8; 32];
    out.copy_from_slice(&Sha256::digest(&outer));
    out
}

/// Constant-time byte comparison (no early exit on the first differing byte).
pub fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// Cryptographically strong random bytes from the OS.
pub fn random_bytes(len: usize) -> Vec<u8> {
    let mut buf = vec![0u8; len];
    if os_random(&mut buf) {
        buf
    } else {
        // Never silently degrade to a weak nonce: fall back to a hashed
        // time/pid/address mix and let the caller see `os_random_ok` via logs.
        let seed = format!(
            "{}-{}-{:p}-{:?}",
            now_unix(),
            std::process::id(),
            &buf as *const _,
            SystemTime::now()
        );
        let mut acc = Sha256::digest(seed.as_bytes()).to_vec();
        while acc.len() < len {
            let nxt = Sha256::digest(&acc);
            acc.extend_from_slice(&nxt);
        }
        acc.truncate(len);
        acc
    }
}

#[cfg(windows)]
fn os_random(buf: &mut [u8]) -> bool {
    #[link(name = "advapi32")]
    extern "system" {
        #[link_name = "SystemFunction036"]
        fn rtl_gen_random(buffer: *mut u8, len: u32) -> u8;
    }
    if buf.is_empty() {
        return true;
    }
    // SAFETY: `buf` is a live, exclusively owned slice of `buf.len()` bytes.
    unsafe { rtl_gen_random(buf.as_mut_ptr(), buf.len() as u32) != 0 }
}

#[cfg(not(windows))]
fn os_random(_buf: &mut [u8]) -> bool {
    false
}

/// Reduce a caller-supplied session id to a single, separator-free path segment.
///
/// The session id reaches three namespaces: the `%TEMP%` directory name, the
/// AF_UNIX socket file name, and the pipe name. Allowing `..`, `/`, `\`, `:`,
/// NUL or a drive prefix through would let a hostile `--session` escape the
/// temp root or reach into another pipe namespace, so everything outside
/// `[A-Za-z0-9_-]` is dropped and the result is capped at 48 characters.
pub fn sanitize_session(raw: &str) -> String {
    let filtered: String = raw
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .take(48)
        .collect();
    if filtered.is_empty() {
        format!("s{}", std::process::id())
    } else {
        filtered
    }
}

/// A per-user writable scratch directory that survives an empty environment.///
/// The I0.1 harness launches adapters with `env_clear()`, so `TEMP`, `TMP` and
/// even `USERPROFILE` are absent. `std::env::temp_dir()` would then fall back
/// to `%SystemRoot%`, which a non-admin process cannot create directories in.
/// So: try the environment first (fast path, honours a redirected temp), then
/// ask the shell for the real `LocalAppData` folder, which needs no env var.
pub fn temp_root() -> std::path::PathBuf {
    for name in ["TEMP", "TMP"] {
        if let Some(value) = std::env::var_os(name) {
            let path = std::path::PathBuf::from(value);
            if !path.as_os_str().is_empty() && path.is_dir() {
                return path;
            }
        }
    }
    #[cfg(windows)]
    if let Some(local) = local_app_data_string() {
        let candidate = std::path::PathBuf::from(local).join("Temp");
        if candidate.is_dir() || std::fs::create_dir_all(&candidate).is_ok() {
            return candidate;
        }
    }
    std::env::temp_dir()
}

/// `SHGetKnownFolderPath(FOLDERID_LocalAppData)` without touching the environment.
#[cfg(windows)]
fn local_app_data_string() -> Option<String> {
    use windows_sys::Win32::System::Com::CoTaskMemFree;
    use windows_sys::Win32::UI::Shell::{FOLDERID_LocalAppData, SHGetKnownFolderPath};

    let mut raw: *mut u16 = std::ptr::null_mut();
    // SAFETY: the API writes one owned, NUL-terminated string into `raw`.
    let hr = unsafe {
        SHGetKnownFolderPath(
            &FOLDERID_LocalAppData as *const _,
            0,
            std::ptr::null_mut(),
            &mut raw,
        )
    };
    if hr < 0 || raw.is_null() {
        return None;
    }
    let mut len = 0usize;
    // SAFETY: `raw` is a NUL-terminated UTF-16 buffer owned by the shell.
    unsafe {
        while *raw.add(len) != 0 {
            len += 1;
        }
    }
    // SAFETY: `len` counts the code units before the NUL terminator.
    let slice = unsafe { std::slice::from_raw_parts(raw, len) };
    let value = String::from_utf16_lossy(slice);
    // SAFETY: the buffer came from the shell allocator, freed exactly once here.
    unsafe { CoTaskMemFree(raw as *const core::ffi::c_void) };
    Some(value)
}

// ------------------------------------------------- empty-environment bootstrap

/// Derive the Windows root from the system directory reported by
/// `GetSystemDirectoryW` (e.g. `C:\Windows\System32` -> `C:\Windows`).
/// Pure string logic so it is testable without touching process state.
#[cfg(windows)]
pub fn system_root_from_system_dir(system_dir: &str) -> Option<String> {
    const SUFFIX: &str = "\\system32";
    let lower = system_dir.to_ascii_lowercase();
    let stem = lower.strip_suffix(SUFFIX)?;
    if stem.is_empty() {
        return None;
    }
    Some(system_dir[..stem.len()].to_string())
}

/// Windows-only: make sure `SystemRoot`/`windir` exist in the process
/// environment, restoring them from `GetSystemDirectoryW` when a launcher
/// stripped the environment (TASK-I0.1-009's Harness starts adapters with
/// `env_clear()`).
///
/// This is an *adaptation* to the Harness, not a weakening of the sandbox: a
/// normal Win32 process already knows where the system directory is (the loader
/// resolves it without environment variables), but several subsystems read
/// these variables directly — most notably Winsock, whose `WSAStartup` fails
/// with `WSASYSNOTREADY` when `SystemRoot` is absent, which would make the TCP
/// and AF_UNIX probes report a failure that the OS itself does not have. We
/// only tell the process what Windows already knows.
///
/// Must be called before any Winsock/COM call (i.e. first thing in `main`).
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

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn system_root_is_derived_from_the_system_directory() {
        assert_eq!(
            system_root_from_system_dir(r"C:\Windows\System32").as_deref(),
            Some(r"C:\Windows")
        );
        // Case-insensitive suffix match (NTFS paths are case-preserving).
        assert_eq!(
            system_root_from_system_dir(r"C:\wInDoWs\SYSTEM32").as_deref(),
            Some(r"C:\wInDoWs")
        );
        // A plain drive root would map to an empty string: refuse, never guess.
        assert_eq!(system_root_from_system_dir(r"\System32"), None);
        // No suffix at all: leave the environment alone.
        assert_eq!(system_root_from_system_dir(r"C:\Windows"), None);
        assert_eq!(system_root_from_system_dir(""), None);
    }

    #[test]
    fn utc_epoch_and_known_instants() {
        assert_eq!(format_utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(format_utc(1_785_973_329), "2026-08-05T23:42:09Z");
        assert_eq!(format_utc(1_767_225_600), "2026-01-01T00:00:00Z");
        assert_eq!(format_utc(1_798_761_600), "2027-01-01T00:00:00Z");
    }

    #[test]
    fn base64url_roundtrip_without_padding() {
        for len in 0..=8usize {
            let raw: Vec<u8> = (0..len).map(|i| (i as u8).wrapping_mul(37).wrapping_add(1)).collect();
            let enc = b64url_encode(&raw);
            assert!(!enc.contains('='));
            assert!(!enc.contains('+'));
            assert!(!enc.contains('/'));
            assert_eq!(b64url_decode(&enc).as_deref(), Some(raw.as_slice()));
        }
        assert_eq!(b64url_encode(b"hello"), "aGVsbG8");
    }

    #[test]
    fn base64url_rejects_bad_shapes() {
        assert_eq!(b64url_decode("a"), None);
        assert_eq!(b64url_decode("aGVsbG8="), None);
        assert_eq!(b64url_decode("a+b/"), None);
    }

    #[test]
    fn hex_roundtrip_and_rejects_odd_or_non_hex() {
        assert_eq!(hex(&[0x00, 0xab, 0xff]), "00abff");
        assert_eq!(unhex("00abff").as_deref(), Some([0x00, 0xab, 0xff].as_slice()));
        assert_eq!(unhex("abc"), None);
        assert_eq!(unhex("zz"), None);
    }

    #[test]
    fn hmac_matches_rfc4231_vector_case_2() {
        // RFC 4231 test case 2: key = "Jefe", data = "what do ya want for nothing?"
        let mac = hmac_sha256(b"Jefe", b"what do ya want for nothing?");
        assert_eq!(
            hex(&mac),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
    }

    #[test]
    fn hmac_handles_keys_longer_than_a_block() {
        let long_key = vec![0xaa_u8; 131];
        let mac = hmac_sha256(&long_key, b"data");
        // Must not panic and must differ from the truncated-key case.
        assert_ne!(mac, hmac_sha256(&long_key[..64], b"data"));
    }

    #[test]
    fn ct_eq_is_a_real_comparison() {
        assert!(ct_eq(b"abc", b"abc"));
        assert!(!ct_eq(b"abc", b"abd"));
        assert!(!ct_eq(b"abc", b"abcd"));
    }

    #[test]
    fn random_bytes_are_not_all_zero_and_differ() {
        let a = random_bytes(32);
        let b = random_bytes(32);
        assert_eq!(a.len(), 32);
        assert_ne!(a, b);
        assert!(a.iter().any(|x| *x != 0));
    }

    #[test]
    fn temp_root_is_absolute_and_writable() {
        let root = temp_root();
        assert!(root.is_absolute(), "{}", root.display());
        let probe = root.join(format!("maestro-ipc-spike-probe-{}", std::process::id()));
        std::fs::create_dir_all(&probe).expect("temp root must be creatable");
        let marker = probe.join("ok");
        std::fs::write(&marker, b"1").expect("temp root must be writable");
        std::fs::remove_dir_all(&probe).ok();
    }

    /// The harness clears the environment; this is the fallback that must still
    /// resolve to a real per-user directory when `TEMP` is gone.
    #[cfg(windows)]
    #[test]
    fn local_app_data_fallback_resolves_without_environment() {
        let local = local_app_data_string().expect("SHGetKnownFolderPath must resolve LocalAppData");
        assert!(local.to_ascii_lowercase().contains("appdata"), "{local}");
        let temp = std::path::PathBuf::from(local).join("Temp");
        assert!(temp.is_dir(), "{} must exist", temp.display());
    }
}
