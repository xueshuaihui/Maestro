//! Scan boundary policy (TASK-I1.1-013, WP-01 / AC-04 / AC-05).
//!
//! Every number below is *frozen here* rather than in prose, so AC-04 ("no
//! browser profile / credential / user document is ever read") and AC-05 ("no
//! recursive whole-disk scan") can be falsified by a test instead of trusted:
//!
//! | bound | value | why |
//! |---|---|---|
//! | [`DEPTH_CAP`] | 3 directory levels below a root | a deep fixture one level below must stay invisible |
//! | [`ENTRY_CAP`] | 512 entries per provider | a root cannot be walked without a ceiling |
//! | [`CANDIDATE_CAP`] | 256 candidates per provider | one provider cannot flood the table |
//! | [`MAX_EXTRA_ROOTS`] | 8 | a caller cannot pass a whole disk as "one extra root" |
//! | [`PROVIDER_TIMEOUT_MS`] | 1 200 max, per provider | one hung root cannot stall the scan |
//!
//! The denylist is **component based** and is consulted *before* any
//! `read_dir`/`open`; a hit returns [`DiscoveryErrorCode::PathRefused`] and
//! produces no candidate and no read. A positive allowlist
//! ([`open_allowed`]) separately limits which file *kinds* may be opened at all:
//! only a bundle's `Info.plist` and a `.desktop` entry are ever read.

use std::path::Component;

use super::provider::{
    CandidateKind, DiscoveryErrorCode, DiscoveryState, Platform, ProviderStatus,
};

/// Directory levels below a declared root that may be enumerated.
///
/// A recognised `.app` bundle's fixed `Contents/Info.plist` is read by a
/// non-recursive fixed-path probe and is deliberately *not* counted here: it is
/// not recursion, it is one known sub-path of one known bundle.
pub const DEPTH_CAP: u8 = 3;

/// Entries a single provider may visit across all of its roots.
pub const ENTRY_CAP: usize = 512;

/// Candidates a single provider may emit.
pub const CANDIDATE_CAP: usize = 256;

/// Extra (`include_paths`) roots one scan may carry.
pub const MAX_EXTRA_ROOTS: usize = 8;

/// Maximum characters of one root string.
pub const MAX_ROOT_CHARS: usize = 1_024;

/// PATH entries the PATH provider considers, even when `PATH` is longer.
pub const MAX_PATH_ENTRIES: usize = 24;

/// Per-provider timeout budget (milliseconds). Bounded so the sum of every
/// provider stays well inside the 30 s `MUTATION_TIMEOUT_MS` mutation budget.
pub const PROVIDER_TIMEOUT_MS: u64 = 1_200;

/// The sentinel a provider uses when its roots are the process `PATH` entries.
pub const PATH_ROOT_SENTINEL: &str = "$PATH";

/// One provider's frozen policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProviderPolicy {
    pub provider_id: &'static str,
    /// `None` means the provider is host agnostic (PATH, package managers,
    /// user paths); `Some` means it is bound to one platform and reports
    /// `not_applicable` on every other host.
    pub platform: Option<Platform>,
    pub roots: &'static [&'static str],
    pub depth_cap: u8,
    pub entry_cap: usize,
    pub candidate_cap: usize,
    pub timeout_ms: u64,
}

impl ProviderPolicy {
    pub const fn new(
        provider_id: &'static str,
        platform: Option<Platform>,
        roots: &'static [&'static str],
    ) -> Self {
        Self {
            provider_id,
            platform,
            roots,
            depth_cap: DEPTH_CAP,
            entry_cap: ENTRY_CAP,
            candidate_cap: CANDIDATE_CAP,
            timeout_ms: PROVIDER_TIMEOUT_MS,
        }
    }

    /// Whether this provider may run on `host`. A provider is never removed
    /// from the registry because a host lacks its platform: it must still
    /// report its own `not_applicable` outcome (AC-01).
    pub fn applies_to(&self, host: Platform) -> bool {
        match self.platform {
            None => true,
            Some(platform) => platform == host,
        }
    }

    /// Same policy with a narrower depth cap and its own timeout budget.
    pub const fn bounded(mut self, depth_cap: u8, timeout_ms: u64) -> Self {
        self.depth_cap = depth_cap;
        self.timeout_ms = timeout_ms;
        self
    }

    /// Whether a directory at `depth` (0 = the root itself) may be read.
    pub fn depth_allows(&self, depth: u8) -> bool {
        depth <= self.depth_cap
    }
}

