//! `provider.apps.macos` — the macOS application directories.
//!
//! Only `.app` bundles are read, and of a bundle only the fixed
//! `Contents/Info.plist` (bounded, `CFBundleIdentifier` +
//! `CFBundleShortVersionString`). A binary plist or an unreadable plist is not
//! an error: the bundle is kept with its path and name, which is what makes an
//! unknown `.app` an `unclassified` record instead of a lost one (AC-03).

use std::path::Path;

use maestro_application::discovery::policy::{self, FileKind, APPS_MACOS_POLICY};
use maestro_application::discovery::{
    CandidateKind, DiscoveryCandidate, DiscoveryEvidence, DiscoveryProvider, DiscoveryScope,
    Platform, ProviderFailure, ProviderPolicy, ProviderReport,
};

use super::{bundle_identity, read_metadata, walk_root, WalkStats};

pub struct AppsMacosProvider;

impl DiscoveryProvider for AppsMacosProvider {
    fn provider_id(&self) -> &'static str {
        APPS_MACOS_POLICY.provider_id
    }

    fn policy(&self) -> &'static ProviderPolicy {
        &APPS_MACOS_POLICY
    }

    fn discover(
        &self,
        _scope: &DiscoveryScope,
        roots: &[String],
    ) -> Result<ProviderReport, ProviderFailure> {
        if Platform::host() != Platform::MacOs {
            return Err(ProviderFailure::not_applicable(
                self.provider_id(),
                Platform::host().token(),
            ));
        }
        let mut stats = WalkStats::default();
        let mut candidates: Vec<DiscoveryCandidate> = Vec::new();
        for root in roots {
            if candidates.len() >= APPS_MACOS_POLICY.candidate_cap {
                break;
            }
            let source = "provider.apps.macos".to_string();
            let mut visit = |entry: &super::WalkEntry| {
                if entry.kind != FileKind::BundleDirectory
                    || candidates.len() >= APPS_MACOS_POLICY.candidate_cap
                {
                    return;
                }
                collect_bundle(
                    Path::new(&entry.path),
                    &entry.name,
                    &source,
                    &mut candidates,
                );
            };
            walk_root(root, &APPS_MACOS_POLICY, &mut stats, &mut visit);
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

/// One `.app` bundle → one candidate, plus the fixed-sub-path metadata probe.
fn collect_bundle(path: &Path, name: &str, source: &str, candidates: &mut Vec<DiscoveryCandidate>) {
    let (bundle_id, version) = bundle_identity(path);
    let plist = path.join("Contents").join("Info.plist");
    let detail =
        if read_metadata(&plist, FileKind::BundleMetadata, super::MAX_METADATA_BYTES).is_some() {
            "Contents/Info.plist read"
        } else {
            "Contents/Info.plist absent or unreadable"
        };
    let mut candidate = DiscoveryCandidate::new(
        path.to_string_lossy().into_owned(),
        name.to_string(),
        CandidateKind::Bundle,
        DiscoveryEvidence::new(source.to_string(), detail),
    );
    if let Some(bundle_id) = bundle_id {
        candidate = candidate.with_bundle_id(bundle_id);
    }
    if let Some(version) = version {
        candidate = candidate.with_version(version);
    }
    candidates.push(candidate);
}

/// The pure policy helper the bundle probe relies on.
pub fn bundle_root_is_bounded(root: &str, bundle: &str) -> bool {
    matches!(
        (policy::normalize(root), policy::normalize(bundle)),
        (Some(root), Some(bundle)) if policy::is_within(&root, &bundle)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(target_os = "macos")]
    use crate::discovery::providers::tests::fixture_root;

    #[cfg(target_os = "macos")]
    fn write_bundle(root: &Path, name: &str, plist: &str) {
        let bundle = root.join(name);
        let contents = bundle.join("Contents");
        std::fs::create_dir_all(&contents).expect("bundle contents");
        std::fs::write(contents.join("Info.plist"), plist).expect("info.plist");
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn tc049_macos_provider_reads_bundle_identity_and_keeps_unknown_apps() {
        let root = fixture_root("apps-macos");
        std::fs::create_dir_all(&root).expect("root");
        write_bundle(
            &root,
            "Doubao.app",
            "<plist><dict><key>CFBundleIdentifier</key><string>com.doubao.Doubao</string>\
             <key>CFBundleShortVersionString</key><string>2.1.0</string></dict></plist>",
        );
        write_bundle(&root, "SomeUnknownClient.app", "bplist00binary");

        let report = AppsMacosProvider
            .discover(
                &DiscoveryScope::default(),
                &[root.to_string_lossy().into_owned()],
            )
            .expect("macos provider scans");
        assert_eq!(report.candidates.len(), 2);
        let doubao = report
            .candidates
            .iter()
            .find(|candidate| candidate.file_name == "Doubao.app")
            .expect("doubao bundle");
        assert_eq!(doubao.bundle_id.as_deref(), Some("com.doubao.Doubao"));
        assert_eq!(doubao.version_raw.as_deref(), Some("2.1.0"));
        let unknown = report
            .candidates
            .iter()
            .find(|candidate| candidate.file_name == "SomeUnknownClient.app")
            .expect("unknown bundle is kept");
        assert_eq!(unknown.bundle_id, None);
        assert_eq!(unknown.kind, CandidateKind::Bundle);
        let canonical_root = std::fs::canonicalize(&root).expect("canonical root");
        assert!(bundle_root_is_bounded(
            &canonical_root.to_string_lossy(),
            &unknown.path
        ));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn tc050_the_platform_gate_is_explicit_not_a_silent_empty_scan() {
        let report = AppsMacosProvider.discover(&DiscoveryScope::default(), &[]);
        if Platform::host() != Platform::MacOs {
            let failure = report.expect_err("non-macOS hosts report not_applicable");
            assert_eq!(
                failure.code,
                maestro_application::discovery::DiscoveryErrorCode::ProviderNotApplicableOnHost
            );
        }
    }
}
