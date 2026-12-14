//! Application layer. Pure rules; no IO, no adapters.
//!
//! Dependency-free (D-K7). `BuildInfo` is the first real use case because every
//! later task needs a trustworthy, validated build identity.

use std::fmt;

/// Event store, outbox and cursor rules (TASK-I1.1-006).
///
/// Pure rules only: the deterministic `event_id` preimage, the page/cursor
/// policy, the outbox state machine with its lease predicate, and the
/// identifiers derived from one event. The SHA-256 digest itself is computed by
/// the SQLite layer, which already pins that crate.
pub mod events;

/// Multi-platform agent-client discovery rules (TASK-I1.1-013).
///
/// Pure rules only: the provider port, the client signature catalogue, the
/// classification / de-duplication rules and the frozen scan-boundary policy.
/// File enumeration lives in `maestro-daemon::discovery`; persistence and IPC
/// live in the desktop crate.
pub mod discovery;

/// Release channel a build may claim.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    Dev,
    Beta,
    Stable,
}

/// Why a build descriptor was rejected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BuildInfoError {
    EmptyName,
    EmptyVersion,
    UnknownChannel(String),
}

impl fmt::Display for BuildInfoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BuildInfoError::EmptyName => write!(f, "build name is empty"),
            BuildInfoError::EmptyVersion => write!(f, "build version is empty"),
            BuildInfoError::UnknownChannel(c) => write!(f, "unknown release channel: {c}"),
        }
    }
}

impl std::error::Error for BuildInfoError {}

/// Validated build identity. Construction is the only way in, so an invalid
/// channel can never reach the IPC surface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildInfo {
    name: String,
    version: String,
    channel: Channel,
}

impl Channel {
    pub fn parse(input: &str) -> Result<Self, BuildInfoError> {
        match input {
            "dev" => Ok(Channel::Dev),
            "beta" => Ok(Channel::Beta),
            "stable" => Ok(Channel::Stable),
            other => Err(BuildInfoError::UnknownChannel(other.to_string())),
        }
    }
}

impl BuildInfo {
    pub fn new(
        name: impl Into<String>,
        version: impl Into<String>,
        channel: Channel,
    ) -> Result<Self, BuildInfoError> {
        let name = name.into();
        if name.trim().is_empty() {
            return Err(BuildInfoError::EmptyName);
        }
        let version = version.into();
        if version.trim().is_empty() {
            return Err(BuildInfoError::EmptyVersion);
        }
        Ok(Self {
            name,
            version,
            channel,
        })
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn version(&self) -> &str {
        &self.version
    }

    pub fn channel(&self) -> Channel {
        self.channel
    }
}

/// Pure lifecycle policy rules for TASK-I1.1-003 (WP-002 / WP-003).
///
/// Dependency-free and IO-free (D-K7). `maestro-daemon` mirrors these rules and
/// since TASK-I1.1-013 also consumes [`discovery`]; that path dependency is the
/// only one, and it still reads no file, opens no socket and logs nothing here.
pub mod lifecycle {
    /// The five crash-evidence classes plus the confirmed-healthy case.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    #[non_exhaustive]
    pub enum CrashKind {
        NoRuntimeFile,
        HeartbeatStale,
        ShutdownCompleted,
        IdentityMismatch,
        DaemonUnreachable,
        Healthy,
    }

    impl CrashKind {
        /// Stable token carried by the frozen `CrashStatus.reason` field.
        pub fn as_token(self) -> &'static str {
            match self {
                Self::NoRuntimeFile => "no_runtime_file",
                Self::HeartbeatStale => "heartbeat_stale",
                Self::ShutdownCompleted => "shutdown_completed",
                Self::IdentityMismatch => "identity_mismatch",
                Self::DaemonUnreachable => "daemon_unreachable",
                Self::Healthy => "ok",
            }
        }

        /// Only a previously live daemon that can no longer be confirmed is
        /// crash evidence. "No file" and an explicit graceful stop are not.
        pub fn is_crash_evidence(self) -> bool {
            matches!(
                self,
                Self::HeartbeatStale | Self::IdentityMismatch | Self::DaemonUnreachable
            )
        }
    }

