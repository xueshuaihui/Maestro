//! F3 additive capabilities (contract 1.11.0): three commands that close the
//! remaining pure-GUI gaps found during FINAL acceptance.
//!
//! * `workItem.bindRevisions` — bind a work item's current revision to an
//!   already published workflow version and team version, writing their
//!   snapshots (`workflow_snapshot_json`, `team_snapshot_json`). Previously
//!   `workItem.create` pinned both to `*-m0-skeleton` with empty snapshots.
//! * `workflow.setNodeRole` — assign `required_role_version_id` on a draft
//!   workflow node before publishing. Published workflow versions stay
//!   immutable; role requirements are frozen at publish time.
//! * `cli.register` — manually register a local CLI executable for dispatch
//!   (replacing the SQL-only `source='manual'` row used in FINAL acceptance).
//!   Discovery scans never delete `source='manual'` rows.
//!
//! All three commands are additive: no new table, no new event, no change to
//! existing command semantics. Every mutating command uses persistent
//! idempotency and refuses invalid input without squatting the key.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

use maestro_infrastructure::sqlite::{Db, DbConfig, DbError, DbErrorCode};
use rusqlite::{params, OptionalExtension};
use serde_json::{json, Value};

use crate::db::{
    begin_persistent, finish_persistent, read_idempotency_row, request_hash,
    scoped_idempotency_key, target_scope_for_path, DbCommandError, STATE_COMPLETED,
};
use crate::runtime::{now_ms, rfc3339_from_ms};

const BIND_METHOD: &str = "workItem.bindRevisions";
const NODE_ROLE_METHOD: &str = "workflow.setNodeRole";
const CLI_REGISTER_METHOD: &str = "cli.register";

/// Catalog kinds accepted by discovery; manual registration uses the same set.
const CLI_KINDS: [&str; 10] = [
    "codebuddy",
    "claude",
    "codex",
    "gemini",
    "qwen",
    "qwen-code",
    "opencode",
    "doubao",
    "doubao-cli",
    "dsh",
];

pub struct F3Runtime {
    db_path: PathBuf,
}

