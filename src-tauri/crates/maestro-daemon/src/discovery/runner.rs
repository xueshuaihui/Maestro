//! Scan orchestration (TASK-I1.1-013, WP-02 / AC-01 / AC-04 / AC-05).
//!
//! One scan runs every provider in the frozen registry — including the three
//! platform providers on a host where two of them do not apply — and collects
//! one [`ProviderOutcome`] per provider:
//!
//! * each provider runs on its **own thread** with its **own timeout budget**;
//! * a timeout abandons that provider's work and reports
//!   [`DiscoveryErrorCode::ProviderTimeout`]; the remaining providers are
//!   unaffected;
//! * a panic is caught inside the provider thread and reports
//!   [`DiscoveryErrorCode::ProviderPanicked`]; it never unwinds into the daemon;
//! * a provider whose platform is not this host reports
//!   `PROVIDER_NOT_APPLICABLE_ON_HOST` **without being removed from the
//!   registry**, so AC-01 stays observable and cannot be satisfied by deleting
//!   a provider.
//!
//! The report is then classified by the dependency-free domain rules, so the
//! same candidate always yields the same `client_kind` / `resource_kind` /
//! `fingerprint` on every host.

use std::panic::AssertUnwindSafe;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

use maestro_adapters::scanner::Scanner;
use maestro_application::discovery::classify::{classify_all, ClassificationBatch};
use maestro_application::discovery::policy::{self, PROVIDER_POLICIES};
use maestro_application::discovery::{
    DiscoveryCandidate, DiscoveryErrorCode, DiscoveryEvidence, DiscoveryProvider, DiscoveryScope,
    InstallationTable, Platform, ProviderFailure, ProviderOutcome, ProviderStatus,
};
use maestro_ports::{ProbeOutcome, ProbeRequest};

use crate::discovery::providers::{
    apps_linux::AppsLinuxProvider, apps_macos::AppsMacosProvider,
    apps_windows::AppsWindowsProvider, expand_roots, ide_extensions::IdeExtensionsProvider,
    package_manager::PackageManagerProvider, path::PathProvider, user_paths::UserPathsProvider,
};

/// The whole result of one scan.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DiscoveryReport {
    pub outcomes: Vec<ProviderOutcome>,
    pub candidates: Vec<DiscoveryCandidate>,
    pub batch: ClassificationBatch,
    /// TASK-I1.1-007: health per probed CLI candidate. Additive only — it
    /// never influences any counter of the 013 pipeline.
    pub probe_health: Vec<CandidateHealth>,
}

impl DiscoveryReport {
    /// `CliScanResult.cli_discovered_count`: CLI installations discovered.
    pub fn cli_discovered(&self) -> usize {
        self.batch
            .installations()
            .iter()
            .filter(|entry| {
                entry.resource_kind == maestro_application::discovery::ResourceKind::CliExecutable
            })
            .count()
    }

    /// `CliScanResult.agent_client_discovered_count`.
    pub fn agent_client_discovered(&self) -> usize {
        self.batch
            .installations()
            .iter()
            .filter(|entry| {
                entry.resource_kind != maestro_application::discovery::ResourceKind::CliExecutable
            })
            .count()
    }

    /// `CliScanResult.unclassified_candidate_count`.
    pub fn unclassified(&self) -> usize {
        self.batch.unclassified
    }

    /// `CliScanResult.provider_failures`, one row per provider that did not
    /// complete a scan (not applicable, failed, timed out or panicked).
    pub fn failures(&self) -> Vec<(&ProviderOutcome, String)> {
        self.outcomes
            .iter()
            .filter(|outcome| outcome.is_failure_row())
            .map(|outcome| (outcome, policy::failure_message(outcome)))
            .collect()
    }

    /// `cli_scan_runs.state` / `CliScanResult.state`.
    pub fn scan_state(&self) -> policy::ScanState {
        let usable = self
            .outcomes
            .iter()
            .filter(|outcome| outcome.status.is_usable())
            .count();
        policy::scan_state_for(usable, self.outcomes.len())
    }
}

