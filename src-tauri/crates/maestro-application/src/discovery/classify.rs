//! Candidate classification and de-duplication (TASK-I1.1-013, WP-01).
//!
//! Three rules, all pure functions of one candidate:
//!
//! 1. **A known signature wins.** A candidate that matches
//!    [`super::catalog::SIGNATURES`] becomes `discovered` with that signature's
//!    `client_kind` / `resource_kind` / `adapter_state`.
//! 2. **An unknown candidate is never dropped** (AC-03): it is kept as
//!    `unclassified` with its raw path and every piece of evidence that found
//!    it, so the operator can register it later.
//! 3. **One installation per fingerprint.** Two candidates that resolve to the
//!    same fingerprint produce exactly one installation row; the second is
//!    marked `duplicate` and only its *sources* are merged into the first.
//!
//! The fingerprint is host independent: it is derived from the candidate shape,
//! the normalised path and the bundle id, never from a timestamp, a scan id or
//! the provider that happened to see it.

use super::catalog;
use super::policy;
use super::provider::{
    AdapterState, CandidateKind, DiscoveryCandidate, DiscoveryEvidence, DiscoveryState,
    ResourceKind,
};

/// Prefix of every derived fingerprint.
pub const FINGERPRINT_PREFIX: &str = "fp-";

/// Which product table an installation row belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallationTable {
    /// `cli_installations` (a real CLI executable).
    Cli,
    /// `agent_client_apps` (desktop app, IDE extension, endpoint, developer tool).
    AgentClient,
    /// A duplicate contributes evidence only, never a second row.
    None,
}

/// One classified candidate: what the database will be written from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Classification {
    pub candidate: DiscoveryCandidate,
    pub client_kind: String,
    pub display_name: String,
    pub resource_kind: ResourceKind,
    pub discovery_state: DiscoveryState,
    pub adapter_state: AdapterState,
    pub fingerprint: String,
    /// The signature that matched, `None` for an unclassified candidate.
    pub signature: Option<&'static str>,
    pub evidence: Vec<DiscoveryEvidence>,
}

impl Classification {
    /// A duplicate is evidence about an existing installation, not a new row.
    pub fn installation_table(&self) -> InstallationTable {
        if self.discovery_state == DiscoveryState::Duplicate {
            return InstallationTable::None;
        }
        if self.resource_kind == ResourceKind::CliExecutable {
            InstallationTable::Cli
        } else {
            InstallationTable::AgentClient
        }
    }

    /// The `cli_scan_candidates.resource_kind` token for this candidate.
    pub fn candidate_resource_kind(&self) -> &'static str {
        self.candidate.kind.token()
    }

    /// The `cli_scan_candidates.detection_state` token for this candidate.
    pub fn detection_state(&self) -> &'static str {
        policy::detection_state_for(self.discovery_state)
    }

    pub fn sources(&self) -> Vec<String> {
        let mut sources: Vec<String> = Vec::new();
        for evidence in &self.evidence {
            if !sources.contains(&evidence.source) {
                sources.push(evidence.source.clone());
            }
        }
        sources
    }
}

/// The whole batch: every classification in input order plus the counts the
/// scan result reports.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ClassificationBatch {
    pub entries: Vec<Classification>,
    pub unclassified: usize,
    pub duplicates: usize,
}

impl ClassificationBatch {
    /// Classifications that become product rows (everything but duplicates).
    pub fn installations(&self) -> Vec<&Classification> {
        self.entries
            .iter()
            .filter(|entry| entry.installation_table() != InstallationTable::None)
            .collect()
    }
}

/// Dependency-free 64-bit FNV-1a; the fingerprint only has to be stable and
/// well distributed, not cryptographic.
fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// `fp-<16 lowercase hex>` over `shape`, normalised path and bundle id.
///
/// The unit separator (`0x1f`) cannot appear in a file name, so no arrangement
/// of path and bundle id can impersonate another candidate's preimage.
pub fn fingerprint(kind: CandidateKind, path: &str, bundle_id: Option<&str>) -> String {
    let normalized = policy::normalize(path).unwrap_or_else(|| path.replace('\\', "/"));
    let mut preimage = String::new();
    preimage.push_str(kind.token());
    preimage.push('\u{1f}');
    preimage.push_str(&normalized);
    preimage.push('\u{1f}');
    preimage.push_str(bundle_id.unwrap_or(""));
    format!("{FINGERPRINT_PREFIX}{:016x}", fnv1a64(preimage.as_bytes()))
}

fn display_name_for(candidate: &DiscoveryCandidate) -> String {
    let name = candidate.file_name.trim();
    if name.is_empty() {
        let normalized =
            policy::normalize(&candidate.path).unwrap_or_else(|| candidate.path.clone());
        return normalized
            .rsplit('/')
            .find(|part| !part.is_empty())
            .unwrap_or("unknown")
            .to_string();
    }
    name.to_string()
}

