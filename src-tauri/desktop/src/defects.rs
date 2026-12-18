//! M3 D3 QA defect + bounded rework runtime.
//!
//! Connects declared-and-frozen `defect.*` and `rework.*` commands
//! (contracts/commands.yaml 1.7.0) to existing tables (`defects`,
//! `rework_cycles`, `node_tasks`, `workflow_runs`, `events`) — no migration,
//! DDL or contract change. Rework cycle progress is driven by a bounded state
//! machine; optimistic concurrency uses a version derived from persisted
//! `rework.cycle.state.changed` events (initial version 1).

use std::path::PathBuf;

use maestro_application::events as rule;
use maestro_infrastructure::sqlite::{
    Db, DbConfig, DbError, DbErrorCode, EventRepository, NewEvent,
};
use rusqlite::OptionalExtension;
use serde_json::{json, Value};

use crate::db::{
    begin_persistent, finish_persistent, read_idempotency_row, request_hash,
    scoped_idempotency_key, target_scope_for_path, DbCommandError, STATE_COMPLETED, STATE_FAILED,
};
use crate::runtime::{now_ms, rfc3339_from_ms};

const EVENT_SOURCE: &str = "maestro-daemon";
const LIST_LIMIT: i64 = 100;

const SEVERITIES: [&str; 5] = ["blocker", "critical", "major", "minor", "trivial"];
const DEFECT_STATUSES: [&str; 8] = [
    "open",
    "triaged",
    "in_rework",
    "retesting",
    "closed",
    "accepted_risk",
    "rejected",
    "escalated",
];
const REWORK_STATES: [&str; 11] = [
    "opened",
    "assigned",
    "fixing",
    "fix_review",
    "qa_pending",
    "retesting",
    "reopened",
    "closed",
    "escalated",
    "accepted_risk",
    "cancelled",
];

const DEFECT_COLUMNS: &str = "defect_id, work_item_id, qa_node_task_id, qa_attempt_id, \
     target_development_task_id, title, description, severity, status, reproduction_steps_json, \
     expected_result, actual_result, test_commit_hash, evidence_artifact_ids_json, created_at, \
     updated_at, closed_at";

const REWORK_SELECT: &str = "SELECT c.rework_cycle_id, c.defect_id, c.workflow_run_id, \
     c.development_task_id, c.round_no, c.execution_node_task_id, c.fix_attempt_id, \
     c.fix_commit_hash, c.qa_retest_node_task_id, c.qa_retest_attempt_id, \
     c.qa_retest_commit_hash, c.state, c.resolution_note, c.created_at, c.updated_at, \
     c.closed_at, 1 + (SELECT COUNT(*) FROM events e WHERE e.aggregate_type = 'rework_cycle' \
     AND e.aggregate_id = c.rework_cycle_id AND e.event_type = 'rework.cycle.state.changed') \
     FROM rework_cycles c ";

/// Defect + rework command access for one daemon instance.
pub struct DefectRuntime {
    db_path: PathBuf,
    instance_id: String,
}