/// The frozen registry: every provider, in scan order, on every host.
pub fn registry() -> Vec<Box<dyn DiscoveryProvider>> {
    vec![
        Box::new(PathProvider),
        Box::new(AppsMacosProvider),
        Box::new(AppsWindowsProvider),
        Box::new(AppsLinuxProvider),
        Box::new(PackageManagerProvider),
        Box::new(IdeExtensionsProvider),
        Box::new(UserPathsProvider),
    ]
}

/// Whether the registry names exactly the frozen providers.
pub fn registry_ids() -> Vec<&'static str> {
    registry()
        .iter()
        .map(|provider| provider.provider_id())
        .collect()
}

/// Run one scan over `providers`.
pub fn run_scan(
    providers: Vec<Box<dyn DiscoveryProvider>>,
    scope: &DiscoveryScope,
) -> DiscoveryReport {
    let mut report = DiscoveryReport::default();
    let mut candidates: Vec<DiscoveryCandidate> = Vec::new();
    for provider in providers {
        let (outcome, found) = run_provider(provider, scope);
        report.outcomes.push(outcome);
        candidates.extend(found);
    }
    report.batch = classify_all(&candidates);
    report.candidates = candidates;
    report
}

/// Run one provider inside its own thread and its own budget.
pub fn run_provider(
    provider: Box<dyn DiscoveryProvider>,
    scope: &DiscoveryScope,
) -> (ProviderOutcome, Vec<DiscoveryCandidate>) {
    let provider_id = provider.provider_id().to_string();
    let policy = *provider.policy();
    let roots = expand_roots(&policy);
    let host = Platform::host();

    if !policy.applies_to(host) {
        let failure = ProviderFailure::not_applicable(&provider_id, host.token());
        let mut outcome = ProviderOutcome::failed(&provider_id, roots, &failure);
        outcome.status = ProviderStatus::NotApplicable;
        return (outcome, Vec::new());
    }

    let (sender, receiver) = mpsc::channel();
    let thread_roots = roots.clone();
    let thread_scope = scope.clone();
    let started = Instant::now();
    // Detached on purpose: a hung provider must not keep the scan alive. Its own
    // budget bounds the work it can do before it is abandoned.
    thread::spawn(move || {
        let result = std::panic::catch_unwind(AssertUnwindSafe(|| {
            provider.discover(&thread_scope, &thread_roots)
        }));
        // The send must happen even for a panic; `catch_unwind` guarantees it.
        let _ = sender.send(result);
    });

    match receiver.recv_timeout(Duration::from_millis(policy.timeout_ms)) {
        Ok(Ok(Ok(report))) => {
            let mut outcome = ProviderOutcome::scanned(
                &provider_id,
                if roots.is_empty() {
                    provider_roots_fallback(&policy)
                } else {
                    roots
                },
            );
            outcome.entries_scanned = report.entries_scanned;
            outcome.candidates = report.candidates.len();
            outcome.depth_truncated = report.depth_truncated;
            outcome.refused_paths = report.refused_paths;
            outcome.message = Some(format!(
                "elapsed_ms={} entry_cap_hit={}",
                started.elapsed().as_millis(),
                report.entry_cap_hit
            ));
            (outcome, report.candidates)
        }
        Ok(Ok(Err(failure))) => {
            let mut outcome = ProviderOutcome::failed(&provider_id, roots, &failure);
            outcome.status = status_for(failure.code);
            // A refusal is attributed to the provider that refused, and it
            // carries the declared roots so the GUI can show what was bounded.
            (outcome, Vec::new())
        }
        Ok(Err(_panic)) => {
            let failure = ProviderFailure::new(
                DiscoveryErrorCode::ProviderPanicked,
                "the provider panicked; its work was contained",
            );
            (
                ProviderOutcome::failed(&provider_id, roots, &failure),
                Vec::new(),
            )
        }
        Err(RecvTimeoutError::Timeout) => {
            let failure = ProviderFailure::new(
                DiscoveryErrorCode::ProviderTimeout,
                format!(
                    "the provider exceeded its {} ms budget; its work was abandoned",
                    policy.timeout_ms
                ),
            );
            (
                ProviderOutcome::failed(&provider_id, roots, &failure),
                Vec::new(),
            )
        }
        Err(RecvTimeoutError::Disconnected) => {
            let failure = ProviderFailure::new(
                DiscoveryErrorCode::ProviderPanicked,
                "the provider thread ended without a report",
            );
            (
                ProviderOutcome::failed(&provider_id, roots, &failure),
                Vec::new(),
            )
        }
    }
}