    /// Conservative health verdict. This is a mapping rule only; the UI still
    /// renders the daemon's real IPC reply, never a value computed here.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum HealthVerdict {
        Running,
        Stopped,
        Disconnected,
        Unavailable,
    }

    /// Fail closed: only a confirmed reply is `Running`. A stale heartbeat, an
    /// identity mismatch or an unreachable loopback can never be `Running`.
    pub fn health_verdict(kind: CrashKind) -> HealthVerdict {
        match kind {
            CrashKind::Healthy => HealthVerdict::Running,
            CrashKind::ShutdownCompleted => HealthVerdict::Stopped,
            CrashKind::NoRuntimeFile => HealthVerdict::Unavailable,
            CrashKind::HeartbeatStale
            | CrashKind::IdentityMismatch
            | CrashKind::DaemonUnreachable => HealthVerdict::Disconnected,
        }
    }

    /// The two contractual shutdown modes. Start-Reconnect is a combination of
    /// `ForceAfterConfirmation` with a later status probe, not a third mode.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum ShutdownModePolicy {
        Graceful,
        ForceAfterConfirmation,
    }

    impl ShutdownModePolicy {
        pub fn as_wire(self) -> &'static str {
            match self {
                Self::Graceful => "graceful",
                Self::ForceAfterConfirmation => "force_after_confirmation",
            }
        }

        pub fn from_wire(value: &str) -> Option<Self> {
            match value {
                "graceful" => Some(Self::Graceful),
                "force_after_confirmation" => Some(Self::ForceAfterConfirmation),
                _ => None,
            }
        }
    }

    /// Stable, non-empty idempotency keys are mandatory for `system.shutdown`.
    pub fn valid_idempotency_key(key: &str) -> bool {
        !key.trim().is_empty()
    }

    /// TC-034 evidence boundary: a cancel may release a lease only when the
    /// cancellation was accepted for the same owner. Every other path keeps
    /// the lease, so a cancelled run cannot clobber another owner's claim.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum LeaseRelease {
        Keep,
        Release,
    }

    pub fn lease_release_on_cancel(cancel_accepted: bool, owner_matches: bool) -> LeaseRelease {
        if cancel_accepted && owner_matches {
            LeaseRelease::Release
        } else {
            LeaseRelease::Keep
        }
    }

    /// TC-042 evidence boundary: an adopted/restarted daemon may claim a slot
    /// only when no live owner exists or the identity is unchanged. A different
    /// live owner is never preempted by a restart.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum RestartClaim {
        Defer,
        Adopt,
    }

    pub fn restart_claim(current_owner: Option<&str>, candidate_instance_id: &str) -> RestartClaim {
        match current_owner {
            None => RestartClaim::Adopt,
            Some(owner) if owner == candidate_instance_id => RestartClaim::Adopt,
            Some(_) => RestartClaim::Defer,
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn tc003_crash_evidence_is_never_reported_running() {
            for kind in [
                CrashKind::HeartbeatStale,
                CrashKind::IdentityMismatch,
                CrashKind::DaemonUnreachable,
            ] {
                assert!(kind.is_crash_evidence());
                assert_eq!(health_verdict(kind), HealthVerdict::Disconnected);
            }
            assert!(!CrashKind::NoRuntimeFile.is_crash_evidence());
            assert_eq!(
                health_verdict(CrashKind::NoRuntimeFile),
                HealthVerdict::Unavailable
            );
            assert!(!CrashKind::ShutdownCompleted.is_crash_evidence());
            assert_eq!(
                health_verdict(CrashKind::ShutdownCompleted),
                HealthVerdict::Stopped
            );
            assert_eq!(health_verdict(CrashKind::Healthy), HealthVerdict::Running);
        }

        #[test]
        fn tc003_policy_tokens_match_the_frozen_supervisor_vocabulary() {
            assert_eq!(CrashKind::NoRuntimeFile.as_token(), "no_runtime_file");
            assert_eq!(CrashKind::HeartbeatStale.as_token(), "heartbeat_stale");
            assert_eq!(
                CrashKind::ShutdownCompleted.as_token(),
                "shutdown_completed"
            );
            assert_eq!(CrashKind::IdentityMismatch.as_token(), "identity_mismatch");
            assert_eq!(
                CrashKind::DaemonUnreachable.as_token(),
                "daemon_unreachable"
            );
            assert_eq!(CrashKind::Healthy.as_token(), "ok");
        }

        #[test]
        fn tc003_only_two_shutdown_modes_are_contractual() {
            assert_eq!(
                ShutdownModePolicy::from_wire("graceful"),
                Some(ShutdownModePolicy::Graceful)
            );
            assert_eq!(
                ShutdownModePolicy::from_wire("force_after_confirmation"),
                Some(ShutdownModePolicy::ForceAfterConfirmation)
            );
            for invalid in [
                "",
                "force",
                "GRACEFUL",
                "immediate",
                "force-after-confirmation",
            ] {
                assert_eq!(ShutdownModePolicy::from_wire(invalid), None);
            }
            assert_eq!(ShutdownModePolicy::Graceful.as_wire(), "graceful");
            assert_eq!(
                ShutdownModePolicy::ForceAfterConfirmation.as_wire(),
                "force_after_confirmation"
            );
        }

        #[test]
        fn tc003_idempotency_key_must_be_non_empty() {
            assert!(!valid_idempotency_key(""));
            assert!(!valid_idempotency_key("   \t"));
            assert!(valid_idempotency_key("cid-003-key-00000001"));
        }

        #[test]
        fn tc034_cancel_releases_a_lease_only_for_the_matching_owner() {
            assert_eq!(
                lease_release_on_cancel(true, true),
                LeaseRelease::Release,
                "accepted cancel by the owner releases its own lease"
            );
            assert_eq!(lease_release_on_cancel(false, true), LeaseRelease::Keep);
            assert_eq!(lease_release_on_cancel(true, false), LeaseRelease::Keep);
            assert_eq!(lease_release_on_cancel(false, false), LeaseRelease::Keep);
            // A released lease must not turn stale crash evidence into health.
            for kind in [
                CrashKind::HeartbeatStale,
                CrashKind::IdentityMismatch,
                CrashKind::DaemonUnreachable,
                CrashKind::NoRuntimeFile,
            ] {
                assert_ne!(health_verdict(kind), HealthVerdict::Running);
            }
            assert_eq!(
                health_verdict(CrashKind::ShutdownCompleted),
                HealthVerdict::Stopped
            );
        }

        #[test]
        fn tc042_daemon_restart_never_preempts_a_live_foreign_owner() {
            assert_eq!(restart_claim(None, "inst-042-new"), RestartClaim::Adopt);
            assert_eq!(
                restart_claim(Some("inst-042-same"), "inst-042-same"),
                RestartClaim::Adopt
            );
            assert_eq!(
                restart_claim(Some("inst-042-live"), "inst-042-new"),
                RestartClaim::Defer
            );
            // A deferred restart cannot be reported healthy from stale evidence.
            assert_eq!(
                health_verdict(CrashKind::HeartbeatStale),
                HealthVerdict::Disconnected
            );
            assert!(CrashKind::HeartbeatStale.is_crash_evidence());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_a_valid_descriptor() {
        let info = BuildInfo::new("maestro", "0.1.0", Channel::Dev).expect("valid");
        assert_eq!(info.name(), "maestro");
        assert_eq!(info.version(), "0.1.0");
    }

    #[test]
    fn rejects_blank_name() {
        assert_eq!(
            BuildInfo::new("  ", "0.1.0", Channel::Dev),
            Err(BuildInfoError::EmptyName)
        );
    }

    #[test]
    fn rejects_blank_version() {
        assert_eq!(
            BuildInfo::new("maestro", "", Channel::Dev),
            Err(BuildInfoError::EmptyVersion)
        );
    }

    #[test]
    fn rejects_unknown_channel() {
        assert_eq!(
            Channel::parse("nightly"),
            Err(BuildInfoError::UnknownChannel("nightly".to_string()))
        );
    }
}