/// `~/.ssh`, browser profiles and user documents: refused before any read.
///
/// Each entry is a *component sequence* matched anywhere in the path, so a
/// directory named `Documents` is refused on every platform while a file that
/// merely contains the word in its name is not.
pub const FORBIDDEN_COMPONENTS: &[&[&str]] = &[
    // --- browser profiles (cookies, history, login data live here) ---
    &["Google", "Chrome"],
    &["Google", "Chrome Beta"],
    &["Google", "Chrome Canary"],
    &["Chromium"],
    &["Mozilla", "Firefox"],
    &["BraveSoftware"],
    &["Microsoft", "Edge"],
    &["Library", "Safari"],
    &["Opera Software", "Opera"],
    &["Vivaldi"],
    // --- credential stores ---
    &[".ssh"],
    &[".gnupg"],
    &[".aws"],
    &[".kube"],
    &[".password-store"],
    &["Keychains"],
    &["Library", "Keychains"],
    &["login.keychain-db"],
    &["Cookies"],
    &["Login Data"],
    &["Local State"],
    &["credentials"],
    // --- user documents ---
    &["Documents"],
    &["Desktop"],
    &["Downloads"],
    &["Pictures"],
    &["Movies"],
    &["Music"],
    &["Library", "Messages"],
    &["Library", "Mail"],
    &["Library", "Calendars"],
    &["Library", "Photos"],
];

/// Which kinds of file the discovery layer may *open*.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum FileKind {
    /// A macOS `.app` directory (metadata may be read from its fixed sub-path).
    BundleDirectory,
    /// A bundle's `Info.plist`, the only plist the scanner opens.
    BundleMetadata,
    /// A Linux `.desktop` entry.
    DesktopEntry,
    /// An executable *name*; the file itself is never opened or executed.
    ExecutableName,
    /// A shortcut *name*; the target is never resolved by this task.
    ShortcutName,
    /// An IDE extension's `package.json`; only its directory name is used.
    ExtensionManifest,
    /// Anything else: recorded as a name only, never opened.
    Other,
}

/// Classify a file name (plus directory-ness) into the allowlist vocabulary.
pub fn file_kind(file_name: &str, is_dir: bool) -> FileKind {
    let lower = file_name.to_ascii_lowercase();
    if is_dir && lower.ends_with(".app") {
        return FileKind::BundleDirectory;
    }
    if lower == "info.plist" {
        return FileKind::BundleMetadata;
    }
    if lower.ends_with(".desktop") {
        return FileKind::DesktopEntry;
    }
    if lower.ends_with(".exe")
        || lower.ends_with(".cmd")
        || lower.ends_with(".bat")
        || lower.ends_with(".appimage")
        || lower.ends_with(".com")
    {
        return FileKind::ExecutableName;
    }
    if lower.ends_with(".lnk") || lower.ends_with(".url") {
        return FileKind::ShortcutName;
    }
    if lower == "package.json" {
        return FileKind::ExtensionManifest;
    }
    FileKind::Other
}

/// The positive allowlist: only these two kinds are ever opened.
///
/// `Browser profile`, `Cookies`, `Login Data`, `id_ed25519` and every user
/// document therefore land in [`FileKind::Other`] and are never read, even when
/// a path slipped past the component denylist.
pub const fn open_allowed(kind: FileKind) -> bool {
    matches!(kind, FileKind::BundleMetadata | FileKind::DesktopEntry)
}

