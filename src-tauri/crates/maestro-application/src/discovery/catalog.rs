//! Open client signature catalogue (TASK-I1.1-013, WP-01 / AC-02).
//!
//! The catalogue is *recognition rules*, not an adapter promise: every matching
//! signature still classifies `adapter_state = unsupported` until a later task
//! installs an adapter. Adding a client is one entry in [`SIGNATURES`]; nothing
//! else in the discovery domain has to learn its name.
//!
//! AC-02 lives here and is enforced by `candidate_kinds`: the Doubao desktop
//! bundle, the `doubao` CLI and the `dbx` developer CLI are three separate
//! signatures with three disjoint match surfaces, so no rule can ever collapse
//! one into another.

use super::provider::{AdapterState, CandidateKind, DiscoveryCandidate, ResourceKind};

/// One recognition rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClientSignature {
    /// Stable `client_kind` / `cli_kind` token written to the database.
    pub client_kind: &'static str,
    pub display_name: &'static str,
    /// `desktop_app` / `ide_extension` / `local_endpoint` / `developer_tool`,
    /// or `cli_executable` for a resource that only ever lives in
    /// `cli_installations`.
    pub resource_kind: ResourceKind,
    pub adapter_state: AdapterState,
    /// The candidate shapes this rule may match. Keeps a bundle rule from
    /// matching an executable of the same name and vice versa.
    pub candidate_kinds: &'static [CandidateKind],
    /// Bundle / package / extension identifiers, matched case-insensitively.
    pub bundle_ids: &'static [&'static str],
    /// `.app` basenames (lowercase, without the `.app` suffix).
    pub app_names: &'static [&'static str],
    /// Executable basenames (lowercase, without a Windows/POSIX suffix).
    pub executables: &'static [&'static str],
}

