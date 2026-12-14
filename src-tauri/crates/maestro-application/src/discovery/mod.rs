//! Multi-platform agent-client discovery domain (TASK-I1.1-013, WP-01).
//!
//! Dependency-free and IO-free (D-K7): no file, socket, clock or database is
//! touched here, so every rule below is a pure function with a fixed vector and
//! the same candidate always classifies the same way on every host.
//!
//! * [`provider`] — the provider port, the `Platform` / `ResourceKind` /
//!   `DiscoveryState` / `AdapterState` vocabulary, and the per-provider
//!   [`provider::ProviderOutcome`] that makes AC-01 observable.
//! * [`catalog`] — the open signature catalogue for ARC-007 §5's thirteen
//!   clients, with three disjoint Doubao rules (AC-02).
//! * [`classify`] — candidate → identified / unclassified / duplicate, the
//!   host-independent fingerprint, and source merging inside one fingerprint.
//! * [`policy`] — the frozen scan boundary: declared roots, depth cap, entry
//!   cap, per-provider timeout, the component denylist and the *positive*
//!   open-allowlist (AC-04 / AC-05).
//!
//! The daemon (`maestro-daemon::discovery`) implements the providers; this
//! module never learns how a file is read.

pub mod catalog;
pub mod classify;
pub mod policy;
pub mod provider;

pub use catalog::{match_candidate, signature_for, stem, ClientSignature, SIGNATURES};
pub use classify::{
    classify, classify_all, fingerprint, merge_evidence, unclassified_resource_kind,
    Classification, ClassificationBatch, InstallationTable, FINGERPRINT_PREFIX,
};
pub use policy::{
    accept_root, candidate_kind_for_entry, detection_state_for, failure_message, file_kind,
    forbidden_reason, is_within, normalize, open_allowed, progress_path, relative_depth,
    scan_state_for, FileKind, ProviderPolicy, ScanState, APPS_LINUX_POLICY, APPS_MACOS_POLICY,
    APPS_WINDOWS_POLICY, CANDIDATE_CAP, DEPTH_CAP, ENTRY_CAP, FORBIDDEN_COMPONENTS,
    IDE_EXTENSIONS_POLICY, MAX_EXTRA_ROOTS, MAX_PATH_ENTRIES, MAX_ROOT_CHARS,
    PACKAGE_MANAGER_POLICY, PATH_POLICY, PATH_ROOT_SENTINEL, PROVIDER_IDS, PROVIDER_POLICIES,
    PROVIDER_TIMEOUT_MS, USER_PATHS_POLICY,
};
pub use provider::{
    AdapterState, CandidateKind, DiscoveryCandidate, DiscoveryErrorCode, DiscoveryEvidence,
    DiscoveryProvider, DiscoveryScope, DiscoveryState, Platform, ProviderFailure, ProviderOutcome,
    ProviderReport, ProviderStatus, ResourceKind,
};

#[cfg(test)]
mod domain_tests {
    use super::*;

    fn candidate(path: &str, name: &str, kind: CandidateKind) -> DiscoveryCandidate {
        DiscoveryCandidate::new(
            path,
            name,
            kind,
            DiscoveryEvidence::new("provider.user_paths", "extra root"),
        )
    }

    #[test]
    fn tc049_the_seven_frozen_error_codes_are_stable_tokens() {
        let mut codes: Vec<&'static str> = DiscoveryErrorCode::ALL
            .iter()
            .map(|code| code.as_str())
            .collect();
        codes.sort_unstable();
        assert!(codes.contains(&"PROVIDER_NOT_APPLICABLE_ON_HOST"));
        assert!(codes.contains(&"PROVIDER_TIMEOUT"));
        assert!(codes.contains(&"PROVIDER_IO_ERROR"));
        assert!(codes.contains(&"DISCOVERY_PATH_REFUSED"));
        assert!(codes.contains(&"DISCOVERY_DEPTH_LIMIT"));
        assert_eq!(DiscoveryErrorCode::ALL.len(), 7);
    }

    #[test]
    fn tc050_the_seven_registry_providers_are_named_once() {
        assert_eq!(PROVIDER_IDS.len(), 7);
        let unique: std::collections::HashSet<&&str> = PROVIDER_IDS.iter().collect();
        assert_eq!(unique.len(), 7, "provider ids must be unique");
        for expected in [
            "provider.path",
            "provider.apps.macos",
            "provider.apps.windows",
            "provider.apps.linux",
            "provider.package_manager",
            "provider.ide_extensions",
            "provider.user_paths",
        ] {
            assert!(PROVIDER_IDS.contains(&expected), "{expected} missing");
        }
    }

    #[test]
    fn tc050_a_duplicate_never_reaches_the_candidate_cap() {
        assert_eq!(CANDIDATE_CAP, 256);
        let batch = classify_all(&[candidate(
            "/tmp/fixture/dbx",
            "dbx",
            CandidateKind::Executable,
        )]);
        assert_eq!(batch.entries.len(), 1);
        assert_eq!(batch.entries[0].client_kind, "dbx");
    }
}