/// The resource kind an *unclassified* candidate has by its own shape.
///
/// `agent_client_apps.resource_kind` has no `cli_executable` member, so an
/// unrecognised executable is recorded as a `developer_tool` that is explicitly
/// `unclassified` — visible, never assignable.
pub fn unclassified_resource_kind(kind: CandidateKind) -> ResourceKind {
    match kind {
        CandidateKind::Bundle | CandidateKind::DesktopEntry => ResourceKind::DesktopApp,
        CandidateKind::ExtensionDirectory => ResourceKind::IdeExtension,
        CandidateKind::Endpoint => ResourceKind::LocalEndpoint,
        CandidateKind::Executable => ResourceKind::DeveloperTool,
    }
}

/// Classify one candidate. Never returns `None`: every candidate is kept.
pub fn classify(candidate: &DiscoveryCandidate) -> Classification {
    let fingerprint = fingerprint(
        candidate.kind,
        &candidate.path,
        candidate.bundle_id.as_deref(),
    );
    let mut evidence = candidate.evidence.clone();
    if evidence.is_empty() {
        evidence.push(DiscoveryEvidence::new("unknown", "no provider evidence"));
    }
    match catalog::match_candidate(candidate) {
        Some(signature) => Classification {
            candidate: candidate.clone(),
            client_kind: signature.client_kind.to_string(),
            display_name: signature.display_name.to_string(),
            resource_kind: signature.resource_kind,
            discovery_state: DiscoveryState::Discovered,
            adapter_state: signature.adapter_state,
            fingerprint,
            signature: Some(signature.client_kind),
            evidence,
        },
        None => Classification {
            candidate: candidate.clone(),
            client_kind: "unclassified".to_string(),
            display_name: display_name_for(candidate),
            resource_kind: unclassified_resource_kind(candidate.kind),
            discovery_state: DiscoveryState::Unclassified,
            adapter_state: AdapterState::Unsupported,
            fingerprint,
            signature: None,
            evidence,
        },
    }
}

/// Merge `extra` sources into `into` without losing or reordering any of them.
pub fn merge_evidence(into: &mut Vec<DiscoveryEvidence>, extra: &[DiscoveryEvidence]) {
    for evidence in extra {
        if !into.contains(evidence) {
            into.push(evidence.clone());
        }
    }
}

/// Classify a whole provider batch and de-duplicate by fingerprint.
///
/// The *first* occurrence keeps its state and absorbs the later sources; every
/// later occurrence becomes `Duplicate` and contributes nothing but evidence.
pub fn classify_all(candidates: &[DiscoveryCandidate]) -> ClassificationBatch {
    let mut batch = ClassificationBatch::default();
    let mut seen: Vec<(String, usize)> = Vec::new();
    for candidate in candidates {
        let mut entry = classify(candidate);
        if let Some((_, index)) = seen
            .iter()
            .find(|(fingerprint, _)| fingerprint == &entry.fingerprint)
        {
            let index = *index;
            let extra = entry.evidence.clone();
            merge_evidence(&mut batch.entries[index].evidence, &extra);
            entry.discovery_state = DiscoveryState::Duplicate;
            batch.duplicates += 1;
        } else {
            seen.push((entry.fingerprint.clone(), batch.entries.len()));
            if entry.discovery_state == DiscoveryState::Unclassified {
                batch.unclassified += 1;
            }
        }
        batch.entries.push(entry);
    }
    batch
}

#[cfg(test)]
mod tests {
    use super::*;

    fn candidate(
        path: &str,
        file_name: &str,
        kind: CandidateKind,
        source: &str,
    ) -> DiscoveryCandidate {
        DiscoveryCandidate::new(
            path,
            file_name,
            kind,
            DiscoveryEvidence::new(source, "fixture"),
        )
    }

    #[test]
    fn tc049_fingerprint_fixed_vectors_are_host_independent() {
        assert_eq!(
            fingerprint(CandidateKind::Executable, "/usr/local/bin/claude", None),
            fingerprint(CandidateKind::Executable, "/usr/local/bin/claude", None)
        );
        assert_eq!(
            fingerprint(CandidateKind::Executable, "/usr/local/bin/./claude", None),
            fingerprint(CandidateKind::Executable, "/usr/local/bin/claude", None),
            "normalisation must not change the fingerprint"
        );
        assert_eq!(
            fingerprint(
                CandidateKind::Bundle,
                "/Applications/Doubao.app",
                Some("com.doubao.Doubao")
            ),
            "fp-e767851a511f50e2",
            "the pinned vector fixes the preimage layout"
        );
        assert_eq!(
            fingerprint(CandidateKind::Executable, "/usr/local/bin/claude", None),
            "fp-aad14654c0109fa0"
        );
        let a = fingerprint(CandidateKind::Bundle, "/Applications/Doubao.app", None);
        let b = fingerprint(
            CandidateKind::Bundle,
            "/Applications/Doubao.app",
            Some("com.doubao.Doubao"),
        );
        assert_ne!(a, b, "the bundle id is part of the identity");
        assert!(a.starts_with(FINGERPRINT_PREFIX));
        assert_eq!(a.len(), FINGERPRINT_PREFIX.len() + 16);
    }