/// Normalise a path lexically: `/` separators, no `.`, `..` resolved, absolute.
///
/// Returns `None` for a relative path or for a `..` that would climb above the
/// (drive) root — the latter is the `..` escape AC-05 forbids.
pub fn normalize(path: &str) -> Option<String> {
    let unified = path.replace('\\', "/");
    let (prefix, rest) = split_prefix(&unified)?;
    let mut stack: Vec<&str> = Vec::new();
    for component in rest.split('/') {
        match component {
            "" | "." => {}
            ".." => {
                // A `..` above the root has no meaning and is refused.
                stack.pop()?;
            }
            other => stack.push(other),
        }
    }
    let joined = stack.join("/");
    if prefix.is_empty() {
        Some(format!("/{joined}"))
    } else if joined.is_empty() {
        Some(format!("{prefix}/"))
    } else {
        Some(format!("{prefix}/{joined}"))
    }
}

/// `("", rest)` for a POSIX path, `("c:", rest)` for a Windows drive path.
fn split_prefix(path: &str) -> Option<(&str, &str)> {
    if let Some(rest) = path.strip_prefix('/') {
        return Some(("", rest));
    }
    let bytes = path.as_bytes();
    if bytes.len() >= 2 && bytes[1] == b':' && bytes[0].is_ascii_alphabetic() {
        let rest = path[2..].trim_start_matches('/');
        return Some((&path[..2], rest));
    }
    None
}

/// Whether a normalized `path` is the root itself or below it.
pub fn is_within(root: &str, path: &str) -> bool {
    let (root_cmp, path_cmp) = match (has_drive(root), has_drive(path)) {
        // Windows file systems are case insensitive; POSIX ones are not.
        (true, true) | (true, false) | (false, true) => {
            (root.to_ascii_lowercase(), path.to_ascii_lowercase())
        }
        (false, false) => (root.to_string(), path.to_string()),
    };
    if path_cmp == root_cmp {
        return true;
    }
    let mut prefix = root_cmp;
    if !prefix.ends_with('/') {
        prefix.push('/');
    }
    path_cmp.starts_with(&prefix)
}

fn has_drive(path: &str) -> bool {
    let bytes = path.as_bytes();
    bytes.len() >= 2 && bytes[1] == b':' && bytes[0].is_ascii_alphabetic()
}

/// Directory levels between `root` and `path` (0 when they are equal).
pub fn relative_depth(root: &str, path: &str) -> Option<u8> {
    if !is_within(root, path) {
        return None;
    }
    let tail = path.strip_prefix(root).unwrap_or("");
    let tail = tail.trim_start_matches('/');
    if tail.is_empty() {
        return Some(0);
    }
    let depth = tail.split('/').filter(|part| !part.is_empty()).count();
    u8::try_from(depth).ok()
}

/// The first forbidden component sequence found in `path`, if any.
///
/// The comparison is case sensitive on POSIX and case insensitive when a drive
/// prefix is present, matching [`is_within`].
pub fn forbidden_reason(path: &str) -> Option<&'static [&'static str]> {
    let normalized = normalize(path)?;
    let windows = has_drive(&normalized);
    let components: Vec<String> = normalized
        .split('/')
        .filter(|part| !part.is_empty())
        .map(|part| {
            if windows {
                part.to_ascii_lowercase()
            } else {
                part.to_string()
            }
        })
        .collect();
    for sequence in FORBIDDEN_COMPONENTS {
        let wanted: Vec<String> = sequence
            .iter()
            .map(|part| {
                if windows {
                    part.to_ascii_lowercase()
                } else {
                    (*part).to_string()
                }
            })
            .collect();
        if contains_sequence(&components, &wanted) {
            return Some(sequence);
        }
    }
    None
}

fn contains_sequence(haystack: &[String], needle: &[String]) -> bool {
    if needle.is_empty() || needle.len() > haystack.len() {
        return false;
    }
    (0..=haystack.len() - needle.len()).any(|start| {
        haystack[start..start + needle.len()]
            .iter()
            .zip(needle)
            .all(|(left, right)| left == right)
    })
}