impl F3Runtime {
    pub fn new(db_path: PathBuf) -> Self {
        Self { db_path }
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
            "IPC_UNAVAILABLE",
            "daemon database is unavailable",
            true,
            correlation_id,
        )
    }

    fn execute_idempotent<F>(
        &self,
        correlation_id: &str,
        method: &str,
        key: &str,
        business: Value,
        apply: F,
    ) -> Result<Value, DbCommandError>
    where
        F: FnOnce(&Db, &str) -> Result<Value, DbError>,
    {
        let Some(db) = self.open() else {
            return Err(self.unavailable(correlation_id));
        };
        let scope = target_scope_for_path(&self.db_path);
        let scoped = scoped_idempotency_key(method, &scope, key);
        let hash = request_hash(business);
        match read_idempotency_row(&db, &scoped) {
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
                    return serde_json::from_str(response.as_str()).map_err(|error| {
                        DbCommandError::new(
                            "IPC_ERROR",
                            format!("stored {method} result is unreadable: {error}"),
                            true,
                            correlation_id,
                        )
                    });
                }
            }
            Ok(None) => {}
            Err(error) => return Err(DbCommandError::from_db(error, correlation_id)),
        }
        if let Err(error) = begin_persistent(&db, &scoped, method, &hash) {
            return Err(DbCommandError::from_db(error, correlation_id));
        }
        let now = rfc3339_from_ms(now_ms());
        let result = match apply(&db, &now) {
            Ok(result) => result,
            Err(error) => {
                let failure = json!({
                    "code": error.code().as_str(),
                    "message": error.to_string(),
                    "retryable": true,
                })
                .to_string();
                let _ = finish_persistent(&db, &scoped, method, &hash, &failure, "failed");
                return Err(DbCommandError::from_db(error, correlation_id));
            }
        };
        let response_text = result.to_string();
        if let Err(error) =
            finish_persistent(&db, &scoped, method, &hash, &response_text, STATE_COMPLETED)
        {
            return Err(DbCommandError::from_db(error, correlation_id));
        }
        Ok(result)
    }

    /// `workItem.bindRevisions`: bind the current work item revision to a
    /// published workflow version and team version, refreshing both snapshots.
    pub fn bind_revisions(
        &self,
        correlation_id: &str,
        params: &Value,
    ) -> Result<Value, DbCommandError> {
        const ALLOWED: [&str; 4] = [
            "work_item_id",
            "workflow_version_id",
            "team_version_id",
            "idempotency_key",
        ];
        let object = params
            .as_object()
            .ok_or_else(|| invalid(correlation_id, "workItem.bindRevisions requires an object"))?;
        if let Some(extra) = object.keys().find(|key| !ALLOWED.contains(&key.as_str())) {
            return Err(invalid(
                correlation_id,
                &format!("WorkItemBindRevisionsRequest has an undeclared field: {extra}"),
            ));
        }
        let work_item_id = required_str(object, "work_item_id", correlation_id)?;
        let workflow_version_id = required_str(object, "workflow_version_id", correlation_id)?;
        let team_version_id = required_str(object, "team_version_id", correlation_id)?;
        let key = required_str(object, "idempotency_key", correlation_id)?;

        let Some(db) = self.open() else {
            return Err(self.unavailable(correlation_id));
        };
        // Preconditions before idempotency: a refused call never squats the key.
        let revision_id: Option<String> = db
            .with(|connection| {
                connection
                    .query_row(
                        "SELECT r.work_item_revision_id \
                         FROM work_items w \
                         JOIN work_item_revisions r \
                           ON r.work_item_id = w.work_item_id \
                          AND r.revision_no = w.current_revision_no \
                         WHERE w.work_item_id = ?1",
                        params![work_item_id],
                        |row| row.get(0),
                    )
                    .optional()
                    .map_err(|error| {
                        db_error(DbErrorCode::EventReadFailed, "read work item", error)
                    })
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?
            .ok_or_else(|| invalid(correlation_id, "work item does not exist"))?;
        let wf_status = read_status(
            &db,
            "workflow_versions",
            "workflow_version_id",
            workflow_version_id,
            correlation_id,
        )?;
        if wf_status != "published" {
            return Err(invalid(
                correlation_id,
                &format!("workflow version is not published (status={wf_status})"),
            ));
        }
        let team_status = read_status(
            &db,
            "team_versions",
            "team_version_id",
            team_version_id,
            correlation_id,
        )?;
        if team_status != "published" {
            return Err(invalid(
                correlation_id,
                &format!("team version is not published (status={team_status})"),
            ));
        }

        let business = json!({
            "work_item_id": work_item_id,
            "workflow_version_id": workflow_version_id,
            "team_version_id": team_version_id,
        });
        let ids = (
            work_item_id.to_string(),
            revision_id.clone(),
            workflow_version_id.to_string(),
            team_version_id.to_string(),
        );
        self.execute_idempotent(
            correlation_id,
            BIND_METHOD,
            key,
            business,
            move |db, _now| {
                db.with_mut(|connection| {
                    let tx = connection.transaction().map_err(|error| {
                        db_error(DbErrorCode::MigrationFailed, "begin transaction", error)
                    })?;
                    let workflow_snapshot_json = workflow_snapshot(&tx, workflow_version_id)?;
                    let team_snapshot_json = team_snapshot(&tx, team_version_id)?;
                    let changed = tx
                        .execute(
                            "UPDATE work_item_revisions \
                         SET workflow_version_id = ?1, team_version_id = ?2, \
                             workflow_snapshot_json = ?3, team_snapshot_json = ?4 \
                         WHERE work_item_revision_id = ?5",
                            params![
                                workflow_version_id,
                                team_version_id,
                                workflow_snapshot_json,
                                team_snapshot_json,
                                revision_id,
                            ],
                        )
                        .map_err(|error| {
                            db_error(DbErrorCode::MigrationFailed, "bind revision", error)
                        })?;
                    if changed != 1 {
                        return Err(db_error(
                            DbErrorCode::MigrationFailed,
                            "bind revision",
                            rusqlite::Error::QueryReturnedNoRows,
                        ));
                    }
                    tx.commit().map_err(|error| {
                        db_error(DbErrorCode::MigrationFailed, "commit transaction", error)
                    })?;
                    Ok(json!({
                        "work_item_id": ids.0,
                        "work_item_revision_id": ids.1,
                        "workflow_version_id": ids.2,
                        "team_version_id": ids.3,
                    }))
                })
            },
        )
    }

    /// `workflow.setNodeRole`: assign or clear `required_role_version_id` on a
    /// draft workflow node. Published workflow versions remain immutable.
    pub fn set_node_role(
        &self,
        correlation_id: &str,
        params: &Value,
    ) -> Result<Value, DbCommandError> {
        const ALLOWED: [&str; 4] = [
            "workflow_version_id",
            "node_key",
            "required_role_version_id",
            "idempotency_key",
        ];
        let object = params
            .as_object()
            .ok_or_else(|| invalid(correlation_id, "workflow.setNodeRole requires an object"))?;
        if let Some(extra) = object.keys().find(|key| !ALLOWED.contains(&key.as_str())) {
            return Err(invalid(
                correlation_id,
                &format!("WorkflowSetNodeRoleRequest has an undeclared field: {extra}"),
            ));
        }
        let workflow_version_id = required_str(object, "workflow_version_id", correlation_id)?;
        let node_key = required_str(object, "node_key", correlation_id)?;
        let role_version_id = optional_str(object, "required_role_version_id", correlation_id)?
            .unwrap_or("")
            .trim()
            .to_string();
        let key = required_str(object, "idempotency_key", correlation_id)?;

        let Some(db) = self.open() else {
            return Err(self.unavailable(correlation_id));
        };
        let status = read_status(
            &db,
            "workflow_versions",
            "workflow_version_id",
            workflow_version_id,
            correlation_id,
        )?;
        if status != "draft" {
            return Err(invalid(
                correlation_id,
                &format!("workflow version is not in draft state (status={status})"),
            ));
        }
        let node_exists: bool = db
            .with(|connection| {
                connection
                    .query_row(
                        "SELECT 1 FROM workflow_nodes WHERE workflow_version_id = ?1 AND node_key = ?2",
                        params![workflow_version_id, node_key],
                        |_row| Ok(true),
                    )
                    .optional()
                    .map_err(|error| db_error(DbErrorCode::EventReadFailed, "read workflow node", error))
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?
            .unwrap_or(false);
        if !node_exists {
            return Err(invalid(
                correlation_id,
                "workflow node does not exist in this version",
            ));
        }
        if !role_version_id.is_empty() {
            let role_status = read_status(
                &db,
                "role_versions",
                "role_version_id",
                &role_version_id,
                correlation_id,
            )?;
            if role_status != "published" {
                return Err(invalid(
                    correlation_id,
                    &format!("role version is not published (status={role_status})"),
                ));
            }
        }

        let business = json!({
            "workflow_version_id": workflow_version_id,
            "node_key": node_key,
            "required_role_version_id": role_version_id,
        });
        let ids = (
            workflow_version_id.to_string(),
            node_key.to_string(),
            role_version_id.clone(),
        );
        self.execute_idempotent(
            correlation_id,
            NODE_ROLE_METHOD,
            key,
            business,
            move |db, _now| {
                db.with_mut(|connection| {
                    let tx = connection.transaction().map_err(|error| {
                        db_error(DbErrorCode::MigrationFailed, "begin transaction", error)
                    })?;
                    tx.execute(
                        "UPDATE workflow_nodes SET required_role_version_id = ?1 \
                     WHERE workflow_version_id = ?2 AND node_key = ?3",
                        params![role_version_id, workflow_version_id, node_key],
                    )
                    .map_err(|error| {
                        db_error(
                            DbErrorCode::MigrationFailed,
                            "set workflow node role",
                            error,
                        )
                    })?;
                    tx.commit().map_err(|error| {
                        db_error(DbErrorCode::MigrationFailed, "commit transaction", error)
                    })?;
                    Ok(json!({
                        "workflow_version_id": ids.0,
                        "node_key": ids.1,
                        "required_role_version_id": ids.2,
                    }))
                })
            },
        )
    }

    /// `cli.register`: add or refresh a manual local CLI installation.
    pub fn register_cli(
        &self,
        correlation_id: &str,
        params: &Value,
    ) -> Result<Value, DbCommandError> {
        const ALLOWED: [&str; 4] = [
            "cli_kind",
            "display_name",
            "executable_path",
            "idempotency_key",
        ];
        let object = params
            .as_object()
            .ok_or_else(|| invalid(correlation_id, "cli.register requires an object"))?;
        if let Some(extra) = object.keys().find(|key| !ALLOWED.contains(&key.as_str())) {
            return Err(invalid(
                correlation_id,
                &format!("CliRegisterRequest has an undeclared field: {extra}"),
            ));
        }
        let cli_kind = required_str(object, "cli_kind", correlation_id)?;
        if !CLI_KINDS.contains(&cli_kind) {
            return Err(invalid(
                correlation_id,
                &format!("unsupported cli_kind: {cli_kind}"),
            ));
        }
        let display_name = required_str(object, "display_name", correlation_id)?;
        if display_name.trim().is_empty() {
            return Err(invalid(correlation_id, "display_name must not be empty"));
        }
        let executable_path = required_str(object, "executable_path", correlation_id)?;
        if executable_path.trim().is_empty() {
            return Err(invalid(correlation_id, "executable_path must not be empty"));
        }
        if !Path::new(executable_path).exists() {
            return Err(invalid(
                correlation_id,
                "executable_path does not exist on this host",
            ));
        }
        let key = required_str(object, "idempotency_key", correlation_id)?;

        let mut hasher = DefaultHasher::new();
        cli_kind.hash(&mut hasher);
        executable_path.to_lowercase().hash(&mut hasher);
        let digest = format!("{:016x}", hasher.finish());
        let installation_id = format!("cli-manual-{digest}");
        let fingerprint = format!("fp-manual-{digest}");

        let business = json!({
            "cli_kind": cli_kind,
            "display_name": display_name,
            "executable_path": executable_path,
        });
        let row = (
            installation_id.clone(),
            cli_kind.to_string(),
            display_name.to_string(),
            executable_path.to_string(),
            fingerprint.clone(),
        );
        self.execute_idempotent(
            correlation_id,
            CLI_REGISTER_METHOD,
            key,
            business,
            move |db, now| {
                db.with_mut(|connection| {
                    let tx = connection.transaction().map_err(|error| {
                        db_error(DbErrorCode::MigrationFailed, "begin transaction", error)
                    })?;
                    tx.execute(
                        "INSERT INTO cli_installations \
                     (installation_id, cli_kind, display_name, executable_path, \
                      fingerprint, adapter_id, adapter_version, transport, \
                      protocol_versions_json, capability_snapshot_json, \
                      discovery_state, health_state, auth_state, adapter_state, \
                      source, last_scan_id, last_checked_at, last_error, \
                      enabled, created_at, updated_at) \
                     VALUES (?1, ?2, ?3, ?4, ?5, 'acp-stdio', '1', 'stdio', \
                             '[\"1\"]', '{\"acp\": true}', 'discovered', \
                             'healthy', 'valid', 'available', 'manual', NULL, \
                             ?6, NULL, 1, ?6, ?6) \
                     ON CONFLICT(installation_id) DO UPDATE SET \
                       display_name = excluded.display_name, \
                       executable_path = excluded.executable_path, \
                       health_state = 'healthy', auth_state = 'valid', \
                       adapter_state = 'available', last_checked_at = excluded.last_checked_at, \
                       last_error = NULL, enabled = 1, updated_at = excluded.updated_at",
                        params![row.0, row.1, row.2, row.3, row.4, now],
                    )
                    .map_err(|error| {
                        db_error(DbErrorCode::MigrationFailed, "register manual cli", error)
                    })?;
                    tx.commit().map_err(|error| {
                        db_error(DbErrorCode::MigrationFailed, "commit transaction", error)
                    })?;
                    Ok(json!({
                        "installation_id": row.0,
                        "cli_kind": row.1,
                        "display_name": row.2,
                        "executable_path": row.3,
                        "source": "manual",
                        "enabled": true,
                    }))
                })
            },
        )
    }
}

fn invalid(correlation_id: &str, message: &str) -> DbCommandError {
    DbCommandError::new("IPC_INVALID_ARGUMENT", message, false, correlation_id)
}

fn db_error(code: DbErrorCode, context: &str, source: rusqlite::Error) -> DbError {
    DbError::sqlite(code, context, source)
}

fn required_str<'a>(
    object: &'a serde_json::Map<String, Value>,
    key: &str,
    correlation_id: &str,
) -> Result<&'a str, DbCommandError> {
    let value = object
        .get(key)
        .ok_or_else(|| invalid(correlation_id, &format!("missing required field: {key}")))?;
    let text = value
        .as_str()
        .ok_or_else(|| invalid(correlation_id, &format!("{key} must be a string")))?;
    if text.trim().is_empty() {
        return Err(invalid(correlation_id, &format!("{key} must not be empty")));
    }
    Ok(text)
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

fn read_status(
    db: &Db,
    table: &str,
    id_col: &str,
    id: &str,
    correlation_id: &str,
) -> Result<String, DbCommandError> {
    let sql = format!("SELECT status FROM {table} WHERE {id_col} = ?1");
    db.with(|connection| {
        connection
            .query_row(&sql, params![id], |row| row.get::<_, String>(0))
            .optional()
            .map_err(|error| db_error(DbErrorCode::EventReadFailed, "read asset status", error))
    })
    .map_err(|error| DbCommandError::from_db(error, correlation_id))?
    .ok_or_else(|| invalid(correlation_id, &format!("{table} row does not exist: {id}")))
}

fn workflow_snapshot(
    tx: &rusqlite::Transaction<'_>,
    workflow_version_id: &str,
) -> Result<String, DbError> {
    let workflow_id: String = tx
        .query_row(
            "SELECT workflow_id FROM workflow_versions WHERE workflow_version_id = ?1",
            params![workflow_version_id],
            |row| row.get(0),
        )
        .map_err(|error| {
            db_error(
                DbErrorCode::MigrationFailed,
                "workflow version lookup",
                error,
            )
        })?;
    let mut stmt = tx
        .prepare(
            "SELECT node_key, title, node_type, required_role_version_id \
             FROM workflow_nodes WHERE workflow_version_id = ?1 ORDER BY node_key",
        )
        .map_err(|error| {
            db_error(
                DbErrorCode::MigrationFailed,
                "workflow nodes prepare",
                error,
            )
        })?;
    let nodes: Vec<Value> = stmt
        .query_map(params![workflow_version_id], |row| {
            Ok(json!({
                "node_key": row.get::<_, String>(0)?,
                "title": row.get::<_, String>(1)?,
                "node_type": row.get::<_, String>(2)?,
                "required_role_version_id": row.get::<_, Option<String>>(3)?,
            }))
        })
        .map_err(|error| db_error(DbErrorCode::MigrationFailed, "workflow nodes query", error))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| db_error(DbErrorCode::MigrationFailed, "workflow nodes read", error))?;
    drop(stmt);
    let mut stmt = tx
        .prepare(
            "SELECT from_node_key, to_node_key FROM workflow_edges \
             WHERE workflow_version_id = ?1 ORDER BY from_node_key, to_node_key",
        )
        .map_err(|error| {
            db_error(
                DbErrorCode::MigrationFailed,
                "workflow edges prepare",
                error,
            )
        })?;
    let edges: Vec<Value> = stmt
        .query_map(params![workflow_version_id], |row| {
            Ok(json!({
                "from_node_key": row.get::<_, String>(0)?,
                "to_node_key": row.get::<_, String>(1)?,
            }))
        })
        .map_err(|error| db_error(DbErrorCode::MigrationFailed, "workflow edges query", error))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| db_error(DbErrorCode::MigrationFailed, "workflow edges read", error))?;
    Ok(json!({
        "workflow_id": workflow_id,
        "workflow_version_id": workflow_version_id,
        "nodes": nodes,
        "edges": edges,
    })
    .to_string())
}

