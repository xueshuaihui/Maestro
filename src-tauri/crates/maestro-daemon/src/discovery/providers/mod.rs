//! Real, bounded file-system providers (TASK-I1.1-013, WP-02).
//!
//! One shared walker does every directory read, so the bounds AC-04 / AC-05 ask
//! for exist in exactly one place:
//!
//! * the walk starts only at an **expanded declared root**;
//! * it descends at most `policy.depth_cap` directory levels;
//! * it visits at most `policy.entry_cap` entries per provider;
//! * it refuses a path **before** `read_dir`/`open` when the component denylist
//!   matches (browser profile, credential store, user document) or when the
//!   canonical path left the root (symlink / `..` escape);
//! * it never follows a symlink;
//! * it opens *only* `Info.plist` inside a bundle and a `.desktop` entry, each
//!   with a byte cap — the positive allowlist from `policy::open_allowed`.
//!
//! Nothing here spawns a process except the Windows registry probe, which uses
//! an argument array and never a shell.

pub mod apps_linux;
pub mod apps_macos;
pub mod apps_windows;
pub mod ide_extensions;
pub mod package_manager;
pub mod path;
pub mod user_paths;

use std::fs;
use std::path::{Path, PathBuf};

use maestro_application::discovery::policy::{self, FileKind, ProviderPolicy, MAX_PATH_ENTRIES};

/// Largest metadata file the walker will read (a real `Info.plist` is < 20 KiB).
pub const MAX_METADATA_BYTES: u64 = 64 * 1024;

/// Largest `.desktop` entry the walker will read.
pub const MAX_DESKTOP_BYTES: u64 = 8 * 1024;

/// Counters one walk accumulates.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WalkStats {
    pub entries: u64,
    pub depth_truncated: u64,
    pub refused: u64,
    pub io_errors: u64,
    pub entry_cap_hit: bool,
}

/// Which way a declared root template is expanded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RootKind {
    Literal,
    HomeRelative,
    EnvRelative,
    PathList,
}

/// What one entry of a walk looks like, after every bound was applied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WalkEntry {
    pub path: PathBuf,
    pub name: String,
    pub is_dir: bool,
    pub depth: u8,
    pub kind: FileKind,
}

/// Expand the declared roots of one policy.
///
/// `PATH` is capped to [`MAX_PATH_ENTRIES`], `~` uses the process home
/// directory and `%VAR%` a Windows environment variable. A template that cannot
/// be expanded is dropped; a root that does not exist is still returned, so the
/// progress event can show the declared surface even when it is empty.
pub fn expand_roots(policy: &ProviderPolicy) -> Vec<String> {
    let mut roots: Vec<String> = Vec::new();
    for template in policy.roots {
        let kind = root_kind(template);
        let expanded: Vec<String> = match kind {
            RootKind::PathList => std::env::var_os("PATH")
                .map(|value| {
                    std::env::split_paths(&value)
                        .take(MAX_PATH_ENTRIES)
                        .map(|path| path.to_string_lossy().into_owned())
                        .collect()
                })
                .unwrap_or_default(),
            RootKind::HomeRelative => match home_dir() {
                Some(home) => vec![format!("{home}{}", &template[1..])],
                None => Vec::new(),
            },
            RootKind::EnvRelative => match expand_env_template(template) {
                Some(value) => vec![value],
                None => Vec::new(),
            },
            RootKind::Literal => vec![(*template).to_string()],
        };
        for root in expanded {
            let Some(normalized) = policy::normalize(&root) else {
                continue;
            };
            if normalized == "/" {
                continue;
            }
            if !roots.contains(&normalized) {
                roots.push(normalized);
            }
        }
    }
    roots
}

/// `~`-relative, `%VAR%`-relative, `$PATH` or literal.
pub fn root_kind(template: &str) -> RootKind {
    if template == policy::PATH_ROOT_SENTINEL {
        RootKind::PathList
    } else if template.starts_with("~/") {
        RootKind::HomeRelative
    } else if template.starts_with('%') {
        RootKind::EnvRelative
    } else {
        RootKind::Literal
    }
}

