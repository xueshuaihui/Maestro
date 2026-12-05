//! Maestro Spike Client Harness — TASK-I0.1-009.
//!
//! CLI modes run before any GUI initialisation so they work head-less:
//!   --print-build-info   print the build fingerprint (used by install.sh)
//!   --daemon             run the daemon loop (spawned by the GUI on startup)

mod build_info;
mod daemon;
mod digest;
mod discovery;
mod evidence;
mod files;
mod lifecycle;
mod platform;
mod porting;
mod redact;
mod shell;
mod spike_config;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();

    if args.iter().any(|arg| arg == "--print-build-info") {
        println!("{}", build_info::fingerprint_json());
        return;
    }

    if args.iter().any(|arg| arg == "--daemon") {
        daemon::run_daemon(&args);
        return;
    }

    shell::run();
}
