//! `provider.package_manager` — package-manager metadata directories.
//!
//! Only directory *names* are used: a Homebrew cask directory or an npm global
//! package directory that is a known CLI name proves the CLI is installed even
//! when it is not on `PATH`. Nothing is executed and no package manifest is
//! parsed beyond the directory name.

use maestro_application::discovery::policy::{self, PACKAGE_MANAGER_POLICY};
use maestro_application::discovery::{
    catalog, CandidateKind, DiscoveryCandidate, DiscoveryEvidence, DiscoveryProvider,
    DiscoveryScope, ProviderFailure, ProviderPolicy, ProviderReport,
};

use super::{is_catalog_executable, walk_root, WalkStats};

pub struct PackageManagerProvider;

impl DiscoveryProvider for PackageManagerProvider {
    fn provider_id(&self) -> &'static str {
        PACKAGE_MANAGER_POLICY.provider_id
    }

    fn policy(&self) -> &'static ProviderPolicy {
        &PACKAGE_MANAGER_POLICY
    }

    fn discover(
        &self,
        _scope: &DiscoveryScope,
        roots: &[String],
    ) -> Result<ProviderReport, ProviderFailure> {
        let mut stats = WalkStats::default();
        let mut candidates: Vec<DiscoveryCandidate> = Vec::new();
        for root in roots {
            if candidates.len() >= PACKAGE_MANAGER_POLICY.candidate_cap {
                break;
            }
            let source = "provider.package_manager".to_string();
            let mut visit = |entry: &super::WalkEntry| {
                if !entry.is_dir || candidates.len() >= PACKAGE_MANAGER_POLICY.candidate_cap {
                    return;
                }
                let name = catalog::stem(&entry.name);
                // Only a name that is a catalog CLI is evidence of a CLI install;
                // a package directory is metadata, not an executable path.
                if !is_catalog_executable(&name) {
                    return;
                }
                candidates.push(DiscoveryCandidate::new(
                    policy::normalize(&entry.path.to_string_lossy())
                        .unwrap_or_else(|| entry.path.to_string_lossy().into_owned()),
                    name,
                    CandidateKind::Executable,
                    DiscoveryEvidence::new(
                        source.clone(),
                        format!("package manager metadata depth {}", entry.depth),
                    ),
                ));
            };
            walk_root(root, &PACKAGE_MANAGER_POLICY, &mut stats, &mut visit);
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::discovery::providers::tests::fixture_root;

    #[test]
    fn tc049_package_metadata_uses_directory_names_only() {
        let root = fixture_root("package-manager");
        std::fs::create_dir_all(root.join("dbx")).expect("cask dir");
        std::fs::create_dir_all(root.join("unrelated-package")).expect("other dir");
        let report = PackageManagerProvider
            .discover(
                &DiscoveryScope::default(),
                &[root.to_string_lossy().into_owned()],
            )
            .expect("package provider scans");
        assert_eq!(report.candidates.len(), 1);
        assert_eq!(report.candidates[0].file_name, "dbx");
        let _ = std::fs::remove_dir_all(&root);
    }
}
