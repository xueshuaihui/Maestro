//! S2-I built-in workflow catalog (`builtinWorkflow.list`, contract 1.12.0)
//! and adoption (`builtinWorkflow.adopt`, contract 1.12.0).
//!
//! Mirrors the built-in job pattern: `db.migrate` seeds the four built-in
//! workflows from `data/builtin-workflows/v1.0.0.json` into the existing
//! `workflow_definitions` / `workflow_versions` / `workflow_nodes` /
//! `workflow_edges` tables. Identification is `workflow_definitions.workflow_id
//! = "builtin:<workflow_key>"` plus a non-null `workflow_versions.builtin_key`.
//! User workflows always have `builtin_key = NULL` and are never touched.
//!
//! `builtinWorkflow.list` is a read-only catalog (latest version per
//! `builtin_key`, ordered by `builtin_key`). `builtinWorkflow.adopt` copies one
//! published built-in workflow into an independent user workflow definition
//! plus a draft version with freshly inserted node/edge rows, so the user draft
//! and the built-in definition share no mutable row or JSON reference.
//!
//! Every argument and state precondition (including "built-in exists and is
//! published" and non-empty target name) runs before `read_idempotency_row` /
//! `begin_persistent`, so a refused call never occupies the caller's
//! idempotency key. Same key + same body replays the stored result; same key +
//! different body returns `IDEMPOTENCY_CONFLICT`.

use std::path::PathBuf;

use maestro_infrastructure::sqlite::{Db, DbConfig, DbError, DbErrorCode};
use rusqlite::OptionalExtension;
use serde_json::{json, Value};

use crate::assets::lock_workflow_writes;
use crate::db::{
    begin_persistent, finish_persistent, read_idempotency_row, request_hash,
    scoped_idempotency_key, target_scope_for_path, DbCommandError, STATE_COMPLETED,
};
use crate::runtime::{now_ms, rfc3339_from_ms};

const ADOPT_METHOD: &str = "builtinWorkflow.adopt";

/// Built-in workflow catalog + adoption access for one daemon instance.
pub struct BuiltinWorkflowsRuntime {
    db_path: PathBuf,
    instance_id: String,
}

impl BuiltinWorkflowsRuntime {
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

