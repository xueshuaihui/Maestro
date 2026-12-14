//! Desktop → maestro-daemon supervisor bridge (TASK-I1.1-017, WP-C).
//!
//! This module is a *delegation layer only*. Every instance/crash/shutdown
//! decision is taken through [`SupervisorApi`], which TASK-I1.1-003 may replace
//! behind the frozen seam. The 015 `spawn_gate` and stale-publication-no-respawn
//! rules remain implemented once in [`crate::client::Supervisor`]; this bridge
//! calls that path, it never copies or reimplements it.
//!
//! Start-Reconnect is not a fourth API entry: the front end sends
//! `system.shutdown(mode=force_after_confirmation)` followed by a fresh
//! `system.getStatus`, and the bridge routes each half through the trait.

use std::sync::Arc;

use maestro_daemon::supervisor::{RealDaemonSupervisor, SupervisorApi, SupervisorError};

use crate::client::Supervisor;
use crate::{
    contract_probe_error, correlation_id, emit_log, probe_error_log_line, shutdown_log_line,
    success_log_line, CommandError, OperationResult, SystemStatus,
};

pub struct DaemonBridge {
    supervisor: Arc<Supervisor>,
    api: Arc<dyn SupervisorApi>,
}

impl DaemonBridge {
    /// Public wiring for external callers (and live integration tests).
    pub fn from_runtime_dir(runtime_dir: std::path::PathBuf) -> Self {
        Self::new(Arc::new(Supervisor::new(runtime_dir)))
    }

    /// Production wiring inside the crate: one real runtime directory, one
    /// baseline supervisor. The shared `Supervisor` is managed separately for
    /// the `db.*` commands, so there is still exactly one 015 spawn gate.
    pub(crate) fn new(supervisor: Arc<Supervisor>) -> Self {
        let api = Arc::new(RealDaemonSupervisor::new(
            supervisor.runtime_dir().to_path_buf(),
        ));
        Self { supervisor, api }
    }

    /// Test/injection wiring: the same bridge with an alternative 003-style
    /// implementation behind the frozen trait. No call site changes.
    #[cfg(test)]
    pub(crate) fn with_api(supervisor: Arc<Supervisor>, api: Arc<dyn SupervisorApi>) -> Self {
        Self { supervisor, api }
    }

    /// The single 015 supervisor instance, shared with all `db.*` commands.
    pub(crate) fn supervisor(&self) -> &Arc<Supervisor> {
        &self.supervisor
    }

    /// `system.getStatus` projection.
    ///
    /// `diagnostic_probe` is the out-of-contract argument the client gate uses
    /// to prove the facade rejects it; it is the correlation id of that error.
    pub fn status(
        &self,
        diagnostic_probe: Option<String>,
        spawn_failure: Option<&'static str>,
    ) -> Result<SystemStatus, CommandError> {
        if let Some(cid) = diagnostic_probe {
            let error = contract_probe_error(&cid);
            emit_log(&probe_error_log_line(&error.correlation_id));
            return Err(error);
        }

        let cid = correlation_id();
        // The spawn decision is 015's single implementation and is called once
        // by the command path before this method (`ensure_running()`). This
        // bridge only routes that decision through the supervisor seam; it
        // never starts or resurrects a daemon itself.
        let health = self.observe(&cid, spawn_failure);
        let status = SystemStatus::from_health(health, cid);
        emit_log(&success_log_line(&status));
        Ok(status)
    }

    /// Decide whether a real probe is appropriate, then take the full health
    /// projection from the one 015 implementation (it includes the daemon's
    /// real `db_state`/`active_runs`, which the frozen snapshot does not carry).
    fn observe(&self, cid: &str, spawn_failure: Option<&'static str>) -> crate::client::Health {
        let crash = match self.api.read_crash_status(cid) {
            Ok(crash) => Some(crash),
            Err(failure)
                if failure.code == "RUNTIME_FILE_CORRUPT"
                    || failure.code == "RUNTIME_SCHEMA_UNSUPPORTED" =>
            {
                // Fail closed on an unusable publication; let the 015 path
                // report its real reason instead of guessing a state.
                return self.supervisor.status_with(cid, spawn_failure);
            }
            Err(_) => None,
        };
        if crash.is_some_and(|status| status.detected) {
            // A stale publication is crash evidence, never a health snapshot.
            return self.supervisor.status_with(cid, spawn_failure);
        }
        match self.api.probe_instance(cid) {
            Ok(snapshot) => {
                // The snapshot is the supervisor's real instance decision; the
                // UI still receives the daemon's own complete getStatus reply.
                if snapshot.correlation_id != cid {
                    return self.supervisor.status_with(cid, spawn_failure);
                }
                self.supervisor.status(cid)
            }
            Err(_) => self.supervisor.status_with(cid, spawn_failure),
        }
    }