    #[test]
    fn tc049_doubao_desktop_cli_and_dbx_never_collapse() {
        let desktop = classify(&candidate(
            "/fixture/Doubao.app",
            "Doubao.app",
            CandidateKind::Bundle,
            "provider.user_paths",
        ));
        let cli = classify(&candidate(
            "/fixture/bin/doubao",
            "doubao",
            CandidateKind::Executable,
            "provider.user_paths",
        ));
        let dbx = classify(&candidate(
            "/fixture/bin/dbx",
            "dbx",
            CandidateKind::Executable,
            "provider.user_paths",
        ));

        assert_eq!(desktop.client_kind, "doubao_desktop");
        assert_eq!(desktop.resource_kind, ResourceKind::DesktopApp);
        assert_eq!(desktop.adapter_state, AdapterState::Unsupported);
        assert_eq!(desktop.installation_table(), InstallationTable::AgentClient);

        assert_eq!(cli.client_kind, "doubao_cli");
        assert_eq!(cli.resource_kind, ResourceKind::CliExecutable);
        assert_eq!(cli.installation_table(), InstallationTable::Cli);

        assert_eq!(dbx.client_kind, "dbx");
        assert_eq!(dbx.resource_kind, ResourceKind::DeveloperTool);
        assert_eq!(dbx.installation_table(), InstallationTable::AgentClient);

        let fingerprints = [&desktop.fingerprint, &cli.fingerprint, &dbx.fingerprint];
        assert_eq!(
            fingerprints
                .iter()
                .collect::<std::collections::HashSet<_>>()
                .len(),
            3,
            "the three Doubao resources need three distinct fingerprints"
        );
    }

    #[test]
    fn tc050_unknown_candidates_are_preserved_as_unclassified() {
        let unknown_bin = classify(&candidate(
            "/fixture/some-unknown-agent",
            "some-unknown-agent",
            CandidateKind::Executable,
            "provider.user_paths",
        ));
        let unknown_app = classify(&candidate(
            "/fixture/SomeUnknownClient.app",
            "SomeUnknownClient.app",
            CandidateKind::Bundle,
            "provider.user_paths",
        ));
        for entry in [&unknown_bin, &unknown_app] {
            assert_eq!(entry.discovery_state, DiscoveryState::Unclassified);
            assert_eq!(entry.client_kind, "unclassified");
            assert_eq!(entry.adapter_state, AdapterState::Unsupported);
            assert_eq!(entry.detection_state(), "unclassified");
            assert!(!entry.evidence.is_empty(), "evidence must survive");
        }
        assert_eq!(unknown_bin.resource_kind, ResourceKind::DeveloperTool);
        assert_eq!(unknown_app.resource_kind, ResourceKind::DesktopApp);
        assert_ne!(unknown_bin.fingerprint, unknown_app.fingerprint);
        assert_eq!(unknown_app.display_name, "SomeUnknownClient.app");
    }

    #[test]
    fn tc050_the_same_install_seen_twice_merges_sources_and_stays_one_row() {
        let batch = classify_all(&[
            candidate(
                "/usr/local/bin/opencode",
                "opencode",
                CandidateKind::Executable,
                "provider.path",
            ),
            candidate(
                "/opt/homebrew/bin/opencode",
                "opencode",
                CandidateKind::Executable,
                "provider.path",
            ),
            candidate(
                "/usr/local/bin/opencode",
                "opencode",
                CandidateKind::Executable,
                "provider.package_manager",
            ),
        ]);
        // Three different paths ⇒ three distinct fingerprints; the third one
        // repeats the first path, so it is the only duplicate.
        assert_eq!(batch.entries.len(), 3);
        assert_eq!(batch.duplicates, 1);
        assert_eq!(batch.installations().len(), 2);
        assert_eq!(
            batch.entries[0].discovery_state,
            DiscoveryState::Discovered,
            "the first occurrence keeps the state"
        );
        assert_eq!(batch.entries[2].discovery_state, DiscoveryState::Duplicate);
        assert_eq!(
            batch.entries[0].sources(),
            vec![
                "provider.path".to_string(),
                "provider.package_manager".to_string()
            ],
            "sources merge only inside one fingerprint"
        );
        assert_eq!(
            batch.entries[2].installation_table(),
            InstallationTable::None
        );
    }

    #[test]
    fn tc050_unclassified_duplicates_keep_their_source_evidence_too() {
        let batch = classify_all(&[
            candidate(
                "/fixture/some-unknown-agent",
                "some-unknown-agent",
                CandidateKind::Executable,
                "provider.user_paths",
            ),
            candidate(
                "/fixture/some-unknown-agent",
                "some-unknown-agent",
                CandidateKind::Executable,
                "provider.path",
            ),
        ]);
        assert_eq!(batch.unclassified, 1);
        assert_eq!(batch.duplicates, 1);
        assert_eq!(batch.entries[0].sources().len(), 2);
    }
}
