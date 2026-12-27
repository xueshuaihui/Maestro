//! V2.0 one-line launch runtime (execution.createPlan / execution.validatePlan).
//!
//! Both commands were already declared in contracts/commands.yaml (1.12.0) but
//! had no dispatch branch. This module implements the additive V2.0 path on top
//! of the 0007 `execution_plans` table, using the same idempotency + event
//! primitives as `work_items.rs`. No built-in execution engine and no fallback:
//! a plan is a draft suggestion; four-gate validation decides whether a Run may
//! be submitted at all.

use std::path::PathBuf;

use maestro_infrastructure::sqlite::{Db, DbConfig, DbError, DbErrorCode};
use rusqlite::OptionalExtension;
use serde_json::{json, Value};

use crate::db::{
    begin_persistent, finish_persistent, read_idempotency_row, request_hash,
    scoped_idempotency_key, target_scope_for_path, DbCommandError, STATE_COMPLETED,
};
use crate::runtime::{now_ms, rfc3339_from_ms};

const METHOD_CREATE: &str = "execution.createPlan";
const METHOD_VALIDATE: &str = "execution.validatePlan";

/// The four gate keys, in the frozen prototype order (`docs/04 §4`).
pub const GATE_KEYS: [&str; 4] = ["goal", "route", "crew", "env"];

/// One four-gate check, matching the additive `ValidationResult.checks` $def.
#[derive(Debug, Clone)]
pub struct LaunchCheck {
    pub k: &'static str,
    pub name: &'static str,
    pub ok: bool,
    pub detail: String,
}

impl LaunchCheck {
    pub fn to_json(&self) -> Value {
        json!({
            "k": self.k,
            "name": self.name,
            "ok": self.ok,
            "detail": self.detail,
        })
    }
}

/// Runtime access for V2.0 launch commands.
pub struct V2LaunchRuntime {
    db_path: PathBuf,
    instance_id: String,
}

#[derive(Debug, Clone)]
struct StoredPlan {
    execution_plan_id: String,
    work_item_revision_id: String,
    workflow_version_id: String,
    team_version_id: String,
    state: String,
    snapshot_hash: Option<String>,
    confidence: Option<String>,
    flow_key: Option<String>,
    title: Option<String>,
    acceptance_json: Option<String>,
    crew_mapping_json: Option<String>,
    tool_reasons_json: Option<String>,
    draft_json: Option<String>,
}

impl V2LaunchRuntime {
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

