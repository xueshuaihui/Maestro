//! Real discovery providers and scan orchestration (TASK-I1.1-013, WP-02).
//!
//! `maestro-daemon` is the only layer that touches the file system:
//!
//! * [`providers`] — the seven frozen providers. Three platform-bound ones
//!   (`provider.apps.macos` / `windows` / `linux`) are compiled into every
//!   binary and report `PROVIDER_NOT_APPLICABLE_ON_HOST` off their platform,
//!   so AC-01 is observable on any host instead of depending on three machines.
//! * [`runner`] — one thread and one timeout budget per provider, panic
//!   containment, and the classification pass that turns candidates into
//!   product rows.
//!
//! Bounds are not restated here: they come from
//! `maestro_application::discovery::policy`, and the single walker in
//! [`providers`] is the only code that reads a directory.

pub mod providers;
pub mod runner;

pub use providers::{
    bundle_identity, expand_roots, parse_desktop_entry, plist_string, read_metadata, root_kind,
    walk_root, DesktopEntry, RootKind, WalkEntry, WalkStats,
};
pub use runner::{
    declared_roots, progress_evidence, registry, registry_ids, run_scan, scan, scan_with_probe,
    CandidateHealth, DiscoveryReport, HealthState, DEFAULT_PROBE_TIMEOUT,
};