/// The frozen catalogue: ARC-007 §5's thirteen clients.
pub const SIGNATURES: &[ClientSignature] = &[
    ClientSignature {
        client_kind: "dsh",
        display_name: "DSH",
        resource_kind: ResourceKind::CliExecutable,
        adapter_state: AdapterState::Unsupported,
        candidate_kinds: &[CandidateKind::Executable],
        bundle_ids: &[],
        app_names: &[],
        executables: &["dsh"],
    },
    ClientSignature {
        client_kind: "claude_code",
        display_name: "Claude Code",
        resource_kind: ResourceKind::CliExecutable,
        adapter_state: AdapterState::Unsupported,
        candidate_kinds: &[CandidateKind::Executable, CandidateKind::Bundle],
        bundle_ids: &[
            "com.anthropic.claude-code",
            "com.anthropic.claudefordesktop",
        ],
        app_names: &["claude", "claude code"],
        executables: &["claude"],
    },
    ClientSignature {
        client_kind: "codex",
        display_name: "Codex",
        resource_kind: ResourceKind::CliExecutable,
        adapter_state: AdapterState::Unsupported,
        candidate_kinds: &[CandidateKind::Executable],
        bundle_ids: &[],
        app_names: &[],
        executables: &["codex"],
    },
    ClientSignature {
        client_kind: "cursor",
        display_name: "Cursor",
        resource_kind: ResourceKind::DesktopApp,
        adapter_state: AdapterState::Unsupported,
        candidate_kinds: &[CandidateKind::Bundle],
        bundle_ids: &["com.todesktop.230313mzl4w4u92"],
        app_names: &["cursor"],
        executables: &[],
    },
    ClientSignature {
        client_kind: "gemini_cli",
        display_name: "Gemini CLI",
        resource_kind: ResourceKind::CliExecutable,
        adapter_state: AdapterState::Unsupported,
        candidate_kinds: &[CandidateKind::Executable],
        bundle_ids: &[],
        app_names: &[],
        executables: &["gemini"],
    },
    ClientSignature {
        client_kind: "qwen_code",
        display_name: "Qwen Code",
        resource_kind: ResourceKind::CliExecutable,
        adapter_state: AdapterState::Unsupported,
        candidate_kinds: &[CandidateKind::Executable],
        bundle_ids: &[],
        app_names: &[],
        executables: &["qwen", "qwen-code"],
    },
    ClientSignature {
        client_kind: "opencode",
        display_name: "OpenCode",
        resource_kind: ResourceKind::CliExecutable,
        adapter_state: AdapterState::Unsupported,
        candidate_kinds: &[CandidateKind::Executable],
        bundle_ids: &[],
        app_names: &[],
        executables: &["opencode"],
    },
    ClientSignature {
        client_kind: "cline",
        display_name: "Cline",
        resource_kind: ResourceKind::IdeExtension,
        adapter_state: AdapterState::Unsupported,
        candidate_kinds: &[CandidateKind::ExtensionDirectory],
        bundle_ids: &["saoudrizwan.claude-dev"],
        app_names: &[],
        executables: &[],
    },
    ClientSignature {
        client_kind: "roo_code",
        display_name: "Roo Code",
        resource_kind: ResourceKind::IdeExtension,
        adapter_state: AdapterState::Unsupported,
        candidate_kinds: &[CandidateKind::ExtensionDirectory],
        bundle_ids: &["rooveterinaryinc.roo-cline"],
        app_names: &[],
        executables: &[],
    },
    ClientSignature {
        client_kind: "workbuddy",
        display_name: "WorkBuddy",
        resource_kind: ResourceKind::DesktopApp,
        adapter_state: AdapterState::Unsupported,
        candidate_kinds: &[CandidateKind::Bundle, CandidateKind::Executable],
        bundle_ids: &["com.tencent.workbuddy", "cn.tencent.workbuddy"],
        app_names: &["workbuddy"],
        executables: &["workbuddy"],
    },
    // --- AC-02: three Doubao resources, three disjoint signatures ---
    ClientSignature {
        client_kind: "doubao_desktop",
        display_name: "豆包桌面端",
        resource_kind: ResourceKind::DesktopApp,
        adapter_state: AdapterState::Unsupported,
        // A bundle rule: the `doubao` executable can never match it.
        candidate_kinds: &[CandidateKind::Bundle],
        bundle_ids: &[
            "com.doubao.desktop",
            "com.doubao.Doubao",
            "com.larus.doubao",
            "com.bytedance.doubao",
        ],
        app_names: &["doubao"],
        executables: &[],
    },
    ClientSignature {
        client_kind: "doubao_cli",
        display_name: "Doubao CLI",
        resource_kind: ResourceKind::CliExecutable,
        adapter_state: AdapterState::Unsupported,
        // An executable rule: `dbx` is a different basename, so no collapse.
        candidate_kinds: &[CandidateKind::Executable, CandidateKind::Endpoint],
        bundle_ids: &[],
        app_names: &[],
        executables: &["doubao", "doubao-cli"],
    },
    ClientSignature {
        client_kind: "dbx",
        display_name: "Doubao Dev CLI (dbx)",
        resource_kind: ResourceKind::DeveloperTool,
        adapter_state: AdapterState::Unsupported,
        candidate_kinds: &[CandidateKind::Executable],
        bundle_ids: &[],
        app_names: &[],
        executables: &["dbx"],
    },
];

/// Filename suffixes removed before a basename is compared to a rule.
const STRIPPED_SUFFIXES: [&str; 8] = [
    ".app",
    ".exe",
    ".cmd",
    ".bat",
    ".desktop",
    ".lnk",
    ".appimage",
    ".url",
];

/// Lowercase basename with a known executable/bundle suffix removed.
pub fn stem(file_name: &str) -> String {
    let lower = file_name.to_ascii_lowercase();
    for suffix in STRIPPED_SUFFIXES {
        if let Some(without) = lower.strip_suffix(suffix) {
            return without.to_string();
        }
    }
    lower
}

/// The first signature that recognises this candidate, if any.
pub fn match_candidate(candidate: &DiscoveryCandidate) -> Option<&'static ClientSignature> {
    let name = stem(&candidate.file_name);
    for signature in SIGNATURES {
        if !signature.candidate_kinds.contains(&candidate.kind) {
            continue;
        }
        if let Some(bundle_id) = &candidate.bundle_id {
            if signature
                .bundle_ids
                .iter()
                .any(|known| known.eq_ignore_ascii_case(bundle_id.trim()))
            {
                return Some(signature);
            }
        }
        if signature.executables.iter().any(|known| *known == name) {
            return Some(signature);
        }
        if signature.app_names.iter().any(|known| *known == name) {
            return Some(signature);
        }
    }
    None
}

