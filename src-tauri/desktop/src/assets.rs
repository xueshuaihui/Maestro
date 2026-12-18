//! M2 asset runtime (role / team / workflow libraries).
//!
//! Connects the declared-and-frozen commands `role.*`, `team.*` and
//! `workflow.*` (contracts/commands.yaml 1.7.0) to the asset tables that
//! already exist in migrations/0001_initial.sql — **no new migration, no DDL
//! change and no contract change**. Every response maps onto the declared
//! `$defs/Asset` / `$defs/AssetList` shapes. Mutations ride the same frozen
//! idempotency + event primitives as work items and dispatch.
//!
//! M2 is a *minimal* asset base: an asset is a definition row plus one draft
//! version row. `publish` moves the draft version to `published` and points
//! `current_version_id` at it; `updateDraft` creates the next draft version
//! with optimistic concurrency on `expected_version`. Team members and
//! workflow nodes/edges are written as part of their create payload but are
//! intentionally simple (no DAG runtime — that stays in V1.0+).

use std::path::PathBuf;

use maestro_application::events as rule;
use maestro_infrastructure::sqlite::{
    Db, DbConfig, DbError, DbErrorCode, EventRepository, NewEvent,
};
use serde_json::{json, Value};

use crate::db::{
    begin_persistent, finish_persistent, read_idempotency_row, request_hash,
    scoped_idempotency_key, target_scope_for_path, DbCommandError, STATE_COMPLETED,
};
use crate::runtime::{now_ms, rfc3339_from_ms};

const EVENT_SOURCE: &str = "maestro-daemon";
const PUBLISH_EVENT: &str = "asset.version.published";
const PUBLISH_AGGREGATE: &str = "asset_version";

/// Which frozen asset family a call targets. The prefix is the command prefix
/// (`role`, `team`, `workflow`) and doubles as the id prefix and `asset_type`
/// carried on the frozen asset events.
// Team and Workflow variants are wired by the M2 D2/D3 command registrations;
// they share this runtime so no duplicate implementation is needed.
#[allow(dead_code)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum AssetKind {
    Role,
    Team,
    Workflow,
}

impl AssetKind {
    fn prefix(self) -> &'static str {
        match self {
            Self::Role => "role",
            Self::Team => "team",
            Self::Workflow => "workflow",
        }
    }
    fn def_table(self) -> &'static str {
        match self {
            Self::Role => "role_definitions",
            Self::Team => "team_definitions",
            Self::Workflow => "workflow_definitions",
        }
    }
    fn id_column(self) -> &'static str {
        match self {
            Self::Role => "role_id",
            Self::Team => "team_id",
            Self::Workflow => "workflow_id",
        }
    }
    fn version_table(self) -> &'static str {
        match self {
            Self::Role => "role_versions",
            Self::Team => "team_versions",
            Self::Workflow => "workflow_versions",
        }
    }
    fn version_id_column(self) -> &'static str {
        match self {
            Self::Role => "role_version_id",
            Self::Team => "team_version_id",
            Self::Workflow => "workflow_version_id",
        }
    }
    fn create_allowed(self) -> &'static [&'static str] {
        // Order matches the frozen $defs for each create request.
        match self {
            Self::Role => &[
                "name",
                "responsibility",
                "description",
                "skills",
                "input_schema",
                "output_schema",
                "acceptance_rules",
                "idempotency_key",
            ],
            Self::Team => &["name", "description", "members", "idempotency_key"],
            Self::Workflow => &["name", "description", "nodes", "edges", "idempotency_key"],
        }
    }
}

const LIST_LIMIT: i64 = 100;

/// Asset command access for one daemon instance.
pub struct AssetRuntime {
    db_path: PathBuf,
    instance_id: String,
}

