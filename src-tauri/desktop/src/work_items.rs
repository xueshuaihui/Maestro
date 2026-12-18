//! Work item runtime (M0 D5).
//!
//! Connects the two declared-and-frozen commands `workItem.create` and
//! `workItem.list` (contracts/commands.yaml 1.7.0 :509-528) to the four product
//! tables that already exist in migrations/0001_initial.sql — **no new
//! migration, no DDL change, no contract change**. Every response is mapped
//! onto the declared `$defs` (`WorkItem`, `WorkItemList`) with declared keys
//! only, so `additionalProperties: false` is respected on the wire.
//!
//! M0 is a narrow MVP: `workItem.create` writes one `work_items` row plus its
//! single initial `work_item_revisions` row. The revision's non-null foreign
//! keys (workflow_version_id, team_version_id) are satisfied by fixed, reused
//! M0 skeleton rows created in the same transaction with `INSERT OR IGNORE`.
//! No workflow/team authoring UI exists in M0; these skeletons are the minimal
//! real rows that keep the write honest and FK-valid, never fabricated data on
//! the wire. Both commands ride the existing idempotency + event primitives.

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
const CREATE_EVENT: &str = "work_item.created";
const STATUS_EVENT: &str = "work_item.status.changed";
const CREATE_AGGREGATE: &str = "work_item";

/// M0 D8: the only three board states `workItem.setStatus` may target —
/// 待开始 `draft` / 进行中 `running` / 完成 `accepted`.
const BOARD_TARGET_STATUSES: [&str; 3] = ["draft", "running", "accepted"];

/// M0 uses one fixed project; the UI does not offer project authoring yet.
/// The id is length-valid for `$defs/Id` (8..=128).
const M0_PROJECT_ID: &str = "project-m0";
const M0_WORKFLOW_ID: &str = "wf-m0-skeleton";
const M0_WORKFLOW_VERSION_ID: &str = "wv-m0-skeleton";
const M0_TEAM_ID: &str = "team-m0-skeleton";
const M0_TEAM_VERSION_ID: &str = "tv-m0-skeleton";

/// `workItem.list` page bound. The contract allows 1..=500; M0 caps at 100 so
/// the UI never asks for an unbounded table, mirroring the discovery bound.
pub const WORK_ITEM_LIST_LIMIT: i64 = 100;

/// Work item command access for one daemon instance.
pub struct WorkItemRuntime {
    db_path: PathBuf,
    instance_id: String,
}

impl WorkItemRuntime {
    pub fn new(db_path: PathBuf, instance_id: String) -> Self {
        Self {
            db_path,
            instance_id,
        }
    }

    /// The live handle, or `None` when the database is absent or not migrated.
    /// Never creates the file: work items appear only after the first migration.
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

