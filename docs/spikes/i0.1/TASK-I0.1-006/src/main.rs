//! TASK-I0.1-006 — `acp-concurrency-probe` binary.
//!
//! Usage: `acp-concurrency-probe --print-evidence`
//!
//! Loads the frozen fixtures from `CARGO_MANIFEST_DIR/fixtures/`, validates the
//! three-entry Unknown matrix and the frozen observations, then prints
//! deterministic JSON evidence (sorted keys, no timestamps, no secrets, no
//! fabricated events) and exits 0. Any fixture parse failure, count mismatch
//! or honesty-invariant violation exits non-zero with a clear error.

use acp_concurrency_probe::{build_evidence, load_fixtures, render_evidence};
use std::path::PathBuf;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();

    if args.iter().any(|a| a == "--help" || a == "-h") {
        eprintln!("usage: acp-concurrency-probe --print-evidence");
        std::process::exit(0);
    }
    if !args.iter().any(|a| a == "--print-evidence") {
        eprintln!("error: expected --print-evidence (try --help)");
        std::process::exit(2);
    }

    let fixtures_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures");
    let matrix_path = fixtures_dir.join("isolation-matrix.json");
    let obs_path = fixtures_dir.join("concurrency-observations.json");

    let matrix_bytes = match std::fs::read(&matrix_path) {
        Ok(bytes) => bytes,
        Err(e) => {
            eprintln!("error: cannot read {}: {e}", matrix_path.display());
            std::process::exit(1);
        }
    };
    let obs_bytes = match std::fs::read(&obs_path) {
        Ok(bytes) => bytes,
        Err(e) => {
            eprintln!("error: cannot read {}: {e}", obs_path.display());
            std::process::exit(1);
        }
    };

    match load_fixtures(&fixtures_dir) {
        Ok((matrix, _observations)) => {
            let evidence = build_evidence(&matrix, &matrix_bytes, &obs_bytes);
            println!("{}", render_evidence(&evidence));
            std::process::exit(0);
        }
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    }
}
