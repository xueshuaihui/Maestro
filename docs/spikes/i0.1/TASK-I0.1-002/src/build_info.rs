//! Build fingerprint printed by `--print-build-info`.
//!
//! `git_sha` is baked in by `build.rs` at compile time, so "the binary I tested"
//! and "the commit that contains this binary" are checkable after the commit
//! (rebuild, then compare with `git rev-parse HEAD`).

use serde_json::{json, Value};

pub const PRODUCT: &str = "ipc-spike";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const DEFAULT_TRANSPORT: &str = "pipe";

pub fn git_sha() -> &'static str {
    option_env!("IPC_SPIKE_GIT_SHA").unwrap_or("unknown")
}

pub fn git_sha_short() -> &'static str {
    option_env!("IPC_SPIKE_GIT_SHA_SHORT").unwrap_or("unknown")
}

pub fn built_at_utc() -> &'static str {
    option_env!("IPC_SPIKE_BUILT_AT_UTC").unwrap_or("unknown")
}

pub fn to_json() -> Value {
    json!({
        "built_at_utc": built_at_utc(),
        "git_sha": git_sha(),
        "git_sha_short": git_sha_short(),
        "product": PRODUCT,
        "version": VERSION,
        "default_transport": DEFAULT_TRANSPORT,
    })
}

pub fn print() {
    println!("{}", to_json());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_info_is_fully_populated() {
        let info = to_json();
        for key in [
            "built_at_utc",
            "git_sha",
            "git_sha_short",
            "product",
            "version",
            "default_transport",
        ] {
            assert!(info.get(key).is_some(), "missing {key}");
            assert!(
                info[key].as_str().map(|s| !s.is_empty()).unwrap_or(false),
                "empty {key}"
            );
        }
        assert_eq!(info["product"], "ipc-spike");
        assert_eq!(info["default_transport"], "pipe");
        // The timestamp shape is fixed so a verifier can regex it.
        let built = info["built_at_utc"].as_str().unwrap();
        assert!(built.ends_with('Z') && built.len() == 20, "built_at_utc={built}");
    }
}