    /// `workItem.create`: insert one work item plus its initial revision.
    pub fn create(&self, correlation_id: &str, params: &Value) -> Result<Value, DbCommandError> {
        let object = params
            .as_object()
            .ok_or_else(|| invalid(correlation_id, "workItem.create requires an object"))?;

        const ALLOWED: [&str; 6] = [
            "project_id",
            "title",
            "description",
            "priority",
            "repository_id",
            "idempotency_key",
        ];
        if let Some(extra) = object.keys().find(|key| !ALLOWED.contains(&key.as_str())) {
            return Err(invalid(
                correlation_id,
                &format!("WorkItemCreate has an undeclared field: {extra}"),
            ));
        }
        let title = required_str(object, "title", correlation_id)?;
        let description = required_str(object, "description", correlation_id)?;
        let priority = required_str(object, "priority", correlation_id)?;
        if !matches!(priority, "low" | "normal" | "high" | "urgent") {
            return Err(invalid(
                correlation_id,
                "priority must be one of low | normal | high | urgent",
            ));
        }
        // The contract lets the caller name a project. M0 has a single fixed
        // project, so every declared project_id is accepted but persisted under
        // the M0 skeleton rather than fabricating an arbitrary project row.
        let _project_id = required_str(object, "project_id", correlation_id)?;
        let repository_id = match object.get("repository_id") {
            None | Some(Value::Null) => None,
            Some(value) => {
                let text = value
                    .as_str()
                    .ok_or_else(|| invalid(correlation_id, "repository_id must be a string"))?;
                if text.trim().is_empty() {
                    return Err(invalid(correlation_id, "repository_id must not be empty"));
                }
                Some(text)
            }
        };
        let key = required_str(object, "idempotency_key", correlation_id)?;
        if key.trim().is_empty() {
            return Err(invalid(
                correlation_id,
                "workItem.create requires a non-empty idempotency_key",
            ));
        }
        if title.trim().is_empty() {
            return Err(invalid(correlation_id, "title must not be empty"));
        }
        if title.len() > 500 {
            return Err(invalid(correlation_id, "title exceeds 500 characters"));
        }

        let Some(db) = self.open() else {
            return Err(self.unavailable(correlation_id));
        };
        let scope = target_scope_for_path(&self.db_path);
        let scoped = scoped_idempotency_key("workItem.create", &scope, key);
        let business = json!({
            "project_id": _project_id,
            "title": title,
            "description": description,
            "priority": priority,
            "repository_id": repository_id,
        });
        let hash = request_hash(business.clone());

        // Idempotent replay / conflict, using the same row shape as db.migrate
        // and cli.scan.
        match read_idempotency_row(&db, &scoped) {
            Ok(Some(row)) => {
                if row.request_hash != hash {
                    return Err(DbCommandError::conflict(
                        "same idempotency_key was used with a different workItem.create request",
                        false,
                        correlation_id,
                    ));
                }
                if row.state == STATE_COMPLETED {
                    // `WorkItem` is additionalProperties:false: the replay must
                    // be the identical stored object, with no "replayed" marker.
                    let Some(response) = row.response_json else {
                        return Err(DbCommandError::new(
                            "IPC_ERROR",
                            "completed workItem.create has no stored result",
                            true,
                            correlation_id,
                        ));
                    };
                    let stored: Value =
                        serde_json::from_str(response.as_str()).map_err(|error| {
                            DbCommandError::new(
                                "IPC_ERROR",
                                format!("stored workItem.create result is unreadable: {error}"),
                                true,
                                correlation_id,
                            )
                        })?;
                    return Ok(stored);
                }
            }
            Ok(None) => {}
            Err(error) => return Err(DbCommandError::from_db(error, correlation_id)),
        }
        // M3 D1: a declared repository_id must be a real repository in the
        // M0 project; it is persisted on the work item revision so task
        // workspaces can satisfy their repository scope trigger.
        if let Some(repo_id) = repository_id {
            let found = db
                .with(|connection| {
                    connection
                        .query_row(
                            "SELECT 1 FROM project_repositories \
                             WHERE repository_id = ?1 AND project_id = ?2 AND status = 'active'",
                            rusqlite::params![repo_id, M0_PROJECT_ID],
                            |_| Ok(()),
                        )
                        .optional()
                        .map_err(|error| {
                            DbError::sqlite(DbErrorCode::EventReadFailed, "read repository", error)
                        })
                })
                .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
            if found.is_none() {
                return Err(invalid(
                    correlation_id,
                    "repository_id does not exist in the M0 project",
                ));
            }
        }
        if let Err(error) = begin_persistent(&db, &scoped, "workItem.create", &hash) {
            return Err(DbCommandError::from_db(error, correlation_id));
        }

        let now = rfc3339_from_ms(now_ms());
        let salt = format!("{:016x}", now_ms() ^ hash_salt(&self.instance_id));
        let work_item_id = format!("wi-{salt}");
        let revision_id = format!("wr-{salt}");

        let written = db.with_mut(|connection| {
            let tx = connection
                .transaction()
                .map_err(|error| DbError::sqlite(DbErrorCode::EventAppendFailed, "begin tx", error))?;
            // Minimal, reused skeletons — ON CONFLICT DO NOTHING keeps this
            // idempotent across many creates without duplicating parents.
            tx.execute(
                "INSERT INTO projects (project_id, name, workspace_root, created_at, updated_at) \
                 VALUES (?1, ?2, ?3, ?4, ?4) ON CONFLICT(project_id) DO NOTHING",
                rusqlite::params![M0_PROJECT_ID, "M0 project", "/", now.as_str()],
            )
            .map_err(|e| DbError::sqlite(DbErrorCode::EventAppendFailed, "insert project", e))?;
            tx.execute(
                "INSERT INTO workflow_definitions (workflow_id, name, created_at, updated_at) \
                 VALUES (?1, ?2, ?3, ?3) ON CONFLICT(workflow_id) DO NOTHING",
                rusqlite::params![M0_WORKFLOW_ID, "M0 skeleton workflow", now.as_str()],
            )
            .map_err(|e| DbError::sqlite(DbErrorCode::EventAppendFailed, "insert wf def", e))?;
            tx.execute(
                "INSERT INTO workflow_versions (workflow_version_id, workflow_id, version_no, created_at) \
                 VALUES (?1, ?2, 1, ?3) ON CONFLICT(workflow_version_id) DO NOTHING",
                rusqlite::params![M0_WORKFLOW_VERSION_ID, M0_WORKFLOW_ID, now.as_str()],
            )
            .map_err(|e| DbError::sqlite(DbErrorCode::EventAppendFailed, "insert wf version", e))?;
            tx.execute(
                "INSERT INTO team_definitions (team_id, name, created_at, updated_at) \
                 VALUES (?1, ?2, ?3, ?3) ON CONFLICT(team_id) DO NOTHING",
                rusqlite::params![M0_TEAM_ID, "M0 skeleton team", now.as_str()],
            )
            .map_err(|e| DbError::sqlite(DbErrorCode::EventAppendFailed, "insert team def", e))?;
            tx.execute(
                "INSERT INTO team_versions (team_version_id, team_id, version_no, created_at) \
                 VALUES (?1, ?2, 1, ?3) ON CONFLICT(team_version_id) DO NOTHING",
                rusqlite::params![M0_TEAM_VERSION_ID, M0_TEAM_ID, now.as_str()],
            )
            .map_err(|e| DbError::sqlite(DbErrorCode::EventAppendFailed, "insert team version", e))?;
            tx.execute(
                "INSERT INTO work_items (work_item_id, project_id, title, status, current_revision_no, priority, created_at, updated_at) \
                 VALUES (?1, ?2, ?3, 'draft', 1, ?4, ?5, ?5) \
                 ON CONFLICT(work_item_id) DO NOTHING",
                rusqlite::params![work_item_id, M0_PROJECT_ID, title, priority, now.as_str()],
            )
            .map_err(|e| DbError::sqlite(DbErrorCode::EventAppendFailed, "insert work_item", e))?;
            tx.execute(
                "INSERT INTO work_item_revisions (work_item_revision_id, work_item_id, revision_no, title, description, \
                 repository_id, workflow_version_id, team_version_id, workflow_snapshot_json, team_snapshot_json, executor_plan_json, created_at) \
                 VALUES (?1, ?2, 1, ?3, ?4, ?5, ?6, ?7, '{}', '{}', '{}', ?8) \
                 ON CONFLICT(work_item_revision_id) DO NOTHING",
                rusqlite::params![
                    revision_id,
                    work_item_id,
                    title,
                    description,
                    repository_id,
                    M0_WORKFLOW_VERSION_ID,
                    M0_TEAM_VERSION_ID,
                    now.as_str()
                ],
            )
            .map_err(|e| DbError::sqlite(DbErrorCode::EventAppendFailed, "insert revision", e))?;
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
                "workItem.create",
                &hash,
                &failure,
                STATE_FAILED,
            );
            return Err(DbCommandError::from_db(error, correlation_id));
        }

        // work_item.created payload is frozen: exactly work_item_id + revision_id.
        let event = NewEvent {
            event_type: CREATE_EVENT.to_string(),
            aggregate_type: CREATE_AGGREGATE.to_string(),
            aggregate_id: work_item_id.clone(),
            source: EVENT_SOURCE.to_string(),
            correlation_id: Some(correlation_id.to_string()),
            causation_id: None,
            payload_json: json!({
                "work_item_id": work_item_id,
                "revision_id": revision_id,
            })
            .to_string(),
            occurred_at: now.clone(),
            recorded_at: now.clone(),
            canonical_preimage: rule::canonical_preimage(
                CREATE_EVENT,
                CREATE_AGGREGATE,
                &work_item_id,
                None,
                "created",
            ),
        };
        match EventRepository::new(&db).append(&event) {
            Ok(_) => {}
            Err(error) => {
                return Err(DbCommandError::from_db(error, correlation_id));
            }
        }

        let response = work_item_view(
            &work_item_id,
            M0_PROJECT_ID,
            title,
            "draft",
            1,
            Some(&revision_id),
        );
        let response_text = response.to_string();
        if let Err(error) = finish_persistent(
            &db,
            &scoped,
            "workItem.create",
            &hash,
            &response_text,
            STATE_COMPLETED,
        ) {
            return Err(DbCommandError::from_db(error, correlation_id));
        }
        Ok(response)
    }

