//! Discovery provider port (TASK-I1.1-013, WP-01 / AC-01).
//!
//! Pure vocabulary only: no file system, no process, no clock. A provider is a
//! *named, independently runnable* unit with its own declared roots, its own
//! depth/entry caps and its own timeout budget. Exactly one provider may fail,
//! time out or be not-applicable on a host without touching the others, which
//! is what AC-01 asks for and what [`ProviderOutcome`] makes observable.

use std::fmt;

use super::policy::ProviderPolicy;

/// The three platforms the discovery registry must cover.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    MacOs,
    Windows,
    Linux,
}

impl Platform {
    /// Every platform is compiled into the same binary (WP-01 output contract).
    pub const ALL: [Platform; 3] = [Platform::MacOs, Platform::Windows, Platform::Linux];

    pub const fn token(self) -> &'static str {
        match self {
            Self::MacOs => "macos",
            Self::Windows => "windows",
            Self::Linux => "linux",
        }
    }

    /// The platform this binary was built for.
    pub fn host() -> Self {
        #[cfg(target_os = "macos")]
        {
            Self::MacOs
        }
        #[cfg(target_os = "windows")]
        {
            Self::Windows
        }
        #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
        {
            Self::Linux
        }
    }
}

/// The *shape* of a discovered file-system entry.
///
/// This is deliberately narrower than [`ResourceKind`]: it is the vocabulary of
/// `contracts/schema.sql#cli_scan_candidates.resource_kind`, which has no
/// `developer_tool` member.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CandidateKind {
    /// A CLI executable or a shortcut that points at one.
    Executable,
    /// A macOS `.app` bundle or a Windows install directory.
    Bundle,
    /// A Linux `.desktop` entry.
    DesktopEntry,
    /// An IDE extension directory.
    ExtensionDirectory,
    /// A local endpoint descriptor.
    Endpoint,
}

impl CandidateKind {
    pub const fn token(self) -> &'static str {
        match self {
            Self::Executable => "cli_executable",
            Self::Bundle => "desktop_app",
            Self::DesktopEntry => "desktop_app",
            Self::ExtensionDirectory => "ide_extension",
            Self::Endpoint => "local_endpoint",
        }
    }
}

/// The `contracts/schema.sql#agent_client_apps.resource_kind` vocabulary plus
/// the two kinds that only exist as *candidates* (`cli_executable`, `unknown`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResourceKind {
    DesktopApp,
    IdeExtension,
    LocalEndpoint,
    DeveloperTool,
    /// A CLI installation; lives in `cli_installations`, never in the agent table.
    CliExecutable,
    /// A candidate whose shape is not one of the four agent-client kinds.
    Unknown,
}

impl ResourceKind {
    pub const fn token(self) -> &'static str {
        match self {
            Self::DesktopApp => "desktop_app",
            Self::IdeExtension => "ide_extension",
            Self::LocalEndpoint => "local_endpoint",
            Self::DeveloperTool => "developer_tool",
            Self::CliExecutable => "cli_executable",
            Self::Unknown => "unknown",
        }
    }

    /// The four values `agent_client_apps.resource_kind` accepts.
    pub const AGENT_CLIENT_KINDS: [ResourceKind; 4] = [
        Self::DesktopApp,
        Self::IdeExtension,
        Self::LocalEndpoint,
        Self::DeveloperTool,
    ];

    pub const fn is_agent_client_kind(self) -> bool {
        matches!(
            self,
            Self::DesktopApp | Self::IdeExtension | Self::LocalEndpoint | Self::DeveloperTool
        )
    }
}

/// `agent_client_apps.discovery_state`. `unclassified` is the state that keeps
/// an unknown candidate instead of dropping it (AC-03).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiscoveryState {
    Discovered,
    Missing,
    Duplicate,
    Unclassified,
}

impl DiscoveryState {
    pub const fn token(self) -> &'static str {
        match self {
            Self::Discovered => "discovered",
            Self::Missing => "missing",
            Self::Duplicate => "duplicate",
            Self::Unclassified => "unclassified",
        }
    }
}

/// `adapter_state`. Discovery never claims an adapter: nothing in this task
/// installs one, so every classification starts `unsupported`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdapterState {
    Unsupported,
    PendingValidation,
    Available,
    Error,
}

