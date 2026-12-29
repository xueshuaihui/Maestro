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
use rusqlite::OptionalExtension;
use serde_json::{json, Value};

use crate::db::{
    begin_persistent, finish_persistent, read_idempotency_row, request_hash,
    scoped_idempotency_key, target_scope_for_path, DbCommandError, STATE_COMPLETED,
};
use crate::runtime::{now_ms, rfc3339_from_ms};

const EVENT_SOURCE: &str = "maestro-daemon";
const PUBLISH_EVENT: &str = "asset.version.published";
const PUBLISH_AGGREGATE: &str = "asset_version";

/// Process-wide serialiser for workflow library writes (`builtinWorkflow.adopt`,
/// `workflow.updateDraft`, `workflow.publish`, `workflow.deprecate`).
///
/// The daemon owns the database (cross-process instance lock) and serves every
/// TCP connection on its own thread. Serialising these writes makes each
/// optimistic precondition atomic with the write it guards — name uniqueness,
/// `expected_version`, idempotency hash — so a concurrent caller observes the
/// committed state and receives a stable conflict error instead of a UNIQUE
/// constraint failure, a duplicate draft or a second published event.
static WORKFLOW_WRITE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

pub(crate) fn lock_workflow_writes() -> std::sync::MutexGuard<'static, ()> {
    WORKFLOW_WRITE_LOCK
        .lock()
        .unwrap_or_else(|poison| poison.into_inner())
}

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
                if nodes.is_empty() {
                    return Err(invalid(
                        correlation_id,
                        "workflow.create requires at least one node",
                    ));
                }
                let mut keys = std::collections::BTreeSet::new();
                for node in nodes {
                    let entry = require_object_member(node, correlation_id, "nodes entry")?;
                    for key in entry.keys() {
                        if !["node_key", "title", "node_type", "instruction_template"]
                            .contains(&key.as_str())
                        {
                            return Err(invalid(
                                correlation_id,
                                &format!("nodes entry has an undeclared field: {key}"),
                            ));
                        }
                    }
                    let node_key = required_str(entry, "node_key", correlation_id)?;
                    if node_key.trim().is_empty() {
                        return Err(invalid(correlation_id, "nodes.node_key must not be empty"));
                    }
                    if !keys.insert(node_key.to_string()) {
                        return Err(invalid(correlation_id, "nodes.node_key must be unique"));
                    }
                    let title = required_str(entry, "title", correlation_id)?;
                    if title.trim().is_empty() {
                        return Err(invalid(correlation_id, "nodes.title must not be empty"));
                    }
                    let node_type = required_str(entry, "node_type", correlation_id)?;
                    if ![
                        "agent_task",
                        "human_task",
                        "approval",
                        "condition",
                        "integration_task",
                    ]
                    .contains(&node_type)
                    {
                        return Err(invalid(
                            correlation_id,
                            "nodes.node_type is not one of agent_task|human_task|approval|condition|integration_task",
                        ));
                    }
                    if let Some(template) = entry.get("instruction_template") {
                        if !template.is_string() {
                            return Err(invalid(
                                correlation_id,
                                "nodes.instruction_template must be a string",
                            ));
                        }
                    }
                }
                let mut pairs = std::collections::BTreeSet::new();
                for edge in edges {
                    let entry = require_object_member(edge, correlation_id, "edges entry")?;
                    for key in entry.keys() {
                        if !["from_node_key", "to_node_key"].contains(&key.as_str()) {
                            return Err(invalid(
                                correlation_id,
                                &format!("edges entry has an undeclared field: {key}"),
                            ));
                        }
                    }
                    let from = required_str(entry, "from_node_key", correlation_id)?;
                    let to = required_str(entry, "to_node_key", correlation_id)?;
                    if from == to {
                        return Err(invalid(
                            correlation_id,
                            "edges must not connect a node to itself",
                        ));
                    }
                    if !keys.contains(from) || !keys.contains(to) {
                        return Err(invalid(
                            correlation_id,
                            "edges reference an unknown node_key",
                        ));
                    }
                    if !pairs.insert((from.to_string(), to.to_string())) {
                        return Err(invalid(correlation_id, "edges must be unique"));
                    }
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
                    // M2 D3: persist declared nodes/edges as real
                    // workflow_nodes / workflow_edges rows.
                    let nodes = object
                        .get("nodes")
                        .and_then(Value::as_array)
                        .cloned()
                        .unwrap_or_default();
                    for (index, node) in nodes.iter().enumerate() {
                        let Some(entry) = node.as_object() else {
                            continue;
                        };
                        let Some(node_key) = entry.get("node_key").and_then(Value::as_str) else {
                            continue;
                        };
                        let Some(title) = entry.get("title").and_then(Value::as_str) else {
                            continue;
                        };
                        let Some(node_type) = entry.get("node_type").and_then(Value::as_str) else {
                            continue;
                        };
                        let template = entry
                            .get("instruction_template")
                            .and_then(Value::as_str)
                            .unwrap_or("");
                        let node_id = format!("nd-{version_id}-{index}");
                        tx.execute(
                            "INSERT INTO workflow_nodes (node_definition_id, workflow_version_id, node_key, title, node_type, instruction_template) \
                             VALUES (?1, ?2, ?3, ?4, ?5, ?6) ON CONFLICT(node_definition_id) DO NOTHING",
                            rusqlite::params![node_id, version_id, node_key, title, node_type, template],
                        )
                        .map_err(|e| {
                            DbError::sqlite(DbErrorCode::EventAppendFailed, "insert workflow node", e)
                        })?;
                    }
                    let edges = object
                        .get("edges")
                        .and_then(Value::as_array)
                        .cloned()
                        .unwrap_or_default();
                    for (index, edge) in edges.iter().enumerate() {
                        let Some(entry) = edge.as_object() else {
                            continue;
                        };
                        let Some(from) = entry.get("from_node_key").and_then(Value::as_str) else {
                            continue;
                        };
                        let Some(to) = entry.get("to_node_key").and_then(Value::as_str) else {
                            continue;
                        };
                        let edge_id = format!("ed-{version_id}-{index}");
                        tx.execute(
                            "INSERT INTO workflow_edges (edge_id, workflow_version_id, from_node_key, to_node_key) \
                             VALUES (?1, ?2, ?3, ?4) ON CONFLICT(edge_id) DO NOTHING",
                            rusqlite::params![edge_id, version_id, from, to],
                        )
                        .map_err(|e| {
                            DbError::sqlite(DbErrorCode::EventAppendFailed, "insert workflow edge", e)
                        })?;
                    }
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
            .map(|(id, name, status, version)| {
                let version_id = version
                    .clone()
                    .unwrap_or_else(|| resolve_version_id(&db, kind, id));
                let mut view = asset_view(
                    kind,
                    id,
                    &version_id,
                    status,
                    current_version_no(&db, kind, id),
                );
                // `$defs/Asset` is additionalProperties:true: a display name is
                // additive and keeps existing clients and frozen responses valid.
                view["name"] = json!(name);
                if kind == AssetKind::Role {
                    if let Some(draft_version_id) = pending_draft_version_id(&db, kind, id) {
                        view["draft_version_id"] = json!(draft_version_id);
                    }
                }
                view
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
                        "SELECT {id_col}, name, status, current_version_id FROM {def_table} WHERE {id_col} = ?1"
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
                Ok::<Option<(String, String, String, Option<String>)>, DbError>(Some((
                    row.get(0).map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "id", e))?,
                    row.get(1).map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "name", e))?,
                    row.get(2).map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "status", e))?,
                    row.get(3).map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "version", e))?,
                )))
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        let Some((id, name, status, version)) = row else {
            return Err(invalid(correlation_id, "asset id does not exist"));
        };
        let version_id = version.unwrap_or_else(|| resolve_version_id(&db, kind, &id));
        let mut view = asset_view(
            kind,
            &id,
            &version_id,
            &status,
            current_version_no(&db, kind, &id),
        );
        view["name"] = json!(name);
        if kind == AssetKind::Role {
            if let Some(draft_version_id) = pending_draft_version_id(&db, kind, &id) {
                view["draft_version_id"] = json!(draft_version_id);
            }
        }
        if kind == AssetKind::Team {
            // Contract 1.10.0 (S4-I, additive): `$defs/Asset` is
            // additionalProperties:true, so `team.get` additionally carries the
            // real member list of this team version (members of other assets
            // and `team.list` are untouched).
            view["members"] = team_members_view(&db, &version_id)
                .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        }
        if kind == AssetKind::Workflow {
            // S4-I additive (`$defs/Asset` is additionalProperties:true): the
            // real nodes/edges/gates of this workflow version plus a read-side
            // role availability projection per node. P07 uses it to list draft
            // nodes, show a blocked node with the exact role version id
            // (TC-137.S06) and recover to ready after rebinding.
            let extras = workflow_get_extras(&db, &version_id)
                .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
            if let (Some(target), Some(extra)) = (view.as_object_mut(), extras.as_object()) {
                for (key, value) in extra {
                    target.insert(key.clone(), value.clone());
                }
            }
        }
        Ok(view)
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
        // S2-A (workflow concurrency): a workflow publish is serialised with
        // adopt/updateDraft/deprecate so the draft guard below and the event
        // append are atomic with respect to another session.
        let _workflow_guard = if kind == AssetKind::Workflow {
            Some(lock_workflow_writes())
        } else {
            None
        };
        let Some(db) = self.open() else {
            return Err(self.unavailable(correlation_id));
        };
        // S2-A: built-in roles are read-only at the IPC boundary. This check
        // runs before read_idempotency_row/begin_persistent so a refusal never
        // occupies the caller's idempotency key.
        if kind == AssetKind::Role
            && builtin_role(&db, asset_id)
                .map_err(|error| DbCommandError::from_db(error, correlation_id))?
        {
            return Err(invalid(correlation_id, "built-in roles are read-only"));
        }
        // S2-I: built-in workflow definitions are read-only at the IPC boundary.
        // Checked before read_idempotency_row/begin_persistent so a refusal
        // never occupies the caller's idempotency key.
        if kind == AssetKind::Workflow
            && builtin_workflow(&db, asset_id)
                .map_err(|error| DbCommandError::from_db(error, correlation_id))?
        {
            return Err(invalid(correlation_id, "built-in workflows are read-only"));
        }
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

    // ------------------------------------------------------------------
    // role.updateDraft (contract 1.12.0, I2-T01)
    // ------------------------------------------------------------------
    /// Create the next draft version of a user role with optimistic concurrency
    /// on `expected_version`, leaving `role_definitions.current_version_id` and
    /// every published `role_versions` row untouched. Built-in roles are
    /// read-only and rejected before `read_idempotency_row` / `begin_persistent`,
    /// so a refusal never occupies the caller's idempotency key.
    pub fn update_role_draft(
        &self,
        correlation_id: &str,
        params: &Value,
    ) -> Result<Value, DbCommandError> {
        const METHOD: &str = "role.updateDraft";
        let object = params
            .as_object()
            .ok_or_else(|| invalid(correlation_id, "role.updateDraft requires an object"))?;
        const ALLOWED: [&str; 4] = ["role_id", "expected_version", "draft", "idempotency_key"];
        if let Some(extra) = object.keys().find(|key| !ALLOWED.contains(&key.as_str())) {
            return Err(invalid(
                correlation_id,
                &format!("RoleUpdate has an undeclared field: {extra}"),
            ));
        }
        let role_id = required_str(object, "role_id", correlation_id)?;
        if role_id.trim().is_empty() {
            return Err(invalid(correlation_id, "role_id must not be empty"));
        }
        let key = required_str(object, "idempotency_key", correlation_id)?;
        if key.trim().is_empty() {
            return Err(invalid(correlation_id, "idempotency_key must not be empty"));
        }
        let expected_version = object
            .get("expected_version")
            .and_then(Value::as_i64)
            .ok_or_else(|| invalid(correlation_id, "expected_version must be an integer"))?;
        if expected_version < 1 {
            return Err(invalid(correlation_id, "expected_version must be >= 1"));
        }
        let draft = object
            .get("draft")
            .and_then(Value::as_object)
            .ok_or_else(|| invalid(correlation_id, "draft must be an object"))?;
        const DRAFT_ALLOWED: [&str; 7] = [
            "name",
            "responsibility",
            "description",
            "skills",
            "input_schema",
            "output_schema",
            "acceptance_rules",
        ];
        for field in draft.keys() {
            if !DRAFT_ALLOWED.contains(&field.as_str()) {
                return Err(invalid(
                    correlation_id,
                    &format!("draft has an undeclared field: {field}"),
                ));
            }
        }
        if let Some(name) = draft.get("name") {
            let Some(text) = name.as_str() else {
                return Err(invalid(correlation_id, "draft.name must be a string"));
            };
            if text.trim().is_empty() || text.len() > 500 {
                return Err(invalid(
                    correlation_id,
                    "draft.name must be 1..=500 characters",
                ));
            }
        }
        if let Some(responsibility) = draft.get("responsibility") {
            let Some(text) = responsibility.as_str() else {
                return Err(invalid(
                    correlation_id,
                    "draft.responsibility must be a string",
                ));
            };
            if text.trim().is_empty() {
                return Err(invalid(
                    correlation_id,
                    "draft.responsibility must not be empty",
                ));
            }
        }
        if let Some(description) = draft.get("description") {
            if !description.is_string() {
                return Err(invalid(
                    correlation_id,
                    "draft.description must be a string",
                ));
            }
        }
        for array_field in ["skills", "acceptance_rules"] {
            if let Some(value) = draft.get(array_field) {
                let Some(array) = value.as_array() else {
                    return Err(invalid(
                        correlation_id,
                        &format!("draft.{array_field} must be an array"),
                    ));
                };
                if array_field == "skills" && array.iter().any(|entry| !entry.is_string()) {
                    return Err(invalid(
                        correlation_id,
                        "draft.skills must contain only strings",
                    ));
                }
            }
        }
        for object_field in ["input_schema", "output_schema"] {
            if let Some(value) = draft.get(object_field) {
                if !value.is_object() {
                    return Err(invalid(
                        correlation_id,
                        &format!("draft.{object_field} must be an object"),
                    ));
                }
            }
        }

        let Some(db) = self.open() else {
            return Err(self.unavailable(correlation_id));
        };
        // Built-in roles are read-only at the IPC boundary.
        if builtin_role(&db, role_id)
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?
        {
            return Err(invalid(correlation_id, "built-in roles are read-only"));
        }
        let current = db
            .with(|connection| {
                let name: Option<String> = connection
                    .query_row(
                        "SELECT name FROM role_definitions WHERE role_id = ?1",
                        [role_id],
                        |row| row.get(0),
                    )
                    .optional()
                    .map_err(|error| {
                        DbError::sqlite(DbErrorCode::EventReadFailed, "read role def", error)
                    })?;
                let version_no: i64 = connection
                    .query_row(
                        "SELECT COALESCE(MAX(version_no), 0) FROM role_versions WHERE role_id = ?1",
                        [role_id],
                        |row| row.get(0),
                    )
                    .map_err(|error| {
                        DbError::sqlite(DbErrorCode::EventReadFailed, "latest role version", error)
                    })?;
                Ok::<Option<(String, i64)>, DbError>(name.map(|name| (name, version_no)))
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        let Some((current_name, current_version_no)) = current else {
            return Err(invalid(correlation_id, "role does not exist"));
        };

        let scope = target_scope_for_path(&self.db_path);
        let scoped = scoped_idempotency_key(METHOD, &scope, key);
        let business = json!({
            "role_id": role_id,
            "expected_version": expected_version,
            "draft": object.get("draft").cloned().unwrap_or(Value::Null),
        });
        let hash = request_hash(business);
        match read_idempotency_row(&db, &scoped) {
            Ok(Some(row)) => {
                if row.request_hash != hash {
                    return Err(DbCommandError::conflict(
                        "same idempotency_key was used with a different role.updateDraft request",
                        false,
                        correlation_id,
                    ));
                }
                if row.state == STATE_COMPLETED {
                    let Some(response) = row.response_json else {
                        return Err(DbCommandError::new(
                            "IPC_ERROR",
                            "completed role.updateDraft has no stored result",
                            true,
                            correlation_id,
                        ));
                    };
                    let stored: Value =
                        serde_json::from_str(response.as_str()).map_err(|error| {
                            DbCommandError::new(
                                "IPC_ERROR",
                                format!("stored role.updateDraft result is unreadable: {error}"),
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
        if expected_version != current_version_no {
            return Err(DbCommandError::new(
                "VERSION_CONFLICT",
                format!(
                    "expected_version {expected_version} does not match current role version {current_version_no}"
                ),
                false,
                correlation_id,
            ));
        }
        let requested_name = draft
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or(&current_name);
        if requested_name != current_name {
            let taken: i64 = db
                .with(|connection| {
                    connection
                        .query_row(
                            "SELECT COUNT(*) FROM role_definitions WHERE name = ?1 AND role_id <> ?2",
                            rusqlite::params![requested_name, role_id],
                            |row| row.get(0),
                        )
                        .map_err(|error| {
                            DbError::sqlite(DbErrorCode::EventReadFailed, "check role name", error)
                        })
                })
                .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
            if taken > 0 {
                return Err(invalid(
                    correlation_id,
                    "a role with this name already exists",
                ));
            }
        }

        if let Err(error) = begin_persistent(&db, &scoped, METHOD, &hash) {
            return Err(DbCommandError::from_db(error, correlation_id));
        }
        let now = rfc3339_from_ms(now_ms());
        let new_version_no = current_version_no + 1;
        let new_version_id = format!("role-v{new_version_no}-{role_id}");
        let new_name = requested_name.to_string();
        let written =
            db.with_mut(|connection| {
                let tx = connection.transaction().map_err(|error| {
                    DbError::sqlite(
                        DbErrorCode::EventAppendFailed,
                        "begin role updateDraft tx",
                        error,
                    )
                })?;
                let previous: Option<(String, String, String, String, String, String, String)> = tx
                    .query_row(
                        "SELECT description, responsibility, skills_json, input_schema_json, \
                     output_schema_json, acceptance_rules_json, capability_requirements_json \
                     FROM role_versions WHERE role_id = ?1 ORDER BY version_no DESC LIMIT 1",
                        [role_id],
                        |row| {
                            Ok((
                                row.get(0)?,
                                row.get(1)?,
                                row.get(2)?,
                                row.get(3)?,
                                row.get(4)?,
                                row.get(5)?,
                                row.get(6)?,
                            ))
                        },
                    )
                    .optional()
                    .map_err(|error| {
                        DbError::sqlite(
                            DbErrorCode::EventAppendFailed,
                            "read previous role version",
                            error,
                        )
                    })?;
                let (
                    prev_description,
                    prev_responsibility,
                    prev_skills,
                    prev_input,
                    prev_output,
                    prev_acceptance,
                    prev_capability,
                ) = previous.unwrap_or_else(|| {
                    (
                        String::new(),
                        String::new(),
                        "[]".to_string(),
                        "{}".to_string(),
                        "{}".to_string(),
                        "[]".to_string(),
                        "[]".to_string(),
                    )
                });
                let description = draft
                    .get("description")
                    .and_then(Value::as_str)
                    .unwrap_or(&prev_description);
                let responsibility = draft
                    .get("responsibility")
                    .and_then(Value::as_str)
                    .unwrap_or(&prev_responsibility);
                let skills = draft
                    .get("skills")
                    .map(|value| value.to_string())
                    .unwrap_or(prev_skills);
                let input_schema = draft
                    .get("input_schema")
                    .map(|value| value.to_string())
                    .unwrap_or(prev_input);
                let output_schema = draft
                    .get("output_schema")
                    .map(|value| value.to_string())
                    .unwrap_or(prev_output);
                let acceptance_rules = draft
                    .get("acceptance_rules")
                    .map(|value| value.to_string())
                    .unwrap_or(prev_acceptance);
                tx.execute(
                "INSERT INTO role_versions (role_version_id, role_id, version_no, description, \
                 responsibility, skills_json, capability_requirements_json, input_schema_json, \
                 output_schema_json, acceptance_rules_json, status, created_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 'draft', ?11)",
                rusqlite::params![
                    new_version_id,
                    role_id,
                    new_version_no,
                    description,
                    responsibility,
                    skills,
                    prev_capability,
                    input_schema,
                    output_schema,
                    acceptance_rules,
                    now,
                ],
            )
            .map_err(|error| {
                DbError::sqlite(DbErrorCode::EventAppendFailed, "insert role draft version", error)
            })?;
                // Draft isolation: current_version_id and definition status are
                // never overwritten here; role.publish advances them explicitly.
                tx.execute(
                    "UPDATE role_definitions SET name = ?1, updated_at = ?2 WHERE role_id = ?3",
                    rusqlite::params![new_name, now, role_id],
                )
                .map_err(|error| {
                    DbError::sqlite(DbErrorCode::EventAppendFailed, "update role def", error)
                })?;
                tx.commit().map_err(|error| {
                    DbError::sqlite(
                        DbErrorCode::EventAppendFailed,
                        "commit role updateDraft tx",
                        error,
                    )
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
            let _ = finish_persistent(&db, &scoped, METHOD, &hash, &failure, "failed");
            return Err(DbCommandError::from_db(error, correlation_id));
        }
        let mut response = asset_view(
            AssetKind::Role,
            role_id,
            &new_version_id,
            "draft",
            new_version_no,
        );
        response["name"] = json!(new_name);
        let response_text = response.to_string();
        if let Err(error) =
            finish_persistent(&db, &scoped, METHOD, &hash, &response_text, STATE_COMPLETED)
        {
            return Err(DbCommandError::from_db(error, correlation_id));
        }
        Ok(response)
    }

    // ------------------------------------------------------------------
    // workflow.updateDraft (contract 1.12.0, S2-I)
    // ------------------------------------------------------------------
    /// Create the next draft version of a user workflow with optimistic
    /// concurrency on `expected_version`. Built-in workflow definitions are
    /// rejected before `read_idempotency_row` / `begin_persistent`.
    pub fn update_workflow_draft(
        &self,
        correlation_id: &str,
        params: &Value,
    ) -> Result<Value, DbCommandError> {
        const METHOD: &str = "workflow.updateDraft";
        let object = params
            .as_object()
            .ok_or_else(|| invalid(correlation_id, "workflow.updateDraft requires an object"))?;
        const ALLOWED: [&str; 4] = [
            "workflow_id",
            "expected_version",
            "draft",
            "idempotency_key",
        ];
        if let Some(extra) = object.keys().find(|key| !ALLOWED.contains(&key.as_str())) {
            return Err(invalid(
                correlation_id,
                &format!("WorkflowUpdate has an undeclared field: {extra}"),
            ));
        }
        let workflow_id = required_str(object, "workflow_id", correlation_id)?;
        let key = required_str(object, "idempotency_key", correlation_id)?;
        let expected_version = object
            .get("expected_version")
            .and_then(Value::as_i64)
            .ok_or_else(|| invalid(correlation_id, "expected_version must be an integer"))?;
        if expected_version < 1 {
            return Err(invalid(correlation_id, "expected_version must be >= 1"));
        }
        let draft = object
            .get("draft")
            .and_then(Value::as_object)
            .ok_or_else(|| invalid(correlation_id, "draft must be an object"))?;
        for key in draft.keys() {
            if !["name", "description", "nodes", "edges"].contains(&key.as_str()) {
                return Err(invalid(
                    correlation_id,
                    &format!("draft has an undeclared field: {key}"),
                ));
            }
        }
        if let Some(name) = draft.get("name") {
            let Some(text) = name.as_str() else {
                return Err(invalid(correlation_id, "draft.name must be a string"));
            };
            if text.trim().is_empty() || text.len() > 500 {
                return Err(invalid(
                    correlation_id,
                    "draft.name must be 1..=500 characters",
                ));
            }
        }
        if let Some(description) = draft.get("description") {
            if !description.is_string() {
                return Err(invalid(
                    correlation_id,
                    "draft.description must be a string",
                ));
            }
        }
        // Validate draft nodes / edges when provided.
        let mut draft_nodes: Option<Vec<WorkflowNodeInput>> = None;
        if let Some(nodes) = draft.get("nodes") {
            let Some(array) = nodes.as_array() else {
                return Err(invalid(correlation_id, "draft.nodes must be an array"));
            };
            if array.is_empty() {
                return Err(invalid(
                    correlation_id,
                    "draft.nodes must contain at least one node",
                ));
            }
            let mut parsed = Vec::new();
            let mut seen = std::collections::BTreeSet::new();
            for node in array {
                let entry = require_object_member(node, correlation_id, "draft.nodes entry")?;
                for field in entry.keys() {
                    if ![
                        "node_key",
                        "title",
                        "node_type",
                        "required_role_version_id",
                        "instruction_template",
                    ]
                    .contains(&field.as_str())
                    {
                        return Err(invalid(
                            correlation_id,
                            &format!("draft.nodes entry has an undeclared field: {field}"),
                        ));
                    }
                }
                let node_key = required_str(entry, "node_key", correlation_id)?;
                if !seen.insert(node_key.to_string()) {
                    return Err(invalid(
                        correlation_id,
                        "draft.nodes.node_key must be unique",
                    ));
                }
                let title = required_str(entry, "title", correlation_id)?;
                let node_type = required_str(entry, "node_type", correlation_id)?;
                if ![
                    "agent_task",
                    "human_task",
                    "approval",
                    "condition",
                    "integration_task",
                ]
                .contains(&node_type)
                {
                    return Err(invalid(
                        correlation_id,
                        "draft.nodes.node_type is not one of agent_task|human_task|approval|condition|integration_task",
                    ));
                }
                let role = match entry.get("required_role_version_id") {
                    None | Some(Value::Null) => None,
                    Some(Value::String(value)) if !value.trim().is_empty() => Some(value.clone()),
                    Some(Value::String(_)) => {
                        return Err(invalid(
                            correlation_id,
                            "required_role_version_id must not be empty",
                        ))
                    }
                    Some(_) => {
                        return Err(invalid(
                            correlation_id,
                            "required_role_version_id must be a string or null",
                        ))
                    }
                };
                let template = match entry.get("instruction_template") {
                    None => String::new(),
                    Some(Value::String(value)) => value.clone(),
                    Some(_) => {
                        return Err(invalid(
                            correlation_id,
                            "instruction_template must be a string",
                        ))
                    }
                };
                parsed.push(WorkflowNodeInput {
                    node_key: node_key.to_string(),
                    title: title.to_string(),
                    node_type: node_type.to_string(),
                    required_role_version_id: role,
                    instruction_template: template,
                });
            }
            draft_nodes = Some(parsed);
        }
        let mut draft_edges: Option<Vec<(String, String)>> = None;
        if let Some(edges) = draft.get("edges") {
            let Some(array) = edges.as_array() else {
                return Err(invalid(correlation_id, "draft.edges must be an array"));
            };
            let mut parsed = Vec::new();
            let mut pairs = std::collections::BTreeSet::new();
            for edge in array {
                let entry = require_object_member(edge, correlation_id, "draft.edges entry")?;
                for field in entry.keys() {
                    if !["from_node_key", "to_node_key"].contains(&field.as_str()) {
                        return Err(invalid(
                            correlation_id,
                            &format!("draft.edges entry has an undeclared field: {field}"),
                        ));
                    }
                }
                let from = required_str(entry, "from_node_key", correlation_id)?;
                let to = required_str(entry, "to_node_key", correlation_id)?;
                if from == to {
                    return Err(invalid(
                        correlation_id,
                        "draft.edges must not connect a node to itself",
                    ));
                }
                if !pairs.insert((from.to_string(), to.to_string())) {
                    return Err(invalid(correlation_id, "draft.edges must be unique"));
                }
                parsed.push((from.to_string(), to.to_string()));
            }
            draft_edges = Some(parsed);
        }

        // Serialise with the other workflow writes: expected_version is read
        // below and must still hold when the transaction commits.
        let _workflow_guard = lock_workflow_writes();
        let Some(db) = self.open() else {
            return Err(self.unavailable(correlation_id));
        };
        // Built-in workflows are read-only, before idempotency.
        if builtin_workflow(&db, workflow_id)
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?
        {
            return Err(invalid(correlation_id, "built-in workflows are read-only"));
        }
        // Existence is a stable precondition; reject before occupying the key.
        let current = db
            .with(|connection| {
                match connection.query_row(
                    "SELECT name FROM workflow_definitions WHERE workflow_id = ?1",
                    [workflow_id],
                    |row| row.get::<_, String>(0),
                ) {
                    Ok(name) => {
                        let version_no: i64 = connection
                            .query_row(
                                "SELECT COALESCE(MAX(version_no), 0) FROM workflow_versions WHERE workflow_id = ?1",
                                [workflow_id],
                                |row| row.get(0),
                            )
                            .map_err(|error| {
                                DbError::sqlite(DbErrorCode::EventReadFailed, "latest version", error)
                            })?;
                        let description: String = connection
                            .query_row(
                                "SELECT COALESCE(description, '') FROM workflow_versions \
                                 WHERE workflow_id = ?1 ORDER BY version_no DESC LIMIT 1",
                                [workflow_id],
                                |row| row.get(0),
                            )
                            .unwrap_or_default();
                        Ok(Some((name, description, version_no)))
                    }
                    Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
                    Err(error) => Err(DbError::sqlite(
                        DbErrorCode::EventReadFailed,
                        "read workflow",
                        error,
                    )),
                }
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        let Some((current_name, current_description, current_version_no)) = current else {
            return Err(invalid(correlation_id, "workflow does not exist"));
        };
        // I2-T01: required role versions must resolve to a published role
        // version on a published role definition; reject unknown/empty/draft
        // references before occupying the idempotency key.
        if let Some(nodes) = &draft_nodes {
            for node in nodes {
                if let Some(role_version_id) = &node.required_role_version_id {
                    crate::db::validate_published_role_version(
                        &db,
                        role_version_id,
                        correlation_id,
                    )?;
                }
            }
        }

        let scope = target_scope_for_path(&self.db_path);
        let scoped = scoped_idempotency_key(METHOD, &scope, key);
        let business = json!({
            "workflow_id": workflow_id,
            "expected_version": expected_version,
            "draft": object.get("draft").cloned().unwrap_or(Value::Null),
        });
        let hash = request_hash(business);
        match read_idempotency_row(&db, &scoped) {
            Ok(Some(row)) => {
                if row.request_hash != hash {
                    return Err(DbCommandError::conflict(
                        "same idempotency_key was used with a different workflow.updateDraft request",
                        false,
                        correlation_id,
                    ));
                }
                if row.state == STATE_COMPLETED {
                    let Some(response) = row.response_json else {
                        return Err(DbCommandError::new(
                            "IPC_ERROR",
                            "completed workflow.updateDraft has no stored result",
                            true,
                            correlation_id,
                        ));
                    };
                    let stored: Value =
                        serde_json::from_str(response.as_str()).map_err(|error| {
                            DbCommandError::new(
                                "IPC_ERROR",
                                format!(
                                    "stored workflow.updateDraft result is unreadable: {error}"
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
        // Optimistic concurrency only after the replay branch, so replaying a
        // completed update still returns its stored result.
        if expected_version != current_version_no {
            return Err(DbCommandError::new(
                "VERSION_CONFLICT",
                format!(
                    "expected_version {expected_version} does not match current workflow version {current_version_no}"
                ),
                false,
                correlation_id,
            ));
        }
        // Validate edge endpoints against the effective node set.
        let effective_node_keys: std::collections::BTreeSet<String> = match &draft_nodes {
            Some(nodes) => nodes.iter().map(|node| node.node_key.clone()).collect(),
            None => db
                .with(|connection| {
                    let current_version: Option<String> = connection
                        .query_row(
                            "SELECT workflow_version_id FROM workflow_versions WHERE workflow_id = ?1 \
                             ORDER BY version_no DESC LIMIT 1",
                            [workflow_id],
                            |row| row.get(0),
                        )
                        .optional()
                        .map_err(|error| {
                            DbError::sqlite(DbErrorCode::EventReadFailed, "current version", error)
                        })?;
                    let mut keys = std::collections::BTreeSet::new();
                    if let Some(version) = current_version {
                        let mut statement = connection
                            .prepare("SELECT node_key FROM workflow_nodes WHERE workflow_version_id = ?1")
                            .map_err(|error| {
                                DbError::sqlite(DbErrorCode::EventReadFailed, "prepare node keys", error)
                            })?;
                        let rows = statement
                            .query_map([version], |row| row.get::<_, String>(0))
                            .map_err(|error| {
                                DbError::sqlite(DbErrorCode::EventReadFailed, "query node keys", error)
                            })?;
                        for row in rows {
                            keys.insert(row.map_err(|error| {
                                DbError::sqlite(DbErrorCode::EventReadFailed, "read node key", error)
                            })?);
                        }
                    }
                    Ok::<std::collections::BTreeSet<String>, DbError>(keys)
                })
                .map_err(|error| DbCommandError::from_db(error, correlation_id))?,
        };
        if let Some(edges) = &draft_edges {
            for (from, to) in edges {
                if !effective_node_keys.contains(from) || !effective_node_keys.contains(to) {
                    return Err(invalid(
                        correlation_id,
                        "draft.edges reference an unknown node_key",
                    ));
                }
            }
        }
        // TC-112 / TC-139.S01: workflow names are unique at save time. A rename
        // that collides with another definition is rejected before the
        // idempotency row is written, so the caller's key stays available.
        let requested_name = draft
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or(&current_name);
        if requested_name != current_name {
            let taken: i64 = db
                .with(|connection| {
                    connection
                        .query_row(
                            "SELECT COUNT(*) FROM workflow_definitions WHERE name = ?1 AND workflow_id <> ?2",
                            rusqlite::params![requested_name, workflow_id],
                            |row| row.get(0),
                        )
                        .map_err(|error| {
                            DbError::sqlite(DbErrorCode::EventReadFailed, "check workflow name", error)
                        })
                })
                .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
            if taken > 0 {
                return Err(invalid(
                    correlation_id,
                    "a workflow with this name already exists",
                ));
            }
        }

        if let Err(error) = begin_persistent(&db, &scoped, METHOD, &hash) {
            return Err(DbCommandError::from_db(error, correlation_id));
        }
        let now = rfc3339_from_ms(now_ms());
        let new_version_no = current_version_no + 1;
        let new_version_id = format!("workflow-{new_version_no}-{}", workflow_id);
        let new_name = draft
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or(&current_name)
            .to_string();
        let new_description = draft
            .get("description")
            .and_then(Value::as_str)
            .unwrap_or(&current_description)
            .to_string();

        let written = db.with_mut(|connection| {
            let tx = connection.transaction().map_err(|error| {
                DbError::sqlite(
                    DbErrorCode::EventAppendFailed,
                    "begin updateDraft tx",
                    error,
                )
            })?;
            // Effective nodes/edges: supplied draft or copy of the previous version.
            let source_version_id: Option<String> = tx
                .query_row(
                    "SELECT workflow_version_id FROM workflow_versions WHERE workflow_id = ?1 \
                     ORDER BY version_no DESC LIMIT 1",
                    [workflow_id],
                    |row| row.get(0),
                )
                .optional()
                .map_err(|error| {
                    DbError::sqlite(DbErrorCode::EventReadFailed, "source version", error)
                })?;
            let mut nodes: Vec<WorkflowNodeInput> = if let Some(nodes) = draft_nodes.clone() {
                nodes
            } else {
                let mut copied = Vec::new();
                if let Some(source) = &source_version_id {
                    let mut statement = tx
                        .prepare(
                            "SELECT node_key, title, node_type, required_role_version_id, \
                             instruction_template FROM workflow_nodes \
                             WHERE workflow_version_id = ?1 ORDER BY rowid ASC",
                        )
                        .map_err(|error| {
                            DbError::sqlite(
                                DbErrorCode::EventReadFailed,
                                "prepare copy nodes",
                                error,
                            )
                        })?;
                    let rows = statement
                        .query_map([source], |row| {
                            Ok(WorkflowNodeInput {
                                node_key: row.get(0)?,
                                title: row.get(1)?,
                                node_type: row.get(2)?,
                                required_role_version_id: row.get(3)?,
                                instruction_template: row.get(4)?,
                            })
                        })
                        .map_err(|error| {
                            DbError::sqlite(DbErrorCode::EventReadFailed, "query copy nodes", error)
                        })?;
                    for row in rows {
                        copied.push(row.map_err(|error| {
                            DbError::sqlite(DbErrorCode::EventReadFailed, "read copy node", error)
                        })?);
                    }
                }
                copied
            };
            if nodes.is_empty() {
                return Err(DbError::sqlite(
                    DbErrorCode::EventAppendFailed,
                    "updateDraft effective nodes",
                    "workflow has no nodes",
                ));
            }
            let edges: Vec<(String, String)> = if let Some(edges) = draft_edges.clone() {
                edges
            } else {
                let mut copied = Vec::new();
                if let Some(source) = &source_version_id {
                    let mut statement = tx
                        .prepare(
                            "SELECT from_node_key, to_node_key FROM workflow_edges \
                             WHERE workflow_version_id = ?1 ORDER BY rowid ASC",
                        )
                        .map_err(|error| {
                            DbError::sqlite(
                                DbErrorCode::EventReadFailed,
                                "prepare copy edges",
                                error,
                            )
                        })?;
                    let rows = statement
                        .query_map([source], |row| {
                            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
                        })
                        .map_err(|error| {
                            DbError::sqlite(DbErrorCode::EventReadFailed, "query copy edges", error)
                        })?;
                    for row in rows {
                        copied.push(row.map_err(|error| {
                            DbError::sqlite(DbErrorCode::EventReadFailed, "read copy edge", error)
                        })?);
                    }
                }
                copied
            };
            let definition = json!({
                "name": new_name,
                "description": new_description,
                "nodes": nodes.iter().map(|node| json!({
                    "node_key": node.node_key,
                    "title": node.title,
                    "node_type": node.node_type,
                    "required_role_version_id": node.required_role_version_id,
                    "instruction_template": node.instruction_template,
                })).collect::<Vec<_>>(),
                "edges": edges.iter().map(|(from, to)| json!({
                    "from_node_key": from,
                    "to_node_key": to,
                })).collect::<Vec<_>>(),
            })
            .to_string();
            tx.execute(
                "INSERT INTO workflow_versions \
                 (workflow_version_id, workflow_id, version_no, description, definition_json, \
                  max_rework_rounds, status, created_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, 3, 'draft', ?6)",
                rusqlite::params![
                    new_version_id,
                    workflow_id,
                    new_version_no,
                    new_description,
                    definition,
                    now,
                ],
            )
            .map_err(|error| {
                DbError::sqlite(
                    DbErrorCode::EventAppendFailed,
                    "insert draft version",
                    error,
                )
            })?;
            for (index, node) in nodes.iter().enumerate() {
                let node_id = format!("nd-{new_version_id}-{index}");
                tx.execute(
                    "INSERT INTO workflow_nodes \
                     (node_definition_id, workflow_version_id, node_key, title, node_type, \
                      required_role_version_id, instruction_template) \
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                    rusqlite::params![
                        node_id,
                        new_version_id,
                        node.node_key,
                        node.title,
                        node.node_type,
                        node.required_role_version_id,
                        node.instruction_template,
                    ],
                )
                .map_err(|error| {
                    DbError::sqlite(DbErrorCode::EventAppendFailed, "insert draft node", error)
                })?;
            }
            for (index, (from, to)) in edges.iter().enumerate() {
                let edge_id = format!("ed-{new_version_id}-{index}");
                tx.execute(
                    "INSERT INTO workflow_edges \
                     (edge_id, workflow_version_id, from_node_key, to_node_key) \
                     VALUES (?1, ?2, ?3, ?4)",
                    rusqlite::params![edge_id, new_version_id, from, to],
                )
                .map_err(|error| {
                    DbError::sqlite(DbErrorCode::EventAppendFailed, "insert draft edge", error)
                })?;
            }
            tx.execute(
                "UPDATE workflow_definitions SET name = ?1, updated_at = ?2 WHERE workflow_id = ?3",
                rusqlite::params![new_name, now, workflow_id],
            )
            .map_err(|error| {
                DbError::sqlite(DbErrorCode::EventAppendFailed, "update workflow def", error)
            })?;
            tx.commit().map_err(|error| {
                DbError::sqlite(
                    DbErrorCode::EventAppendFailed,
                    "commit updateDraft tx",
                    error,
                )
            })?;
            nodes.clear();
            Ok::<(), DbError>(())
        });
        if let Err(error) = written {
            let failure = json!({
                "code": error.code().as_str(),
                "message": error.to_string(),
                "retryable": true,
            })
            .to_string();
            let _ = finish_persistent(&db, &scoped, METHOD, &hash, &failure, "failed");
            return Err(DbCommandError::from_db(error, correlation_id));
        }
        let mut response = asset_view(
            AssetKind::Workflow,
            workflow_id,
            &new_version_id,
            "draft",
            new_version_no,
        );
        response["name"] = json!(new_name);
        let response_text = response.to_string();
        if let Err(error) =
            finish_persistent(&db, &scoped, METHOD, &hash, &response_text, STATE_COMPLETED)
        {
            return Err(DbCommandError::from_db(error, correlation_id));
        }
        Ok(response)
    }

    // ------------------------------------------------------------------
    // workflow.deprecate (contract 1.12.0, S2-I)
    // ------------------------------------------------------------------
    /// Deprecate one published user workflow version. Built-in workflow
    /// definitions are rejected before `read_idempotency_row` /
    /// `begin_persistent`, so a refusal never occupies the idempotency key.
    pub fn deprecate_workflow(
        &self,
        correlation_id: &str,
        params: &Value,
    ) -> Result<Value, DbCommandError> {
        const METHOD: &str = "workflow.deprecate";
        const EVENT: &str = "asset.version.deprecated";
        let object = params
            .as_object()
            .ok_or_else(|| invalid(correlation_id, "workflow.deprecate requires an object"))?;
        const ALLOWED: [&str; 6] = [
            "asset_id",
            "version_id",
            "reason",
            "expected_version",
            "superseded_by_version_id",
            "idempotency_key",
        ];
        if let Some(extra) = object.keys().find(|key| !ALLOWED.contains(&key.as_str())) {
            return Err(invalid(
                correlation_id,
                &format!("DeprecateAsset has an undeclared field: {extra}"),
            ));
        }
        let asset_id = required_str(object, "asset_id", correlation_id)?;
        let version_id = required_str(object, "version_id", correlation_id)?;
        let reason = required_str(object, "reason", correlation_id)?;
        let key = required_str(object, "idempotency_key", correlation_id)?;
        let expected_version = object
            .get("expected_version")
            .and_then(Value::as_i64)
            .ok_or_else(|| invalid(correlation_id, "expected_version must be an integer"))?;
        if expected_version < 1 {
            return Err(invalid(correlation_id, "expected_version must be >= 1"));
        }
        let superseded_by = match object.get("superseded_by_version_id") {
            Some(Value::Null) => None,
            Some(Value::String(value)) if !value.trim().is_empty() => Some(value.clone()),
            Some(Value::String(_)) => {
                return Err(invalid(
                    correlation_id,
                    "superseded_by_version_id must not be empty",
                ))
            }
            Some(_) => {
                return Err(invalid(
                    correlation_id,
                    "superseded_by_version_id must be a string or null",
                ))
            }
            None => {
                return Err(invalid(
                    correlation_id,
                    "superseded_by_version_id is required (string or null)",
                ))
            }
        };

        // Serialise with the other workflow writes so two concurrent
        // deprecate/publish calls observe each other's committed state.
        let _workflow_guard = lock_workflow_writes();
        let Some(db) = self.open() else {
            return Err(self.unavailable(correlation_id));
        };
        // Built-in workflows are read-only, before idempotency.
        if builtin_workflow(&db, asset_id)
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?
        {
            return Err(invalid(correlation_id, "built-in workflows are read-only"));
        }
        let scope = target_scope_for_path(&self.db_path);
        let scoped = scoped_idempotency_key(METHOD, &scope, key);
        let business = json!({
            "asset_id": asset_id,
            "version_id": version_id,
            "reason": reason,
            "expected_version": expected_version,
            "superseded_by_version_id": superseded_by,
        });
        let hash = request_hash(business);
        match read_idempotency_row(&db, &scoped) {
            Ok(Some(row)) => {
                if row.request_hash != hash {
                    return Err(DbCommandError::conflict(
                        "same idempotency_key was used with a different workflow.deprecate request",
                        false,
                        correlation_id,
                    ));
                }
                if row.state == STATE_COMPLETED {
                    let Some(response) = row.response_json else {
                        return Err(DbCommandError::new(
                            "IPC_ERROR",
                            "completed workflow.deprecate has no stored result",
                            true,
                            correlation_id,
                        ));
                    };
                    let stored: Value =
                        serde_json::from_str(response.as_str()).map_err(|error| {
                            DbCommandError::new(
                                "IPC_ERROR",
                                format!("stored workflow.deprecate result is unreadable: {error}"),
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
        // Version state precondition before begin_persistent (after replay branch).
        let version_row = db
            .with(|connection| {
                match connection.query_row(
                    "SELECT version_no, status FROM workflow_versions \
                     WHERE workflow_version_id = ?1 AND workflow_id = ?2",
                    rusqlite::params![version_id, asset_id],
                    |row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?)),
                ) {
                    Ok(row) => Ok(Some(row)),
                    Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
                    Err(error) => Err(DbError::sqlite(
                        DbErrorCode::EventReadFailed,
                        "read workflow version",
                        error,
                    )),
                }
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        let Some((version_no, status)) = version_row else {
            return Err(invalid(
                correlation_id,
                "version_id is not a version of this workflow",
            ));
        };
        if status != "published" {
            return Err(invalid(
                correlation_id,
                "only published asset versions may be deprecated",
            ));
        }
        if expected_version != version_no {
            return Err(DbCommandError::new(
                "VERSION_CONFLICT",
                format!("expected_version {expected_version} does not match version {version_no}"),
                false,
                correlation_id,
            ));
        }
        if let Err(error) = begin_persistent(&db, &scoped, METHOD, &hash) {
            return Err(DbCommandError::from_db(error, correlation_id));
        }
        let now = rfc3339_from_ms(now_ms());
        let deprecated_by = "local-user";
        let written = db.with_mut(|connection| {
            let tx = connection.transaction().map_err(|error| {
                DbError::sqlite(DbErrorCode::EventAppendFailed, "begin deprecate tx", error)
            })?;
            tx.execute(
                "UPDATE workflow_versions SET status = 'retired', deprecated_at = ?1, \
                 deprecated_by = ?2, superseded_by_version_id = ?3 WHERE workflow_version_id = ?4",
                rusqlite::params![now, deprecated_by, superseded_by, version_id],
            )
            .map_err(|error| {
                DbError::sqlite(
                    DbErrorCode::EventAppendFailed,
                    "deprecate workflow version",
                    error,
                )
            })?;
            tx.execute(
                "UPDATE workflow_definitions SET status = 'deprecated', updated_at = ?1 \
                 WHERE workflow_id = ?2 AND current_version_id = ?3",
                rusqlite::params![now, asset_id, version_id],
            )
            .map_err(|error| {
                DbError::sqlite(
                    DbErrorCode::EventAppendFailed,
                    "deprecate workflow def",
                    error,
                )
            })?;
            tx.commit().map_err(|error| {
                DbError::sqlite(DbErrorCode::EventAppendFailed, "commit deprecate tx", error)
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
            let _ = finish_persistent(&db, &scoped, METHOD, &hash, &failure, "failed");
            return Err(DbCommandError::from_db(error, correlation_id));
        }
        let event = NewEvent {
            event_type: EVENT.to_string(),
            aggregate_type: PUBLISH_AGGREGATE.to_string(),
            aggregate_id: version_id.to_string(),
            source: EVENT_SOURCE.to_string(),
            correlation_id: Some(correlation_id.to_string()),
            causation_id: None,
            payload_json: json!({
                "asset_type": "workflow",
                "asset_id": asset_id,
                "version_id": version_id,
                "previous_status": "published",
                "status": "deprecated",
                "reason": reason,
                "superseded_by_version_id": superseded_by,
            })
            .to_string(),
            occurred_at: now.clone(),
            recorded_at: now.clone(),
            canonical_preimage: rule::canonical_preimage(
                EVENT,
                PUBLISH_AGGREGATE,
                version_id,
                Some("published"),
                "deprecated",
            ),
        };
        if let Err(error) = EventRepository::new(&db).append(&event) {
            return Err(DbCommandError::from_db(error, correlation_id));
        }
        let mut response = asset_view(
            AssetKind::Workflow,
            asset_id,
            version_id,
            "deprecated",
            version_no,
        );
        response["deprecated_at"] = json!(now);
        response["deprecated_by"] = json!(deprecated_by);
        response["superseded_by_version_id"] = json!(superseded_by);
        let response_text = response.to_string();
        if let Err(error) =
            finish_persistent(&db, &scoped, METHOD, &hash, &response_text, STATE_COMPLETED)
        {
            return Err(DbCommandError::from_db(error, correlation_id));
        }
        Ok(response)
    }

    // ------------------------------------------------------------------
    // team.removeMember (contract 1.10.0, S4-I additive)
    // ------------------------------------------------------------------
    /// Remove one member row from a draft team version.
    ///
    /// Only the `team_version_members` row (and its
    /// `team_member_role_qualifications` rows, via ON DELETE CASCADE) is
    /// deleted. The employee profile, its global role qualifications and every
    /// built-in job template (`role_definitions` / `role_versions`) are never
    /// touched. Argument shape and the team existence / draft state are checked
    /// before `read_idempotency_row` / `begin_persistent`, so a refused call
    /// never occupies the caller's idempotency key; the membership check runs
    /// after the completed-replay branch, so replaying the request that already
    /// removed the member still returns its stored result.
    pub fn remove_member(
        &self,
        correlation_id: &str,
        params: &Value,
    ) -> Result<Value, DbCommandError> {
        let method = "team.removeMember";
        const ALLOWED: [&str; 3] = ["team_version_id", "team_member_id", "idempotency_key"];
        let object = params
            .as_object()
            .ok_or_else(|| invalid(correlation_id, "team.removeMember requires an object"))?;
        if let Some(extra) = object.keys().find(|key| !ALLOWED.contains(&key.as_str())) {
            return Err(invalid(
                correlation_id,
                &format!("TeamRemoveMember has an undeclared field: {extra}"),
            ));
        }
        let team_version_id = required_str(object, "team_version_id", correlation_id)?;
        let team_member_id = required_str(object, "team_member_id", correlation_id)?;
        let key = required_str(object, "idempotency_key", correlation_id)?;
        if team_version_id.trim().is_empty() {
            return Err(invalid(correlation_id, "team_version_id must not be empty"));
        }
        if team_member_id.trim().is_empty() {
            return Err(invalid(correlation_id, "team_member_id must not be empty"));
        }
        if key.trim().is_empty() {
            return Err(invalid(correlation_id, "idempotency_key must not be empty"));
        }
        let Some(db) = self.open() else {
            return Err(self.unavailable(correlation_id));
        };

        // --- Business preconditions before the idempotency row: a refused
        // target never occupies the caller's key. ---
        let team_status = read_team_status(&db, team_version_id, correlation_id)?;
        if team_status != "draft" {
            return Err(invalid(
                correlation_id,
                &format!("team version is not in draft state (status={team_status})"),
            ));
        }

        let scope = target_scope_for_path(&self.db_path);
        let scoped = scoped_idempotency_key(method, &scope, key);
        let business = json!({
            "team_version_id": team_version_id,
            "team_member_id": team_member_id,
        });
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

        let employee_id =
            read_team_member_employee(&db, team_version_id, team_member_id, correlation_id)?;

        if let Err(error) = begin_persistent(&db, &scoped, method, &hash) {
            return Err(DbCommandError::from_db(error, correlation_id));
        }

        let deleted = db.with_mut(|connection| {
            let tx = connection.transaction().map_err(|error| {
                DbError::sqlite(DbErrorCode::EventAppendFailed, "begin tx", error)
            })?;
            let removed = tx
                .execute(
                    "DELETE FROM team_version_members \
                     WHERE team_member_id = ?1 AND team_version_id = ?2",
                    rusqlite::params![team_member_id, team_version_id],
                )
                .map_err(|e| {
                    DbError::sqlite(DbErrorCode::EventAppendFailed, "delete team member", e)
                })?;
            tx.commit().map_err(|error| {
                DbError::sqlite(DbErrorCode::EventAppendFailed, "commit tx", error)
            })?;
            Ok::<usize, DbError>(removed)
        });
        match deleted {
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
            Ok(0) => {
                let failure = json!({
                    "code": "IPC_INVALID_ARGUMENT",
                    "message": "team member not found in this team version",
                    "retryable": false,
                })
                .to_string();
                let _ = finish_persistent(&db, &scoped, method, &hash, &failure, "failed");
                return Err(invalid(
                    correlation_id,
                    "team member not found in this team version",
                ));
            }
            Ok(_) => {}
        }

        let response = json!({
            "team_version_id": team_version_id,
            "team_member_id": team_member_id,
            "employee_id": employee_id,
            "removed": true,
        });
        let response_text = response.to_string();
        if let Err(error) =
            finish_persistent(&db, &scoped, method, &hash, &response_text, STATE_COMPLETED)
        {
            return Err(DbCommandError::from_db(error, correlation_id));
        }
        Ok(response)
    }

    // ------------------------------------------------------------------
    // workflow.validate
    // ------------------------------------------------------------------
    /// Re-read the persisted nodes/edges of the newest version and report
    /// structural problems. Read-only; returns `$defs/ValidationResult`.
    pub fn validate_workflow(
        &self,
        correlation_id: &str,
        params: &Value,
    ) -> Result<Value, DbCommandError> {
        let object = params
            .as_object()
            .ok_or_else(|| invalid(correlation_id, "workflow.validate requires an object"))?;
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
        let exists = db
            .with(|connection| {
                connection
                    .query_row(
                        "SELECT 1 FROM workflow_definitions WHERE workflow_id = ?1",
                        [id],
                        |_| Ok(()),
                    )
                    .map(|_| true)
                    .or_else(|error| match error {
                        rusqlite::Error::QueryReturnedNoRows => Ok(false),
                        other => Err(DbError::sqlite(
                            DbErrorCode::EventReadFailed,
                            "workflow lookup",
                            other,
                        )),
                    })
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        if !exists {
            return Err(invalid(correlation_id, "workflow id does not exist"));
        }
        let version: Option<String> = db
            .with(|connection| {
                connection
                    .query_row(
                        "SELECT workflow_version_id FROM workflow_versions WHERE workflow_id = ?1 \
                         ORDER BY version_no DESC LIMIT 1",
                        [id],
                        |row| row.get::<_, String>(0),
                    )
                    .map(Some)
                    .or_else(|error| match error {
                        rusqlite::Error::QueryReturnedNoRows => Ok(None),
                        other => Err(DbError::sqlite(
                            DbErrorCode::EventReadFailed,
                            "workflow version lookup",
                            other,
                        )),
                    })
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        let mut errors: Vec<Value> = Vec::new();
        let mut warnings: Vec<Value> = Vec::new();
        let Some(version_id) = version else {
            errors
                .push(json!({"code": "WORKFLOW_NO_VERSION", "message": "workflow has no version"}));
            return Ok(json!({"valid": false, "errors": errors, "warnings": warnings}));
        };
        let (nodes, edges) = db
            .with(|connection| {
                let mut node_stmt = connection
                    .prepare(
                        "SELECT node_key, node_type FROM workflow_nodes WHERE workflow_version_id = ?1 \
                         ORDER BY node_key ASC",
                    )
                    .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "prepare nodes", e))?;
                let node_rows = node_stmt
                    .query_map([&version_id], |row| {
                        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
                    })
                    .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "query nodes", e))?;
                let mut nodes = Vec::new();
                for row in node_rows {
                    nodes.push(
                        row.map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "read node", e))?,
                    );
                }
                let mut edge_stmt = connection
                    .prepare(
                        "SELECT from_node_key, to_node_key FROM workflow_edges \
                         WHERE workflow_version_id = ?1 ORDER BY from_node_key ASC, to_node_key ASC",
                    )
                    .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "prepare edges", e))?;
                let edge_rows = edge_stmt
                    .query_map([&version_id], |row| {
                        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
                    })
                    .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "query edges", e))?;
                let mut edges = Vec::new();
                for row in edge_rows {
                    edges.push(
                        row.map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "read edge", e))?,
                    );
                }
                Ok::<_, DbError>((nodes, edges))
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        if nodes.is_empty() {
            errors.push(json!({"code": "WORKFLOW_NO_NODES", "message": "workflow has no nodes"}));
        }
        let node_keys: std::collections::BTreeSet<&str> =
            nodes.iter().map(|(key, _)| key.as_str()).collect();
        let mut has_incident: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
        let mut indegree: std::collections::BTreeMap<&str, usize> = nodes
            .iter()
            .map(|(key, _)| (key.as_str(), 0usize))
            .collect();
        let mut adjacency: std::collections::BTreeMap<&str, Vec<&str>> =
            std::collections::BTreeMap::new();
        for (from, to) in &edges {
            if !node_keys.contains(from.as_str()) || !node_keys.contains(to.as_str()) {
                errors.push(json!({
                    "code": "WORKFLOW_EDGE_UNKNOWN_NODE",
                    "message": format!("edge {from} -> {to} references an unknown node"),
                }));
                continue;
            }
            if from == to {
                errors.push(json!({
                    "code": "WORKFLOW_EDGE_SELF_LOOP",
                    "message": format!("edge {from} -> {to} connects a node to itself"),
                }));
                continue;
            }
            has_incident.insert(from.as_str());
            has_incident.insert(to.as_str());
            *indegree.entry(to.as_str()).or_insert(0) += 1;
            adjacency
                .entry(from.as_str())
                .or_default()
                .push(to.as_str());
        }
        // Cycle detection (Kahn): a non-empty graph that never reaches zero
        // indegree contains a cycle.
        if !nodes.is_empty() && errors.is_empty() {
            let mut queue: Vec<&str> = indegree
                .iter()
                .filter(|&(_, degree)| *degree == 0)
                .map(|(key, _)| *key)
                .collect();
            let mut visited = 0usize;
            while let Some(current) = queue.pop() {
                visited += 1;
                if let Some(nexts) = adjacency.get(current) {
                    for next in nexts {
                        if let Some(degree) = indegree.get_mut(*next) {
                            *degree = degree.saturating_sub(1);
                            if *degree == 0 {
                                queue.push(next);
                            }
                        }
                    }
                }
            }
            if visited < nodes.len() {
                errors.push(json!({
                    "code": "WORKFLOW_CYCLE",
                    "message": "workflow contains a cycle",
                }));
            }
        }
        if nodes.len() > 1 {
            for (key, _kind) in &nodes {
                if !has_incident.contains(key.as_str()) {
                    warnings.push(json!({
                        "code": "WORKFLOW_ISOLATED_NODE",
                        "message": format!("node {key} has no edges"),
                    }));
                }
            }
        }
        Ok(json!({
            "valid": errors.is_empty(),
            "errors": errors,
            "warnings": warnings,
        }))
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

/// Latest still-unpublished version id for an asset, if any. Exposed additively
/// on `role.list` / `role.get` (`$defs/Asset` is additionalProperties:true) so a
/// published definition with a pending `role.updateDraft` draft can be published
/// after a page refresh with zero contract/version increment and no in-memory
/// frontend state. `role_definitions.status` and `current_version_id` stay
/// pinned to the published version until `role.publish` advances them.
fn pending_draft_version_id(db: &Db, kind: AssetKind, asset_id: &str) -> Option<String> {
    let version_table = kind.version_table();
    let version_col = kind.version_id_column();
    let id_col = kind.id_column();
    db.with(|connection| {
        Ok(connection
            .query_row(
                &format!(
                    "SELECT {version_col} FROM {version_table} WHERE {id_col} = ?1 \
                     AND status = 'draft' ORDER BY version_no DESC LIMIT 1"
                ),
                [asset_id],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .unwrap_or(None))
    })
    .unwrap_or(None)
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

/// S2-A: both built-in signals are checked — the reserved id prefix and a
/// non-null `builtin_key` on any version of the role.
fn builtin_role(db: &Db, role_id: &str) -> Result<bool, DbError> {
    if role_id.starts_with("builtin:") {
        return Ok(true);
    }
    db.with(|connection| {
        match connection.query_row(
            "SELECT 1 FROM role_versions WHERE role_id = ?1 AND builtin_key IS NOT NULL LIMIT 1",
            [role_id],
            |row| row.get::<_, i64>(0),
        ) {
            Ok(_) => Ok(true),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(false),
            Err(error) => Err(DbError::sqlite(
                DbErrorCode::EventReadFailed,
                "built-in role guard",
                error,
            )),
        }
    })
}

/// S2-I: both built-in workflow signals are checked — the reserved id prefix
/// and a non-null `builtin_key` on any version of the workflow.
fn builtin_workflow(db: &Db, workflow_id: &str) -> Result<bool, DbError> {
    if workflow_id.starts_with("builtin:") {
        return Ok(true);
    }
    db.with(|connection| {
        match connection.query_row(
            "SELECT 1 FROM workflow_versions WHERE workflow_id = ?1 AND builtin_key IS NOT NULL LIMIT 1",
            [workflow_id],
            |row| row.get::<_, i64>(0),
        ) {
            Ok(_) => Ok(true),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(false),
            Err(error) => Err(DbError::sqlite(
                DbErrorCode::EventReadFailed,
                "built-in workflow guard",
                error,
            )),
        }
    })
}

#[derive(Clone)]
struct WorkflowNodeInput {
    node_key: String,
    title: String,
    node_type: String,
    required_role_version_id: Option<String>,
    instruction_template: String,
}

/// Contract 1.10.0 (S4-I additive): the real member list of one team version
/// for `team.get`'s `members` array. Every member carries its employee name,
/// priority / backup / enabled flags and its first role qualification (ordered
/// by `role_version_id`) joined to the role definition, so built-in members
/// expose their `job_key`. A member without any qualification gets null role
/// fields; all ten keys are always present.
fn team_members_view(db: &Db, team_version_id: &str) -> Result<Value, DbError> {
    let rows = db.with(|connection| {
        let mut statement = connection
            .prepare(
                "SELECT m.team_member_id, m.employee_id, p.display_name, m.priority, \
                 m.is_backup, m.enabled, q.role_version_id, rv.role_id, \
                 rv.builtin_key, rd.name \
                 FROM team_version_members m \
                 JOIN employee_profiles p ON p.employee_id = m.employee_id \
                 LEFT JOIN team_member_role_qualifications q \
                   ON q.team_member_id = m.team_member_id \
                  AND q.role_version_id = ( \
                    SELECT MIN(q2.role_version_id) \
                    FROM team_member_role_qualifications q2 \
                    WHERE q2.team_member_id = m.team_member_id) \
                 LEFT JOIN role_versions rv ON rv.role_version_id = q.role_version_id \
                 LEFT JOIN role_definitions rd ON rd.role_id = rv.role_id \
                 WHERE m.team_version_id = ?1 \
                 ORDER BY m.priority ASC, m.team_member_id ASC",
            )
            .map_err(|e| {
                DbError::sqlite(DbErrorCode::EventReadFailed, "prepare team members", e)
            })?;
        let mapped = statement
            .query_map([team_version_id], |row| {
                Ok(json!({
                    "team_member_id": row.get::<_, String>(0)?,
                    "employee_id": row.get::<_, String>(1)?,
                    "display_name": row.get::<_, String>(2)?,
                    "priority": row.get::<_, i64>(3)?,
                    "is_backup": row.get::<_, i64>(4)? != 0,
                    "enabled": row.get::<_, i64>(5)? != 0,
                    "role_version_id": row.get::<_, Option<String>>(6)?,
                    "role_id": row.get::<_, Option<String>>(7)?,
                    "job_key": row.get::<_, Option<String>>(8)?,
                    "role_name": row.get::<_, Option<String>>(9)?,
                }))
            })
            .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "query team members", e))?;
        let mut out = Vec::new();
        for row in mapped {
            out.push(row.map_err(|e| {
                DbError::sqlite(DbErrorCode::EventReadFailed, "read team member row", e)
            })?);
        }
        Ok::<Vec<Value>, DbError>(out)
    })?;
    Ok(Value::Array(rows))
}

/// S4-I additive (Asset is additionalProperties:true): `workflow.get` carries
/// the real nodes, edges, gates and gate_options of the workflow version and a
/// read-side role availability projection per node. A node whose
/// `required_role_version_id` is missing or whose role version / definition is
/// not published is `blocked` with a reason naming the exact role version id;
/// rebinding to an available published version makes it `ready` again
/// (TC-137.S06). All fields are derived from persisted rows only.
fn workflow_get_extras(db: &Db, version_id: &str) -> Result<Value, DbError> {
    let version_row = db.with(|connection| {
        connection
            .query_row(
                "SELECT definition_json, builtin_key FROM workflow_versions \
                 WHERE workflow_version_id = ?1",
                [version_id],
                |row| Ok((row.get::<_, String>(0)?, row.get::<_, Option<String>>(1)?)),
            )
            .optional()
            .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "read workflow version", e))
    })?;
    let (definition_json, builtin_key) = match version_row {
        Some((definition_json, builtin_key)) => (definition_json, builtin_key),
        None => (String::from("{}"), None),
    };
    let definition: Value = serde_json::from_str(&definition_json).unwrap_or_else(|_| json!({}));
    let gates = definition
        .get("gates")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let gate_options = definition
        .get("gate_options")
        .cloned()
        .unwrap_or_else(|| json!({}));

    let nodes = db.with(|connection| {
        let mut statement = connection
            .prepare(
                "SELECT n.node_key, n.title, n.node_type, n.required_role_version_id, \
                 n.instruction_template, rv.status, rd.status \
                 FROM workflow_nodes n \
                 LEFT JOIN role_versions rv ON rv.role_version_id = n.required_role_version_id \
                 LEFT JOIN role_definitions rd ON rd.role_id = rv.role_id \
                 WHERE n.workflow_version_id = ?1 ORDER BY n.rowid ASC",
            )
            .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "prepare workflow nodes", e))?;
        let mapped = statement
            .query_map([version_id], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, Option<String>>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, Option<String>>(5)?,
                    row.get::<_, Option<String>>(6)?,
                ))
            })
            .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "query workflow nodes", e))?;
        let mut out = Vec::new();
        for row in mapped {
            let (node_key, title, node_type, required, template, version_status, role_status) =
                row.map_err(|e| {
                    DbError::sqlite(DbErrorCode::EventReadFailed, "read workflow node", e)
                })?;
            let mut role_state = "unassigned";
            let mut role_block_reason: Option<String> = None;
            if let Some(role_version_id) = required.as_deref() {
                if !role_version_id.trim().is_empty() {
                    match (version_status.as_deref(), role_status.as_deref()) {
                        (Some("published"), Some("published")) => {
                            role_state = "ready";
                        }
                        (None, _) => {
                            role_state = "blocked";
                            role_block_reason = Some(format!(
                                "岗位版本不存在：{role_version_id}（节点所需岗位版本不可用）"
                            ));
                        }
                        (vs_opt, rs_opt) => {
                            role_state = "blocked";
                            role_block_reason = Some(format!(
                                "岗位版本不可用：{role_version_id}（version_status={}, role_status={}）",
                                vs_opt.unwrap_or("missing"),
                                rs_opt.unwrap_or("missing")
                            ));
                        }
                    }
                }
            }
            out.push(json!({
                "node_key": node_key,
                "title": title,
                "node_type": node_type,
                "required_role_version_id": required,
                "instruction_template": template,
                "role_state": role_state,
                "role_block_reason": role_block_reason,
            }));
        }
        Ok::<Vec<Value>, DbError>(out)
    })?;

    let edges = db.with(|connection| {
        let mut statement = connection
            .prepare(
                "SELECT from_node_key, to_node_key FROM workflow_edges \
                 WHERE workflow_version_id = ?1 ORDER BY rowid ASC",
            )
            .map_err(|e| {
                DbError::sqlite(DbErrorCode::EventReadFailed, "prepare workflow edges", e)
            })?;
        let mapped = statement
            .query_map([version_id], |row| {
                Ok(json!({
                    "from_node_key": row.get::<_, String>(0)?,
                    "to_node_key": row.get::<_, String>(1)?,
                }))
            })
            .map_err(|e| {
                DbError::sqlite(DbErrorCode::EventReadFailed, "query workflow edges", e)
            })?;
        let mut out = Vec::new();
        for row in mapped {
            out.push(row.map_err(|e| {
                DbError::sqlite(DbErrorCode::EventReadFailed, "read workflow edge", e)
            })?);
        }
        Ok::<Vec<Value>, DbError>(out)
    })?;

    Ok(json!({
        "builtin_key": builtin_key,
        "gates": gates,
        "gate_options": gate_options,
        "nodes": nodes,
        "edges": edges,
    }))
}

/// Read the status of one team version; a missing version is
/// `IPC_INVALID_ARGUMENT` "team version not found".
fn read_team_status(
    db: &Db,
    team_version_id: &str,
    correlation_id: &str,
) -> Result<String, DbCommandError> {
    let status = db
        .with(|connection| {
            connection
                .query_row(
                    "SELECT status FROM team_versions WHERE team_version_id = ?1",
                    [team_version_id],
                    |row| row.get::<_, String>(0),
                )
                .optional()
                .map_err(|error| {
                    DbError::sqlite(DbErrorCode::EventReadFailed, "read team version", error)
                })
        })
        .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
    match status {
        Some(status) => Ok(status),
        None => Err(invalid(correlation_id, "team version not found")),
    }
}

/// Resolve the employee bound to one member row of this exact team version;
/// a missing (or foreign-version) member is `IPC_INVALID_ARGUMENT`.
fn read_team_member_employee(
    db: &Db,
    team_version_id: &str,
    team_member_id: &str,
    correlation_id: &str,
) -> Result<String, DbCommandError> {
    let employee_id = db
        .with(|connection| {
            connection
                .query_row(
                    "SELECT employee_id FROM team_version_members \
                     WHERE team_member_id = ?1 AND team_version_id = ?2",
                    rusqlite::params![team_member_id, team_version_id],
                    |row| row.get::<_, String>(0),
                )
                .optional()
                .map_err(|error| {
                    DbError::sqlite(DbErrorCode::EventReadFailed, "read team member", error)
                })
        })
        .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
    match employee_id {
        Some(employee_id) => Ok(employee_id),
        None => Err(invalid(
            correlation_id,
            "team member not found in this team version",
        )),
    }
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
        // 10 built-in jobs are seeded by db.migrate; user roles follow them.
        assert_eq!(list["items"].as_array().unwrap().len(), 11);
        assert_eq!(list["items"][10]["asset_id"], role_id);
        // M2 D1: a draft still exposes its real version id so the publish
        // button can address it (current_version_id is null until publish).
        assert_eq!(list["items"][10]["version_id"], version_id);
        // Additive display name (Asset is additionalProperties:true).
        assert_eq!(list["items"][10]["name"], "Code Reviewer");
        let got = assets
            .get(
                AssetKind::Role,
                "cid-role-get",
                &json!({"id": role_id.clone()}),
            )
            .expect("role.get");
        assert_eq!(got["status"], "draft");
        assert_eq!(got["name"], "Code Reviewer");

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
    fn i2_t01_role_update_draft_isolates_published_version_and_is_idempotent() {
        let (_root, assets, db_path) = migrated_runtime("i2t01-role-draft");
        let key = format!("i2t01-role-{}", SEQ.fetch_add(1, Ordering::Relaxed));
        let created = create_role(&assets, &key, "Code Reviewer");
        let role_id = created["asset_id"].as_str().unwrap().to_string();
        let v1 = created["version_id"].as_str().unwrap().to_string();
        let publish_key = format!("i2t01-pub-{}", SEQ.fetch_add(1, Ordering::Relaxed));
        assets
            .publish(
                AssetKind::Role,
                "cid-role-publish",
                &json!({
                    "asset_id": role_id,
                    "draft_version_id": v1,
                    "idempotency_key": publish_key,
                }),
            )
            .expect("role.publish v1");

        let update_key = format!("i2t01-upd-{}", SEQ.fetch_add(1, Ordering::Relaxed));
        let params = json!({
            "role_id": role_id,
            "expected_version": 1,
            "draft": {"name": "Code Reviewer", "responsibility": "review Rust PRs", "skills": ["rust"]},
            "idempotency_key": update_key,
        });
        let updated = assets
            .update_role_draft("cid-role-update", &params)
            .expect("role.updateDraft");
        assert_eq!(updated["status"], "draft");
        assert_eq!(updated["version"], 2);
        let v2 = updated["version_id"].as_str().unwrap().to_string();
        assert_ne!(v2, v1);
        // Same key replay is byte-identical; same key with a different body conflicts.
        assert_eq!(
            assets
                .update_role_draft("cid-role-update-replay", &params)
                .expect("role.updateDraft replay"),
            updated
        );
        assert!(assets
            .update_role_draft(
                "cid-role-update-conflict",
                &json!({
                    "role_id": role_id,
                    "expected_version": 1,
                    "draft": {"name": "Changed"},
                    "idempotency_key": update_key,
                }),
            )
            .is_err());
        // Stale expected_version is a VERSION_CONFLICT, not a silent overwrite.
        let stale = assets.update_role_draft(
            "cid-role-update-stale",
            &json!({
                "role_id": role_id,
                "expected_version": 1,
                "draft": {"name": "Stale"},
                "idempotency_key": format!("i2t01-stale-{}", SEQ.fetch_add(1, Ordering::Relaxed)),
            }),
        );
        assert_eq!(stale.unwrap_err().code, "VERSION_CONFLICT");

        {
            let connection = rusqlite::Connection::open(&db_path).expect("open db");
            let current: String = connection
                .query_row(
                    "SELECT current_version_id FROM role_definitions WHERE role_id = ?1",
                    [&role_id],
                    |row| row.get(0),
                )
                .expect("read definition");
            assert_eq!(current, v1, "published current_version_id must stay pinned");
            let v1_status: String = connection
                .query_row(
                    "SELECT status FROM role_versions WHERE role_version_id = ?1",
                    [&v1],
                    |row| row.get(0),
                )
                .expect("read v1");
            assert_eq!(v1_status, "published");
            let v1_responsibility: String = connection
                .query_row(
                    "SELECT responsibility FROM role_versions WHERE role_version_id = ?1",
                    [&v1],
                    |row| row.get(0),
                )
                .expect("read v1 responsibility");
            assert_eq!(v1_responsibility, "review code");
            let v2_status: String = connection
                .query_row(
                    "SELECT status FROM role_versions WHERE role_version_id = ?1",
                    [&v2],
                    |row| row.get(0),
                )
                .expect("read v2");
            assert_eq!(v2_status, "draft");
            let v2_responsibility: String = connection
                .query_row(
                    "SELECT responsibility FROM role_versions WHERE role_version_id = ?1",
                    [&v2],
                    |row| row.get(0),
                )
                .expect("read v2 responsibility");
            assert_eq!(v2_responsibility, "review Rust PRs");
        }
        // Refresh-safe additive projection: `role.list` / `role.get` still report
        // status=published and version_id=v1, but carry the pending draft id so
        // the UI can recover the publish target after a page reload.
        let listed = assets
            .list(AssetKind::Role, "cid-role-list-draft", &json!({}))
            .expect("role.list after updateDraft");
        let row = listed["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|item| item["asset_id"] == role_id)
            .expect("updated role in list");
        assert_eq!(row["status"], "published");
        assert_eq!(row["version_id"], v1);
        assert_eq!(row["draft_version_id"], v2);
        let fetched = assets
            .get(
                AssetKind::Role,
                "cid-role-get-draft",
                &json!({"id": role_id.clone()}),
            )
            .expect("role.get after updateDraft");
        assert_eq!(fetched["status"], "published");
        assert_eq!(fetched["version_id"], v1);
        assert_eq!(fetched["draft_version_id"], v2);
        // Publishing the new draft advances the definition pointer explicitly.
        let pub2 = assets
            .publish(
                AssetKind::Role,
                "cid-role-publish-v2",
                &json!({
                    "asset_id": role_id,
                    "draft_version_id": v2,
                    "idempotency_key": format!("i2t01-pub2-{}", SEQ.fetch_add(1, Ordering::Relaxed)),
                }),
            )
            .expect("role.publish v2");
        assert_eq!(pub2["version"], 2);
        assert_eq!(pub2["status"], "published");
        let after_pub2 = assets
            .list(AssetKind::Role, "cid-role-list-pub2", &json!({}))
            .expect("role.list after publish v2");
        let row2 = after_pub2["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|item| item["asset_id"] == role_id)
            .expect("published role in list");
        assert_eq!(row2["version_id"], v2);
        assert_eq!(row2.get("draft_version_id"), None);

        // Built-in, unknown and undeclared-field requests are rejected.
        let builtin = assets.update_role_draft(
            "cid-role-update-builtin",
            &json!({
                "role_id": "builtin:product_manager",
                "expected_version": 1,
                "draft": {"name": "Tampered"},
                "idempotency_key": format!("i2t01-builtin-{}", SEQ.fetch_add(1, Ordering::Relaxed)),
            }),
        );
        assert!(builtin.is_err());
        assert_eq!(builtin.unwrap_err().code, "IPC_INVALID_ARGUMENT");
        let unknown = assets.update_role_draft(
            "cid-role-update-unknown",
            &json!({
                "role_id": "role-does-not-exist",
                "expected_version": 1,
                "draft": {"name": "Ghost"},
                "idempotency_key": format!("i2t01-unknown-{}", SEQ.fetch_add(1, Ordering::Relaxed)),
            }),
        );
        assert!(unknown.is_err());
        let undeclared = assets.update_role_draft(
            "cid-role-update-undeclared",
            &json!({
                "role_id": role_id,
                "expected_version": 2,
                "draft": {"employee_id": "employee-x"},
                "idempotency_key": format!("i2t01-undeclared-{}", SEQ.fetch_add(1, Ordering::Relaxed)),
            }),
        );
        assert!(undeclared.is_err());
    }

    #[test]
    fn i2_t01_workflow_update_draft_rejects_unpublished_required_role() {
        let (_root, assets, _db) = migrated_runtime("i2t01-wf-role");
        let key = format!("i2t01-wf-{}", SEQ.fetch_add(1, Ordering::Relaxed));
        let created = assets
            .create(
                AssetKind::Workflow,
                "cid-wf-create",
                &workflow_params(
                    &key,
                    json!([{"from_node_key": "plan", "to_node_key": "review"}]),
                ),
            )
            .expect("workflow.create");
        let workflow_id = created["asset_id"].as_str().unwrap().to_string();
        let err = assets
            .update_workflow_draft(
                "cid-wf-update-bad-role",
                &json!({
                    "workflow_id": workflow_id,
                    "expected_version": 1,
                    "draft": {"nodes": [{
                        "node_key": "plan", "title": "Plan work", "node_type": "agent_task",
                        "required_role_version_id": "role-v1-does-not-exist"
                    }]},
                    "idempotency_key": format!("i2t01-wf-bad-{}", SEQ.fetch_add(1, Ordering::Relaxed)),
                }),
            )
            .unwrap_err();
        assert_eq!(err.code, "IPC_INVALID_ARGUMENT");
        assert!(err.message.contains("not a published role version"));
        let ok = assets
            .update_workflow_draft(
                "cid-wf-update-good-role",
                &json!({
                    "workflow_id": workflow_id,
                    "expected_version": 1,
                    "draft": {"nodes": [
                        {"node_key": "plan", "title": "Plan work", "node_type": "agent_task",
                         "required_role_version_id": "builtin:product_manager:v1"},
                        {"node_key": "review", "title": "Review work", "node_type": "human_task"}
                    ]},
                    "idempotency_key": format!("i2t01-wf-good-{}", SEQ.fetch_add(1, Ordering::Relaxed)),
                }),
            )
            .expect("published built-in role version is accepted");
        assert_eq!(ok["version"], 2);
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

    fn workflow_params(key: &str, edges: Value) -> Value {
        json!({
            "name": "Minimal Delivery Flow",
            "description": "plan then review",
            "nodes": [
                {"node_key": "plan", "title": "Plan work", "node_type": "agent_task"},
                {"node_key": "review", "title": "Review work", "node_type": "human_task"}
            ],
            "edges": edges,
            "idempotency_key": key,
        })
    }

    #[test]
    fn m2_d3_workflow_create_persists_nodes_edges_and_validates() {
        let (_root, assets, db_path) = migrated_runtime("d3");
        let key = format!("d3-wf-{}", SEQ.fetch_add(1, Ordering::Relaxed));
        let created = assets
            .create(
                AssetKind::Workflow,
                "cid-wf-create",
                &workflow_params(
                    &key,
                    json!([{"from_node_key": "plan", "to_node_key": "review"}]),
                ),
            )
            .expect("workflow.create");
        assert_eq!(created["status"], "draft");
        assert_eq!(created["asset_type"], "workflow");
        let workflow_id = created["asset_id"].as_str().unwrap().to_string();
        let version_id = created["version_id"].as_str().unwrap().to_string();

        let connection = rusqlite::Connection::open(&db_path).expect("open db");
        let nodes: Vec<(String, String)> = {
            let mut stmt = connection
                .prepare(
                    "SELECT node_key, node_type FROM workflow_nodes WHERE workflow_version_id = ?1 \
                     ORDER BY node_key ASC",
                )
                .expect("prepare nodes");
            let rows = stmt
                .query_map([&version_id], |row| Ok((row.get(0)?, row.get(1)?)))
                .expect("query nodes");
            rows.map(|row| row.expect("node row")).collect()
        };
        assert_eq!(
            nodes,
            vec![
                ("plan".to_string(), "agent_task".to_string()),
                ("review".to_string(), "human_task".to_string())
            ]
        );
        let edges: Vec<(String, String)> = {
            let mut stmt = connection
                .prepare(
                    "SELECT from_node_key, to_node_key FROM workflow_edges \
                     WHERE workflow_version_id = ?1",
                )
                .expect("prepare edges");
            let rows = stmt
                .query_map([&version_id], |row| Ok((row.get(0)?, row.get(1)?)))
                .expect("query edges");
            rows.map(|row| row.expect("edge row")).collect()
        };
        assert_eq!(edges, vec![("plan".to_string(), "review".to_string())]);

        let valid = assets
            .validate_workflow("cid-wf-validate", &json!({"id": workflow_id}))
            .expect("workflow.validate");
        assert_eq!(valid["valid"], true);
        assert_eq!(valid["errors"].as_array().unwrap().len(), 0);

        let publish_key = format!("d3-wf-pub-{}", SEQ.fetch_add(1, Ordering::Relaxed));
        let published = assets
            .publish(
                AssetKind::Workflow,
                "cid-wf-publish",
                &json!({
                    "asset_id": workflow_id,
                    "draft_version_id": version_id,
                    "idempotency_key": publish_key,
                }),
            )
            .expect("workflow.publish");
        assert_eq!(published["status"], "published");
        let got = assets
            .get(
                AssetKind::Workflow,
                "cid-wf-get",
                &json!({"id": workflow_id}),
            )
            .expect("workflow.get");
        assert_eq!(got["status"], "published");
    }

    #[test]
    fn m2_d3_invalid_workflow_graphs_are_rejected() {
        let (_root, assets, _db) = migrated_runtime("d3-invalid");
        let seq = SEQ.fetch_add(1, Ordering::Relaxed);
        // Edge references an unknown node.
        assert!(assets
            .create(
                AssetKind::Workflow,
                "cid-wf-invalid",
                &workflow_params(
                    &format!("d3-bad-edge-{seq}"),
                    json!([{"from_node_key": "plan", "to_node_key": "missing"}]),
                ),
            )
            .is_err());
        // Self loop.
        assert!(assets
            .create(
                AssetKind::Workflow,
                "cid-wf-invalid",
                &workflow_params(
                    &format!("d3-self-{seq}"),
                    json!([{"from_node_key": "plan", "to_node_key": "plan"}]),
                ),
            )
            .is_err());
        // Duplicate edge.
        assert!(assets
            .create(
                AssetKind::Workflow,
                "cid-wf-invalid",
                &workflow_params(
                    &format!("d3-dup-edge-{seq}"),
                    json!([
                        {"from_node_key": "plan", "to_node_key": "review"},
                        {"from_node_key": "plan", "to_node_key": "review"}
                    ]),
                ),
            )
            .is_err());
        // Unknown node_type.
        assert!(assets
            .create(
                AssetKind::Workflow,
                "cid-wf-invalid",
                &json!({
                    "name": "Bad",
                    "nodes": [{"node_key": "plan", "title": "Plan", "node_type": "magic"}],
                    "edges": [],
                    "idempotency_key": format!("d3-bad-type-{seq}"),
                }),
            )
            .is_err());
        // Empty nodes.
        assert!(assets
            .create(
                AssetKind::Workflow,
                "cid-wf-invalid",
                &json!({
                    "name": "Bad",
                    "nodes": [],
                    "edges": [],
                    "idempotency_key": format!("d3-empty-{seq}"),
                }),
            )
            .is_err());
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

    #[test]
    fn s2_a_builtin_roles_are_read_only_and_do_not_squat_idempotency() {
        let (_root, assets, db_path) = migrated_runtime("s2a-builtin");
        let seq = SEQ.fetch_add(1, Ordering::Relaxed);
        let publish_key = format!("s2a-builtin-pub-{seq}");
        let rejected = assets
            .publish(
                AssetKind::Role,
                "cid-s2a-builtin",
                &json!({
                    "asset_id": "builtin:product_manager",
                    "draft_version_id": "builtin:product_manager:v1",
                    "idempotency_key": publish_key,
                }),
            )
            .expect_err("built-in role publish must be rejected");
        assert_eq!(rejected.code, "IPC_INVALID_ARGUMENT");
        assert!(rejected.message.contains("read-only"));

        // The refusal happened before begin_persistent: the scoped key is free.
        let scoped = scoped_idempotency_key(
            "role.publish",
            &target_scope_for_path(&db_path),
            &publish_key,
        );
        let connection = rusqlite::Connection::open(&db_path).expect("open db");
        let squat: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM command_idempotency WHERE idempotency_key = ?1",
                [scoped.as_str()],
                |row| row.get(0),
            )
            .expect("probe idempotency");
        assert_eq!(squat, 0, "rejected publish must not squat the key");

        // A user-created role can still publish with that very same key.
        let created = create_role(&assets, &format!("s2a-user-{seq}"), "Open Reviewer");
        let user_id = created["asset_id"].as_str().unwrap().to_string();
        let version_id = created["version_id"].as_str().unwrap().to_string();
        let published = assets
            .publish(
                AssetKind::Role,
                "cid-s2a-user",
                &json!({
                    "asset_id": user_id,
                    "draft_version_id": version_id,
                    "idempotency_key": publish_key,
                }),
            )
            .expect("user-created role publish must still work");
        assert_eq!(published["status"], "published");
        let occupied: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM command_idempotency WHERE idempotency_key = ?1",
                [scoped.as_str()],
                |row| row.get(0),
            )
            .expect("probe idempotency after user publish");
        assert_eq!(occupied, 1);

        // The second signal is enforced too: a non-null builtin_key rejects
        // even when the role id lacks the reserved prefix.
        let shadow_id = format!("role-shadow-{seq}");
        let shadow_version = format!("role-shadow-v1-{seq}");
        connection
            .execute(
                "INSERT INTO role_definitions (role_id, name, status, created_at, updated_at) \
                 VALUES (?1, 'Shadow', 'draft', '2026-12-22T00:00:00Z', '2026-12-22T00:00:00Z')",
                [shadow_id.as_str()],
            )
            .expect("insert shadow role definition");
        connection
            .execute(
                "INSERT INTO role_versions \
                 (role_version_id, role_id, version_no, status, created_at, builtin_key) \
                 VALUES (?1, ?2, 1, 'draft', '2026-12-22T00:00:00Z', 'shadow')",
                rusqlite::params![shadow_version, shadow_id],
            )
            .expect("insert shadow built-in version");
        let shadow_rejected = assets
            .publish(
                AssetKind::Role,
                "cid-s2a-shadow",
                &json!({
                    "asset_id": shadow_id,
                    "draft_version_id": shadow_version,
                    "idempotency_key": format!("s2a-shadow-{seq}"),
                }),
            )
            .expect_err("builtin_key-tagged role must be rejected");
        assert_eq!(shadow_rejected.code, "IPC_INVALID_ARGUMENT");
        assert!(shadow_rejected.message.contains("read-only"));
    }
}
