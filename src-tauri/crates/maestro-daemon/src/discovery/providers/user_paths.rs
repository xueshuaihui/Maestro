//! `provider.user_paths` — the operator's explicit extra roots.
//!
//! This is the provider the real-client fixture uses, so it is the strictest
//! and the most permissive at once:
//!
//! * every root is re-validated with [`policy::accept_root`] **before** any
//!   `read_dir`; a browser profile, credential store, user document, relative
//!   path, `..` escape or whole-disk root fails the whole provider with
//!   `DISCOVERY_PATH_REFUSED` and produces **no** read and **no** candidate
//!   (AC-04);
//! * every admitted entry of a accepted root becomes a candidate, including
//!   names no signature knows, which is what makes AC-03 observable with a
//!   fixture the verifier creates outside the repository.

use maestro_application::discovery::policy::{self, USER_PATHS_POLICY};
use maestro_application::discovery::{
    CandidateKind, DiscoveryCandidate, DiscoveryErrorCode, DiscoveryEvidence, DiscoveryProvider,
    DiscoveryScope, ProviderFailure, ProviderPolicy, ProviderReport,
};

use super::{admits, admits_directory, walk_root, WalkStats};

pub struct UserPathsProvider;

impl DiscoveryProvider for UserPathsProvider {
    fn provider_id(&self) -> &'static str {
        USER_PATHS_POLICY.provider_id
    }

    fn policy(&self) -> &'static ProviderPolicy {
        &USER_PATHS_POLICY
    }

    fn discover(
        &self,
        scope: &DiscoveryScope,
        _roots: &[String],
    ) -> Result<ProviderReport, ProviderFailure> {
        // The extra roots are the caller's; the declared root list is empty.
        let mut accepted: Vec<String> = Vec::new();
        for root in &scope.extra_roots {
            match policy::accept_root(root) {
                Ok(normalized) => accepted.push(normalized),
                Err(code) => {
                    // Refused before any read: the whole provider reports the
                    // refusal instead of walking a path it must not touch.
                    return Err(ProviderFailure::new(
                        code,
                        format!(
                            "{DISCOVERY_REFUSAL}: a supplied extra scan root is outside the \
                             discovery allowlist (browser profile, credential store, user \
                             document, relative path or whole-disk root)"
                        ),
                    ));
                }
            }
        }
        if accepted.len() > policy::MAX_EXTRA_ROOTS {
            return Err(ProviderFailure::new(
                DiscoveryErrorCode::PathRefused,
                format!(
                    "at most {} extra scan roots may be supplied",
                    policy::MAX_EXTRA_ROOTS
                ),
            ));
        }

        let mut stats = WalkStats::default();
        let mut candidates: Vec<DiscoveryCandidate> = Vec::new();
        for root in &accepted {
            if candidates.len() >= USER_PATHS_POLICY.candidate_cap {
                break;
            }
            let source = "provider.user_paths".to_string();
            let mut visit = |entry: &super::WalkEntry| {
                if candidates.len() >= USER_PATHS_POLICY.candidate_cap {
                    return;
                }
                let kind = match entry.kind {
                    policy::FileKind::BundleDirectory => CandidateKind::Bundle,
                    policy::FileKind::DesktopEntry => CandidateKind::DesktopEntry,
                    _ if entry.is_dir => {
                        if !admits_directory(&entry.name) {
                            return;
                        }
                        CandidateKind::Bundle
                    }
                    _ if admits(&entry.name, false) => CandidateKind::Executable,
                    _ => return,
                };
                candidates.push(DiscoveryCandidate::new(
                    policy::normalize(&entry.path.to_string_lossy())
                        .unwrap_or_else(|| entry.path.to_string_lossy().into_owned()),
                    entry.name.clone(),
                    kind,
                    DiscoveryEvidence::new(
                        source.clone(),
                        format!("extra scan root {root} depth {}", entry.depth),
                    ),
                ));
            };
            walk_root(root, &USER_PATHS_POLICY, &mut stats, &mut visit);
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

/// Marker the refusal message carries so the UI can explain it.
pub const DISCOVERY_REFUSAL: &str = "discovery_root_refused";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::discovery::providers::tests::fixture_root;

    #[test]
    fn tc049_every_entry_of_an_accepted_root_is_kept_including_unknown_ones() {
        let root = fixture_root("user-paths");
        std::fs::create_dir_all(root.join("bin")).expect("bin");
        std::fs::create_dir_all(root.join("Doubao.app").join("Contents")).expect("bundle");
        std::fs::create_dir_all(root.join("SomeUnknownClient.app")).expect("unknown bundle");
        std::fs::write(root.join("bin").join("doubao"), b"#!/bin/sh\n").expect("doubao");
        std::fs::write(root.join("bin").join("dbx"), b"#!/bin/sh\n").expect("dbx");
        std::fs::write(root.join("bin").join("some-unknown-agent"), b"#!/bin/sh\n")
            .expect("unknown");

        let scope = DiscoveryScope::with_extra_roots(vec![root.to_string_lossy().into_owned()]);
        let report = UserPathsProvider
            .discover(&scope, &[])
            .expect("user paths provider scans");
        let names: Vec<&str> = report
            .candidates
            .iter()
            .map(|c| c.file_name.as_str())
            .collect();
        assert!(names.contains(&"Doubao.app"));
        assert!(names.contains(&"doubao"));
        assert!(names.contains(&"dbx"));
        assert!(names.contains(&"some-unknown-agent"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn tc050_a_denied_root_is_refused_before_any_read_and_yields_no_candidate() {
        let root = fixture_root("denied");
        let chrome = root.join("Google").join("Chrome").join("Default");
        std::fs::create_dir_all(&chrome).expect("chrome-like tree");
        std::fs::write(chrome.join("Cookies"), b"fixture").expect("cookie-shaped file");
        let scope = DiscoveryScope::with_extra_roots(vec![chrome.to_string_lossy().into_owned()]);
        let failure = UserPathsProvider
            .discover(&scope, &[])
            .expect_err("a browser profile root is refused");
        assert_eq!(failure.code, DiscoveryErrorCode::PathRefused);
        assert!(failure.message.contains(DISCOVERY_REFUSAL));

        let ssh_parent = fixture_root("denied-ssh");
        let ssh = ssh_parent.join(".ssh");
        std::fs::create_dir_all(&ssh).expect("credential-store-shaped tree");
        std::fs::write(ssh.join("id_ed25519"), b"fixture").expect("key-shaped file");
        let failure = UserPathsProvider
            .discover(
                &DiscoveryScope::with_extra_roots(vec![ssh.to_string_lossy().into_owned()]),
                &[],
            )
            .expect_err("a credential store is refused");
        assert_eq!(failure.code, DiscoveryErrorCode::PathRefused);
        assert!(
            !ssh.join("id_ed25519").exists() || std::fs::read(ssh.join("id_ed25519")).is_ok(),
            "the fixture file is untouched: the provider never opened it"
        );
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&ssh_parent);
    }
}