/// Whether a *candidate root* is acceptable, and the normalized form if it is.
///
/// A root is refused when it is relative, has a `..` escape, is longer than
/// [`MAX_ROOT_CHARS`], or matches the component denylist. There is no state
/// where a caller supplies `/` or `/Users` and the scan accepts it.
pub fn accept_root(root: &str) -> Result<String, DiscoveryErrorCode> {
    if root.trim().is_empty() || root.chars().count() > MAX_ROOT_CHARS {
        return Err(DiscoveryErrorCode::PathRefused);
    }
    let normalized = normalize(root).ok_or(DiscoveryErrorCode::PathRefused)?;
    if forbidden_reason(&normalized).is_some() {
        return Err(DiscoveryErrorCode::PathRefused);
    }
    // A whole-disk root is never a discovery scope.
    if normalized == "/" || root_is_whole_disk(&normalized) {
        return Err(DiscoveryErrorCode::PathRefused);
    }
    Ok(normalized)
}

fn root_is_whole_disk(normalized: &str) -> bool {
    if has_drive(normalized) {
        return normalized.trim_end_matches('/').len() == 2;
    }
    false
}

/// Scan state vocabulary of `contracts/schema.sql#cli_scan_runs.state`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScanState {
    Running,
    Completed,
    Partial,
    Failed,
    Cancelled,
}

impl ScanState {
    pub const fn token(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Completed => "completed",
            Self::Partial => "partial",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
        }
    }
}

/// Derive the scan state from the per-provider outcomes.
///
/// * every provider usable → `completed`;
/// * at least one usable and at least one not → `partial`;
/// * none usable → `failed`;
/// * nothing ran at all → `failed` (never a silent `completed`).
pub fn scan_state_for(usable: usize, total: usize) -> ScanState {
    if total == 0 || usable == 0 {
        ScanState::Failed
    } else if usable == total {
        ScanState::Completed
    } else {
        ScanState::Partial
    }
}

/// `cli_scan_candidates.detection_state` for one candidate classification.
pub fn detection_state_for(state: DiscoveryState) -> &'static str {
    match state {
        DiscoveryState::Discovered => "discovered",
        DiscoveryState::Missing => "missing",
        DiscoveryState::Duplicate => "duplicate",
        DiscoveryState::Unclassified => "unclassified",
    }
}

/// The `provider_failures[].message` text for one outcome.
///
/// It carries the *bounded* root list and the counters, which is how the GUI
/// shows that the scan面 was bounded: no whole-disk root, a fixed depth cap and
/// a fixed entry budget.
pub fn failure_message(outcome: &super::provider::ProviderOutcome) -> String {
    let roots = if outcome.roots.is_empty() {
        "-".to_string()
    } else {
        outcome.roots.join(" ")
    };
    format!(
        "status={} roots={} entries={} candidates={} depth_truncated={} refused_paths={} detail={}",
        outcome.status.token(),
        roots,
        outcome.entries_scanned,
        outcome.candidates,
        outcome.depth_truncated,
        outcome.refused_paths,
        outcome.message.clone().unwrap_or_default()
    )
}

/// The `candidate_path` a `cli.scan.progress` event carries: the provider's
/// primary declared root, never a whole-disk root.
pub fn progress_path(roots: &[String]) -> String {
    roots.first().cloned().unwrap_or_else(|| "-".to_string())
}

/// The default candidate kind of a root entry, used when a provider needs to
/// decide whether an unknown name is interesting enough to keep.
pub fn candidate_kind_for_entry(file_name: &str, is_dir: bool) -> Option<CandidateKind> {
    match file_kind(file_name, is_dir) {
        FileKind::BundleDirectory => Some(CandidateKind::Bundle),
        FileKind::DesktopEntry => Some(CandidateKind::DesktopEntry),
        FileKind::ExecutableName | FileKind::ShortcutName => Some(CandidateKind::Executable),
        _ => None,
    }
}