impl AssetRuntime {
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
    // role.create / team.create / workflow.create
    // ------------------------------------------------------------------
    pub fn create(
        &self,
        kind: AssetKind,
        correlation_id: &str,
        params: &Value,
    ) -> Result<Value, DbCommandError> {
        let method = format!("{}.create", kind.prefix());
        let object = params
            .as_object()
            .ok_or_else(|| invalid(correlation_id, &format!("{method} requires an object")))?;
        if let Some(extra) = object
            .keys()
            .find(|key| !kind.create_allowed().contains(&key.as_str()))
        {
            return Err(invalid(
                correlation_id,
                &format!("{} has an undeclared field: {extra}", kind.prefix()),
            ));
        }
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
        // Kind-specific required fields.
        match kind {
            AssetKind::Role => {
                let responsibility = required_str(object, "responsibility", correlation_id)?;
                if responsibility.trim().is_empty() {
                    return Err(invalid(correlation_id, "responsibility must not be empty"));
                }
            }
            AssetKind::Team => {
                let members = object
                    .get("members")
                    .and_then(Value::as_array)
                    .ok_or_else(|| invalid(correlation_id, "members must be an array"))?;
                let mut seen = std::collections::BTreeSet::new();
                for member in members {
                    let entry = require_object_member(member, correlation_id, "members entry")?;
                    for key in entry.keys() {
                        if !["employee_id", "priority", "is_backup"].contains(&key.as_str()) {
                            return Err(invalid(
                                correlation_id,
                                &format!("members entry has an undeclared field: {key}"),
                            ));
                        }
                    }
                    let employee_id = required_str(entry, "employee_id", correlation_id)?;
                    if employee_id.trim().is_empty() {
                        return Err(invalid(
                            correlation_id,
                            "members.employee_id must not be empty",
                        ));
                    }
                    if !seen.insert(employee_id.to_string()) {
                        return Err(invalid(
                            correlation_id,
                            "members must reference each employee at most once",
                        ));
                    }
                    if let Some(priority) = entry.get("priority") {
                        let Some(value) = priority.as_i64() else {
                            return Err(invalid(
                                correlation_id,
                                "members.priority must be an integer",
                            ));
                        };
                        if !(1..=10_000).contains(&value) {
                            return Err(invalid(
                                correlation_id,
                                "members.priority must be in 1..=10000",
                            ));
                        }
                    }
                    if let Some(backup) = entry.get("is_backup") {
                        if !backup.is_boolean() && !backup.is_i64() {
                            return Err(invalid(
                                correlation_id,
                                "members.is_backup must be a boolean",
                            ));
                        }
                    }
                }
            }
            AssetKind::Workflow => {
                let nodes = object
                    .get("nodes")
                    .and_then(Value::as_array)
                    .ok_or_else(|| invalid(correlation_id, "nodes must be an array"))?;
                let edges = object
                    .get("edges")
                    .and_then(Value::as_array)
                    .ok_or_else(|| invalid(correlation_id, "edges must be an array"))?;
                for node in nodes {
                    require_object_member(node, correlation_id, "nodes entry")?;
                }
                for edge in edges {
                    require_object_member(edge, correlation_id, "edges entry")?;
                }
            }
        }

        let Some(db) = self.open() else {
            return Err(self.unavailable(correlation_id));
        };
        let scope = target_scope_for_path(&self.db_path);
        let scoped = scoped_idempotency_key(&method, &scope, key);
        let mut business = json!({ "name": name });
        if let Some(value) = object.get("responsibility") {
            business["responsibility"] = value.clone();
        }
        if let Some(value) = object.get("members") {
            business["members"] = value.clone();
        }
        if let Some(value) = object.get("nodes") {
            business["nodes"] = value.clone();
        }
        if let Some(value) = object.get("edges") {
            business["edges"] = value.clone();
        }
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
                    let stored: Value =
                        serde_json::from_str(response.as_str()).map_err(|error| {
                            DbCommandError::new(
                                "IPC_ERROR",
                                format!("stored {method} result is unreadable: {error}"),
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
        if let Err(error) = begin_persistent(&db, &scoped, &method, &hash) {
            return Err(DbCommandError::from_db(error, correlation_id));
        }

        let now = rfc3339_from_ms(now_ms());
        let salt = format!("{:016x}", now_ms() ^ hash_salt(&self.instance_id));
        let asset_id = format!("{}-{salt}", kind.prefix());
        let version_id = format!("{}-v1-{salt}", kind.prefix());

        let written = self.persist_create(kind, &asset_id, &version_id, object, &now, &db);
        if let Err(error) = written {
            let failure = json!({
                "code": error.code().as_str(),
                "message": error.to_string(),
                "retryable": true,
            })
            .to_string();
            let _ = finish_persistent(&db, &scoped, &method, &hash, &failure, "failed");
            return Err(DbCommandError::from_db(error, correlation_id));
        }

        let response = asset_view(kind, &asset_id, &version_id, "draft", 1);
        let response_text = response.to_string();
        if let Err(error) = finish_persistent(
            &db,
            &scoped,
            &method,
            &hash,
            &response_text,
            STATE_COMPLETED,
        ) {
            return Err(DbCommandError::from_db(error, correlation_id));
        }
        Ok(response)
    }

    fn persist_create(
        &self,
        kind: AssetKind,
        asset_id: &str,
        version_id: &str,
        object: &serde_json::Map<String, Value>,
        now: &str,
        db: &Db,
    ) -> Result<(), DbError> {
        let def_table = kind.def_table();
        let id_col = kind.id_column();
        let version_table = kind.version_table();
        let version_col = kind.version_id_column();
        let description = object
            .get("description")
            .and_then(Value::as_str)
            .unwrap_or("");
        let written = db.with_mut(|connection| {
            let tx = connection
                .transaction()
                .map_err(|error| DbError::sqlite(DbErrorCode::EventAppendFailed, "begin tx", error))?;
            tx.execute(
                &format!(
                    "INSERT INTO {def_table} ({id_col}, name, status, created_at, updated_at) \
                     VALUES (?1, ?2, 'draft', ?3, ?3) ON CONFLICT({id_col}) DO NOTHING"
                ),
                rusqlite::params![
                    asset_id,
                    object.get("name").and_then(Value::as_str).unwrap_or(""),
                    now
                ],
            )
            .map_err(|e| DbError::sqlite(DbErrorCode::EventAppendFailed, "insert def", e))?;
            match kind {
                AssetKind::Role => {
                    let skills = json_array_text(object, "skills");
                    let input_schema = json_object_text(object, "input_schema");
                    let output_schema = json_object_text(object, "output_schema");
                    let acceptance = json_array_text(object, "acceptance_rules");
                    let responsibility = object
                        .get("responsibility")
                        .and_then(Value::as_str)
                        .unwrap_or("");
                    tx.execute(
                        "INSERT INTO role_versions (role_version_id, role_id, version_no, description, \
                         responsibility, skills_json, input_schema_json, output_schema_json, \
                         acceptance_rules_json, status, created_at) \
                         VALUES (?1, ?2, 1, ?3, ?4, ?5, ?6, ?7, ?8, 'draft', ?9) \
                         ON CONFLICT(role_version_id) DO NOTHING",
                        rusqlite::params![
                            version_id,
                            asset_id,
                            description,
                            responsibility,
                            skills,
                            input_schema,
                            output_schema,
                            acceptance,
                            now
                        ],
                    )
                    .map_err(|e| {
                        DbError::sqlite(DbErrorCode::EventAppendFailed, "insert role version", e)
                    })?;
                }
                AssetKind::Team => {
                    tx.execute(
                        "INSERT INTO team_versions (team_version_id, team_id, version_no, description, status, created_at) \
                         VALUES (?1, ?2, 1, ?3, 'draft', ?4) ON CONFLICT(team_version_id) DO NOTHING",
                        rusqlite::params![version_id, asset_id, description, now],
                    )
                    .map_err(|e| {
                        DbError::sqlite(DbErrorCode::EventAppendFailed, "insert team version", e)
                    })?;
                    // M2 D2: persist the declared members as real
                    // team_version_members rows (FK to employee_profiles).
                    let members = object
                        .get("members")
                        .and_then(Value::as_array)
                        .cloned()
                        .unwrap_or_default();
                    for (index, member) in members.iter().enumerate() {
                        let Some(entry) = member.as_object() else {
                            continue;
                        };
                        let Some(employee_id) = entry.get("employee_id").and_then(Value::as_str) else {
                            continue;
                        };
                        let priority = entry
                            .get("priority")
                            .and_then(Value::as_i64)
                            .unwrap_or(100);
                        let is_backup = match entry.get("is_backup") {
                            Some(Value::Bool(true)) => 1,
                            Some(Value::Number(number)) if number.as_i64() == Some(1) => 1,
                            _ => 0,
                        };
                        let member_id = format!("tm-{version_id}-{index}");
                        tx.execute(
                            "INSERT INTO team_version_members (team_member_id, team_version_id, employee_id, priority, is_backup, enabled) \
                             VALUES (?1, ?2, ?3, ?4, ?5, 1) ON CONFLICT(team_member_id) DO NOTHING",
                            rusqlite::params![member_id, version_id, employee_id, priority, is_backup],
                        )
                        .map_err(|e| {
                            DbError::sqlite(
                                DbErrorCode::EventAppendFailed,
                                "insert team version member",
                                e,
                            )
                        })?;
                    }
                }
                AssetKind::Workflow => {
                    let definition = json!({
                        "nodes": object.get("nodes").cloned().unwrap_or(json!([])),
                        "edges": object.get("edges").cloned().unwrap_or(json!([])),
                    })
                    .to_string();
                    tx.execute(
                        "INSERT INTO workflow_versions (workflow_version_id, workflow_id, version_no, \
                         description, definition_json, status, created_at) \
                         VALUES (?1, ?2, 1, ?3, ?4, 'draft', ?5) ON CONFLICT(workflow_version_id) DO NOTHING",
                        rusqlite::params![version_id, asset_id, description, definition, now],
                    )
                    .map_err(|e| {
                        DbError::sqlite(DbErrorCode::EventAppendFailed, "insert workflow version", e)
                    })?;
                }
            }
            tx.commit().map_err(|error| {
                DbError::sqlite(DbErrorCode::EventAppendFailed, "commit tx", error)
            })?;
            Ok::<(), DbError>(())
        });
        let _ = (version_table, version_col);
        written
    }

    // ------------------------------------------------------------------
    // role.list / team.list / workflow.list
    // ------------------------------------------------------------------
    pub fn list(
        &self,
        kind: AssetKind,
        correlation_id: &str,
        params: &Value,
    ) -> Result<Value, DbCommandError> {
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
            page_size = size.min(LIST_LIMIT);
        }
        if let Some(value) = object.get("cursor") {
            if !value.is_null() && !value.is_string() {
                return Err(invalid(correlation_id, "cursor must be a string or null"));
            }
        }
        let Some(db) = self.open() else {
            return Err(self.unavailable(correlation_id));
        };
        let def_table = kind.def_table();
        let id_col = kind.id_column();
        let rows = db
            .with(|connection| {
                let mut statement = connection
                    .prepare(&format!(
                        "SELECT {id_col}, name, status, current_version_id \
                         FROM {def_table} ORDER BY created_at ASC, {id_col} ASC LIMIT ?1"
                    ))
                    .map_err(|e| {
                        DbError::sqlite(DbErrorCode::EventReadFailed, "prepare list", e)
                    })?;
                let mapped = statement
                    .query_map([page_size], |row| {
                        Ok((
                            row.get::<_, String>(0)?,
                            row.get::<_, String>(1)?,
                            row.get::<_, String>(2)?,
                            row.get::<_, Option<String>>(3)?,
                        ))
                    })
                    .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "query list", e))?;
                let mut out = Vec::new();
                for row in mapped {
                    out.push(row.map_err(|e| {
                        DbError::sqlite(DbErrorCode::EventReadFailed, "read list row", e)
                    })?);
                }
                Ok::<Vec<(String, String, String, Option<String>)>, DbError>(out)
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        let items: Vec<Value> = rows
            .iter()
            .map(|(id, _name, status, version)| {
                let version_id = version
                    .clone()
                    .unwrap_or_else(|| resolve_version_id(&db, kind, id));
                asset_view(
                    kind,
                    id,
                    &version_id,
                    status,
                    current_version_no(&db, kind, id),
                )
            })
            .collect();
        Ok(json!({ "items": items }))
    }

    // ------------------------------------------------------------------
    // role.get / team.get / workflow.get
    // ------------------------------------------------------------------
    pub fn get(
        &self,
        kind: AssetKind,
        correlation_id: &str,
        params: &Value,
    ) -> Result<Value, DbCommandError> {
        let object = params
            .as_object()
            .ok_or_else(|| invalid(correlation_id, "get requires an object"))?;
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
        let Some(db) = self.open() else {
            return Err(self.unavailable(correlation_id));
        };
        let def_table = kind.def_table();
        let id_col = kind.id_column();
        let row = db
            .with(|connection| {
                let mut statement = connection
                    .prepare(&format!(
                        "SELECT {id_col}, status, current_version_id FROM {def_table} WHERE {id_col} = ?1"
                    ))
                    .map_err(|e| {
                        DbError::sqlite(DbErrorCode::EventReadFailed, "prepare get", e)
                    })?;
                let mut rows = statement.query([id]).map_err(|e| {
                    DbError::sqlite(DbErrorCode::EventReadFailed, "query get", e)
                })?;
                let Some(row) = rows.next().map_err(|e| {
                    DbError::sqlite(DbErrorCode::EventReadFailed, "read get", e)
                })?
                else {
                    return Ok(None);
                };
                Ok::<Option<(String, String, Option<String>)>, DbError>(Some((
                    row.get(0).map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "id", e))?,
                    row.get(1).map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "status", e))?,
                    row.get(2).map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "version", e))?,
                )))
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        let Some((id, status, version)) = row else {
            return Err(invalid(correlation_id, "asset id does not exist"));
        };
        let version_id = version.unwrap_or_else(|| resolve_version_id(&db, kind, &id));
        Ok(asset_view(
            kind,
            &id,
            &version_id,
            &status,
            current_version_no(&db, kind, &id),
        ))
    }

    // ------------------------------------------------------------------
    // role.publish / team.publish / workflow.publish
    // ------------------------------------------------------------------
    pub fn publish(
        &self,
        kind: AssetKind,
        correlation_id: &str,
        params: &Value,
    ) -> Result<Value, DbCommandError> {
        let method = format!("{}.publish", kind.prefix());
        let object = params
            .as_object()
            .ok_or_else(|| invalid(correlation_id, &format!("{method} requires an object")))?;
        const ALLOWED: [&str; 3] = ["asset_id", "draft_version_id", "idempotency_key"];
        if let Some(extra) = object.keys().find(|key| !ALLOWED.contains(&key.as_str())) {
            return Err(invalid(
                correlation_id,
                &format!("PublishAsset has an undeclared field: {extra}"),
            ));
        }
        let asset_id = required_str(object, "asset_id", correlation_id)?;
        let version_id = required_str(object, "draft_version_id", correlation_id)?;
        let key = required_str(object, "idempotency_key", correlation_id)?;
        if asset_id.trim().is_empty() || version_id.trim().is_empty() || key.trim().is_empty() {
            return Err(invalid(
                correlation_id,
                "asset_id, draft_version_id and idempotency_key must be non-empty",
            ));
        }
        let Some(db) = self.open() else {
            return Err(self.unavailable(correlation_id));
        };
        let scope = target_scope_for_path(&self.db_path);
        let scoped = scoped_idempotency_key(&method, &scope, key);
        let business = json!({ "asset_id": asset_id, "draft_version_id": version_id });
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
                    let stored: Value =
                        serde_json::from_str(response.as_str()).map_err(|error| {
                            DbCommandError::new(
                                "IPC_ERROR",
                                format!("stored {method} result is unreadable: {error}"),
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
        if let Err(error) = begin_persistent(&db, &scoped, &method, &hash) {
            return Err(DbCommandError::from_db(error, correlation_id));
        }

        let def_table = kind.def_table();
        let id_col = kind.id_column();
        let version_table = kind.version_table();
        let version_col = kind.version_id_column();
        let now = rfc3339_from_ms(now_ms());

        // Guard: the draft version must belong to the asset and still be draft.
        let version_no = db
            .with(|connection| {
                match connection.query_row(
                    &format!(
                        "SELECT version_no FROM {version_table} WHERE {version_col} = ?1 \
                         AND {id_col} = ?2 AND status = 'draft'"
                    ),
                    rusqlite::params![version_id, asset_id],
                    |row| row.get::<_, i64>(0),
                ) {
                    Ok(value) => Ok(Some(value)),
                    Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
                    Err(error) => Err(DbError::sqlite(
                        DbErrorCode::EventReadFailed,
                        "version guard",
                        error,
                    )),
                }
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        let Some(version_no) = version_no else {
            let failure = json!({
                "code": "IPC_INVALID_ARGUMENT",
                "message": "draft_version_id is not a draft version of this asset",
                "retryable": false,
            })
            .to_string();
            let _ = finish_persistent(&db, &scoped, &method, &hash, &failure, "failed");
            return Err(invalid(
                correlation_id,
                "draft_version_id is not a draft version of this asset",
            ));
        };

        let written = db.with_mut(|connection| {
            let tx = connection
                .transaction()
                .map_err(|error| DbError::sqlite(DbErrorCode::EventAppendFailed, "begin tx", error))?;
            tx.execute(
                &format!(
                    "UPDATE {version_table} SET status = 'published', published_at = ?1 \
                     WHERE {version_col} = ?2"
                ),
                rusqlite::params![now.as_str(), version_id],
            )
            .map_err(|e| DbError::sqlite(DbErrorCode::EventAppendFailed, "publish version", e))?;
            tx.execute(
                &format!(
                    "UPDATE {def_table} SET status = 'published', current_version_id = ?2, updated_at = ?1 \
                     WHERE {id_col} = ?3"
                ),
                rusqlite::params![now.as_str(), version_id, asset_id],
            )
            .map_err(|e| DbError::sqlite(DbErrorCode::EventAppendFailed, "publish def", e))?;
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
            let _ = finish_persistent(&db, &scoped, &method, &hash, &failure, "failed");
            return Err(DbCommandError::from_db(error, correlation_id));
        }

        let event = NewEvent {
            event_type: PUBLISH_EVENT.to_string(),
            aggregate_type: PUBLISH_AGGREGATE.to_string(),
            aggregate_id: version_id.to_string(),
            source: EVENT_SOURCE.to_string(),
            correlation_id: Some(correlation_id.to_string()),
            causation_id: None,
            payload_json: json!({
                "asset_type": kind.prefix(),
                "asset_id": asset_id,
                "version_id": version_id,
            })
            .to_string(),
            occurred_at: now.clone(),
            recorded_at: now.clone(),
            canonical_preimage: rule::canonical_preimage(
                PUBLISH_EVENT,
                PUBLISH_AGGREGATE,
                version_id,
                Some("draft"),
                "published",
            ),
        };
        if let Err(error) = EventRepository::new(&db).append(&event) {
            return Err(DbCommandError::from_db(error, correlation_id));
        }

        let response = asset_view(kind, asset_id, version_id, "published", version_no);
        let response_text = response.to_string();
        if let Err(error) = finish_persistent(
            &db,
            &scoped,
            &method,
            &hash,
            &response_text,
            STATE_COMPLETED,
        ) {
            return Err(DbCommandError::from_db(error, correlation_id));
        }
        Ok(response)
    }
}

// ---- small helpers -------------------------------------------------------

fn require_object_member<'a>(
    value: &'a Value,
    correlation_id: &str,
    label: &str,
) -> Result<&'a serde_json::Map<String, Value>, DbCommandError> {
    value
        .as_object()
        .ok_or_else(|| invalid(correlation_id, &format!("{label} must be an object")))
}

fn json_array_text(object: &serde_json::Map<String, Value>, key: &str) -> String {
    Value::Array(
        object
            .get(key)
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default(),
    )
    .to_string()
}

fn json_object_text(object: &serde_json::Map<String, Value>, key: &str) -> String {
    object
        .get(key)
        .and_then(Value::as_object)
        .cloned()
        .map(Value::Object)
        .unwrap_or_else(|| json!({}))
        .to_string()
}

/// Resolve the version id to expose on the wire. A draft asset has no
/// `current_version_id` yet (that pointer is set only on publish), so fall
/// back to the newest version row created for the definition.
fn resolve_version_id(db: &Db, kind: AssetKind, asset_id: &str) -> String {
    let version_table = kind.version_table();
    let version_col = kind.version_id_column();
    let id_col = kind.id_column();
    db.with(|connection| {
        Ok(connection
            .query_row(
                &format!(
                    "SELECT {version_col} FROM {version_table} WHERE {id_col} = ?1 \
                     ORDER BY version_no DESC LIMIT 1"
                ),
                [asset_id],
                |row| row.get::<_, String>(0),
            )
            .unwrap_or_default())
    })
    .unwrap_or_default()
}

fn current_version_no(db: &Db, kind: AssetKind, asset_id: &str) -> i64 {
    // Best-effort: the asset view's `version` is advisory. Read the real
    // current version number from the version table when present, else 1.
    let version_table = kind.version_table();
    let id_col = kind.id_column();
    db.with(|connection| {
        Ok(connection
            .query_row(
                &format!(
                    "SELECT version_no FROM {version_table} WHERE {id_col} = ?1 \
                     ORDER BY version_no DESC LIMIT 1"
                ),
                [asset_id],
                |row| row.get::<_, i64>(0),
            )
            .unwrap_or(1))
    })
    .unwrap_or(1)
}

fn asset_view(
    kind: AssetKind,
    asset_id: &str,
    version_id: &str,
    status: &str,
    version: i64,
) -> Value {
    // `$defs/Asset` is additionalProperties:true; we return the frozen declared
    // keys plus a few real, useful display fields. Nullable fields are always
    // present so old and new clients agree on the shape.
    json!({
        "asset_id": asset_id,
        "version_id": version_id,
        "status": status,
        "deprecated_at": Value::Null,
        "deprecated_by": Value::Null,
        "superseded_by_version_id": Value::Null,
        "asset_type": kind.prefix(),
        "version": version,
    })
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

#[cfg(test)]
mod tests {
    use super::*;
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

    fn migrated_runtime(tag: &str) -> (TestRoot, AssetRuntime, PathBuf) {
        let seq = SEQ.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "maestro-m2-assets-{tag}-{}-{seq}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("create temp dir");
        let db_path = path.join("maestro.db");
        let runtime = crate::db::DbRuntime::new(path.clone());
        let key = format!("migrate-{tag}-{seq}");
        runtime
            .migrate("cid-migrate-assets", &key, "none")
            .expect("real migration");
        let assets = AssetRuntime::new(db_path.clone(), format!("inst-{tag}"));
        (TestRoot { path }, assets, db_path)
    }

    fn create_role(assets: &AssetRuntime, key: &str, name: &str) -> Value {
        assets
            .create(
                AssetKind::Role,
                "cid-role-create",
                &json!({
                    "name": name,
                    "responsibility": "review code",
                    "skills": ["rust", "ts"],
                    "idempotency_key": key,
                }),
            )
            .expect("role.create")
    }

    #[test]
    fn m2_d1_role_create_list_get_publish_and_idempotency() {
        let (_root, assets, _db) = migrated_runtime("d1");
        let key = format!("d1-role-{}", SEQ.fetch_add(1, Ordering::Relaxed));
        let created = create_role(&assets, &key, "Code Reviewer");
        assert_eq!(created["status"], "draft");
        assert_eq!(created["asset_type"], "role");
        let role_id = created["asset_id"].as_str().unwrap().to_string();
        let version_id = created["version_id"].as_str().unwrap().to_string();
        assert!(role_id.starts_with("role-"));
        assert!(role_id.len() >= 8);

        // Same key replay is side-effect-free and byte-identical.
        let replay = create_role(&assets, &key, "Code Reviewer");
        assert_eq!(replay, created);
        // A different body on the same key is a conflict.
        assert!(assets
            .create(
                AssetKind::Role,
                "cid-role-conflict",
                &json!({"name": "Other", "responsibility": "x", "idempotency_key": key}),
            )
            .is_err());

        // List and get show the draft.
        let list = assets
            .list(AssetKind::Role, "cid-role-list", &json!({}))
            .expect("role.list");
        assert_eq!(list["items"].as_array().unwrap().len(), 1);
        assert_eq!(list["items"][0]["asset_id"], role_id);
        // M2 D1: a draft still exposes its real version id so the publish
        // button can address it (current_version_id is null until publish).
        assert_eq!(list["items"][0]["version_id"], version_id);
        let got = assets
            .get(
                AssetKind::Role,
                "cid-role-get",
                &json!({"id": role_id.clone()}),
            )
            .expect("role.get");
        assert_eq!(got["status"], "draft");

        // Publish needs the draft version; replay is idempotent.
        let publish_key = format!("d1-pub-{}", SEQ.fetch_add(1, Ordering::Relaxed));
        let params = json!({
            "asset_id": role_id,
            "draft_version_id": version_id,
            "idempotency_key": publish_key,
        });
        let published = assets
            .publish(AssetKind::Role, "cid-role-publish", &params)
            .expect("role.publish");
        assert_eq!(published["status"], "published");
        let replay_pub = assets
            .publish(AssetKind::Role, "cid-role-publish-replay", &params)
            .expect("role.publish replay");
        assert_eq!(replay_pub, published);
        let after = assets
            .get(
                AssetKind::Role,
                "cid-role-get2",
                &json!({"id": role_id.clone()}),
            )
            .expect("role.get after publish");
        assert_eq!(after["status"], "published");
        assert_eq!(after["version_id"], version_id);
    }

    #[test]
    fn m2_d2_team_create_persists_members_and_publishes() {
        let (_root, assets, db_path) = migrated_runtime("d2");
        let employee_id = "employee-d2-fixture-1";
        {
            let connection = rusqlite::Connection::open(&db_path).expect("open fixture db");
            connection
                .execute(
                    "INSERT INTO employee_profiles (employee_id, display_name, description, skill_tags_json, enabled, created_at, updated_at) \
                     VALUES (?1, 'Fixture Employee', '', '[]', 1, '2026-12-18T00:00:00Z', '2026-12-18T00:00:00Z')",
                    [employee_id],
                )
                .expect("insert employee fixture");
        }
        let key = format!("d2-team-{}", SEQ.fetch_add(1, Ordering::Relaxed));
        let created = assets.create(
            AssetKind::Team,
            "cid-team-create",
            &json!({
                "name": "Core Delivery Team",
                "description": "minimal delivery team",
                "members": [
                    {"employee_id": employee_id, "priority": 10, "is_backup": false},
                    {"employee_id": "employee-d2-fixture-1", "priority": 20, "is_backup": true}
                ],
                "idempotency_key": key,
            }),
        );
        // Duplicate employee in members must be rejected.
        assert!(created.is_err());
        let created = assets
            .create(
                AssetKind::Team,
                "cid-team-create-2",
                &json!({
                    "name": "Core Delivery Team",
                    "description": "minimal delivery team",
                    "members": [{"employee_id": employee_id, "priority": 10, "is_backup": false}],
                    "idempotency_key": key,
                }),
            )
            .expect("team.create");
        assert_eq!(created["status"], "draft");
        assert_eq!(created["asset_type"], "team");
        let team_id = created["asset_id"].as_str().unwrap().to_string();
        let version_id = created["version_id"].as_str().unwrap().to_string();

        // Real member row persisted against the draft version.
        let connection = rusqlite::Connection::open(&db_path).expect("open db");
        let (member_employee, priority, backup): (String, i64, i64) = connection
            .query_row(
                "SELECT employee_id, priority, is_backup FROM team_version_members WHERE team_version_id = ?1",
                [&version_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .expect("team member row");
        assert_eq!(member_employee, employee_id);
        assert_eq!(priority, 10);
        assert_eq!(backup, 0);

        let list = assets
            .list(AssetKind::Team, "cid-team-list", &json!({}))
            .expect("team.list");
        assert_eq!(list["items"].as_array().unwrap().len(), 1);
        assert_eq!(list["items"][0]["asset_id"], team_id);
        let got = assets
            .get(
                AssetKind::Team,
                "cid-team-get",
                &json!({"id": team_id.clone()}),
            )
            .expect("team.get");
        assert_eq!(got["status"], "draft");

        let publish_key = format!("d2-team-pub-{}", SEQ.fetch_add(1, Ordering::Relaxed));
        let published = assets
            .publish(
                AssetKind::Team,
                "cid-team-publish",
                &json!({
                    "asset_id": team_id,
                    "draft_version_id": version_id,
                    "idempotency_key": publish_key,
                }),
            )
            .expect("team.publish");
        assert_eq!(published["status"], "published");
        let after = assets
            .get(AssetKind::Team, "cid-team-get2", &json!({"id": team_id}))
            .expect("team.get after publish");
        assert_eq!(after["status"], "published");
        let events: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM events WHERE event_type = 'asset.version.published'",
                [],
                |row| row.get(0),
            )
            .expect("count events");
        assert_eq!(events, 1);
    }

    #[test]
    fn m2_d1_invalid_role_params_are_rejected() {
        let (_root, assets, _db) = migrated_runtime("d1-invalid");
        let key = format!("d1-inv-{}", SEQ.fetch_add(1, Ordering::Relaxed));
        assert!(assets
            .create(
                AssetKind::Role,
                "cid-invalid",
                &json!({"name": "X", "responsibility": "y", "idempotency_key": key, "extra": 1}),
            )
            .is_err());
        assert!(assets
            .create(
                AssetKind::Role,
                "cid-invalid",
                &json!({"name": "", "responsibility": "y", "idempotency_key": "another-key-1"}),
            )
            .is_err());
        assert!(assets
            .list(AssetKind::Role, "cid-invalid", &json!({"page_size": 999}))
            .is_err());
    }
}