    /// `execution.createPlan`: persist a draft suggestion (no WorkItem / Run).
    pub fn create_plan(
        &self,
        correlation_id: &str,
        params: &Value,
    ) -> Result<Value, DbCommandError> {
        const ALLOWED: [&str; 14] = [
            "work_item_id",
            "work_item_revision_id",
            "workflow_version_id",
            "team_version_id",
            "executor_mappings",
            "idempotency_key",
            "raw_input",
            "title",
            "acceptance",
            "flow_key",
            "confidence",
            "crew_mapping",
            "tool_reasons",
            "draft_json",
        ];
        let object = params
            .as_object()
            .ok_or_else(|| invalid(correlation_id, "execution.createPlan requires an object"))?;
        if let Some(extra) = object.keys().find(|key| !ALLOWED.contains(&key.as_str())) {
            return Err(invalid(
                correlation_id,
                &format!("ExecutionPlanCreate has an undeclared field: {extra}"),
            ));
        }
        for key in [
            "work_item_id",
            "work_item_revision_id",
            "workflow_version_id",
            "team_version_id",
            "idempotency_key",
        ] {
            let value = required_str(object, key, correlation_id)?;
            if value.trim().is_empty() {
                return Err(invalid(correlation_id, &format!("{key} must not be empty")));
            }
        }
        let key = required_str(object, "idempotency_key", correlation_id)?;

        let Some(db) = self.open() else {
            return Err(self.unavailable(correlation_id));
        };
        let scope = target_scope_for_path(&self.db_path);
        let scoped = scoped_idempotency_key(METHOD_CREATE, &scope, key);
        let business = Value::Object(
            object
                .iter()
                .filter(|(k, _)| k.as_str() != "idempotency_key")
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
        );
        let hash = request_hash(business.clone());

        match read_idempotency_row(&db, &scoped) {
            Ok(Some(row)) => {
                if row.request_hash != hash {
                    return Err(DbCommandError::conflict(
                        "same idempotency_key was used with a different execution.createPlan request",
                        false,
                        correlation_id,
                    ));
                }
                if row.state == STATE_COMPLETED {
                    let Some(response) = row.response_json else {
                        return Err(DbCommandError::new(
                            "IPC_ERROR",
                            "completed execution.createPlan has no stored result",
                            true,
                            correlation_id,
                        ));
                    };
                    return serde_json::from_str(response.as_str()).map_err(|error| {
                        DbCommandError::new(
                            "IPC_ERROR",
                            format!("stored execution.createPlan result is unreadable: {error}"),
                            true,
                            correlation_id,
                        )
                    });
                }
            }
            Ok(None) => {}
            Err(error) => return Err(DbCommandError::from_db(error, correlation_id)),
        }

        // Every foreign key must reference a real row: no fabricated parents.
        let work_item_id = required_str(object, "work_item_id", correlation_id)?;
        let work_item_revision_id = required_str(object, "work_item_revision_id", correlation_id)?;
        let workflow_version_id = required_str(object, "workflow_version_id", correlation_id)?;
        let team_version_id = required_str(object, "team_version_id", correlation_id)?;
        let fk_ok = db
            .with(|connection| {
                let wi: Option<String> = connection
                    .query_row(
                        "SELECT work_item_id FROM work_items WHERE work_item_id = ?1",
                        rusqlite::params![work_item_id],
                        |row| row.get(0),
                    )
                    .optional()
                    .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "read work item", e))?;
                let wr: Option<String> = connection
                    .query_row(
                        "SELECT work_item_revision_id FROM work_item_revisions \
                         WHERE work_item_revision_id = ?1 AND work_item_id = ?2",
                        rusqlite::params![work_item_revision_id, work_item_id],
                        |row| row.get(0),
                    )
                    .optional()
                    .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "read revision", e))?;
                let wv: Option<String> = connection
                    .query_row(
                        "SELECT workflow_version_id FROM workflow_versions \
                         WHERE workflow_version_id = ?1",
                        rusqlite::params![workflow_version_id],
                        |row| row.get(0),
                    )
                    .optional()
                    .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "read workflow version", e))?;
                let tv: Option<String> = connection
                    .query_row(
                        "SELECT team_version_id FROM team_versions \
                         WHERE team_version_id = ?1",
                        rusqlite::params![team_version_id],
                        |row| row.get(0),
                    )
                    .optional()
                    .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "read team version", e))?;
                Ok(wi.is_some() && wr.is_some() && wv.is_some() && tv.is_some())
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        if !fk_ok {
            return Err(invalid(
                correlation_id,
                "execution.createPlan references a missing work item, revision, workflow version or team version",
            ));
        }

        if let Err(error) = begin_persistent(&db, &scoped, METHOD_CREATE, &hash) {
            return Err(DbCommandError::from_db(error, correlation_id));
        }
        let now = rfc3339_from_ms(now_ms());
        let salt = format!("{:016x}", now_ms() ^ hash_salt(&self.instance_id));
        let plan_id = format!("ep-{salt}");
        let confidence = optional_str(object, "confidence");
        let flow_key = optional_str(object, "flow_key");
        let title = optional_str(object, "title");
        let acceptance_json = object
            .get("acceptance")
            .map(|value| value.to_string())
            .or_else(|| Some("[]".to_string()));
        let crew_mapping_json = object.get("crew_mapping").map(|value| value.to_string());
        let tool_reasons_json = object.get("tool_reasons").map(|value| value.to_string());
        let draft_json = object.get("draft_json").map(|value| value.to_string());
        let snapshot_hash = Some(hash.clone());

        let stored = db
            .with_mut(|connection| {
                let tx = connection
                    .transaction()
                    .map_err(|e| DbError::sqlite(DbErrorCode::EventAppendFailed, "begin tx", e))?;
                tx.execute(
                    "INSERT INTO execution_plans (
                        execution_plan_id, work_item_id, work_item_revision_id,
                        workflow_version_id, team_version_id, state, snapshot_hash,
                        confidence, flow_key, title, acceptance_json,
                        crew_mapping_json, tool_reasons_json, draft_json,
                        created_at, updated_at
                     ) VALUES (?1,?2,?3,?4,?5,'draft',?6,?7,?8,?9,?10,?11,?12,?13,?14,?14)",
                    rusqlite::params![
                        plan_id,
                        work_item_id,
                        work_item_revision_id,
                        workflow_version_id,
                        team_version_id,
                        snapshot_hash,
                        confidence,
                        flow_key,
                        title,
                        acceptance_json,
                        crew_mapping_json,
                        tool_reasons_json,
                        draft_json,
                        now,
                    ],
                )
                .map_err(|e| DbError::sqlite(DbErrorCode::EventAppendFailed, "insert plan", e))?;
                tx.commit()
                    .map_err(|e| DbError::sqlite(DbErrorCode::EventAppendFailed, "commit tx", e))?;
                Ok(())
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        let _ = stored;

        let response = json!({
            "execution_plan_id": plan_id,
            "work_item_revision_id": work_item_revision_id,
            "workflow_version_id": workflow_version_id,
            "team_version_id": team_version_id,
            "state": "draft",
            "snapshot_hash": hash,
            "confidence": confidence,
            "flow_key": flow_key,
            "title": title,
            "acceptance": object.get("acceptance").cloned().unwrap_or_else(|| json!([])),
            "draft_json": draft_json,
        });
        finish_persistent(
            &db,
            &scoped,
            METHOD_CREATE,
            &hash,
            &response.to_string(),
            STATE_COMPLETED,
        )
        .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        Ok(response)
    }

    /// `execution.validatePlan`: four-gate validation of a stored plan.
    pub fn validate_plan(
        &self,
        correlation_id: &str,
        params: &Value,
    ) -> Result<Value, DbCommandError> {
        let object = params
            .as_object()
            .ok_or_else(|| invalid(correlation_id, "execution.validatePlan requires an object"))?;
        for key in object.keys() {
            if key != "id" {
                return Err(invalid(
                    correlation_id,
                    &format!("IdRequest has an undeclared field: {key}"),
                ));
            }
        }
        let id = required_str(object, "id", correlation_id)?;
        let Some(db) = self.open() else {
            return Err(self.unavailable(correlation_id));
        };
        let plan = db
            .with(|connection| {
                connection
                    .query_row(
                        "SELECT execution_plan_id, work_item_revision_id, workflow_version_id, \
                                team_version_id, state, snapshot_hash, confidence, flow_key, \
                                title, acceptance_json, crew_mapping_json, tool_reasons_json, \
                                draft_json \
                         FROM execution_plans WHERE execution_plan_id = ?1",
                        rusqlite::params![id],
                        |row| {
                            Ok(StoredPlan {
                                execution_plan_id: row.get(0)?,
                                work_item_revision_id: row.get(1)?,
                                workflow_version_id: row.get(2)?,
                                team_version_id: row.get(3)?,
                                state: row.get(4)?,
                                snapshot_hash: row.get(5)?,
                                confidence: row.get(6)?,
                                flow_key: row.get(7)?,
                                title: row.get(8)?,
                                acceptance_json: row.get(9)?,
                                crew_mapping_json: row.get(10)?,
                                tool_reasons_json: row.get(11)?,
                                draft_json: row.get(12)?,
                            })
                        },
                    )
                    .optional()
                    .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "read plan", e))
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        let Some(plan) = plan else {
            return Err(DbCommandError::new(
                "EXECUTION_PLAN_NOT_FOUND",
                "execution plan does not exist",
                true,
                correlation_id,
            ));
        };
        let checks = evaluate_checks(&plan);
        let ready = checks.iter().all(|check| check.ok);
        let errors = checks
            .iter()
            .filter(|check| !check.ok)
            .map(|check| json!({"k": check.k, "detail": check.detail}))
            .collect::<Vec<_>>();
        let _ = METHOD_VALIDATE;
        Ok(json!({
            "valid": ready,
            "ready": ready,
            "errors": errors,
            "warnings": [],
            "checks": checks.iter().map(LaunchCheck::to_json).collect::<Vec<_>>(),
        }))
    }
}

