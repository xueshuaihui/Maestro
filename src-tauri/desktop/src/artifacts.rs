//! M3 D2 artifact registry + handoff runtime.
//!
//! Connects declared-and-frozen `artifact.*` and `handoff.*` commands
//! (contracts/commands.yaml 1.7.0) to existing tables (`projects`, `artifacts`,
//! `handoffs`, `node_tasks`, `task_artifacts`) — no migration, DDL or contract
//! change. Local artifact files are real files whose SHA-256 is verified.

use std::io::Read;
use std::path::{Path, PathBuf};

use maestro_application::events as rule;
use maestro_infrastructure::sqlite::{
    Db, DbConfig, DbError, DbErrorCode, EventRepository, NewEvent,
};
use rusqlite::OptionalExtension;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::db::{
    begin_persistent, finish_persistent, read_idempotency_row, request_hash,
    scoped_idempotency_key, target_scope_for_path, DbCommandError, STATE_COMPLETED, STATE_FAILED,
};
use crate::runtime::{now_ms, rfc3339_from_ms};

const EVENT_SOURCE: &str = "maestro-daemon";
const LIST_LIMIT: i64 = 100;

/// Artifact + handoff command access for one daemon instance.
pub struct ArtifactRuntime {
    db_path: PathBuf,
    instance_id: String,
}

impl ArtifactRuntime {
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
    // artifact.register / list / get / open
    // ------------------------------------------------------------------
    pub fn artifact_register(
        &self,
        correlation_id: &str,
        params: &Value,
    ) -> Result<Value, DbCommandError> {
        const ALLOWED: [&str; 10] = [
            "project_id",
            "artifact_type",
            "name",
            "uri",
            "relative_path",
            "content_hash",
            "size_bytes",
            "media_type",
            "metadata",
            "idempotency_key",
        ];
        let object = params
            .as_object()
            .ok_or_else(|| invalid(correlation_id, "artifact.register requires an object"))?;
        if let Some(extra) = object.keys().find(|key| !ALLOWED.contains(&key.as_str())) {
            return Err(invalid(
                correlation_id,
                &format!("ArtifactRegisterRequest has an undeclared field: {extra}"),
            ));
        }
        let project_id = required_str(object, "project_id", correlation_id)?
            .trim()
            .to_string();
        let artifact_type = required_str(object, "artifact_type", correlation_id)?
            .trim()
            .to_string();
        let name = required_str(object, "name", correlation_id)?.to_string();
        let uri = required_str(object, "uri", correlation_id)?.to_string();
        let content_hash_raw = required_str(object, "content_hash", correlation_id)?;
        let key = required_str(object, "idempotency_key", correlation_id)?;
        if project_id.is_empty()
            || artifact_type.is_empty()
            || name.trim().is_empty()
            || uri.trim().is_empty()
            || key.trim().is_empty()
        {
            return Err(invalid(
                correlation_id,
                "project_id, artifact_type, name, uri and idempotency_key must be non-empty",
            ));
        }
        if !is_sha256_hex(content_hash_raw) {
            return Err(invalid(
                correlation_id,
                "content_hash must be 64 hexadecimal characters",
            ));
        }
        let content_hash = content_hash_raw.to_ascii_lowercase();
        let relative_path =
            optional_str(object, "relative_path", correlation_id)?.map(str::to_string);
        let media_type = optional_str(object, "media_type", correlation_id)?.map(str::to_string);
        let metadata_value = match object.get("metadata") {
            None | Some(Value::Null) => json!({}),
            Some(value) if value.is_object() => value.clone(),
            Some(_) => {
                return Err(invalid(correlation_id, "metadata must be an object"));
            }
        };
        let declared_size = match object.get("size_bytes") {
            None | Some(Value::Null) => None,
            Some(value) => match value.as_i64() {
                Some(size) if size >= 0 => Some(size),
                _ => {
                    return Err(invalid(
                        correlation_id,
                        "size_bytes must be an integer >= 0",
                    ));
                }
            },
        };

        let Some(db) = self.open() else {
            return Err(self.unavailable(correlation_id));
        };
        let scope = target_scope_for_path(&self.db_path);
        let scoped = scoped_idempotency_key("artifact.register", &scope, key);
        let hash = request_hash(json!({
            "project_id": project_id,
            "artifact_type": artifact_type,
            "name": name,
            "uri": uri,
            "relative_path": relative_path,
            "content_hash": content_hash,
            "size_bytes": declared_size,
            "media_type": media_type,
            "metadata": metadata_value,
        }));
        if let Some(stored) =
            check_replay(&db, &scoped, &hash, "artifact.register", correlation_id)?
        {
            return Ok(stored);
        }

        // Real local file: must exist, bytes must match the declared hash and
        // size. Non-local URIs (e.g. https://) are stored as declared metadata.
        let mut size_bytes = declared_size;
        if let Some(path) = resolve_local_uri(&uri) {
            if !path.is_file() {
                return Err(invalid(
                    correlation_id,
                    "artifact uri does not exist as a local file",
                ));
            }
            let digest = sha256_file(&path).map_err(|error| {
                invalid(
                    correlation_id,
                    &format!("artifact uri cannot be read: {error}"),
                )
            })?;
            if digest != content_hash {
                return Err(invalid(
                    correlation_id,
                    "content_hash does not match the local artifact file",
                ));
            }
            let actual_size = std::fs::metadata(&path)
                .map(|metadata| metadata.len() as i64)
                .map_err(|error| {
                    invalid(
                        correlation_id,
                        &format!("artifact size cannot be read: {error}"),
                    )
                })?;
            match size_bytes {
                Some(declared) if declared != actual_size => {
                    return Err(invalid(
                        correlation_id,
                        "size_bytes does not match the local artifact file",
                    ));
                }
                _ => size_bytes = Some(actual_size),
            }
        }

        if let Err(error) = begin_persistent(&db, &scoped, "artifact.register", &hash) {
            return Err(DbCommandError::from_db(error, correlation_id));
        }
        let now = rfc3339_from_ms(now_ms());
        let metadata_json = metadata_value.to_string();
        let inserted = db.with_mut(|connection| {
            let tx = connection.transaction().map_err(|error| {
                DbError::sqlite(DbErrorCode::EventAppendFailed, "begin artifact tx", error)
            })?;
            tx.execute(
                "INSERT INTO projects (project_id, name, workspace_root, created_at, updated_at) \
                 VALUES (?1, ?1, '/', ?2, ?2) ON CONFLICT(project_id) DO NOTHING",
                rusqlite::params![project_id, now.as_str()],
            )
            .map_err(|error| {
                DbError::sqlite(DbErrorCode::EventAppendFailed, "ensure project", error)
            })?;
            let version_no: i64 = tx
                .query_row(
                    "SELECT COALESCE(MAX(version_no), 0) + 1 FROM artifacts \
                     WHERE project_id = ?1 AND uri = ?2",
                    rusqlite::params![project_id, uri],
                    |row| row.get(0),
                )
                .map_err(|error| {
                    DbError::sqlite(DbErrorCode::EventAppendFailed, "artifact version", error)
                })?;
            let artifact_id = format!("art-{}-{version_no}", salt_for(&self.instance_id, &scoped));
            tx.execute(
                "INSERT INTO artifacts (artifact_id, project_id, artifact_type, name, uri, \
                 relative_path, version_no, content_hash, size_bytes, media_type, \
                 metadata_json, created_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
                rusqlite::params![
                    artifact_id,
                    project_id,
                    artifact_type,
                    name,
                    uri,
                    relative_path,
                    version_no,
                    content_hash,
                    size_bytes,
                    media_type,
                    metadata_json,
                    now.as_str()
                ],
            )
            .map_err(|error| {
                DbError::sqlite(DbErrorCode::EventAppendFailed, "insert artifact", error)
            })?;
            tx.commit().map_err(|error| {
                DbError::sqlite(DbErrorCode::EventAppendFailed, "commit artifact tx", error)
            })?;
            Ok((artifact_id, version_no))
        });
        let (artifact_id, version_no) = match inserted {
            Ok(values) => values,
            Err(error) => {
                let _ = finish_persistent(
                    &db,
                    &scoped,
                    "artifact.register",
                    &hash,
                    &error.to_string(),
                    STATE_FAILED,
                );
                return Err(DbCommandError::from_db(error, correlation_id));
            }
        };
        // Project-scoped registration has no task binding in
        // ArtifactRegisterRequest, so artifact.created carries an empty
        // node_task_id and a null attempt_id (see M3-D2 decision log).
        append_event(
            &db,
            "artifact.created",
            "artifact",
            &artifact_id,
            json!({
                "artifact_id": artifact_id,
                "node_task_id": "",
                "attempt_id": null,
                "content_hash": content_hash,
            }),
            None,
            "created",
            &now,
            correlation_id,
        )?;
        let response = artifact_view(
            &artifact_id,
            &project_id,
            &artifact_type,
            &name,
            &uri,
            relative_path.as_deref(),
            version_no,
            &content_hash,
            size_bytes,
            media_type.as_deref(),
            &metadata_json,
            &now,
        );
        finish_persistent(
            &db,
            &scoped,
            "artifact.register",
            &hash,
            &response.to_string(),
            STATE_COMPLETED,
        )
        .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        Ok(response)
    }