fn provider_roots_fallback(policy: &maestro_application::discovery::ProviderPolicy) -> Vec<String> {
    policy
        .roots
        .iter()
        .map(|root| (*root).to_string())
        .collect()
}

fn status_for(code: DiscoveryErrorCode) -> ProviderStatus {
    match code {
        DiscoveryErrorCode::ProviderNotApplicableOnHost => ProviderStatus::NotApplicable,
        DiscoveryErrorCode::ProviderTimeout => ProviderStatus::TimedOut,
        DiscoveryErrorCode::ProviderPanicked => ProviderStatus::Panicked,
        _ => ProviderStatus::Failed,
    }
}

/// Run the whole frozen registry once. Used by the daemon dispatch arm.
pub fn scan(scope: &DiscoveryScope) -> DiscoveryReport {
    run_scan(registry(), scope)
}

/// Default budget for one CLI probe (TASK-I1.1-007, ARC-002 §4). The port
/// hard-caps any override, so even a caller-supplied budget stays bounded.
pub const DEFAULT_PROBE_TIMEOUT: Duration = Duration::from_secs(5);

/// The health of one probed CLI installation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HealthState {
    /// The probe exited with code 0.
    Healthy,
    /// The probe ran but exited non-zero (responded, but not cleanly).
    Degraded,
    /// The probe timed out, or could not be spawned at all.
    Unhealthy,
}

impl HealthState {
    /// The existing `cli_installations.health_state` token. The field's
    /// declared values (`unknown|healthy|degraded|unhealthy`) are unchanged.
    pub fn token(&self) -> &'static str {
        match self {
            HealthState::Healthy => "healthy",
            HealthState::Degraded => "degraded",
            HealthState::Unhealthy => "unhealthy",
        }
    }
}

/// One probe outcome keyed by the installation fingerprint it belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CandidateHealth {
    pub fingerprint: String,
    pub client_kind: String,
    pub health: HealthState,
}

/// The `--version`-style argument array per known CLI signature.
///
/// Only signatures of [`maestro_application::discovery::ResourceKind::
/// CliExecutable`] are listed: `health_state` lives on `cli_installations`
/// and nothing else. A candidate whose signature is absent here is **never
/// probed** (unknown / unsigned candidates keep `health_state = unknown`).
fn probe_args(client_kind: &str) -> Option<Vec<String>> {
    match client_kind {
        "dsh" | "claude_code" | "codex" | "gemini_cli" | "qwen_code" | "opencode"
        | "doubao_cli" => Some(vec!["--version".to_string()]),
        _ => None,
    }
}