    /// `workItem.setStatus`: move one existing Work Item between the three
    /// board states (待开始 `draft` / 进行中 `running` / 完成 `accepted`) and
    /// append `work_item.status.changed`. Idempotent per (work_item_id, status).
    pub fn set_status(
        &self,
        correlation_id: &str,
        params: &Value,
    ) -> Result<Value, DbCommandError> {
        let object = params
            .as_object()
            .ok_or_else(|| invalid(correlation_id, "workItem.setStatus requires an object"))?;
        const ALLOWED: [&str; 3] = ["work_item_id", "status", "idempotency_key"];
        if let Some(extra) = object.keys().find(|key| !ALLOWED.contains(&key.as_str())) {
            return Err(invalid(
                correlation_id,
                &format!("WorkItemStatusSet has an undeclared field: {extra}"),
            ));
        }
        let work_item_id = required_str(object, "work_item_id", correlation_id)?;
        let status = required_str(object, "status", correlation_id)?;
        let key = required_str(object, "idempotency_key", correlation_id)?;
        if work_item_id.trim().is_empty() || key.trim().is_empty() {
            return Err(invalid(
                correlation_id,
                "work_item_id and idempotency_key must be non-empty",
            ));
        }
        if !BOARD_TARGET_STATUSES.contains(&status) {
            return Err(invalid(
                correlation_id,
                "status must be one of draft | running | accepted",
            ));
        }

        let Some(db) = self.open() else {
            return Err(self.unavailable(correlation_id));
        };
        let scope = target_scope_for_path(&self.db_path);
        let scoped = scoped_idempotency_key("workItem.setStatus", &scope, key);
        let business = json!({ "work_item_id": work_item_id, "status": status });
        let hash = request_hash(business);

        match read_idempotency_row(&db, &scoped) {
            Ok(Some(row)) => {
                if row.request_hash != hash {
                    return Err(DbCommandError::conflict(
                        "same idempotency_key was used with a different workItem.setStatus request",
                        false,
                        correlation_id,
                    ));
                }
                if row.state == STATE_COMPLETED {
                    let Some(response) = row.response_json else {
                        return Err(DbCommandError::new(
                            "IPC_ERROR",
                            "completed workItem.setStatus has no stored result",
                            true,
                            correlation_id,
                        ));
                    };
                    let stored: Value =
                        serde_json::from_str(response.as_str()).map_err(|error| {
                            DbCommandError::new(
                                "IPC_ERROR",
                                format!("stored workItem.setStatus result is unreadable: {error}"),
                                true,
                                correlation_id,
                            )
                        })?;
                    return Ok(stored);
                }
            }
            Ok(None) => {}
            Err(error) => return Err(DbCommandError::from_db(error, correlation_id)),
        }
        if let Err(error) = begin_persistent(&db, &scoped, "workItem.setStatus", &hash) {
            return Err(DbCommandError::from_db(error, correlation_id));
        }

        let existing = db
            .with(|connection| {
                let mut statement = connection
                    .prepare(
                        "SELECT project_id, title, status, current_revision_no \
                         FROM work_items WHERE work_item_id = ?1",
                    )
                    .map_err(|error| {
                        DbError::sqlite(DbErrorCode::EventReadFailed, "prepare work item", error)
                    })?;
                let mut rows = statement.query([work_item_id]).map_err(|error| {
                    DbError::sqlite(DbErrorCode::EventReadFailed, "query work item", error)
                })?;
                let Some(row) = rows.next().map_err(|error| {
                    DbError::sqlite(DbErrorCode::EventReadFailed, "read work item", error)
                })?
                else {
                    return Ok(None);
                };
                Ok::<Option<(String, String, String, i64)>, DbError>(Some((
                    row.get(0)
                        .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "project", e))?,
                    row.get(1)
                        .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "title", e))?,
                    row.get(2)
                        .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "status", e))?,
                    row.get(3).map_err(|e| {
                        DbError::sqlite(DbErrorCode::EventReadFailed, "revision", e)
                    })?,
                )))
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        let Some((project_id, title, previous, revision_no)) = existing else {
            let failure = json!({
                "code": "IPC_INVALID_ARGUMENT",
                "message": "work_item_id does not exist",
                "retryable": false,
            })
            .to_string();
            let _ = finish_persistent(
                &db,
                &scoped,
                "workItem.setStatus",
                &hash,
                &failure,
                STATE_FAILED,
            );
            return Err(invalid(correlation_id, "work_item_id does not exist"));
        };

        let now = rfc3339_from_ms(now_ms());
        let written = db.with_mut(|connection| {
            let tx = connection.transaction().map_err(|error| {
                DbError::sqlite(DbErrorCode::EventAppendFailed, "begin tx", error)
            })?;
            tx.execute(
                "UPDATE work_items SET status = ?2, updated_at = ?3 WHERE work_item_id = ?1",
                rusqlite::params![work_item_id, status, now.as_str()],
            )
            .map_err(|error| {
                DbError::sqlite(DbErrorCode::EventAppendFailed, "update status", error)
            })?;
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
                "workItem.setStatus",
                &hash,
                &failure,
                STATE_FAILED,
            );
            return Err(DbCommandError::from_db(error, correlation_id));
        }

        // Only a real change appends the frozen `work_item.status.changed`
        // event; setting the same status again is a quiet idempotent write.
        if previous != status {
            let event = NewEvent {
                event_type: STATUS_EVENT.to_string(),
                aggregate_type: CREATE_AGGREGATE.to_string(),
                aggregate_id: work_item_id.to_string(),
                source: EVENT_SOURCE.to_string(),
                correlation_id: Some(correlation_id.to_string()),
                causation_id: None,
                payload_json: json!({
                    "work_item_id": work_item_id,
                    "previous_status": previous,
                    "status": status,
                })
                .to_string(),
                occurred_at: now.clone(),
                recorded_at: now.clone(),
                canonical_preimage: rule::canonical_preimage(
                    STATUS_EVENT,
                    CREATE_AGGREGATE,
                    work_item_id,
                    Some(&previous),
                    status,
                ),
            };
            if let Err(error) = EventRepository::new(&db).append(&event) {
                return Err(DbCommandError::from_db(error, correlation_id));
            }
        }

        let revision_id = latest_revision_id(&db, work_item_id);
        let response = work_item_view(
            work_item_id,
            &project_id,
            &title,
            status,
            revision_no,
            Some(&revision_id),
        );
        let response_text = response.to_string();
        if let Err(error) = finish_persistent(
            &db,
            &scoped,
            "workItem.setStatus",
            &hash,
            &response_text,
            STATE_COMPLETED,
        ) {
            return Err(DbCommandError::from_db(error, correlation_id));
        }
        Ok(response)
    }

    /// `workItem.list`: bounded read of the work_items table.
    pub fn list(&self, correlation_id: &str, params: &Value) -> Result<Value, DbCommandError> {
        let object = params
            .as_object()
            .ok_or_else(|| invalid(correlation_id, "workItem.list requires an object"))?;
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
            page_size = size.min(WORK_ITEM_LIST_LIMIT);
        }
        if let Some(value) = object.get("cursor") {
            if !value.is_null() && !value.is_string() {
                return Err(invalid(correlation_id, "cursor must be a string or null"));
            }
        }

        let Some(db) = self.open() else {
            return Err(self.unavailable(correlation_id));
        };
        let rows = db
            .with(|connection| {
                let mut statement = connection
                    .prepare(
                        "SELECT work_item_id, project_id, title, status, current_revision_no \
                         FROM work_items ORDER BY created_at ASC, work_item_id ASC LIMIT ?1",
                    )
                    .map_err(|e| {
                        DbError::sqlite(DbErrorCode::EventAppendFailed, "prepare list", e)
                    })?;
                let mapped = statement
                    .query_map([page_size], |row| {
                        Ok((
                            row.get::<_, String>(0)?,
                            row.get::<_, String>(1)?,
                            row.get::<_, String>(2)?,
                            row.get::<_, String>(3)?,
                            row.get::<_, i64>(4)?,
                        ))
                    })
                    .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "query list", e))?;
                let mut out = Vec::new();
                for row in mapped {
                    out.push(row.map_err(|e| {
                        DbError::sqlite(DbErrorCode::EventReadFailed, "read list row", e)
                    })?);
                }
                Ok::<Vec<(String, String, String, String, i64)>, DbError>(out)
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;

        let items: Vec<Value> = rows
            .iter()
            .map(|(id, project, title, status, revision)| {
                let revision_id = latest_revision_id(&db, id);
                work_item_view(id, project, title, status, *revision, Some(&revision_id))
            })
            .collect();
        Ok(json!({ "items": items, "next_cursor": Value::Null }))
    }
}