    pub fn artifact_list(
        &self,
        correlation_id: &str,
        params: &Value,
    ) -> Result<Value, DbCommandError> {
        const ALLOWED: [&str; 3] = ["work_item_id", "node_task_id", "artifact_type"];
        let object = params
            .as_object()
            .ok_or_else(|| invalid(correlation_id, "artifact.list requires an object"))?;
        if let Some(extra) = object.keys().find(|key| !ALLOWED.contains(&key.as_str())) {
            return Err(invalid(
                correlation_id,
                &format!("ArtifactListRequest has an undeclared field: {extra}"),
            ));
        }
        let work_item_id = optional_scoped_filter(object, "work_item_id", correlation_id)?;
        let node_task_id = optional_scoped_filter(object, "node_task_id", correlation_id)?;
        let artifact_type = optional_scoped_filter(object, "artifact_type", correlation_id)?;
        let Some(db) = self.open() else {
            return Err(self.unavailable(correlation_id));
        };
        let items = db
            .with(|connection| {
                let mut statement = connection
                    .prepare(
                        "SELECT a.artifact_id, a.project_id, a.artifact_type, a.name, a.uri, \
                         a.relative_path, a.version_no, a.content_hash, a.size_bytes, \
                         a.media_type, a.metadata_json, a.created_at \
                         FROM artifacts a \
                         WHERE (?1 IS NULL OR a.artifact_type = ?1) \
                           AND (?2 IS NULL OR a.artifact_id IN ( \
                                SELECT artifact_id FROM task_artifacts WHERE node_task_id = ?2)) \
                           AND (?3 IS NULL OR a.project_id IN ( \
                                SELECT project_id FROM work_items WHERE work_item_id = ?3)) \
                         ORDER BY a.created_at DESC, a.artifact_id DESC LIMIT ?4",
                    )
                    .map_err(read_db_error)?;
                let rows = statement
                    .query_map(
                        rusqlite::params![artifact_type, node_task_id, work_item_id, LIST_LIMIT],
                        |row| {
                            Ok(artifact_view(
                                &row.get::<_, String>(0)?,
                                &row.get::<_, String>(1)?,
                                &row.get::<_, String>(2)?,
                                &row.get::<_, String>(3)?,
                                &row.get::<_, String>(4)?,
                                row.get::<_, Option<String>>(5)?.as_deref(),
                                row.get::<_, i64>(6)?,
                                &row.get::<_, String>(7)?,
                                row.get::<_, Option<i64>>(8)?,
                                row.get::<_, Option<String>>(9)?.as_deref(),
                                &row.get::<_, String>(10)?,
                                &row.get::<_, String>(11)?,
                            ))
                        },
                    )
                    .map_err(read_db_error)?;
                rows.collect::<Result<Vec<_>, _>>().map_err(read_db_error)
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        Ok(json!({ "items": items }))
    }

    pub fn artifact_get(
        &self,
        correlation_id: &str,
        params: &Value,
    ) -> Result<Value, DbCommandError> {
        let id = id_param(correlation_id, params, "artifact.get")?;
        let Some(db) = self.open() else {
            return Err(self.unavailable(correlation_id));
        };
        let view = db
            .with(|connection| {
                connection
                    .query_row(
                        "SELECT artifact_id, project_id, artifact_type, name, uri, relative_path, \
                         version_no, content_hash, size_bytes, media_type, metadata_json, created_at \
                         FROM artifacts WHERE artifact_id = ?1",
                        [id.as_str()],
                        |row| {
                            Ok(artifact_view(
                                &row.get::<_, String>(0)?,
                                &row.get::<_, String>(1)?,
                                &row.get::<_, String>(2)?,
                                &row.get::<_, String>(3)?,
                                &row.get::<_, String>(4)?,
                                row.get::<_, Option<String>>(5)?.as_deref(),
                                row.get::<_, i64>(6)?,
                                &row.get::<_, String>(7)?,
                                row.get::<_, Option<i64>>(8)?,
                                row.get::<_, Option<String>>(9)?.as_deref(),
                                &row.get::<_, String>(10)?,
                                &row.get::<_, String>(11)?,
                            ))
                        },
                    )
                    .optional()
                    .map_err(read_db_error)
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        view.ok_or_else(|| invalid(correlation_id, "artifact id does not exist"))
    }

    pub fn artifact_open(
        &self,
        correlation_id: &str,
        params: &Value,
    ) -> Result<Value, DbCommandError> {
        const ALLOWED: [&str; 2] = ["artifact_id", "idempotency_key"];
        let object = params
            .as_object()
            .ok_or_else(|| invalid(correlation_id, "artifact.open requires an object"))?;
        if let Some(extra) = object.keys().find(|key| !ALLOWED.contains(&key.as_str())) {
            return Err(invalid(
                correlation_id,
                &format!("ArtifactOpenRequest has an undeclared field: {extra}"),
            ));
        }
        let artifact_id = required_str(object, "artifact_id", correlation_id)?;
        if !(8..=128).contains(&artifact_id.len()) {
            return Err(invalid(
                correlation_id,
                "artifact_id must be 8..=128 characters",
            ));
        }
        if let Some(key) = optional_str(object, "idempotency_key", correlation_id)? {
            if key.trim().is_empty() {
                return Err(invalid(
                    correlation_id,
                    "idempotency_key must not be empty when provided",
                ));
            }
        }
        let Some(db) = self.open() else {
            return Err(self.unavailable(correlation_id));
        };
        let artifact = db
            .with(|connection| {
                connection
                    .query_row(
                        "SELECT uri, content_hash FROM artifacts WHERE artifact_id = ?1",
                        [artifact_id],
                        |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
                    )
                    .optional()
                    .map_err(read_db_error)
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        let Some((uri, content_hash)) = artifact else {
            return Err(invalid(correlation_id, "artifact id does not exist"));
        };
        let Some(path) = resolve_local_uri(&uri) else {
            return Ok(json!({
                "state": "external",
                "message": uri,
            }));
        };
        let path_text = path.to_string_lossy().to_string();
        if !path.exists() {
            return Ok(json!({
                "state": "missing",
                "message": path_text,
            }));
        }
        match sha256_file(&path) {
            Ok(digest) if digest == content_hash => Ok(json!({
                "state": "opened",
                "message": path_text,
            })),
            Ok(_) => Ok(json!({
                "state": "hash_mismatch",
                "message": format!("content_hash mismatch for {path_text}"),
            })),
            Err(error) => Ok(json!({
                "state": "unreadable",
                "message": error,
            })),
        }
    }

    // ------------------------------------------------------------------
    // handoff.list / get / accept / consume
    // ------------------------------------------------------------------
    pub fn handoff_list(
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
            .ok_or_else(|| invalid(correlation_id, "handoff.list requires an object"))?;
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
        // Declared scoped filters with no handoff column: accepted and
        // type-checked, then ignored (see M3-D2 decision log).
        let _ = optional_scoped_filter(object, "employee_id", correlation_id)?;
        if let Some(scope_type) = optional_scoped_filter(object, "scope_type", correlation_id)? {
            if !["work_item", "project_ops", "controlled_shared"].contains(&scope_type.as_str()) {
                return Err(invalid(
                    correlation_id,
                    "scope_type must be work_item, project_ops or controlled_shared",
                ));
            }
        }
        let Some(db) = self.open() else {
            return Err(self.unavailable(correlation_id));
        };
        let items = db
            .with(|connection| {
                let mut statement = connection
                    .prepare(
                        "SELECT h.handoff_id, h.source_node_task_id, h.target_node_task_id, \
                         h.payload_json, h.state, h.expires_at, h.created_at, h.accepted_at, \
                         h.consumed_at \
                         FROM handoffs h \
                         JOIN node_tasks s ON s.node_task_id = h.source_node_task_id \
                         JOIN workflow_runs r ON r.workflow_run_id = s.workflow_run_id \
                         JOIN work_items w ON w.work_item_id = r.work_item_id \
                         WHERE (?1 IS NULL OR h.state = ?1) \
                           AND (?2 IS NULL OR h.source_node_task_id = ?2 \
                                OR h.target_node_task_id = ?2) \
                           AND (?3 IS NULL OR r.workflow_run_id = ?3) \
                           AND (?4 IS NULL OR r.work_item_id = ?4) \
                           AND (?5 IS NULL OR w.project_id = ?5) \
                           AND (?6 IS NULL OR h.created_at >= ?6) \
                           AND (?7 IS NULL OR h.created_at <= ?7) \
                         ORDER BY h.created_at DESC, h.handoff_id DESC LIMIT ?8",
                    )
                    .map_err(read_db_error)?;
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
                        |row| {
                            Ok(handoff_view(
                                &row.get::<_, String>(0)?,
                                &row.get::<_, String>(1)?,
                                &row.get::<_, String>(2)?,
                                &row.get::<_, String>(3)?,
                                &row.get::<_, String>(4)?,
                                row.get::<_, Option<String>>(5)?,
                                &row.get::<_, String>(6)?,
                                row.get::<_, Option<String>>(7)?,
                                row.get::<_, Option<String>>(8)?,
                            ))
                        },
                    )
                    .map_err(read_db_error)?;
                rows.collect::<Result<Vec<_>, _>>().map_err(read_db_error)
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        Ok(json!({ "items": items, "next_cursor": null }))
    }

    pub fn handoff_get(
        &self,
        correlation_id: &str,
        params: &Value,
    ) -> Result<Value, DbCommandError> {
        let id = id_param(correlation_id, params, "handoff.get")?;
        let Some(db) = self.open() else {
            return Err(self.unavailable(correlation_id));
        };
        let view = db
            .with(|connection| {
                connection
                    .query_row(
                        "SELECT handoff_id, source_node_task_id, target_node_task_id, payload_json, \
                         state, expires_at, created_at, accepted_at, consumed_at \
                         FROM handoffs WHERE handoff_id = ?1",
                        [id.as_str()],
                        |row| {
                            Ok(handoff_view(
                                &row.get::<_, String>(0)?,
                                &row.get::<_, String>(1)?,
                                &row.get::<_, String>(2)?,
                                &row.get::<_, String>(3)?,
                                &row.get::<_, String>(4)?,
                                row.get::<_, Option<String>>(5)?,
                                &row.get::<_, String>(6)?,
                                row.get::<_, Option<String>>(7)?,
                                row.get::<_, Option<String>>(8)?,
                            ))
                        },
                    )
                    .optional()
                    .map_err(read_db_error)
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        view.ok_or_else(|| invalid(correlation_id, "handoff id does not exist"))
    }

    pub fn handoff_accept(
        &self,
        correlation_id: &str,
        params: &Value,
    ) -> Result<Value, DbCommandError> {
        self.handoff_transition(
            correlation_id,
            params,
            "handoff.accept",
            "created",
            "accepted",
        )
    }

    pub fn handoff_consume(
        &self,
        correlation_id: &str,
        params: &Value,
    ) -> Result<Value, DbCommandError> {
        self.handoff_transition(
            correlation_id,
            params,
            "handoff.consume",
            "accepted",
            "consumed",
        )
    }

    fn handoff_transition(
        &self,
        correlation_id: &str,
        params: &Value,
        method: &str,
        expected_state: &str,
        target_state: &str,
    ) -> Result<Value, DbCommandError> {
        const ALLOWED: [&str; 2] = ["handoff_id", "idempotency_key"];
        let object = params
            .as_object()
            .ok_or_else(|| invalid(correlation_id, &format!("{method} requires an object")))?;
        if let Some(extra) = object.keys().find(|key| !ALLOWED.contains(&key.as_str())) {
            return Err(invalid(
                correlation_id,
                &format!("HandoffAction has an undeclared field: {extra}"),
            ));
        }
        let handoff_id = required_str(object, "handoff_id", correlation_id)?.to_string();
        let key = required_str(object, "idempotency_key", correlation_id)?.to_string();
        if handoff_id.trim().is_empty() || key.trim().is_empty() {
            return Err(invalid(
                correlation_id,
                "handoff_id and idempotency_key must be non-empty",
            ));
        }
        let Some(db) = self.open() else {
            return Err(self.unavailable(correlation_id));
        };
        let scope = target_scope_for_path(&self.db_path);
        let scoped = scoped_idempotency_key(method, &scope, &key);
        let hash = request_hash(json!({
            "handoff_id": handoff_id,
            "action": target_state,
        }));
        if let Some(stored) = check_replay(&db, &scoped, &hash, method, correlation_id)? {
            return Ok(stored);
        }
        let row = db
            .with(|connection| {
                connection
                    .query_row(
                        "SELECT handoff_id, source_node_task_id, target_node_task_id, payload_json, \
                         state, expires_at, created_at, accepted_at, consumed_at \
                         FROM handoffs WHERE handoff_id = ?1",
                        [handoff_id.as_str()],
                        |row| {
                            Ok((
                                handoff_view(
                                    &row.get::<_, String>(0)?,
                                    &row.get::<_, String>(1)?,
                                    &row.get::<_, String>(2)?,
                                    &row.get::<_, String>(3)?,
                                    &row.get::<_, String>(4)?,
                                    row.get::<_, Option<String>>(5)?,
                                    &row.get::<_, String>(6)?,
                                    row.get::<_, Option<String>>(7)?,
                                    row.get::<_, Option<String>>(8)?,
                                ),
                                row.get::<_, String>(4)?,
                                row.get::<_, Option<String>>(5)?,
                            ))
                        },
                    )
                    .optional()
                    .map_err(read_db_error)
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        let Some((mut view, state, expires_at)) = row else {
            return Err(invalid(correlation_id, "handoff id does not exist"));
        };
        let now = rfc3339_from_ms(now_ms());
        if state != expected_state {
            return Err(conflict(
                correlation_id,
                &format!(
                    "handoff is {state}; only {expected_state} handoffs can become {target_state}"
                ),
            ));
        }
        if target_state == "accepted" {
            if let Some(expires) = expires_at.as_deref() {
                if expires <= now.as_str() {
                    if let Err(error) = begin_persistent(&db, &scoped, method, &hash) {
                        return Err(DbCommandError::from_db(error, correlation_id));
                    }
                    let updated = db.with_mut(|connection| {
                        let tx = connection.transaction().map_err(|error| {
                            DbError::sqlite(
                                DbErrorCode::EventAppendFailed,
                                "begin handoff expiry tx",
                                error,
                            )
                        })?;
                        let count = tx
                            .execute(
                                "UPDATE handoffs SET state = 'expired' \
                                 WHERE handoff_id = ?1 AND state = 'created'",
                                [handoff_id.as_str()],
                            )
                            .map_err(|error| {
                                DbError::sqlite(
                                    DbErrorCode::EventAppendFailed,
                                    "expire handoff",
                                    error,
                                )
                            })?;
                        tx.commit().map_err(|error| {
                            DbError::sqlite(
                                DbErrorCode::EventAppendFailed,
                                "commit handoff expiry tx",
                                error,
                            )
                        })?;
                        Ok(count)
                    });
                    if let Err(error) = updated {
                        let _ = finish_persistent(
                            &db,
                            &scoped,
                            method,
                            &hash,
                            &error.to_string(),
                            STATE_FAILED,
                        );
                        return Err(DbCommandError::from_db(error, correlation_id));
                    }
                    append_event(
                        &db,
                        "handoff.state.changed",
                        "handoff",
                        &handoff_id,
                        json!({
                            "handoff_id": handoff_id,
                            "previous_state": "created",
                            "state": "expired",
                            "actor": null,
                        }),
                        Some("created"),
                        "expired",
                        &now,
                        correlation_id,
                    )?;
                    let message = format!("handoff expired at {expires}");
                    let _ = finish_persistent(&db, &scoped, method, &hash, &message, STATE_FAILED);
                    return Err(conflict(correlation_id, "handoff has expired"));
                }
            }
        }
        if let Err(error) = begin_persistent(&db, &scoped, method, &hash) {
            return Err(DbCommandError::from_db(error, correlation_id));
        }
        let (sql, timestamp_column) = if target_state == "accepted" {
            (
                "UPDATE handoffs SET state = 'accepted', accepted_at = ?2 \
                 WHERE handoff_id = ?1 AND state = 'created'",
                "accepted_at",
            )
        } else {
            (
                "UPDATE handoffs SET state = 'consumed', consumed_at = ?2 \
                 WHERE handoff_id = ?1 AND state = 'accepted'",
                "consumed_at",
            )
        };
        let updated = db.with_mut(|connection| {
            let tx = connection.transaction().map_err(|error| {
                DbError::sqlite(DbErrorCode::EventAppendFailed, "begin handoff tx", error)
            })?;
            let count = tx
                .execute(sql, rusqlite::params![handoff_id, now])
                .map_err(|error| {
                    DbError::sqlite(DbErrorCode::EventAppendFailed, "update handoff", error)
                })?;
            tx.commit().map_err(|error| {
                DbError::sqlite(DbErrorCode::EventAppendFailed, "commit handoff tx", error)
            })?;
            Ok(count)
        });
        let affected = match updated {
            Ok(count) => count,
            Err(error) => {
                let _ = finish_persistent(
                    &db,
                    &scoped,
                    method,
                    &hash,
                    &error.to_string(),
                    STATE_FAILED,
                );
                return Err(DbCommandError::from_db(error, correlation_id));
            }
        };
        if affected != 1 {
            let message = format!("handoff state changed concurrently (was {state})");
            let _ = finish_persistent(&db, &scoped, method, &hash, &message, STATE_FAILED);
            return Err(conflict(correlation_id, &message));
        }
        append_event(
            &db,
            "handoff.state.changed",
            "handoff",
            &handoff_id,
            json!({
                "handoff_id": handoff_id,
                "previous_state": expected_state,
                "state": target_state,
                "actor": null,
            }),
            Some(expected_state),
            target_state,
            &now,
            correlation_id,
        )?;
        if let Some(object) = view.as_object_mut() {
            object.insert("state".to_string(), json!(target_state));
            object.insert(timestamp_column.to_string(), json!(now));
        }
        finish_persistent(
            &db,
            &scoped,
            method,
            &hash,
            &view.to_string(),
            STATE_COMPLETED,
        )
        .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        Ok(view)
    }
}

#[allow(clippy::too_many_arguments)]
fn artifact_view(
    artifact_id: &str,
    project_id: &str,
    artifact_type: &str,
    name: &str,
    uri: &str,
    relative_path: Option<&str>,
    version_no: i64,
    content_hash: &str,
    size_bytes: Option<i64>,
    media_type: Option<&str>,
    metadata_json: &str,
    created_at: &str,
) -> Value {
    let metadata: Value = serde_json::from_str(metadata_json).unwrap_or_else(|_| json!({}));
    json!({
        "artifact_id": artifact_id,
        "project_id": project_id,
        "artifact_type": artifact_type,
        "name": name,
        "uri": uri,
        "relative_path": relative_path,
        "version_no": version_no,
        "content_hash": content_hash,
        "size_bytes": size_bytes,
        "media_type": media_type,
        "metadata": metadata,
        "created_at": created_at,
    })
}

#[allow(clippy::too_many_arguments)]
fn handoff_view(
    handoff_id: &str,
    source_node_task_id: &str,
    target_node_task_id: &str,
    payload_json: &str,
    state: &str,
    expires_at: Option<String>,
    created_at: &str,
    accepted_at: Option<String>,
    consumed_at: Option<String>,
) -> Value {
    let payload: Value = match serde_json::from_str::<Value>(payload_json) {
        Ok(value) if value.is_object() => value,
        _ => json!({}),
    };
    json!({
        "handoff_id": handoff_id,
        "source_node_task_id": source_node_task_id,
        "target_node_task_id": target_node_task_id,
        "state": state,
        "payload": payload,
        "expires_at": expires_at,
        "created_at": created_at,
        "accepted_at": accepted_at,
        "consumed_at": consumed_at,
    })
}

fn is_sha256_hex(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// Absolute filesystem path or `file://` URI → local path. Relative paths and
/// remote URIs return `None`.
fn resolve_local_uri(uri: &str) -> Option<PathBuf> {
    if let Some(rest) = uri.strip_prefix("file://") {
        let path = PathBuf::from(rest);
        if path.is_absolute() {
            return Some(path);
        }
        return None;
    }
    let path = Path::new(uri);
    if path.is_absolute() {
        Some(path.to_path_buf())
    } else {
        None
    }
}

fn sha256_file(path: &Path) -> Result<String, String> {
    let mut file = std::fs::File::open(path).map_err(|error| error.to_string())?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 65536];
    loop {
        let read = file.read(&mut buffer).map_err(|error| error.to_string())?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(format!("{:x}", hasher.finalize()))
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

    fn migrated_runtime(tag: &str) -> (TestRoot, ArtifactRuntime, PathBuf) {
        let seq = SEQ.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "maestro-m3-artifacts-{tag}-{}-{seq}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("create temp dir");
        let db_path = path.join("maestro.db");
        let runtime = DbRuntime::new(path.clone());
        runtime
            .migrate(
                "cid-migrate-artifacts",
                &format!("migrate-{tag}-{seq}"),
                "none",
            )
            .expect("real migration");
        let artifacts = ArtifactRuntime::new(db_path.clone(), format!("inst-{tag}"));
        (TestRoot { path }, artifacts, db_path)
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
        run(&["config", "user.email", "m3-d2@example.test"]);
        run(&["config", "user.name", "M3 D2 Test"]);
        std::fs::write(repo.join("README.md"), "m3 d2 handoff fixture\n").expect("write file");
        run(&["add", "README.md"]);
        run(&["commit", "-m", "initial commit"]);
        let head = run(&["rev-parse", "HEAD"]);
        (repo, head)
    }

    #[test]
    fn m3_d2_artifact_handoff_lifecycle_is_real_and_idempotent() {
        let (root, artifacts, db_path) = migrated_runtime("lifecycle");
        let artifact_file = root.path.join("report.md");
        std::fs::write(&artifact_file, "artifact body v1\n").expect("write artifact");
        let artifact_hash = sha256_file(&artifact_file).expect("hash artifact");
        let artifact_uri = artifact_file.to_string_lossy().to_string();

        // artifact.register (real file + hash verification) and replay.
        let register_params = json!({
            "project_id": "project-m0",
            "artifact_type": "doc",
            "name": "M3 D2 report",
            "uri": artifact_uri,
            "relative_path": "report.md",
            "content_hash": artifact_hash,
            "media_type": "text/markdown",
            "metadata": {"origin": "test"},
            "idempotency_key": key("art-reg"),
        });
        let registered = artifacts
            .artifact_register("cid-art-reg", &register_params)
            .expect("artifact.register");
        assert_eq!(
            registered,
            artifacts
                .artifact_register("cid-art-replay", &register_params)
                .expect("artifact.register replay")
        );
        let artifact_id = registered["artifact_id"].as_str().unwrap().to_string();
        assert!(artifact_id.starts_with("art-"));
        assert_eq!(registered["version_no"], 1);
        assert_eq!(registered["content_hash"], artifact_hash);
        assert_eq!(registered["metadata"]["origin"], "test");
        assert_eq!(
            registered["size_bytes"],
            std::fs::metadata(&artifact_file).unwrap().len() as i64
        );

        // Same uri + different key => next version.
        let second = artifacts
            .artifact_register(
                "cid-art-reg-2",
                &json!({
                    "project_id": "project-m0",
                    "artifact_type": "doc",
                    "name": "M3 D2 report v2",
                    "uri": artifact_uri,
                    "content_hash": artifact_hash,
                    "idempotency_key": key("art-reg-2"),
                }),
            )
            .expect("artifact.register v2");
        assert_eq!(second["version_no"], 2);
        assert_ne!(second["artifact_id"], artifact_id);

        // artifact.list / get / open.
        let listed = artifacts
            .artifact_list("cid-art-list", &json!({}))
            .expect("artifact.list");
        assert_eq!(listed["items"].as_array().unwrap().len(), 2);
        let filtered = artifacts
            .artifact_list("cid-art-list-type", &json!({"artifact_type": "doc"}))
            .expect("artifact.list filtered");
        assert_eq!(filtered["items"].as_array().unwrap().len(), 2);
        let empty = artifacts
            .artifact_list("cid-art-list-none", &json!({"artifact_type": "video"}))
            .expect("artifact.list empty");
        assert_eq!(empty["items"].as_array().unwrap().len(), 0);
        let got = artifacts
            .artifact_get("cid-art-get", &json!({"id": artifact_id}))
            .expect("artifact.get");
        assert_eq!(got["uri"], artifact_uri);
        assert_eq!(got["content_hash"], artifact_hash);
        let opened = artifacts
            .artifact_open("cid-art-open", &json!({"artifact_id": artifact_id}))
            .expect("artifact.open");
        assert_eq!(opened["state"], "opened");
        assert_eq!(opened["message"], artifact_uri);

        // Tampered file => hash_mismatch; missing file => missing.
        std::fs::write(&artifact_file, "tampered\n").expect("tamper artifact");
        let mismatch = artifacts
            .artifact_open("cid-art-open-2", &json!({"artifact_id": artifact_id}))
            .expect("artifact.open mismatch");
        assert_eq!(mismatch["state"], "hash_mismatch");
        std::fs::remove_file(&artifact_file).expect("remove artifact");
        let missing = artifacts
            .artifact_open("cid-art-open-3", &json!({"artifact_id": artifact_id}))
            .expect("artifact.open missing");
        assert_eq!(missing["state"], "missing");

        // artifact.register guards.
        assert!(artifacts
            .artifact_register(
                "cid-art-bad-hash",
                &json!({
                    "project_id": "project-m0",
                    "artifact_type": "doc",
                    "name": "bad hash",
                    "uri": "https://example.test/a",
                    "content_hash": "not-a-hash",
                    "idempotency_key": key("bad-hash"),
                }),
            )
            .is_err());
        assert!(artifacts
            .artifact_register(
                "cid-art-bad-file",
                &json!({
                    "project_id": "project-m0",
                    "artifact_type": "doc",
                    "name": "missing file",
                    "uri": root.path.join("does-not-exist.md").to_string_lossy(),
                    "content_hash": "b".repeat(64),
                    "idempotency_key": key("bad-file"),
                }),
            )
            .is_err());
        assert!(artifacts
            .artifact_register(
                "cid-art-bad-field",
                &json!({
                    "project_id": "project-m0",
                    "artifact_type": "doc",
                    "name": "extra",
                    "uri": "https://example.test/a",
                    "content_hash": "c".repeat(64),
                    "idempotency_key": key("bad-field"),
                    "extra": true,
                }),
            )
            .is_err());
        assert!(artifacts
            .artifact_get("cid-art-bad-get", &json!({"id": "art-missing-1"}))
            .is_err());
        assert!(artifacts
            .artifact_open("cid-art-bad-open", &json!({"artifact_id": "art-missing-1"}))
            .is_err());

        // Two real node tasks in one workflow run (via real M3 D1 backend).
        let (repo, head) = init_git_repo(&root.path);
        let workspaces = WorkspaceRuntime::new(db_path.clone(), "inst-m3d2".to_string());
        let repo_created = workspaces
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
        let repository_id = repo_created["repository_id"].as_str().unwrap().to_string();
        let work_items = WorkItemRuntime::new(db_path.clone(), "inst-m3d2".to_string());
        let created = work_items
            .create(
                "cid-wi",
                &json!({
                    "project_id": "project-m0",
                    "title": "M3 D2 handoff",
                    "description": "artifact handoff",
                    "priority": "normal",
                    "repository_id": repository_id,
                    "idempotency_key": key("wi"),
                }),
            )
            .expect("workItem.create");
        let work_item_id = created["work_item_id"].as_str().unwrap().to_string();
        let revision_id = created["current_revision_id"].as_str().unwrap().to_string();
        let tasks = TaskRuntime::new(db_path.clone(), "inst-m3d2".to_string());
        let iteration = tasks
            .iteration_create(
                "cid-it",
                &json!({
                    "work_item_id": work_item_id,
                    "work_item_revision_id": revision_id,
                    "name": "Iteration 1",
                    "goal": "handoff",
                    "exit_criteria": ["handoff consumed"],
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
                        {"task_key": "T-1", "title": "Produce artifact", "iteration_id": iteration_id,
                         "acceptance_criteria": ["artifact registered"]},
                        {"task_key": "T-2", "title": "Consume artifact", "iteration_id": iteration_id,
                         "acceptance_criteria": ["handoff consumed"], "dependency_task_keys": ["T-1"]},
                    ],
                    "idempotency_key": key("batch"),
                }),
            )
            .expect("developmentTask.createBatch");
        let task_ids: Vec<String> = batch["created_task_ids"]
            .as_array()
            .unwrap()
            .iter()
            .map(|value| value.as_str().unwrap().to_string())
            .collect();
        let mut node_ids = Vec::new();
        for task_id in &task_ids {
            let workspace = workspaces
                .workspace_create(
                    "cid-ws",
                    &json!({
                        "node_task_id": task_id,
                        "repository_id": repository_id,
                        "base_commit": head,
                        "workspace_type": "git_worktree",
                        "idempotency_key": key("ws"),
                    }),
                )
                .expect("workspace.create");
            let _ = workspace;
            node_ids.push(format!("nt-{task_id}"));
        }
        let (source_node, target_node) = (node_ids[0].clone(), node_ids[1].clone());
        let run_count: i64 = {
            let connection = rusqlite::Connection::open(&db_path).unwrap();
            connection
                .query_row(
                    "SELECT COUNT(DISTINCT workflow_run_id) FROM node_tasks",
                    [],
                    |row| row.get(0),
                )
                .unwrap()
        };
        assert_eq!(run_count, 1, "both node tasks share the same workflow run");

        // Handoff fixture: contract 1.7.0 declares no handoff.create command,
        // so the created row is seeded directly (satisfies the real triggers).
        let handoff_one = format!("ho-{}", salt_for("seed", "handoff-one"));
        let handoff_two = format!("ho-{}", salt_for("seed", "handoff-two"));
        let seeded_at = rfc3339_from_ms(now_ms());
        {
            let connection = rusqlite::Connection::open(&db_path).unwrap();
            for (handoff_id, expires_at) in [
                (handoff_one.as_str(), None::<&str>),
                (handoff_two.as_str(), Some("2020-01-01T00:00:00.000Z")),
            ] {
                connection
                    .execute(
                        "INSERT INTO handoffs (handoff_id, source_node_task_id, target_node_task_id, \
                         payload_json, state, expires_at, created_at) \
                         VALUES (?1, ?2, ?3, ?4, 'created', ?5, ?6)",
                        rusqlite::params![
                            handoff_id,
                            source_node,
                            target_node,
                            json!({"summary": "handoff fixture", "artifact_id": artifact_id})
                                .to_string(),
                            expires_at,
                            seeded_at
                        ],
                    )
                    .unwrap();
            }
        }

        // handoff.list / get (scoped filters).
        let listed_handoffs = artifacts
            .handoff_list("cid-ho-list", &json!({}))
            .expect("handoff.list");
        assert_eq!(listed_handoffs["items"].as_array().unwrap().len(), 2);
        assert_eq!(listed_handoffs["next_cursor"], Value::Null);
        let by_state = artifacts
            .handoff_list("cid-ho-list-state", &json!({"state": "created"}))
            .expect("handoff.list by state");
        assert_eq!(by_state["items"].as_array().unwrap().len(), 2);
        let by_work_item = artifacts
            .handoff_list("cid-ho-list-wi", &json!({"work_item_id": work_item_id}))
            .expect("handoff.list by work item");
        assert_eq!(by_work_item["items"].as_array().unwrap().len(), 2);
        let by_node = artifacts
            .handoff_list(
                "cid-ho-list-node",
                &json!({"node_task_id": target_node, "state": "created"}),
            )
            .expect("handoff.list by node");
        assert_eq!(by_node["items"].as_array().unwrap().len(), 2);
        let by_project = artifacts
            .handoff_list("cid-ho-list-project", &json!({"project_id": "project-m0"}))
            .expect("handoff.list by project");
        assert_eq!(by_project["items"].as_array().unwrap().len(), 2);
        let got_handoff = artifacts
            .handoff_get("cid-ho-get", &json!({"id": handoff_one}))
            .expect("handoff.get");
        assert_eq!(got_handoff["state"], "created");
        assert_eq!(got_handoff["payload"]["summary"], "handoff fixture");
        assert_eq!(got_handoff["source_node_task_id"], source_node);
        assert_eq!(got_handoff["target_node_task_id"], target_node);

        // accept: consume before accept is rejected.
        assert!(artifacts
            .handoff_consume(
                "cid-ho-consume-early",
                &json!({"handoff_id": handoff_one, "idempotency_key": key("ho-early")}),
            )
            .is_err());
        let accept_params = json!({
            "handoff_id": handoff_one,
            "idempotency_key": key("ho-accept"),
        });
        let accepted = artifacts
            .handoff_accept("cid-ho-accept", &accept_params)
            .expect("handoff.accept");
        assert_eq!(
            accepted,
            artifacts
                .handoff_accept("cid-ho-accept-replay", &accept_params)
                .expect("handoff.accept replay")
        );
        assert_eq!(accepted["state"], "accepted");
        assert!(accepted["accepted_at"].is_string());
        let consume_params = json!({
            "handoff_id": handoff_one,
            "idempotency_key": key("ho-consume"),
        });
        let consumed = artifacts
            .handoff_consume("cid-ho-consume", &consume_params)
            .expect("handoff.consume");
        assert_eq!(
            consumed,
            artifacts
                .handoff_consume("cid-ho-consume-replay", &consume_params)
                .expect("handoff.consume replay")
        );
        assert_eq!(consumed["state"], "consumed");
        assert!(consumed["consumed_at"].is_string());
        let consumed_list = artifacts
            .handoff_list("cid-ho-list-consumed", &json!({"state": "consumed"}))
            .expect("handoff.list consumed");
        assert_eq!(consumed_list["items"].as_array().unwrap().len(), 1);

        // Terminal state rejects another action with a new key.
        assert!(artifacts
            .handoff_consume(
                "cid-ho-consume-again",
                &json!({"handoff_id": handoff_one, "idempotency_key": key("ho-again")}),
            )
            .is_err());
        assert!(artifacts
            .handoff_accept(
                "cid-ho-accept-again",
                &json!({"handoff_id": handoff_one, "idempotency_key": key("ho-again-2")}),
            )
            .is_err());

        // Expired handoff: accept marks it expired and rejects.
        let expired_result = artifacts.handoff_accept(
            "cid-ho-expired",
            &json!({"handoff_id": handoff_two, "idempotency_key": key("ho-expired")}),
        );
        assert!(expired_result.is_err());
        let expired_view = artifacts
            .handoff_get("cid-ho-expired-get", &json!({"id": handoff_two}))
            .expect("handoff.get expired");
        assert_eq!(expired_view["state"], "expired");

        // Guards: unknown ids and undeclared fields.
        assert!(artifacts
            .handoff_get("cid-ho-bad-get", &json!({"id": "ho-missing-1"}))
            .is_err());
        assert!(artifacts
            .handoff_list("cid-ho-bad-list", &json!({"bogus": true}))
            .is_err());
        assert!(artifacts
            .handoff_accept(
                "cid-ho-bad-accept",
                &json!({"handoff_id": "ho-missing-1", "idempotency_key": key("bad")}),
            )
            .is_err());
        assert!(artifacts
            .handoff_list("cid-ho-bad-scope", &json!({"scope_type": "not_a_scope"}),)
            .is_err());

        // Real rows + declared events persisted.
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
            assert_eq!(count("artifact.created"), 2);
            // one accepted, one consumed, one expired transition
            assert_eq!(count("handoff.state.changed"), 3);
            let artifact_rows: i64 = connection
                .query_row("SELECT COUNT(*) FROM artifacts", [], |row| row.get(0))
                .unwrap();
            assert_eq!(artifact_rows, 2);
            let handoff_states: Vec<String> = connection
                .prepare("SELECT state FROM handoffs ORDER BY handoff_id")
                .unwrap()
                .query_map([], |row| row.get(0))
                .unwrap()
                .map(Result::unwrap)
                .collect();
            assert_eq!(handoff_states.len(), 2);
            assert!(handoff_states.contains(&"consumed".to_string()));
            assert!(handoff_states.contains(&"expired".to_string()));
        }
    }
}