fn home_dir() -> Option<String> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(|home| home.to_string_lossy().into_owned())
        .filter(|home| !home.trim().is_empty())
}

/// `%ProgramFiles%/Foo` → the value of `ProgramFiles` plus `/Foo`.
fn expand_env_template(template: &str) -> Option<String> {
    let rest = template.strip_prefix('%')?;
    let end = rest.find('%')?;
    let variable = &rest[..end];
    let tail = &rest[end + 1..];
    let value = std::env::var_os(variable)?;
    if value.is_empty() {
        return None;
    }
    Some(format!("{}{tail}", value.to_string_lossy()))
}

/// Walk one root, calling `visit` for every entry that survived every bound.
///
/// The walk never fails: an unreadable root or entry only increments
/// [`WalkStats::io_errors`], so one unreadable directory inside a root cannot
/// hide the rest of it. Only a provider with *no* readable root reports
/// `PROVIDER_IO_ERROR`.
pub fn walk_root(
    root: &str,
    policy: &ProviderPolicy,
    stats: &mut WalkStats,
    visit: &mut impl FnMut(&WalkEntry),
) {
    if stats.entry_cap_hit {
        return;
    }
    // The containment anchor is the *canonical* root, so a symlinked or `..`
    // alias of the root cannot pass as being inside it.
    let Some(canonical_root) = canonical_root(root) else {
        return;
    };
    let root_string = canonical_root.to_string_lossy().into_owned();
    let mut stack: Vec<(PathBuf, u8)> = vec![(canonical_root, 0)];

    while let Some((directory, depth)) = stack.pop() {
        if stats.entry_cap_hit {
            return;
        }
        let entries = match fs::read_dir(&directory) {
            Ok(entries) => entries,
            Err(_) => {
                stats.io_errors = stats.io_errors.saturating_add(1);
                continue;
            }
        };
        // Deterministic order: a file-system's own order must not decide what
        // fits inside the entry cap.
        let mut entries: Vec<_> = entries.filter_map(Result::ok).collect();
        entries.sort_by_key(|entry| entry.file_name());

        for entry in entries {
            if stats.entries >= policy.entry_cap as u64 {
                stats.entry_cap_hit = true;
                return;
            }
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            let Ok(metadata) = fs::symlink_metadata(&path) else {
                stats.io_errors = stats.io_errors.saturating_add(1);
                continue;
            };
            if metadata.file_type().is_symlink() {
                // Never follow a link: this is the symlink-escape bound.
                stats.refused = stats.refused.saturating_add(1);
                continue;
            }
            let Some(normalized) = policy::normalize(&path.to_string_lossy()) else {
                stats.refused = stats.refused.saturating_add(1);
                continue;
            };
            if policy::forbidden_reason(&normalized).is_some() {
                // Refused *before* any read of the entry.
                stats.refused = stats.refused.saturating_add(1);
                continue;
            }
            if !policy::is_within(&root_string, &normalized) {
                // Canonical escape: a mount point or link that resolves outside.
                stats.refused = stats.refused.saturating_add(1);
                continue;
            }
            stats.entries = stats.entries.saturating_add(1);
            let is_dir = metadata.is_dir();
            let child_depth = depth.saturating_add(1);
            let kind = policy::file_kind(&name, is_dir);
            // A bundle is metadata, not a tree: its `Contents/Info.plist` is
            // read by a fixed sub-path probe, never by recursion.
            if is_dir && kind != FileKind::BundleDirectory && child_depth < policy.depth_cap {
                stack.push((path.clone(), child_depth));
            } else if is_dir && kind != FileKind::BundleDirectory {
                stats.depth_truncated = stats.depth_truncated.saturating_add(1);
            }
            visit(&WalkEntry {
                path,
                name,
                is_dir,
                depth: child_depth,
                kind,
            });
        }
    }
}

fn canonical_root(root: &str) -> Option<PathBuf> {
    fs::canonicalize(root).ok()
}

