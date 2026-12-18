//! M2 D4 development iteration + task claim runtime.
//!
//! Connects the declared-and-frozen `iteration.*` and `developmentTask.*`
//! commands (contracts/commands.yaml 1.7.0) to the tables that already exist in
//! migrations/0001_initial.sql — **no new migration, no DDL change and no
//! contract change**. Emits only the events declared in contracts/events.yaml
//! (`iteration.created`, `iteration.state.changed`, `development_task.created`,
//! `development_task.state.changed`, `development_task.claim.changed`).
//!
//! Minimal state machines:
//! - iteration: draft -> planned -> active -> review -> completed; any
//!   non-terminal -> cancelled
//! - task: created `ready`; claim: ready -> claimed; transition:
//!   claimed -> in_progress -> review -> done, plus blocked/failed/cancelled
//!   and releaseClaim: claimed/in_progress -> ready (claim released)
//!
//! Single active claim per task is enforced by the real partial unique index
//! `idx_dev_claim_single_active` plus an explicit guard.

use std::collections::BTreeMap;
use std::path::PathBuf;

use maestro_application::events as rule;
use maestro_infrastructure::sqlite::{
    Db, DbConfig, DbError, DbErrorCode, EventRepository, NewEvent,
};
use rusqlite::OptionalExtension;
use serde_json::{json, Value};

use crate::db::{
    begin_persistent, finish_persistent, read_idempotency_row, request_hash,
    scoped_idempotency_key, target_scope_for_path, DbCommandError, STATE_COMPLETED,
};
use crate::runtime::{now_ms, rfc3339_from_ms};

const EVENT_SOURCE: &str = "maestro-daemon";
const M0_TEAM_VERSION_ID: &str = "tv-m0-skeleton";

/// Development iteration + task claim access for one daemon instance.
pub struct TaskRuntime {
    db_path: PathBuf,
    instance_id: String,
}

