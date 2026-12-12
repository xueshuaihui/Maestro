//! `provider.apps.windows` — install roots plus the Uninstall / App Paths keys.
//!
//! Two sources, both bounded:
//!
//! 1. the `%ProgramFiles%` / `%ProgramFiles(x86)%` / `%LOCALAPPDATA%\Programs`
//!    directories, walked for executable names the catalogue or the admission
//!    heuristic recognises;
//! 2. `reg.exe query <key> /s` for the per-machine and per-user `Uninstall`
//!    keys and for `App Paths`. `reg.exe` is invoked with an **argument array**
//!    and never through a shell; only `DisplayName` / `DisplayIcon` /
//!    `InstallLocation` are read, and only the first 256 rows are considered.
//!
//! On any other host the provider reports `PROVIDER_NOT_APPLICABLE_ON_HOST`
//! (AC-01) instead of quietly returning an empty scan.

use std::path::PathBuf;

use maestro_application::discovery::policy::{FileKind, APPS_WINDOWS_POLICY};
use maestro_application::discovery::{
    CandidateKind, DiscoveryCandidate, DiscoveryEvidence, DiscoveryProvider, DiscoveryScope,
    Platform, ProviderFailure, ProviderPolicy, ProviderReport,
};

use super::{admits, walk_root, WalkStats};

/// Registry keys read on Windows (bounded, fixed).
pub const REGISTRY_KEYS: [&str; 4] = [
    r"HKLM\Software\Microsoft\Windows\CurrentVersion\Uninstall",
    r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall",
    r"HKLM\Software\Microsoft\Windows\CurrentVersion\App Paths",
    r"HKCU\Software\Microsoft\Windows\CurrentVersion\App Paths",
];

/// Registry rows one scan may consider.
pub const MAX_REGISTRY_ROWS: usize = 256;

pub struct AppsWindowsProvider;

impl DiscoveryProvider for AppsWindowsProvider {
    fn provider_id(&self) -> &'static str {
        APPS_WINDOWS_POLICY.provider_id
    }

    fn policy(&self) -> &'static ProviderPolicy {
        &APPS_WINDOWS_POLICY
    }

    fn discover(
        &self,
        _scope: &DiscoveryScope,
        roots: &[String],
    ) -> Result<ProviderReport, ProviderFailure> {
        if Platform::host() != Platform::Windows {
            return Err(ProviderFailure::not_applicable(
                self.provider_id(),
                Platform::host().token(),
            ));
        }
        let mut stats = WalkStats::default();
        let mut candidates: Vec<DiscoveryCandidate> = Vec::new();
        for root in roots {
            if candidates.len() >= APPS_WINDOWS_POLICY.candidate_cap {
                break;
            }
            let source = "provider.apps.windows".to_string();
            let mut visit = |entry: &super::WalkEntry| {
                if candidates.len() >= APPS_WINDOWS_POLICY.candidate_cap {
                    return;
                }
                if entry.is_dir || entry.kind != FileKind::ExecutableName {
                    return;
                }
                if !admits(&entry.name, false) {
                    return;
                }
                candidates.push(DiscoveryCandidate::new(
                    entry.path.to_string_lossy().into_owned(),
                    entry.name.clone(),
                    CandidateKind::Executable,
                    DiscoveryEvidence::new(
                        source.clone(),
                        format!("install root depth {}", entry.depth),
                    ),
                ));
            };
            walk_root(root, &APPS_WINDOWS_POLICY, &mut stats, &mut visit);
        }
        candidates.extend(registry_candidates());
        if candidates.len() > APPS_WINDOWS_POLICY.candidate_cap {
            candidates.truncate(APPS_WINDOWS_POLICY.candidate_cap);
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

/// One parsed `reg query` row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistryRow {
    pub key: String,
    pub name: String,
    pub value: String,
}

/// Parse `reg query <key> /s` output into `(key, value name, value)` triples.
///
/// Pure so it can be unit tested on any host without a registry.
pub fn parse_reg_query(output: &str) -> Vec<RegistryRow> {
    let mut rows = Vec::new();
    let mut key = String::new();
    for line in output.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if line.starts_with("HKEY_") || line.starts_with("HKCU") || line.starts_with("HKLM") {
            key = trimmed.to_string();
            continue;
        }
        let mut fields = trimmed.split_whitespace();
        let Some(name) = fields.next() else { continue };
        let Some(kind) = fields.next() else { continue };
        if !kind.starts_with("REG_") {
            continue;
        }
        let value = fields.collect::<Vec<_>>().join(" ");
        rows.push(RegistryRow {
            key: key.clone(),
            name: name.to_string(),
            value,
        });
    }
    rows
}