fn work_item_view(
    id: &str,
    project_id: &str,
    title: &str,
    status: &str,
    revision_no: i64,
    current_revision_id: Option<&str>,
) -> Value {
    // Only declared, real fields. M2 D4: `current_revision_id` is read from the
    // persisted `work_item_revisions` row (contract already declares it
    // optional) so iterations/tasks can reference the real revision id.
    let mut view = json!({
        "work_item_id": id,
        "project_id": project_id,
        "title": title,
        "status": status,
        "version": revision_no,
    });
    if let Some(revision_id) = current_revision_id {
        if !revision_id.is_empty() {
            view["current_revision_id"] = json!(revision_id);
        }
    }
    view
}

/// Latest persisted revision id for a work item (empty if none/read failed).
fn latest_revision_id(db: &Db, work_item_id: &str) -> String {
    db.with(|connection| {
        Ok(connection
            .query_row(
                "SELECT work_item_revision_id FROM work_item_revisions \
                 WHERE work_item_id = ?1 ORDER BY revision_no DESC LIMIT 1",
                [work_item_id],
                |row| row.get::<_, String>(0),
            )
            .unwrap_or_default())
    })
    .unwrap_or_default()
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

fn hash_salt(instance_id: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    instance_id.hash(&mut hasher);
    hasher.finish()
}