impl AdapterState {
    pub const fn token(self) -> &'static str {
        match self {
            Self::Unsupported => "unsupported",
            Self::PendingValidation => "pending_validation",
            Self::Available => "available",
            Self::Error => "error",
        }
    }
}

/// Stable discovery error codes. Declared in the plan (WP-01 scope) and
/// re-exported from `maestro_application::discovery`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiscoveryErrorCode {
    /// The provider's platform is not this host's platform.
    ProviderNotApplicableOnHost,
    /// The provider exceeded its own timeout budget; its work is abandoned.
    ProviderTimeout,
    /// The provider could not read one of its own declared roots.
    ProviderIoError,
    /// A path was refused *before* any read (denylist / escape / malformed).
    PathRefused,
    /// A candidate was deeper than the frozen depth cap.
    DepthLimit,
    /// A root or provider hit the frozen entry cap.
    EntryLimit,
    /// The provider panicked; the panic is contained to it.
    ProviderPanicked,
}

impl DiscoveryErrorCode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ProviderNotApplicableOnHost => "PROVIDER_NOT_APPLICABLE_ON_HOST",
            Self::ProviderTimeout => "PROVIDER_TIMEOUT",
            Self::ProviderIoError => "PROVIDER_IO_ERROR",
            Self::PathRefused => "DISCOVERY_PATH_REFUSED",
            Self::DepthLimit => "DISCOVERY_DEPTH_LIMIT",
            Self::EntryLimit => "DISCOVERY_ENTRY_LIMIT",
            Self::ProviderPanicked => "PROVIDER_PANICKED",
        }
    }

    pub const ALL: [DiscoveryErrorCode; 7] = [
        Self::ProviderNotApplicableOnHost,
        Self::ProviderTimeout,
        Self::ProviderIoError,
        Self::PathRefused,
        Self::DepthLimit,
        Self::EntryLimit,
        Self::ProviderPanicked,
    ];
}

impl fmt::Display for DiscoveryErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Why one provider produced no candidates (or only some of them).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderFailure {
    pub code: DiscoveryErrorCode,
    pub message: String,
}

impl ProviderFailure {
    pub fn new(code: DiscoveryErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }

    pub fn not_applicable(provider_id: &str, host: &str) -> Self {
        Self::new(
            DiscoveryErrorCode::ProviderNotApplicableOnHost,
            format!("{provider_id} is not applicable on host platform {host}"),
        )
    }
}

impl fmt::Display for ProviderFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

/// Where one candidate was seen, kept verbatim so the record stays auditable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveryEvidence {
    pub source: String,
    pub detail: String,
}

impl DiscoveryEvidence {
    pub fn new(source: impl Into<String>, detail: impl Into<String>) -> Self {
        Self {
            source: source.into(),
            detail: detail.into(),
        }
    }
}

/// One file-system candidate, exactly as a provider observed it.
///
/// The path is kept raw (no truncation) because a candidate may never be
/// dropped; normalisation happens in [`super::classify`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveryCandidate {
    pub path: String,
    pub file_name: String,
    pub kind: CandidateKind,
    /// Bundle id, extension id or any other package identity the provider read.
    pub bundle_id: Option<String>,
    pub version_raw: Option<String>,
    pub evidence: Vec<DiscoveryEvidence>,
}

impl DiscoveryCandidate {
    pub fn new(
        path: impl Into<String>,
        file_name: impl Into<String>,
        kind: CandidateKind,
        evidence: DiscoveryEvidence,
    ) -> Self {
        Self {
            path: path.into(),
            file_name: file_name.into(),
            kind,
            bundle_id: None,
            version_raw: None,
            evidence: vec![evidence],
        }
    }

    pub fn with_bundle_id(mut self, bundle_id: impl Into<String>) -> Self {
        self.bundle_id = Some(bundle_id.into());
        self
    }

    pub fn with_version(mut self, version: impl Into<String>) -> Self {
        self.version_raw = Some(version.into());
        self
    }

    pub fn with_evidence(mut self, evidence: DiscoveryEvidence) -> Self {
        if !self.evidence.contains(&evidence) {
            self.evidence.push(evidence);
        }
        self
    }
}

/// The scope the caller asked for. Only the explicit extra roots are caller
/// controlled; every declared root, cap and budget comes from policy.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DiscoveryScope {
    /// Absolute, already-refused-checked roots supplied by the operator.
    pub extra_roots: Vec<String>,
}

impl DiscoveryScope {
    pub fn with_extra_roots(roots: Vec<String>) -> Self {
        Self { extra_roots: roots }
    }
}