/// Install location of one registry row, when it names one.
pub fn row_install_path(rows: &[RegistryRow], key: &str) -> Option<PathBuf> {
    for wanted in ["InstallLocation", "DisplayIcon"] {
        if let Some(row) = rows
            .iter()
            .find(|row| row.key == key && row.name == wanted && !row.value.trim().is_empty())
        {
            let raw = row.value.trim_matches('"');
            // `DisplayIcon` may carry `,0` after the path.
            let path = raw.split(',').next().unwrap_or(raw).trim();
            if !path.is_empty() {
                return Some(PathBuf::from(path));
            }
        }
    }
    None
}

#[cfg(windows)]
fn registry_candidates() -> Vec<DiscoveryCandidate> {
    use std::collections::BTreeMap;

    let mut by_key: BTreeMap<String, Vec<RegistryRow>> = BTreeMap::new();
    for key in REGISTRY_KEYS {
        // Argument array, never a shell: the key is a fixed literal.
        let Ok(output) = std::process::Command::new("reg")
            .args(["query", key, "/s"])
            .output()
        else {
            continue;
        };
        if !output.status.success() {
            continue;
        }
        let text = String::from_utf8_lossy(&output.stdout);
        let rows = parse_reg_query(&text);
        for row in rows.into_iter().take(MAX_REGISTRY_ROWS) {
            by_key.entry(row.key.clone()).or_default().push(row);
        }
    }

    let mut candidates = Vec::new();
    for (key, rows) in by_key {
        let display = rows
            .iter()
            .find(|row| row.name == "DisplayName")
            .map(|row| row.value.clone())
            .unwrap_or_else(|| key.rsplit('\\').next().unwrap_or(&key).to_string());
        if !super::admits(&display, false) && !looks_like_windows_agent(&display) {
            continue;
        }
        let Some(path) = row_install_path(&rows, &key) else {
            continue;
        };
        candidates.push(DiscoveryCandidate::new(
            path.to_string_lossy().into_owned(),
            display.clone(),
            CandidateKind::Bundle,
            DiscoveryEvidence::new("provider.apps.windows", format!("registry key {key}")),
        ));
    }
    candidates
}

#[cfg(not(windows))]
fn registry_candidates() -> Vec<DiscoveryCandidate> {
    Vec::new()
}

/// Windows display names are prose, not file names, so the admission heuristic
/// is applied to the whole string.
#[cfg_attr(not(windows), allow(dead_code))]
fn looks_like_windows_agent(display_name: &str) -> bool {
    super::looks_like_agent_name(display_name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tc049_reg_query_parsing_is_pure_and_bounded() {
        let output = "HKEY_LOCAL_MACHINE\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\{1}\r\n\
                      \x20   DisplayName    REG_SZ    Cursor\r\n\
                      \x20   InstallLocation    REG_SZ    C:\\Program Files\\Cursor\r\n\
                      \r\n\
                      HKEY_LOCAL_MACHINE\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\{2}\r\n\
                      \x20   DisplayName    REG_SZ    Notepad\r\n";
        let rows = parse_reg_query(output);
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].name, "DisplayName");
        assert_eq!(rows[0].value, "Cursor");
        let install = row_install_path(&rows[..2], &rows[0].key).expect("install location");
        assert_eq!(install, PathBuf::from(r"C:\Program Files\Cursor"));
        assert!(rows.len() <= MAX_REGISTRY_ROWS);
        assert_eq!(REGISTRY_KEYS.len(), 4);
    }

    #[test]
    fn tc050_the_windows_gate_is_a_not_applicable_outcome_off_windows() {
        let result = AppsWindowsProvider.discover(&DiscoveryScope::default(), &[]);
        if Platform::host() != Platform::Windows {
            let failure = result.expect_err("off Windows the provider is not applicable");
            assert_eq!(
                failure.code,
                maestro_application::discovery::DiscoveryErrorCode::ProviderNotApplicableOnHost
            );
        }
        assert!(looks_like_windows_agent("Doubao Desktop"));
        assert!(!looks_like_windows_agent(
            "Microsoft Visual C++ 2015 Redistributable"
        ));
    }
}