    /// `system.shutdown` projection. Publication cleanup for
    /// `force_after_confirmation` stays in `client::Supervisor::shutdown_via`.
    pub fn shutdown(
        &self,
        mode: &str,
        idempotency_key: &str,
    ) -> Result<OperationResult, CommandError> {
        let cid = correlation_id();
        match self
            .supervisor
            .shutdown_via(&cid, mode, idempotency_key, self.api.as_ref())
        {
            Ok(outcome) => {
                let state = outcome.state;
                let label = if state == "ALREADY_STOPPED" {
                    "already_stopped"
                } else {
                    "ok"
                };
                emit_log(&shutdown_log_line(label, &cid, &state));
                Ok(OperationResult {
                    state,
                    message: Some(outcome.message),
                    correlation_id: Some(cid),
                })
            }
            Err(SupervisorError {
                code,
                reason,
                retryable,
                correlation_id,
            }) => {
                emit_log(&format!(
                    "[maestro-desktop] command=system.shutdown outcome=error reason={code} correlation_id={cid}"
                ));
                Err(CommandError {
                    code,
                    message: reason,
                    retryable,
                    correlation_id,
                })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use maestro_daemon::supervisor::{
        CrashStatus, ShutdownMode, ShutdownOutcome, SupervisorSnapshot,
    };
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct CountingApi {
        probes: Arc<AtomicUsize>,
        crashes: Arc<AtomicUsize>,
        shutdowns: Arc<AtomicUsize>,
        mode: Arc<std::sync::Mutex<Option<ShutdownMode>>>,
    }

    impl SupervisorApi for CountingApi {
        fn probe_instance(&self, cid: &str) -> Result<SupervisorSnapshot, SupervisorError> {
            self.probes.fetch_add(1, Ordering::SeqCst);
            Ok(SupervisorSnapshot {
                instance_id: "inst-counted".to_string(),
                pid: std::process::id(),
                parent_pid: 1,
                heartbeat_seq: 1,
                heartbeat_at: "2026-12-12T00:00:01Z".to_string(),
                started_at: "2026-12-12T00:00:00Z".to_string(),
                uptime_ms: 1,
                reason: "ok".to_string(),
                scan_state: "NOT_RUN".to_string(),
                daemon_state: "RUNNING".to_string(),
                correlation_id: cid.to_string(),
            })
        }
        fn read_crash_status(&self, cid: &str) -> Result<CrashStatus, SupervisorError> {
            self.crashes.fetch_add(1, Ordering::SeqCst);
            Ok(CrashStatus {
                detected: false,
                reason: "ok".to_string(),
                instance_id: None,
                heartbeat_at: None,
                correlation_id: cid.to_string(),
            })
        }
        fn graceful_shutdown(
            &self,
            cid: &str,
            mode: ShutdownMode,
        ) -> Result<ShutdownOutcome, SupervisorError> {
            self.shutdowns.fetch_add(1, Ordering::SeqCst);
            *self.mode.lock().expect("mode lock") = Some(mode);
            Ok(ShutdownOutcome {
                state: "STOPPED".to_string(),
                message: "delegated".to_string(),
                correlation_id: cid.to_string(),
            })
        }
    }

    fn empty_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "maestro-017-bridge-{tag}-{}-{}",
            std::process::id(),
            crate::runtime::now_ms()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn tc025_status_and_shutdown_are_delegated_through_supervisor_api() {
        let api = Arc::new(CountingApi {
            probes: Arc::new(AtomicUsize::new(0)),
            crashes: Arc::new(AtomicUsize::new(0)),
            shutdowns: Arc::new(AtomicUsize::new(0)),
            mode: Arc::new(std::sync::Mutex::new(None)),
        });
        let supervisor = Arc::new(Supervisor::new(empty_dir("delegation")));
        let bridge = DaemonBridge::with_api(supervisor, Arc::clone(&api) as Arc<dyn SupervisorApi>);

        let status = bridge.status(None, None).expect("status");
        assert!(status.correlation_id.len() >= 8);
        assert_eq!(api.crashes.load(Ordering::SeqCst), 1);
        assert_eq!(api.probes.load(Ordering::SeqCst), 1);

        let shutdown = bridge
            .shutdown("graceful", "cid-017-key-00000001")
            .expect("shutdown");
        assert_eq!(shutdown.state, "STOPPED");
        assert_eq!(shutdown.message.as_deref(), Some("delegated"));
        assert_eq!(api.shutdowns.load(Ordering::SeqCst), 1);
        assert_eq!(
            *api.mode.lock().expect("mode lock"),
            Some(ShutdownMode::Graceful)
        );

        let _ = bridge.shutdown("force_after_confirmation", "cid-017-key-00000002");
        assert_eq!(
            *api.mode.lock().expect("mode lock"),
            Some(ShutdownMode::ForceAfterConfirmation)
        );
    }

    #[test]
    fn tc043_invalid_mode_never_reaches_the_supervisor() {
        let api = Arc::new(CountingApi {
            probes: Arc::new(AtomicUsize::new(0)),
            crashes: Arc::new(AtomicUsize::new(0)),
            shutdowns: Arc::new(AtomicUsize::new(0)),
            mode: Arc::new(std::sync::Mutex::new(None)),
        });
        let supervisor = Arc::new(Supervisor::new(empty_dir("mode")));
        let bridge = DaemonBridge::with_api(supervisor, Arc::clone(&api) as Arc<dyn SupervisorApi>);
        let error = bridge
            .shutdown("force", "cid-017-key-00000003")
            .expect_err("unknown mode must be rejected");
        assert_eq!(error.code, "IPC_INVALID_ARGUMENT");
        assert_eq!(api.shutdowns.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn wp_c_guard_source_still_delegates_all_three_entries() {
        // A source-level guard: replacing delegation with a local Supervisor
        // constant or reimplemented lock makes this test fail, even if a unit
        // test elsewhere happens to succeed without touching the bridge.
        let source = include_str!("bridge.rs");
        for call in [
            "self.api.read_crash_status(cid)",
            "self.api.probe_instance(cid)",
            "shutdown_via(&cid, mode, idempotency_key, self.api.as_ref())",
        ] {
            assert!(source.contains(call), "bridge delegation removed: {call}");
        }
        let manifest = include_str!("../Cargo.toml");
        assert!(
            manifest.contains("maestro-daemon = { path = \"../crates/maestro-daemon\" }"),
            "local path dependency missing"
        );
    }
}