impl TaskRuntime {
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
    // iteration.create / list / get / transition
    // ------------------------------------------------------------------
    pub fn iteration_create(
        &self,
        correlation_id: &str,
        params: &Value,
    ) -> Result<Value, DbCommandError> {
        const ALLOWED: [&str; 7] = [
            "work_item_id",
            "work_item_revision_id",
            "name",
            "goal",
            "exit_criteria",
            "scope",
            "idempotency_key",
        ];
        let object = params
            .as_object()
            .ok_or_else(|| invalid(correlation_id, "iteration.create requires an object"))?;
        if let Some(extra) = object.keys().find(|key| !ALLOWED.contains(&key.as_str())) {
            return Err(invalid(
                correlation_id,
                &format!("IterationCreate has an undeclared field: {extra}"),
            ));
        }
        let work_item_id = required_str(object, "work_item_id", correlation_id)?;
        let revision_id = required_str(object, "work_item_revision_id", correlation_id)?;
        let name = required_str(object, "name", correlation_id)?;
        let goal = required_str(object, "goal", correlation_id)?;
        let key = required_str(object, "idempotency_key", correlation_id)?;
        if name.trim().is_empty() || goal.trim().is_empty() || key.trim().is_empty() {
            return Err(invalid(
                correlation_id,
                "name, goal and idempotency_key must be non-empty",
            ));
        }
        let exit_criteria = string_array(object, "exit_criteria", correlation_id)?;
        if exit_criteria.is_empty() {
            return Err(invalid(
                correlation_id,
                "exit_criteria must contain at least one item",
            ));
        }
        let scope = string_array(object, "scope", correlation_id)?;

        let Some(db) = self.open() else {
            return Err(self.unavailable(correlation_id));
        };
        let revision_ok = db
            .with(|connection| {
                connection
                    .query_row(
                        "SELECT 1 FROM work_item_revisions WHERE work_item_id = ?1 \
                         AND work_item_revision_id = ?2",
                        rusqlite::params![work_item_id, revision_id],
                        |_| Ok(()),
                    )
                    .map(|_| true)
                    .or_else(|error| match error {
                        rusqlite::Error::QueryReturnedNoRows => Ok(false),
                        other => Err(DbError::sqlite(
                            DbErrorCode::EventReadFailed,
                            "revision lookup",
                            other,
                        )),
                    })
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        if !revision_ok {
            return Err(invalid(
                correlation_id,
                "work_item_revision_id does not belong to work_item_id",
            ));
        }

        let target_scope = target_scope_for_path(&self.db_path);
        let scoped = scoped_idempotency_key("iteration.create", &target_scope, key);
        let business = json!({
            "work_item_id": work_item_id,
            "work_item_revision_id": revision_id,
            "name": name,
            "goal": goal,
            "exit_criteria": exit_criteria,
            "scope": scope,
        });
        let hash = request_hash(business);
        if let Some(stored) = check_replay(&db, &scoped, &hash, "iteration.create", correlation_id)?
        {
            return Ok(stored);
        }
        if let Err(error) = begin_persistent(&db, &scoped, "iteration.create", &hash) {
            return Err(DbCommandError::from_db(error, correlation_id));
        }

        let now = rfc3339_from_ms(now_ms());
        let salt = salt_for(&self.instance_id, &hash);
        let iteration_id = format!("it-{salt}");
        let iteration_revision_id = format!("ir-{salt}");
        let written = db.with_mut(|connection| {
            let tx = connection
                .transaction()
                .map_err(|error| DbError::sqlite(DbErrorCode::EventAppendFailed, "begin tx", error))?;
            let iteration_no: i64 = tx
                .query_row(
                    "SELECT COALESCE(MAX(iteration_no), 0) + 1 FROM development_iterations \
                     WHERE work_item_id = ?1",
                    [work_item_id],
                    |row| row.get(0),
                )
                .map_err(|e| DbError::sqlite(DbErrorCode::EventAppendFailed, "iteration no", e))?;
            tx.execute(
                "INSERT INTO development_iterations (iteration_id, work_item_id, work_item_revision_id, \
                 iteration_no, current_revision_no, name, goal, scope_json, exit_criteria_json, status, created_at, updated_at) \
                 VALUES (?1, ?2, ?3, ?4, 1, ?5, ?6, ?7, ?8, 'draft', ?9, ?9)",
                rusqlite::params![
                    iteration_id,
                    work_item_id,
                    revision_id,
                    iteration_no,
                    name,
                    goal,
                    json!(scope).to_string(),
                    json!(exit_criteria).to_string(),
                    now
                ],
            )
            .map_err(|e| DbError::sqlite(DbErrorCode::EventAppendFailed, "insert iteration", e))?;
            tx.execute(
                "INSERT INTO development_iteration_revisions (iteration_revision_id, iteration_id, \
                 work_item_revision_id, revision_no, name, goal, scope_json, exit_criteria_json, status, created_at) \
                 VALUES (?1, ?2, ?3, 1, ?4, ?5, ?6, ?7, 'draft', ?8)",
                rusqlite::params![
                    iteration_revision_id,
                    iteration_id,
                    revision_id,
                    name,
                    goal,
                    json!(scope).to_string(),
                    json!(exit_criteria).to_string(),
                    now
                ],
            )
            .map_err(|e| DbError::sqlite(DbErrorCode::EventAppendFailed, "insert iteration rev", e))?;
            tx.commit().map_err(|error| {
                DbError::sqlite(DbErrorCode::EventAppendFailed, "commit tx", error)
            })?;
            Ok::<i64, DbError>(iteration_no)
        });
        let iteration_no = match written {
            Ok(value) => value,
            Err(error) => {
                let failure = json!({
                    "code": error.code().as_str(),
                    "message": error.to_string(),
                    "retryable": true,
                })
                .to_string();
                let _ =
                    finish_persistent(&db, &scoped, "iteration.create", &hash, &failure, "failed");
                return Err(DbCommandError::from_db(error, correlation_id));
            }
        };

        append_event(
            &db,
            "iteration.created",
            "development_iteration",
            &iteration_id,
            json!({
                "iteration_id": iteration_id,
                "work_item_id": work_item_id,
                "iteration_no": iteration_no,
            }),
            None,
            "created",
            &now,
            correlation_id,
        )?;

        let response = json!({
            "iteration_id": iteration_id,
            "work_item_id": work_item_id,
            "iteration_no": iteration_no,
            "name": name,
            "status": "draft",
            "exit_criteria": exit_criteria,
        });
        finish_ok(
            &db,
            &scoped,
            "iteration.create",
            &hash,
            &response,
            correlation_id,
        )?;
        Ok(response)
    }

    pub fn iteration_list(
        &self,
        correlation_id: &str,
        params: &Value,
    ) -> Result<Value, DbCommandError> {
        let page_size = list_page_size(correlation_id, params)?;
        let Some(db) = self.open() else {
            return Err(self.unavailable(correlation_id));
        };
        let items = db
            .with(|connection| {
                let mut statement = connection
                    .prepare(
                        "SELECT iteration_id, work_item_id, iteration_no, name, status, exit_criteria_json \
                         FROM development_iterations ORDER BY created_at ASC, iteration_id ASC LIMIT ?1",
                    )
                    .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "prepare list", e))?;
                let mapped = statement
                    .query_map([page_size], |row| {
                        Ok((
                            row.get::<_, String>(0)?,
                            row.get::<_, String>(1)?,
                            row.get::<_, i64>(2)?,
                            row.get::<_, String>(3)?,
                            row.get::<_, String>(4)?,
                            row.get::<_, String>(5)?,
                        ))
                    })
                    .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "query list", e))?;
                let mut out = Vec::new();
                for row in mapped {
                    let (id, item, no, name, status, criteria) = row
                        .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "read row", e))?;
                    out.push(iteration_view(&id, &item, no, &name, &status, &criteria));
                }
                Ok::<Vec<Value>, DbError>(out)
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        Ok(json!({ "items": items }))
    }

    pub fn iteration_get(
        &self,
        correlation_id: &str,
        params: &Value,
    ) -> Result<Value, DbCommandError> {
        let id = id_param(correlation_id, params, "get")?;
        let Some(db) = self.open() else {
            return Err(self.unavailable(correlation_id));
        };
        let row = db
            .with(|connection| {
                connection
                    .query_row(
                        "SELECT iteration_id, work_item_id, iteration_no, name, status, exit_criteria_json, current_revision_no \
                         FROM development_iterations WHERE iteration_id = ?1",
                        [&id],
                        |row| {
                            Ok((
                                row.get::<_, String>(0)?,
                                row.get::<_, String>(1)?,
                                row.get::<_, i64>(2)?,
                                row.get::<_, String>(3)?,
                                row.get::<_, String>(4)?,
                                row.get::<_, String>(5)?,
                                row.get::<_, i64>(6)?,
                            ))
                        },
                    )
                    .map(Some)
                    .or_else(|error| match error {
                        rusqlite::Error::QueryReturnedNoRows => Ok(None),
                        other => Err(DbError::sqlite(
                            DbErrorCode::EventReadFailed,
                            "read iteration",
                            other,
                        )),
                    })
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        let Some((id, item, no, name, status, criteria, _rev)) = row else {
            return Err(invalid(correlation_id, "iteration id does not exist"));
        };
        Ok(iteration_view(&id, &item, no, &name, &status, &criteria))
    }

    pub fn iteration_transition(
        &self,
        correlation_id: &str,
        params: &Value,
    ) -> Result<Value, DbCommandError> {
        let object = params
            .as_object()
            .ok_or_else(|| invalid(correlation_id, "iteration.transition requires an object"))?;
        const ALLOWED: [&str; 5] = [
            "id",
            "target_state",
            "expected_version",
            "reason",
            "idempotency_key",
        ];
        if let Some(extra) = object.keys().find(|key| !ALLOWED.contains(&key.as_str())) {
            return Err(invalid(
                correlation_id,
                &format!("TransitionRequest has an undeclared field: {extra}"),
            ));
        }
        let id = required_str(object, "id", correlation_id)?;
        let target = required_str(object, "target_state", correlation_id)?;
        let expected = object
            .get("expected_version")
            .and_then(Value::as_i64)
            .ok_or_else(|| invalid(correlation_id, "expected_version must be an integer"))?;
        if let Some(reason) = object.get("reason") {
            if !reason.is_string() {
                return Err(invalid(correlation_id, "reason must be a string"));
            }
        }
        let key = required_str(object, "idempotency_key", correlation_id)?;
        if key.trim().is_empty() {
            return Err(invalid(correlation_id, "idempotency_key must not be empty"));
        }
        let Some(db) = self.open() else {
            return Err(self.unavailable(correlation_id));
        };
        let scope = target_scope_for_path(&self.db_path);
        let scoped = scoped_idempotency_key("iteration.transition", &scope, key);
        let business = json!({ "id": id, "target_state": target, "expected_version": expected });
        let hash = request_hash(business);
        if let Some(stored) =
            check_replay(&db, &scoped, &hash, "iteration.transition", correlation_id)?
        {
            return Ok(stored);
        }
        let row = db
            .with(|connection| {
                connection
                    .query_row(
                        "SELECT iteration_id, work_item_id, iteration_no, name, status, exit_criteria_json, current_revision_no \
                         FROM development_iterations WHERE iteration_id = ?1",
                        [id],
                        |row| {
                            Ok((
                                row.get::<_, String>(0)?,
                                row.get::<_, String>(1)?,
                                row.get::<_, i64>(2)?,
                                row.get::<_, String>(3)?,
                                row.get::<_, String>(4)?,
                                row.get::<_, String>(5)?,
                                row.get::<_, i64>(6)?,
                            ))
                        },
                    )
                    .map(Some)
                    .or_else(|error| match error {
                        rusqlite::Error::QueryReturnedNoRows => Ok(None),
                        other => Err(DbError::sqlite(
                            DbErrorCode::EventReadFailed,
                            "read iteration",
                            other,
                        )),
                    })
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        let Some((id, item, no, name, previous, criteria, revision_no)) = row else {
            return Err(invalid(correlation_id, "iteration id does not exist"));
        };
        if expected != revision_no {
            return Err(invalid(
                correlation_id,
                "expected_version does not match the iteration revision",
            ));
        }
        if !iteration_transition_allowed(&previous, target) {
            return Err(invalid(
                correlation_id,
                &format!("iteration cannot transition from {previous} to {target}"),
            ));
        }
        if let Err(error) = begin_persistent(&db, &scoped, "iteration.transition", &hash) {
            return Err(DbCommandError::from_db(error, correlation_id));
        }
        let now = rfc3339_from_ms(now_ms());
        let written = db.with_mut(|connection| {
            let tx = connection
                .transaction()
                .map_err(|error| DbError::sqlite(DbErrorCode::EventAppendFailed, "begin tx", error))?;
            tx.execute(
                "UPDATE development_iterations SET status = ?1, updated_at = ?2 WHERE iteration_id = ?3",
                rusqlite::params![target, now, id],
            )
            .map_err(|e| DbError::sqlite(DbErrorCode::EventAppendFailed, "update iteration", e))?;
            tx.execute(
                "UPDATE development_iteration_revisions SET status = ?1 WHERE iteration_id = ?2",
                rusqlite::params![target, id],
            )
            .map_err(|e| DbError::sqlite(DbErrorCode::EventAppendFailed, "update iteration rev", e))?;
            tx.commit().map_err(|error| {
                DbError::sqlite(DbErrorCode::EventAppendFailed, "commit tx", error)
            })?;
            Ok::<(), DbError>(())
        });
        if let Err(error) = written {
            let failure = json!({
                "code": error.code().as_str(),
                "message": error.to_string(),
                "retryable": true,
            })
            .to_string();
            let _ = finish_persistent(
                &db,
                &scoped,
                "iteration.transition",
                &hash,
                &failure,
                "failed",
            );
            return Err(DbCommandError::from_db(error, correlation_id));
        }
        append_event(
            &db,
            "iteration.state.changed",
            "development_iteration",
            &id,
            json!({
                "iteration_id": id,
                "previous_state": previous,
                "state": target,
            }),
            Some(&previous),
            target,
            &now,
            correlation_id,
        )?;
        let response = iteration_view(&id, &item, no, &name, target, &criteria);
        finish_ok(
            &db,
            &scoped,
            "iteration.transition",
            &hash,
            &response,
            correlation_id,
        )?;
        Ok(response)
    }

    // ------------------------------------------------------------------
    // developmentTask.createBatch / list / get
    // ------------------------------------------------------------------
    pub fn task_create_batch(
        &self,
        correlation_id: &str,
        params: &Value,
    ) -> Result<Value, DbCommandError> {
        let object = params.as_object().ok_or_else(|| {
            invalid(
                correlation_id,
                "developmentTask.createBatch requires an object",
            )
        })?;
        const ALLOWED: [&str; 4] = ["work_item_id", "iteration_id", "tasks", "idempotency_key"];
        if let Some(extra) = object.keys().find(|key| !ALLOWED.contains(&key.as_str())) {
            return Err(invalid(
                correlation_id,
                &format!("DevelopmentTaskBatchCreate has an undeclared field: {extra}"),
            ));
        }
        let work_item_id = required_str(object, "work_item_id", correlation_id)?;
        let iteration_id = required_str(object, "iteration_id", correlation_id)?;
        let key = required_str(object, "idempotency_key", correlation_id)?;
        if key.trim().is_empty() {
            return Err(invalid(correlation_id, "idempotency_key must not be empty"));
        }
        let tasks = object
            .get("tasks")
            .and_then(Value::as_array)
            .ok_or_else(|| invalid(correlation_id, "tasks must be an array"))?;
        if tasks.is_empty() {
            return Err(invalid(
                correlation_id,
                "tasks must contain at least one item",
            ));
        }
        const TASK_ALLOWED: [&str; 10] = [
            "task_key",
            "title",
            "iteration_id",
            "description",
            "scope",
            "non_goals",
            "dependency_task_keys",
            "required_role_version_id",
            "estimate_points",
            "acceptance_criteria",
        ];
        let mut keys = std::collections::BTreeSet::new();
        let mut parsed: Vec<Value> = Vec::new();
        for task in tasks {
            let entry = task
                .as_object()
                .ok_or_else(|| invalid(correlation_id, "tasks entry must be an object"))?;
            if let Some(extra) = entry
                .keys()
                .find(|field| !TASK_ALLOWED.contains(&field.as_str()))
            {
                return Err(invalid(
                    correlation_id,
                    &format!("DevelopmentTaskInput has an undeclared field: {extra}"),
                ));
            }
            let task_key = required_str(entry, "task_key", correlation_id)?;
            if task_key.trim().is_empty() {
                return Err(invalid(correlation_id, "task_key must not be empty"));
            }
            if !keys.insert(task_key.to_string()) {
                return Err(invalid(
                    correlation_id,
                    "task_key must be unique in the batch",
                ));
            }
            let title = required_str(entry, "title", correlation_id)?;
            if title.trim().is_empty() {
                return Err(invalid(correlation_id, "title must not be empty"));
            }
            let task_iteration = required_str(entry, "iteration_id", correlation_id)?;
            if task_iteration != iteration_id {
                return Err(invalid(
                    correlation_id,
                    "tasks.iteration_id must match the batch iteration_id",
                ));
            }
            let criteria = string_array(entry, "acceptance_criteria", correlation_id)?;
            if criteria.is_empty() {
                return Err(invalid(
                    correlation_id,
                    "acceptance_criteria must contain at least one item",
                ));
            }
            let estimate = match entry.get("estimate_points") {
                None | Some(Value::Null) => None,
                Some(value) => {
                    let Some(points) = value.as_i64() else {
                        return Err(invalid(
                            correlation_id,
                            "estimate_points must be an integer",
                        ));
                    };
                    if !(1..=21).contains(&points) {
                        return Err(invalid(correlation_id, "estimate_points must be in 1..=21"));
                    }
                    Some(points)
                }
            };
            let role_version = match entry.get("required_role_version_id") {
                None | Some(Value::Null) => None,
                Some(value) => Some(
                    value
                        .as_str()
                        .ok_or_else(|| {
                            invalid(
                                correlation_id,
                                "required_role_version_id must be a string or null",
                            )
                        })?
                        .to_string(),
                ),
            };
            parsed.push(json!({
                "task_key": task_key,
                "title": title,
                "description": entry.get("description").and_then(Value::as_str).unwrap_or(""),
                "scope": string_array(entry, "scope", correlation_id)?,
                "non_goals": string_array(entry, "non_goals", correlation_id)?,
                "dependency_task_keys": string_array(entry, "dependency_task_keys", correlation_id)?,
                "acceptance_criteria": criteria,
                "estimate_points": estimate,
                "required_role_version_id": role_version,
            }));
        }
        let Some(db) = self.open() else {
            return Err(self.unavailable(correlation_id));
        };
        let scope = target_scope_for_path(&self.db_path);
        let scoped = scoped_idempotency_key("developmentTask.createBatch", &scope, key);
        let business = json!({
            "work_item_id": work_item_id,
            "iteration_id": iteration_id,
            "tasks": parsed,
        });
        let hash = request_hash(business);
        if let Some(stored) = check_replay(
            &db,
            &scoped,
            &hash,
            "developmentTask.createBatch",
            correlation_id,
        )? {
            return Ok(stored);
        }
        let iteration = db
            .with(|connection| {
                connection
                    .query_row(
                        "SELECT work_item_id, work_item_revision_id, \
                         (SELECT iteration_revision_id FROM development_iteration_revisions \
                          WHERE iteration_id = development_iterations.iteration_id \
                          ORDER BY revision_no DESC LIMIT 1) \
                         FROM development_iterations WHERE iteration_id = ?1",
                        [iteration_id],
                        |row| {
                            Ok((
                                row.get::<_, String>(0)?,
                                row.get::<_, String>(1)?,
                                row.get::<_, Option<String>>(2)?,
                            ))
                        },
                    )
                    .map(Some)
                    .or_else(|error| match error {
                        rusqlite::Error::QueryReturnedNoRows => Ok(None),
                        other => Err(DbError::sqlite(
                            DbErrorCode::EventReadFailed,
                            "read iteration",
                            other,
                        )),
                    })
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        let Some((iter_item, work_item_revision_id, iteration_revision_id)) = iteration else {
            return Err(invalid(correlation_id, "iteration id does not exist"));
        };
        if iter_item != work_item_id {
            return Err(invalid(
                correlation_id,
                "iteration_id does not belong to work_item_id",
            ));
        }
        let Some(iteration_revision_id) = iteration_revision_id else {
            return Err(invalid(
                correlation_id,
                "iteration has no persisted revision row",
            ));
        };
        // Existing tasks of this work item: their keys must stay unique and a
        // dependency may point at their latest persisted revision.
        let existing_tasks: BTreeMap<String, String> = db
            .with(|connection| {
                let mut statement = connection
                    .prepare(
                        "SELECT t.task_key, \
                         (SELECT r.development_task_revision_id FROM development_task_revisions r \
                          WHERE r.development_task_id = t.development_task_id \
                          ORDER BY r.revision_no DESC LIMIT 1) \
                         FROM development_tasks t WHERE t.work_item_id = ?1",
                    )
                    .map_err(|e| {
                        DbError::sqlite(DbErrorCode::EventReadFailed, "prepare existing tasks", e)
                    })?;
                let mapped = statement
                    .query_map([work_item_id], |row| {
                        Ok((row.get::<_, String>(0)?, row.get::<_, Option<String>>(1)?))
                    })
                    .map_err(|e| {
                        DbError::sqlite(DbErrorCode::EventReadFailed, "query existing tasks", e)
                    })?;
                let mut out = BTreeMap::new();
                for row in mapped {
                    let (key, revision) = row.map_err(|e| {
                        DbError::sqlite(DbErrorCode::EventReadFailed, "read existing task", e)
                    })?;
                    if let Some(revision) = revision {
                        out.insert(key, revision);
                    }
                }
                Ok::<BTreeMap<String, String>, DbError>(out)
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        // Reject task_keys that already exist for this work item.
        for entry in &parsed {
            let task_key = entry["task_key"].as_str().unwrap_or("");
            if existing_tasks.contains_key(task_key) {
                return Err(invalid(
                    correlation_id,
                    "task_key already exists for this work item",
                ));
            }
        }

        if let Err(error) = begin_persistent(&db, &scoped, "developmentTask.createBatch", &hash) {
            return Err(DbCommandError::from_db(error, correlation_id));
        }

        let now = rfc3339_from_ms(now_ms());
        let salt = salt_for(&self.instance_id, &hash);
        let mut created_ids: Vec<String> = Vec::new();
        let mut task_ids_by_key: BTreeMap<String, String> = BTreeMap::new();
        let mut revision_ids_by_key: BTreeMap<String, String> = BTreeMap::new();
        for (index, entry) in parsed.iter().enumerate() {
            let task_key = entry["task_key"].as_str().unwrap_or("").to_string();
            let task_id = format!("dt-{salt}-{index}");
            let revision_id = format!("dtr-{salt}-{index}");
            task_ids_by_key.insert(task_key.clone(), task_id.clone());
            revision_ids_by_key.insert(task_key, revision_id.clone());
            created_ids.push(task_id);
        }
        // Validate dependency references point at tasks in this batch.
        for entry in &parsed {
            for dep in entry["dependency_task_keys"]
                .as_array()
                .cloned()
                .unwrap_or_default()
            {
                let Some(dep_key) = dep.as_str() else {
                    return Err(invalid(
                        correlation_id,
                        "dependency_task_keys must be strings",
                    ));
                };
                if dep_key == entry["task_key"].as_str().unwrap_or("") {
                    return Err(invalid(correlation_id, "a task cannot depend on itself"));
                }
                if !task_ids_by_key.contains_key(dep_key) && !existing_tasks.contains_key(dep_key) {
                    return Err(invalid(
                        correlation_id,
                        "dependency_task_keys references an unknown task",
                    ));
                }
            }
        }

        let written = db.with_mut(|connection| {
            let tx = connection
                .transaction()
                .map_err(|error| DbError::sqlite(DbErrorCode::EventAppendFailed, "begin tx", error))?;
            for (index, entry) in parsed.iter().enumerate() {
                let task_key = entry["task_key"].as_str().unwrap_or("");
                let title = entry["title"].as_str().unwrap_or("");
                let description = entry["description"].as_str().unwrap_or("");
                let criteria = entry["acceptance_criteria"].to_string();
                let task_id = format!("dt-{salt}-{index}");
                let revision_id = format!("dtr-{salt}-{index}");
                tx.execute(
                    "INSERT INTO development_tasks (development_task_id, work_item_id, work_item_revision_id, \
                     iteration_id, task_key, title, description, scope_json, non_goals_json, \
                     acceptance_criteria_json, status, current_revision_no, created_at, updated_at) \
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 'ready', 1, ?11, ?11)",
                    rusqlite::params![
                        task_id,
                        work_item_id,
                        work_item_revision_id,
                        iteration_id,
                        task_key,
                        title,
                        description,
                        entry["scope"].to_string(),
                        entry["non_goals"].to_string(),
                        criteria,
                        now
                    ],
                )
                .map_err(|e| DbError::sqlite(DbErrorCode::EventAppendFailed, "insert task", e))?;
                tx.execute(
                    "INSERT INTO development_task_revisions (development_task_revision_id, development_task_id, \
                     revision_no, work_item_revision_id, iteration_id, iteration_revision_id, title, description, \
                     scope_json, non_goals_json, task_type, priority, acceptance_criteria_json, \
                     required_role_version_id, estimate_points, created_at) \
                     VALUES (?1, ?2, 1, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 'implementation', 'normal', ?10, ?11, ?12, ?13)",
                    rusqlite::params![
                        revision_id,
                        task_id,
                        work_item_revision_id,
                        iteration_id,
                        iteration_revision_id,
                        title,
                        description,
                        entry["scope"].to_string(),
                        entry["non_goals"].to_string(),
                        criteria,
                        entry["required_role_version_id"].as_str(),
                        entry["estimate_points"].as_i64(),
                        now
                    ],
                )
                .map_err(|e| DbError::sqlite(DbErrorCode::EventAppendFailed, "insert task rev", e))?;
            }
            // Dependencies after all task revisions exist.
            for (index, entry) in parsed.iter().enumerate() {
                let revision_id = format!("dtr-{salt}-{index}");
                for dep in entry["dependency_task_keys"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default()
                {
                    let dep_key = dep.as_str().unwrap_or("");
                    let dep_revision = revision_ids_by_key
                        .get(dep_key)
                        .or_else(|| existing_tasks.get(dep_key))
                        .cloned()
                        .unwrap_or_default();
                    tx.execute(
                        "INSERT INTO development_task_revision_dependencies (development_task_revision_id, \
                         depends_on_task_revision_id, work_item_revision_id, created_at) \
                         VALUES (?1, ?2, ?3, ?4)",
                        rusqlite::params![revision_id, dep_revision, work_item_revision_id, now],
                    )
                    .map_err(|e| {
                        DbError::sqlite(
                            DbErrorCode::EventAppendFailed,
                            "insert task dependency",
                            e,
                        )
                    })?;
                }
            }
            tx.commit().map_err(|error| {
                DbError::sqlite(DbErrorCode::EventAppendFailed, "commit tx", error)
            })?;
            Ok::<(), DbError>(())
        });
        if let Err(error) = written {
            let failure = json!({
                "code": error.code().as_str(),
                "message": error.to_string(),
                "retryable": true,
            })
            .to_string();
            let _ = finish_persistent(
                &db,
                &scoped,
                "developmentTask.createBatch",
                &hash,
                &failure,
                "failed",
            );
            return Err(DbCommandError::from_db(error, correlation_id));
        }
        for task_id in &created_ids {
            append_event(
                &db,
                "development_task.created",
                "development_task",
                task_id,
                json!({
                    "development_task_id": task_id,
                    "iteration_id": iteration_id,
                }),
                None,
                "created",
                &now,
                correlation_id,
            )?;
        }
        let response = json!({
            "created_task_ids": created_ids,
            "validation": { "valid": true, "errors": [], "warnings": [] },
        });
        finish_ok(
            &db,
            &scoped,
            "developmentTask.createBatch",
            &hash,
            &response,
            correlation_id,
        )?;
        Ok(response)
    }

    pub fn task_list(&self, correlation_id: &str, params: &Value) -> Result<Value, DbCommandError> {
        let object = params
            .as_object()
            .ok_or_else(|| invalid(correlation_id, "developmentTask.list requires an object"))?;
        const ALLOWED: [&str; 4] = ["work_item_id", "iteration_id", "state", "assignee_id"];
        if let Some(extra) = object.keys().find(|key| !ALLOWED.contains(&key.as_str())) {
            return Err(invalid(
                correlation_id,
                &format!("DevelopmentTaskListRequest has an undeclared field: {extra}"),
            ));
        }
        let opt = |key: &str| -> Result<Option<String>, DbCommandError> {
            match object.get(key) {
                None | Some(Value::Null) => Ok(None),
                Some(value) => value
                    .as_str()
                    .map(|text| Some(text.to_string()))
                    .ok_or_else(|| invalid(correlation_id, &format!("{key} must be a string"))),
            }
        };
        let work_item = opt("work_item_id")?;
        let iteration = opt("iteration_id")?;
        let state = opt("state")?;
        let assignee = opt("assignee_id")?;
        let Some(db) = self.open() else {
            return Err(self.unavailable(correlation_id));
        };
        let items = db
            .with(|connection| {
                let mut statement = connection
                    .prepare(
                        "SELECT development_task_id, iteration_id, task_key, title, status, current_revision_no \
                         FROM development_tasks WHERE (?1 IS NULL OR work_item_id = ?1) \
                         AND (?2 IS NULL OR iteration_id = ?2) AND (?3 IS NULL OR status = ?3) \
                         AND (?4 IS NULL OR EXISTS(SELECT 1 FROM development_task_claims c \
                           WHERE c.development_task_id = development_tasks.development_task_id \
                           AND c.claim_state = 'active' AND c.employee_id = ?4)) \
                         ORDER BY created_at ASC, development_task_id ASC LIMIT 100",
                    )
                    .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "prepare tasks", e))?;
                let mapped = statement
                    .query_map(
                        rusqlite::params![work_item, iteration, state, assignee],
                        |row| {
                            Ok(task_view(
                                &row.get::<_, String>(0)?,
                                &row.get::<_, String>(1)?,
                                &row.get::<_, String>(2)?,
                                &row.get::<_, String>(3)?,
                                &row.get::<_, String>(4)?,
                                row.get::<_, i64>(5)?,
                            ))
                        },
                    )
                    .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "query tasks", e))?;
                let mut out = Vec::new();
                for row in mapped {
                    out.push(row.map_err(|e| {
                        DbError::sqlite(DbErrorCode::EventReadFailed, "read task", e)
                    })?);
                }
                Ok::<Vec<Value>, DbError>(out)
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        Ok(json!({ "items": items }))
    }

    pub fn task_get(&self, correlation_id: &str, params: &Value) -> Result<Value, DbCommandError> {
        let id = id_param(correlation_id, params, "get")?;
        let Some(db) = self.open() else {
            return Err(self.unavailable(correlation_id));
        };
        let task = db
            .with(|connection| {
                connection
                    .query_row(
                        "SELECT development_task_id, iteration_id, task_key, title, status, current_revision_no \
                         FROM development_tasks WHERE development_task_id = ?1",
                        [&id],
                        |row| {
                            Ok(task_view(
                                &row.get::<_, String>(0)?,
                                &row.get::<_, String>(1)?,
                                &row.get::<_, String>(2)?,
                                &row.get::<_, String>(3)?,
                                &row.get::<_, String>(4)?,
                                row.get::<_, i64>(5)?,
                            ))
                        },
                    )
                    .map(Some)
                    .or_else(|error| match error {
                        rusqlite::Error::QueryReturnedNoRows => Ok(None),
                        other => Err(DbError::sqlite(
                            DbErrorCode::EventReadFailed,
                            "read task",
                            other,
                        )),
                    })
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        let Some(task) = task else {
            return Err(invalid(
                correlation_id,
                "development task id does not exist",
            ));
        };
        let (claims, dependencies) = db
            .with(|connection| {
                let mut claim_stmt = connection
                    .prepare(
                        "SELECT claim_id, claim_state, employee_id, claimed_at, expires_at, released_at \
                         FROM development_task_claims WHERE development_task_id = ?1 ORDER BY claimed_at ASC",
                    )
                    .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "prepare claims", e))?;
                let claim_rows = claim_stmt
                    .query_map([&id], |row| {
                        let mut claim = json!({
                            "claim_id": row.get::<_, String>(0)?,
                            "state": row.get::<_, String>(1)?,
                            "employee_id": row.get::<_, String>(2)?,
                        });
                        if let Some(claimed_at) = row.get::<_, Option<String>>(3)? {
                            claim["claimed_at"] = json!(claimed_at);
                        }
                        if let Some(expires_at) = row.get::<_, Option<String>>(4)? {
                            claim["expires_at"] = json!(expires_at);
                        }
                        if let Some(released_at) = row.get::<_, Option<String>>(5)? {
                            claim["released_at"] = json!(released_at);
                        }
                        Ok(claim)
                    })
                    .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "query claims", e))?;
                let mut claims = Vec::new();
                for row in claim_rows {
                    claims.push(row.map_err(|e| {
                        DbError::sqlite(DbErrorCode::EventReadFailed, "read claim", e)
                    })?);
                }
                let mut dep_stmt = connection
                    .prepare(
                        "SELECT t.development_task_id, t.task_key FROM development_task_revision_dependencies d \
                         JOIN development_task_revisions r2 ON r2.development_task_revision_id = d.depends_on_task_revision_id \
                         JOIN development_tasks t ON t.development_task_id = r2.development_task_id \
                         WHERE d.development_task_revision_id = (SELECT development_task_revision_id \
                           FROM development_task_revisions WHERE development_task_id = ?1 \
                           ORDER BY revision_no DESC LIMIT 1)",
                    )
                    .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "prepare deps", e))?;
                let dep_rows = dep_stmt
                    .query_map([&id], |row| {
                        Ok(json!({
                            "development_task_id": row.get::<_, String>(0)?,
                            "task_key": row.get::<_, String>(1)?,
                        }))
                    })
                    .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "query deps", e))?;
                let mut dependencies = Vec::new();
                for row in dep_rows {
                    dependencies.push(row.map_err(|e| {
                        DbError::sqlite(DbErrorCode::EventReadFailed, "read dep", e)
                    })?);
                }
                Ok::<_, DbError>((claims, dependencies))
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        Ok(json!({
            "task": task,
            "dependencies": dependencies,
            "claims": claims,
            "executions": [],
        }))
    }

    // ------------------------------------------------------------------
    // developmentTask.claim / transition / releaseClaim
    // ------------------------------------------------------------------
    pub fn task_claim(
        &self,
        correlation_id: &str,
        params: &Value,
    ) -> Result<Value, DbCommandError> {
        let object = params
            .as_object()
            .ok_or_else(|| invalid(correlation_id, "developmentTask.claim requires an object"))?;
        const ALLOWED: [&str; 5] = [
            "development_task_id",
            "employee_id",
            "team_member_id",
            "ttl_seconds",
            "idempotency_key",
        ];
        if let Some(extra) = object.keys().find(|key| !ALLOWED.contains(&key.as_str())) {
            return Err(invalid(
                correlation_id,
                &format!("ClaimRequest has an undeclared field: {extra}"),
            ));
        }
        let task_id = required_str(object, "development_task_id", correlation_id)?;
        let employee_id = required_str(object, "employee_id", correlation_id)?;
        let key = required_str(object, "idempotency_key", correlation_id)?;
        if task_id.trim().is_empty() || employee_id.trim().is_empty() || key.trim().is_empty() {
            return Err(invalid(
                correlation_id,
                "development_task_id, employee_id and idempotency_key must be non-empty",
            ));
        }
        let ttl: i64 = match object.get("ttl_seconds") {
            None | Some(Value::Null) => 600,
            Some(value) => {
                let Some(seconds) = value.as_i64() else {
                    return Err(invalid(correlation_id, "ttl_seconds must be an integer"));
                };
                if !(1..=86_400).contains(&seconds) {
                    return Err(invalid(correlation_id, "ttl_seconds must be in 1..=86400"));
                }
                seconds
            }
        };
        let requested_member = match object.get("team_member_id") {
            None | Some(Value::Null) => None,
            Some(Value::String(value)) if !value.trim().is_empty() => Some(value.clone()),
            Some(Value::String(_)) => {
                return Err(invalid(correlation_id, "team_member_id must not be empty"));
            }
            Some(_) => {
                return Err(invalid(
                    correlation_id,
                    "team_member_id must be a string or null",
                ));
            }
        };
        let Some(db) = self.open() else {
            return Err(self.unavailable(correlation_id));
        };
        let scope = target_scope_for_path(&self.db_path);
        let scoped = scoped_idempotency_key("developmentTask.claim", &scope, key);
        let business = json!({
            "development_task_id": task_id,
            "employee_id": employee_id,
            "ttl_seconds": ttl,
        });
        let hash = request_hash(business);
        if let Some(stored) =
            check_replay(&db, &scoped, &hash, "developmentTask.claim", correlation_id)?
        {
            return Ok(stored);
        }
        let task = db
            .with(|connection| {
                connection
                    .query_row(
                        "SELECT status, (SELECT development_task_revision_id FROM development_task_revisions \
                          WHERE development_task_id = development_tasks.development_task_id \
                          ORDER BY revision_no DESC LIMIT 1) FROM development_tasks WHERE development_task_id = ?1",
                        [task_id],
                        |row| {
                            Ok((
                                row.get::<_, String>(0)?,
                                row.get::<_, Option<String>>(1)?,
                            ))
                        },
                    )
                    .map(Some)
                    .or_else(|error| match error {
                        rusqlite::Error::QueryReturnedNoRows => Ok(None),
                        other => Err(DbError::sqlite(
                            DbErrorCode::EventReadFailed,
                            "read task",
                            other,
                        )),
                    })
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        let Some((previous, task_revision_id)) = task else {
            return Err(invalid(
                correlation_id,
                "development task id does not exist",
            ));
        };
        let Some(task_revision_id) = task_revision_id else {
            return Err(invalid(
                correlation_id,
                "development task has no persisted revision row",
            ));
        };
        let employee = db
            .with(|connection| {
                connection
                    .query_row(
                        "SELECT enabled FROM employee_profiles WHERE employee_id = ?1",
                        [employee_id],
                        |row| row.get::<_, i64>(0),
                    )
                    .map(Some)
                    .or_else(|error| match error {
                        rusqlite::Error::QueryReturnedNoRows => Ok(None),
                        other => Err(DbError::sqlite(
                            DbErrorCode::EventReadFailed,
                            "read employee",
                            other,
                        )),
                    })
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        let Some(enabled) = employee else {
            return Err(invalid(correlation_id, "employee_id does not exist"));
        };
        if enabled == 0 {
            return Err(invalid(correlation_id, "employee is disabled"));
        }
        if previous != "ready" {
            return Err(DbCommandError::conflict(
                format!("development task is {previous}; only ready tasks can be claimed"),
                false,
                correlation_id,
            ));
        }
        // The real schema trigger requires every claim to name an enabled team
        // member from the task's team snapshot. Resolve (or validate) that
        // member from the persisted rows instead of trusting the caller.
        let snapshot = db
            .with(|connection| {
                connection
                    .query_row(
                        "SELECT wr.team_version_id, \
                         (SELECT tm.team_member_id FROM team_version_members tm \
                          WHERE tm.team_version_id = wr.team_version_id AND tm.employee_id = ?2 AND tm.enabled = 1), \
                         dr.required_role_version_id, \
                         (SELECT tm.team_member_id FROM team_version_members tm \
                          WHERE tm.team_member_id = ?3 AND tm.team_version_id = wr.team_version_id \
                          AND tm.employee_id = ?2 AND tm.enabled = 1) \
                         FROM development_task_revisions dr \
                         JOIN work_item_revisions wr ON wr.work_item_revision_id = dr.work_item_revision_id \
                         WHERE dr.development_task_revision_id = ?1",
                        rusqlite::params![
                            task_revision_id,
                            employee_id,
                            requested_member.as_deref()
                        ],
                        |row| {
                            Ok((
                                row.get::<_, String>(0)?,
                                row.get::<_, Option<String>>(1)?,
                                row.get::<_, Option<String>>(2)?,
                                row.get::<_, Option<String>>(3)?,
                            ))
                        },
                    )
                    .map(Some)
                    .or_else(|error| match error {
                        rusqlite::Error::QueryReturnedNoRows => Ok(None),
                        other => Err(DbError::sqlite(
                            DbErrorCode::EventReadFailed,
                            "read team snapshot",
                            other,
                        )),
                    })
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        let Some((team_version_id, existing_member, required_role_version, requested_valid)) =
            snapshot
        else {
            return Err(invalid(
                correlation_id,
                "development task revision has no team snapshot",
            ));
        };
        if let Some(requested) = &requested_member {
            if requested_valid.as_deref() != Some(requested.as_str()) {
                return Err(invalid(
                    correlation_id,
                    "team_member_id is not an enabled member of the task team snapshot for this employee",
                ));
            }
        }
        let resolved_member = match (&requested_member, &existing_member) {
            (Some(requested), _) => Some(requested.clone()),
            (None, Some(existing)) => Some(existing.clone()),
            // M0 has a single fixed default team snapshot; employees join it
            // lazily on their first claim so the trigger sees a real member.
            (None, None) if team_version_id == M0_TEAM_VERSION_ID => None,
            (None, None) => {
                return Err(invalid(
                    correlation_id,
                    "employee is not an enabled member of the task team snapshot",
                ));
            }
        };
        if let Some(role_version) = &required_role_version {
            let Some(member) = &resolved_member else {
                return Err(invalid(
                    correlation_id,
                    "employee is not qualified for the required role version",
                ));
            };
            let qualified = db
                .with(|connection| {
                    Ok(connection
                        .query_row(
                            "SELECT 1 FROM team_member_role_qualifications \
                             WHERE team_member_id = ?1 AND role_version_id = ?2",
                            rusqlite::params![member, role_version],
                            |_| Ok(()),
                        )
                        .is_ok())
                })
                .map_err(|error: DbError| DbCommandError::from_db(error, correlation_id))?;
            if !qualified {
                return Err(invalid(
                    correlation_id,
                    "team member is not qualified for the required role version",
                ));
            }
        }
        if let Err(error) = begin_persistent(&db, &scoped, "developmentTask.claim", &hash) {
            return Err(DbCommandError::from_db(error, correlation_id));
        }
        let now_ms_value = now_ms();
        let now = rfc3339_from_ms(now_ms_value);
        let expires_at = rfc3339_from_ms(now_ms_value + (ttl as u64) * 1000);
        let claim_id = format!("cl-{}", salt_for(&self.instance_id, &scoped));
        let written = db.with_mut(|connection| {
            let tx = connection
                .transaction()
                .map_err(|error| DbError::sqlite(DbErrorCode::EventAppendFailed, "begin tx", error))?;
            let active: i64 = tx
                .query_row(
                    "SELECT COUNT(*) FROM development_task_claims WHERE development_task_id = ?1 AND claim_state = 'active'",
                    [task_id],
                    |row| row.get(0),
                )
                .map_err(|e| DbError::sqlite(DbErrorCode::EventAppendFailed, "active claim", e))?;
            if active > 0 {
                return Err(DbError::sqlite(
                    DbErrorCode::EventAppendFailed,
                    "task already has an active claim",
                    rusqlite::Error::InvalidQuery,
                ));
            }
            let team_member_id = match &resolved_member {
                Some(member) => member.clone(),
                None => {
                    let member_id = format!("tm-m0-{employee_id}");
                    tx.execute(
                        "INSERT INTO team_version_members (team_member_id, team_version_id, employee_id, priority, is_backup, enabled) \
                         VALUES (?1, ?2, ?3, 100, 0, 1) \
                         ON CONFLICT(team_version_id, employee_id) DO NOTHING",
                        rusqlite::params![member_id, team_version_id, employee_id],
                    )
                    .map_err(|e| DbError::sqlite(DbErrorCode::EventAppendFailed, "insert team member", e))?;
                    tx.query_row(
                        "SELECT team_member_id FROM team_version_members \
                         WHERE team_version_id = ?1 AND employee_id = ?2 AND enabled = 1",
                        rusqlite::params![team_version_id, employee_id],
                        |row| row.get::<_, String>(0),
                    )
                    .optional()
                    .map_err(|e| DbError::sqlite(DbErrorCode::EventAppendFailed, "read team member", e))?
                    .ok_or_else(|| {
                        DbError::sqlite(
                            DbErrorCode::EventAppendFailed,
                            "team member is not enabled in the task team snapshot",
                            rusqlite::Error::InvalidQuery,
                        )
                    })?
                }
            };
            tx.execute(
                "INSERT INTO development_task_claims (claim_id, development_task_id, development_task_revision_id, \
                 employee_id, team_member_id, claim_state, claimed_at, expires_at) VALUES (?1, ?2, ?3, ?4, ?5, 'active', ?6, ?7)",
                rusqlite::params![claim_id, task_id, task_revision_id, employee_id, team_member_id, now, expires_at],
            )
            .map_err(|e| DbError::sqlite(DbErrorCode::EventAppendFailed, "insert claim", e))?;
            tx.execute(
                "UPDATE development_tasks SET status = 'claimed', updated_at = ?1 WHERE development_task_id = ?2",
                rusqlite::params![now, task_id],
            )
            .map_err(|e| DbError::sqlite(DbErrorCode::EventAppendFailed, "update task", e))?;
            tx.commit().map_err(|error| {
                DbError::sqlite(DbErrorCode::EventAppendFailed, "commit tx", error)
            })?;
            Ok::<(), DbError>(())
        });
        if let Err(error) = written {
            let failure = json!({
                "code": error.code().as_str(),
                "message": error.to_string(),
                "retryable": true,
            })
            .to_string();
            let _ = finish_persistent(
                &db,
                &scoped,
                "developmentTask.claim",
                &hash,
                &failure,
                "failed",
            );
            return Err(DbCommandError::from_db(error, correlation_id));
        }
        append_event(
            &db,
            "development_task.claim.changed",
            "development_task_claim",
            &claim_id,
            json!({
                "claim_id": claim_id,
                "development_task_id": task_id,
                "employee_id": employee_id,
                "state": "active",
            }),
            Some("none"),
            "active",
            &now,
            correlation_id,
        )?;
        append_event(
            &db,
            "development_task.state.changed",
            "development_task",
            task_id,
            json!({
                "development_task_id": task_id,
                "previous_state": previous,
                "state": "claimed",
            }),
            Some(&previous),
            "claimed",
            &now,
            correlation_id,
        )?;
        let response = json!({
            "claim_id": claim_id,
            "state": "active",
            "expires_at": expires_at,
            "development_task_id": task_id,
            "employee_id": employee_id,
            "task_status": "claimed",
        });
        finish_ok(
            &db,
            &scoped,
            "developmentTask.claim",
            &hash,
            &response,
            correlation_id,
        )?;
        Ok(response)
    }

    pub fn task_transition(
        &self,
        correlation_id: &str,
        params: &Value,
    ) -> Result<Value, DbCommandError> {
        let object = params.as_object().ok_or_else(|| {
            invalid(
                correlation_id,
                "developmentTask.transition requires an object",
            )
        })?;
        const ALLOWED: [&str; 5] = [
            "id",
            "target_state",
            "expected_version",
            "reason",
            "idempotency_key",
        ];
        if let Some(extra) = object.keys().find(|key| !ALLOWED.contains(&key.as_str())) {
            return Err(invalid(
                correlation_id,
                &format!("TransitionRequest has an undeclared field: {extra}"),
            ));
        }
        let id = required_str(object, "id", correlation_id)?;
        let target = required_str(object, "target_state", correlation_id)?;
        let expected = object
            .get("expected_version")
            .and_then(Value::as_i64)
            .ok_or_else(|| invalid(correlation_id, "expected_version must be an integer"))?;
        let key = required_str(object, "idempotency_key", correlation_id)?;
        if key.trim().is_empty() {
            return Err(invalid(correlation_id, "idempotency_key must not be empty"));
        }
        let Some(db) = self.open() else {
            return Err(self.unavailable(correlation_id));
        };
        let scope = target_scope_for_path(&self.db_path);
        let scoped = scoped_idempotency_key("developmentTask.transition", &scope, key);
        let business = json!({ "id": id, "target_state": target, "expected_version": expected });
        let hash = request_hash(business);
        if let Some(stored) = check_replay(
            &db,
            &scoped,
            &hash,
            "developmentTask.transition",
            correlation_id,
        )? {
            return Ok(stored);
        }
        let task = db
            .with(|connection| {
                connection
                    .query_row(
                        "SELECT development_task_id, iteration_id, task_key, title, status, current_revision_no \
                         FROM development_tasks WHERE development_task_id = ?1",
                        [id],
                        |row| {
                            Ok((
                                row.get::<_, String>(0)?,
                                row.get::<_, String>(1)?,
                                row.get::<_, String>(2)?,
                                row.get::<_, String>(3)?,
                                row.get::<_, String>(4)?,
                                row.get::<_, i64>(5)?,
                            ))
                        },
                    )
                    .map(Some)
                    .or_else(|error| match error {
                        rusqlite::Error::QueryReturnedNoRows => Ok(None),
                        other => Err(DbError::sqlite(
                            DbErrorCode::EventReadFailed,
                            "read task",
                            other,
                        )),
                    })
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        let Some((task_id, iteration_id, task_key, title, previous, revision_no)) = task else {
            return Err(invalid(
                correlation_id,
                "development task id does not exist",
            ));
        };
        if expected != revision_no {
            return Err(invalid(
                correlation_id,
                "expected_version does not match the task revision",
            ));
        }
        if !task_transition_allowed(&previous, target) {
            return Err(invalid(
                correlation_id,
                &format!("development task cannot transition from {previous} to {target}"),
            ));
        }
        if let Err(error) = begin_persistent(&db, &scoped, "developmentTask.transition", &hash) {
            return Err(DbCommandError::from_db(error, correlation_id));
        }
        let now = rfc3339_from_ms(now_ms());
        let released_claim = if matches!(target, "done" | "cancelled" | "failed" | "superseded") {
            db.with(|connection| {
                Ok(connection
                    .query_row(
                        "SELECT claim_id FROM development_task_claims \
                         WHERE development_task_id = ?1 AND claim_state = 'active' LIMIT 1",
                        [id],
                        |row| row.get::<_, String>(0),
                    )
                    .ok())
            })
            .map_err(|error: DbError| DbCommandError::from_db(error, correlation_id))?
        } else {
            None
        };
        let written = db.with_mut(|connection| {
            let tx = connection
                .transaction()
                .map_err(|error| DbError::sqlite(DbErrorCode::EventAppendFailed, "begin tx", error))?;
            tx.execute(
                "UPDATE development_tasks SET status = ?1, updated_at = ?2 WHERE development_task_id = ?3",
                rusqlite::params![target, now, id],
            )
            .map_err(|e| DbError::sqlite(DbErrorCode::EventAppendFailed, "update task", e))?;
            if let Some(claim_id) = &released_claim {
                tx.execute(
                    "UPDATE development_task_claims SET claim_state = 'released', released_at = ?1 \
                     WHERE claim_id = ?2 AND claim_state = 'active'",
                    rusqlite::params![now, claim_id],
                )
                .map_err(|e| DbError::sqlite(DbErrorCode::EventAppendFailed, "release claim", e))?;
            }
            tx.commit().map_err(|error| {
                DbError::sqlite(DbErrorCode::EventAppendFailed, "commit tx", error)
            })?;
            Ok::<(), DbError>(())
        });
        if let Err(error) = written {
            let failure = json!({
                "code": error.code().as_str(),
                "message": error.to_string(),
                "retryable": true,
            })
            .to_string();
            let _ = finish_persistent(
                &db,
                &scoped,
                "developmentTask.transition",
                &hash,
                &failure,
                "failed",
            );
            return Err(DbCommandError::from_db(error, correlation_id));
        }
        if let Some(claim_id) = &released_claim {
            let employee_id = db
                .with(|connection| {
                    Ok(connection
                        .query_row(
                            "SELECT employee_id FROM development_task_claims WHERE claim_id = ?1",
                            [claim_id],
                            |row| row.get::<_, String>(0),
                        )
                        .unwrap_or_default())
                })
                .unwrap_or_default();
            append_event(
                &db,
                "development_task.claim.changed",
                "development_task_claim",
                claim_id,
                json!({
                    "claim_id": claim_id,
                    "development_task_id": task_id,
                    "employee_id": employee_id,
                    "state": "released",
                }),
                Some("active"),
                "released",
                &now,
                correlation_id,
            )?;
        }
        append_event(
            &db,
            "development_task.state.changed",
            "development_task",
            &task_id,
            json!({
                "development_task_id": task_id,
                "previous_state": previous,
                "state": target,
            }),
            Some(&previous),
            target,
            &now,
            correlation_id,
        )?;
        let response = task_view(
            &task_id,
            &iteration_id,
            &task_key,
            &title,
            target,
            revision_no,
        );
        finish_ok(
            &db,
            &scoped,
            "developmentTask.transition",
            &hash,
            &response,
            correlation_id,
        )?;
        Ok(response)
    }

    pub fn task_release_claim(
        &self,
        correlation_id: &str,
        params: &Value,
    ) -> Result<Value, DbCommandError> {
        let object = params.as_object().ok_or_else(|| {
            invalid(
                correlation_id,
                "developmentTask.releaseClaim requires an object",
            )
        })?;
        const ALLOWED: [&str; 2] = ["id", "idempotency_key"];
        if let Some(extra) = object.keys().find(|key| !ALLOWED.contains(&key.as_str())) {
            return Err(invalid(
                correlation_id,
                &format!("IdempotentIdRequest has an undeclared field: {extra}"),
            ));
        }
        let claim_id = required_str(object, "id", correlation_id)?;
        let key = required_str(object, "idempotency_key", correlation_id)?;
        if claim_id.trim().is_empty() || key.trim().is_empty() {
            return Err(invalid(
                correlation_id,
                "id and idempotency_key must be non-empty",
            ));
        }
        let Some(db) = self.open() else {
            return Err(self.unavailable(correlation_id));
        };
        let scope = target_scope_for_path(&self.db_path);
        let scoped = scoped_idempotency_key("developmentTask.releaseClaim", &scope, key);
        let business = json!({ "id": claim_id });
        let hash = request_hash(business);
        if let Some(stored) = check_replay(
            &db,
            &scoped,
            &hash,
            "developmentTask.releaseClaim",
            correlation_id,
        )? {
            return Ok(stored);
        }
        let claim = db
            .with(|connection| {
                connection
                    .query_row(
                        "SELECT claim_id, development_task_id, employee_id, claim_state \
                         FROM development_task_claims WHERE claim_id = ?1 \
                         UNION ALL \
                         SELECT claim_id, development_task_id, employee_id, claim_state \
                         FROM development_task_claims WHERE development_task_id = ?1 \
                         AND claim_state = 'active' AND claim_id <> ?1 LIMIT 1",
                        [claim_id],
                        |row| {
                            Ok((
                                row.get::<_, String>(0)?,
                                row.get::<_, String>(1)?,
                                row.get::<_, String>(2)?,
                                row.get::<_, String>(3)?,
                            ))
                        },
                    )
                    .map(Some)
                    .or_else(|error| match error {
                        rusqlite::Error::QueryReturnedNoRows => Ok(None),
                        other => Err(DbError::sqlite(
                            DbErrorCode::EventReadFailed,
                            "read claim",
                            other,
                        )),
                    })
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        let Some((claim_id, task_id, employee_id, claim_state)) = claim else {
            return Err(invalid(
                correlation_id,
                "claim or development task id does not exist",
            ));
        };
        if claim_state != "active" {
            let response = json!({ "state": "released", "message": claim_id });
            finish_ok(
                &db,
                &scoped,
                "developmentTask.releaseClaim",
                &hash,
                &response,
                correlation_id,
            )?;
            return Ok(response);
        }
        if let Err(error) = begin_persistent(&db, &scoped, "developmentTask.releaseClaim", &hash) {
            return Err(DbCommandError::from_db(error, correlation_id));
        }
        let previous = db
            .with(|connection| {
                Ok(connection
                    .query_row(
                        "SELECT status FROM development_tasks WHERE development_task_id = ?1",
                        [&task_id],
                        |row| row.get::<_, String>(0),
                    )
                    .unwrap_or_else(|_| "claimed".to_string()))
            })
            .unwrap_or_else(|_| "claimed".to_string());
        let now = rfc3339_from_ms(now_ms());
        let next_task_state = if matches!(previous.as_str(), "claimed" | "in_progress") {
            "ready"
        } else {
            previous.as_str()
        };
        let written = db.with_mut(|connection| {
            let tx = connection
                .transaction()
                .map_err(|error| DbError::sqlite(DbErrorCode::EventAppendFailed, "begin tx", error))?;
            tx.execute(
                "UPDATE development_task_claims SET claim_state = 'released', released_at = ?1 \
                 WHERE claim_id = ?2",
                rusqlite::params![now, claim_id],
            )
            .map_err(|e| DbError::sqlite(DbErrorCode::EventAppendFailed, "release claim", e))?;
            tx.execute(
                "UPDATE development_tasks SET status = ?1, updated_at = ?2 WHERE development_task_id = ?3",
                rusqlite::params![next_task_state, now, task_id],
            )
            .map_err(|e| DbError::sqlite(DbErrorCode::EventAppendFailed, "update task", e))?;
            tx.commit().map_err(|error| {
                DbError::sqlite(DbErrorCode::EventAppendFailed, "commit tx", error)
            })?;
            Ok::<(), DbError>(())
        });
        if let Err(error) = written {
            let failure = json!({
                "code": error.code().as_str(),
                "message": error.to_string(),
                "retryable": true,
            })
            .to_string();
            let _ = finish_persistent(
                &db,
                &scoped,
                "developmentTask.releaseClaim",
                &hash,
                &failure,
                "failed",
            );
            return Err(DbCommandError::from_db(error, correlation_id));
        }
        append_event(
            &db,
            "development_task.claim.changed",
            "development_task_claim",
            &claim_id,
            json!({
                "claim_id": claim_id,
                "development_task_id": task_id,
                "employee_id": employee_id,
                "state": "released",
            }),
            Some("active"),
            "released",
            &now,
            correlation_id,
        )?;
        if next_task_state != previous {
            append_event(
                &db,
                "development_task.state.changed",
                "development_task",
                &task_id,
                json!({
                    "development_task_id": task_id,
                    "previous_state": previous,
                    "state": next_task_state,
                }),
                Some(&previous),
                next_task_state,
                &now,
                correlation_id,
            )?;
        }
        let response = json!({ "state": "released", "message": claim_id });
        finish_ok(
            &db,
            &scoped,
            "developmentTask.releaseClaim",
            &hash,
            &response,
            correlation_id,
        )?;
        Ok(response)
    }
}

// ---- helpers --------------------------------------------------------------

fn iteration_view(
    id: &str,
    work_item_id: &str,
    iteration_no: i64,
    name: &str,
    status: &str,
    exit_criteria_json: &str,
) -> Value {
    let criteria: Value = serde_json::from_str(exit_criteria_json).unwrap_or(json!([]));
    json!({
        "iteration_id": id,
        "work_item_id": work_item_id,
        "iteration_no": iteration_no,
        "name": name,
        "status": status,
        "exit_criteria": criteria,
    })
}

fn task_view(
    id: &str,
    iteration_id: &str,
    task_key: &str,
    title: &str,
    status: &str,
    revision_no: i64,
) -> Value {
    json!({
        "development_task_id": id,
        "iteration_id": iteration_id,
        "task_key": task_key,
        "title": title,
        "status": status,
        "revision_no": revision_no,
    })
}

fn iteration_transition_allowed(from: &str, to: &str) -> bool {
    if to == "cancelled" {
        return !matches!(from, "completed" | "cancelled");
    }
    matches!(
        (from, to),
        ("draft", "planned")
            | ("planned", "active")
            | ("active", "review")
            | ("review", "completed")
            | ("active", "completed")
    )
}

fn task_transition_allowed(from: &str, to: &str) -> bool {
    if to == "cancelled" {
        return !matches!(from, "done" | "cancelled" | "superseded");
    }
    matches!(
        (from, to),
        ("draft", "ready")
            | ("claimed", "in_progress")
            | ("claimed", "blocked")
            | ("claimed", "failed")
            | ("in_progress", "review")
            | ("in_progress", "blocked")
            | ("in_progress", "failed")
            | ("review", "done")
            | ("review", "in_progress")
            | ("review", "blocked")
            | ("blocked", "in_progress")
            | ("blocked", "cancelled")
            | ("failed", "cancelled")
    )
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

fn finish_ok(
    db: &Db,
    scoped: &str,
    method: &str,
    hash: &str,
    response: &Value,
    correlation_id: &str,
) -> Result<(), DbCommandError> {
    let text = response.to_string();
    finish_persistent(db, scoped, method, hash, &text, STATE_COMPLETED)
        .map_err(|error| DbCommandError::from_db(error, correlation_id))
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

fn list_page_size(correlation_id: &str, params: &Value) -> Result<i64, DbCommandError> {
    let object = params
        .as_object()
        .ok_or_else(|| invalid(correlation_id, "list requires an object"))?;
    for key in object.keys() {
        if key != "page_size" && key != "cursor" {
            return Err(invalid(
                correlation_id,
                &format!("ListRequest has an undeclared field: {key}"),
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
        page_size = size.min(100);
    }
    if let Some(value) = object.get("cursor") {
        if !value.is_null() && !value.is_string() {
            return Err(invalid(correlation_id, "cursor must be a string or null"));
        }
    }
    Ok(page_size)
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
    let id = required_str(object, "id", correlation_id)?;
    if !(8..=128).contains(&id.len()) {
        return Err(invalid(correlation_id, "id must be 8..=128 characters"));
    }
    Ok(id.to_string())
}

fn string_array(
    object: &serde_json::Map<String, Value>,
    key: &str,
    correlation_id: &str,
) -> Result<Vec<String>, DbCommandError> {
    let Some(value) = object.get(key) else {
        return Ok(Vec::new());
    };
    if value.is_null() {
        return Ok(Vec::new());
    }
    let Some(array) = value.as_array() else {
        return Err(invalid(
            correlation_id,
            &format!("{key} must be an array of strings"),
        ));
    };
    let mut out = Vec::with_capacity(array.len());
    for entry in array {
        let Some(text) = entry.as_str() else {
            return Err(invalid(
                correlation_id,
                &format!("{key} must be an array of strings"),
            ));
        };
        out.push(text.to_string());
    }
    Ok(out)
}

fn invalid(correlation_id: &str, message: &str) -> DbCommandError {
    DbCommandError::new("IPC_INVALID_ARGUMENT", message, false, correlation_id)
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
    use crate::employees::EmployeeRuntime;
    use crate::work_items::WorkItemRuntime;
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

    fn migrated_runtime(tag: &str) -> (TestRoot, TaskRuntime, PathBuf) {
        let seq = SEQ.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "maestro-m2-tasks-{tag}-{}-{seq}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("create temp dir");
        let db_path = path.join("maestro.db");
        let runtime = DbRuntime::new(path.clone());
        runtime
            .migrate("cid-migrate-tasks", &format!("migrate-{tag}-{seq}"), "none")
            .expect("real migration");
        let tasks = TaskRuntime::new(db_path.clone(), format!("inst-{tag}"));
        (TestRoot { path }, tasks, db_path)
    }

    fn key(prefix: &str) -> String {
        format!("{prefix}-{}", SEQ.fetch_add(1, Ordering::Relaxed))
    }

    fn seed_work_item(db_path: &std::path::Path) -> (String, String) {
        let work_items = WorkItemRuntime::new(db_path.to_path_buf(), "inst-d4".to_string());
        let created = work_items
            .create(
                "cid-wi-create",
                &json!({
                    "project_id": "project-m0",
                    "title": "M2 D4 iteration and task runtime",
                    "description": "real client demo",
                    "priority": "normal",
                    "idempotency_key": key("wi"),
                }),
            )
            .expect("workItem.create");
        let work_item_id = created["work_item_id"].as_str().unwrap().to_string();
        let revision_id = created["current_revision_id"]
            .as_str()
            .expect("workItem.create exposes the real current_revision_id")
            .to_string();
        (work_item_id, revision_id)
    }

    fn seed_employee(db_path: &std::path::Path, name: &str) -> String {
        let role_id = "role-d4-fixture-1";
        {
            let connection = rusqlite::Connection::open(db_path).expect("open fixture db");
            connection
                .execute(
                    "INSERT OR IGNORE INTO role_definitions (role_id, name, status, created_at, updated_at) \
                     VALUES (?1, 'Fixture Role', 'published', '2026-12-18T00:00:00Z', '2026-12-18T00:00:00Z')",
                    [role_id],
                )
                .expect("insert role fixture");
        }
        let employees = EmployeeRuntime::new(db_path.to_path_buf(), "inst-d4".to_string());
        let created = employees
            .create(
                "cid-emp-create",
                &json!({
                    "display_name": name,
                    "role_ids": [role_id],
                    "idempotency_key": key("emp"),
                }),
            )
            .expect("employee.create");
        created["employee_id"].as_str().unwrap().to_string()
    }

    fn create_iteration(tasks: &TaskRuntime, work_item_id: &str, revision_id: &str) -> Value {
        tasks
            .iteration_create(
                "cid-it-create",
                &json!({
                    "work_item_id": work_item_id,
                    "work_item_revision_id": revision_id,
                    "name": "Iteration 1",
                    "goal": "Deliver the minimal task flow",
                    "exit_criteria": ["tasks are claimable", "status transitions work"],
                    "idempotency_key": key("iter"),
                }),
            )
            .expect("iteration.create")
    }

    #[test]
    fn m2_d4_iteration_task_claim_lifecycle_is_real_and_idempotent() {
        let (_root, tasks, db_path) = migrated_runtime("lifecycle");
        let (work_item_id, revision_id) = seed_work_item(&db_path);
        let employee_id = seed_employee(&db_path, "Ada");

        // iteration.create with idempotent replay
        let create_params = json!({
            "work_item_id": work_item_id,
            "work_item_revision_id": revision_id,
            "name": "Iteration 1",
            "goal": "Deliver the minimal task flow",
            "exit_criteria": ["tasks are claimable"],
            "idempotency_key": key("iter-replay"),
        });
        let iteration = tasks
            .iteration_create("cid-it-create", &create_params)
            .expect("iteration.create");
        assert_eq!(
            iteration,
            tasks
                .iteration_create("cid-it-replay", &create_params)
                .expect("iteration.create replay")
        );
        let iteration_id = iteration["iteration_id"].as_str().unwrap().to_string();
        assert_eq!(iteration["status"], "draft");
        assert_eq!(iteration["iteration_no"], 1);

        // iteration.list / get
        let list = tasks
            .iteration_list("cid-it-list", &json!({}))
            .expect("iteration.list");
        assert_eq!(list["items"].as_array().unwrap().len(), 1);
        let got = tasks
            .iteration_get("cid-it-get", &json!({"id": iteration_id}))
            .expect("iteration.get");
        assert_eq!(got["iteration_id"], iteration_id);

        // iteration.transition: draft -> planned -> active, with guards
        let planned = tasks
            .iteration_transition(
                "cid-it-t1",
                &json!({
                    "id": iteration_id,
                    "target_state": "planned",
                    "expected_version": 1,
                    "idempotency_key": key("it-t1"),
                }),
            )
            .expect("draft -> planned");
        assert_eq!(planned["status"], "planned");
        assert!(tasks
            .iteration_transition(
                "cid-it-bad-version",
                &json!({
                    "id": iteration_id,
                    "target_state": "active",
                    "expected_version": 99,
                    "idempotency_key": key("it-bad-version"),
                }),
            )
            .is_err());
        assert!(tasks
            .iteration_transition(
                "cid-it-bad-state",
                &json!({
                    "id": iteration_id,
                    "target_state": "draft",
                    "expected_version": 1,
                    "idempotency_key": key("it-bad-state"),
                }),
            )
            .is_err());
        let active = tasks
            .iteration_transition(
                "cid-it-t2",
                &json!({
                    "id": iteration_id,
                    "target_state": "active",
                    "expected_version": 1,
                    "idempotency_key": key("it-t2"),
                }),
            )
            .expect("planned -> active");
        assert_eq!(active["status"], "active");

        // developmentTask.createBatch with a real dependency edge
        let batch_params = json!({
            "work_item_id": work_item_id,
            "iteration_id": iteration_id,
            "tasks": [
                {
                    "task_key": "T-1",
                    "title": "Define the task flow",
                    "iteration_id": iteration_id,
                    "acceptance_criteria": ["flow defined"],
                    "estimate_points": 3,
                },
                {
                    "task_key": "T-2",
                    "title": "Implement the task flow",
                    "iteration_id": iteration_id,
                    "acceptance_criteria": ["flow implemented"],
                    "dependency_task_keys": ["T-1"],
                },
            ],
            "idempotency_key": key("batch"),
        });
        let batch = tasks
            .task_create_batch("cid-batch", &batch_params)
            .expect("developmentTask.createBatch");
        assert_eq!(
            batch,
            tasks
                .task_create_batch("cid-batch-replay", &batch_params)
                .expect("createBatch replay")
        );
        assert_eq!(batch["validation"]["valid"], true);
        let ids = batch["created_task_ids"].as_array().unwrap();
        assert_eq!(ids.len(), 2);
        let task_one = ids[0].as_str().unwrap().to_string();
        let task_two = ids[1].as_str().unwrap().to_string();

        // Task list filters and detail dependencies
        let list = tasks
            .task_list(
                "cid-task-list",
                &json!({"work_item_id": work_item_id, "iteration_id": iteration_id}),
            )
            .expect("developmentTask.list");
        assert_eq!(list["items"].as_array().unwrap().len(), 2);
        let detail = tasks
            .task_get("cid-task-get", &json!({"id": task_two}))
            .expect("developmentTask.get");
        assert_eq!(detail["task"]["task_key"], "T-2");
        assert_eq!(detail["dependencies"][0]["task_key"], "T-1");
        assert_eq!(detail["dependencies"][0]["development_task_id"], task_one);

        // Claim: ready -> claimed, then a second claim must conflict
        let claim = tasks
            .task_claim(
                "cid-claim",
                &json!({
                    "development_task_id": task_one,
                    "employee_id": employee_id,
                    "ttl_seconds": 600,
                    "idempotency_key": key("claim"),
                }),
            )
            .expect("developmentTask.claim");
        assert_eq!(claim["state"], "active");
        assert_eq!(claim["task_status"], "claimed");
        let claim_id = claim["claim_id"].as_str().unwrap().to_string();
        assert!(tasks
            .task_claim(
                "cid-claim-2",
                &json!({
                    "development_task_id": task_one,
                    "employee_id": employee_id,
                    "idempotency_key": key("claim2"),
                }),
            )
            .is_err());

        // Task transitions: claimed -> in_progress -> review -> done
        for (target, cid) in [
            ("in_progress", "cid-tt-in-progress"),
            ("review", "cid-tt-review"),
            ("done", "cid-tt-done"),
        ] {
            let moved = tasks
                .task_transition(
                    cid,
                    &json!({
                        "id": task_one,
                        "target_state": target,
                        "expected_version": 1,
                        "idempotency_key": key(target),
                    }),
                )
                .expect("developmentTask.transition");
            assert_eq!(moved["status"], target);
        }
        assert!(tasks
            .task_transition(
                "cid-tt-invalid",
                &json!({
                    "id": task_one,
                    "target_state": "in_progress",
                    "expected_version": 1,
                    "idempotency_key": key("invalid-transition"),
                }),
            )
            .is_err());
        let detail = tasks
            .task_get("cid-task-get-done", &json!({"id": task_one}))
            .expect("developmentTask.get after done");
        assert_eq!(detail["task"]["status"], "done");
        assert_eq!(detail["claims"][0]["claim_id"], claim_id);
        assert_eq!(detail["claims"][0]["state"], "released");

        // Claim/release on the second task returns it to ready and can be re-claimed
        let second = tasks
            .task_claim(
                "cid-claim-b",
                &json!({
                    "development_task_id": task_two,
                    "employee_id": employee_id,
                    "idempotency_key": key("claim-b"),
                }),
            )
            .expect("claim second task");
        assert_eq!(second["state"], "active");
        let release_params = json!({"id": task_two, "idempotency_key": key("release-b")});
        let released = tasks
            .task_release_claim("cid-release-b", &release_params)
            .expect("releaseClaim");
        assert_eq!(released["state"], "released");
        assert_eq!(
            released,
            tasks
                .task_release_claim("cid-release-b-replay", &release_params)
                .expect("releaseClaim replay")
        );
        let detail = tasks
            .task_get("cid-task-get-b", &json!({"id": task_two}))
            .expect("get released task");
        assert_eq!(detail["task"]["status"], "ready");
        assert_eq!(detail["claims"][0]["state"], "released");
        let reclaimed = tasks
            .task_claim(
                "cid-reclaim-b",
                &json!({
                    "development_task_id": task_two,
                    "employee_id": employee_id,
                    "idempotency_key": key("reclaim-b"),
                }),
            )
            .expect("re-claim released task");
        assert_eq!(reclaimed["state"], "active");

        // The declared events are persisted with real aggregate ids.
        let connection = rusqlite::Connection::open(&db_path).expect("open db");
        let mut statement = connection
            .prepare(
                "SELECT event_type, aggregate_type, aggregate_id FROM events ORDER BY cursor ASC",
            )
            .expect("prepare events");
        let rows: Vec<(String, String, String)> = statement
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
            .expect("query events")
            .map(|row| row.expect("event row"))
            .collect();
        for expected in [
            (
                "iteration.created",
                "development_iteration",
                iteration_id.clone(),
            ),
            (
                "iteration.state.changed",
                "development_iteration",
                iteration_id.clone(),
            ),
            (
                "development_task.created",
                "development_task",
                task_one.clone(),
            ),
            (
                "development_task.claim.changed",
                "development_task_claim",
                claim_id,
            ),
            (
                "development_task.state.changed",
                "development_task",
                task_one,
            ),
        ] {
            assert!(
                rows.iter().any(|(event, aggregate, id)| event == expected.0
                    && aggregate == expected.1
                    && *id == expected.2),
                "missing event {expected:?}"
            );
        }
    }

    #[test]
    fn m2_d4_invalid_params_and_guards_are_rejected() {
        let (_root, tasks, db_path) = migrated_runtime("guards");
        let (work_item_id, revision_id) = seed_work_item(&db_path);
        let employee_id = seed_employee(&db_path, "Grace");
        let iteration = create_iteration(&tasks, &work_item_id, &revision_id);
        let iteration_id = iteration["iteration_id"].as_str().unwrap().to_string();

        // Undeclared fields and bad revisions are invalid requests
        assert!(tasks
            .iteration_create(
                "cid-bad",
                &json!({
                    "work_item_id": work_item_id,
                    "work_item_revision_id": revision_id,
                    "name": "X",
                    "goal": "Y",
                    "exit_criteria": ["z"],
                    "idempotency_key": key("bad"),
                    "extra": true,
                }),
            )
            .is_err());
        assert!(tasks
            .iteration_create(
                "cid-bad",
                &json!({
                    "work_item_id": work_item_id,
                    "work_item_revision_id": "wir-does-not-exist",
                    "name": "X",
                    "goal": "Y",
                    "exit_criteria": ["z"],
                    "idempotency_key": key("bad"),
                }),
            )
            .is_err());
        assert!(tasks
            .task_create_batch(
                "cid-bad",
                &json!({
                    "work_item_id": work_item_id,
                    "iteration_id": iteration_id,
                    "tasks": [{"task_key": "T-1", "title": "T", "iteration_id": iteration_id, "acceptance_criteria": ["a"]}],
                    "idempotency_key": key("bad"),
                }),
            )
            .is_ok());
        // Duplicate task_key and unknown dependency are rejected
        assert!(tasks
            .task_create_batch(
                "cid-dup",
                &json!({
                    "work_item_id": work_item_id,
                    "iteration_id": iteration_id,
                    "tasks": [{"task_key": "T-1", "title": "T", "iteration_id": iteration_id, "acceptance_criteria": ["a"]}],
                    "idempotency_key": key("dup"),
                }),
            )
            .is_err());
        assert!(tasks
            .task_create_batch(
                "cid-dep",
                &json!({
                    "work_item_id": work_item_id,
                    "iteration_id": iteration_id,
                    "tasks": [{
                        "task_key": "T-2",
                        "title": "T",
                        "iteration_id": iteration_id,
                        "acceptance_criteria": ["a"],
                        "dependency_task_keys": ["missing"]
                    }],
                    "idempotency_key": key("dep"),
                }),
            )
            .is_err());

        let list = tasks
            .task_list("cid-list", &json!({"iteration_id": iteration_id}))
            .expect("list");
        let task_id = list["items"][0]["development_task_id"]
            .as_str()
            .unwrap()
            .to_string();
        // A new task may depend on an already-persisted task of the same work item.
        let follow_up = tasks
            .task_create_batch(
                "cid-dep-existing",
                &json!({
                    "work_item_id": work_item_id,
                    "iteration_id": iteration_id,
                    "tasks": [{
                        "task_key": "T-2",
                        "title": "Follow up",
                        "iteration_id": iteration_id,
                        "acceptance_criteria": ["follows T-1"],
                        "dependency_task_keys": ["T-1"]
                    }],
                    "idempotency_key": key("dep-existing"),
                }),
            )
            .expect("task may depend on a persisted task");
        let follow_up_id = follow_up["created_task_ids"][0]
            .as_str()
            .unwrap()
            .to_string();
        let follow_detail = tasks
            .task_get("cid-dep-existing-get", &json!({"id": follow_up_id}))
            .expect("follow-up detail");
        assert_eq!(follow_detail["dependencies"][0]["task_key"], "T-1");

        // Claiming with an unknown or disabled employee is rejected
        assert!(tasks
            .task_claim(
                "cid-claim-unknown",
                &json!({
                    "development_task_id": task_id,
                    "employee_id": "employee-missing",
                    "idempotency_key": key("claim-unknown"),
                }),
            )
            .is_err());
        let employees = EmployeeRuntime::new(db_path.clone(), "inst-d4".to_string());
        employees
            .disable(
                "cid-emp-disable",
                &json!({"id": employee_id, "idempotency_key": key("emp-disable")}),
            )
            .expect("employee.disable");
        assert!(tasks
            .task_claim(
                "cid-claim-disabled",
                &json!({
                    "development_task_id": task_id,
                    "employee_id": employee_id,
                    "idempotency_key": key("claim-disabled"),
                }),
            )
            .is_err());
        // Transitions on a ready task that was never claimed are rejected
        assert!(tasks
            .task_transition(
                "cid-transition-ready",
                &json!({
                    "id": task_id,
                    "target_state": "in_progress",
                    "expected_version": 1,
                    "idempotency_key": key("transition-ready"),
                }),
            )
            .is_err());
        // Releasing a claim against an unknown task is rejected
        assert!(tasks
            .task_release_claim(
                "cid-release-missing",
                &json!({"id": "dt-missing", "idempotency_key": key("release-missing")}),
            )
            .is_err());
    }
}
