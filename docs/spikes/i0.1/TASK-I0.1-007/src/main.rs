//! `worktree-spike` — thin Windows executor for the TASK-I0.1-007 Git
//! Worktree & Host permission boundary spike.
//!
//! ```text
//! worktree-spike --print-build-info
//! worktree-spike verify --scenario <worktree-parallel-paths|dangerous-path-rejection|host-enforcement-matrix>
//!                       [--git <git.exe>] [--node <node.exe>] [--dsh-bin <bin.js>]
//! worktree-spike record [--git ...] [--node ...] [--dsh-bin ...]
//! ```
//!
//! Every scenario is one self-contained Harness `binary_fingerprint`
//! operation (hard 5 s timeout): git scenarios finish in well under 2 s; the
//! host scenario needs one real DSH boot (~3.4 s, internal deadline 4.8 s).
//! All git calls are fixed-executable + argv-array (docs/30 §30); the child
//! git config is isolated (no host `safe.directory=*` inheritance).
//!
//! The I0.1 Harness launches adapters with an empty environment, so the very
//! first action reconstructs SystemRoot/windir from GetSystemDirectoryW (the
//! TASK-I0.1-002/003 env_clear lesson). All probe logic lives in the library
//! target (`src/lib.rs`).

use serde_json::json;
use worktree_spike::{util, verify};

const PRODUCT: &str = "worktree-spike";
const VERSION: &str = env!("CARGO_PKG_VERSION");

const USAGE: &str = "\
worktree-spike --print-build-info
worktree-spike verify --scenario <worktree-parallel-paths|dangerous-path-rejection|host-enforcement-matrix> [--git <git.exe>] [--node <node.exe>] [--dsh-bin <bin.js>]
worktree-spike record [--git <git.exe>] [--node <node.exe>] [--dsh-bin <bin.js>]";

fn git_sha() -> &'static str {
    option_env!("WT_SPIKE_GIT_SHA").unwrap_or("unknown")
}

fn git_sha_short() -> &'static str {
    option_env!("WT_SPIKE_GIT_SHA_SHORT").unwrap_or("unknown")
}

fn built_at_utc() -> &'static str {
    option_env!("WT_SPIKE_BUILT_AT_UTC").unwrap_or("unknown")
}

fn main() -> std::process::ExitCode {
    // First thing: survive an env-clearing launcher (TASK-I0.1-009 Harness).
    util::ensure_minimal_win32_environment();

    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(command) = args.first().map(String::as_str) else {
        eprintln!("{USAGE}");
        return std::process::ExitCode::from(2);
    };
    match command {
        "--print-build-info" => {
            println!(
                "{}",
                json!({
                    "product": PRODUCT,
                    "version": VERSION,
                    "git_sha": git_sha(),
                    "git_sha_short": git_sha_short(),
                    "built_at_utc": built_at_utc(),
                })
            );
            std::process::ExitCode::SUCCESS
        }
        "--help" | "-h" | "help" => {
            println!("{USAGE}");
            std::process::ExitCode::SUCCESS
        }
        "verify" => {
            let scenario = flag(&args[1..], "--scenario").unwrap_or_default();
            let result = verify::run_verify(
                &scenario,
                flag(&args[1..], "--git").as_deref(),
                flag(&args[1..], "--node").as_deref(),
                flag(&args[1..], "--dsh-bin").as_deref(),
            );
            std::process::ExitCode::from(result)
        }
        "record" => {
            let result = verify::run_record(
                flag(&args[1..], "--git").as_deref(),
                flag(&args[1..], "--node").as_deref(),
                flag(&args[1..], "--dsh-bin").as_deref(),
            );
            std::process::ExitCode::from(result)
        }
        other => {
            eprintln!("unknown command {other}\n{USAGE}");
            std::process::ExitCode::from(2)
        }
    }
}

fn flag(args: &[String], name: &str) -> Option<String> {
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        if arg == name {
            return iter.next().cloned();
        }
        if let Some(value) = arg.strip_prefix(&format!("{name}=")) {
            return Some(value.to_string());
        }
    }
    None
}
