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
    let end = rest.find('"').unwrap_or_else(|| panic!("unterminated contract title"));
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
        let Ok(number) = digits.parse::<u32>() else { continue };
        let stem = name.trim_end_matches(".sql");
        let tail = stem.split_once('_').map(|(_, tail)| tail).unwrap_or("");
        let version = match tail {
            "initial" => "1.2.0".to_string(),
            other if other.starts_with("v1_") => other.replace('_', "."),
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
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed={}", schema_path.display());
    println!("cargo:rerun-if-changed={}", repo_root.join("migrations").display());

    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(
                tauri_build::AppManifest::new()
                    .commands(&["system.getStatus", "system.getVersion"]),
            ),
    )
    .expect("tauri build setup failed");
}