/// Four-gate evaluator. Subsequent V2.0 slices replace each check body with
/// the exact prototype predicate and wording (`docs/04 §4`).
fn evaluate_checks(plan: &StoredPlan) -> Vec<LaunchCheck> {
    let title = plan.title.clone().unwrap_or_default();
    let acc: Vec<String> = plan
        .acceptance_json
        .as_deref()
        .and_then(|text| serde_json::from_str(text).ok())
        .unwrap_or_default();
    let goal_detail = if title.trim().is_empty() {
        "还缺标题".to_string()
    } else if title.trim().len() < 6 {
        "标题太短，看不出交付物".to_string()
    } else if acc.len() < 2 {
        "验收不足 2 条".to_string()
    } else {
        format!("标题与 {} 条验收已就绪", acc.len())
    };
    let goal_ok = !title.trim().is_empty() && title.trim().len() >= 6 && acc.len() >= 2;
    let route_ok = plan
        .flow_key
        .as_deref()
        .map(|key| !key.is_empty())
        .unwrap_or(false);
    let crew_mapping: std::collections::HashMap<String, String> = plan
        .crew_mapping_json
        .as_deref()
        .and_then(|text| serde_json::from_str(text).ok())
        .unwrap_or_default();
    let crew_ok = !crew_mapping.is_empty();
    vec![
        LaunchCheck {
            k: "goal",
            name: "目标可执行",
            ok: goal_ok,
            detail: goal_detail,
        },
        LaunchCheck {
            k: "route",
            name: "路线可跑",
            ok: route_ok,
            detail: format!("路线 {} · 0 个节点", plan.flow_key.as_deref().unwrap_or("未确定")),
        },
        LaunchCheck {
            k: "crew",
            name: "人齐",
            ok: crew_ok,
            detail: format!("{} 人已匹配", crew_mapping.values().collect::<std::collections::HashSet<_>>().len()),
        },
        LaunchCheck {
            k: "env",
            name: "环境就绪",
            ok: false,
            detail: "执行器：0 个健康 / 共 0 个".to_string(),
        },
    ]
}

fn invalid(correlation_id: &str, detail: &str) -> DbCommandError {
    DbCommandError::new("INVALID_PARAMS", detail, true, correlation_id)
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

fn optional_str(object: &serde_json::Map<String, Value>, key: &str) -> Option<String> {
    object.get(key).and_then(Value::as_str).map(str::to_string)
}

fn hash_salt(instance_id: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    instance_id.hash(&mut hasher);
    hasher.finish()
}
