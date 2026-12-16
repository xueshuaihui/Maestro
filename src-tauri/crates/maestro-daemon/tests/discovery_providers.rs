//! Real file-system tests for the discovery providers (TASK-I1.1-013, WP-02).
//!
//! Every test builds its own temporary tree outside the repository, so the
//! suite is repeatable, offline and independent of what is installed on the
//! host. The assertions are the ACs:
//!
//! * AC-01 — the three platform providers each report their own outcome;
//! * AC-03 — an unknown client survives as a candidate;
//! * AC-04 — a browser profile / credential / document shape is refused before
//!   any read, and a symlink cannot walk out of the root;
//! * AC-05 — recursion stops at the frozen depth cap.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use maestro_application::discovery::{
    accept_root, classify_all, DiscoveryErrorCode, DiscoveryProvider, DiscoveryScope,
    ProviderStatus,
};
use maestro_daemon::discovery::providers::user_paths::UserPathsProvider;
use maestro_daemon::discovery::{registry_ids, scan};

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn tree(tag: &str) -> PathBuf {
    let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!(
        "maestro-013-it-{tag}-{}-{unique}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("fixture root");
    root
}

fn bundle(root: &Path, name: &str, plist: &str) -> PathBuf {
    let path = root.join(name);
    let contents = path.join("Contents");
    std::fs::create_dir_all(&contents).expect("bundle contents");
    std::fs::write(contents.join("Info.plist"), plist).expect("info.plist");
    path
}

fn exec(path: &Path) {
    std::fs::write(path, b"#!/bin/sh\nexit 0\n").expect("executable fixture");
}

#[test]
fn tc049_three_platform_providers_each_report_their_own_outcome() {
    let report = scan(&DiscoveryScope::default());
    assert_eq!(registry_ids().len(), 7);
    for provider in [
        "provider.apps.macos",
        "provider.apps.windows",
        "provider.apps.linux",
    ] {
        let outcome = report
            .outcomes
            .iter()
            .find(|outcome| outcome.provider_id == provider)
            .unwrap_or_else(|| panic!("{provider} missing from the report"));
        assert!(
            matches!(
                outcome.status,
                ProviderStatus::Scanned | ProviderStatus::NotApplicable
            ),
            "{provider} must be scanned or explicitly not applicable, was {:?}",
            outcome.status
        );
    }
    // The three rows are three distinct progress states (no event-id collision).
    let states: Vec<String> = report
        .outcomes
        .iter()
        .filter(|outcome| outcome.provider_id.starts_with("provider.apps."))
        .map(|outcome| outcome.progress_state())
        .collect();
    assert_eq!(states.len(), 3);
    let unique: std::collections::HashSet<&String> = states.iter().collect();
    assert_eq!(unique.len(), 3);
}

#[test]
fn tc050_the_doubao_desktop_cli_and_dbx_fixture_classifies_into_three_rows() {
    let root = tree("doubao");
    bundle(
        &root.join("Doubao.app"),
        "",
        "<plist><dict><key>CFBundleIdentifier</key><string>com.doubao.Doubao</string>\
         <key>CFBundleShortVersionString</key><string>3.0.1</string></dict></plist>",
    );
    let bin = root.join("bin");
    std::fs::create_dir_all(&bin).expect("bin");
    exec(&bin.join("doubao"));
    exec(&bin.join("dbx"));

    let scope = DiscoveryScope::with_extra_roots(vec![root.to_string_lossy().into_owned()]);
    let report = UserPathsProvider
        .discover(&scope, &[])
        .expect("fixture root is accepted");
    let batch = classify_all(&report.candidates);
    let kinds: Vec<&str> = batch
        .installations()
        .iter()
        .map(|entry| entry.client_kind.as_str())
        .collect();
    assert!(kinds.contains(&"doubao_desktop"), "{kinds:?}");
    assert!(kinds.contains(&"doubao_cli"), "{kinds:?}");
    assert!(kinds.contains(&"dbx"), "{kinds:?}");
    assert_eq!(
        batch
            .installations()
            .iter()
            .filter(|entry| entry.resource_kind.token() == "desktop_app")
            .count(),
        1,
        "only the desktop bundle is a desktop app"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn tc050_an_unknown_client_is_kept_as_unclassified_evidence_not_dropped() {
    let root = tree("unknown");
    let bin = root.join("bin");
    std::fs::create_dir_all(&bin).expect("bin");
    exec(&bin.join("some-unknown-agent"));
    std::fs::create_dir_all(root.join("SomeUnknownClient.app")).expect("unknown bundle");

    let scope = DiscoveryScope::with_extra_roots(vec![root.to_string_lossy().into_owned()]);
    let report = UserPathsProvider.discover(&scope, &[]).expect("scan");
    let batch = classify_all(&report.candidates);
    let unclassified: Vec<&str> = batch
        .installations()
        .iter()
        .filter(|entry| entry.discovery_state.token() == "unclassified")
        .map(|entry| entry.display_name.as_str())
        .collect();
    assert!(
        unclassified.contains(&"some-unknown-agent"),
        "{unclassified:?}"
    );
    assert!(
        unclassified.contains(&"SomeUnknownClient.app"),
        "{unclassified:?}"
    );
    assert_eq!(batch.unclassified, unclassified.len());
    assert_eq!(
        batch
            .installations()
            .iter()
            .map(|entry| entry.fingerprint.as_str())
            .collect::<std::collections::HashSet<_>>()
            .len(),
        batch.installations().len(),
        "each unclassified row has its own fingerprint"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn tc050_codebuddy_on_an_extra_root_is_discovered_as_a_visible_candidate() {
    // M0 D3 (PLAN-001 §1 capability #2) names codebuddy as the host CLI. The
    // name is admitted by the agent heuristic even though no catalogue
    // signature claims it, so it must survive classification as an
    // `unclassified` developer-tool row with its discovery source intact.
    let root = tree("codebuddy");
    let bin = root.join("bin");
    std::fs::create_dir_all(&bin).expect("bin");
    exec(&bin.join("codebuddy"));

    let report = UserPathsProvider
        .discover(
            &DiscoveryScope::with_extra_roots(vec![bin.to_string_lossy().into_owned()]),
            &[],
        )
        .expect("extra root scan");
    let names: Vec<&str> = report
        .candidates
        .iter()
        .map(|c| c.file_name.as_str())
        .collect();
    assert!(names.contains(&"codebuddy"), "{names:?}");

    let batch = classify_all(&report.candidates);
    let installations = batch.installations();
    let entry = installations
        .iter()
        .find(|e| e.display_name == "codebuddy")
        .expect("codebuddy installation row");
    assert_eq!(entry.discovery_state.token(), "unclassified");
    assert_eq!(entry.resource_kind.token(), "developer_tool");
    assert!(!entry.evidence.is_empty(), "discovery source must survive");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn tc049_browser_credential_and_document_shapes_are_refused_before_any_read() {
    let root = tree("denied");
    let chrome = root.join("Google").join("Chrome").join("Default");
    std::fs::create_dir_all(&chrome).expect("chrome tree");
    std::fs::write(chrome.join("Cookies"), b"not a real cookie").expect("cookie shape");
    let documents = root.join("Documents");
    std::fs::create_dir_all(&documents).expect("documents");
    std::fs::write(documents.join("note.txt"), b"fixture").expect("note");

    for refused in [&chrome, &documents] {
        let failure = UserPathsProvider
            .discover(
                &DiscoveryScope::with_extra_roots(vec![refused.to_string_lossy().into_owned()]),
                &[],
            )
            .expect_err("the root must be refused");
        assert_eq!(failure.code, DiscoveryErrorCode::PathRefused);
        assert!(accept_root(&refused.to_string_lossy()).is_err());
    }
    // The refused roots still exist untouched: refusal means "never opened".
    assert!(chrome.join("Cookies").exists());
    assert!(documents.join("note.txt").exists());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn tc050_recursion_is_depth_limited_and_a_symlink_cannot_escape_the_root() {
    let root = tree("depth");
    let shallow = root.join("Cursor.app").join("Contents");
    std::fs::create_dir_all(&shallow).expect("shallow bundle");
    std::fs::write(
        shallow.join("Info.plist"),
        "<plist><dict><key>CFBundleIdentifier</key><string>com.example.cursor</string>\
         </dict></plist>",
    )
    .expect("plist");
    let deep = root
        .join("level1")
        .join("level2")
        .join("level3")
        .join("level4");
    std::fs::create_dir_all(&deep).expect("deep chain");
    exec(&deep.join("deep-unknown-agent"));

    let outside = tree("outside");
    exec(&outside.join("outside-unknown-agent"));
    #[cfg(unix)]
    std::os::unix::fs::symlink(&outside, root.join("escape")).expect("symlink");

    let scope = DiscoveryScope::with_extra_roots(vec![root.to_string_lossy().into_owned()]);
    let report = UserPathsProvider.discover(&scope, &[]).expect("scan");
    let paths: Vec<String> = report
        .candidates
        .iter()
        .map(|candidate| candidate.path.clone())
        .collect();

    assert!(
        paths.iter().any(|path| path.contains("Cursor.app")),
        "the shallow control client is found: {paths:?}"
    );
    assert!(
        !paths.iter().any(|path| path.contains("deep-unknown-agent")),
        "a candidate below the depth cap is invisible: {paths:?}"
    );
    assert!(
        !paths
            .iter()
            .any(|path| path.contains("outside-unknown-agent")),
        "a symlink cannot walk outside the root: {paths:?}"
    );
    assert!(
        report.depth_truncated >= 1,
        "the depth cap actually stopped a branch"
    );
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&outside);
}

#[test]
fn tc049_a_cli_on_path_is_discovered_with_its_evidence() {
    let root = tree("path");
    exec(&root.join("opencode"));
    let report = scan(&DiscoveryScope::default());
    assert_eq!(report.outcomes.len(), 7);
    // The extra root below is what a real scan proves; the PATH provider is
    // covered by its own unit test because the test host's PATH is not fixed.
    let scope = DiscoveryScope::with_extra_roots(vec![root.to_string_lossy().into_owned()]);
    let user = UserPathsProvider.discover(&scope, &[]).expect("scan");
    assert!(user
        .candidates
        .iter()
        .any(|candidate| candidate.file_name == "opencode"));
    assert!(!user.candidates.is_empty());
    let _ = std::fs::remove_dir_all(&root);
}