/// Read a file only when it is one of the two allowlisted kinds and inside the
/// byte cap. Returns `None` instead of opening when either check fails.
pub fn read_metadata(path: &Path, kind: FileKind, cap: u64) -> Option<String> {
    if !policy::open_allowed(kind) {
        return None;
    }
    let metadata = fs::metadata(path).ok()?;
    if !metadata.is_file() || metadata.len() > cap {
        return None;
    }
    let bytes = fs::read(path).ok()?;
    if bytes.len() as u64 > cap {
        return None;
    }
    String::from_utf8(bytes).ok()
}

/// `<value>` following `<key>name</key>` in an XML `Info.plist`.
///
/// A binary plist has no such marker, which is not an error: the bundle is then
/// kept with its path and name only (an unclassified record, never dropped).
pub fn plist_string(xml: &str, key: &str) -> Option<String> {
    let marker = format!("<key>{key}</key>");
    let start = xml.find(&marker)? + marker.len();
    let rest = &xml[start..];
    let string_start = rest.find("<string>")? + "<string>".len();
    let rest = &rest[string_start..];
    let value_end = rest.find("</string>")?;
    let value = rest[..value_end].trim();
    if value.is_empty() {
        None
    } else {
        Some(value.to_string())
    }
}

/// Read `CFBundleIdentifier` / `CFBundleShortVersionString` of one bundle.
pub fn bundle_identity(bundle: &Path) -> (Option<String>, Option<String>) {
    let plist = bundle.join("Contents").join("Info.plist");
    let Some(xml) = read_metadata(&plist, FileKind::BundleMetadata, MAX_METADATA_BYTES) else {
        return (None, None);
    };
    (
        plist_string(&xml, "CFBundleIdentifier"),
        plist_string(&xml, "CFBundleShortVersionString"),
    )
}

/// A `.desktop` entry's `Name`, `Exec` and `NoDisplay` fields.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DesktopEntry {
    pub name: Option<String>,
    pub exec: Option<String>,
    pub hidden: bool,
}

pub fn parse_desktop_entry(text: &str) -> DesktopEntry {
    let mut entry = DesktopEntry::default();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with('[') {
            continue;
        }
        if let Some(value) = line.strip_prefix("Name=") {
            if entry.name.is_none() {
                entry.name = Some(value.trim().to_string());
            }
        } else if let Some(value) = line.strip_prefix("Exec=") {
            if entry.exec.is_none() {
                entry.exec = Some(value.trim().to_string());
            }
        } else if let Some(value) = line.strip_prefix("NoDisplay=") {
            entry.hidden = value.trim().eq_ignore_ascii_case("true");
        }
    }
    entry
}

/// Names that are *admitted as candidates* by the enumerating providers.
///
/// This is an admission heuristic, never a classification: a name that is not
/// admitted simply never becomes a candidate, while an admitted name that no
/// signature recognises is kept as `unclassified` (AC-03). The `user_paths`
/// provider admits every entry, which is what the real-client fixture uses.
pub fn looks_like_agent_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    const MARKERS: [&str; 13] = [
        "agent",
        "doubao",
        "dbx",
        "claude",
        "codex",
        "cursor",
        "gemini",
        "qwen",
        "opencode",
        "cline",
        "roo",
        "workbuddy",
        // M0 D3 (PLAN-001 §1 capability #2 names codebuddy as the host CLI):
        // admit codebuddy-family executables as candidates. This is the
        // admission heuristic, not a catalogue signature — an admitted name
        // with no signature is kept as `unclassified` (AC-03), so no frozen
        // 13-signature catalogue assertion changes.
        "codebuddy",
    ];
    MARKERS.iter().any(|marker| lower.contains(marker))
}

/// Whether a file name is a catalog executable at all (used by the PATH provider).
pub fn is_catalog_executable(name: &str) -> bool {
    let stem = maestro_application::discovery::catalog::stem(name);
    maestro_application::discovery::catalog::SIGNATURES
        .iter()
        .any(|signature| signature.executables.iter().any(|known| *known == stem))
}

