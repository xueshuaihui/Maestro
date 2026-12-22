//! Execution dispatch runtime (M0 D6).
//!
//! Sends one real prompt to a discovered CLI over ACP and persists the whole
//! episode using **only existing** product tables and frozen events:
//! `workflow_runs` + `execution_streams` + `execution_log_records`, with
//! `workflow.run.created`, `workflow.run.state.changed` and
//! `execution_log.appended`. The ACP call itself is behind `AcpRunner` so the
//! daemon unit tests never spawn a real CLI.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;

use maestro_application::events as rule;
use maestro_infrastructure::sqlite::{
    Db, DbConfig, DbError, DbErrorCode, EventRepository, NewEvent,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::acp::{AcpError, AcpRunner, AcpSessionResult, ProcessAcpRunner, DEFAULT_TIMEOUT_MS};
use crate::db::{
    begin_persistent, finish_persistent, read_idempotency_row, request_hash,
    scoped_idempotency_key, target_scope_for_path, DbCommandError, STATE_COMPLETED, STATE_FAILED,
    STATE_PROCESSING,
};
use crate::runtime::{now_ms, rfc3339_from_ms};

const EVENT_SOURCE: &str = "maestro-daemon";
const RUN_CREATED: &str = "workflow.run.created";
const RUN_STATE_CHANGED: &str = "workflow.run.state.changed";
const LOG_APPENDED: &str = "execution_log.appended";
const RUN_AGGREGATE: &str = "workflow_run";
const LOG_AGGREGATE: &str = "execution_log";
const WORK_ITEM_AGGREGATE: &str = "work_item";
const WORK_ITEM_STATUS_EVENT: &str = "work_item.status.changed";

pub const RUN_LIST_LIMIT: i64 = 100;
pub const LOG_LIST_LIMIT: i64 = 100;

/// One daemon's dispatch surface. `acp` is injectable for deterministic tests.
pub struct DispatchRuntime {
    db_path: PathBuf,
    instance_id: String,
    acp: Arc<dyn AcpRunner>,
}

impl DispatchRuntime {
    pub fn new(db_path: PathBuf, instance_id: String) -> Self {
        Self::with_runner(db_path, instance_id, Arc::new(ProcessAcpRunner))
    }

    pub fn with_runner(db_path: PathBuf, instance_id: String, acp: Arc<dyn AcpRunner>) -> Self {
        Self {
            db_path,
            instance_id,
            acp,
        }
    }

    fn open(&self) -> Option<Db> {
        if !self.db_path.exists() {
            return None;
        }
        let db = Db::open(&DbConfig::new(self.db_path.clone())).ok()?;
        db.schema_version().ok().flatten()?;
        Some(db)
    }

    fn unavailable(&self, correlation_id: &str) -> DbCommandError {
        DbCommandError::new(
            "DAEMON_UNAVAILABLE",
            "database is not available or not migrated",
            true,
            correlation_id,
        )
    }

    /// `execution.dispatchPrompt`: one idempotent ACP dispatch for a Work Item.
    pub fn dispatch(&self, correlation_id: &str, params: &Value) -> Result<Value, DbCommandError> {
        let object = params.as_object().ok_or_else(|| {
            invalid(
                correlation_id,
                "execution.dispatchPrompt requires an object",
            )
        })?;
        const ALLOWED: [&str; 8] = [
            "work_item_id",
            "cli_id",
            "cli_path",
            "prompt",
            "cwd",
            "timeout_ms",
            "idempotency_key",
            "mode",
        ];
        if let Some(extra) = object.keys().find(|key| !ALLOWED.contains(&key.as_str())) {
            return Err(invalid(
                correlation_id,
                &format!("ExecutionDispatchRequest has an undeclared field: {extra}"),
            ));
        }
        let work_item_id = required_str(object, "work_item_id", correlation_id)?;
        let cli_id = required_str(object, "cli_id", correlation_id)?;
        let cli_path = required_str(object, "cli_path", correlation_id)?;
        let prompt = required_str(object, "prompt", correlation_id)?;
        let key = required_str(object, "idempotency_key", correlation_id)?;
        if [work_item_id, cli_id, cli_path, prompt, key]
            .iter()
            .any(|value| value.trim().is_empty())
        {
            return Err(invalid(
                correlation_id,
                "work_item_id, cli_id, cli_path, prompt and idempotency_key must be non-empty",
            ));
        }
        let cwd = match object.get("cwd") {
            Some(value) => PathBuf::from(
                value
                    .as_str()
                    .ok_or_else(|| invalid(correlation_id, "cwd must be a string"))?,
            ),
            None => std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")),
        };
        let timeout_ms = match object.get("timeout_ms") {
            Some(value) => value
                .as_i64()
                .ok_or_else(|| invalid(correlation_id, "timeout_ms must be an integer"))?,
            None => DEFAULT_TIMEOUT_MS as i64,
        };
        if !(1_000..=600_000).contains(&timeout_ms) {
            return Err(invalid(
                correlation_id,
                "timeout_ms must be in 1000..=600000",
            ));
        }
        // M1 D3 additive optional execution mode. Absent keeps the frozen
        // synchronous behavior; "async" persists the run and returns at once
        // while the ACP call runs on a background thread.
        let mode = match object.get("mode") {
            Some(value) => value
                .as_str()
                .ok_or_else(|| invalid(correlation_id, "mode must be a string"))?,
            None => "sync",
        };
        if mode != "sync" && mode != "async" {
            return Err(invalid(correlation_id, "mode must be sync or async"));
        }

        let Some(db) = self.open() else {
            return Err(self.unavailable(correlation_id));
        };

        // Idempotency covers what changes the outcome, not operational fields.
        let business = json!({
            "work_item_id": work_item_id,
            "cli_id": cli_id,
            "cli_path": cli_path,
            "prompt": prompt,
        });
        let hash = request_hash(business.clone());
        let scope = target_scope_for_path(&self.db_path);
        let scoped = scoped_idempotency_key("execution.dispatchPrompt", &scope, key);
        match read_idempotency_row(&db, &scoped) {
            Ok(Some(row)) => {
                if row.request_hash != hash {
                    return Err(DbCommandError::conflict(
                        "same idempotency_key was used with a different execution.dispatchPrompt request",
                        false,
                        correlation_id,
                    ));
                }
                if row.state == STATE_COMPLETED {
                    let Some(response) = row.response_json else {
                        return Err(DbCommandError::new(
                            "IPC_ERROR",
                            "completed dispatch has no stored result",
                            true,
                            correlation_id,
                        ));
                    };
                    return serde_json::from_str(response.as_str()).map_err(|error| {
                        DbCommandError::new(
                            "IPC_ERROR",
                            format!("stored dispatch result is unreadable: {error}"),
                            true,
                            correlation_id,
                        )
                    });
                }
                if row.state == STATE_FAILED {
                    return Err(DbCommandError::new(
                        "IPC_ERROR",
                        "same idempotency_key previously failed; use a new key to retry",
                        false,
                        correlation_id,
                    ));
                }
                if row.state == STATE_PROCESSING {
                    // M1 D3 async dispatch: while the background ACP call is
                    // in flight the accepted snapshot replays, never a second run.
                    if let Some(response) = row.response_json {
                        return serde_json::from_str(response.as_str()).map_err(|error| {
                            DbCommandError::new(
                                "IPC_ERROR",
                                format!("stored dispatch result is unreadable: {error}"),
                                true,
                                correlation_id,
                            )
                        });
                    }
                    return Err(DbCommandError::new(
                        "IPC_ERROR",
                        "same idempotency_key is still in progress",
                        true,
                        correlation_id,
                    ));
                }
            }
            Ok(None) => {}
            Err(error) => return Err(DbCommandError::from_db(error, correlation_id)),
        }
        if let Err(error) = begin_persistent(&db, &scoped, "execution.dispatchPrompt", &hash) {
            return Err(DbCommandError::from_db(error, correlation_id));
        }

        let stamp_ms = now_ms();
        let now = rfc3339_from_ms(stamp_ms);
        let salt = format!("{:016x}", stamp_ms ^ hash_salt(&self.instance_id));

        // Resolve the Work Item's real latest revision for the non-null FKs.
        let anchor = db
            .with(|connection| {
                let mut statement = connection
                    .prepare(
                        "SELECT wir.work_item_revision_id, wir.workflow_version_id, \
                                wir.team_version_id, wi.project_id \
                         FROM work_items wi \
                         JOIN work_item_revisions wir ON wir.work_item_id = wi.work_item_id \
                         WHERE wi.work_item_id = ?1 \
                         ORDER BY wir.revision_no DESC LIMIT 1",
                    )
                    .map_err(|error| {
                        DbError::sqlite(DbErrorCode::EventAppendFailed, "prepare anchor", error)
                    })?;
                let mut rows = statement.query([work_item_id]).map_err(|error| {
                    DbError::sqlite(DbErrorCode::EventReadFailed, "query anchor", error)
                })?;
                let Some(row) = rows.next().map_err(|error| {
                    DbError::sqlite(DbErrorCode::EventReadFailed, "read anchor", error)
                })?
                else {
                    return Ok(None);
                };
                Ok::<Option<(String, String, String, String)>, DbError>(Some((
                    row.get(0).map_err(|e| {
                        DbError::sqlite(DbErrorCode::EventReadFailed, "revision id", e)
                    })?,
                    row.get(1).map_err(|e| {
                        DbError::sqlite(DbErrorCode::EventReadFailed, "workflow version", e)
                    })?,
                    row.get(2).map_err(|e| {
                        DbError::sqlite(DbErrorCode::EventReadFailed, "team version", e)
                    })?,
                    row.get(3).map_err(|e| {
                        DbError::sqlite(DbErrorCode::EventReadFailed, "project id", e)
                    })?,
                )))
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        let Some((revision_id, workflow_version_id, team_version_id, project_id)) = anchor else {
            return Err(invalid(
                correlation_id,
                "work_item_id does not exist or has no revision",
            ));
        };

        // One transaction: allocate the next `run_no` for this Work Item, then
        // write the run row + its stream row. M1-D1: every dispatch is a new
        // round (run_no = 1, 2, ...) and earlier rounds stay untouched. The
        // run id includes run_no so two fast dispatches in the same
        // millisecond can never collide. No ACP call under the lock.
        let written = db.with_mut(|connection| {
            let tx = connection.transaction().map_err(|error| {
                DbError::sqlite(DbErrorCode::EventAppendFailed, "begin dispatch tx", error)
            })?;
            let run_no: i64 = tx
                .query_row(
                    "SELECT COALESCE(MAX(run_no), 0) + 1 FROM workflow_runs WHERE work_item_id = ?1",
                    [work_item_id],
                    |row| row.get(0),
                )
                .map_err(|error| {
                    DbError::sqlite(DbErrorCode::EventReadFailed, "query run_no", error)
                })?;
            let workflow_run_id = format!("run-m0-{salt}-{run_no}");
            // Deterministic stream id: the UI derives it from the frozen
            // `WorkflowRun.workflow_run_id` to read `executionLog.list` without
            // a new field on the frozen result schema.
            let stream_id = format!("workflow-run:{workflow_run_id}");
            tx.execute(
                "INSERT INTO workflow_runs \
                 (workflow_run_id, work_item_id, work_item_revision_id, workflow_version_id, \
                  team_version_id, state, run_no, created_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, 'created', ?6, ?7)",
                rusqlite::params![
                    workflow_run_id,
                    work_item_id,
                    revision_id,
                    workflow_version_id,
                    team_version_id,
                    run_no,
                    now.as_str()
                ],
            )
            .map_err(|error| {
                DbError::sqlite(DbErrorCode::EventAppendFailed, "insert workflow_run", error)
            })?;
            tx.execute(
                "INSERT INTO execution_streams \
                 (stream_id, project_id, stream_type, stream_key, work_item_id, workflow_run_id, \
                  next_seq, created_at, updated_at) \
                 VALUES (?1, ?2, 'workflow_run', ?3, ?4, ?5, 1, ?6, ?6)",
                rusqlite::params![
                    stream_id,
                    project_id,
                    stream_id,
                    work_item_id,
                    workflow_run_id,
                    now.as_str()
                ],
            )
            .map_err(|error| {
                DbError::sqlite(
                    DbErrorCode::EventAppendFailed,
                    "insert execution_stream",
                    error,
                )
            })?;
            tx.commit().map_err(|error| {
                DbError::sqlite(DbErrorCode::EventAppendFailed, "commit dispatch tx", error)
            })?;
            Ok::<(String, String, i64), DbError>((workflow_run_id, stream_id, run_no))
        });
        let (workflow_run_id, stream_id, run_no) = match written {
            Ok(values) => values,
            Err(error) => {
                let failure = json!({
                    "code": error.code().as_str(),
                    "message": error.to_string(),
                    "retryable": true,
                })
                .to_string();
                let _ = finish_persistent(
                    &db,
                    &scoped,
                    "execution.dispatchPrompt",
                    &hash,
                    &failure,
                    STATE_FAILED,
                );
                return Err(DbCommandError::from_db(error, correlation_id));
            }
        };

        append_event(
            &db,
            correlation_id,
            RUN_CREATED,
            RUN_AGGREGATE,
            &workflow_run_id,
            None,
            "created",
            json!({
                "workflow_run_id": workflow_run_id,
                "work_item_id": work_item_id,
            }),
        )?;
        transition_run(&db, correlation_id, &workflow_run_id, "created", "running")?;
        // M0 D8: a real dispatch advances the Work Item's board state
        // 待开始 -> 进行中 while the ACP call is in flight.
        set_work_item_status(&db, correlation_id, work_item_id, "running")?;

        if mode == "async" {
            let accepted = load_workflow_run_view(
                &db,
                correlation_id,
                &workflow_run_id,
                work_item_id,
                "running",
                run_no,
            )?;
            // Keep `processing` with the accepted snapshot so a duplicate
            // request while ACP is in flight replays this run instead of
            // starting a second one.
            if let Err(error) = finish_persistent(
                &db,
                &scoped,
                "execution.dispatchPrompt",
                &hash,
                &accepted.to_string(),
                STATE_PROCESSING,
            ) {
                return Err(DbCommandError::from_db(error, correlation_id));
            }
            let job = AsyncDispatchJob {
                db_path: self.db_path.clone(),
                acp: Arc::clone(&self.acp),
                correlation_id: correlation_id.to_string(),
                workflow_run_id: workflow_run_id.clone(),
                stream_id: stream_id.clone(),
                work_item_id: work_item_id.to_string(),
                project_id: project_id.clone(),
                cli_id: cli_id.to_string(),
                cli_path: cli_path.to_string(),
                prompt: prompt.to_string(),
                cwd: cwd.clone(),
                timeout_ms: timeout_ms as u64,
                run_no,
                scoped_key: scoped.clone(),
                hash: hash.clone(),
            };
            let spawned = thread::Builder::new()
                .name("maestro-acp-dispatch".to_string())
                .spawn(move || job.run());
            match spawned {
                Ok(_) => return Ok(accepted),
                Err(error) => {
                    return finish_dispatch_after_acp(
                        &db,
                        correlation_id,
                        &workflow_run_id,
                        &stream_id,
                        work_item_id,
                        &project_id,
                        cli_id,
                        cli_path,
                        prompt,
                        run_no,
                        &scoped,
                        &hash,
                        Err(AcpError::Io(format!(
                            "could not start background dispatch: {error}"
                        ))),
                    );
                }
            }
        }

        // The real ACP call. No database lock is held while the CLI runs.
        let acp_result = self
            .acp
            .run_prompt(Path::new(cli_path), &cwd, prompt, timeout_ms as u64);
        finish_dispatch_after_acp(
            &db,
            correlation_id,
            &workflow_run_id,
            &stream_id,
            work_item_id,
            &project_id,
            cli_id,
            cli_path,
            prompt,
            run_no,
            &scoped,
            &hash,
            acp_result,
        )
    }
}

fn transition_run(
    db: &Db,
    correlation_id: &str,
    workflow_run_id: &str,
    previous: &str,
    next: &str,
) -> Result<(), DbCommandError> {
    let now = rfc3339_from_ms(now_ms());
    let started = next == "running";
    let ended = next == "completed" || next == "failed";
    db.with_mut(|connection| {
        connection
            .execute(
                "UPDATE workflow_runs SET state = ?2, \
                     started_at = CASE WHEN ?3 THEN ?4 ELSE started_at END, \
                     ended_at = CASE WHEN ?5 THEN ?4 ELSE ended_at END \
                     WHERE workflow_run_id = ?1",
                rusqlite::params![workflow_run_id, next, started, now.as_str(), ended],
            )
            .map_err(|error| {
                DbError::sqlite(DbErrorCode::EventAppendFailed, "run transition", error)
            })
    })
    .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
    append_event(
        db,
        correlation_id,
        RUN_STATE_CHANGED,
        RUN_AGGREGATE,
        workflow_run_id,
        Some(previous),
        next,
        json!({
            "workflow_run_id": workflow_run_id,
            "previous_state": previous,
            "state": next,
        }),
    )
}

/// M1 D3: background ACP execution for `mode: "async"`.
///
/// The dispatch request has already persisted the run row (state `running`),
/// its created/running events, the board status and the `processing`
/// idempotency snapshot. This job owns everything it needs and opens its own
/// SQLite connection so the IPC command thread returns immediately.
struct AsyncDispatchJob {
    db_path: PathBuf,
    acp: Arc<dyn AcpRunner>,
    correlation_id: String,
    workflow_run_id: String,
    stream_id: String,
    work_item_id: String,
    project_id: String,
    cli_id: String,
    cli_path: String,
    prompt: String,
    cwd: PathBuf,
    timeout_ms: u64,
    run_no: i64,
    scoped_key: String,
    hash: String,
}

impl AsyncDispatchJob {
    fn run(self) {
        let acp_result = self.acp.run_prompt(
            Path::new(&self.cli_path),
            &self.cwd,
            &self.prompt,
            self.timeout_ms,
        );
        let Ok(db) = Db::open(&DbConfig::new(self.db_path.clone())) else {
            return;
        };
        let _ = finish_dispatch_after_acp(
            &db,
            &self.correlation_id,
            &self.workflow_run_id,
            &self.stream_id,
            &self.work_item_id,
            &self.project_id,
            &self.cli_id,
            &self.cli_path,
            &self.prompt,
            self.run_no,
            &self.scoped_key,
            &self.hash,
            acp_result,
        );
    }
}

/// Persist the terminal outcome of one ACP attempt: completion or failure
/// log, run state transition, board status, and the final idempotency row.
#[allow(clippy::too_many_arguments)]
fn finish_dispatch_after_acp(
    db: &Db,
    correlation_id: &str,
    workflow_run_id: &str,
    stream_id: &str,
    work_item_id: &str,
    project_id: &str,
    cli_id: &str,
    cli_path: &str,
    prompt: &str,
    run_no: i64,
    scoped: &str,
    hash: &str,
    acp_result: Result<AcpSessionResult, AcpError>,
) -> Result<Value, DbCommandError> {
    match acp_result {
        Ok(session) => {
            let payload = json!({
                "cli_id": cli_id,
                "cli_path": cli_path,
                "session_id": session.session_id,
                "stop_reason": session.stop_reason,
                "assistant_text": session.assistant_text,
                "error_message": session.error_message,
                "prompt": prompt,
                "transcript_events": session.transcript.len(),
            });
            append_log(
                db,
                stream_id,
                project_id,
                Some(work_item_id),
                Some(workflow_run_id),
                correlation_id,
                "acp.prompt.completed",
                &format!("ACP prompt completed: session={}", session.session_id),
                payload,
            )?;
            transition_run(db, correlation_id, workflow_run_id, "running", "completed")?;
            // M0 D8: a completed run advances the board state to 完成
            // (`accepted`); the operator can still switch it afterwards.
            set_work_item_status(db, correlation_id, work_item_id, "accepted")?;
            let response = load_workflow_run_view(
                db,
                correlation_id,
                workflow_run_id,
                work_item_id,
                "completed",
                run_no,
            )?;
            let response_text = response.to_string();
            if let Err(error) = finish_persistent(
                db,
                scoped,
                "execution.dispatchPrompt",
                hash,
                &response_text,
                STATE_COMPLETED,
            ) {
                return Err(DbCommandError::from_db(error, correlation_id));
            }
            Ok(response)
        }
        Err(error) => {
            let message = error.message();
            let _ = append_log(
                db,
                stream_id,
                project_id,
                Some(work_item_id),
                Some(workflow_run_id),
                correlation_id,
                "acp.prompt.failed",
                "ACP prompt failed",
                json!({"cli_id": cli_id, "error": message}),
            );
            let _ = transition_run(db, correlation_id, workflow_run_id, "running", "failed");
            // A failed dispatch leaves nothing in flight: return the Work
            // Item to 待开始 (`draft`) so the board stays truthful.
            let _ = set_work_item_status(db, correlation_id, work_item_id, "draft");
            let failure = json!({
                "code": "IPC_ERROR",
                "message": message,
                "retryable": true,
            })
            .to_string();
            let _ = finish_persistent(
                db,
                scoped,
                "execution.dispatchPrompt",
                hash,
                &failure,
                STATE_FAILED,
            );
            Err(DbCommandError::new(
                "IPC_ERROR",
                message,
                true,
                correlation_id,
            ))
        }
    }
}

impl DispatchRuntime {
    /// `workflowRun.list`: bounded read of the runs created by dispatch.
    pub fn list_runs(&self, correlation_id: &str, params: &Value) -> Result<Value, DbCommandError> {
        let object = params
            .as_object()
            .ok_or_else(|| invalid(correlation_id, "workflowRun.list requires an object"))?;
        for key in object.keys() {
            if !matches!(
                key.as_str(),
                "page_size" | "cursor" | "work_item_id" | "workflow_run_id"
            ) {
                return Err(invalid(
                    correlation_id,
                    &format!("ScopedListRequest has an undeclared field: {key}"),
                ));
            }
        }
        let mut page_size: i64 = 50;
        if let Some(value) = object.get("page_size") {
            let size = value
                .as_i64()
                .ok_or_else(|| invalid(correlation_id, "page_size must be an integer"))?;
            if !(1..=500).contains(&size) {
                return Err(invalid(correlation_id, "page_size must be in 1..=500"));
            }
            page_size = size.min(RUN_LIST_LIMIT);
        }
        if let Some(value) = object.get("cursor") {
            if !value.is_null() && !value.is_string() {
                return Err(invalid(correlation_id, "cursor must be a string or null"));
            }
        }
        let work_item_id = object
            .get("work_item_id")
            .and_then(Value::as_str)
            .map(ToString::to_string);
        let workflow_run_id = object
            .get("workflow_run_id")
            .and_then(Value::as_str)
            .map(ToString::to_string);

        let Some(db) = self.open() else {
            return Err(self.unavailable(correlation_id));
        };
        let rows = db
            .with(|connection| {
                let mut statement = connection
                    .prepare(
                        "SELECT workflow_run_id, work_item_id, state, run_no, started_at, ended_at \
                         FROM workflow_runs \
                         WHERE (?1 IS NULL OR work_item_id = ?1) \
                           AND (?2 IS NULL OR workflow_run_id = ?2) \
                         ORDER BY created_at DESC, run_no DESC, workflow_run_id DESC LIMIT ?3",
                    )
                    .map_err(|error| {
                        DbError::sqlite(DbErrorCode::EventReadFailed, "prepare runs", error)
                    })?;
                let mapped = statement
                    .query_map(
                        rusqlite::params![work_item_id, workflow_run_id, page_size],
                        |row| {
                            Ok((
                                row.get::<_, String>(0)?,
                                row.get::<_, String>(1)?,
                                row.get::<_, String>(2)?,
                                row.get::<_, i64>(3)?,
                                row.get::<_, Option<String>>(4)?,
                                row.get::<_, Option<String>>(5)?,
                            ))
                        },
                    )
                    .map_err(|error| {
                        DbError::sqlite(DbErrorCode::EventReadFailed, "query runs", error)
                    })?;
                let mut out = Vec::new();
                for row in mapped {
                    out.push(row.map_err(|error| {
                        DbError::sqlite(DbErrorCode::EventReadFailed, "read run row", error)
                    })?);
                }
                Ok::<Vec<(String, String, String, i64, Option<String>, Option<String>)>, DbError>(
                    out,
                )
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        let items: Vec<Value> = rows
            .iter()
            .map(|(id, item, state, run_no, started_at, ended_at)| {
                workflow_run_view(
                    id,
                    item,
                    state,
                    *run_no,
                    started_at.as_deref(),
                    ended_at.as_deref(),
                )
            })
            .collect();
        Ok(json!({"items": items, "next_cursor": Value::Null}))
    }

    /// `executionLog.list`: read the append-only invocation log for one stream.
    pub fn list_log(&self, correlation_id: &str, params: &Value) -> Result<Value, DbCommandError> {
        let object = params
            .as_object()
            .ok_or_else(|| invalid(correlation_id, "executionLog.list requires an object"))?;
        for key in object.keys() {
            if !matches!(key.as_str(), "stream_id" | "after_seq" | "limit") {
                return Err(invalid(
                    correlation_id,
                    &format!("ExecutionLogListRequest has an undeclared field: {key}"),
                ));
            }
        }
        let stream_id = object
            .get("stream_id")
            .and_then(Value::as_str)
            .ok_or_else(|| invalid(correlation_id, "stream_id must be a string"))?;
        if stream_id.is_empty() {
            return Err(invalid(correlation_id, "stream_id must not be empty"));
        }
        let after_seq = match object.get("after_seq") {
            Some(value) => {
                let seq = value
                    .as_i64()
                    .ok_or_else(|| invalid(correlation_id, "after_seq must be an integer"))?;
                if seq < 0 {
                    return Err(invalid(correlation_id, "after_seq must be >= 0"));
                }
                seq
            }
            None => 0,
        };
        let mut limit: i64 = 50;
        if let Some(value) = object.get("limit") {
            let parsed = value
                .as_i64()
                .ok_or_else(|| invalid(correlation_id, "limit must be an integer"))?;
            if !(1..=500).contains(&parsed) {
                return Err(invalid(correlation_id, "limit must be in 1..=500"));
            }
            limit = parsed.min(LOG_LIST_LIMIT);
        }

        let Some(db) = self.open() else {
            return Err(self.unavailable(correlation_id));
        };
        let rows = db
            .with(|connection| {
                let mut statement = connection
                    .prepare(
                        "SELECT record_id, stream_id, seq, schema_version, event_type, project_id, \
                                work_item_id, workflow_run_id, source, correlation_id, visibility, \
                                occurred_at, recorded_at, summary, payload_json, artifact_refs_json, \
                                redaction_state, content_hash, previous_hash \
                         FROM execution_log_records \
                         WHERE stream_id = ?1 AND seq > ?2 ORDER BY seq ASC LIMIT ?3",
                    )
                    .map_err(|error| {
                        DbError::sqlite(DbErrorCode::EventReadFailed, "prepare log", error)
                    })?;
                let mapped = statement
                    .query_map(rusqlite::params![stream_id, after_seq, limit], |row| {
                        Ok((
                            row.get::<_, String>(0)?,
                            row.get::<_, String>(1)?,
                            row.get::<_, i64>(2)?,
                            row.get::<_, i64>(3)?,
                            row.get::<_, String>(4)?,
                            row.get::<_, String>(5)?,
                            row.get::<_, Option<String>>(6)?,
                            row.get::<_, Option<String>>(7)?,
                            row.get::<_, String>(8)?,
                            row.get::<_, Option<String>>(9)?,
                            row.get::<_, String>(10)?,
                            row.get::<_, Option<String>>(11)?,
                            row.get::<_, String>(12)?,
                            row.get::<_, String>(13)?,
                            row.get::<_, String>(14)?,
                            row.get::<_, String>(15)?,
                            row.get::<_, String>(16)?,
                            row.get::<_, String>(17)?,
                            row.get::<_, Option<String>>(18)?,
                        ))
                    })
                    .map_err(|error| {
                        DbError::sqlite(DbErrorCode::EventReadFailed, "query log", error)
                    })?;
                let mut out = Vec::new();
                for row in mapped {
                    out.push(row.map_err(|error| {
                        DbError::sqlite(DbErrorCode::EventReadFailed, "read log row", error)
                    })?);
                }
                Ok::<Vec<LogRow>, DbError>(out)
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        let next_after_seq = if rows.len() as i64 == limit {
            rows.last().map(|row| row.2)
        } else {
            None
        };
        let items: Vec<Value> = rows.iter().map(log_view).collect();
        Ok(json!({"items": items, "next_after_seq": next_after_seq}))
    }
}

type LogRow = (
    String,
    String,
    i64,
    i64,
    String,
    String,
    Option<String>,
    Option<String>,
    String,
    Option<String>,
    String,
    Option<String>,
    String,
    String,
    String,
    String,
    String,
    String,
    Option<String>,
);

#[allow(clippy::type_complexity)]
fn log_view(row: &LogRow) -> Value {
    let (
        record_id,
        stream_id,
        seq,
        schema_version,
        event_type,
        project_id,
        work_item_id,
        workflow_run_id,
        source,
        correlation_id,
        visibility,
        occurred_at,
        recorded_at,
        summary,
        payload_text,
        artifact_refs_text,
        redaction_state,
        content_hash,
        previous_hash,
    ) = row;
    let payload: Value = serde_json::from_str(payload_text).unwrap_or_else(|_| json!({}));
    let artifact_refs: Value =
        serde_json::from_str(artifact_refs_text).unwrap_or_else(|_| json!([]));
    json!({
        "record_id": record_id,
        "stream_id": stream_id,
        "seq": seq,
        "schema_version": schema_version,
        "event_type": event_type,
        "project_id": project_id,
        "work_item_id": work_item_id,
        "workflow_run_id": workflow_run_id,
        "source": source,
        "correlation_id": correlation_id,
        "visibility": visibility,
        "occurred_at": occurred_at,
        "recorded_at": recorded_at,
        "summary": summary,
        "payload_json": payload,
        "artifact_refs": artifact_refs,
        "redaction_state": redaction_state,
        "content_hash": content_hash,
        "previous_hash": previous_hash,
    })
}

#[allow(clippy::too_many_arguments)]
/// M0 D8: update a Work Item's board status and append the frozen
/// `work_item.status.changed` event when the value really changes.
fn set_work_item_status(
    db: &Db,
    correlation_id: &str,
    work_item_id: &str,
    next: &str,
) -> Result<(), DbCommandError> {
    let current: String = db
        .with(|connection| {
            connection
                .query_row(
                    "SELECT status FROM work_items WHERE work_item_id = ?1",
                    [work_item_id],
                    |row| row.get(0),
                )
                .map_err(|error| {
                    DbError::sqlite(DbErrorCode::EventReadFailed, "read work item status", error)
                })
        })
        .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
    if current == next {
        return Ok(());
    }
    let now = rfc3339_from_ms(now_ms());
    db.with_mut(|connection| {
        connection
            .execute(
                "UPDATE work_items SET status = ?2, updated_at = ?3 WHERE work_item_id = ?1",
                rusqlite::params![work_item_id, next, now.as_str()],
            )
            .map_err(|error| {
                DbError::sqlite(
                    DbErrorCode::EventAppendFailed,
                    "update work item status",
                    error,
                )
            })
    })
    .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
    append_event(
        db,
        correlation_id,
        WORK_ITEM_STATUS_EVENT,
        WORK_ITEM_AGGREGATE,
        work_item_id,
        Some(&current),
        next,
        json!({
            "work_item_id": work_item_id,
            "previous_status": current,
            "status": next,
        }),
    )
}

#[allow(clippy::too_many_arguments)]
fn append_event(
    db: &Db,
    correlation_id: &str,
    event_type: &str,
    aggregate_type: &str,
    aggregate_id: &str,
    previous_state: Option<&str>,
    state: &str,
    payload: Value,
) -> Result<(), DbCommandError> {
    let now = rfc3339_from_ms(now_ms());
    let event = NewEvent {
        event_type: event_type.to_string(),
        aggregate_type: aggregate_type.to_string(),
        aggregate_id: aggregate_id.to_string(),
        source: EVENT_SOURCE.to_string(),
        correlation_id: Some(correlation_id.to_string()),
        causation_id: None,
        payload_json: payload.to_string(),
        occurred_at: now.clone(),
        recorded_at: now.clone(),
        canonical_preimage: rule::canonical_preimage(
            event_type,
            aggregate_type,
            aggregate_id,
            previous_state,
            state,
        ),
    };
    EventRepository::new(db)
        .append(&event)
        .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
    Ok(())
}

/// Append one hash-chained record to an execution stream and bump `next_seq`.
#[allow(clippy::too_many_arguments)]
fn append_log(
    db: &Db,
    stream_id: &str,
    project_id: &str,
    work_item_id: Option<&str>,
    workflow_run_id: Option<&str>,
    correlation_id: &str,
    event_type: &str,
    summary: &str,
    payload: Value,
) -> Result<Value, DbCommandError> {
    let now = rfc3339_from_ms(now_ms());
    let record_id = format!("log-{:016x}", now_ms() ^ hash_salt(stream_id));
    let payload_text = payload.to_string();
    let (seq, previous_hash) = db
        .with(|connection| {
            let next: i64 = connection
                .query_row(
                    "SELECT next_seq FROM execution_streams WHERE stream_id = ?1",
                    [stream_id],
                    |row| row.get(0),
                )
                .map_err(|error| {
                    DbError::sqlite(DbErrorCode::EventReadFailed, "stream next_seq", error)
                })?;
            let previous: Option<String> = connection
                .query_row(
                    "SELECT content_hash FROM execution_log_records \
                     WHERE stream_id = ?1 ORDER BY seq DESC LIMIT 1",
                    [stream_id],
                    |row| row.get(0),
                )
                .ok();
            Ok::<(i64, Option<String>), DbError>((next, previous))
        })
        .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
    let preimage = format!(
        "{record_id}|{stream_id}|{seq}|{event_type}|{payload_text}|{}",
        previous_hash.clone().unwrap_or_default()
    );
    let content_hash = format!("sha256:{}", sha256_hex(preimage.as_bytes()));
    let occurred_at = now.clone();
    let visibility = "work_item";
    db.with_mut(|connection| {
        let tx = connection.transaction().map_err(|error| {
            DbError::sqlite(DbErrorCode::EventAppendFailed, "begin log tx", error)
        })?;
        tx.execute(
            "INSERT INTO execution_log_records \
             (record_id, stream_id, seq, schema_version, event_type, project_id, work_item_id, \
              workflow_run_id, source, correlation_id, visibility, occurred_at, recorded_at, \
              summary, payload_json, artifact_refs_json, redaction_state, content_hash, previous_hash) \
             VALUES (?1, ?2, ?3, 1, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, '[]', 'not_required', ?15, ?16)",
            rusqlite::params![
                record_id,
                stream_id,
                seq,
                event_type,
                project_id,
                work_item_id,
                workflow_run_id,
                EVENT_SOURCE,
                correlation_id,
                visibility,
                occurred_at,
                now.as_str(),
                summary,
                payload_text,
                content_hash,
                previous_hash,
            ],
        )
        .map_err(|error| {
            DbError::sqlite(DbErrorCode::EventAppendFailed, "insert execution log", error)
        })?;
        tx.execute(
            "UPDATE execution_streams SET next_seq = ?2, updated_at = ?3 WHERE stream_id = ?1",
            rusqlite::params![stream_id, seq + 1, now.as_str()],
        )
        .map_err(|error| {
            DbError::sqlite(DbErrorCode::EventAppendFailed, "bump stream seq", error)
        })?;
        tx.commit().map_err(|error| {
            DbError::sqlite(DbErrorCode::EventAppendFailed, "commit log tx", error)
        })?;
        Ok::<(), DbError>(())
    })
    .map_err(|error| DbCommandError::from_db(error, correlation_id))?;

    append_event(
        db,
        correlation_id,
        LOG_APPENDED,
        LOG_AGGREGATE,
        &record_id,
        None,
        event_type,
        json!({
            "project_id": project_id,
            "aggregate_id": record_id,
            "occurred_at": occurred_at,
            "work_item_id": work_item_id,
        }),
    )?;
    Ok(json!({"record_id": record_id, "seq": seq, "content_hash": content_hash}))
}

/// M1 D4: `started_at` / `ended_at` are read from the persisted
/// `workflow_runs` row (nullable until the run starts / reaches a terminal
/// state); nothing is synthesized.
fn workflow_run_view(
    id: &str,
    work_item_id: &str,
    state: &str,
    run_no: i64,
    started_at: Option<&str>,
    ended_at: Option<&str>,
) -> Value {
    json!({
        "workflow_run_id": id,
        "work_item_id": work_item_id,
        "state": state,
        "run_no": run_no,
        "started_at": started_at,
        "ended_at": ended_at,
    })
}

/// Read one run row's persisted timing and build its view after a state
/// transition (accepted snapshot / completed response).
fn load_workflow_run_view(
    db: &Db,
    correlation_id: &str,
    id: &str,
    work_item_id: &str,
    state: &str,
    run_no: i64,
) -> Result<Value, DbCommandError> {
    let times = db
        .with(|connection| {
            connection
                .query_row(
                    "SELECT started_at, ended_at FROM workflow_runs WHERE workflow_run_id = ?1",
                    [id],
                    |row| {
                        Ok((
                            row.get::<_, Option<String>>(0)?,
                            row.get::<_, Option<String>>(1)?,
                        ))
                    },
                )
                .map_err(|error| {
                    DbError::sqlite(DbErrorCode::EventReadFailed, "read run timing", error)
                })
        })
        .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
    Ok(workflow_run_view(
        id,
        work_item_id,
        state,
        run_no,
        times.0.as_deref(),
        times.1.as_deref(),
    ))
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(64);
    for byte in digest {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

fn hash_salt(instance_id: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    instance_id.hash(&mut hasher);
    hasher.finish()
}

fn invalid(correlation_id: &str, message: &str) -> DbCommandError {
    DbCommandError::invalid(message, correlation_id)
}

fn required_str<'a>(
    object: &'a serde_json::Map<String, Value>,
    key: &str,
    correlation_id: &str,
) -> Result<&'a str, DbCommandError> {
    object
        .get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| invalid(correlation_id, &format!("{key} must be a string")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::acp::{AcpError, AcpSessionResult};
    use std::path::Path;
    use std::sync::Mutex;

    struct ScriptedAcp {
        result: Mutex<Option<AcpSessionResult>>,
        seen: Mutex<Vec<(String, String)>>,
    }

    impl ScriptedAcp {
        fn ok(session_id: &str, text: &str) -> Self {
            Self {
                result: Mutex::new(Some(AcpSessionResult {
                    session_id: session_id.to_string(),
                    assistant_text: text.to_string(),
                    stop_reason: Some("end_turn".to_string()),
                    error_message: None,
                    protocol_version: Some(1),
                    transcript: vec![json!({"method": "session/update"})],
                })),
                seen: Mutex::new(Vec::new()),
            }
        }
    }

    impl AcpRunner for ScriptedAcp {
        fn run_prompt(
            &self,
            cli_path: &Path,
            _cwd: &Path,
            prompt: &str,
            _timeout_ms: u64,
        ) -> Result<AcpSessionResult, AcpError> {
            self.seen
                .lock()
                .expect("seen")
                .push((cli_path.to_string_lossy().to_string(), prompt.to_string()));
            Ok(self
                .result
                .lock()
                .expect("result")
                .clone()
                .expect("scripted result"))
        }
    }

    fn migrated_db() -> (PathBuf, Db) {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let seq = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "maestro-d6-dispatch-{}-{}-{}",
            std::process::id(),
            now_ms(),
            seq
        ));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        let path = dir.join("maestro.db");
        let db = Db::open(&DbConfig::new(path.clone())).expect("open db");
        // The desktop db runtime owns migrations; here we apply the frozen SQL
        // snapshot directly so this unit test uses the real schema.
        let sql = include_str!("../../../contracts/schema.sql");
        db.with_mut(|connection| {
            connection.execute_batch(sql).map_err(|error| {
                DbError::sqlite(DbErrorCode::MigrationFailed, "apply schema snapshot", error)
            })
        })
        .expect("apply schema");
        (dir, db)
    }

    fn seed_work_item(db: &Db) -> String {
        let now = rfc3339_from_ms(now_ms());
        let work_item_id = "wi-d6-seed";
        let revision_id = "wr-d6-seed";
        db.with_mut(|connection| {
            let tx = connection.transaction().expect("tx");
            tx.execute(
                "INSERT OR IGNORE INTO projects (project_id, name, workspace_root, created_at, updated_at) \
                 VALUES ('project-m0','M0','/',?1,?1)",
                [now.as_str()],
            ).expect("project");
            tx.execute(
                "INSERT OR IGNORE INTO workflow_definitions (workflow_id, name, created_at, updated_at) \
                 VALUES ('wf-m0-skeleton','wf',?1,?1)",
                [now.as_str()],
            ).expect("wf def");
            tx.execute(
                "INSERT OR IGNORE INTO workflow_versions (workflow_version_id, workflow_id, version_no, created_at) \
                 VALUES ('wv-m0-skeleton','wf-m0-skeleton',1,?1)",
                [now.as_str()],
            ).expect("wf version");
            tx.execute(
                "INSERT OR IGNORE INTO team_definitions (team_id, name, created_at, updated_at) \
                 VALUES ('team-m0-skeleton','team',?1,?1)",
                [now.as_str()],
            ).expect("team def");
            tx.execute(
                "INSERT OR IGNORE INTO team_versions (team_version_id, team_id, version_no, created_at) \
                 VALUES ('tv-m0-skeleton','team-m0-skeleton',1,?1)",
                [now.as_str()],
            ).expect("team version");
            tx.execute(
                "INSERT INTO work_items (work_item_id, project_id, title, status, current_revision_no, priority, created_at, updated_at) \
                 VALUES (?1,'project-m0','D6 seed','draft',1,'normal',?2,?2)",
                rusqlite::params![work_item_id, now.as_str()],
            ).expect("work item");
            tx.execute(
                "INSERT INTO work_item_revisions (work_item_revision_id, work_item_id, revision_no, title, description, \
                 workflow_version_id, team_version_id, workflow_snapshot_json, team_snapshot_json, executor_plan_json, created_at) \
                 VALUES (?1,?2,1,'D6 seed','d6','wv-m0-skeleton','tv-m0-skeleton','{}','{}','{}',?3)",
                rusqlite::params![revision_id, work_item_id, now.as_str()],
            ).expect("revision");
            tx.commit().expect("commit");
            Ok::<(), DbError>(())
        })
        .expect("seed");
        work_item_id.to_string()
    }

    #[test]
    fn d6_dispatch_persists_a_run_an_execution_log_and_events() {
        let (dir, db) = migrated_db();
        let work_item_id = seed_work_item(&db);
        drop(db);
        let runner = Arc::new(ScriptedAcp::ok("sess-d6-test", "hello from ACP"));
        let runtime =
            DispatchRuntime::with_runner(dir.join("maestro.db"), "inst-d6".to_string(), runner);

        let params = json!({
            "work_item_id": work_item_id,
            "cli_id": "cli-buddycn",
            "cli_path": r"D:\bin\buddycn.cmd",
            "prompt": "say hello",
            "idempotency_key": "op-d6-dispatch-1",
        });
        let first = runtime.dispatch("cid-d6-1", &params).expect("dispatch");
        assert_eq!(first["state"], "completed");
        assert_eq!(first["run_no"], 1);
        assert_eq!(first["work_item_id"], work_item_id);
        let run_id = first["workflow_run_id"]
            .as_str()
            .expect("run id")
            .to_string();

        // Same key + same request is a replay: no second run.
        let replay = runtime.dispatch("cid-d6-2", &params).expect("replay");
        assert_eq!(replay["workflow_run_id"], run_id);

        let runs = runtime
            .list_runs("cid-d6-3", &json!({"work_item_id": work_item_id}))
            .expect("list runs");
        assert_eq!(runs["items"].as_array().map(Vec::len), Some(1));
        assert_eq!(runs["items"][0]["state"], "completed");

        // Read the real stream id from the DB and verify the log record.
        let db = Db::open(&DbConfig::new(dir.join("maestro.db"))).expect("reopen");
        let stream_id: String = db
            .with(|connection| {
                connection
                    .query_row(
                        "SELECT stream_id FROM execution_streams WHERE workflow_run_id = ?1",
                        [run_id.as_str()],
                        |row| row.get(0),
                    )
                    .map_err(|error| {
                        DbError::sqlite(DbErrorCode::EventReadFailed, "stream id", error)
                    })
            })
            .expect("stream id");
        drop(db);
        let log = runtime
            .list_log("cid-d6-5", &json!({"stream_id": stream_id, "limit": 10}))
            .expect("list log");
        let items = log["items"].as_array().expect("items");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0]["event_type"], "acp.prompt.completed");
        assert_eq!(items[0]["schema_version"], 1);
        assert_eq!(items[0]["payload_json"]["session_id"], "sess-d6-test");
        assert!(items[0]["content_hash"]
            .as_str()
            .expect("hash")
            .starts_with("sha256:"));

        // M0 D8: the successful dispatch advanced the Work Item draft -> accepted.
        let db_status = Db::open(&DbConfig::new(dir.join("maestro.db")))
            .expect("reopen")
            .with(|connection| {
                connection
                    .query_row(
                        "SELECT status FROM work_items WHERE work_item_id = ?1",
                        [work_item_id.as_str()],
                        |row| row.get::<_, String>(0),
                    )
                    .map_err(|error| {
                        DbError::sqlite(DbErrorCode::EventReadFailed, "read status", error)
                    })
            })
            .expect("work item status");
        assert_eq!(db_status, "accepted");
        let event_types: Vec<String> = Db::open(&DbConfig::new(dir.join("maestro.db")))
            .expect("reopen")
            .with(|connection| {
                let mut statement = connection
                    .prepare("SELECT event_type FROM events WHERE event_type = 'work_item.status.changed' ORDER BY cursor ASC")
                    .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "prepare", e))?;
                let rows = statement
                    .query_map([], |row| row.get::<_, String>(0))
                    .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "query", e))?;
                let mut out = Vec::new();
                for row in rows {
                    out.push(row.map_err(|e| {
                        DbError::sqlite(DbErrorCode::EventReadFailed, "row", e)
                    })?);
                }
                Ok::<Vec<String>, DbError>(out)
            })
            .expect("status events");
        assert_eq!(
            event_types.len(),
            2,
            "dispatch auto-advanced draft -> running -> accepted"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    struct PromptEchoAcp;

    impl AcpRunner for PromptEchoAcp {
        fn run_prompt(
            &self,
            _cli_path: &Path,
            _cwd: &Path,
            prompt: &str,
            _timeout_ms: u64,
        ) -> Result<AcpSessionResult, AcpError> {
            Ok(AcpSessionResult {
                session_id: format!("sess-{prompt}"),
                assistant_text: format!("echo:{prompt}"),
                stop_reason: Some("end_turn".to_string()),
                error_message: None,
                protocol_version: Some(1),
                transcript: vec![json!({"method": "session/update"})],
            })
        }
    }

    #[test]
    fn m1_d1_second_dispatch_increments_run_no_and_keeps_history() {
        let (dir, db) = migrated_db();
        let work_item_id = seed_work_item(&db);
        drop(db);
        let runtime = DispatchRuntime::with_runner(
            dir.join("maestro.db"),
            "inst-m1-d1".to_string(),
            Arc::new(PromptEchoAcp),
        );
        let dispatch = |key: &str, prompt: &str| {
            runtime
                .dispatch(
                    &format!("cid-{key}"),
                    &json!({
                        "work_item_id": work_item_id,
                        "cli_id": "cli-buddycn",
                        "cli_path": "buddycn",
                        "prompt": prompt,
                        "idempotency_key": key,
                    }),
                )
                .expect("dispatch")
        };
        let round1 = dispatch("op-m1-d1-1", "round one");
        assert_eq!(round1["run_no"], 1);
        assert_eq!(round1["state"], "completed");
        let round2 = dispatch("op-m1-d1-2", "round two");
        assert_eq!(round2["run_no"], 2);
        assert_eq!(round2["state"], "completed");
        let run1_id = round1["workflow_run_id"]
            .as_str()
            .expect("run1")
            .to_string();
        let run2_id = round2["workflow_run_id"]
            .as_str()
            .expect("run2")
            .to_string();
        assert_ne!(run1_id, run2_id, "each round gets its own run id");

        // The newest round comes first and both rounds are listed.
        let runs = runtime
            .list_runs("cid-m1-list", &json!({"work_item_id": work_item_id}))
            .expect("list runs");
        let items = runs["items"].as_array().expect("items");
        assert_eq!(items.len(), 2);
        assert_eq!(items[0]["workflow_run_id"], run2_id);
        assert_eq!(items[0]["run_no"], 2);
        assert_eq!(items[0]["state"], "completed");
        assert_eq!(items[1]["workflow_run_id"], run1_id);
        assert_eq!(items[1]["run_no"], 1);
        assert_eq!(items[1]["state"], "completed");

        // Every round keeps its own stream and completion log payload.
        let db = Db::open(&DbConfig::new(dir.join("maestro.db"))).expect("reopen");
        let streams: Vec<(String, i64)> = db
            .with(|connection| {
                let mut statement = connection
                    .prepare(
                        "SELECT workflow_run_id, run_no FROM workflow_runs \
                         WHERE work_item_id = ?1 ORDER BY run_no ASC",
                    )
                    .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "prepare", e))?;
                let rows = statement
                    .query_map([work_item_id.as_str()], |row| {
                        Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
                    })
                    .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "query", e))?;
                let mut out = Vec::new();
                for row in rows {
                    out.push(
                        row.map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "row", e))?,
                    );
                }
                Ok::<Vec<(String, i64)>, DbError>(out)
            })
            .expect("db rows");
        drop(db);
        assert_eq!(streams, vec![(run1_id.clone(), 1), (run2_id.clone(), 2)]);
        for (run_id, prompt) in [(&run1_id, "round one"), (&run2_id, "round two")] {
            let log = runtime
                .list_log(
                    "cid-m1-log",
                    &json!({"stream_id": format!("workflow-run:{run_id}"), "limit": 10}),
                )
                .expect("list log");
            let entries = log["items"].as_array().expect("log items");
            assert_eq!(entries.len(), 1);
            assert_eq!(entries[0]["event_type"], "acp.prompt.completed");
            assert_eq!(entries[0]["payload_json"]["prompt"], prompt);
            assert_eq!(
                entries[0]["payload_json"]["session_id"],
                format!("sess-{prompt}")
            );
            assert_eq!(
                entries[0]["payload_json"]["assistant_text"],
                format!("echo:{prompt}")
            );
        }

        // Both rounds were recorded on the Work Item status timeline and it
        // ends accepted after the second completed dispatch.
        let (status, events): (String, Vec<String>) =
            Db::open(&DbConfig::new(dir.join("maestro.db")))
                .expect("reopen")
                .with(|connection| {
                    let status = connection
                        .query_row(
                            "SELECT status FROM work_items WHERE work_item_id = ?1",
                            [work_item_id.as_str()],
                            |row| row.get::<_, String>(0),
                        )
                        .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "status", e))?;
                    let mut statement = connection
                        .prepare(
                            "SELECT payload_json FROM events \
                         WHERE event_type = 'work_item.status.changed' ORDER BY cursor",
                        )
                        .map_err(|e| {
                            DbError::sqlite(DbErrorCode::EventReadFailed, "prep events", e)
                        })?;
                    let rows = statement
                        .query_map([], |row| row.get::<_, String>(0))
                        .map_err(|e| {
                            DbError::sqlite(DbErrorCode::EventReadFailed, "q events", e)
                        })?;
                    let mut events = Vec::new();
                    for row in rows {
                        events.push(row.map_err(|e| {
                            DbError::sqlite(DbErrorCode::EventReadFailed, "r events", e)
                        })?);
                    }
                    Ok::<(String, Vec<String>), DbError>((status, events))
                })
                .expect("status readback");
        assert_eq!(status, "accepted");
        // Event ids are derived from (type, aggregate, prev, state), so an
        // identical (running -> accepted) pair on the same Work Item collapses
        // onto the first round's committed fact. Per-round history lives on
        // distinct workflow_run aggregates (asserted below), never lost.
        assert_eq!(
            events.len(),
            3,
            "draft->running, running->accepted, accepted->running: {events:?}"
        );
        let completed_runs = Db::open(&DbConfig::new(dir.join("maestro.db")))
            .expect("reopen")
            .with(|connection| {
                let mut statement = connection
                    .prepare(
                        "SELECT aggregate_id, payload_json FROM events \
                         WHERE event_type = 'workflow.run.state.changed' \
                           AND payload_json LIKE '%\"state\":\"completed\"%' \
                         ORDER BY cursor",
                    )
                    .map_err(|e| {
                        DbError::sqlite(DbErrorCode::EventReadFailed, "prep completed", e)
                    })?;
                let rows = statement
                    .query_map([], |row| {
                        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
                    })
                    .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "q completed", e))?;
                let mut out = Vec::new();
                for row in rows {
                    out.push(row.map_err(|e| {
                        DbError::sqlite(DbErrorCode::EventReadFailed, "r completed", e)
                    })?);
                }
                Ok::<Vec<(String, String)>, DbError>(out)
            })
            .expect("completed events");
        assert_eq!(completed_runs.len(), 2);
        assert!(completed_runs.iter().any(|(id, _)| id == &run1_id));
        assert!(completed_runs.iter().any(|(id, _)| id == &run2_id));

        let _ = std::fs::remove_dir_all(&dir);
    }

    struct FailThenSucceedAcp {
        calls: Mutex<usize>,
    }

    impl AcpRunner for FailThenSucceedAcp {
        fn run_prompt(
            &self,
            _cli_path: &Path,
            _cwd: &Path,
            prompt: &str,
            _timeout_ms: u64,
        ) -> Result<AcpSessionResult, AcpError> {
            let mut calls = self.calls.lock().expect("calls");
            *calls += 1;
            if *calls == 1 {
                return Err(AcpError::Timeout { timeout_ms: 3_000 });
            }
            Ok(AcpSessionResult {
                session_id: "sess-m1-d2-retry".to_string(),
                assistant_text: format!("retry-ok:{prompt}"),
                stop_reason: Some("end_turn".to_string()),
                error_message: None,
                protocol_version: Some(1),
                transcript: vec![json!({"method": "session/update"})],
            })
        }
    }

    #[test]
    fn m1_d2_failed_dispatch_is_terminal_and_retry_with_new_key_succeeds() {
        let (dir, db) = migrated_db();
        let work_item_id = seed_work_item(&db);
        drop(db);
        let runtime = DispatchRuntime::with_runner(
            dir.join("maestro.db"),
            "inst-m1-d2".to_string(),
            Arc::new(FailThenSucceedAcp {
                calls: Mutex::new(0),
            }),
        );
        let failed = runtime
            .dispatch(
                "cid-m1-d2-fail",
                &json!({
                    "work_item_id": work_item_id,
                    "cli_id": "cli-broken",
                    "cli_path": "broken-acp",
                    "prompt": "try once",
                    "timeout_ms": 3000,
                    "idempotency_key": "op-m1-d2-fail",
                }),
            )
            .expect_err("first dispatch must fail");
        assert_eq!(failed.code, "IPC_ERROR");
        assert!(
            failed.message.contains("timed out after 3000ms"),
            "readable timeout message: {}",
            failed.message
        );

        // Replaying the failed key does not create a second run or dirty data;
        // it reports that a new key is required to retry.
        let replay = runtime
            .dispatch(
                "cid-m1-d2-replay",
                &json!({
                    "work_item_id": work_item_id,
                    "cli_id": "cli-broken",
                    "cli_path": "broken-acp",
                    "prompt": "try once",
                    "timeout_ms": 3000,
                    "idempotency_key": "op-m1-d2-fail",
                }),
            )
            .expect_err("failed key replay must not re-run");
        assert!(replay
            .message
            .contains("same idempotency_key previously failed"));

        let db = Db::open(&DbConfig::new(dir.join("maestro.db"))).expect("reopen");
        #[allow(clippy::type_complexity)]
        let snapshot = |db: &Db| -> (String, Vec<(String, String, i64)>, Vec<(String, String)>) {
            db.with(|connection| {
                let status: String = connection
                    .query_row(
                        "SELECT status FROM work_items WHERE work_item_id = ?1",
                        [work_item_id.as_str()],
                        |row| row.get(0),
                    )
                    .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "d2 status", e))?;
                let mut runs_stmt = connection
                    .prepare(
                        "SELECT workflow_run_id, state, run_no FROM workflow_runs \
                         WHERE work_item_id = ?1 ORDER BY run_no",
                    )
                    .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "d2 runs", e))?;
                let runs = runs_stmt
                    .query_map([work_item_id.as_str()], |row| {
                        Ok((row.get(0)?, row.get(1)?, row.get(2)?))
                    })
                    .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "d2 q runs", e))?
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "d2 r runs", e))?;
                let mut logs_stmt = connection
                    .prepare(
                        "SELECT event_type, payload_json FROM execution_log_records \
                         WHERE work_item_id = ?1 ORDER BY recorded_at, seq",
                    )
                    .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "d2 logs", e))?;
                let logs = logs_stmt
                    .query_map([work_item_id.as_str()], |row| {
                        Ok((row.get(0)?, row.get(1)?))
                    })
                    .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "d2 q logs", e))?
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "d2 r logs", e))?;
                Ok::<_, DbError>((status, runs, logs))
            })
            .expect("snapshot readback")
        };

        let (status, runs, logs) = snapshot(&db);
        assert_eq!(status, "draft", "failure falls the board back to 待开始");
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].1, "failed");
        assert_eq!(runs[0].2, 1);
        let failed_run_id = runs[0].0.clone();
        assert_eq!(logs.len(), 1);
        assert_eq!(logs[0].0, "acp.prompt.failed");
        let failed_payload: Value = serde_json::from_str(&logs[0].1).expect("failed payload");
        assert!(failed_payload["error"]
            .as_str()
            .expect("error text")
            .contains("timed out after 3000ms"));
        drop(db);

        // A fresh idempotency key retries cleanly as round 2 and succeeds.
        let retried = runtime
            .dispatch(
                "cid-m1-d2-retry",
                &json!({
                    "work_item_id": work_item_id,
                    "cli_id": "cli-buddycn",
                    "cli_path": "buddycn",
                    "prompt": "try again",
                    "timeout_ms": 3000,
                    "idempotency_key": "op-m1-d2-retry",
                }),
            )
            .expect("retry with a new key succeeds");
        assert_eq!(retried["state"], "completed");
        assert_eq!(retried["run_no"], 2);
        let retry_run_id = retried["workflow_run_id"]
            .as_str()
            .expect("run id")
            .to_string();
        assert_ne!(retry_run_id, failed_run_id);

        let db = Db::open(&DbConfig::new(dir.join("maestro.db"))).expect("reopen");
        let (status, runs, logs) = snapshot(&db);
        assert_eq!(status, "accepted");
        assert_eq!(runs.len(), 2, "failed round stays in history");
        assert_eq!(runs[0], (failed_run_id, "failed".to_string(), 1));
        assert_eq!(runs[1], (retry_run_id, "completed".to_string(), 2));
        assert_eq!(logs.len(), 2);
        let failed_log = logs
            .iter()
            .find(|(event_type, _)| event_type == "acp.prompt.failed")
            .expect("failed log kept");
        let failed_kept: Value = serde_json::from_str(&failed_log.1).expect("failed kept payload");
        assert!(failed_kept["error"]
            .as_str()
            .expect("failed error")
            .contains("timed out after 3000ms"));
        let completed_log = logs
            .iter()
            .find(|(event_type, _)| event_type == "acp.prompt.completed")
            .expect("completed log appended");
        let completed_payload: Value =
            serde_json::from_str(&completed_log.1).expect("completed payload");
        assert_eq!(completed_payload["prompt"], "try again");
        assert!(completed_payload["assistant_text"]
            .as_str()
            .expect("assistant text")
            .contains("retry-ok:try again"));
        drop(db);
        let _ = std::fs::remove_dir_all(&dir);
    }

    struct SlowEchoAcp {
        delay_ms: u64,
        calls: std::sync::atomic::AtomicUsize,
    }

    impl AcpRunner for SlowEchoAcp {
        fn run_prompt(
            &self,
            _cli_path: &Path,
            _cwd: &Path,
            prompt: &str,
            _timeout_ms: u64,
        ) -> Result<AcpSessionResult, AcpError> {
            use std::sync::atomic::Ordering;
            self.calls.fetch_add(1, Ordering::SeqCst);
            std::thread::sleep(std::time::Duration::from_millis(self.delay_ms));
            Ok(AcpSessionResult {
                session_id: format!("sess-slow-{prompt}"),
                assistant_text: format!("slow-ok:{prompt}"),
                stop_reason: Some("end_turn".to_string()),
                error_message: None,
                protocol_version: Some(1),
                transcript: vec![json!({"method": "session/update"})],
            })
        }
    }

    #[test]
    fn m1_d3_async_dispatch_returns_immediately_and_reads_stay_responsive() {
        use std::sync::atomic::Ordering;
        use std::time::{Duration, Instant};
        let (dir, db) = migrated_db();
        let work_item_id = seed_work_item(&db);
        drop(db);
        let runner = Arc::new(SlowEchoAcp {
            delay_ms: 1_500,
            calls: std::sync::atomic::AtomicUsize::new(0),
        });
        let runtime = DispatchRuntime::with_runner(
            dir.join("maestro.db"),
            "inst-m1-d3".to_string(),
            Arc::clone(&runner) as Arc<dyn AcpRunner>,
        );
        let params = json!({
            "work_item_id": work_item_id,
            "cli_id": "cli-buddycn",
            "cli_path": "buddycn",
            "prompt": "long task",
            "timeout_ms": 5000,
            "mode": "async",
            "idempotency_key": "op-m1-d3-async",
        });

        let started = Instant::now();
        let accepted = runtime
            .dispatch("cid-m1-d3-start", &params)
            .expect("async dispatch accepted");
        let dispatch_elapsed = started.elapsed();
        assert!(
            dispatch_elapsed < Duration::from_millis(800),
            "async dispatch must return before the ACP call ends: {dispatch_elapsed:?}"
        );
        assert_eq!(accepted["state"], "running");
        assert_eq!(accepted["run_no"], 1);
        assert!(
            accepted["started_at"].is_string(),
            "M1-D4: accepted run must carry its persisted started_at"
        );
        assert!(
            accepted["ended_at"].is_null(),
            "M1-D4: a running run has no ended_at yet"
        );
        let started_at = accepted["started_at"]
            .as_str()
            .expect("started_at")
            .to_string();
        let run_id = accepted["workflow_run_id"]
            .as_str()
            .expect("run id")
            .to_string();

        // Other IPC read handlers still answer while ACP is in flight.
        let read_started = Instant::now();
        let runs = runtime
            .list_runs("cid-m1-d3-list", &json!({"work_item_id": work_item_id}))
            .expect("list runs during ACP");
        let read_elapsed = read_started.elapsed();
        assert!(
            read_elapsed < Duration::from_millis(1000),
            "workflowRun.list blocked during ACP: {read_elapsed:?}"
        );
        assert_eq!(runs["items"][0]["state"], "running");
        let logs = runtime
            .list_log(
                "cid-m1-d3-log-running",
                &json!({"stream_id": format!("workflow-run:{run_id}")}),
            )
            .expect("list log during ACP");
        assert_eq!(logs["items"].as_array().expect("items").len(), 0);

        // Same key while in flight replays the accepted snapshot, no second run.
        let duplicate = runtime
            .dispatch("cid-m1-d3-dup", &params)
            .expect("in-flight replay");
        assert_eq!(duplicate, accepted);
        assert_eq!(runner.calls.load(Ordering::SeqCst), 1);

        let deadline = Instant::now() + Duration::from_secs(8);
        let mut state = String::new();
        while Instant::now() < deadline {
            let page = runtime
                .list_runs("cid-m1-d3-poll", &json!({"work_item_id": work_item_id}))
                .expect("poll");
            state = page["items"][0]["state"].as_str().unwrap_or("").to_string();
            if state == "completed" || state == "failed" {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        assert_eq!(state, "completed", "background ACP must reach completed");
        let logs = runtime
            .list_log(
                "cid-m1-d3-log",
                &json!({"stream_id": format!("workflow-run:{run_id}")}),
            )
            .expect("completed log");
        let items = logs["items"].as_array().expect("items");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0]["event_type"], "acp.prompt.completed");
        assert!(items[0]["payload_json"]["assistant_text"]
            .as_str()
            .expect("assistant text")
            .contains("slow-ok:long task"));

        // Completed replay returns the terminal response for the same run.
        let replayed = runtime
            .dispatch("cid-m1-d3-replay", &params)
            .expect("completed replay");
        assert_eq!(replayed["workflow_run_id"], run_id);
        assert_eq!(replayed["state"], "completed");
        assert_eq!(replayed["started_at"], started_at);
        assert!(
            replayed["ended_at"].is_string(),
            "M1-D4: completed run carries persisted ended_at"
        );
        let finished = runtime
            .list_runs("cid-m1-d3-times", &json!({"work_item_id": work_item_id}))
            .expect("list completed timing");
        assert_eq!(finished["items"][0]["started_at"], started_at);
        assert_eq!(finished["items"][0]["ended_at"], replayed["ended_at"]);
        assert!(
            finished["items"][0]["ended_at"].as_str().unwrap()
                >= finished["items"][0]["started_at"].as_str().unwrap(),
            "M1-D4: ended_at must not precede started_at"
        );

        let db = Db::open(&DbConfig::new(dir.join("maestro.db"))).expect("reopen");
        let status: String = db
            .with(|connection| {
                connection
                    .query_row(
                        "SELECT status FROM work_items WHERE work_item_id = ?1",
                        [work_item_id.as_str()],
                        |row| row.get(0),
                    )
                    .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "status", e))
            })
            .expect("status");
        assert_eq!(status, "accepted");
        let run_count: i64 = db
            .with(|connection| {
                connection
                    .query_row(
                        "SELECT COUNT(*) FROM workflow_runs WHERE work_item_id = ?1",
                        [work_item_id.as_str()],
                        |row| row.get(0),
                    )
                    .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "count", e))
            })
            .expect("run count");
        assert_eq!(run_count, 1);
        drop(db);
        let _ = std::fs::remove_dir_all(&dir);
    }

    struct SlowFailThenSucceedAcp {
        calls: std::sync::atomic::AtomicUsize,
    }

    impl AcpRunner for SlowFailThenSucceedAcp {
        fn run_prompt(
            &self,
            _cli_path: &Path,
            _cwd: &Path,
            prompt: &str,
            _timeout_ms: u64,
        ) -> Result<AcpSessionResult, AcpError> {
            use std::sync::atomic::Ordering;
            let call = self.calls.fetch_add(1, Ordering::SeqCst);
            std::thread::sleep(std::time::Duration::from_millis(200));
            if call == 0 {
                return Err(AcpError::Timeout { timeout_ms: 2_500 });
            }
            Ok(AcpSessionResult {
                session_id: "sess-m1-d3-retry".to_string(),
                assistant_text: format!("async-retry-ok:{prompt}"),
                stop_reason: Some("end_turn".to_string()),
                error_message: None,
                protocol_version: Some(1),
                transcript: vec![json!({"method": "session/update"})],
            })
        }
    }

    #[test]
    fn m1_d3_async_failure_is_terminal_and_retry_with_new_key_succeeds() {
        use std::time::{Duration, Instant};
        let (dir, db) = migrated_db();
        let work_item_id = seed_work_item(&db);
        drop(db);
        let runtime = DispatchRuntime::with_runner(
            dir.join("maestro.db"),
            "inst-m1-d3-fail".to_string(),
            Arc::new(SlowFailThenSucceedAcp {
                calls: std::sync::atomic::AtomicUsize::new(0),
            }),
        );
        let failed_params = json!({
            "work_item_id": work_item_id,
            "cli_id": "cli-broken",
            "cli_path": "broken-acp",
            "prompt": "try slow",
            "timeout_ms": 2500,
            "mode": "async",
            "idempotency_key": "op-m1-d3-fail",
        });
        let accepted = runtime
            .dispatch("cid-m1-d3-fail-start", &failed_params)
            .expect("async accept");
        assert_eq!(accepted["state"], "running");
        let failed_run_id = accepted["workflow_run_id"]
            .as_str()
            .expect("run id")
            .to_string();

        let deadline = Instant::now() + Duration::from_secs(8);
        let mut state = String::new();
        while Instant::now() < deadline {
            let page = runtime
                .list_runs(
                    "cid-m1-d3-fail-poll",
                    &json!({"work_item_id": work_item_id}),
                )
                .expect("poll");
            state = page["items"][0]["state"].as_str().unwrap_or("").to_string();
            if state == "failed" || state == "completed" {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        assert_eq!(state, "failed");
        let logs = runtime
            .list_log(
                "cid-m1-d3-fail-log",
                &json!({"stream_id": format!("workflow-run:{failed_run_id}")}),
            )
            .expect("failed log");
        let items = logs["items"].as_array().expect("items");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0]["event_type"], "acp.prompt.failed");
        assert!(items[0]["payload_json"]["error"]
            .as_str()
            .expect("error")
            .contains("timed out after 2500ms"));

        let replay = runtime
            .dispatch("cid-m1-d3-fail-replay", &failed_params)
            .expect_err("failed key replay must not re-run");
        assert!(replay
            .message
            .contains("same idempotency_key previously failed"));

        let retry_params = json!({
            "work_item_id": work_item_id,
            "cli_id": "cli-buddycn",
            "cli_path": "buddycn",
            "prompt": "try slow again",
            "timeout_ms": 2500,
            "mode": "async",
            "idempotency_key": "op-m1-d3-retry",
        });
        let retry_accepted = runtime
            .dispatch("cid-m1-d3-retry-start", &retry_params)
            .expect("async retry accept");
        assert_eq!(retry_accepted["state"], "running");
        assert_eq!(retry_accepted["run_no"], 2);
        let retry_run_id = retry_accepted["workflow_run_id"]
            .as_str()
            .expect("retry id")
            .to_string();
        assert_ne!(retry_run_id, failed_run_id);

        let deadline = Instant::now() + Duration::from_secs(8);
        let mut retry_state = String::new();
        while Instant::now() < deadline {
            let page = runtime
                .list_runs(
                    "cid-m1-d3-retry-poll",
                    &json!({"work_item_id": work_item_id}),
                )
                .expect("retry poll");
            retry_state = page["items"][0]["state"].as_str().unwrap_or("").to_string();
            if retry_state == "failed" || retry_state == "completed" {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        assert_eq!(retry_state, "completed");

        let db = Db::open(&DbConfig::new(dir.join("maestro.db"))).expect("reopen");
        let status: String = db
            .with(|connection| {
                connection
                    .query_row(
                        "SELECT status FROM work_items WHERE work_item_id = ?1",
                        [work_item_id.as_str()],
                        |row| row.get(0),
                    )
                    .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "status", e))
            })
            .expect("status");
        assert_eq!(status, "accepted");
        let runs: Vec<(String, String, i64)> = db
            .with(|connection| {
                let mut statement = connection
                    .prepare(
                        "SELECT workflow_run_id, state, run_no FROM workflow_runs \
                         WHERE work_item_id = ?1 ORDER BY run_no",
                    )
                    .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "prep runs", e))?;
                let rows = statement
                    .query_map([work_item_id.as_str()], |row| {
                        Ok((row.get(0)?, row.get(1)?, row.get(2)?))
                    })
                    .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "q runs", e))?;
                let mut out = Vec::new();
                for row in rows {
                    out.push(
                        row.map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "r", e))?,
                    );
                }
                Ok::<_, DbError>(out)
            })
            .expect("runs");
        assert_eq!(
            runs,
            vec![
                (failed_run_id, "failed".to_string(), 1),
                (retry_run_id, "completed".to_string(), 2)
            ]
        );
        drop(db);
        let _ = std::fs::remove_dir_all(&dir);
    }

    struct FailingAcp;

    impl AcpRunner for FailingAcp {
        fn run_prompt(
            &self,
            _cli_path: &Path,
            _cwd: &Path,
            _prompt: &str,
            _timeout_ms: u64,
        ) -> Result<AcpSessionResult, AcpError> {
            Err(AcpError::Timeout {
                timeout_ms: 120_000,
            })
        }
    }

    #[test]
    fn d8_a_failed_dispatch_returns_the_work_item_to_draft() {
        let (dir, db) = migrated_db();
        let work_item_id = seed_work_item(&db);
        drop(db);
        let runtime = DispatchRuntime::with_runner(
            dir.join("maestro.db"),
            "inst-d8".to_string(),
            Arc::new(FailingAcp),
        );
        let error = runtime
            .dispatch(
                "cid-d8-fail",
                &json!({
                    "work_item_id": work_item_id,
                    "cli_id": "cli-buddycn",
                    "cli_path": "buddycn",
                    "prompt": "x",
                    "idempotency_key": "op-d8-fail",
                }),
            )
            .expect_err("a failing ACP must fail the dispatch");
        assert_eq!(error.code, "IPC_ERROR");
        let db_status = Db::open(&DbConfig::new(dir.join("maestro.db")))
            .expect("reopen")
            .with(|connection| {
                connection
                    .query_row(
                        "SELECT status FROM work_items WHERE work_item_id = ?1",
                        [work_item_id.as_str()],
                        |row| row.get::<_, String>(0),
                    )
                    .map_err(|error| {
                        DbError::sqlite(DbErrorCode::EventReadFailed, "read status", error)
                    })
            })
            .expect("work item status");
        assert_eq!(db_status, "draft");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn d6_dispatch_rejects_unknown_work_item() {
        let (dir, db) = migrated_db();
        drop(db);
        let runtime = DispatchRuntime::with_runner(
            dir.join("maestro.db"),
            "inst-d6".to_string(),
            Arc::new(ScriptedAcp::ok("sess", "x")),
        );
        let error = runtime
            .dispatch(
                "cid-d6-bad",
                &json!({
                    "work_item_id": "wi-missing",
                    "cli_id": "cli",
                    "cli_path": "buddycn",
                    "prompt": "x",
                    "idempotency_key": "op-d6-bad",
                }),
            )
            .expect_err("missing work item must fail");
        assert_eq!(error.code, "IPC_INVALID_ARGUMENT");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
