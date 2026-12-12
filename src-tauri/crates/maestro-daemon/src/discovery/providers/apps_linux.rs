//! `provider.apps.linux` — XDG desktop entries.
//!
//! Only `.desktop` files are opened, with an 8 KiB cap. `Name=` and `Exec=` are
//! read; `NoDisplay=true` is recorded as evidence rather than used to drop the
//! entry. A desktop entry whose name no signature recognises stays a candidate
//! and becomes `unclassified` (AC-03), so Linux has the same AC-01/AC-03 shape
//! as the two GUI platforms.

use maestro_application::discovery::policy::{self, FileKind, APPS_LINUX_POLICY};
use maestro_application::discovery::{
    catalog, CandidateKind, DiscoveryCandidate, DiscoveryEvidence, DiscoveryProvider,
    DiscoveryScope, Platform, ProviderFailure, ProviderPolicy, ProviderReport,
};

use super::{parse_desktop_entry, read_metadata, walk_root, WalkStats, MAX_DESKTOP_BYTES};

pub struct AppsLinuxProvider;

impl DiscoveryProvider for AppsLinuxProvider {
    fn provider_id(&self) -> &'static str {
        APPS_LINUX_POLICY.provider_id
    }

    fn policy(&self) -> &'static ProviderPolicy {
        &APPS_LINUX_POLICY
    }

    fn discover(
        &self,
        _scope: &DiscoveryScope,
        roots: &[String],
    ) -> Result<ProviderReport, ProviderFailure> {
        if Platform::host() != Platform::Linux {
            return Err(ProviderFailure::not_applicable(
                self.provider_id(),
                Platform::host().token(),
            ));
        }
        let mut stats = WalkStats::default();
        let mut candidates: Vec<DiscoveryCandidate> = Vec::new();
        for root in roots {
            if candidates.len() >= APPS_LINUX_POLICY.candidate_cap {
                break;
            }
            let source = "provider.apps.linux".to_string();
            let mut visit = |entry: &super::WalkEntry| {
                if entry.kind != FileKind::DesktopEntry
                    || candidates.len() >= APPS_LINUX_POLICY.candidate_cap
                {
                    return;
                }
                let Some(text) =
                    read_metadata(&entry.path, FileKind::DesktopEntry, MAX_DESKTOP_BYTES)
                else {
                    // The file exists but may not be opened: keep no candidate
                    // rather than a candidate based on nothing.
                    return;
                };
                let parsed = parse_desktop_entry(&text);
                let stem = catalog::stem(&entry.name);
                let mut candidate = DiscoveryCandidate::new(
                    policy::normalize(&entry.path.to_string_lossy())
                        .unwrap_or_else(|| entry.path.to_string_lossy().into_owned()),
                    entry.name.clone(),
                    CandidateKind::DesktopEntry,
                    DiscoveryEvidence::new(
                        source.clone(),
                        format!(
                            "Name={} Exec={} NoDisplay={}",
                            parsed.name.clone().unwrap_or_else(|| "-".to_string()),
                            parsed.exec.clone().unwrap_or_else(|| "-".to_string()),
                            parsed.hidden
                        ),
                    ),
                );
                // The desktop file's own id is its package identity.
                candidate = candidate.with_bundle_id(stem);
                candidates.push(candidate);
            };
            walk_root(root, &APPS_LINUX_POLICY, &mut stats, &mut visit);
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
    fn tc049_linux_desktop_entries_are_parsed_without_a_shell() {
        let root = fixture_root("apps-linux");
        std::fs::create_dir_all(&root).expect("root");
        std::fs::write(
            root.join("cursor.desktop"),
            "[Desktop Entry]\nName=Cursor\nExec=/usr/bin/cursor %F\n",
        )
        .expect("desktop entry");
        std::fs::write(
            root.join("some-unknown-client.desktop"),
            "[Desktop Entry]\nName=Some Unknown\nExec=some-unknown-client\nNoDisplay=true\n",
        )
        .expect("unknown desktop entry");

        if Platform::host() != Platform::Linux {
            // The deterministic parse is still proven; the enumeration itself is
            // exercised on a Linux host by the same suite.
            assert_eq!(catalog::stem("cursor.desktop"), "cursor");
            let _ = std::fs::remove_dir_all(&root);
            return;
        }
        let report = AppsLinuxProvider
            .discover(
                &DiscoveryScope::default(),
                &[root.to_string_lossy().into_owned()],
            )
            .expect("linux provider scans");
        assert_eq!(report.candidates.len(), 2);
        assert!(report
            .candidates
            .iter()
            .any(|candidate| candidate.bundle_id.as_deref() == Some("some-unknown-client")));
        let _ = std::fs::remove_dir_all(&root);
    }
}