/// Whether a *directory* is admitted: a catalog name or an agent-like name.
///
/// Every directory is still walked, so a recognised client nested in an
/// unrelated directory is found; only the directory *row* is withheld.
pub fn admits_directory(name: &str) -> bool {
    is_catalog_executable(name) || looks_like_agent_name(name)
}

/// Whether an entry is worth admitting as a candidate in an enumerating provider.
///
/// Bundle directories, desktop entries and extension directories are always
/// admitted (their names are the identity); a plain executable is admitted when
/// it is a catalog name or looks like an agent client.
pub fn admits(name: &str, is_dir: bool) -> bool {
    if is_dir {
        return true;
    }
    match policy::file_kind(name, false) {
        FileKind::DesktopEntry => true,
        FileKind::ExecutableName | FileKind::ShortcutName | FileKind::Other => {
            is_catalog_executable(name) || looks_like_agent_name(name)
        }
        FileKind::BundleMetadata | FileKind::ExtensionManifest => false,
        FileKind::BundleDirectory => false,
        // `FileKind` is `#[non_exhaustive]`: a future kind is not admitted until
        // this rule is revisited on purpose.
        _ => false,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use maestro_application::discovery::policy::{self, MAX_PATH_ENTRIES};
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    /// A unique, empty directory outside the repository. The caller owns it and
    /// removes it at the end of the test.
    pub fn fixture_root(tag: &str) -> PathBuf {
        let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("maestro-013-{tag}-{}-{unique}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        path
    }

    #[test]
    fn tc049_root_expansion_covers_every_declared_form() {
        assert_eq!(root_kind("$PATH"), RootKind::PathList);
        assert_eq!(root_kind("~/Applications"), RootKind::HomeRelative);
        assert_eq!(root_kind("%ProgramFiles%"), RootKind::EnvRelative);
        assert_eq!(root_kind("/Applications"), RootKind::Literal);

        let roots = expand_roots(&policy::PATH_POLICY);
        assert!(roots.len() <= MAX_PATH_ENTRIES, "PATH expansion is capped");
        assert!(roots
            .iter()
            .all(|root| root.starts_with('/') || root.contains(':')));

        // A path-list or home root never yields the whole disk.
        assert!(!roots.iter().any(|root| root == "/"));
    }

    #[test]
    fn tc049_plist_and_desktop_parsers_are_pure() {
        let xml = "<plist><dict><key>CFBundleIdentifier</key><string>com.doubao.Doubao</string>\
                   <key>CFBundleShortVersionString</key><string>1.2.3</string></dict></plist>";
        assert_eq!(
            plist_string(xml, "CFBundleIdentifier").as_deref(),
            Some("com.doubao.Doubao")
        );
        assert_eq!(
            plist_string(xml, "CFBundleShortVersionString").as_deref(),
            Some("1.2.3")
        );
        assert_eq!(plist_string(xml, "CFBundleMissing"), None);
        assert_eq!(plist_string("bplist00binary", "CFBundleIdentifier"), None);

        let entry = parse_desktop_entry(
            "[Desktop Entry]\nName=Cursor\nExec=/usr/bin/cursor %F\nNoDisplay=true\n",
        );
        assert_eq!(entry.name.as_deref(), Some("Cursor"));
        assert_eq!(entry.exec.as_deref(), Some("/usr/bin/cursor %F"));
        assert!(entry.hidden);
    }

    #[test]
    fn tc050_admission_admits_unknown_agent_names_but_not_every_binary() {
        assert!(admits("some-unknown-agent", false));
        assert!(admits("dbx", false));
        // M0 D3: codebuddy is admitted as a candidate (unclassified, no
        // catalogue signature) so the host CLI reaches the resource list.
        assert!(admits("codebuddy", false));
        assert!(!admits("awk", false));
        assert!(admits("SomeUnknownClient.app", true));
        assert!(admits("publisher.extension-1.0.0", true));
        assert!(!admits("Info.plist", false));
        assert!(!admits("package.json", false));
    }
}