/// Terminal state of one provider inside one scan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProviderStatus {
    Scanned,
    NotApplicable,
    Failed,
    TimedOut,
    Panicked,
}

impl ProviderStatus {
    pub const fn token(self) -> &'static str {
        match self {
            Self::Scanned => "scanned",
            Self::NotApplicable => "not_applicable",
            Self::Failed => "failed",
            Self::TimedOut => "timed_out",
            Self::Panicked => "panicked",
        }
    }

    /// Only a provider that actually walked its roots counts as usable.
    pub const fn is_usable(self) -> bool {
        matches!(self, Self::Scanned)
    }
}

/// Per-provider result. Every provider in the registry yields exactly one of
/// these, so AC-01 is observable per provider instead of being averaged away.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderOutcome {
    pub provider_id: String,
    pub status: ProviderStatus,
    pub error_code: Option<DiscoveryErrorCode>,
    pub message: Option<String>,
    pub roots: Vec<String>,
    pub entries_scanned: u64,
    pub candidates: usize,
    pub depth_truncated: u64,
    pub refused_paths: u64,
}

impl ProviderOutcome {
    pub fn scanned(provider_id: &str, roots: Vec<String>) -> Self {
        Self {
            provider_id: provider_id.to_string(),
            status: ProviderStatus::Scanned,
            error_code: None,
            message: None,
            roots,
            entries_scanned: 0,
            candidates: 0,
            depth_truncated: 0,
            refused_paths: 0,
        }
    }

    pub fn failed(provider_id: &str, roots: Vec<String>, failure: &ProviderFailure) -> Self {
        let status = match failure.code {
            DiscoveryErrorCode::ProviderNotApplicableOnHost => ProviderStatus::NotApplicable,
            DiscoveryErrorCode::ProviderTimeout => ProviderStatus::TimedOut,
            DiscoveryErrorCode::ProviderPanicked => ProviderStatus::Panicked,
            _ => ProviderStatus::Failed,
        };
        Self {
            provider_id: provider_id.to_string(),
            status,
            error_code: Some(failure.code),
            message: Some(failure.message.clone()),
            roots,
            entries_scanned: 0,
            candidates: 0,
            depth_truncated: 0,
            refused_paths: 0,
        }
    }

    /// A provider row that must appear in `CliScanResult.provider_failures`:
    /// anything that is not a completed scan, including not-applicable hosts.
    pub fn is_failure_row(&self) -> bool {
        !self.status.is_usable()
    }

    /// The `state` a `cli.scan.progress` event carries. It *must* carry the
    /// provider identity: the 006 event id is derived from
    /// `(type, aggregate, aggregate_id, previous_state, state)`, so two
    /// providers sharing one state string would collide and the second row
    /// would be silently dropped as a duplicate.
    pub fn progress_state(&self) -> String {
        format!("{}={}", self.provider_id, self.status.token())
    }
}

/// What one provider produced, counters included.
///
/// The counters are what make "bounded" checkable on screen: the scan responds
/// with how many entries it visited, how many candidates it skipped for depth
/// and how many paths it refused, so a hidden whole-disk walk cannot pass as a
/// clean scan.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProviderReport {
    pub candidates: Vec<DiscoveryCandidate>,
    pub entries_scanned: u64,
    pub depth_truncated: u64,
    pub refused_paths: u64,
    pub entry_cap_hit: bool,
}

impl ProviderReport {
    pub fn with_candidates(candidates: Vec<DiscoveryCandidate>) -> Self {
        Self {
            candidates,
            ..Self::default()
        }
    }
}

/// The provider port.
///
/// Implementations must be side-effect free outside their declared roots and
/// must never open a credential store, browser profile or user document; the
/// path policy they consult is part of [`ProviderPolicy`].
pub trait DiscoveryProvider: Send + Sync {
    fn provider_id(&self) -> &'static str;

    /// The frozen policy: roots, depth cap, entry cap and timeout budget.
    fn policy(&self) -> &'static ProviderPolicy;

    /// Enumerate candidates below the already-expanded `roots`.
    ///
    /// Returning `Err` never aborts the scan: the runner records the failure
    /// and continues with the next provider.
    fn discover(
        &self,
        scope: &DiscoveryScope,
        roots: &[String],
    ) -> Result<ProviderReport, ProviderFailure>;
}
