use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn cmd(cwd: &str, program: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(program).args(args).current_dir(cwd).output().ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if text.is_empty() {
        None
    } else {
        Some(text)
    }
}

/// Portable UTC stamp used when `date -u` (macOS/BSD) is unavailable on Windows.
/// Pure integer civil-from-days conversion; no crate and no locale dependency.
fn utc_now() -> String {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    let secs = millis.div_euclid(1000);
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    format!(
        "{year:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60
    )
}

fn main() {
    println!("cargo:rerun-if-changed=tauri.conf.json");
    println!("cargo:rerun-if-changed=src");
    println!("cargo:rerun-if-changed=build.rs");

    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_else(|_| ".".to_string());

    // The git SHA is embedded so the UI, install.ps1 and the evidence package
    // all report the same build identity. "unknown" is honest: never invent one.
    let sha = cmd(&manifest_dir, "git", &["rev-parse", "HEAD"]).unwrap_or_else(|| "unknown".to_string());
    println!("cargo:rustc-env=MAESTRO_GIT_SHA={sha}");
    println!("cargo:rerun-if-changed=.git/HEAD");

    let built_at = cmd(&manifest_dir, "git", &["log", "-1", "--format=%cI"])
        .or_else(|| cmd(&manifest_dir, "date", &["-u", "+%Y-%m-%dT%H:%M:%SZ"]))
        .unwrap_or_else(utc_now);
    println!("cargo:rustc-env=MAESTRO_BUILD_TIME={built_at}");

    tauri_build::build();
}

#[cfg(test)]
mod tests {
    use super::utc_now;

    #[test]
    fn stamp_is_rfc3339_utc() {
        let stamp = utc_now();
        assert_eq!(stamp.len(), 20);
        assert!(stamp.ends_with('Z'));
        assert!(stamp.chars().nth(4) == Some('-'));
    }
}
