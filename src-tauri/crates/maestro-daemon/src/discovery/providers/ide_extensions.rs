//! `provider.ide_extensions` — IDE extension directories.
//!
//! An extension directory is `<publisher>.<name>-<version>`; the directory name
//! is the package identity, so no manifest is opened. Only an extension whose
//! identity matches the catalogue (or looks like an agent client) becomes a
//! candidate; the rest are not agent clients and never enter the tables.

use maestro_application::discovery::policy::{self, IDE_EXTENSIONS_POLICY};
use maestro_application::discovery::{
    CandidateKind, DiscoveryCandidate, DiscoveryEvidence, DiscoveryProvider, DiscoveryScope,
    ProviderFailure, ProviderPolicy, ProviderReport,
};

use super::{is_catalog_executable, looks_like_agent_name, walk_root, WalkStats};

pub struct IdeExtensionsProvider;

impl DiscoveryProvider for IdeExtensionsProvider {
    fn provider_id(&self) -> &'static str {
        IDE_EXTENSIONS_POLICY.provider_id
    }

    fn policy(&self) -> &'static ProviderPolicy {
        &IDE_EXTENSIONS_POLICY
    }

    fn discover(
        &self,
        _scope: &DiscoveryScope,
        roots: &[String],
    ) -> Result<ProviderReport, ProviderFailure> {
        let mut stats = WalkStats::default();
        let mut candidates: Vec<DiscoveryCandidate> = Vec::new();
        for root in roots {
            if candidates.len() >= IDE_EXTENSIONS_POLICY.candidate_cap {
                break;
            }
            let source = "provider.ide_extensions".to_string();
            let mut visit = |entry: &super::WalkEntry| {
                if !entry.is_dir || candidates.len() >= IDE_EXTENSIONS_POLICY.candidate_cap {
                    return;
                }
                // `<publisher>.<name>-<version>`: an extension id always has a
                // dot and a `-` version separator.
                let lower = entry.name.to_ascii_lowercase();
                if !lower.contains('.') || !lower.contains('-') {
                    return;
                }
                let identity = extension_identity(&lower);
                if !admits_extension(&identity) {
                    return;
                }
                candidates.push(
                    DiscoveryCandidate::new(
                        policy::normalize(&entry.path.to_string_lossy())
                            .unwrap_or_else(|| entry.path.to_string_lossy().into_owned()),
                        entry.name.clone(),
                        CandidateKind::ExtensionDirectory,
                        DiscoveryEvidence::new(
                            source.clone(),
                            format!("extension directory {identity}"),
                        ),
                    )
                    .with_bundle_id(identity),
                );
            };
            walk_root(root, &IDE_EXTENSIONS_POLICY, &mut stats, &mut visit);
        }
        Ok(ProviderReport {
            candidates,
            entries_scanned: stats.entries,
            depth_truncated: stats.depth_truncated,
            refused_paths: stats.refused,
            entry_cap_hit: stats.entry_cap_hit,
        })
    }
}

/// `publisher.name-1.2.3` → `publisher.name` (the version is not identity).
pub fn extension_identity(directory_name: &str) -> String {
    let lower = directory_name.to_ascii_lowercase();
    match lower.rfind('-') {
        Some(index) if index > 0 => lower[..index].to_string(),
        _ => lower,
    }
}

fn admits_extension(identity: &str) -> bool {
    is_catalog_executable(identity)
        || looks_like_agent_name(identity)
        || maestro_application::discovery::catalog::SIGNATURES
            .iter()
            .any(|signature| signature.bundle_ids.contains(&identity))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::discovery::providers::tests::fixture_root;

    #[test]
    fn tc049_the_extension_identity_drops_the_version_not_the_publisher() {
        assert_eq!(
            extension_identity("saoudrizwan.claude-dev-3.2.1"),
            "saoudrizwan.claude-dev"
        );
        assert_eq!(extension_identity("plain"), "plain");
    }

    #[test]
    fn tc050_only_agent_extension_directories_are_admitted() {
        let root = fixture_root("ide-extensions");
        std::fs::create_dir_all(root.join("saoudrizwan.claude-dev-3.2.1")).expect("cline");
        std::fs::create_dir_all(root.join("rooveterinaryinc.roo-cline-3.1.0")).expect("roo");
        std::fs::create_dir_all(root.join("ms-python.python-2024.1.0")).expect("python");
        let report = IdeExtensionsProvider
            .discover(
                &DiscoveryScope::default(),
                &[root.to_string_lossy().into_owned()],
            )
            .expect("ide provider scans");
        let kinds: Vec<&str> = report
            .candidates
            .iter()
            .map(|c| c.file_name.as_str())
            .collect();
        assert_eq!(report.candidates.len(), 2, "{kinds:?}");
        assert!(report
            .candidates
            .iter()
            .any(|candidate| candidate.bundle_id.as_deref() == Some("saoudrizwan.claude-dev")));
        assert!(!kinds.iter().any(|name| name.contains("python")));
        let _ = std::fs::remove_dir_all(&root);
    }
}