/// TASK-I1.1-007 probe stage (PCR-001-007): after the 013 pipeline, probe the
/// candidates that are (a) CLI installations and (b) matched a known CLI
/// signature, one bounded `--version` probe each.
///
/// Isolation: every candidate is probed on its own bounded
/// [`Scanner::probe`] call — a timeout kills only that child, a spawn failure
/// marks only that candidate; the remaining candidates all run.
///
/// Reconciliation: the batch is only **read**; the returned health rows are
/// additive and never touch `discovered_count` / `failed_count` / run rows.
pub fn probe_cli_candidates(
    batch: &ClassificationBatch,
    timeout: Duration,
) -> Vec<CandidateHealth> {
    let mut healths = Vec::new();
    for entry in batch.installations() {
        if entry.installation_table() != InstallationTable::Cli {
            continue;
        }
        let Some(args) = probe_args(&entry.client_kind) else {
            continue;
        };
        let request = ProbeRequest::new(entry.candidate.path.clone(), args).with_timeout(timeout);
        let result = Scanner::probe(&request);
        let health = match result.outcome {
            ProbeOutcome::Exited if result.exit_code == Some(0) => HealthState::Healthy,
            ProbeOutcome::Exited => HealthState::Degraded,
            ProbeOutcome::TimedOut | ProbeOutcome::Failed => HealthState::Unhealthy,
        };
        healths.push(CandidateHealth {
            fingerprint: entry.fingerprint.clone(),
            client_kind: entry.client_kind.clone(),
            health,
        });
    }
    healths
}

/// The 013 scan plus the TASK-I1.1-007 probe stage. The 013 part is byte for
/// byte [`scan`]'s work; only `probe_health` is filled in afterwards.
pub fn scan_with_probe(scope: &DiscoveryScope, timeout: Duration) -> DiscoveryReport {
    let mut report = scan(scope);
    report.probe_health = probe_cli_candidates(&report.batch, timeout);
    report
}

/// The declared roots of every provider, for diagnostics and for the progress
/// events (`candidate_path` must always be inside one of these).
pub fn declared_roots() -> Vec<(&'static str, Vec<String>)> {
    PROVIDER_POLICIES
        .iter()
        .map(|policy| (policy.provider_id, expand_roots(policy)))
        .collect()
}