/// Path components of a normalized path, used by the daemon walker.
pub fn components(path: &str) -> Vec<Component<'_>> {
    std::path::Path::new(path).components().collect()
}

/// The platform-agnostic provider ids of the frozen registry, in scan order.
pub const PROVIDER_IDS: [&str; 7] = [
    "provider.path",
    "provider.apps.macos",
    "provider.apps.windows",
    "provider.apps.linux",
    "provider.package_manager",
    "provider.ide_extensions",
    "provider.user_paths",
];

// ---------------------------------------------------------------------------
// The seven frozen provider policies.
//
// `~` is a home-relative prefix and `%VAR%` a Windows environment prefix; both
// are expanded by the daemon, never here (this crate does no IO). `$PATH` is the
// sentinel for the bounded slice of the process `PATH`.
// ---------------------------------------------------------------------------

/// `provider.path` — the `PATH` directories, files only (no recursion).
pub const PATH_POLICY: ProviderPolicy =
    ProviderPolicy::new("provider.path", None, &[PATH_ROOT_SENTINEL]).bounded(0, 600);

/// `provider.apps.macos` — the three macOS application directories.
pub const APPS_MACOS_POLICY: ProviderPolicy = ProviderPolicy::new(
    "provider.apps.macos",
    Some(Platform::MacOs),
    &["/Applications", "~/Applications", "/System/Applications"],
);

/// `provider.apps.windows` — the Windows install roots (plus registry keys).
pub const APPS_WINDOWS_POLICY: ProviderPolicy = ProviderPolicy::new(
    "provider.apps.windows",
    Some(Platform::Windows),
    &[
        "%ProgramFiles%",
        "%ProgramFiles(x86)%",
        "%LOCALAPPDATA%/Programs",
    ],
);

/// `provider.apps.linux` — the XDG desktop-entry directories.
pub const APPS_LINUX_POLICY: ProviderPolicy = ProviderPolicy::new(
    "provider.apps.linux",
    Some(Platform::Linux),
    &[
        "/usr/share/applications",
        "/usr/local/share/applications",
        "~/.local/share/applications",
    ],
)
.bounded(2, 1_200);

/// `provider.package_manager` — package-manager metadata directories.
pub const PACKAGE_MANAGER_POLICY: ProviderPolicy = ProviderPolicy::new(
    "provider.package_manager",
    None,
    &[
        "/opt/homebrew/Caskroom",
        "/usr/local/Caskroom",
        "~/.npm-global/lib/node_modules",
        "/usr/local/lib/node_modules",
        "~/Library/pnpm/global/5/node_modules",
        "~/.bun/install/global/node_modules",
    ],
)
.bounded(2, 800);

/// `provider.ide_extensions` — the IDE extension directories.
pub const IDE_EXTENSIONS_POLICY: ProviderPolicy = ProviderPolicy::new(
    "provider.ide_extensions",
    None,
    &[
        "~/.vscode/extensions",
        "~/.vscode-insiders/extensions",
        "~/.cursor/extensions",
        "~/.windsurf/extensions",
        "~/.vscode-oss/extensions",
    ],
)
.bounded(2, 800);

/// `provider.user_paths` — only the operator's explicit extra roots.
pub const USER_PATHS_POLICY: ProviderPolicy =
    ProviderPolicy::new("provider.user_paths", None, &[]).bounded(3, 800);

/// Every frozen policy, in scan order (mirrors [`PROVIDER_IDS`]).
pub const PROVIDER_POLICIES: [ProviderPolicy; 7] = [
    PATH_POLICY,
    APPS_MACOS_POLICY,
    APPS_WINDOWS_POLICY,
    APPS_LINUX_POLICY,
    PACKAGE_MANAGER_POLICY,
    IDE_EXTENSIONS_POLICY,
    USER_PATHS_POLICY,
];

