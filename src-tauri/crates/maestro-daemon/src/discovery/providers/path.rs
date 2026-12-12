//! `provider.path` — the process `PATH` directories (files only, no recursion).

use maestro_application::discovery::policy::{self, PATH_POLICY};
use maestro_application::discovery::{
    CandidateKind, DiscoveryCandidate, DiscoveryEvidence, DiscoveryProvider, DiscoveryScope,
    ProviderFailure, ProviderPolicy, ProviderReport,
};

use super::{admits, walk_root, WalkStats};

pub struct PathProvider;

impl DiscoveryProvider for PathProvider {
    fn provider_id(&self) -> &'static str {
        PATH_POLICY.provider_id
    }

    fn policy(&self) -> &'static ProviderPolicy {
        &PATH_POLICY
    }

    fn discover(
        &self,
        _scope: &DiscoveryScope,
        roots: &[String],
    ) -> Result<ProviderReport, ProviderFailure> {
        let mut stats = WalkStats::default();
        let mut candidates: Vec<DiscoveryCandidate> = Vec::new();
        for root in roots {
            if candidates.len() >= PATH_POLICY.candidate_cap {
                break;
            }
            let source = "provider.path".to_string();
            let mut visit = |entry: &super::WalkEntry| {
                if entry.is_dir || candidates.len() >= PATH_POLICY.candidate_cap {
                    return;
                }
                if !admits(&entry.name, false) {
                    return;
                }
                let Some(normalized) = policy::normalize(&entry.path.to_string_lossy()) else {
                    return;
                };
                candidates.push(DiscoveryCandidate::new(
                    normalized,
                    entry.name.clone(),
                    CandidateKind::Executable,
                    DiscoveryEvidence::new(
                        source.clone(),
                        format!("PATH directory depth {}", entry.depth),
                    ),
                ));
            };
            walk_root(root, &PATH_POLICY, &mut stats, &mut visit);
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
    fn tc049_path_provider_finds_a_known_executable_and_keeps_an_unknown_agent() {
        let root = fixture_root("path");
        std::fs::create_dir_all(&root).expect("fixture root");
        std::fs::write(root.join("doubao"), b"#!/bin/sh\n").expect("doubao");
        std::fs::write(root.join("dbx"), b"#!/bin/sh\n").expect("dbx");
        std::fs::write(root.join("some-unknown-agent"), b"#!/bin/sh\n").expect("unknown");
        std::fs::write(root.join("awk"), b"#!/bin/sh\n").expect("irrelevant binary");

        let report = PathProvider
            .discover(
                &DiscoveryScope::default(),
                &[root.to_string_lossy().into_owned()],
            )
            .expect("path provider scans");
        let names: Vec<&str> = report
            .candidates
            .iter()
            .map(|c| c.file_name.as_str())
            .collect();
        assert!(names.contains(&"doubao"));
        assert!(names.contains(&"dbx"));
        assert!(names.contains(&"some-unknown-agent"));
        assert!(
            !names.contains(&"awk"),
            "an unrelated system binary is not an agent client candidate"
        );
        assert!(report.entries_scanned >= 4);
        let _ = std::fs::remove_dir_all(&root);
    }
}