    /// `builtinWorkflow.list`: read-only listing of the seeded workflows.
    pub fn list(&self, correlation_id: &str, params: &Value) -> Result<Value, DbCommandError> {
        let object = params
            .as_object()
            .ok_or_else(|| invalid(correlation_id, "builtinWorkflow.list requires an object"))?;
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
        let Some(db) = self.open() else {
            return Err(self.unavailable(correlation_id));
        };
        let rows = db
            .with(|connection| {
                let mut statement = connection
                    .prepare(
                        "SELECT wv.builtin_key, wd.name, wv.workflow_id, wv.workflow_version_id, \
                         wd.status, wv.status, wv.version_no, wv.description, wv.definition_json \
                         FROM workflow_versions wv \
                         JOIN workflow_definitions wd ON wd.workflow_id = wv.workflow_id \
                         WHERE wv.builtin_key IS NOT NULL AND wv.workflow_version_id = ( \
                           SELECT latest.workflow_version_id FROM workflow_versions latest \
                           WHERE latest.builtin_key = wv.builtin_key \
                           ORDER BY latest.version_no DESC, latest.created_at DESC, \
                                    latest.workflow_version_id DESC LIMIT 1 \
                         ) \
                         ORDER BY wv.builtin_key ASC LIMIT ?1",
                    )
                    .map_err(|error| {
                        DbError::sqlite(
                            DbErrorCode::EventReadFailed,
                            "prepare built-in workflow list",
                            error,
                        )
                    })?;
                let mapped = statement
                    .query_map([page_size], |row| {
                        Ok(BuiltinWorkflowRow {
                            builtin_key: row.get(0)?,
                            name: row.get(1)?,
                            workflow_id: row.get(2)?,
                            workflow_version_id: row.get(3)?,
                            workflow_status: row.get(4)?,
                            version_status: row.get(5)?,
                            version_no: row.get(6)?,
                            description: row.get(7)?,
                            definition_json: row.get(8)?,
                        })
                    })
                    .map_err(|error| {
                        DbError::sqlite(
                            DbErrorCode::EventReadFailed,
                            "query built-in workflow list",
                            error,
                        )
                    })?;
                let mut out = Vec::new();
                for row in mapped {
                    out.push(row.map_err(|error| {
                        DbError::sqlite(
                            DbErrorCode::EventReadFailed,
                            "read built-in workflow list row",
                            error,
                        )
                    })?);
                }
                Ok::<Vec<BuiltinWorkflowRow>, DbError>(out)
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        let mut items = Vec::with_capacity(rows.len());
        for row in &rows {
            let nodes = read_nodes(&db, &row.workflow_version_id, correlation_id)?;
            let edges = read_edges(&db, &row.workflow_version_id, correlation_id)?;
            items.push(workflow_view(row, nodes, edges));
        }
        Ok(json!({ "items": items }))
    }

    /// `builtinWorkflow.adopt`: copy one published built-in workflow into an
    /// independent user draft.
    pub fn adopt(&self, correlation_id: &str, params: &Value) -> Result<Value, DbCommandError> {
        const ALLOWED: [&str; 3] = ["builtin_key", "name", "idempotency_key"];
        let object = params
            .as_object()
            .ok_or_else(|| invalid(correlation_id, "builtinWorkflow.adopt requires an object"))?;
        if let Some(extra) = object.keys().find(|key| !ALLOWED.contains(&key.as_str())) {
            return Err(invalid(
                correlation_id,
                &format!("BuiltinWorkflowAdoptRequest has an undeclared field: {extra}"),
            ));
        }
        let builtin_key = required_str(object, "builtin_key", correlation_id)?;
        if builtin_key.trim().is_empty() {
            return Err(invalid(correlation_id, "builtin_key must not be empty"));
        }
        // TC-136.S02 failure path: adopting without a target name / empty name
        // is rejected at the argument layer before any database write.
        let name = required_str(object, "name", correlation_id)?;
        if name.trim().is_empty() {
            return Err(invalid(correlation_id, "name must not be empty"));
        }
        if name.len() > 500 {
            return Err(invalid(correlation_id, "name exceeds 500 characters"));
        }
        let key = required_str(object, "idempotency_key", correlation_id)?;
        if key.trim().is_empty() {
            return Err(invalid(correlation_id, "idempotency_key must not be empty"));
        }

        // Serialise with updateDraft/publish/deprecate and with other adopts:
        // the name-uniqueness and idempotency checks below must stay true until
        // the adopt transaction commits (TC-139.S01 / TC-139.S02).
        let _workflow_guard = lock_workflow_writes();
        let Some(db) = self.open() else {
            return Err(self.unavailable(correlation_id));
        };

        // --- Preconditions, all before read_idempotency_row / begin_persistent. ---
        let source = db
            .with(|connection| {
                let record = connection
                    .query_row(
                        "SELECT wv.workflow_id, wv.workflow_version_id, wv.version_no, \
                         wv.description, wv.definition_json, wv.max_rework_rounds, \
                         wv.status, wd.status \
                         FROM workflow_versions wv \
                         JOIN workflow_definitions wd ON wd.workflow_id = wv.workflow_id \
                         WHERE wv.builtin_key = ?1 \
                         ORDER BY wv.version_no DESC, wv.created_at DESC LIMIT 1",
                        [builtin_key],
                        |row| {
                            Ok(AdoptSource {
                                source_workflow_id: row.get(0)?,
                                source_version_id: row.get(1)?,
                                source_version_no: row.get(2)?,
                                description: row.get(3)?,
                                definition_json: row.get(4)?,
                                max_rework_rounds: row.get(5)?,
                                version_status: row.get(6)?,
                                workflow_status: row.get(7)?,
                            })
                        },
                    )
                    .optional()
                    .map_err(|error| {
                        DbError::sqlite(
                            DbErrorCode::EventReadFailed,
                            "read built-in workflow",
                            error,
                        )
                    })?;
                Ok::<Option<AdoptSource>, DbError>(record)
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        let Some(source) = source else {
            return Err(invalid(correlation_id, "built-in workflow does not exist"));
        };
        if source.version_status != "published" || source.workflow_status != "published" {
            return Err(invalid(
                correlation_id,
                "built-in workflow version is not published",
            ));
        }

        let scope = target_scope_for_path(&self.db_path);
        let scoped = scoped_idempotency_key(ADOPT_METHOD, &scope, key);
        let business = json!({ "builtin_key": builtin_key, "name": name });
        let hash = request_hash(business);
        match read_idempotency_row(&db, &scoped) {
            Ok(Some(row)) => {
                if row.request_hash != hash {
                    return Err(DbCommandError::conflict(
                        "same idempotency_key was used with a different builtinWorkflow.adopt request",
                        false,
                        correlation_id,
                    ));
                }
                if row.state == STATE_COMPLETED {
                    let Some(response) = row.response_json else {
                        return Err(DbCommandError::new(
                            "IPC_ERROR",
                            "completed builtinWorkflow.adopt has no stored result",
                            true,
                            correlation_id,
                        ));
                    };
                    let stored: Value =
                        serde_json::from_str(response.as_str()).map_err(|error| {
                            DbCommandError::new(
                                "IPC_ERROR",
                                format!(
                                    "stored builtinWorkflow.adopt result is unreadable: {error}"
                                ),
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
        // TC-139.S01: the target name must be unique across all workflow
        // definitions. Checked after the replay branch (a replay of the very
        // adopt that created the name must still return its stored result) and
        // before begin_persistent, so a duplicate-name refusal leaves no
        // idempotency row behind.
        let name_taken: i64 = db
            .with(|connection| {
                connection
                    .query_row(
                        "SELECT COUNT(*) FROM workflow_definitions WHERE name = ?1",
                        [name],
                        |row| row.get(0),
                    )
                    .map_err(|error| {
                        DbError::sqlite(DbErrorCode::EventReadFailed, "check workflow name", error)
                    })
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        if name_taken > 0 {
            return Err(invalid(
                correlation_id,
                "a workflow with this name already exists",
            ));
        }
        if let Err(error) = begin_persistent(&db, &scoped, ADOPT_METHOD, &hash) {
            return Err(DbCommandError::from_db(error, correlation_id));
        }

        let now = rfc3339_from_ms(now_ms());
        let salt = format!("{:016x}", now_ms() ^ hash_salt(&self.instance_id));
        let workflow_id = format!("workflow-{salt}");
        let version_id = format!("workflow-v1-{salt}");

        let written = db.with_mut(|connection| {
            let tx = connection.transaction().map_err(|error| {
                DbError::sqlite(DbErrorCode::EventAppendFailed, "begin adopt tx", error)
            })?;
            tx.execute(
                "INSERT INTO workflow_definitions \
                 (workflow_id, name, status, created_at, updated_at) \
                 VALUES (?1, ?2, 'draft', ?3, ?3)",
                rusqlite::params![workflow_id, name, now],
            )
            .map_err(|error| {
                DbError::sqlite(DbErrorCode::EventAppendFailed, "insert adopted workflow", error)
            })?;
            tx.execute(
                "INSERT INTO workflow_versions \
                 (workflow_version_id, workflow_id, version_no, description, definition_json, \
                  max_rework_rounds, status, created_at, builtin_key) \
                 VALUES (?1, ?2, 1, ?3, ?4, ?5, 'draft', ?6, NULL)",
                rusqlite::params![
                    version_id,
                    workflow_id,
                    source.description,
                    source.definition_json,
                    source.max_rework_rounds,
                    now,
                ],
            )
            .map_err(|error| {
                DbError::sqlite(DbErrorCode::EventAppendFailed, "insert adopted version", error)
            })?;
            // Deep-copy nodes from the source built-in version into fresh rows.
            let node_count: i64 = tx
                .query_row(
                    "SELECT COUNT(*) FROM workflow_nodes WHERE workflow_version_id = ?1",
                    [&source.source_version_id],
                    |row| row.get(0),
                )
                .map_err(|error| {
                    DbError::sqlite(DbErrorCode::EventReadFailed, "count source nodes", error)
                })?;
            for index in 0..node_count {
                let row = tx
                    .query_row(
                        "SELECT node_key, title, node_type, required_role_version_id, \
                         input_schema_json, output_schema_json, instruction_template, \
                         required_capabilities_json, acceptance_rules_json, timeout_policy_json, \
                         retry_policy_json, failure_policy_json, node_config_json \
                         FROM workflow_nodes WHERE workflow_version_id = ?1 \
                         ORDER BY rowid ASC LIMIT 1 OFFSET ?2",
                        rusqlite::params![source.source_version_id, index],
                        |row| {
                            Ok((
                                row.get::<_, String>(0)?,
                                row.get::<_, String>(1)?,
                                row.get::<_, String>(2)?,
                                row.get::<_, Option<String>>(3)?,
                                row.get::<_, String>(4)?,
                                row.get::<_, String>(5)?,
                                row.get::<_, String>(6)?,
                                row.get::<_, String>(7)?,
                                row.get::<_, String>(8)?,
                                row.get::<_, String>(9)?,
                                row.get::<_, String>(10)?,
                                row.get::<_, String>(11)?,
                                row.get::<_, String>(12)?,
                            ))
                        },
                    )
                    .map_err(|error| {
                        DbError::sqlite(DbErrorCode::EventReadFailed, "read source node", error)
                    })?;
                let node_id = format!("nd-{version_id}-{index}");
                tx.execute(
                    "INSERT INTO workflow_nodes \
                     (node_definition_id, workflow_version_id, node_key, title, node_type, \
                      required_role_version_id, input_schema_json, output_schema_json, \
                      instruction_template, required_capabilities_json, acceptance_rules_json, \
                      timeout_policy_json, retry_policy_json, failure_policy_json, node_config_json) \
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
                    rusqlite::params![
                        node_id,
                        version_id,
                        row.0,
                        row.1,
                        row.2,
                        row.3,
                        row.4,
                        row.5,
                        row.6,
                        row.7,
                        row.8,
                        row.9,
                        row.10,
                        row.11,
                        row.12,
                    ],
                )
                .map_err(|error| {
                    DbError::sqlite(DbErrorCode::EventAppendFailed, "insert adopted node", error)
                })?;
            }
            let edge_count: i64 = tx
                .query_row(
                    "SELECT COUNT(*) FROM workflow_edges WHERE workflow_version_id = ?1",
                    [&source.source_version_id],
                    |row| row.get(0),
                )
                .map_err(|error| {
                    DbError::sqlite(DbErrorCode::EventReadFailed, "count source edges", error)
                })?;
            for index in 0..edge_count {
                let edge = tx
                    .query_row(
                        "SELECT from_node_key, to_node_key, condition_json, dependency_mode \
                         FROM workflow_edges WHERE workflow_version_id = ?1 \
                         ORDER BY rowid ASC LIMIT 1 OFFSET ?2",
                        rusqlite::params![source.source_version_id, index],
                        |row| {
                            Ok((
                                row.get::<_, String>(0)?,
                                row.get::<_, String>(1)?,
                                row.get::<_, String>(2)?,
                                row.get::<_, String>(3)?,
                            ))
                        },
                    )
                    .map_err(|error| {
                        DbError::sqlite(DbErrorCode::EventReadFailed, "read source edge", error)
                    })?;
                let edge_id = format!("ed-{version_id}-{index}");
                tx.execute(
                    "INSERT INTO workflow_edges \
                     (edge_id, workflow_version_id, from_node_key, to_node_key, condition_json, \
                      dependency_mode) \
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    rusqlite::params![
                        edge_id,
                        version_id,
                        edge.0,
                        edge.1,
                        edge.2,
                        edge.3,
                    ],
                )
                .map_err(|error| {
                    DbError::sqlite(DbErrorCode::EventAppendFailed, "insert adopted edge", error)
                })?;
            }
            tx.commit().map_err(|error| {
                DbError::sqlite(DbErrorCode::EventAppendFailed, "commit adopt tx", error)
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
            let _ = finish_persistent(&db, &scoped, ADOPT_METHOD, &hash, &failure, "failed");
            return Err(DbCommandError::from_db(error, correlation_id));
        }

        let response = json!({
            "workflow_id": workflow_id,
            "workflow_version_id": version_id,
            "builtin_key": builtin_key,
            "name": name,
            "status": "draft",
            "version_no": 1,
        });
        let response_text = response.to_string();
        if let Err(error) = finish_persistent(
            &db,
            &scoped,
            ADOPT_METHOD,
            &hash,
            &response_text,
            STATE_COMPLETED,
        ) {
            return Err(DbCommandError::from_db(error, correlation_id));
        }
        Ok(response)
    }
}

struct BuiltinWorkflowRow {
    builtin_key: String,
    name: String,
    workflow_id: String,
    workflow_version_id: String,
    workflow_status: String,
    version_status: String,
    version_no: i64,
    description: String,
    definition_json: String,
}

struct AdoptSource {
    #[allow(dead_code)]
    source_workflow_id: String,
    source_version_id: String,
    #[allow(dead_code)]
    source_version_no: i64,
    description: String,
    definition_json: String,
    max_rework_rounds: i64,
    version_status: String,
    workflow_status: String,
}

fn workflow_view(row: &BuiltinWorkflowRow, nodes: Vec<Value>, edges: Vec<Value>) -> Value {
    let definition: Value =
        serde_json::from_str(&row.definition_json).unwrap_or_else(|_| json!({}));
    let gates = definition
        .get("gates")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let gate_options = definition
        .get("gate_options")
        .cloned()
        .unwrap_or_else(|| json!({}));
    json!({
        "builtin_key": row.builtin_key,
        "name": row.name,
        "workflow_id": row.workflow_id,
        "workflow_version_id": row.workflow_version_id,
        "workflow_status": row.workflow_status,
        "version_status": row.version_status,
        "version_no": row.version_no,
        "description": row.description,
        "gates": gates,
        "gate_options": gate_options,
        "nodes": nodes,
        "edges": edges,
    })
}

fn parse_json_or(text: &str, fallback: Value) -> Value {
    serde_json::from_str(text).unwrap_or(fallback)
}

fn read_nodes(
    db: &Db,
    version_id: &str,
    correlation_id: &str,
) -> Result<Vec<Value>, DbCommandError> {
    db.with(|connection| {
        let mut statement = connection
            .prepare(
                "SELECT node_key, title, node_type, required_role_version_id, \
                 instruction_template, node_config_json \
                 FROM workflow_nodes WHERE workflow_version_id = ?1 ORDER BY rowid ASC",
            )
            .map_err(|error| {
                DbError::sqlite(
                    DbErrorCode::EventReadFailed,
                    "prepare workflow nodes",
                    error,
                )
            })?;
        let mapped = statement
            .query_map([version_id], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, Option<String>>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                ))
            })
            .map_err(|error| {
                DbError::sqlite(DbErrorCode::EventReadFailed, "query workflow nodes", error)
            })?;
        let mut out = Vec::new();
        for row in mapped {
            let (node_key, title, node_type, role, template, config) = row.map_err(|error| {
                DbError::sqlite(DbErrorCode::EventReadFailed, "read workflow node", error)
            })?;
            out.push(json!({
                "node_key": node_key,
                "title": title,
                "node_type": node_type,
                "required_role_version_id": role,
                "instruction_template": template,
                "node_config": parse_json_or(&config, json!({})),
            }));
        }
        Ok::<Vec<Value>, DbError>(out)
    })
    .map_err(|error| DbCommandError::from_db(error, correlation_id))
}

fn read_edges(
    db: &Db,
    version_id: &str,
    correlation_id: &str,
) -> Result<Vec<Value>, DbCommandError> {
    db.with(|connection| {
        let mut statement = connection
            .prepare(
                "SELECT from_node_key, to_node_key, dependency_mode \
                 FROM workflow_edges WHERE workflow_version_id = ?1 ORDER BY rowid ASC",
            )
            .map_err(|error| {
                DbError::sqlite(
                    DbErrorCode::EventReadFailed,
                    "prepare workflow edges",
                    error,
                )
            })?;
        let mapped = statement
            .query_map([version_id], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            })
            .map_err(|error| {
                DbError::sqlite(DbErrorCode::EventReadFailed, "query workflow edges", error)
            })?;
        let mut out = Vec::new();
        for row in mapped {
            let (from, to, mode) = row.map_err(|error| {
                DbError::sqlite(DbErrorCode::EventReadFailed, "read workflow edge", error)
            })?;
            out.push(json!({
                "from_node_key": from,
                "to_node_key": to,
                "dependency_mode": mode,
            }));
        }
        Ok::<Vec<Value>, DbError>(out)
    })
    .map_err(|error| DbCommandError::from_db(error, correlation_id))
}

fn hash_salt(instance_id: &str) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in instance_id.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

fn required_str<'a>(
    object: &'a serde_json::Map<String, Value>,
    key: &str,
    correlation_id: &str,
) -> Result<&'a str, DbCommandError> {
    match object.get(key) {
        Some(Value::String(value)) if !value.trim().is_empty() => Ok(value),
        Some(Value::String(_)) => Err(invalid(correlation_id, &format!("{key} must not be empty"))),
        Some(_) => Err(invalid(correlation_id, &format!("{key} must be a string"))),
        None => Err(invalid(correlation_id, &format!("{key} is required"))),
    }
}

fn invalid(correlation_id: &str, message: &str) -> DbCommandError {
    DbCommandError::new("IPC_INVALID_ARGUMENT", message, false, correlation_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::{AssetKind, AssetRuntime};
    use crate::db::DbRuntime;
    use std::path::PathBuf;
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

    struct Fixture {
        _root: TestRoot,
        builtin: BuiltinWorkflowsRuntime,
        assets: AssetRuntime,
        db_runtime: DbRuntime,
        db_path: PathBuf,
    }

    fn migrated(tag: &str) -> Fixture {
        let seq = SEQ.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "maestro-s2i-builtin-wf-{tag}-{}-{seq}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("create temp dir");
        let db_path = path.join("maestro.db");
        let db_runtime = DbRuntime::new(path.clone());
        db_runtime
            .migrate(
                "cid-migrate-builtin-wf",
                &format!("migrate-builtin-wf-{tag}-{seq}"),
                "none",
            )
            .expect("real migration with built-in workflow seed");
        Fixture {
            _root: TestRoot { path },
            builtin: BuiltinWorkflowsRuntime::new(db_path.clone(), format!("inst-{tag}")),
            assets: AssetRuntime::new(db_path.clone(), format!("inst-{tag}")),
            db_runtime,
            db_path,
        }
    }

    fn key(prefix: &str) -> String {
        format!("{prefix}-{}", SEQ.fetch_add(1, Ordering::Relaxed))
    }

    fn connection(fx: &Fixture) -> rusqlite::Connection {
        rusqlite::Connection::open(&fx.db_path).expect("open db")
    }

    fn count(fx: &Fixture, sql: &str) -> i64 {
        connection(fx)
            .query_row(sql, [], |row| row.get(0))
            .expect("count")
    }

    fn idempotency_rows(fx: &Fixture, method: &str, key: &str) -> i64 {
        let scoped = scoped_idempotency_key(method, &target_scope_for_path(&fx.db_path), key);
        connection(fx)
            .query_row(
                "SELECT COUNT(*) FROM command_idempotency WHERE idempotency_key = ?1",
                [scoped.as_str()],
                |row| row.get(0),
            )
            .expect("probe idempotency rows")
    }

    #[test]
    fn s2_i_list_seeds_four_builtin_workflows_with_nodes_edges_and_roles() {
        let fx = migrated("list");
        let list = fx
            .builtin
            .list("cid-list", &json!({}))
            .expect("builtinWorkflow.list");
        let items = list["items"].as_array().expect("items");
        assert_eq!(items.len(), 4);
        let keys: Vec<&str> = items
            .iter()
            .map(|item| item["builtin_key"].as_str().unwrap())
            .collect();
        assert_eq!(
            keys,
            vec![
                "a_requirement_driven",
                "b_case_driven",
                "c_incident_driven",
                "d_compliance_debt_driven"
            ]
        );
        // Every view exposes exactly the 12 declared fields.
        for item in items {
            assert_eq!(item.as_object().unwrap().len(), 12);
            assert_eq!(item["workflow_status"], "published");
            assert_eq!(item["version_status"], "published");
            assert_eq!(item["version_no"], 1);
            assert!(item["workflow_id"]
                .as_str()
                .unwrap()
                .starts_with("builtin:"));
            assert!(!item["nodes"].as_array().unwrap().is_empty());
            assert!(!item["edges"].as_array().unwrap().is_empty());
        }
        let find = |key: &str| {
            items
                .iter()
                .find(|item| item["builtin_key"] == key)
                .unwrap()
                .clone()
        };
        let a = find("a_requirement_driven");
        assert_eq!(
            a["gates"],
            json!(["G1", "G2", "G3", "G4", "G5", "G6", "G7", "G8"])
        );
        assert_eq!(a["nodes"].as_array().unwrap().len(), 11);
        assert_eq!(a["edges"].as_array().unwrap().len(), 11);
        let b = find("b_case_driven");
        assert_eq!(
            b["gates"],
            json!(["G1", "G2c", "G3", "G4", "G5", "G6c", "G7", "G8"])
        );
        assert_eq!(b["gate_options"]["G3"]["croppable"], true);
        assert_eq!(b["gate_options"]["G5"]["optional"], true);
        assert_eq!(
            find("c_incident_driven")["gates"],
            json!(["I1", "I2", "I3"])
        );
        assert_eq!(
            find("d_compliance_debt_driven")["gates"],
            json!(["G1d", "G4", "G6", "G7", "E1"])
        );
        // Database counts: 4 built-in defs/versions, 28 nodes, 25 edges.
        assert_eq!(
            count(
                &fx,
                "SELECT COUNT(*) FROM workflow_definitions WHERE workflow_id LIKE 'builtin:%'"
            ),
            4
        );
        assert_eq!(
            count(
                &fx,
                "SELECT COUNT(*) FROM workflow_versions WHERE builtin_key IS NOT NULL"
            ),
            4
        );
        assert_eq!(
            count(
                &fx,
                "SELECT COUNT(*) FROM workflow_nodes n JOIN workflow_versions v \
                 ON v.workflow_version_id = n.workflow_version_id WHERE v.builtin_key IS NOT NULL"
            ),
            28
        );
        assert_eq!(
            count(
                &fx,
                "SELECT COUNT(*) FROM workflow_edges e JOIN workflow_versions v \
                 ON v.workflow_version_id = e.workflow_version_id WHERE v.builtin_key IS NOT NULL"
            ),
            25
        );
        // Every built-in node role resolves to a seeded built-in job version.
        let missing = count(
            &fx,
            "SELECT COUNT(*) FROM workflow_nodes n \
             JOIN workflow_versions v ON v.workflow_version_id = n.workflow_version_id \
             LEFT JOIN role_versions rv ON rv.role_version_id = n.required_role_version_id \
             WHERE v.builtin_key IS NOT NULL \
               AND (rv.role_version_id IS NULL OR rv.builtin_key IS NULL)",
        );
        assert_eq!(missing, 0);
    }

    #[test]
    fn s2_i_adopt_creates_independent_draft_and_is_idempotent() {
        let fx = migrated("adopt");
        let before_builtin: String = connection(&fx)
            .query_row(
                "SELECT definition_json FROM workflow_versions WHERE builtin_key = 'a_requirement_driven'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        let adopt_key = key("adopt");
        let params = json!({
            "builtin_key": "a_requirement_driven",
            "name": "我的需求流程",
            "idempotency_key": adopt_key,
        });
        let adopted = fx.builtin.adopt("cid-adopt", &params).expect("adopt");
        assert_eq!(adopted.as_object().unwrap().len(), 6);
        let workflow_id = adopted["workflow_id"].as_str().unwrap().to_string();
        let version_id = adopted["workflow_version_id"].as_str().unwrap().to_string();
        assert!(workflow_id.starts_with("workflow-"));
        assert_eq!(adopted["status"], "draft");
        assert_eq!(adopted["version_no"], 1);
        assert_eq!(adopted["name"], "我的需求流程");
        assert_eq!(adopted["builtin_key"], "a_requirement_driven");
        assert_eq!(
            count(
                &fx,
                &format!(
                    "SELECT COUNT(*) FROM workflow_versions WHERE workflow_id = '{workflow_id}' \
                     AND builtin_key IS NULL AND status = 'draft' AND version_no = 1"
                )
            ),
            1
        );
        assert_eq!(
            count(
                &fx,
                &format!(
                    "SELECT COUNT(*) FROM workflow_nodes WHERE workflow_version_id = '{version_id}'"
                )
            ),
            11
        );
        assert_eq!(
            count(
                &fx,
                &format!(
                    "SELECT COUNT(*) FROM workflow_edges WHERE workflow_version_id = '{version_id}'"
                )
            ),
            11
        );
        // Node roles are copied verbatim, not dropped.
        assert_eq!(
            count(
                &fx,
                &format!(
                    "SELECT COUNT(*) FROM workflow_nodes WHERE workflow_version_id = '{version_id}' \
                     AND required_role_version_id LIKE 'builtin:%:v1'"
                )
            ),
            11
        );
        // Editing the user copy never touches the built-in definition rows.
        connection(&fx)
            .execute(
                "UPDATE workflow_versions SET definition_json = '{\"edited\":true}' \
                 WHERE workflow_version_id = ?1",
                [&version_id],
            )
            .unwrap();
        connection(&fx)
            .execute(
                "UPDATE workflow_nodes SET title = 'edited' WHERE workflow_version_id = ?1",
                [&version_id],
            )
            .unwrap();
        let after_builtin: String = connection(&fx)
            .query_row(
                "SELECT definition_json FROM workflow_versions WHERE builtin_key = 'a_requirement_driven'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(before_builtin, after_builtin);
        assert_eq!(
            count(
                &fx,
                "SELECT COUNT(*) FROM workflow_nodes n \
                 JOIN workflow_versions v ON v.workflow_version_id = n.workflow_version_id \
                 WHERE v.builtin_key IS NOT NULL AND n.title = 'edited'"
            ),
            0
        );

        // Same key + same body replays the stored result with no new rows.
        let replay = fx.builtin.adopt("cid-replay", &params).expect("replay");
        assert_eq!(replay, adopted);
        assert_eq!(
            count(
                &fx,
                "SELECT COUNT(*) FROM workflow_definitions WHERE workflow_id NOT LIKE 'builtin:%'"
            ),
            1
        );
        // Same key + different body is an idempotency conflict.
        let conflict = fx
            .builtin
            .adopt(
                "cid-conflict",
                &json!({
                    "builtin_key": "a_requirement_driven",
                    "name": "另一个名字",
                    "idempotency_key": adopt_key,
                }),
            )
            .expect_err("different body must conflict");
        assert_eq!(conflict.code, "IDEMPOTENCY_CONFLICT");
    }

    #[test]
    fn s2_i_adopt_rejects_bad_input_without_occupying_the_idempotency_key() {
        let fx = migrated("reject");
        let bad_key = key("same-key");
        for params in [
            json!({"builtin_key": "a_requirement_driven", "idempotency_key": bad_key}),
            json!({"builtin_key": "a_requirement_driven", "name": "   ", "idempotency_key": bad_key}),
            json!({"builtin_key": "no_such_workflow", "name": "X", "idempotency_key": bad_key}),
        ] {
            let error = fx
                .builtin
                .adopt("cid-reject", &params)
                .expect_err("must reject before occupying the key");
            assert_eq!(error.code, "IPC_INVALID_ARGUMENT");
        }
        assert_eq!(idempotency_rows(&fx, ADOPT_METHOD, &bad_key), 0);
        let adopted = fx
            .builtin
            .adopt(
                "cid-ok",
                &json!({
                    "builtin_key": "a_requirement_driven",
                    "name": "合法名字",
                    "idempotency_key": bad_key,
                }),
            )
            .expect("same key remains available for a valid adopt");
        assert_eq!(adopted["name"], "合法名字");
    }

    #[test]
    fn s2_i_builtin_workflow_is_read_only_and_refusal_does_not_occupy_keys() {
        let fx = migrated("readonly");
        let snapshot: Vec<i64> = connection(&fx)
            .prepare(
                "SELECT (SELECT COUNT(*) FROM workflow_versions WHERE builtin_key IS NOT NULL), \
                 (SELECT COUNT(*) FROM workflow_nodes n JOIN workflow_versions v \
                    ON v.workflow_version_id = n.workflow_version_id WHERE v.builtin_key IS NOT NULL), \
                 (SELECT COUNT(*) FROM workflow_edges e JOIN workflow_versions v \
                    ON v.workflow_version_id = e.workflow_version_id WHERE v.builtin_key IS NOT NULL)",
            )
            .unwrap()
            .query_row([], |row| Ok(vec![row.get(0)?, row.get(1)?, row.get(2)?]))
            .unwrap();
        let builtin_id = "builtin:a_requirement_driven";
        let builtin_version = "builtin:a_requirement_driven:v1";

        // publish rejected at the IPC boundary, key not occupied.
        let publish_key = key("builtin-publish");
        let err = fx
            .assets
            .publish(
                AssetKind::Workflow,
                "cid-pub",
                &json!({
                    "asset_id": builtin_id,
                    "draft_version_id": builtin_version,
                    "idempotency_key": publish_key,
                }),
            )
            .expect_err("builtin publish must be rejected");
        assert!(err.message.contains("built-in workflows are read-only"));
        assert_eq!(idempotency_rows(&fx, "workflow.publish", &publish_key), 0);

        // updateDraft rejected before begin_persistent; the same key still
        // works for a legitimate updateDraft on a user workflow.
        let shared_key = key("shared");
        let err = fx
            .assets
            .update_workflow_draft(
                "cid-upd-builtin",
                &json!({
                    "workflow_id": builtin_id,
                    "expected_version": 1,
                    "draft": {"name": "hacked"},
                    "idempotency_key": shared_key,
                }),
            )
            .expect_err("builtin updateDraft must be rejected");
        assert!(err.message.contains("built-in workflows are read-only"));
        assert_eq!(
            idempotency_rows(&fx, "workflow.updateDraft", &shared_key),
            0
        );

        let created = fx
            .assets
            .create(
                AssetKind::Workflow,
                "cid-user-create",
                &json!({
                    "name": "User Flow",
                    "nodes": [{"node_key": "plan", "title": "Plan", "node_type": "agent_task"}],
                    "edges": [],
                    "idempotency_key": key("user-create"),
                }),
            )
            .expect("create user workflow");
        let user_id = created["asset_id"].as_str().unwrap().to_string();
        let updated = fx
            .assets
            .update_workflow_draft(
                "cid-user-upd",
                &json!({
                    "workflow_id": user_id,
                    "expected_version": 1,
                    "draft": {"name": "User Flow v2"},
                    "idempotency_key": shared_key,
                }),
            )
            .expect("same key is free after rejected built-in updateDraft");
        assert_eq!(updated["version"], 2);
        assert_eq!(updated["status"], "draft");

        // deprecate rejected and key not occupied.
        let deprecate_key = key("builtin-deprecate");
        let err = fx
            .assets
            .deprecate_workflow(
                "cid-dep-builtin",
                &json!({
                    "asset_id": builtin_id,
                    "version_id": builtin_version,
                    "reason": "test",
                    "expected_version": 1,
                    "superseded_by_version_id": null,
                    "idempotency_key": deprecate_key,
                }),
            )
            .expect_err("builtin deprecate must be rejected");
        assert!(err.message.contains("built-in workflows are read-only"));
        assert_eq!(
            idempotency_rows(&fx, "workflow.deprecate", &deprecate_key),
            0
        );

        // Built-in definitions, versions, nodes and edges are unchanged.
        let after: Vec<i64> = connection(&fx)
            .prepare(
                "SELECT (SELECT COUNT(*) FROM workflow_versions WHERE builtin_key IS NOT NULL), \
                 (SELECT COUNT(*) FROM workflow_nodes n JOIN workflow_versions v \
                    ON v.workflow_version_id = n.workflow_version_id WHERE v.builtin_key IS NOT NULL), \
                 (SELECT COUNT(*) FROM workflow_edges e JOIN workflow_versions v \
                    ON v.workflow_version_id = e.workflow_version_id WHERE v.builtin_key IS NOT NULL)",
            )
            .unwrap()
            .query_row([], |row| Ok(vec![row.get(0)?, row.get(1)?, row.get(2)?]))
            .unwrap();
        assert_eq!(snapshot, after);
        let name: String = connection(&fx)
            .query_row(
                "SELECT name FROM workflow_definitions WHERE workflow_id = ?1",
                [builtin_id],
                |row| row.get(0),
            )
            .unwrap();
        assert_ne!(name, "hacked");
    }

    #[test]
    fn s2_i_deleted_builtin_recovers_without_touching_user_draft() {
        let fx = migrated("recover");
        let adopt_key = key("adopt");
        let adopted = fx
            .builtin
            .adopt(
                "cid-adopt",
                &json!({
                    "builtin_key": "a_requirement_driven",
                    "name": "我的草稿",
                    "idempotency_key": adopt_key,
                }),
            )
            .expect("adopt");
        let user_id = adopted["workflow_id"].as_str().unwrap().to_string();
        let user_version = adopted["workflow_version_id"].as_str().unwrap().to_string();
        let user_definition: String = connection(&fx)
            .query_row(
                "SELECT definition_json FROM workflow_versions WHERE workflow_version_id = ?1",
                [&user_version],
                |row| row.get(0),
            )
            .unwrap();
        let user_nodes = count(
            &fx,
            &format!(
                "SELECT COUNT(*) FROM workflow_nodes WHERE workflow_version_id = '{user_version}'"
            ),
        );

        // Simulate deletion of the built-in definition row only (history kept).
        connection(&fx)
            .execute_batch(
                "PRAGMA foreign_keys = OFF; \
                 DELETE FROM workflow_definitions WHERE workflow_id = 'builtin:a_requirement_driven'; \
                 PRAGMA foreign_keys = ON;",
            )
            .expect("delete builtin definition");
        assert_eq!(
            count(
                &fx,
                "SELECT COUNT(*) FROM workflow_definitions WHERE workflow_id = 'builtin:a_requirement_driven'"
            ),
            0
        );

        // Re-running db.migrate (new key) restores it as a new version.
        let recovered = fx
            .db_runtime
            .migrate("cid-recover", &key("recover-migrate"), "none")
            .expect("recovery migrate");
        assert_eq!(recovered.state, "NOOP");
        assert_eq!(
            count(
                &fx,
                "SELECT COUNT(*) FROM workflow_definitions WHERE workflow_id = 'builtin:a_requirement_driven'"
            ),
            1
        );
        assert_eq!(
            count(
                &fx,
                "SELECT COUNT(*) FROM workflow_versions WHERE builtin_key = 'a_requirement_driven'"
            ),
            2
        );
        let restored_version: i64 = connection(&fx)
            .query_row(
                "SELECT version_no FROM workflow_versions WHERE workflow_id = 'builtin:a_requirement_driven' \
                 ORDER BY version_no DESC LIMIT 1",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(restored_version, 2);
        // User draft untouched.
        let user_after: String = connection(&fx)
            .query_row(
                "SELECT definition_json FROM workflow_versions WHERE workflow_version_id = ?1",
                [&user_version],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(user_definition, user_after);
        assert_eq!(
            count(
                &fx,
                &format!("SELECT COUNT(*) FROM workflow_nodes WHERE workflow_version_id = '{user_version}'")
            ),
            user_nodes
        );
        assert_eq!(
            count(
                &fx,
                &format!(
                    "SELECT COUNT(*) FROM workflow_definitions WHERE workflow_id = '{user_id}' AND status = 'draft'"
                )
            ),
            1
        );
        // Third migrate is a no-op seed: no duplicate built-in versions.
        fx.db_runtime
            .migrate("cid-recover-2", &key("recover-migrate-2"), "none")
            .expect("idempotent migrate");
        assert_eq!(
            count(
                &fx,
                "SELECT COUNT(*) FROM workflow_versions WHERE builtin_key = 'a_requirement_driven'"
            ),
            2
        );
    }

    #[test]
    fn s2_i_user_workflow_update_publish_deprecate_lifecycle() {
        let fx = migrated("lifecycle");
        let created = fx
            .assets
            .create(
                AssetKind::Workflow,
                "cid-create",
                &json!({
                    "name": "Lifecycle Flow",
                    "nodes": [
                        {"node_key": "plan", "title": "Plan", "node_type": "agent_task"},
                        {"node_key": "build", "title": "Build", "node_type": "agent_task"}
                    ],
                    "edges": [{"from_node_key": "plan", "to_node_key": "build"}],
                    "idempotency_key": key("life-create"),
                }),
            )
            .expect("create");
        let workflow_id = created["asset_id"].as_str().unwrap().to_string();

        let updated = fx
            .assets
            .update_workflow_draft(
                "cid-upd",
                &json!({
                    "workflow_id": workflow_id,
                    "expected_version": 1,
                    "draft": {
                        "name": "Lifecycle Flow v2",
                        "nodes": [
                            {"node_key": "plan", "title": "Plan v2", "node_type": "agent_task",
                             "required_role_version_id": "builtin:product_manager:v1"},
                            {"node_key": "build", "title": "Build", "node_type": "agent_task",
                             "required_role_version_id": "builtin:frontend_engineer:v1"}
                        ],
                        "edges": [{"from_node_key": "plan", "to_node_key": "build"}]
                    },
                    "idempotency_key": key("life-upd"),
                }),
            )
            .expect("updateDraft");
        assert_eq!(updated["version"], 2);
        let v2 = updated["version_id"].as_str().unwrap().to_string();
        // Stale expected_version is rejected with VERSION_CONFLICT.
        let stale = fx
            .assets
            .update_workflow_draft(
                "cid-stale",
                &json!({
                    "workflow_id": workflow_id,
                    "expected_version": 1,
                    "draft": {"name": "should not apply"},
                    "idempotency_key": key("life-stale"),
                }),
            )
            .expect_err("stale expected_version");
        assert_eq!(stale.code, "VERSION_CONFLICT");

        let published = fx
            .assets
            .publish(
                AssetKind::Workflow,
                "cid-pub",
                &json!({
                    "asset_id": workflow_id,
                    "draft_version_id": v2,
                    "idempotency_key": key("life-pub"),
                }),
            )
            .expect("publish v2");
        assert_eq!(published["status"], "published");

        let dep_key = key("life-dep");
        let params = json!({
            "asset_id": workflow_id,
            "version_id": v2,
            "reason": "replaced by a new flow",
            "expected_version": 2,
            "superseded_by_version_id": null,
            "idempotency_key": dep_key,
        });
        let deprecated = fx
            .assets
            .deprecate_workflow("cid-dep", &params)
            .expect("deprecate");
        assert_eq!(deprecated["status"], "deprecated");
        assert_eq!(deprecated["deprecated_by"], "local-user");
        assert!(deprecated["deprecated_at"].as_str().is_some());
        let replay = fx
            .assets
            .deprecate_workflow("cid-dep-replay", &params)
            .expect("deprecate replay");
        assert_eq!(replay, deprecated);
        let status: String = connection(&fx)
            .query_row(
                "SELECT status FROM workflow_versions WHERE workflow_version_id = ?1",
                [&v2],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(status, "retired");
        let event_count = count(
            &fx,
            "SELECT COUNT(*) FROM events WHERE event_type = 'asset.version.deprecated'",
        );
        assert_eq!(event_count, 1);
    }

    #[test]
    fn s2_a_duplicate_workflow_names_are_rejected_before_occupying_the_key() {
        let fx = migrated("dup-name");
        let k1 = key("dup-first");
        let first = fx
            .builtin
            .adopt(
                "cid-dup-1",
                &json!({
                    "builtin_key": "a_requirement_driven",
                    "name": "唯一名称",
                    "idempotency_key": k1,
                }),
            )
            .expect("first adopt");
        let k2 = key("dup-second");
        let dup = fx
            .builtin
            .adopt(
                "cid-dup-2",
                &json!({
                    "builtin_key": "b_case_driven",
                    "name": "唯一名称",
                    "idempotency_key": k2,
                }),
            )
            .expect_err("duplicate name must be refused");
        assert_eq!(dup.code, "IPC_INVALID_ARGUMENT");
        assert!(dup.message.contains("already exists"), "{}", dup.message);
        // The refusal happened before begin_persistent: the caller's key is
        // still free, and only one definition carries the name.
        assert_eq!(idempotency_rows(&fx, ADOPT_METHOD, &k2), 0);
        assert_eq!(
            count(
                &fx,
                "SELECT COUNT(*) FROM workflow_definitions WHERE name = '唯一名称'"
            ),
            1
        );
        // Replaying the original adopt still returns its stored result even
        // though the name now exists.
        let replay = fx
            .builtin
            .adopt(
                "cid-dup-1-replay",
                &json!({
                    "builtin_key": "a_requirement_driven",
                    "name": "唯一名称",
                    "idempotency_key": k1,
                }),
            )
            .expect("replay must not be blocked by its own name");
        assert_eq!(replay, first);
        // A rename onto an existing name is rejected too, without a new version.
        let created = fx
            .assets
            .create(
                AssetKind::Workflow,
                "cid-rename-create",
                &json!({
                    "name": "待改名流程",
                    "description": "",
                    "nodes": [{"node_key": "n1", "title": "N1", "node_type": "agent_task"}],
                    "edges": [],
                    "idempotency_key": key("rename-create"),
                }),
            )
            .expect("create rename source");
        let rename_key = key("rename-source");
        let rename = fx
            .assets
            .update_workflow_draft(
                "cid-rename",
                &json!({
                    "workflow_id": created["asset_id"],
                    "expected_version": 1,
                    "draft": {"name": "唯一名称"},
                    "idempotency_key": rename_key,
                }),
            )
            .expect_err("rename collision must be refused");
        assert_eq!(rename.code, "IPC_INVALID_ARGUMENT");
        assert_eq!(
            count(
                &fx,
                &format!(
                    "SELECT COUNT(*) FROM workflow_versions WHERE workflow_id = '{}'",
                    created["asset_id"].as_str().unwrap()
                )
            ),
            1
        );
    }

    #[test]
    fn s2_a_concurrent_same_name_adoptions_let_exactly_one_win() {
        use std::sync::{Arc, Barrier};
        let fx = migrated("conc-name");
        let barrier = Arc::new(Barrier::new(2));
        let mut handles = Vec::new();
        for index in 0..2 {
            let barrier = Arc::clone(&barrier);
            let db_path = fx.db_path.clone();
            let accept_key = key(&format!("conc-name-{index}"));
            handles.push(std::thread::spawn(move || {
                let runtime = BuiltinWorkflowsRuntime::new(db_path, "inst-conc".to_string());
                barrier.wait();
                let result = runtime.adopt(
                    "cid-conc-name",
                    &json!({
                        "builtin_key": "d_compliance_debt_driven",
                        "name": "并发同名流程",
                        "idempotency_key": accept_key,
                    }),
                );
                (result, accept_key)
            }));
        }
        let mut wins = Vec::new();
        let mut losses = Vec::new();
        for handle in handles {
            let (result, accept_key) = handle.join().expect("thread");
            match result {
                Ok(value) => wins.push((value, accept_key)),
                Err(error) => losses.push((error, accept_key)),
            }
        }
        assert_eq!(wins.len(), 1, "exactly one adoption must win");
        assert_eq!(losses.len(), 1, "exactly one adoption must lose");
        assert_eq!(losses[0].0.code, "IPC_INVALID_ARGUMENT");
        assert!(losses[0].0.message.contains("already exists"));
        // The loser wrote no idempotency row; the winner wrote one completed row.
        assert_eq!(idempotency_rows(&fx, ADOPT_METHOD, &losses[0].1), 0);
        assert_eq!(idempotency_rows(&fx, ADOPT_METHOD, &wins[0].1), 1);
        assert_eq!(
            count(
                &fx,
                "SELECT COUNT(*) FROM workflow_definitions WHERE name = '并发同名流程'"
            ),
            1
        );
        let winner_version = wins[0].0["workflow_version_id"]
            .as_str()
            .unwrap()
            .to_string();
        assert_eq!(
            count(
                &fx,
                &format!(
                    "SELECT COUNT(*) FROM workflow_nodes WHERE workflow_version_id = '{winner_version}'"
                )
            ),
            5
        );
        assert_eq!(
            count(
                &fx,
                &format!(
                    "SELECT COUNT(*) FROM workflow_edges WHERE workflow_version_id = '{winner_version}'"
                )
            ),
            4
        );
    }

    #[test]
    fn s2_a_concurrent_same_key_different_body_conflicts_without_duplicate() {
        use std::sync::{Arc, Barrier};
        let fx = migrated("conc-key");
        let shared_key = key("conc-shared");
        let barrier = Arc::new(Barrier::new(2));
        let bodies = [
            ("b_case_driven", "并发同键甲"),
            ("c_incident_driven", "并发同键乙"),
        ];
        let mut handles = Vec::new();
        for (builtin_key, name) in bodies {
            let barrier = Arc::clone(&barrier);
            let db_path = fx.db_path.clone();
            let shared_key = shared_key.clone();
            handles.push(std::thread::spawn(move || {
                let runtime = BuiltinWorkflowsRuntime::new(db_path, "inst-conc".to_string());
                barrier.wait();
                runtime.adopt(
                    "cid-conc-key",
                    &json!({
                        "builtin_key": builtin_key,
                        "name": name,
                        "idempotency_key": shared_key,
                    }),
                )
            }));
        }
        let results: Vec<_> = handles
            .into_iter()
            .map(|h| h.join().expect("thread"))
            .collect();
        let wins: Vec<_> = results.iter().filter(|r| r.is_ok()).collect();
        let losses: Vec<_> = results.iter().filter(|r| r.is_err()).collect();
        assert_eq!(wins.len(), 1, "exactly one request owns the key");
        assert_eq!(losses.len(), 1);
        assert_eq!(losses[0].as_ref().unwrap_err().code, "IDEMPOTENCY_CONFLICT");
        assert_eq!(
            count(
                &fx,
                "SELECT COUNT(*) FROM workflow_definitions WHERE name IN ('并发同键甲','并发同键乙')"
            ),
            1
        );
        assert_eq!(idempotency_rows(&fx, ADOPT_METHOD, &shared_key), 1);
        let state: String = connection(&fx)
            .query_row(
                "SELECT state FROM command_idempotency WHERE idempotency_key LIKE ?1",
                [format!("%{shared_key}%")],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(state, "completed");
    }

    #[test]
    fn s2_a_concurrent_update_draft_with_same_expected_version_conflicts() {
        use std::sync::{Arc, Barrier};
        let fx = migrated("conc-version");
        let created = fx
            .assets
            .create(
                AssetKind::Workflow,
                "cid-conc-create",
                &json!({
                    "name": "并发版本流程",
                    "description": "",
                    "nodes": [
                        {"node_key": "a", "title": "A", "node_type": "agent_task"},
                        {"node_key": "b", "title": "B", "node_type": "human_task"}
                    ],
                    "edges": [{"from_node_key": "a", "to_node_key": "b"}],
                    "idempotency_key": key("conc-version-create"),
                }),
            )
            .expect("create");
        let workflow_id = created["asset_id"].as_str().unwrap().to_string();
        let barrier = Arc::new(Barrier::new(2));
        let mut handles = Vec::new();
        for index in 0..2 {
            let barrier = Arc::clone(&barrier);
            let db_path = fx.db_path.clone();
            let workflow_id = workflow_id.clone();
            let request_key = key(&format!("conc-version-{index}"));
            handles.push(std::thread::spawn(move || {
                let runtime = AssetRuntime::new(db_path, "inst-conc".to_string());
                barrier.wait();
                let result = runtime.update_workflow_draft(
                    "cid-conc-version",
                    &json!({
                        "workflow_id": workflow_id,
                        "expected_version": 1,
                        "draft": {"description": format!("竞争者 {index}")},
                        "idempotency_key": request_key,
                    }),
                );
                (result, request_key)
            }));
        }
        let mut wins = Vec::new();
        let mut losses = Vec::new();
        for handle in handles {
            let (result, request_key) = handle.join().expect("thread");
            match result {
                Ok(value) => wins.push((value, request_key)),
                Err(error) => losses.push((error, request_key)),
            }
        }
        assert_eq!(wins.len(), 1);
        assert_eq!(losses.len(), 1);
        assert_eq!(losses[0].0.code, "VERSION_CONFLICT");
        assert_eq!(
            idempotency_rows(&fx, "workflow.updateDraft", &losses[0].1),
            0
        );
        let versions: Vec<i64> = connection(&fx)
            .prepare("SELECT version_no FROM workflow_versions WHERE workflow_id = ?1 ORDER BY version_no")
            .unwrap()
            .query_map([workflow_id.as_str()], |row| row.get(0))
            .unwrap()
            .map(|row| row.unwrap())
            .collect();
        assert_eq!(versions, vec![1, 2]);
        let v2 = wins[0].0["version_id"].as_str().unwrap().to_string();
        assert_eq!(
            count(
                &fx,
                &format!("SELECT COUNT(*) FROM workflow_nodes WHERE workflow_version_id = '{v2}'")
            ),
            2
        );
    }

    #[test]
    fn s2_a_concurrent_publish_of_one_draft_emits_a_single_event() {
        use std::sync::{Arc, Barrier};
        let fx = migrated("conc-publish");
        let created = fx
            .assets
            .create(
                AssetKind::Workflow,
                "cid-conc-pub-create",
                &json!({
                    "name": "并发发布草稿",
                    "description": "",
                    "nodes": [{"node_key": "n1", "title": "N1", "node_type": "agent_task"}],
                    "edges": [],
                    "idempotency_key": key("conc-pub-create"),
                }),
            )
            .expect("create");
        let workflow_id = created["asset_id"].as_str().unwrap().to_string();
        let version_id = created["version_id"].as_str().unwrap().to_string();
        let barrier = Arc::new(Barrier::new(2));
        let mut handles = Vec::new();
        for index in 0..2 {
            let barrier = Arc::clone(&barrier);
            let db_path = fx.db_path.clone();
            let workflow_id = workflow_id.clone();
            let version_id = version_id.clone();
            let publish_key = key(&format!("conc-pub-{index}"));
            handles.push(std::thread::spawn(move || {
                let runtime = AssetRuntime::new(db_path, "inst-conc".to_string());
                barrier.wait();
                runtime.publish(
                    AssetKind::Workflow,
                    "cid-conc-pub",
                    &json!({
                        "asset_id": workflow_id,
                        "draft_version_id": version_id,
                        "idempotency_key": publish_key,
                    }),
                )
            }));
        }
        let results: Vec<_> = handles
            .into_iter()
            .map(|h| h.join().expect("thread"))
            .collect();
        assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
        assert_eq!(
            count(
                &fx,
                &format!(
                    "SELECT COUNT(*) FROM events WHERE event_type = 'asset.version.published'                      AND aggregate_id = '{version_id}'"
                )
            ),
            1
        );
        assert_eq!(
            count(
                &fx,
                &format!(
                    "SELECT COUNT(*) FROM workflow_versions WHERE workflow_version_id = '{version_id}'                      AND status = 'published'"
                )
            ),
            1
        );
    }

    #[test]
    fn s4_i_workflow_get_projects_nodes_edges_gates_and_blocks_unavailable_role_version() {
        use crate::f3_capabilities::F3Runtime;

        let fx = migrated("s4i-nodes");
        // builtin A: workflow.get carries nodes/edges/gates and every node is ready
        let a = fx
            .assets
            .get(
                AssetKind::Workflow,
                "cid-s4i-get-a",
                &json!({"id": "builtin:a_requirement_driven"}),
            )
            .expect("workflow.get builtin A");
        assert_eq!(a["builtin_key"], "a_requirement_driven");
        let gates = a["gates"].as_array().expect("gates");
        assert_eq!(gates.len(), 8);
        assert_eq!(gates[0], "G1");
        let nodes = a["nodes"].as_array().expect("nodes");
        assert!(!nodes.is_empty());
        for node in nodes {
            let required = node["required_role_version_id"]
                .as_str()
                .expect("builtin node has a required role version");
            assert!(required.starts_with("builtin:"), "{required}");
            assert_eq!(node["role_state"], "ready", "node {}", node["node_key"]);
            assert!(node["role_block_reason"].is_null());
        }
        let edges = a["edges"].as_array().expect("edges");
        assert!(!edges.is_empty());
        assert!(edges[0]["from_node_key"].is_string());
        assert!(edges[0]["to_node_key"].is_string());

        // Archive the role definition used by the first node: only those nodes
        // become blocked and the reason names the exact role version id.
        let first_node = &nodes[0];
        let blocked_version = first_node["required_role_version_id"]
            .as_str()
            .unwrap()
            .to_string();
        let first_key = first_node["node_key"].as_str().unwrap().to_string();
        connection(&fx)
            .execute(
                "UPDATE role_definitions SET status = 'archived' \
                 WHERE role_id = (SELECT role_id FROM role_versions WHERE role_version_id = ?1)",
                rusqlite::params![blocked_version],
            )
            .expect("archive role definition");
        let archived = fx
            .assets
            .get(
                AssetKind::Workflow,
                "cid-s4i-get-a2",
                &json!({"id": "builtin:a_requirement_driven"}),
            )
            .expect("workflow.get after archive");
        let archived_nodes = archived["nodes"].as_array().expect("nodes");
        let blocked_node = archived_nodes
            .iter()
            .find(|node| node["node_key"] == first_key)
            .expect("first node present");
        assert_eq!(blocked_node["role_state"], "blocked");
        let reason = blocked_node["role_block_reason"]
            .as_str()
            .expect("blocked reason");
        assert!(reason.contains(&blocked_version), "reason {reason}");
        assert!(
            archived_nodes
                .iter()
                .filter(|node| node["required_role_version_id"] != blocked_version)
                .all(|node| node["role_state"] == "ready"),
            "unrelated nodes stay ready"
        );

        // Adopt A, rebind the node to an available builtin role version through
        // the real workflow.setNodeRole command: the node recovers to ready.
        let adopted = fx
            .builtin
            .adopt(
                "cid-s4i-adopt",
                &json!({
                    "builtin_key": "a_requirement_driven",
                    "name": format!("S4-I 节点绑定-{}", key("wf")),
                    "idempotency_key": key("s4i-adopt"),
                }),
            )
            .expect("adopt builtin A");
        let workflow_id = adopted["workflow_id"].as_str().unwrap().to_string();
        let version_id = adopted["workflow_version_id"].as_str().unwrap().to_string();
        assert_eq!(adopted["status"], "draft");
        let f3 = F3Runtime::new(fx.db_path.clone());
        let rebound = f3
            .set_node_role(
                "cid-s4i-set-node-role",
                &json!({
                    "workflow_version_id": version_id,
                    "node_key": first_key,
                    "required_role_version_id": "builtin:backend_engineer:v1",
                    "idempotency_key": key("s4i-role"),
                }),
            )
            .expect("workflow.setNodeRole");
        assert_eq!(
            rebound["required_role_version_id"],
            "builtin:backend_engineer:v1"
        );
        let draft = fx
            .assets
            .get(
                AssetKind::Workflow,
                "cid-s4i-get-draft",
                &json!({"id": workflow_id}),
            )
            .expect("workflow.get adopted draft");
        assert!(draft["builtin_key"].is_null());
        let draft_nodes = draft["nodes"].as_array().expect("draft nodes");
        let recovered = draft_nodes
            .iter()
            .find(|node| node["node_key"] == first_key)
            .expect("rebound node present");
        assert_eq!(
            recovered["required_role_version_id"],
            "builtin:backend_engineer:v1"
        );
        assert_eq!(recovered["role_state"], "ready");
        assert!(recovered["role_block_reason"].is_null());
        // nodes that still point at the archived role remain blocked in the draft
        assert!(draft_nodes
            .iter()
            .filter(|node| node["required_role_version_id"] == blocked_version)
            .all(|node| node["role_state"] == "blocked"));
    }
}