/// The signature for a `client_kind`, for tests and for the diagnostics table.
pub fn signature_for(client_kind: &str) -> Option<&'static ClientSignature> {
    SIGNATURES
        .iter()
        .find(|signature| signature.client_kind == client_kind)
}

/// The thirteen client kinds the catalogue recognises.
pub fn client_kinds() -> Vec<&'static str> {
    SIGNATURES.iter().map(|sig| sig.client_kind).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::discovery::provider::DiscoveryEvidence;

    fn candidate(file_name: &str, kind: CandidateKind, bundle: Option<&str>) -> DiscoveryCandidate {
        let mut candidate = DiscoveryCandidate::new(
            format!("/fixture/{file_name}"),
            file_name,
            kind,
            DiscoveryEvidence::new("test", "fixture"),
        );
        if let Some(bundle) = bundle {
            candidate = candidate.with_bundle_id(bundle);
        }
        candidate
    }

    #[test]
    fn tc049_the_catalogue_covers_the_thirteen_arc_007_clients() {
        let kinds = client_kinds();
        assert_eq!(kinds.len(), 13);
        for expected in [
            "dsh",
            "claude_code",
            "codex",
            "cursor",
            "gemini_cli",
            "qwen_code",
            "opencode",
            "cline",
            "roo_code",
            "workbuddy",
            "doubao_desktop",
            "doubao_cli",
            "dbx",
        ] {
            assert!(kinds.contains(&expected), "{expected} is missing");
        }
        // No signature claims an adapter in this task.
        for signature in SIGNATURES {
            assert_eq!(
                signature.adapter_state,
                AdapterState::Unsupported,
                "{} must stay unsupported until an adapter ships",
                signature.client_kind
            );
        }
    }

    #[test]
    fn tc049_doubao_signatures_have_disjoint_match_surfaces() {
        let desktop = signature_for("doubao_desktop").expect("desktop rule");
        let cli = signature_for("doubao_cli").expect("cli rule");
        let dbx = signature_for("dbx").expect("dbx rule");

        assert_eq!(desktop.resource_kind, ResourceKind::DesktopApp);
        assert_eq!(cli.resource_kind, ResourceKind::CliExecutable);
        assert_eq!(dbx.resource_kind, ResourceKind::DeveloperTool);

        // A bundle may only match the desktop rule.
        assert!(desktop.candidate_kinds.contains(&CandidateKind::Bundle));
        assert!(!cli.candidate_kinds.contains(&CandidateKind::Bundle));
        assert!(!dbx.candidate_kinds.contains(&CandidateKind::Bundle));

        // `dbx` is not an alias of the Doubao CLI, and `doubao` is not `dbx`.
        assert!(!cli.executables.contains(&"dbx"));
        assert!(!dbx.executables.contains(&"doubao"));
        assert_ne!(cli.client_kind, dbx.client_kind);
    }

    #[test]
    fn tc049_a_bundle_name_never_matches_an_executable_rule() {
        // `Doubao.app` without a readable Info.plist still resolves to the
        // desktop rule via `app_names`, and can never reach the CLI rule.
        let bundle = candidate("Doubao.app", CandidateKind::Bundle, None);
        assert_eq!(
            match_candidate(&bundle).map(|sig| sig.client_kind),
            Some("doubao_desktop")
        );
        let executable = candidate("doubao", CandidateKind::Executable, None);
        assert_eq!(
            match_candidate(&executable).map(|sig| sig.client_kind),
            Some("doubao_cli")
        );
    }

    #[test]
    fn tc049_suffix_stripping_is_bounded_and_case_insensitive() {
        assert_eq!(stem("Cursor.APP"), "cursor");
        assert_eq!(stem("doubao.exe"), "doubao");
        assert_eq!(stem("cursor.desktop"), "cursor");
        assert_eq!(stem("some-unknown-agent"), "some-unknown-agent");
    }
}