fn team_snapshot(tx: &rusqlite::Transaction<'_>, team_version_id: &str) -> Result<String, DbError> {
    let team_id: String = tx
        .query_row(
            "SELECT team_id FROM team_versions WHERE team_version_id = ?1",
            params![team_version_id],
            |row| row.get(0),
        )
        .map_err(|error| db_error(DbErrorCode::MigrationFailed, "team version lookup", error))?;
    let mut stmt = tx
        .prepare(
            "SELECT tm.team_member_id, tm.employee_id, tm.enabled, \
                    (SELECT group_concat(q.role_version_id) \
                     FROM team_member_role_qualifications q \
                     WHERE q.team_member_id = tm.team_member_id) \
             FROM team_version_members tm \
             WHERE tm.team_version_id = ?1 ORDER BY tm.team_member_id",
        )
        .map_err(|error| db_error(DbErrorCode::MigrationFailed, "team members prepare", error))?;
    let members: Vec<Value> = stmt
        .query_map(params![team_version_id], |row| {
            let roles: Option<String> = row.get(3)?;
            let role_versions: Vec<String> = roles
                .unwrap_or_default()
                .split(',')
                .filter(|s| !s.is_empty())
                .map(ToString::to_string)
                .collect();
            Ok(json!({
                "team_member_id": row.get::<_, String>(0)?,
                "employee_id": row.get::<_, String>(1)?,
                "enabled": row.get::<_, i64>(2)? == 1,
                "role_version_id": role_versions.first().cloned(),
                "role_versions": role_versions,
            }))
        })
        .map_err(|error| db_error(DbErrorCode::MigrationFailed, "team members query", error))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| db_error(DbErrorCode::MigrationFailed, "team members read", error))?;
    Ok(json!({
        "team_id": team_id,
        "team_version_id": team_version_id,
        "members": members,
    })
    .to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::{AssetKind, AssetRuntime};
    use crate::db::DbRuntime;
    use crate::work_items::WorkItemRuntime;
    use std::sync::atomic::{AtomicU64, Ordering};

    static SEQ: AtomicU64 = AtomicU64::new(1);

    struct TestRoot(PathBuf);
    impl Drop for TestRoot {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    struct Fixture {
        _root: TestRoot,
        f3: F3Runtime,
        assets: AssetRuntime,
        work_items: WorkItemRuntime,
        db_path: PathBuf,
    }

    fn fixture(tag: &str) -> Fixture {
        let seq = SEQ.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("maestro-f3-{tag}-{}-{seq}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("create temp dir");
        let db_path = path.join("maestro.db");
        DbRuntime::new(path.clone())
            .migrate("cid-migrate-f3", &format!("migrate-f3-{tag}-{seq}"), "none")
            .expect("migrate");
        Fixture {
            _root: TestRoot(path),
            f3: F3Runtime::new(db_path.clone()),
            assets: AssetRuntime::new(db_path.clone(), format!("inst-f3-{tag}")),
            work_items: WorkItemRuntime::new(db_path.clone(), format!("inst-f3-{tag}")),
            db_path,
        }
    }

    fn key(prefix: &str) -> String {
        format!("{prefix}-{}", SEQ.fetch_add(1, Ordering::Relaxed))
    }

    fn create_asset(fx: &Fixture, kind: AssetKind, params: Value) -> Value {
        fx.assets
            .create(kind, "cid-f3-create", &params)
            .expect("asset create")
    }

    fn publish_asset(fx: &Fixture, asset: &Value) -> Value {
        fx.assets
            .publish(
                AssetKind::Workflow,
                "cid-f3-publish",
                &json!({
                    "asset_id": asset["asset_id"],
                    "draft_version_id": asset["version_id"],
                    "idempotency_key": key("f3-pub"),
                }),
            )
            .expect("asset publish")
    }

    #[test]
    fn f3_set_node_role_only_on_draft_and_idempotent() {
        let fx = fixture("node-role");
        let wf = create_asset(
            &fx,
            AssetKind::Workflow,
            json!({
                "name": "role-bound workflow",
                "description": "f3 test",
                "nodes": [
                    {"node_key": "plan", "title": "Plan", "node_type": "agent_task"},
                    {"node_key": "build", "title": "Build", "node_type": "agent_task"}
                ],
                "edges": [{"from_node_key": "plan", "to_node_key": "build"}],
                "idempotency_key": key("f3-wf"),
            }),
        );
        let wf_version = wf["version_id"].as_str().unwrap();
        let idem = key("f3-node-idem");
        let params = json!({
            "workflow_version_id": wf_version,
            "node_key": "plan",
            "required_role_version_id": "builtin:product_manager:v1",
            "idempotency_key": idem,
        });
        let first = fx
            .f3
            .set_node_role("cid-f3-node", &params)
            .expect("set node role");
        assert_eq!(
            first["required_role_version_id"],
            "builtin:product_manager:v1"
        );
        assert_eq!(
            fx.f3
                .set_node_role("cid-f3-node-replay", &params)
                .expect("replay"),
            first
        );

        // Same key with a different body is a conflict.
        assert!(fx
            .f3
            .set_node_role(
                "cid-f3-node-conflict",
                &json!({
                    "workflow_version_id": wf_version,
                    "node_key": "build",
                    "required_role_version_id": "builtin:frontend_engineer:v1",
                    "idempotency_key": idem,
                }),
            )
            .is_err());

        // Published versions stay immutable.
        publish_asset(&fx, &wf);
        assert!(fx
            .f3
            .set_node_role(
                "cid-f3-node-published",
                &json!({
                    "workflow_version_id": wf_version,
                    "node_key": "build",
                    "required_role_version_id": "builtin:frontend_engineer:v1",
                    "idempotency_key": key("f3-node-late"),
                }),
            )
            .is_err());

        let db = Db::open(&DbConfig::new(fx.db_path.clone())).expect("open db");
        let stored: String = db
            .with(|connection| {
                connection
                    .query_row(
                        "SELECT required_role_version_id FROM workflow_nodes \
                     WHERE workflow_version_id = ?1 AND node_key = 'plan'",
                        params![wf_version],
                        |row| row.get(0),
                    )
                    .map_err(|error| {
                        db_error(DbErrorCode::EventReadFailed, "read node role", error)
                    })
            })
            .expect("read node role");
        assert_eq!(stored, "builtin:product_manager:v1");
    }

    #[test]
    fn f3_bind_revisions_requires_published_assets_and_writes_snapshots() {
        let fx = fixture("bind");
        let wf = create_asset(
            &fx,
            AssetKind::Workflow,
            json!({
                "name": "bind workflow",
                "description": "f3 test",
                "nodes": [
                    {"node_key": "plan", "title": "Plan", "node_type": "agent_task"},
                    {"node_key": "build", "title": "Build", "node_type": "agent_task"}
                ],
                "edges": [{"from_node_key": "plan", "to_node_key": "build"}],
                "idempotency_key": key("f3-wf"),
            }),
        );
        let _wf = publish_asset(&fx, &wf);
        // Node roles are frozen at publish time; create+publish a fresh workflow
        // with its role set before publishing.
        let wf2 = create_asset(
            &fx,
            AssetKind::Workflow,
            json!({
                "name": "bind workflow 2",
                "description": "f3 test",
                "nodes": [{"node_key": "plan", "title": "Plan", "node_type": "agent_task"}],
                "edges": [],
                "idempotency_key": key("f3-wf2"),
            }),
        );
        fx.f3
            .set_node_role(
                "cid-f3-bind-role2",
                &json!({
                    "workflow_version_id": wf2["version_id"],
                    "node_key": "plan",
                    "required_role_version_id": "builtin:product_manager:v1",
                    "idempotency_key": key("f3-role2"),
                }),
            )
            .expect("node role on draft");
        let wf2 = publish_asset(&fx, &wf2);
        let wf2_version = wf2["version_id"].as_str().unwrap();

        let team = create_asset(
            &fx,
            AssetKind::Team,
            json!({"name": "bind team", "members": [], "idempotency_key": key("f3-team")}),
        );
        let team = fx
            .assets
            .publish(
                AssetKind::Team,
                "cid-f3-pub-team",
                &json!({
                    "asset_id": team["asset_id"],
                    "draft_version_id": team["version_id"],
                    "idempotency_key": key("f3-pub-team"),
                }),
            )
            .expect("publish team");
        let team_version = team["version_id"].as_str().unwrap();

        let wi = fx
            .work_items
            .create(
                "cid-f3-wi",
                &json!({
                    "project_id": "project-m0",
                    "title": "f3 binding work item",
                    "description": "f3 test",
                    "priority": "normal",
                    "idempotency_key": key("f3-wi"),
                }),
            )
            .expect("create work item");

        let params = json!({
            "work_item_id": wi["work_item_id"],
            "workflow_version_id": wf2_version,
            "team_version_id": team_version,
            "idempotency_key": key("f3-bind"),
        });
        let bound = fx.f3.bind_revisions("cid-f3-bind", &params).expect("bind");
        assert_eq!(bound["workflow_version_id"], wf2_version);
        assert_eq!(bound["team_version_id"], team_version);
        assert_eq!(
            fx.f3
                .bind_revisions("cid-f3-bind-replay", &params)
                .expect("replay"),
            bound
        );

        let db = Db::open(&DbConfig::new(fx.db_path.clone())).expect("open db");
        let (stored_wf, stored_team, wf_json, team_json): (String, String, String, String) = db
            .with(|connection| {
                connection
                    .query_row(
                        "SELECT workflow_version_id, team_version_id, workflow_snapshot_json, \
                            team_snapshot_json FROM work_item_revisions \
                     WHERE work_item_revision_id = ?1",
                        params![wi["current_revision_id"].as_str().unwrap()],
                        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
                    )
                    .map_err(|error| db_error(DbErrorCode::EventReadFailed, "read revision", error))
            })
            .expect("read revision");
        assert_eq!(stored_wf, wf2_version);
        assert_eq!(stored_team, team_version);
        let wf_snapshot: Value = serde_json::from_str(&wf_json).expect("wf snapshot json");
        assert_eq!(wf_snapshot["workflow_version_id"], wf2_version);
        assert_eq!(
            wf_snapshot["nodes"][0]["required_role_version_id"],
            "builtin:product_manager:v1"
        );
        let team_snapshot: Value = serde_json::from_str(&team_json).expect("team snapshot json");
        assert_eq!(team_snapshot["team_version_id"], team_version);
    }

    #[test]
    fn f3_register_cli_is_manual_idempotent_and_validates() {
        let fx = fixture("cli");
        let exe = fx._root.0.join("codebuddy-acp.cmd");
        std::fs::write(&exe, "@echo off\r\n").expect("write fake exe");
        let params = json!({
            "cli_kind": "codebuddy",
            "display_name": "Local CodeBuddy",
            "executable_path": exe.to_string_lossy().to_string(),
            "idempotency_key": key("f3-cli"),
        });
        let first = fx.f3.register_cli("cid-f3-cli", &params).expect("register");
        assert_eq!(first["source"], "manual");
        assert_eq!(first["enabled"], true);
        assert_eq!(
            fx.f3
                .register_cli("cid-f3-cli-replay", &params)
                .expect("replay"),
            first
        );

        assert!(fx
            .f3
            .register_cli(
                "cid-f3-cli-bad-kind",
                &json!({
                    "cli_kind": "unknown",
                    "display_name": "Bad",
                    "executable_path": exe.to_string_lossy().to_string(),
                    "idempotency_key": key("f3-cli-bad"),
                }),
            )
            .is_err());
        assert!(fx
            .f3
            .register_cli(
                "cid-f3-cli-missing",
                &json!({
                    "cli_kind": "codebuddy",
                    "display_name": "Missing",
                    "executable_path": fx._root.0.join("missing.cmd").to_string_lossy().to_string(),
                    "idempotency_key": key("f3-cli-missing"),
                }),
            )
            .is_err());

        let db = Db::open(&DbConfig::new(fx.db_path.clone())).expect("open db");
        let source: String = db
            .with(|connection| {
                connection
                    .query_row(
                        "SELECT source FROM cli_installations WHERE installation_id = ?1",
                        params![first["installation_id"].as_str().unwrap()],
                        |row| row.get(0),
                    )
                    .map_err(|error| db_error(DbErrorCode::EventReadFailed, "read cli row", error))
            })
            .expect("read cli row");
        assert_eq!(source, "manual");
    }
}