/// The evidence row a progress event uses for one provider.
pub fn progress_evidence(outcome: &ProviderOutcome) -> DiscoveryEvidence {
    DiscoveryEvidence::new(
        outcome.provider_id.clone(),
        format!(
            "roots={} entries={} candidates={}",
            if outcome.roots.is_empty() {
                "-".to_string()
            } else {
                outcome.roots.join(",")
            },
            outcome.entries_scanned,
            outcome.candidates
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use maestro_application::discovery::ProviderPolicy;

    struct SlowProvider {
        budget_ms: u64,
    }

    impl DiscoveryProvider for SlowProvider {
        fn provider_id(&self) -> &'static str {
            "provider.test.slow"
        }

        fn policy(&self) -> &'static ProviderPolicy {
            static POLICY: ProviderPolicy =
                ProviderPolicy::new("provider.test.slow", None, &[]).bounded(1, 50);
            &POLICY
        }

        fn discover(
            &self,
            _scope: &DiscoveryScope,
            _roots: &[String],
        ) -> Result<maestro_application::discovery::ProviderReport, ProviderFailure> {
            thread::sleep(Duration::from_millis(self.budget_ms));
            Ok(maestro_application::discovery::ProviderReport::default())
        }
    }

    struct PanickingProvider;

    impl DiscoveryProvider for PanickingProvider {
        fn provider_id(&self) -> &'static str {
            "provider.test.panics"
        }

        fn policy(&self) -> &'static ProviderPolicy {
            static POLICY: ProviderPolicy =
                ProviderPolicy::new("provider.test.panics", None, &[]).bounded(1, 1_000);
            &POLICY
        }

        fn discover(
            &self,
            _scope: &DiscoveryScope,
            _roots: &[String],
        ) -> Result<maestro_application::discovery::ProviderReport, ProviderFailure> {
            panic!("a provider panic must never unwind into the daemon");
        }
    }

    struct OkProvider;

    impl DiscoveryProvider for OkProvider {
        fn provider_id(&self) -> &'static str {
            "provider.test.ok"
        }

        fn policy(&self) -> &'static ProviderPolicy {
            static POLICY: ProviderPolicy =
                ProviderPolicy::new("provider.test.ok", None, &[]).bounded(1, 1_000);
            &POLICY
        }

        fn discover(
            &self,
            _scope: &DiscoveryScope,
            _roots: &[String],
        ) -> Result<maestro_application::discovery::ProviderReport, ProviderFailure> {
            Ok(
                maestro_application::discovery::ProviderReport::with_candidates(vec![
                    DiscoveryCandidate::new(
                        "/fixture/bin/dbx",
                        "dbx",
                        maestro_application::discovery::CandidateKind::Executable,
                        DiscoveryEvidence::new("provider.test.ok", "fixture"),
                    ),
                ]),
            )
        }
    }

    #[test]
    fn tc049_a_timed_out_provider_does_not_stop_the_others() {
        let report = run_scan(
            vec![
                Box::new(SlowProvider { budget_ms: 400 }),
                Box::new(OkProvider),
            ],
            &DiscoveryScope::default(),
        );
        assert_eq!(report.outcomes.len(), 2);
        assert_eq!(report.outcomes[0].status, ProviderStatus::TimedOut);
        assert_eq!(
            report.outcomes[0].error_code,
            Some(DiscoveryErrorCode::ProviderTimeout)
        );
        assert_eq!(report.outcomes[1].status, ProviderStatus::Scanned);
        assert_eq!(
            report.batch.entries.len(),
            1,
            "the other provider still reports"
        );
        assert_eq!(report.scan_state(), policy::ScanState::Partial);
        let failures = report.failures();
        assert_eq!(failures.len(), 1);
        assert!(failures[0].1.contains("PROVIDER_TIMEOUT") || failures[0].0.error_code.is_some());
    }

    #[test]
    fn tc049_a_panicking_provider_is_contained_and_reported() {
        let report = run_scan(
            vec![Box::new(PanickingProvider), Box::new(OkProvider)],
            &DiscoveryScope::default(),
        );
        assert_eq!(report.outcomes[0].status, ProviderStatus::Panicked);
        assert_eq!(
            report.outcomes[0].error_code,
            Some(DiscoveryErrorCode::ProviderPanicked)
        );
        assert_eq!(report.outcomes[1].status, ProviderStatus::Scanned);
        assert_eq!(report.batch.entries.len(), 1);
    }

    #[test]
    fn tc049_the_registry_keeps_all_seven_providers_on_every_host() {
        let ids = registry_ids();
        assert_eq!(ids, policy::PROVIDER_IDS.to_vec());
        let report = scan(&DiscoveryScope::default());
        assert_eq!(report.outcomes.len(), 7);
        // The two app providers of the other platforms must be present as
        // `not_applicable` rows, never missing and never removed.
        for (provider, platform) in [
            ("provider.apps.macos", Platform::MacOs),
            ("provider.apps.windows", Platform::Windows),
            ("provider.apps.linux", Platform::Linux),
        ] {
            let outcome = report
                .outcomes
                .iter()
                .find(|outcome| outcome.provider_id == provider)
                .expect("every platform provider is in the report");
            if Platform::host() == platform {
                assert_ne!(outcome.status, ProviderStatus::NotApplicable);
            } else {
                assert_eq!(outcome.status, ProviderStatus::NotApplicable);
                assert_eq!(
                    outcome.error_code,
                    Some(DiscoveryErrorCode::ProviderNotApplicableOnHost)
                );
            }
        }
        assert!(report.outcomes.len() >= 3);
    }

    #[test]
    fn tc050_every_provider_exposes_a_bounded_root_set() {
        for (provider_id, roots) in declared_roots() {
            for root in &roots {
                assert!(
                    root.starts_with('/') || root.contains(":/"),
                    "{provider_id} root {root} must be absolute"
                );
                assert_ne!(root, "/", "{provider_id} must never scan the whole disk");
            }
        }
    }

    // --- TASK-I1.1-007 probe stage ---

    fn probe_fixture_dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "maestro-daemon-probe-{}-{}",
            name,
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create probe fixture dir");
        dir
    }

    fn write_script(dir: &std::path::Path, name: &str, body: &str) {
        use std::os::unix::fs::PermissionsExt;
        let path = dir.join(name);
        std::fs::write(&path, body).expect("write fixture script");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))
            .expect("make fixture script executable");
    }

    /// A discovered CLI classification over `path` with a signature-matched
    /// file name (`claude` → `claude_code`, etc.).
    fn cli_entry(path: &str, file_name: &str) -> maestro_application::discovery::Classification {
        let candidate = DiscoveryCandidate::new(
            path,
            file_name,
            maestro_application::discovery::CandidateKind::Executable,
            DiscoveryEvidence::new("provider.test.probe", "fixture"),
        );
        classify_all(&[candidate]).entries.remove(0)
    }

    #[cfg(unix)]
    #[test]
    fn tc_i1_1_007_a_failed_candidate_does_not_stop_the_other_probes() {
        let dir = probe_fixture_dir("isolation");
        write_script(&dir, "claude", "#!/bin/sh\nexit 0\n");
        write_script(&dir, "qwen", "#!/bin/sh\nsleep 4\n");
        write_script(&dir, "dsh", "#!/bin/sh\nexit 2\n");
        let joined = |name: &str| dir.join(name).to_string_lossy().into_owned();

        let batch = classify_all(&[
            DiscoveryCandidate::new(
                joined("qwen"),
                "qwen",
                maestro_application::discovery::CandidateKind::Executable,
                DiscoveryEvidence::new("provider.test.probe", "fixture"),
            ),
            DiscoveryCandidate::new(
                joined("claude"),
                "claude",
                maestro_application::discovery::CandidateKind::Executable,
                DiscoveryEvidence::new("provider.test.probe", "fixture"),
            ),
            DiscoveryCandidate::new(
                joined("dsh"),
                "dsh",
                maestro_application::discovery::CandidateKind::Executable,
                DiscoveryEvidence::new("provider.test.probe", "fixture"),
            ),
        ]);

        let started = Instant::now();
        // One shared budget of 2s: the hanging fixture sleeps 4s so it lands
        // past the budget, while the quick candidates still have 2s — more
        // than enough to absorb first-exec overhead on a cold machine.
        let healths = probe_cli_candidates(&batch, Duration::from_secs(2));
        let elapsed = started.elapsed();

        assert_eq!(
            healths.len(),
            3,
            "every signature-matched CLI is probed once"
        );
        assert_eq!(healths[0].client_kind, "qwen_code");
        assert_eq!(
            healths[0].health,
            HealthState::Unhealthy,
            "timeout ⇒ unhealthy"
        );
        assert_eq!(healths[1].client_kind, "claude_code");
        assert_eq!(healths[1].health, HealthState::Healthy);
        assert_eq!(healths[2].client_kind, "dsh");
        assert_eq!(
            healths[2].health,
            HealthState::Degraded,
            "non-zero exit ⇒ degraded"
        );
        // The hung candidate was killed inside its budget; the whole batch is
        // bounded by that budget plus overhead, never by the child's own
        // runtime.
        assert!(
            elapsed < Duration::from_secs(10),
            "batch bounded, took {elapsed:?}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn tc_i1_1_007_unknown_and_unsigned_candidates_are_never_probed() {
        let dir = probe_fixture_dir("unsigned");
        write_script(&dir, "some-unknown-agent", "#!/bin/sh\nexit 0\n");
        let unknown = cli_entry(
            &dir.join("some-unknown-agent").to_string_lossy(),
            "some-unknown-agent",
        );
        assert_eq!(unknown.signature, None);
        let batch = classify_all(std::slice::from_ref(&unknown.candidate));

        let healths = probe_cli_candidates(&batch, Duration::from_millis(300));
        assert!(
            healths.is_empty(),
            "an unsigned candidate must not be probed and stays unknown"
        );
    }

    #[test]
    fn tc_i1_1_007_only_cli_installations_are_probed() {
        // `dbx` is a known signature but a `developer_tool`: it lands in
        // `agent_client_apps`, which has no `health_state`, so it is not
        // probed either.
        let batch = classify_all(&[DiscoveryCandidate::new(
            "/fixture/bin/dbx",
            "dbx",
            maestro_application::discovery::CandidateKind::Executable,
            DiscoveryEvidence::new("provider.test.probe", "fixture"),
        )]);
        let healths = probe_cli_candidates(&batch, Duration::from_millis(300));
        assert!(
            healths.is_empty(),
            "developer tools have no health_state to fill"
        );
    }

    #[test]
    fn tc_i1_1_007_every_known_cli_signature_has_version_args() {
        for kind in [
            "dsh",
            "claude_code",
            "codex",
            "gemini_cli",
            "qwen_code",
            "opencode",
            "doubao_cli",
        ] {
            assert!(probe_args(kind).is_some(), "{kind} must have probe args");
        }
        for kind in [
            "cursor",
            "cline",
            "doubao_desktop",
            "workbuddy",
            "dbx",
            "unclassified",
        ] {
            assert!(probe_args(kind).is_none(), "{kind} must never be probed");
        }
    }

    #[test]
    fn tc_i1_1_007_probe_stage_is_additive_and_reconciles_with_013() {
        // The probe stage reads the batch and returns additive rows only: the
        // counters of the 013 pipeline are a pure function of the batch.
        let batch = classify_all(&[DiscoveryCandidate::new(
            "/fixture/bin/claude",
            "claude",
            maestro_application::discovery::CandidateKind::Executable,
            DiscoveryEvidence::new("provider.test.probe", "fixture"),
        )]);
        let cli_before = batch
            .installations()
            .iter()
            .filter(|entry| entry.installation_table() == InstallationTable::Cli)
            .count();
        let healths = probe_cli_candidates(&batch, Duration::from_millis(300));
        let cli_after = batch
            .installations()
            .iter()
            .filter(|entry| entry.installation_table() == InstallationTable::Cli)
            .count();

        assert_eq!(cli_before, cli_after, "the batch is never mutated");
        assert_eq!(healths.len(), cli_before, "one health row per probed CLI");
        assert_eq!(healths[0].fingerprint, batch.entries[0].fingerprint);
        // A missing executable degrades to unhealthy without touching any
        // count: `failed_count` counts *providers*, not probes.
        assert_eq!(healths[0].health, HealthState::Unhealthy);
    }

    #[test]
    fn tc_i1_1_007_scan_and_scan_with_probe_agree_on_every_013_counter() {
        let scope = DiscoveryScope::default();
        let plain = scan(&scope);
        let probed = scan_with_probe(&scope, Duration::from_millis(1_000));

        // `ProviderOutcome.message` carries the elapsed time, which differs
        // between two runs by design; compare every counter-relevant field.
        let summary = |report: &DiscoveryReport| -> Vec<(
            String,
            ProviderStatus,
            Option<DiscoveryErrorCode>,
            u64,
            usize,
        )> {
            report
                .outcomes
                .iter()
                .map(|outcome| {
                    (
                        outcome.provider_id.clone(),
                        outcome.status,
                        outcome.error_code,
                        outcome.entries_scanned,
                        outcome.candidates,
                    )
                })
                .collect()
        };
        assert_eq!(
            summary(&plain),
            summary(&probed),
            "provider outcomes identical"
        );
        assert_eq!(plain.candidates, probed.candidates);
        assert_eq!(plain.batch, probed.batch, "classification identical");
        assert_eq!(plain.cli_discovered(), probed.cli_discovered());
        assert_eq!(
            plain.agent_client_discovered(),
            probed.agent_client_discovered()
        );
        assert_eq!(plain.unclassified(), probed.unclassified());
        assert_eq!(plain.scan_state(), probed.scan_state());
        // The only difference is the additive health column.
        assert!(plain.probe_health.is_empty());
        assert_eq!(
            probed.probe_health.len(),
            probed
                .batch
                .installations()
                .iter()
                .filter(|entry| entry.installation_table() == InstallationTable::Cli)
                .count()
        );
    }
}
