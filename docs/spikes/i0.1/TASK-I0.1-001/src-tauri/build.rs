use std::process::Command;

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

fn main() {
    println!("cargo:rerun-if-changed=tauri.conf.json");
    println!("cargo:rerun-if-changed=src");
    println!("cargo:rerun-if-changed=build.rs");

    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_else(|_| ".".to_string());

    // The git SHA is embedded so the UI, install.sh and the evidence package all
    // report the same build identity. "unknown" is honest: we never invent a SHA.
    let sha = cmd(&manifest_dir, "git", &["rev-parse", "HEAD"]).unwrap_or_else(|| "unknown".to_string());
    println!("cargo:rustc-env=MAESTRO_GIT_SHA={sha}");
    println!("cargo:rerun-if-changed=.git/HEAD");

    let built_at =
        cmd(&manifest_dir, "date", &["-u", "+%Y-%m-%dT%H:%M:%SZ"]).unwrap_or_else(|| "unknown".to_string());
    println!("cargo:rustc-env=MAESTRO_BUILD_TIME={built_at}");

    tauri_build::build();
}
