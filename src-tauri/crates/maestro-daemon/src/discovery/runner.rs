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

use maestro_application::discovery::classify::{classify_all, ClassificationBatch};
use maestro_application::discovery::policy::{self, PROVIDER_POLICIES};
use maestro_application::discovery::{
    DiscoveryCandidate, DiscoveryErrorCode, DiscoveryEvidence, DiscoveryProvider, DiscoveryScope,
    Platform, ProviderFailure, ProviderOutcome, ProviderStatus,
};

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
}