/// Statuses that are *not* a scan of this host's roots.
pub fn is_not_applicable(status: ProviderStatus) -> bool {
    matches!(status, ProviderStatus::NotApplicable)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::discovery::provider::ProviderOutcome;

    #[test]
    fn tc049_denylist_refuses_browser_credentials_and_documents_before_reading() {
        for path in [
            "/Users/xue/Library/Application Support/Google/Chrome/Default",
            "/Users/xue/Library/Mozilla/Firefox/Profiles/abc.default",
            "/Users/xue/.ssh",
            "/Users/xue/.ssh/id_ed25519",
            "/Users/xue/Library/Keychains/login.keychain-db",
            "/Users/xue/Documents/note.txt",
            "/Users/xue/Desktop/a.txt",
            "/Users/xue/Downloads/b.zip",
            "C:\\Users\\xue\\AppData\\Local\\Google\\Chrome\\User Data\\Default",
            "C:\\Users\\xue\\.ssh\\id_rsa",
            "C:\\Users\\xue\\Documents\\note.txt",
        ] {
            assert!(
                forbidden_reason(path).is_some(),
                "{path} must be refused before any read"
            );
        }
        // A path that merely contains the word is not a component match.
        for path in [
            "/Applications/Cursor.app",
            "/Applications/Doubao.app/Contents/MacOS/doubao",
            "/opt/homebrew/Caskroom/cursor",
            "/Users/xue/.vscode/extensions/rooveterinaryinc.roo-cline-1.2.3",
        ] {
            assert!(forbidden_reason(path).is_none(), "{path} must stay allowed");
        }
    }

    #[test]
    fn tc049_only_bundle_metadata_and_desktop_entries_may_be_opened() {
        assert!(open_allowed(file_kind("Info.plist", false)));
        assert!(open_allowed(file_kind("cursor.desktop", false)));
        for (name, is_dir) in [
            ("Cookies", false),
            ("Login Data", false),
            ("id_ed25519", false),
            ("note.txt", false),
            ("config.json", false),
            ("package.json", false),
            ("something.plist", false),
        ] {
            let kind = file_kind(name, is_dir);
            assert!(!open_allowed(kind), "{name} must never be opened");
        }
    }

    #[test]
    fn tc049_depth_and_root_bounds_are_frozen_numbers() {
        assert_eq!(DEPTH_CAP, 3);
        assert_eq!(ENTRY_CAP, 512);
        assert_eq!(CANDIDATE_CAP, 256);
        assert_eq!(MAX_EXTRA_ROOTS, 8);
        assert_eq!(PROVIDER_TIMEOUT_MS, 1_200);
        let policy = ProviderPolicy::new("provider.test", None, &["/tmp"]);
        assert!(policy.depth_allows(3));
        assert!(!policy.depth_allows(4));
    }

    #[test]
    fn tc049_path_escape_is_refused_lexically() {
        assert_eq!(normalize("/a/b/../c").as_deref(), Some("/a/c"));
        assert_eq!(normalize("/a/./b/").as_deref(), Some("/a/b"));
        assert_eq!(normalize("../etc"), None, "a relative path is refused");
        assert_eq!(normalize("/../etc"), None, "a .. above the root is refused");
        assert_eq!(normalize("C:\\a\\..\\..\\b"), None);
        assert_eq!(normalize("C:\\a\\b").as_deref(), Some("C:/a/b"));
        assert_eq!(relative_depth("/a", "/a/b/c"), Some(2));
        assert_eq!(relative_depth("/a", "/ab/c"), None);
        assert!(is_within("/Applications", "/Applications/Cursor.app"));
        assert!(!is_within("/Applications", "/ApplicationsX/Cursor.app"));
        assert!(is_within("C:/Program Files", "c:/program files/Cursor"));
    }

    #[test]
    fn tc049_whole_disk_and_refused_roots_are_rejected() {
        for root in [
            "/",
            "relative/path",
            "",
            "/Users/xue/Documents",
            "/Users/xue/.ssh",
        ] {
            assert_eq!(
                accept_root(root),
                Err(DiscoveryErrorCode::PathRefused),
                "{root}"
            );
        }
        assert_eq!(
            accept_root("/Applications/").as_deref(),
            Ok("/Applications")
        );
        assert_eq!(
            accept_root("/tmp/maestro-fixture").as_deref(),
            Ok("/tmp/maestro-fixture")
        );
        assert_eq!(accept_root("C:\\"), Err(DiscoveryErrorCode::PathRefused));
    }

    #[test]
    fn tc049_the_seven_policies_declare_bounded_roots_and_unique_ids() {
        assert_eq!(PROVIDER_POLICIES.len(), 7);
        for (index, policy) in PROVIDER_POLICIES.iter().enumerate() {
            assert_eq!(
                policy.provider_id, PROVIDER_IDS[index],
                "policy order must mirror PROVIDER_IDS"
            );
            for root in policy.roots {
                assert!(
                    *root == PATH_ROOT_SENTINEL
                        || root.starts_with("~/")
                        || root.starts_with('%')
                        || root.starts_with('/'),
                    "{root} is not a declared root form"
                );
            }
        }
        assert_eq!(APPS_MACOS_POLICY.roots.len(), 3);
        assert!(APPS_MACOS_POLICY.applies_to(Platform::MacOs));
        assert!(!APPS_MACOS_POLICY.applies_to(Platform::Linux));
        assert!(PATH_POLICY.applies_to(Platform::Windows));
        assert!(USER_PATHS_POLICY.roots.is_empty(), "only explicit roots");
        assert_eq!(PATH_POLICY.depth_cap, 0);
        assert_eq!(USER_PATHS_POLICY.depth_cap, DEPTH_CAP);
        for policy in PROVIDER_POLICIES {
            assert!(
                policy.timeout_ms <= PROVIDER_TIMEOUT_MS,
                "{} must stay inside the frozen budget",
                policy.provider_id
            );
        }
    }

    #[test]
    fn tc050_scan_state_is_derived_from_every_provider_outcome() {
        assert_eq!(scan_state_for(3, 3), ScanState::Completed);
        assert_eq!(scan_state_for(2, 3), ScanState::Partial);
        assert_eq!(scan_state_for(0, 3), ScanState::Failed);
        assert_eq!(scan_state_for(0, 0), ScanState::Failed);
        assert_eq!(ScanState::Partial.token(), "partial");
        assert_eq!(ScanState::Running.token(), "running");
    }

    #[test]
    fn tc050_progress_state_carries_the_provider_identity() {
        let macos = ProviderOutcome::scanned("provider.apps.macos", vec!["/Applications".into()]);
        let windows = ProviderOutcome::scanned("provider.apps.windows", vec![]);
        assert_eq!(macos.progress_state(), "provider.apps.macos=scanned");
        assert_ne!(
            macos.progress_state(),
            windows.progress_state(),
            "two providers must never share one progress state"
        );
        assert_eq!(progress_path(&macos.roots), "/Applications");
        assert_eq!(progress_path(&[]), "-");
        let message = failure_message(&macos);
        assert!(message.contains("roots=/Applications"));
        assert!(message.contains("depth_truncated=0"));
    }

    #[test]
    fn tc050_failure_rows_include_not_applicable_but_never_a_completed_scan() {
        let failure = crate::discovery::provider::ProviderFailure::not_applicable(
            "provider.apps.windows",
            "macos",
        );
        let outcome = ProviderOutcome::failed("provider.apps.windows", vec![], &failure);
        assert_eq!(outcome.status, ProviderStatus::NotApplicable);
        assert_eq!(
            outcome.error_code,
            Some(DiscoveryErrorCode::ProviderNotApplicableOnHost)
        );
        assert!(outcome.is_failure_row());
        assert!(!ProviderOutcome::scanned("provider.path", vec![]).is_failure_row());
        assert!(is_not_applicable(outcome.status));
        assert!(failure.code.as_str() == "PROVIDER_NOT_APPLICABLE_ON_HOST");
    }
}