impl DefectRuntime {
    pub fn new(db_path: PathBuf, instance_id: String) -> Self {
        Self {
            db_path,
            instance_id,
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

    // ------------------------------------------------------------------
    // defect.create / get / list / triage
    // ------------------------------------------------------------------
    pub fn defect_create(
        &self,
        correlation_id: &str,
        params: &Value,
    ) -> Result<Value, DbCommandError> {
        const ALLOWED: [&str; 10] = [
            "qa_node_task_id",
            "qa_attempt_id",
            "target_development_task_id",
            "title",
            "description",
            "severity",
            "test_commit_hash",
            "reproduction_steps",
            "evidence_artifact_ids",
            "idempotency_key",
        ];
        let object = params
            .as_object()
            .ok_or_else(|| invalid(correlation_id, "defect.create requires an object"))?;
        if let Some(extra) = object.keys().find(|key| !ALLOWED.contains(&key.as_str())) {
            return Err(invalid(
                correlation_id,
                &format!("DefectCreate has an undeclared field: {extra}"),
            ));
        }
        let qa_node_task_id = required_str(object, "qa_node_task_id", correlation_id)?
            .trim()
            .to_string();
        let title = required_str(object, "title", correlation_id)?
            .trim()
            .to_string();
        let description = required_str(object, "description", correlation_id)?
            .trim()
            .to_string();
        let severity = required_str(object, "severity", correlation_id)?.to_string();
        let test_commit_hash = required_str(object, "test_commit_hash", correlation_id)?
            .trim()
            .to_string();
        let key = required_str(object, "idempotency_key", correlation_id)?;
        if qa_node_task_id.is_empty()
            || title.is_empty()
            || description.is_empty()
            || test_commit_hash.is_empty()
            || key.trim().is_empty()
        {
            return Err(invalid(
                correlation_id,
                "qa_node_task_id, title, description, test_commit_hash and idempotency_key must be non-empty",
            ));
        }
        if !SEVERITIES.contains(&severity.as_str()) {
            return Err(invalid(
                correlation_id,
                "severity must be one of blocker | critical | major | minor | trivial",
            ));
        }
        let qa_attempt_id =
            optional_str(object, "qa_attempt_id", correlation_id)?.map(str::to_string);
        let target_development_task_id =
            optional_str(object, "target_development_task_id", correlation_id)?.map(str::to_string);
        if qa_attempt_id
            .as_deref()
            .is_some_and(|value| value.trim().is_empty())
        {
            return Err(invalid(correlation_id, "qa_attempt_id must not be empty"));
        }
        if target_development_task_id
            .as_deref()
            .is_some_and(|value| value.trim().is_empty())
        {
            return Err(invalid(
                correlation_id,
                "target_development_task_id must not be empty",
            ));
        }
        let reproduction_steps = optional_array(object, "reproduction_steps", correlation_id)?;
        let evidence_artifact_ids =
            optional_array(object, "evidence_artifact_ids", correlation_id)?;

        let Some(db) = self.open() else {
            return Err(self.unavailable(correlation_id));
        };
        let scope = target_scope_for_path(&self.db_path);
        let scoped = scoped_idempotency_key("defect.create", &scope, key);
        let hash = request_hash(json!({
            "qa_node_task_id": qa_node_task_id,
            "qa_attempt_id": qa_attempt_id,
            "target_development_task_id": target_development_task_id,
            "title": title,
            "description": description,
            "severity": severity,
            "test_commit_hash": test_commit_hash,
            "reproduction_steps": reproduction_steps,
            "evidence_artifact_ids": evidence_artifact_ids,
        }));
        if let Some(stored) = check_replay(&db, &scoped, &hash, "defect.create", correlation_id)? {
            return Ok(stored);
        }

        let work_item_id = db
            .with(|connection| {
                connection
                    .query_row(
                        "SELECT r.work_item_id FROM node_tasks n \
                         JOIN workflow_runs r ON r.workflow_run_id = n.workflow_run_id \
                         WHERE n.node_task_id = ?1 AND n.task_kind = 'workflow_node'",
                        [qa_node_task_id.as_str()],
                        |row| row.get::<_, String>(0),
                    )
                    .optional()
                    .map_err(read_db_error)
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        let Some(work_item_id) = work_item_id else {
            return Err(invalid(
                correlation_id,
                "qa_node_task_id does not exist as a workflow_node task",
            ));
        };
        if let Some(attempt_id) = qa_attempt_id.as_deref() {
            let found = db
                .with(|connection| {
                    connection
                        .query_row(
                            "SELECT 1 FROM attempts WHERE attempt_id = ?1 AND node_task_id = ?2",
                            rusqlite::params![attempt_id, qa_node_task_id],
                            |_| Ok(()),
                        )
                        .optional()
                        .map_err(read_db_error)
                })
                .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
            if found.is_none() {
                return Err(invalid(
                    correlation_id,
                    "qa_attempt_id does not belong to qa_node_task_id",
                ));
            }
        }
        if let Some(dev_task_id) = target_development_task_id.as_deref() {
            let found = db
                .with(|connection| {
                    connection
                        .query_row(
                            "SELECT 1 FROM development_tasks \
                             WHERE development_task_id = ?1 AND work_item_id = ?2",
                            rusqlite::params![dev_task_id, work_item_id],
                            |_| Ok(()),
                        )
                        .optional()
                        .map_err(read_db_error)
                })
                .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
            if found.is_none() {
                return Err(invalid(
                    correlation_id,
                    "target_development_task_id does not belong to the defect work item",
                ));
            }
        }

        let now = rfc3339_from_ms(now_ms());
        let defect_id = format!("df-{}", salt_for(&self.instance_id, &scoped));
        let steps_json = reproduction_steps.to_string();
        let evidence_json = evidence_artifact_ids.to_string();
        if let Err(error) = begin_persistent(&db, &scoped, "defect.create", &hash) {
            return Err(DbCommandError::from_db(error, correlation_id));
        }
        let written = db.with_mut(|connection| {
            let tx = connection.transaction().map_err(|error| {
                DbError::sqlite(DbErrorCode::EventAppendFailed, "begin defect tx", error)
            })?;
            tx.execute(
                "INSERT INTO defects (defect_id, work_item_id, qa_node_task_id, qa_attempt_id, \
                 target_development_task_id, title, description, severity, status, \
                 reproduction_steps_json, expected_result, actual_result, test_commit_hash, \
                 evidence_artifact_ids_json, created_at, updated_at, closed_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 'open', ?9, NULL, NULL, ?10, ?11, ?12, ?12, NULL)",
                rusqlite::params![
                    defect_id,
                    work_item_id,
                    qa_node_task_id,
                    qa_attempt_id,
                    target_development_task_id,
                    title,
                    description,
                    severity,
                    steps_json,
                    test_commit_hash,
                    evidence_json,
                    now.as_str()
                ],
            )
            .map_err(|error| DbError::sqlite(DbErrorCode::EventAppendFailed, "insert defect", error))?;
            tx.commit().map_err(|error| {
                DbError::sqlite(DbErrorCode::EventAppendFailed, "commit defect tx", error)
            })?;
            Ok::<(), DbError>(())
        });
        if let Err(error) = written {
            let _ = finish_persistent(
                &db,
                &scoped,
                "defect.create",
                &hash,
                &error.to_string(),
                STATE_FAILED,
            );
            return Err(DbCommandError::from_db(error, correlation_id));
        }
        append_event(
            &db,
            "defect.created",
            "defect",
            &defect_id,
            json!({
                "defect_id": defect_id,
                "qa_node_task_id": qa_node_task_id,
                "target_development_task_id": target_development_task_id,
            }),
            None,
            "open",
            &now,
            correlation_id,
        )?;
        let response = load_defect(&db, &defect_id)
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?
            .ok_or_else(|| {
                DbCommandError::new(
                    "IPC_ERROR",
                    "created defect could not be read back",
                    true,
                    correlation_id,
                )
            })?;
        finish_persistent(
            &db,
            &scoped,
            "defect.create",
            &hash,
            &response.to_string(),
            STATE_COMPLETED,
        )
        .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        Ok(response)
    }

    pub fn defect_get(
        &self,
        correlation_id: &str,
        params: &Value,
    ) -> Result<Value, DbCommandError> {
        let id = id_param(correlation_id, params, "defect.get")?;
        let Some(db) = self.open() else {
            return Err(self.unavailable(correlation_id));
        };
        let view = load_defect(&db, &id)
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        view.ok_or_else(|| invalid(correlation_id, "defect id does not exist"))
    }

    pub fn defect_list(
        &self,
        correlation_id: &str,
        params: &Value,
    ) -> Result<Value, DbCommandError> {
        const ALLOWED: [&str; 3] = ["work_item_id", "status", "severity"];
        let object = params
            .as_object()
            .ok_or_else(|| invalid(correlation_id, "defect.list requires an object"))?;
        if let Some(extra) = object.keys().find(|key| !ALLOWED.contains(&key.as_str())) {
            return Err(invalid(
                correlation_id,
                &format!("DefectListRequest has an undeclared field: {extra}"),
            ));
        }
        let work_item_id = optional_scoped_filter(object, "work_item_id", correlation_id)?;
        let status = optional_scoped_filter(object, "status", correlation_id)?;
        let severity = optional_scoped_filter(object, "severity", correlation_id)?;
        if let Some(status) = status.as_deref() {
            if !DEFECT_STATUSES.contains(&status) {
                return Err(invalid(
                    correlation_id,
                    "status is not a declared defect status",
                ));
            }
        }
        if let Some(severity) = severity.as_deref() {
            if !SEVERITIES.contains(&severity) {
                return Err(invalid(
                    correlation_id,
                    "severity is not a declared severity",
                ));
            }
        }
        let Some(db) = self.open() else {
            return Err(self.unavailable(correlation_id));
        };
        let items = db
            .with(|connection| {
                let sql = format!(
                    "SELECT {DEFECT_COLUMNS} FROM defects \
                     WHERE (?1 IS NULL OR work_item_id = ?1) \
                       AND (?2 IS NULL OR status = ?2) \
                       AND (?3 IS NULL OR severity = ?3) \
                     ORDER BY created_at DESC, defect_id DESC LIMIT ?4"
                );
                let mut statement = connection.prepare(&sql).map_err(read_db_error)?;
                let rows = statement
                    .query_map(
                        rusqlite::params![work_item_id, status, severity, LIST_LIMIT],
                        defect_view_from_row,
                    )
                    .map_err(read_db_error)?;
                rows.collect::<Result<Vec<_>, _>>().map_err(read_db_error)
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        Ok(json!({ "items": items }))
    }

    pub fn defect_triage(
        &self,
        correlation_id: &str,
        params: &Value,
    ) -> Result<Value, DbCommandError> {
        const ALLOWED: [&str; 3] = ["defect_id", "target_development_task_id", "idempotency_key"];
        let object = params
            .as_object()
            .ok_or_else(|| invalid(correlation_id, "defect.triage requires an object"))?;
        if let Some(extra) = object.keys().find(|key| !ALLOWED.contains(&key.as_str())) {
            return Err(invalid(
                correlation_id,
                &format!("DefectTriage has an undeclared field: {extra}"),
            ));
        }
        let defect_id = required_str(object, "defect_id", correlation_id)?
            .trim()
            .to_string();
        let target_development_task_id =
            required_str(object, "target_development_task_id", correlation_id)?
                .trim()
                .to_string();
        let key = required_str(object, "idempotency_key", correlation_id)?;
        if defect_id.is_empty() || target_development_task_id.is_empty() || key.trim().is_empty() {
            return Err(invalid(
                correlation_id,
                "defect_id, target_development_task_id and idempotency_key must be non-empty",
            ));
        }
        let Some(db) = self.open() else {
            return Err(self.unavailable(correlation_id));
        };
        let scope = target_scope_for_path(&self.db_path);
        let scoped = scoped_idempotency_key("defect.triage", &scope, key);
        let hash = request_hash(json!({
            "defect_id": defect_id,
            "target_development_task_id": target_development_task_id,
        }));
        if let Some(stored) = check_replay(&db, &scoped, &hash, "defect.triage", correlation_id)? {
            return Ok(stored);
        }
        let current = load_defect(&db, &defect_id)
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        let Some(mut view) = current else {
            return Err(invalid(correlation_id, "defect_id does not exist"));
        };
        let status = view["status"].as_str().unwrap_or_default().to_string();
        if status != "open" {
            return Err(conflict(
                correlation_id,
                &format!("defect is {status}; only open defects can be triaged"),
            ));
        }
        let work_item_id = view["work_item_id"]
            .as_str()
            .unwrap_or_default()
            .to_string();
        let found = db
            .with(|connection| {
                connection
                    .query_row(
                        "SELECT 1 FROM development_tasks \
                         WHERE development_task_id = ?1 AND work_item_id = ?2",
                        rusqlite::params![target_development_task_id, work_item_id],
                        |_| Ok(()),
                    )
                    .optional()
                    .map_err(read_db_error)
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        if found.is_none() {
            return Err(invalid(
                correlation_id,
                "target_development_task_id does not belong to the defect work item",
            ));
        }
        let now = rfc3339_from_ms(now_ms());
        if let Err(error) = begin_persistent(&db, &scoped, "defect.triage", &hash) {
            return Err(DbCommandError::from_db(error, correlation_id));
        }
        let updated = db.with_mut(|connection| {
            let tx = connection.transaction().map_err(|error| {
                DbError::sqlite(
                    DbErrorCode::EventAppendFailed,
                    "begin defect triage tx",
                    error,
                )
            })?;
            let count = tx
                .execute(
                    "UPDATE defects SET status = 'triaged', target_development_task_id = ?1, \
                     updated_at = ?2 WHERE defect_id = ?3 AND status = 'open'",
                    rusqlite::params![target_development_task_id, now.as_str(), defect_id],
                )
                .map_err(|error| {
                    DbError::sqlite(DbErrorCode::EventAppendFailed, "triage defect", error)
                })?;
            tx.commit().map_err(|error| {
                DbError::sqlite(
                    DbErrorCode::EventAppendFailed,
                    "commit defect triage tx",
                    error,
                )
            })?;
            Ok::<usize, DbError>(count)
        });
        let affected = match updated {
            Ok(count) => count,
            Err(error) => {
                let _ = finish_persistent(
                    &db,
                    &scoped,
                    "defect.triage",
                    &hash,
                    &error.to_string(),
                    STATE_FAILED,
                );
                return Err(DbCommandError::from_db(error, correlation_id));
            }
        };
        if affected != 1 {
            let message = format!("defect state changed concurrently (was {status})");
            let _ = finish_persistent(&db, &scoped, "defect.triage", &hash, &message, STATE_FAILED);
            return Err(conflict(correlation_id, &message));
        }
        append_event(
            &db,
            "defect.state.changed",
            "defect",
            &defect_id,
            json!({
                "defect_id": defect_id,
                "previous_state": "open",
                "state": "triaged",
            }),
            Some("open"),
            "triaged",
            &now,
            correlation_id,
        )?;
        if let Some(object) = view.as_object_mut() {
            object.insert("status".to_string(), json!("triaged"));
            object.insert(
                "target_development_task_id".to_string(),
                json!(target_development_task_id),
            );
            object.insert("updated_at".to_string(), json!(now));
        }
        finish_persistent(
            &db,
            &scoped,
            "defect.triage",
            &hash,
            &view.to_string(),
            STATE_COMPLETED,
        )
        .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        Ok(view)
    }

    // ------------------------------------------------------------------
    // rework.createCycle / get / list / transition
    // ------------------------------------------------------------------
    pub fn rework_create_cycle(
        &self,
        correlation_id: &str,
        params: &Value,
    ) -> Result<Value, DbCommandError> {
        const ALLOWED: [&str; 3] = ["defect_id", "development_task_id", "idempotency_key"];
        let object = params
            .as_object()
            .ok_or_else(|| invalid(correlation_id, "rework.createCycle requires an object"))?;
        if let Some(extra) = object.keys().find(|key| !ALLOWED.contains(&key.as_str())) {
            return Err(invalid(
                correlation_id,
                &format!("ReworkCreate has an undeclared field: {extra}"),
            ));
        }
        let defect_id = required_str(object, "defect_id", correlation_id)?
            .trim()
            .to_string();
        let development_task_id = required_str(object, "development_task_id", correlation_id)?
            .trim()
            .to_string();
        let key = required_str(object, "idempotency_key", correlation_id)?;
        if defect_id.is_empty() || development_task_id.is_empty() || key.trim().is_empty() {
            return Err(invalid(
                correlation_id,
                "defect_id, development_task_id and idempotency_key must be non-empty",
            ));
        }
        let Some(db) = self.open() else {
            return Err(self.unavailable(correlation_id));
        };
        let scope = target_scope_for_path(&self.db_path);
        let scoped = scoped_idempotency_key("rework.createCycle", &scope, key);
        let hash = request_hash(json!({
            "defect_id": defect_id,
            "development_task_id": development_task_id,
        }));
        if let Some(stored) =
            check_replay(&db, &scoped, &hash, "rework.createCycle", correlation_id)?
        {
            return Ok(stored);
        }

        // Defect + QA workflow node scope.
        let defect_info = db
            .with(|connection| {
                connection
                    .query_row(
                        "SELECT d.work_item_id, d.status, d.target_development_task_id, \
                         d.qa_node_task_id, r.workflow_run_id, r.work_item_revision_id, \
                         r.workflow_version_id \
                         FROM defects d \
                         JOIN node_tasks q ON q.node_task_id = d.qa_node_task_id \
                         JOIN workflow_runs r ON r.workflow_run_id = q.workflow_run_id \
                         WHERE d.defect_id = ?1 AND q.task_kind = 'workflow_node'",
                        [defect_id.as_str()],
                        |row| {
                            Ok((
                                row.get::<_, String>(0)?,
                                row.get::<_, String>(1)?,
                                row.get::<_, Option<String>>(2)?,
                                row.get::<_, String>(3)?,
                                row.get::<_, String>(4)?,
                                row.get::<_, String>(5)?,
                                row.get::<_, String>(6)?,
                            ))
                        },
                    )
                    .optional()
                    .map_err(read_db_error)
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        let Some((
            work_item_id,
            defect_status,
            defect_target,
            qa_node_task_id,
            workflow_run_id,
            run_work_item_revision_id,
            _workflow_version_id,
        )) = defect_info
        else {
            return Err(invalid(correlation_id, "defect_id does not exist"));
        };
        if defect_status != "triaged" {
            return Err(conflict(
                correlation_id,
                &format!("defect is {defect_status}; only triaged defects can start rework"),
            ));
        }
        if defect_target.as_deref() != Some(development_task_id.as_str()) {
            return Err(invalid(
                correlation_id,
                "development_task_id does not match the triaged target development task",
            ));
        }
        let dev_task = db
            .with(|connection| {
                connection
                    .query_row(
                        "SELECT d.work_item_id, (SELECT dr.development_task_revision_id \
                         FROM development_task_revisions dr \
                         WHERE dr.development_task_id = d.development_task_id \
                           AND dr.work_item_revision_id = ?2 \
                         ORDER BY dr.revision_no DESC LIMIT 1) \
                         FROM development_tasks d WHERE d.development_task_id = ?1",
                        rusqlite::params![development_task_id, run_work_item_revision_id],
                        |row| Ok((row.get::<_, String>(0)?, row.get::<_, Option<String>>(1)?)),
                    )
                    .optional()
                    .map_err(read_db_error)
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        let Some((dev_work_item_id, dev_revision_id)) = dev_task else {
            return Err(invalid(
                correlation_id,
                "development_task_id does not exist",
            ));
        };
        if dev_work_item_id != work_item_id {
            return Err(invalid(
                correlation_id,
                "development_task_id does not belong to the defect work item",
            ));
        }
        let Some(dev_revision_id) = dev_revision_id else {
            return Err(invalid(
                correlation_id,
                "development task has no revision in the defect workflow run revision",
            ));
        };
        let existing_node = db
            .with(|connection| {
                connection
                    .query_row(
                        "SELECT node_task_id FROM node_tasks \
                         WHERE workflow_run_id = ?1 AND task_kind = 'development_task' \
                           AND development_task_id = ?2 \
                         ORDER BY generation_no DESC, node_task_id DESC LIMIT 1",
                        rusqlite::params![workflow_run_id, development_task_id],
                        |row| row.get::<_, String>(0),
                    )
                    .optional()
                    .map_err(read_db_error)
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        let existing_active = db
            .with(|connection| {
                connection
                    .query_row(
                        "SELECT state FROM rework_cycles WHERE defect_id = ?1 \
                         AND state IN ('opened','assigned','fixing','fix_review','qa_pending',\
                         'retesting','reopened','escalated') LIMIT 1",
                        [defect_id.as_str()],
                        |row| row.get::<_, String>(0),
                    )
                    .optional()
                    .map_err(read_db_error)
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        if let Some(state) = existing_active {
            return Err(conflict(
                correlation_id,
                &format!("defect already has an active rework cycle ({state})"),
            ));
        }

        let now = rfc3339_from_ms(now_ms());
        let salt = salt_for(&self.instance_id, &scoped);
        let rework_cycle_id = format!("rw-{salt}");
        let provision_node_id = existing_node
            .clone()
            .unwrap_or_else(|| format!("nt-{development_task_id}-r1"));
        let need_provision = existing_node.is_none();
        if let Err(error) = begin_persistent(&db, &scoped, "rework.createCycle", &hash) {
            return Err(DbCommandError::from_db(error, correlation_id));
        }
        let written = db.with_mut(|connection| {
            let tx = connection.transaction().map_err(|error| {
                DbError::sqlite(DbErrorCode::EventAppendFailed, "begin rework tx", error)
            })?;
            if need_provision {
                let generation_no: i64 = tx
                    .query_row(
                        "SELECT COALESCE(MAX(generation_no), 0) + 1 FROM node_tasks \
                         WHERE workflow_run_id = ?1 AND task_kind = 'development_task' \
                           AND development_task_id = ?2",
                        rusqlite::params![workflow_run_id, development_task_id],
                        |row| row.get(0),
                    )
                    .map_err(|error| {
                        DbError::sqlite(DbErrorCode::EventAppendFailed, "rework node generation", error)
                    })?;
                let title: String = tx
                    .query_row(
                        "SELECT title FROM development_tasks WHERE development_task_id = ?1",
                        [development_task_id.as_str()],
                        |row| row.get(0),
                    )
                    .map_err(|error| {
                        DbError::sqlite(DbErrorCode::EventAppendFailed, "rework node title", error)
                    })?;
                tx.execute(
                    "INSERT INTO node_tasks (node_task_id, workflow_run_id, task_kind, \
                     development_task_id, development_task_revision_id, generation_no, title, \
                     node_type, state, created_at, updated_at) \
                     VALUES (?1, ?2, 'development_task', ?3, ?4, ?5, ?6, 'agent_task', 'ready', ?7, ?7)",
                    rusqlite::params![
                        provision_node_id,
                        workflow_run_id,
                        development_task_id,
                        dev_revision_id,
                        generation_no,
                        title,
                        now.as_str()
                    ],
                )
                .map_err(|error| {
                    DbError::sqlite(DbErrorCode::EventAppendFailed, "insert rework node", error)
                })?;
            }
            let round_no: i64 = tx
                .query_row(
                    "SELECT COALESCE(MAX(round_no), 0) + 1 FROM rework_cycles WHERE defect_id = ?1",
                    [defect_id.as_str()],
                    |row| row.get(0),
                )
                .map_err(|error| {
                    DbError::sqlite(DbErrorCode::EventAppendFailed, "rework round_no", error)
                })?;
            tx.execute(
                "INSERT INTO rework_cycles (rework_cycle_id, defect_id, workflow_run_id, \
                 development_task_id, round_no, execution_node_task_id, fix_attempt_id, \
                 fix_commit_hash, qa_retest_node_task_id, qa_retest_attempt_id, \
                 qa_retest_commit_hash, state, resolution_note, created_at, updated_at, closed_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, NULL, NULL, ?7, NULL, NULL, 'opened', NULL, ?8, ?8, NULL)",
                rusqlite::params![
                    rework_cycle_id,
                    defect_id,
                    workflow_run_id,
                    development_task_id,
                    round_no,
                    provision_node_id,
                    qa_node_task_id,
                    now.as_str()
                ],
            )
            .map_err(|error| {
                DbError::sqlite(DbErrorCode::EventAppendFailed, "insert rework cycle", error)
            })?;
            let count = tx
                .execute(
                    "UPDATE defects SET status = 'in_rework', updated_at = ?1 \
                     WHERE defect_id = ?2 AND status = 'triaged'",
                    rusqlite::params![now.as_str(), defect_id],
                )
                .map_err(|error| {
                    DbError::sqlite(DbErrorCode::EventAppendFailed, "update defect in rework", error)
                })?;
            tx.commit().map_err(|error| {
                DbError::sqlite(DbErrorCode::EventAppendFailed, "commit rework tx", error)
            })?;
            Ok::<usize, DbError>(count)
        });
        let affected = match written {
            Ok(count) => count,
            Err(error) => {
                let _ = finish_persistent(
                    &db,
                    &scoped,
                    "rework.createCycle",
                    &hash,
                    &error.to_string(),
                    STATE_FAILED,
                );
                return Err(DbCommandError::from_db(error, correlation_id));
            }
        };
        if affected != 1 {
            let message = format!("defect state changed concurrently (was {defect_status})");
            let _ = finish_persistent(
                &db,
                &scoped,
                "rework.createCycle",
                &hash,
                &message,
                STATE_FAILED,
            );
            return Err(conflict(correlation_id, &message));
        }
        let response = load_rework(&db, &rework_cycle_id)
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?
            .ok_or_else(|| {
                DbCommandError::new(
                    "IPC_ERROR",
                    "created rework cycle could not be read back",
                    true,
                    correlation_id,
                )
            })?;
        append_event(
            &db,
            "rework.cycle.created",
            "rework_cycle",
            &rework_cycle_id,
            json!({
                "rework_cycle_id": rework_cycle_id,
                "defect_id": defect_id,
                "round_no": response["round_no"],
                "execution_node_task_id": response["execution_node_task_id"],
            }),
            None,
            "opened",
            &now,
            correlation_id,
        )?;
        append_event(
            &db,
            "defect.state.changed",
            "defect",
            &defect_id,
            json!({
                "defect_id": defect_id,
                "previous_state": "triaged",
                "state": "in_rework",
            }),
            Some("triaged"),
            "in_rework",
            &now,
            correlation_id,
        )?;
        finish_persistent(
            &db,
            &scoped,
            "rework.createCycle",
            &hash,
            &response.to_string(),
            STATE_COMPLETED,
        )
        .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        Ok(response)
    }

    pub fn rework_get(
        &self,
        correlation_id: &str,
        params: &Value,
    ) -> Result<Value, DbCommandError> {
        let id = id_param(correlation_id, params, "rework.get")?;
        let Some(db) = self.open() else {
            return Err(self.unavailable(correlation_id));
        };
        let view = load_rework(&db, &id)
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        view.ok_or_else(|| invalid(correlation_id, "rework_cycle_id does not exist"))
    }

    pub fn rework_list(
        &self,
        correlation_id: &str,
        params: &Value,
    ) -> Result<Value, DbCommandError> {
        const ALLOWED: [&str; 11] = [
            "page_size",
            "cursor",
            "project_id",
            "work_item_id",
            "workflow_run_id",
            "node_task_id",
            "employee_id",
            "state",
            "scope_type",
            "from_utc",
            "to_utc",
        ];
        let object = params
            .as_object()
            .ok_or_else(|| invalid(correlation_id, "rework.list requires an object"))?;
        if let Some(extra) = object.keys().find(|key| !ALLOWED.contains(&key.as_str())) {
            return Err(invalid(
                correlation_id,
                &format!("ScopedListRequest has an undeclared field: {extra}"),
            ));
        }
        let page_size = scoped_page_size(object, correlation_id)?;
        let project_id = optional_scoped_filter(object, "project_id", correlation_id)?;
        let work_item_id = optional_scoped_filter(object, "work_item_id", correlation_id)?;
        let workflow_run_id = optional_scoped_filter(object, "workflow_run_id", correlation_id)?;
        let node_task_id = optional_scoped_filter(object, "node_task_id", correlation_id)?;
        let state = optional_scoped_filter(object, "state", correlation_id)?;
        let from_utc = optional_scoped_filter(object, "from_utc", correlation_id)?;
        let to_utc = optional_scoped_filter(object, "to_utc", correlation_id)?;
        let _ = optional_scoped_filter(object, "employee_id", correlation_id)?;
        if let Some(scope_type) = optional_scoped_filter(object, "scope_type", correlation_id)? {
            if !["work_item", "project_ops", "controlled_shared"].contains(&scope_type.as_str()) {
                return Err(invalid(
                    correlation_id,
                    "scope_type must be work_item, project_ops or controlled_shared",
                ));
            }
        }
        if let Some(state) = state.as_deref() {
            if !REWORK_STATES.contains(&state) {
                return Err(invalid(
                    correlation_id,
                    "state is not a declared rework cycle state",
                ));
            }
        }
        let Some(db) = self.open() else {
            return Err(self.unavailable(correlation_id));
        };
        let items = db
            .with(|connection| {
                let sql = format!(
                    "{REWORK_SELECT} \
                     JOIN defects d ON d.defect_id = c.defect_id \
                     JOIN workflow_runs r ON r.workflow_run_id = c.workflow_run_id \
                     JOIN work_items w ON w.work_item_id = r.work_item_id \
                     WHERE (?1 IS NULL OR c.state = ?1) \
                       AND (?2 IS NULL OR c.execution_node_task_id = ?2 \
                            OR c.qa_retest_node_task_id = ?2) \
                       AND (?3 IS NULL OR c.workflow_run_id = ?3) \
                       AND (?4 IS NULL OR d.work_item_id = ?4) \
                       AND (?5 IS NULL OR w.project_id = ?5) \
                       AND (?6 IS NULL OR c.created_at >= ?6) \
                       AND (?7 IS NULL OR c.created_at <= ?7) \
                     ORDER BY c.created_at DESC, c.rework_cycle_id DESC LIMIT ?8"
                );
                let mut statement = connection.prepare(&sql).map_err(read_db_error)?;
                let rows = statement
                    .query_map(
                        rusqlite::params![
                            state,
                            node_task_id,
                            workflow_run_id,
                            work_item_id,
                            project_id,
                            from_utc,
                            to_utc,
                            page_size
                        ],
                        rework_view_from_row,
                    )
                    .map_err(read_db_error)?;
                rows.collect::<Result<Vec<_>, _>>().map_err(read_db_error)
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        Ok(json!({ "items": items, "next_cursor": null }))
    }

    pub fn rework_transition(
        &self,
        correlation_id: &str,
        params: &Value,
    ) -> Result<Value, DbCommandError> {
        const ALLOWED: [&str; 5] = [
            "rework_cycle_id",
            "target_state",
            "expected_version",
            "resolution_note",
            "idempotency_key",
        ];
        let object = params
            .as_object()
            .ok_or_else(|| invalid(correlation_id, "rework.transition requires an object"))?;
        if let Some(extra) = object.keys().find(|key| !ALLOWED.contains(&key.as_str())) {
            return Err(invalid(
                correlation_id,
                &format!("ReworkTransition has an undeclared field: {extra}"),
            ));
        }
        let rework_cycle_id = required_str(object, "rework_cycle_id", correlation_id)?
            .trim()
            .to_string();
        let target_state = required_str(object, "target_state", correlation_id)?
            .trim()
            .to_string();
        let expected_version = object
            .get("expected_version")
            .and_then(Value::as_i64)
            .ok_or_else(|| invalid(correlation_id, "expected_version must be an integer"))?;
        let key = required_str(object, "idempotency_key", correlation_id)?;
        if rework_cycle_id.is_empty() || key.trim().is_empty() {
            return Err(invalid(
                correlation_id,
                "rework_cycle_id and idempotency_key must be non-empty",
            ));
        }
        if !REWORK_STATES.contains(&target_state.as_str()) {
            return Err(invalid(
                correlation_id,
                "target_state is not a declared rework cycle state",
            ));
        }
        if expected_version < 1 {
            return Err(invalid(correlation_id, "expected_version must be >= 1"));
        }
        let resolution_note =
            optional_str(object, "resolution_note", correlation_id)?.map(str::to_string);
        if target_state == "accepted_risk"
            && resolution_note
                .as_deref()
                .map(str::trim)
                .unwrap_or_default()
                .is_empty()
        {
            return Err(invalid(
                correlation_id,
                "accepted_risk requires a non-empty resolution_note",
            ));
        }
        let Some(db) = self.open() else {
            return Err(self.unavailable(correlation_id));
        };
        let scope = target_scope_for_path(&self.db_path);
        let scoped = scoped_idempotency_key("rework.transition", &scope, key);
        let hash = request_hash(json!({
            "rework_cycle_id": rework_cycle_id,
            "target_state": target_state,
            "expected_version": expected_version,
            "resolution_note": resolution_note,
        }));
        if let Some(stored) =
            check_replay(&db, &scoped, &hash, "rework.transition", correlation_id)?
        {
            return Ok(stored);
        }
        let current = load_rework(&db, &rework_cycle_id)
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        let Some(mut view) = current else {
            return Err(invalid(correlation_id, "rework_cycle_id does not exist"));
        };
        let version = view["version"].as_i64().unwrap_or(1);
        if expected_version != version {
            return Err(invalid(
                correlation_id,
                "expected_version does not match the rework cycle version",
            ));
        }
        let previous_state = view["state"].as_str().unwrap_or_default().to_string();
        if !rework_transition_allowed(&previous_state, &target_state) {
            return Err(invalid(
                correlation_id,
                &format!("rework cycle cannot transition from {previous_state} to {target_state}"),
            ));
        }
        if target_state == "closed"
            && !(view["fix_attempt_id"].is_string()
                && view["fix_commit_hash"].is_string()
                && view["qa_retest_attempt_id"].is_string()
                && view["qa_retest_commit_hash"] == view["fix_commit_hash"])
        {
            return Err(conflict(
                correlation_id,
                "rework cycle can close only after QA retest on the fix commit",
            ));
        }
        let defect_id = view["defect_id"].as_str().unwrap_or_default().to_string();
        let defect_row = db
            .with(|connection| {
                connection
                    .query_row(
                        "SELECT status FROM defects WHERE defect_id = ?1",
                        [defect_id.as_str()],
                        |row| row.get::<_, String>(0),
                    )
                    .optional()
                    .map_err(read_db_error)
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        let Some(defect_previous) = defect_row else {
            return Err(invalid(
                correlation_id,
                "defect of rework cycle does not exist",
            ));
        };
        let defect_next = defect_status_for_rework_state(&target_state);
        let change_defect = defect_next != defect_previous;
        let now = rfc3339_from_ms(now_ms());
        if let Err(error) = begin_persistent(&db, &scoped, "rework.transition", &hash) {
            return Err(DbCommandError::from_db(error, correlation_id));
        }
        let updated = db.with_mut(|connection| {
            let tx = connection.transaction().map_err(|error| {
                DbError::sqlite(
                    DbErrorCode::EventAppendFailed,
                    "begin rework transition tx",
                    error,
                )
            })?;
            let count = tx
                .execute(
                    "UPDATE rework_cycles SET state = ?1, \
                     resolution_note = COALESCE(?2, resolution_note), updated_at = ?3, \
                     closed_at = CASE WHEN ?1 IN ('closed','accepted_risk','cancelled') \
                                      THEN ?3 ELSE closed_at END \
                     WHERE rework_cycle_id = ?4 AND state = ?5",
                    rusqlite::params![
                        target_state,
                        resolution_note,
                        now.as_str(),
                        rework_cycle_id,
                        previous_state
                    ],
                )
                .map_err(|error| {
                    DbError::sqlite(DbErrorCode::EventAppendFailed, "update rework cycle", error)
                })?;
            if change_defect {
                tx.execute(
                    "UPDATE defects SET status = ?1, updated_at = ?2, \
                     closed_at = CASE WHEN ?1 IN ('closed','accepted_risk','rejected') \
                                      THEN ?2 ELSE closed_at END \
                     WHERE defect_id = ?3",
                    rusqlite::params![defect_next, now.as_str(), defect_id],
                )
                .map_err(|error| {
                    DbError::sqlite(DbErrorCode::EventAppendFailed, "update defect state", error)
                })?;
            }
            tx.commit().map_err(|error| {
                DbError::sqlite(
                    DbErrorCode::EventAppendFailed,
                    "commit rework transition tx",
                    error,
                )
            })?;
            Ok::<usize, DbError>(count)
        });
        let affected = match updated {
            Ok(count) => count,
            Err(error) => {
                let _ = finish_persistent(
                    &db,
                    &scoped,
                    "rework.transition",
                    &hash,
                    &error.to_string(),
                    STATE_FAILED,
                );
                return Err(DbCommandError::from_db(error, correlation_id));
            }
        };
        if affected != 1 {
            let message = format!("rework cycle state changed concurrently (was {previous_state})");
            let _ = finish_persistent(
                &db,
                &scoped,
                "rework.transition",
                &hash,
                &message,
                STATE_FAILED,
            );
            return Err(conflict(correlation_id, &message));
        }
        append_event(
            &db,
            "rework.cycle.state.changed",
            "rework_cycle",
            &rework_cycle_id,
            json!({
                "rework_cycle_id": rework_cycle_id,
                "previous_state": previous_state,
                "state": target_state,
            }),
            Some(&previous_state),
            &target_state,
            &now,
            correlation_id,
        )?;
        if change_defect {
            append_event(
                &db,
                "defect.state.changed",
                "defect",
                &defect_id,
                json!({
                    "defect_id": defect_id,
                    "previous_state": defect_previous,
                    "state": defect_next,
                }),
                Some(&defect_previous),
                &defect_next,
                &now,
                correlation_id,
            )?;
        }
        if let Some(object) = view.as_object_mut() {
            object.insert("state".to_string(), json!(target_state));
            object.insert("updated_at".to_string(), json!(now));
            object.insert("version".to_string(), json!(version + 1));
            if let Some(note) = resolution_note {
                object.insert("resolution_note".to_string(), json!(note));
            }
            if matches!(
                target_state.as_str(),
                "closed" | "accepted_risk" | "cancelled"
            ) {
                object.insert("closed_at".to_string(), json!(now));
            }
        }
        finish_persistent(
            &db,
            &scoped,
            "rework.transition",
            &hash,
            &view.to_string(),
            STATE_COMPLETED,
        )
        .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        Ok(view)
    }
}

fn defect_view_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Value> {
    let steps_json: String = row.get(9)?;
    let evidence_json: String = row.get(13)?;
    let steps: Value = serde_json::from_str(&steps_json).unwrap_or_else(|_| json!([]));
    let evidence: Value = serde_json::from_str(&evidence_json).unwrap_or_else(|_| json!([]));
    Ok(json!({
        "defect_id": row.get::<_, String>(0)?,
        "work_item_id": row.get::<_, String>(1)?,
        "qa_node_task_id": row.get::<_, String>(2)?,
        "qa_attempt_id": row.get::<_, Option<String>>(3)?,
        "target_development_task_id": row.get::<_, Option<String>>(4)?,
        "title": row.get::<_, String>(5)?,
        "description": row.get::<_, String>(6)?,
        "severity": row.get::<_, String>(7)?,
        "status": row.get::<_, String>(8)?,
        "reproduction_steps": steps,
        "expected_result": row.get::<_, Option<String>>(10)?,
        "actual_result": row.get::<_, Option<String>>(11)?,
        "test_commit_hash": row.get::<_, String>(12)?,
        "evidence_artifact_ids": evidence,
        "created_at": row.get::<_, String>(14)?,
        "updated_at": row.get::<_, String>(15)?,
        "closed_at": row.get::<_, Option<String>>(16)?,
    }))
}

fn load_defect(db: &Db, defect_id: &str) -> Result<Option<Value>, DbError> {
    let sql = format!("SELECT {DEFECT_COLUMNS} FROM defects WHERE defect_id = ?1");
    db.with(|connection| {
        connection
            .query_row(&sql, [defect_id], defect_view_from_row)
            .optional()
            .map_err(read_db_error)
    })
}

fn rework_view_from_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<Value> {
    Ok(json!({
        "rework_cycle_id": row.get::<_, String>(0)?,
        "defect_id": row.get::<_, String>(1)?,
        "workflow_run_id": row.get::<_, String>(2)?,
        "development_task_id": row.get::<_, String>(3)?,
        "round_no": row.get::<_, i64>(4)?,
        "execution_node_task_id": row.get::<_, Option<String>>(5)?,
        "fix_attempt_id": row.get::<_, Option<String>>(6)?,
        "fix_commit_hash": row.get::<_, Option<String>>(7)?,
        "qa_retest_node_task_id": row.get::<_, Option<String>>(8)?,
        "qa_retest_attempt_id": row.get::<_, Option<String>>(9)?,
        "qa_retest_commit_hash": row.get::<_, Option<String>>(10)?,
        "state": row.get::<_, String>(11)?,
        "resolution_note": row.get::<_, Option<String>>(12)?,
        "created_at": row.get::<_, String>(13)?,
        "updated_at": row.get::<_, String>(14)?,
        "closed_at": row.get::<_, Option<String>>(15)?,
        "version": row.get::<_, i64>(16)?,
    }))
}

fn load_rework(db: &Db, rework_cycle_id: &str) -> Result<Option<Value>, DbError> {
    let sql = format!("{REWORK_SELECT} WHERE c.rework_cycle_id = ?1");
    db.with(|connection| {
        connection
            .query_row(&sql, [rework_cycle_id], rework_view_from_row)
            .optional()
            .map_err(read_db_error)
    })
}

fn defect_status_for_rework_state(state: &str) -> String {
    match state {
        "retesting" => "retesting",
        "closed" => "closed",
        "escalated" => "escalated",
        "accepted_risk" => "accepted_risk",
        "cancelled" => "rejected",
        _ => "in_rework",
    }
    .to_string()
}

fn rework_transition_allowed(from: &str, to: &str) -> bool {
    if to == "cancelled" {
        return !matches!(from, "closed" | "accepted_risk" | "cancelled");
    }
    matches!(
        (from, to),
        ("opened", "assigned")
            | ("assigned", "fixing")
            | ("fixing", "fix_review")
            | ("fix_review", "qa_pending")
            | ("qa_pending", "retesting")
            | ("retesting", "closed")
            | ("retesting", "reopened")
            | ("reopened", "assigned")
            | ("reopened", "escalated")
            | ("escalated", "assigned")
            | ("escalated", "accepted_risk")
    )
}

fn optional_array(
    object: &serde_json::Map<String, Value>,
    key: &str,
    correlation_id: &str,
) -> Result<Value, DbCommandError> {
    match object.get(key) {
        None | Some(Value::Null) => Ok(json!([])),
        Some(Value::Array(items)) => Ok(Value::Array(items.clone())),
        Some(_) => Err(invalid(correlation_id, &format!("{key} must be an array"))),
    }
}

#[allow(clippy::too_many_arguments)]
fn append_event(
    db: &Db,
    event_type: &str,
    aggregate_type: &str,
    aggregate_id: &str,
    payload: Value,
    previous: Option<&str>,
    state: &str,
    now: &str,
    correlation_id: &str,
) -> Result<(), DbCommandError> {
    let event = NewEvent {
        event_type: event_type.to_string(),
        aggregate_type: aggregate_type.to_string(),
        aggregate_id: aggregate_id.to_string(),
        source: EVENT_SOURCE.to_string(),
        correlation_id: Some(correlation_id.to_string()),
        causation_id: None,
        payload_json: payload.to_string(),
        occurred_at: now.to_string(),
        recorded_at: now.to_string(),
        canonical_preimage: rule::canonical_preimage(
            event_type,
            aggregate_type,
            aggregate_id,
            previous,
            state,
        ),
    };
    EventRepository::new(db)
        .append(&event)
        .map(|_| ())
        .map_err(|error| DbCommandError::from_db(error, correlation_id))
}

fn check_replay(
    db: &Db,
    scoped: &str,
    hash: &str,
    method: &str,
    correlation_id: &str,
) -> Result<Option<Value>, DbCommandError> {
    match read_idempotency_row(db, scoped) {
        Ok(Some(row)) => {
            if row.request_hash != hash {
                return Err(DbCommandError::conflict(
                    format!("same idempotency_key was used with a different {method} request"),
                    false,
                    correlation_id,
                ));
            }
            if row.state == STATE_COMPLETED {
                let Some(response) = row.response_json else {
                    return Err(DbCommandError::new(
                        "IPC_ERROR",
                        format!("completed {method} has no stored result"),
                        true,
                        correlation_id,
                    ));
                };
                let stored: Value = serde_json::from_str(response.as_str()).map_err(|error| {
                    DbCommandError::new(
                        "IPC_ERROR",
                        format!("stored {method} result is unreadable: {error}"),
                        true,
                        correlation_id,
                    )
                })?;
                return Ok(Some(stored));
            }
            Ok(None)
        }
        Ok(None) => Ok(None),
        Err(error) => Err(DbCommandError::from_db(error, correlation_id)),
    }
}

fn id_param(correlation_id: &str, params: &Value, method: &str) -> Result<String, DbCommandError> {
    let object = params
        .as_object()
        .ok_or_else(|| invalid(correlation_id, &format!("{method} requires an object")))?;
    for key in object.keys() {
        if key != "id" {
            return Err(invalid(
                correlation_id,
                &format!("IdRequest has an undeclared field: {key}"),
            ));
        }
    }
    if object.get("id").is_none() {
        return Err(invalid(correlation_id, "IdRequest must include id"));
    }
    let id = required_str(object, "id", correlation_id)?;
    if !(8..=128).contains(&id.len()) {
        return Err(invalid(correlation_id, "id must be 8..=128 characters"));
    }
    Ok(id.to_string())
}

fn scoped_page_size(
    object: &serde_json::Map<String, Value>,
    correlation_id: &str,
) -> Result<i64, DbCommandError> {
    let mut page_size = 50;
    if let Some(value) = object.get("page_size") {
        let size = value
            .as_i64()
            .ok_or_else(|| invalid(correlation_id, "page_size must be an integer"))?;
        if !(1..=500).contains(&size) {
            return Err(invalid(correlation_id, "page_size must be in 1..=500"));
        }
        page_size = size.min(LIST_LIMIT);
    }
    if let Some(value) = object.get("cursor") {
        if !value.is_null() && !value.is_string() {
            return Err(invalid(correlation_id, "cursor must be a string or null"));
        }
    }
    Ok(page_size)
}

fn optional_scoped_filter(
    object: &serde_json::Map<String, Value>,
    key: &str,
    correlation_id: &str,
) -> Result<Option<String>, DbCommandError> {
    match object.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => value
            .as_str()
            .map(|text| Some(text.to_string()))
            .ok_or_else(|| invalid(correlation_id, &format!("{key} must be a string"))),
    }
}

fn optional_str<'a>(
    object: &'a serde_json::Map<String, Value>,
    key: &str,
    correlation_id: &str,
) -> Result<Option<&'a str>, DbCommandError> {
    match object.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => value
            .as_str()
            .map(Some)
            .ok_or_else(|| invalid(correlation_id, &format!("{key} must be a string"))),
    }
}

fn read_db_error(error: rusqlite::Error) -> DbError {
    DbError::sqlite(DbErrorCode::EventReadFailed, "read row", error)
}

fn invalid(correlation_id: &str, message: &str) -> DbCommandError {
    DbCommandError::new("IPC_INVALID_ARGUMENT", message, false, correlation_id)
}

fn conflict(correlation_id: &str, message: &str) -> DbCommandError {
    DbCommandError::conflict(message, false, correlation_id)
}

fn required_str<'a>(
    object: &'a serde_json::Map<String, Value>,
    key: &str,
    correlation_id: &str,
) -> Result<&'a String, DbCommandError> {
    match object.get(key) {
        Some(Value::String(text)) => Ok(text),
        _ => Err(invalid(correlation_id, &format!("{key} must be a string"))),
    }
}

fn salt_for(instance_id: &str, hash: &str) -> String {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    instance_id.hash(&mut hasher);
    hash.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::DbRuntime;
    use crate::tasks::TaskRuntime;
    use crate::work_items::WorkItemRuntime;
    use crate::workspaces::WorkspaceRuntime;
    use std::path::Path;
    use std::process::Command;
    use std::sync::atomic::{AtomicU64, Ordering};

    static SEQ: AtomicU64 = AtomicU64::new(1);

    struct TestRoot {
        path: PathBuf,
    }
    impl Drop for TestRoot {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.path);
        }
    }

    fn migrated_runtime(tag: &str) -> (TestRoot, DefectRuntime, PathBuf) {
        let seq = SEQ.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "maestro-m3-defects-{tag}-{}-{seq}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("create temp dir");
        let db_path = path.join("maestro.db");
        let runtime = DbRuntime::new(path.clone());
        runtime
            .migrate(
                "cid-migrate-defects",
                &format!("migrate-{tag}-{seq}"),
                "none",
            )
            .expect("real migration");
        let defects = DefectRuntime::new(db_path.clone(), format!("inst-{tag}"));
        (TestRoot { path }, defects, db_path)
    }

    fn key(prefix: &str) -> String {
        format!("{prefix}-{}", SEQ.fetch_add(1, Ordering::Relaxed))
    }

    fn init_git_repo(root: &Path) -> (PathBuf, String) {
        let repo = root.join("sample-repo");
        std::fs::create_dir_all(&repo).expect("create repo dir");
        let run = |args: &[&str]| {
            let output = Command::new("git")
                .arg("-C")
                .arg(&repo)
                .args(args)
                .output()
                .expect("run git");
            assert!(
                output.status.success(),
                "git {:?} failed: {}",
                args,
                String::from_utf8_lossy(&output.stderr)
            );
            String::from_utf8_lossy(&output.stdout).trim().to_string()
        };
        run(&["init", "-b", "main"]);
        run(&["config", "user.email", "m3-d3@example.test"]);
        run(&["config", "user.name", "M3 D3 Test"]);
        std::fs::write(repo.join("README.md"), "m3 d3 defect fixture\n").expect("write file");
        run(&["add", "README.md"]);
        run(&["commit", "-m", "initial commit"]);
        let head = run(&["rev-parse", "HEAD"]);
        (repo, head)
    }

    #[test]
    fn m3_d3_defect_rework_lifecycle_is_real_and_idempotent() {
        let (root, defects, db_path) = migrated_runtime("lifecycle");
        let (repo, head) = init_git_repo(&root.path);
        let workspaces = WorkspaceRuntime::new(db_path.clone(), "inst-m3d3".to_string());
        let repository = workspaces
            .repository_add(
                "cid-repo",
                &json!({
                    "project_id": "project-m0",
                    "canonical_root": repo.to_string_lossy(),
                    "name": "Sample repo",
                    "idempotency_key": key("repo-add"),
                }),
            )
            .expect("repository.add");
        let repository_id = repository["repository_id"].as_str().unwrap().to_string();
        let work_items = WorkItemRuntime::new(db_path.clone(), "inst-m3d3".to_string());
        let created = work_items
            .create(
                "cid-wi",
                &json!({
                    "project_id": "project-m0",
                    "title": "M3 D3 rework",
                    "description": "defect and rework cycle",
                    "priority": "normal",
                    "repository_id": repository_id,
                    "idempotency_key": key("wi"),
                }),
            )
            .expect("workItem.create");
        let work_item_id = created["work_item_id"].as_str().unwrap().to_string();
        let revision_id = created["current_revision_id"].as_str().unwrap().to_string();
        let tasks = TaskRuntime::new(db_path.clone(), "inst-m3d3".to_string());
        let iteration = tasks
            .iteration_create(
                "cid-it",
                &json!({
                    "work_item_id": work_item_id,
                    "work_item_revision_id": revision_id,
                    "name": "Iteration 1",
                    "goal": "rework",
                    "exit_criteria": ["defect closed"],
                    "idempotency_key": key("it"),
                }),
            )
            .expect("iteration.create");
        let iteration_id = iteration["iteration_id"].as_str().unwrap().to_string();
        let batch = tasks
            .task_create_batch(
                "cid-batch",
                &json!({
                    "work_item_id": work_item_id,
                    "iteration_id": iteration_id,
                    "tasks": [
                        {"task_key": "T-1", "title": "Fix reported defect", "iteration_id": iteration_id,
                         "acceptance_criteria": ["defect retest passes"]},
                    ],
                    "idempotency_key": key("batch"),
                }),
            )
            .expect("developmentTask.createBatch");
        let development_task_id = batch["created_task_ids"][0].as_str().unwrap().to_string();
        let workspace = workspaces
            .workspace_create(
                "cid-ws",
                &json!({
                    "node_task_id": development_task_id,
                    "repository_id": repository_id,
                    "base_commit": head,
                    "workspace_type": "git_worktree",
                    "idempotency_key": key("ws"),
                }),
            )
            .expect("workspace.create");
        let _ = workspace;
        let node_task_id = format!("nt-{development_task_id}");
        let workflow_run_id: String = {
            let connection = rusqlite::Connection::open(&db_path).unwrap();
            connection
                .query_row(
                    "SELECT workflow_run_id FROM node_tasks WHERE node_task_id = ?1",
                    [node_task_id.as_str()],
                    |row| row.get(0),
                )
                .unwrap()
        };

        // Contract 1.7.0 declares no QA workflow-node creation command, so the
        // QA node task is a real fixture row in the run's workflow version.
        let qa_node_task_id = format!("nt-qa-{}", salt_for("seed", "qa-node"));
        let seeded_at = rfc3339_from_ms(now_ms());
        {
            let connection = rusqlite::Connection::open(&db_path).unwrap();
            connection
                .execute(
                    "INSERT OR IGNORE INTO workflow_nodes (node_definition_id, workflow_version_id, \
                     node_key, title, node_type, instruction_template) \
                     VALUES ('nd-m0-qa-fixture', 'wv-m0-skeleton', 'qa-fixture', 'QA verification', \
                     'agent_task', '')",
                    [],
                )
                .unwrap();
            connection
                .execute(
                    "INSERT INTO node_tasks (node_task_id, workflow_run_id, task_kind, \
                     node_definition_id, node_key, generation_no, title, node_type, state, \
                     created_at, updated_at) \
                     VALUES (?1, ?2, 'workflow_node', 'nd-m0-qa-fixture', 'qa-fixture', 0, \
                     'QA verification', 'agent_task', 'ready', ?3, ?3)",
                    rusqlite::params![qa_node_task_id, workflow_run_id, seeded_at],
                )
                .unwrap();
        }

        // defect.create validation + real persistence + replay.
        assert!(defects
            .defect_create(
                "cid-def-bad-node",
                &json!({
                    "qa_node_task_id": node_task_id,
                    "title": "Wrong node kind",
                    "description": "dev node is not QA",
                    "severity": "major",
                    "test_commit_hash": "abc1234",
                    "idempotency_key": key("bad-node"),
                }),
            )
            .is_err());
        assert!(defects
            .defect_create(
                "cid-def-bad-sev",
                &json!({
                    "qa_node_task_id": qa_node_task_id,
                    "title": "Bad severity",
                    "description": "invalid severity",
                    "severity": "huge",
                    "test_commit_hash": "abc1234",
                    "idempotency_key": key("bad-sev"),
                }),
            )
            .is_err());
        assert!(defects
            .defect_create(
                "cid-def-bad-field",
                &json!({
                    "qa_node_task_id": qa_node_task_id,
                    "title": "Extra",
                    "description": "undeclared",
                    "severity": "minor",
                    "test_commit_hash": "abc1234",
                    "idempotency_key": key("bad-field"),
                    "extra": true,
                }),
            )
            .is_err());
        assert!(defects
            .defect_create(
                "cid-def-bad-attempt",
                &json!({
                    "qa_node_task_id": qa_node_task_id,
                    "qa_attempt_id": "at-missing-1",
                    "title": "Missing attempt",
                    "description": "attempt does not exist",
                    "severity": "minor",
                    "test_commit_hash": "abc1234",
                    "idempotency_key": key("bad-attempt"),
                }),
            )
            .is_err());

        let defect_params = json!({
            "qa_node_task_id": qa_node_task_id,
            "title": "Retry button loses input",
            "description": "Form clears values after a failed retry",
            "severity": "major",
            "test_commit_hash": "abc1234",
            "reproduction_steps": ["open form", "submit invalid", "retry"],
            "evidence_artifact_ids": ["art-evidence-1"],
            "idempotency_key": key("defect-1"),
        });
        let defect = defects
            .defect_create("cid-def-create", &defect_params)
            .expect("defect.create");
        assert_eq!(
            defect,
            defects
                .defect_create("cid-def-create-replay", &defect_params)
                .expect("defect.create replay")
        );
        let defect_id = defect["defect_id"].as_str().unwrap().to_string();
        assert!(defect_id.starts_with("df-"));
        assert_eq!(defect["status"], "open");
        assert_eq!(defect["work_item_id"], work_item_id);
        assert_eq!(defect["qa_node_task_id"], qa_node_task_id);
        assert_eq!(defect["severity"], "major");
        assert!(defect["target_development_task_id"].is_null());
        assert_eq!(defect["reproduction_steps"].as_array().unwrap().len(), 3);
        assert_eq!(defect["evidence_artifact_ids"][0], "art-evidence-1");
        // Same key, different body => idempotency conflict.
        assert!(defects
            .defect_create(
                "cid-def-create-conflict",
                &json!({
                    "qa_node_task_id": qa_node_task_id,
                    "title": "Different title",
                    "description": "Form clears values after a failed retry",
                    "severity": "major",
                    "test_commit_hash": "abc1234",
                    "idempotency_key": defect_params["idempotency_key"],
                }),
            )
            .is_err());

        // defect.list / get.
        let listed = defects.defect_list("cid-def-list", &json!({})).unwrap();
        assert_eq!(listed["items"].as_array().unwrap().len(), 1);
        let filtered = defects
            .defect_list(
                "cid-def-list-filter",
                &json!({"work_item_id": work_item_id, "status": "open", "severity": "major"}),
            )
            .unwrap();
        assert_eq!(filtered["items"].as_array().unwrap().len(), 1);
        let none = defects
            .defect_list("cid-def-list-none", &json!({"status": "closed"}))
            .unwrap();
        assert_eq!(none["items"].as_array().unwrap().len(), 0);
        assert!(defects
            .defect_list("cid-def-list-bad", &json!({"status": "bogus"}))
            .is_err());
        assert!(defects
            .defect_list("cid-def-list-extra", &json!({"extra": true}))
            .is_err());
        let got = defects
            .defect_get("cid-def-get", &json!({"id": defect_id}))
            .unwrap();
        assert_eq!(got["defect_id"], defect_id);
        assert!(defects
            .defect_get("cid-def-get-missing", &json!({"id": "df-missing-1"}))
            .is_err());

        // defect.triage: only open defects, target must belong to the work item.
        assert!(defects
            .defect_triage(
                "cid-triage-bad",
                &json!({
                    "defect_id": defect_id,
                    "target_development_task_id": "dt-missing-1",
                    "idempotency_key": key("triage-bad"),
                }),
            )
            .is_err());
        let triage_params = json!({
            "defect_id": defect_id,
            "target_development_task_id": development_task_id,
            "idempotency_key": key("triage"),
        });
        let triaged = defects
            .defect_triage("cid-triage", &triage_params)
            .expect("defect.triage");
        assert_eq!(
            triaged,
            defects
                .defect_triage("cid-triage-replay", &triage_params)
                .expect("defect.triage replay")
        );
        assert_eq!(triaged["status"], "triaged");
        assert_eq!(triaged["target_development_task_id"], development_task_id);
        assert!(defects
            .defect_triage(
                "cid-triage-again",
                &json!({
                    "defect_id": defect_id,
                    "target_development_task_id": development_task_id,
                    "idempotency_key": key("triage-again"),
                }),
            )
            .is_err());

        // rework.createCycle: needs triaged defect + matching dev task.
        assert!(defects
            .rework_create_cycle(
                "cid-cycle-wrong-task",
                &json!({
                    "defect_id": defect_id,
                    "development_task_id": "dt-missing-1",
                    "idempotency_key": key("cycle-bad"),
                }),
            )
            .is_err());
        let cycle_params = json!({
            "defect_id": defect_id,
            "development_task_id": development_task_id,
            "idempotency_key": key("cycle-1"),
        });
        let cycle = defects
            .rework_create_cycle("cid-cycle-create", &cycle_params)
            .expect("rework.createCycle");
        assert_eq!(
            cycle,
            defects
                .rework_create_cycle("cid-cycle-replay", &cycle_params)
                .expect("rework.createCycle replay")
        );
        let cycle_id = cycle["rework_cycle_id"].as_str().unwrap().to_string();
        assert!(cycle_id.starts_with("rw-"));
        assert_eq!(cycle["state"], "opened");
        assert_eq!(cycle["round_no"], 1);
        assert_eq!(cycle["version"], 1);
        assert_eq!(cycle["execution_node_task_id"], node_task_id);
        assert_eq!(cycle["qa_retest_node_task_id"], qa_node_task_id);
        assert_eq!(cycle["workflow_run_id"], workflow_run_id);
        assert!(defects
            .rework_create_cycle(
                "cid-cycle-active",
                &json!({
                    "defect_id": defect_id,
                    "development_task_id": development_task_id,
                    "idempotency_key": key("cycle-active"),
                }),
            )
            .is_err());
        let defect_after_cycle = defects
            .defect_get("cid-def-in-rework", &json!({"id": defect_id}))
            .unwrap();
        assert_eq!(defect_after_cycle["status"], "in_rework");

        // rework.get / list filters.
        let got_cycle = defects
            .rework_get("cid-cycle-get", &json!({"id": cycle_id}))
            .unwrap();
        assert_eq!(got_cycle["state"], "opened");
        let cycle_list = defects.rework_list("cid-cycle-list", &json!({})).unwrap();
        assert_eq!(cycle_list["items"].as_array().unwrap().len(), 1);
        assert!(cycle_list["next_cursor"].is_null());
        let by_state = defects
            .rework_list("cid-cycle-list-state", &json!({"state": "opened"}))
            .unwrap();
        assert_eq!(by_state["items"].as_array().unwrap().len(), 1);
        let by_wi = defects
            .rework_list(
                "cid-cycle-list-wi",
                &json!({"work_item_id": work_item_id, "project_id": "project-m0"}),
            )
            .unwrap();
        assert_eq!(by_wi["items"].as_array().unwrap().len(), 1);
        let by_run = defects
            .rework_list(
                "cid-cycle-list-run",
                &json!({"workflow_run_id": workflow_run_id}),
            )
            .unwrap();
        assert_eq!(by_run["items"].as_array().unwrap().len(), 1);
        let by_node = defects
            .rework_list(
                "cid-cycle-list-node",
                &json!({"node_task_id": qa_node_task_id}),
            )
            .unwrap();
        assert_eq!(by_node["items"].as_array().unwrap().len(), 1);
        assert!(defects
            .rework_list("cid-cycle-list-bad", &json!({"state": "bogus"}))
            .is_err());
        assert!(defects
            .rework_list("cid-cycle-list-scope", &json!({"scope_type": "bogus"}))
            .is_err());
        assert!(defects
            .rework_list("cid-cycle-list-extra", &json!({"extra": true}))
            .is_err());

        // rework.transition guards.
        assert!(defects
            .rework_transition(
                "cid-tr-version",
                &json!({
                    "rework_cycle_id": cycle_id,
                    "target_state": "assigned",
                    "expected_version": 99,
                    "idempotency_key": key("tr-version"),
                }),
            )
            .is_err());
        assert!(defects
            .rework_transition(
                "cid-tr-bad-state",
                &json!({
                    "rework_cycle_id": cycle_id,
                    "target_state": "bogus",
                    "expected_version": 1,
                    "idempotency_key": key("tr-bad-state"),
                }),
            )
            .is_err());
        assert!(defects
            .rework_transition(
                "cid-tr-edge",
                &json!({
                    "rework_cycle_id": cycle_id,
                    "target_state": "fixing",
                    "expected_version": 1,
                    "idempotency_key": key("tr-edge"),
                }),
            )
            .is_err());
        assert!(defects
            .rework_transition(
                "cid-tr-extra",
                &json!({
                    "rework_cycle_id": cycle_id,
                    "target_state": "assigned",
                    "expected_version": 1,
                    "idempotency_key": key("tr-extra"),
                    "extra": true,
                }),
            )
            .is_err());

        let mut expected_version = 1i64;
        let mut previous = "opened";
        for target in [
            "assigned",
            "fixing",
            "fix_review",
            "qa_pending",
            "retesting",
        ] {
            let params = json!({
                "rework_cycle_id": cycle_id,
                "target_state": target,
                "expected_version": expected_version,
                "idempotency_key": key("tr"),
            });
            let moved = defects
                .rework_transition("cid-tr", &params)
                .expect("rework.transition");
            assert_eq!(
                moved,
                defects
                    .rework_transition("cid-tr-replay", &params)
                    .expect("rework.transition replay")
            );
            assert_eq!(moved["state"], target);
            assert_eq!(moved["version"], expected_version + 1);
            if target == "retesting" {
                let defect_now = defects
                    .defect_get("cid-def-retesting", &json!({"id": defect_id}))
                    .unwrap();
                assert_eq!(defect_now["status"], "retesting");
            }
            expected_version += 1;
            previous = target;
        }
        assert_eq!(previous, "retesting");
        // Closing requires fix + QA retest evidence on the same commit (real
        // schema trigger): without it the transition is refused.
        assert!(defects
            .rework_transition(
                "cid-tr-close",
                &json!({
                    "rework_cycle_id": cycle_id,
                    "target_state": "closed",
                    "expected_version": expected_version,
                    "idempotency_key": key("tr-close"),
                }),
            )
            .is_err());
        // Failed retest => reopened => escalated => accepted_risk.
        for target in ["reopened", "escalated"] {
            let moved = defects
                .rework_transition(
                    "cid-tr",
                    &json!({
                        "rework_cycle_id": cycle_id,
                        "target_state": target,
                        "expected_version": expected_version,
                        "idempotency_key": key("tr"),
                    }),
                )
                .expect("rework.transition");
            assert_eq!(moved["state"], target);
            expected_version += 1;
        }
        let escalated_defect = defects
            .defect_get("cid-def-escalated", &json!({"id": defect_id}))
            .unwrap();
        assert_eq!(escalated_defect["status"], "escalated");
        assert!(defects
            .rework_transition(
                "cid-tr-risk-no-note",
                &json!({
                    "rework_cycle_id": cycle_id,
                    "target_state": "accepted_risk",
                    "expected_version": expected_version,
                    "idempotency_key": key("tr-risk-no-note"),
                }),
            )
            .is_err());
        let accepted = defects
            .rework_transition(
                "cid-tr-risk",
                &json!({
                    "rework_cycle_id": cycle_id,
                    "target_state": "accepted_risk",
                    "expected_version": expected_version,
                    "resolution_note": "Known risk accepted with documented evidence",
                    "idempotency_key": key("tr-risk"),
                }),
            )
            .expect("rework.transition accepted_risk");
        assert_eq!(accepted["state"], "accepted_risk");
        assert_eq!(accepted["version"], expected_version + 1);
        assert_eq!(
            accepted["resolution_note"],
            "Known risk accepted with documented evidence"
        );
        assert!(accepted["closed_at"].is_string());
        let accepted_defect = defects
            .defect_get("cid-def-accepted", &json!({"id": defect_id}))
            .unwrap();
        assert_eq!(accepted_defect["status"], "accepted_risk");
        assert!(accepted_defect["closed_at"].is_string());
        assert!(defects
            .rework_transition(
                "cid-tr-terminal",
                &json!({
                    "rework_cycle_id": cycle_id,
                    "target_state": "cancelled",
                    "expected_version": expected_version + 1,
                    "idempotency_key": key("tr-terminal"),
                }),
            )
            .is_err());

        // Second defect: triage -> cycle -> cancelled -> defect rejected.
        let second = defects
            .defect_create(
                "cid-def-2",
                &json!({
                    "qa_node_task_id": qa_node_task_id,
                    "target_development_task_id": development_task_id,
                    "title": "Second defect",
                    "description": "Cancelled during triage",
                    "severity": "minor",
                    "test_commit_hash": "abc1234",
                    "idempotency_key": key("defect-2"),
                }),
            )
            .expect("defect.create 2");
        assert_eq!(second["target_development_task_id"], development_task_id);
        let defect_two_id = second["defect_id"].as_str().unwrap().to_string();
        defects
            .defect_triage(
                "cid-triage-2",
                &json!({
                    "defect_id": defect_two_id,
                    "target_development_task_id": development_task_id,
                    "idempotency_key": key("triage-2"),
                }),
            )
            .unwrap();
        let cycle_two = defects
            .rework_create_cycle(
                "cid-cycle-2",
                &json!({
                    "defect_id": defect_two_id,
                    "development_task_id": development_task_id,
                    "idempotency_key": key("cycle-2"),
                }),
            )
            .expect("rework.createCycle 2");
        let cycle_two_id = cycle_two["rework_cycle_id"].as_str().unwrap().to_string();
        let cancelled = defects
            .rework_transition(
                "cid-tr-cancel",
                &json!({
                    "rework_cycle_id": cycle_two_id,
                    "target_state": "cancelled",
                    "expected_version": 1,
                    "resolution_note": "Duplicate of another defect",
                    "idempotency_key": key("tr-cancel"),
                }),
            )
            .expect("rework.transition cancelled");
        assert_eq!(cancelled["state"], "cancelled");
        let rejected = defects
            .defect_get("cid-def-rejected", &json!({"id": defect_two_id}))
            .unwrap();
        assert_eq!(rejected["status"], "rejected");

        // Edge coverage for state machine.
        assert!(rework_transition_allowed("reopened", "assigned"));
        assert!(rework_transition_allowed("escalated", "assigned"));
        assert!(rework_transition_allowed("opened", "cancelled"));
        assert!(!rework_transition_allowed("closed", "cancelled"));
        assert!(!rework_transition_allowed("accepted_risk", "assigned"));

        // Real persisted rows + declared events.
        {
            let connection = rusqlite::Connection::open(&db_path).unwrap();
            let count = |event_type: &str| -> i64 {
                connection
                    .query_row(
                        "SELECT COUNT(*) FROM events WHERE event_type = ?1",
                        [event_type],
                        |row| row.get(0),
                    )
                    .unwrap()
            };
            assert_eq!(count("defect.created"), 2);
            // defect 1: triaged, in_rework, retesting, in_rework, escalated, accepted_risk
            // defect 2: triaged, in_rework, rejected
            assert_eq!(count("defect.state.changed"), 9);
            assert_eq!(count("rework.cycle.created"), 2);
            // cycle 1: 5 progress + reopened + escalated + accepted_risk
            // cycle 2: cancelled
            assert_eq!(count("rework.cycle.state.changed"), 9);
            let defect_rows: i64 = connection
                .query_row("SELECT COUNT(*) FROM defects", [], |row| row.get(0))
                .unwrap();
            assert_eq!(defect_rows, 2);
            let cycle_rows: i64 = connection
                .query_row("SELECT COUNT(*) FROM rework_cycles", [], |row| row.get(0))
                .unwrap();
            assert_eq!(cycle_rows, 2);
            let states: Vec<String> = connection
                .prepare("SELECT state FROM rework_cycles ORDER BY rework_cycle_id")
                .unwrap()
                .query_map([], |row| row.get(0))
                .unwrap()
                .map(Result::unwrap)
                .collect();
            assert!(states.contains(&"accepted_risk".to_string()));
            assert!(states.contains(&"cancelled".to_string()));
        }
    }
}
