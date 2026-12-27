//! V2.0 one-line launch runtime (execution.createPlan / execution.validatePlan).
//!
//! Both commands were already declared in contracts/commands.yaml (1.12.0) but
//! had no dispatch branch. This module implements the additive V2.0 path on top
//! of the 0007 `execution_plans` table, using the same idempotency + event
//! primitives as `work_items.rs`. No built-in execution engine and no fallback:
//! a plan is a draft suggestion; four-gate validation decides whether a Run may
//! be submitted at all.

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

const METHOD_CREATE: &str = "execution.createPlan";
const METHOD_VALIDATE: &str = "execution.validatePlan";
const METHOD_CREATE_RUN: &str = "execution.createRun";
const METHOD_CANCEL_RUN: &str = "workflowRun.cancel";

/// `docs/04 §4` goal-gate fixed copy, shared verbatim with the front end.
const GOAL_MISSING_TITLE: &str = "还缺标题";
const GOAL_TITLE_TOO_SHORT: &str = "标题太短，看不出交付物";
const GOAL_NOT_ENOUGH_ACCEPTANCE: &str = "验收不足 2 条";
const EVENT_SOURCE: &str = "maestro-daemon";
const RUN_CREATED: &str = "workflow.run.created";
const RUN_STATE_CHANGED: &str = "workflow.run.state.changed";
const RUN_AGGREGATE: &str = "workflow_run";
/// `docs/04 §6` / `docs/10 §2A`: withdraw window after launch.
const WITHDRAW_WINDOW_MS: u64 = 10_000;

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

/// One node of a built-in flow's suggested 9/6/4/4 node table
/// (`prototype/maestro_v6_demo.html` FLOWS, docs/04 §3).
#[derive(Debug, Clone, Copy)]
pub struct FlowNodeSpec {
    pub id: &'static str,
    pub name: &'static str,
    pub roles: &'static [&'static str],
    pub kind: &'static str,
    pub local: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct FlowSpec {
    pub key: &'static str,
    pub name: &'static str,
    pub wf: &'static str,
    pub kw: &'static [&'static str],
    pub acc: &'static [&'static str],
    pub nodes: &'static [FlowNodeSpec],
}

/// Frozen A/B/C/D keyword tables, default acceptance and node rows.
pub const FLOWS: [FlowSpec; 4] = [
    FlowSpec {
        key: "A",
        name: "需求驱动",
        wf: "WF-001",
        kw: &[
            "需求", "功能", "页面", "上线", "对账", "结算", "模块", "改造", "接口", "版本", "研发",
            "开发", "导出", "差异",
        ],
        acc: &[
            "对账差异清单可导出",
            "5 万行以内 3 秒出结果",
            "有回归用例并通过",
        ],
        nodes: &[
            FlowNodeSpec {
                id: "N1",
                name: "需求准入",
                roles: &["pm"],
                kind: "agent",
                local: false,
            },
            FlowNodeSpec {
                id: "N2",
                name: "PRD 基线",
                roles: &["pm"],
                kind: "agent",
                local: false,
            },
            FlowNodeSpec {
                id: "N3",
                name: "技术方案与契约",
                roles: &["arch"],
                kind: "agent",
                local: false,
            },
            FlowNodeSpec {
                id: "N4",
                name: "前端实现与自测",
                roles: &["fe"],
                kind: "agent",
                local: true,
            },
            FlowNodeSpec {
                id: "N5",
                name: "后端实现与自测",
                roles: &["be"],
                kind: "agent",
                local: true,
            },
            FlowNodeSpec {
                id: "N6",
                name: "集成验证",
                roles: &["be"],
                kind: "agent",
                local: true,
            },
            FlowNodeSpec {
                id: "N7",
                name: "测试验收",
                roles: &["qa"],
                kind: "agent",
                local: false,
            },
            FlowNodeSpec {
                id: "N8",
                name: "发布审批",
                roles: &["pm"],
                kind: "approval",
                local: false,
            },
            FlowNodeSpec {
                id: "N9",
                name: "发布后验收与归档",
                roles: &["ops"],
                kind: "agent",
                local: false,
            },
        ],
    },
    FlowSpec {
        key: "B",
        name: "用例驱动",
        wf: "WF-002",
        kw: &["用例", "测试", "验收", "基线", "覆盖", "回归", "自动化"],
        acc: &[
            "用例基线与覆盖清单已冻结",
            "用例执行全部通过",
            "回归与证据已归档",
        ],
        nodes: &[
            FlowNodeSpec {
                id: "N1",
                name: "需求准入",
                roles: &["pm"],
                kind: "agent",
                local: false,
            },
            FlowNodeSpec {
                id: "N2",
                name: "用例基线",
                roles: &["qa"],
                kind: "agent",
                local: false,
            },
            FlowNodeSpec {
                id: "N3",
                name: "技术方案与契约",
                roles: &["arch"],
                kind: "agent",
                local: false,
            },
            FlowNodeSpec {
                id: "N4",
                name: "开发与自测",
                roles: &["fe", "be"],
                kind: "agent",
                local: true,
            },
            FlowNodeSpec {
                id: "N5",
                name: "用例执行与验收",
                roles: &["qa"],
                kind: "agent",
                local: false,
            },
            FlowNodeSpec {
                id: "N6",
                name: "发布审批",
                roles: &["pm"],
                kind: "approval",
                local: false,
            },
        ],
    },
    FlowSpec {
        key: "C",
        name: "问题驱动",
        wf: "WF-003",
        kw: &[
            "问题",
            "故障",
            "线上",
            "缺陷",
            "报错",
            "超时",
            "修复",
            "稳定性",
            "事故",
        ],
        acc: &[
            "问题根因已定位并留证",
            "修复方案经评审",
            "回归通过且无新增缺陷",
        ],
        nodes: &[
            FlowNodeSpec {
                id: "N1",
                name: "问题复现与定位",
                roles: &["be"],
                kind: "agent",
                local: false,
            },
            FlowNodeSpec {
                id: "N2",
                name: "修复实现",
                roles: &["be"],
                kind: "agent",
                local: true,
            },
            FlowNodeSpec {
                id: "N3",
                name: "回归验证",
                roles: &["qa"],
                kind: "agent",
                local: false,
            },
            FlowNodeSpec {
                id: "N4",
                name: "上线与观察",
                roles: &["pm"],
                kind: "agent",
                local: false,
            },
        ],
    },
    FlowSpec {
        key: "D",
        name: "合规与治理",
        wf: "WF-002",
        kw: &[
            "合规",
            "审计",
            "权限",
            "治理",
            "技术债",
            "安全",
            "规范",
            "整改",
        ],
        acc: &["整改清单与责任人对齐", "全部项通过复核", "留痕与证据归档"],
        nodes: &[
            FlowNodeSpec {
                id: "N1",
                name: "治理范围确认",
                roles: &["pm"],
                kind: "agent",
                local: false,
            },
            FlowNodeSpec {
                id: "N2",
                name: "独立复核",
                roles: &["review"],
                kind: "agent",
                local: false,
            },
            FlowNodeSpec {
                id: "N3",
                name: "整改实施",
                roles: &["be"],
                kind: "agent",
                local: true,
            },
            FlowNodeSpec {
                id: "N4",
                name: "验证与留痕",
                roles: &["qa"],
                kind: "agent",
                local: false,
            },
        ],
    },
];

pub fn flow_spec(key: &str) -> Option<&'static FlowSpec> {
    FLOWS.iter().find(|flow| flow.key == key)
}

/// V2.0 REQ-V2-07: knowledge candidate forecast `(peer, handoff)` per flow,
/// mirroring `FLOWS[key].forecast` in `prototype/maestro_v6_demo.html`.
pub fn candidate_forecast(flow_key: &str) -> (u32, u32) {
    match flow_key {
        "A" => (1, 1),
        "B" => (1, 0),
        "C" | "D" => (0, 1),
        _ => (0, 0),
    }
}

/// V2.0 REQ-V2-07: 会话预估 = active (non-skipped) agent nodes, one host
/// session each (prototype `activeAgentNodes(d).length`).
pub fn active_agent_count(draft: &Value) -> u32 {
    draft
        .get("nodes")
        .and_then(Value::as_array)
        .map(|nodes| {
            nodes
                .iter()
                .filter(|node| {
                    node.get("type").and_then(Value::as_str) == Some("agent")
                        && !node.get("skipped").and_then(Value::as_bool).unwrap_or(false)
                })
                .count() as u32
        })
        .unwrap_or(0)
}

/// V2.0 REQ-V2-07: `applicability_json` matches a flow when its `flows` (or
/// `applies`) array contains the flow key; anything else is not applicable.
pub fn knowledge_applies(applicability_json: &str, flow_key: &str) -> bool {
    let Ok(value) = serde_json::from_str::<Value>(applicability_json) else {
        return false;
    };
    let items = value
        .get("flows")
        .or_else(|| value.get("applies"))
        .and_then(Value::as_array);
    match items {
        Some(list) => list.iter().any(|item| item.as_str() == Some(flow_key)),
        None => false,
    }
}

/// Approved, active knowledge entries applicable to the flow at submit time,
/// in stable entry order (`created_at`, then entry id).
fn knowledge_brought_ids(db: &Db, flow_key: &str) -> Result<Vec<String>, DbError> {
    db.with(|connection| {
        let mut statement = connection
            .prepare(
                "SELECT e.knowledge_entry_id, e.applicability_json FROM knowledge_entries e \
                 WHERE e.state = 'active' AND EXISTS ( \
                   SELECT 1 FROM knowledge_versions v \
                   WHERE v.knowledge_entry_id = e.knowledge_entry_id AND v.state = 'approved' \
                 ) ORDER BY e.created_at ASC, e.knowledge_entry_id ASC",
            )
            .map_err(|error| {
                DbError::sqlite(
                    DbErrorCode::EventReadFailed,
                    "prepare knowledge brought",
                    error,
                )
            })?;
        let rows = statement
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(|error| {
                DbError::sqlite(
                    DbErrorCode::EventReadFailed,
                    "query knowledge brought",
                    error,
                )
            })?;
        let mut ids = Vec::new();
        for row in rows {
            let (id, applicability) = row.map_err(|error| {
                DbError::sqlite(DbErrorCode::EventReadFailed, "read knowledge brought", error)
            })?;
            if knowledge_applies(&applicability, flow_key) {
                ids.push(id);
            }
        }
        Ok(ids)
    })
}

/// Keyword ranking and confidence rule from `prototype/maestro_v6_demo.html`
/// `flowScore()` + `mkDraft()`. Flow switch keeps the keyword confidence
/// (matching `ACTIONS.wizFlow`, which deliberately does not copy `nd.conf`).
pub fn infer_flow_score(raw: &str) -> Vec<(&'static str, usize)> {
    let mut ranked: Vec<(&'static str, usize)> = FLOWS
        .iter()
        .map(|flow| {
            let score = flow.kw.iter().filter(|word| raw.contains(**word)).count();
            (flow.key, score)
        })
        .collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
    ranked
}

pub fn infer_draft(raw: &str, flow_override: Option<&str>) -> Value {
    let ranked = infer_flow_score(raw);
    let best = match flow_override.and_then(flow_spec) {
        Some(flow) => flow.key,
        None => {
            if ranked.first().map(|item| item.1).unwrap_or(0) > 0 {
                ranked[0].0
            } else {
                "A"
            }
        }
    };
    let second = ranked
        .iter()
        .find(|item| item.0 != best)
        .map(|item| item.1)
        .unwrap_or(0);
    let confidence = if ranked.first().map(|item| item.1).unwrap_or(0) <= 0 {
        "低"
    } else if ranked[0].1.saturating_sub(second) == 0 {
        "中"
    } else {
        "高"
    };
    let flow = flow_spec(best).unwrap_or(&FLOWS[0]);
    let first = raw
        .split(|ch| ch == '，' || ch == '。' || ch == '；' || ch == '\n')
        .next()
        .unwrap_or("");
    // Trim leading request verbs with the same semantics as prototype mkDraft().
    let stripped = ["帮我", "请", "我想", "我要", "需要", "麻烦"]
        .iter()
        .find_map(|prefix| first.strip_prefix(prefix).map(str::trim_start))
        .unwrap_or(first);
    let title: String = stripped.chars().take(30).collect();
    let nodes: Vec<Value> = flow
        .nodes
        .iter()
        .map(|node| {
            json!({
                "id": node.id,
                "name": node.name,
                "roles": node.roles,
                "type": node.kind,
                "local": node.local,
                "deps": [],
            })
        })
        .collect();
    json!({
        "raw": raw,
        "title": if title.is_empty() { raw.chars().take(30).collect::<String>() } else { title },
        "flowKey": flow.key,
        "flowName": flow.name,
        "wf": flow.wf,
        "conf": confidence,
        "cands": ranked.iter().take(2).map(|item| item.0).collect::<Vec<_>>(),
        "acc": flow.acc,
        "nodes": nodes,
    })
}

/// Map a prototype role key to the real role definition id in `role_definitions`.
fn role_definition_for(key: &str) -> Option<&'static str> {
    match key {
        "pm" | "review" => Some("builtin:product_manager"),
        "arch" | "be" => Some("builtin:backend_engineer"),
        "fe" => Some("builtin:frontend_engineer"),
        "qa" => Some("builtin:qa_engineer"),
        "ops" => Some("builtin:technical_support"),
        _ => None,
    }
}

struct TeamCandidate {
    employee_id: String,
    display_name: String,
    role_keys: Vec<&'static str>,
    priority: i64,
}

/// Compute node -> employee mapping from the real bound team, with load
/// balancing and no silent filling of empty roles (`docs/04 §3`).
pub fn compute_crew(
    db: &Db,
    team_version_id: &str,
    nodes: &[Value],
) -> Result<(Value, Value), DbError> {
    let members = db.with(|connection| {
        let mut statement = connection
            .prepare(
                "SELECT m.employee_id, e.display_name, q.role_id, m.priority \
                 FROM team_version_members m \
                 JOIN employee_profiles e ON e.employee_id = m.employee_id \
                 LEFT JOIN employee_role_qualifications q ON q.employee_id = m.employee_id \
                 WHERE m.team_version_id = ?1 AND m.enabled = 1 AND e.enabled = 1 \
                 ORDER BY m.priority ASC, m.employee_id ASC",
            )
            .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "prepare crew", e))?;
        let mut rows = statement
            .query(rusqlite::params![team_version_id])
            .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "query crew", e))?;
        let mut by_employee: std::collections::BTreeMap<String, TeamCandidate> =
            std::collections::BTreeMap::new();
        while let Some(row) = rows
            .next()
            .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "read crew", e))?
        {
            let employee_id: String = row
                .get(0)
                .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "crew id", e))?;
            let display_name: String = row
                .get(1)
                .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "crew name", e))?;
            let role_id: Option<String> = row
                .get(2)
                .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "crew role", e))?;
            let priority: i64 = row
                .get(3)
                .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "crew priority", e))?;
            let entry = by_employee
                .entry(employee_id.clone())
                .or_insert_with(|| TeamCandidate {
                    employee_id,
                    display_name,
                    role_keys: Vec::new(),
                    priority,
                });
            if let Some(role_id) = role_id {
                if let Some(key) = ["pm", "arch", "fe", "be", "qa", "review", "ops"]
                    .iter()
                    .copied()
                    .find(|key| role_definition_for(key) == Some(role_id.as_str()))
                {
                    if !entry.role_keys.contains(&key) {
                        entry.role_keys.push(key);
                    }
                }
            }
        }
        Ok(by_employee.into_values().collect::<Vec<_>>())
    })?;
    let mut load: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    let mut mapping = serde_json::Map::new();
    let mut names = serde_json::Map::new();
    for node in nodes {
        if node.get("type").and_then(Value::as_str) != Some("agent") {
            continue;
        }
        if node
            .get("skipped")
            .and_then(Value::as_bool)
            .unwrap_or(false)
        {
            continue;
        }
        let Some(node_id) = node.get("id").and_then(Value::as_str) else {
            continue;
        };
        let required: Vec<&str> = node
            .get("roles")
            .and_then(Value::as_array)
            .map(|roles| roles.iter().filter_map(Value::as_str).collect())
            .unwrap_or_default();
        let mut candidates: Vec<&TeamCandidate> = members
            .iter()
            .filter(|member| {
                member.role_keys.iter().any(|role| {
                    required.iter().any(|need| {
                        role == need || (role_definition_for(need) == role_definition_for(role))
                    })
                })
            })
            .collect();
        candidates.sort_by(|a, b| {
            load.get(&a.employee_id)
                .copied()
                .unwrap_or(0)
                .cmp(&load.get(&b.employee_id).copied().unwrap_or(0))
                .then_with(|| a.priority.cmp(&b.priority))
                .then_with(|| a.employee_id.cmp(&b.employee_id))
        });
        if let Some(chosen) = candidates.first() {
            mapping.insert(node_id.to_string(), json!(chosen.employee_id));
            names.insert(node_id.to_string(), json!(chosen.display_name));
            *load.entry(chosen.employee_id.clone()).or_insert(0) += 1;
        }
    }
    Ok((Value::Object(mapping), Value::Object(names)))
}

/// Display names for an explicit `crew_mapping` (`node_id -> employee_id`).
/// Nodes missing from the mapping get no display name, so the UI shows
/// `无匹配岗位` for exactly those nodes instead of the auto-assigned name.
fn crew_names_for(db: &Db, mapping: &Value) -> Result<Value, DbError> {
    let mut names = serde_json::Map::new();
    if let Some(map) = mapping.as_object() {
        for (node_id, employee) in map {
            let Some(employee_id) = employee.as_str() else {
                continue;
            };
            if employee_id.is_empty() {
                continue;
            }
            let display_name: Option<String> = db.with(|connection| {
                connection
                    .query_row(
                        "SELECT display_name FROM employee_profiles WHERE employee_id = ?1",
                        rusqlite::params![employee_id],
                        |row| row.get(0),
                    )
                    .optional()
                    .map_err(|e| {
                        DbError::sqlite(DbErrorCode::EventReadFailed, "crew display name", e)
                    })
            })?;
            if let Some(name) = display_name {
                names.insert(node_id.clone(), json!(name));
            }
        }
    }
    Ok(Value::Object(names))
}

/// Capability flags used by the automatic tool resolver (`docs/05 §3`).
#[derive(Debug, Clone, Copy, Default)]
pub struct CapFlags {
    pub files: bool,
    pub terminal: bool,
    pub resume: bool,
    pub ide: bool,
}

#[derive(Debug, Clone)]
pub struct CliCandidate {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub usable: bool,
    pub caps: CapFlags,
}

/// Result of resolving every node's executor tool at draft time.
pub struct ToolResolution {
    pub names: Value,
    pub reasons: Value,
    pub healthy: usize,
    pub total: usize,
    pub missing: usize,
}

/// A CLI snapshot may carry explicit capability flags; discovery-only snapshots
/// (e.g. `{"acp":true}`) conservatively assume file + terminal access and never
/// claim IDE context or session resume.
fn parse_caps(snapshot: &Value) -> CapFlags {
    let keys = ["files", "terminal", "resume", "ide"];
    if keys.iter().any(|key| snapshot.get(*key).is_some()) {
        CapFlags {
            files: snapshot
                .get("files")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            terminal: snapshot
                .get("terminal")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            resume: snapshot
                .get("resume")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            ide: snapshot
                .get("ide")
                .and_then(Value::as_bool)
                .unwrap_or(false),
        }
    } else {
        CapFlags {
            files: true,
            terminal: true,
            resume: false,
            ide: false,
        }
    }
}

/// Read enabled CLI installations in directory order (rowid ascending, stable
/// tie-break for equal scores, matching `EXECUTORS` order in the prototype).
pub fn load_cli_catalog(db: &Db) -> Result<Vec<CliCandidate>, DbError> {
    db.with(|connection| {
        let mut statement = connection
            .prepare(
                "SELECT installation_id, cli_kind, display_name, discovery_state, \
                        health_state, adapter_state, capability_snapshot_json \
                 FROM cli_installations WHERE enabled = 1 ORDER BY rowid ASC",
            )
            .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "prepare cli catalog", e))?;
        let mut rows = statement
            .query([])
            .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "query cli catalog", e))?;
        let mut out = Vec::new();
        while let Some(row) = rows
            .next()
            .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "read cli catalog", e))?
        {
            let id: String = row
                .get(0)
                .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "cli id", e))?;
            let kind: String = row
                .get(1)
                .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "cli kind", e))?;
            let name: String = row
                .get(2)
                .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "cli name", e))?;
            let discovery: String = row
                .get(3)
                .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "cli discovery", e))?;
            let health: String = row
                .get(4)
                .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "cli health", e))?;
            let adapter: String = row
                .get(5)
                .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "cli adapter", e))?;
            let snapshot_text: String = row
                .get(6)
                .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "cli caps", e))?;
            let snapshot: Value =
                serde_json::from_str(&snapshot_text).unwrap_or_else(|_| json!({}));
            let usable = discovery == "discovered" && health == "healthy" && adapter == "available";
            out.push(CliCandidate {
                id,
                name,
                kind,
                usable,
                caps: parse_caps(&snapshot),
            });
        }
        Ok(out)
    })
}

/// Fixed scoring weights from `docs/05 §3` (prototype `scoreFor`).
pub fn score_for(caps: &CapFlags, local: bool) -> i32 {
    if local {
        let ide = if caps.ide { 4 } else { 0 };
        let terminal = if caps.terminal { 2 } else { 0 };
        let resume = if caps.resume { 1 } else { 0 };
        let penalty = if caps.files { 0 } else { 3 };
        ide + terminal + resume - penalty
    } else {
        let files = if caps.files { 2 } else { 0 };
        let terminal = if caps.terminal { 1 } else { 0 };
        let resume = if caps.resume { 1 } else { 0 };
        files + terminal + resume
    }
}

/// Resolve every node to at most one healthy CLI with a one-line reason.
/// 0 healthy CLI → no node gets a tool and no fallback is synthesized.
pub fn resolve_tools(db: &Db, nodes: &[Value]) -> Result<ToolResolution, DbError> {
    let catalog = load_cli_catalog(db)?;
    let usable: Vec<&CliCandidate> = catalog
        .iter()
        .filter(|candidate| candidate.usable)
        .collect();
    let healthy = usable.len();
    let total = catalog.len();
    let mut names = serde_json::Map::new();
    let mut reasons = serde_json::Map::new();
    let mut missing = 0usize;
    for node in nodes {
        let Some(node_id) = node.get("id").and_then(Value::as_str) else {
            continue;
        };
        if node.get("type").and_then(Value::as_str) != Some("agent") {
            reasons.insert(node_id.to_string(), json!("人工节点 · 不分配执行工具"));
            continue;
        }
        if usable.is_empty() {
            missing += 1;
            reasons.insert(
                node_id.to_string(),
                json!("本机没有健康 CLI —— 开工会被阻断"),
            );
            continue;
        }
        let local = node.get("local").and_then(Value::as_bool).unwrap_or(false);
        let mut best: Option<(&CliCandidate, i32)> = None;
        for candidate in usable.iter().copied() {
            let score = score_for(&candidate.caps, local);
            if best
                .map(|(_, best_score)| score > best_score)
                .unwrap_or(true)
            {
                best = Some((candidate, score));
            }
        }
        if let Some((chosen, _)) = best {
            names.insert(node_id.to_string(), json!(chosen.name));
            let reason = if local {
                if chosen.caps.ide {
                    "实现节点 · 优先有本地 IDE 上下文（看得到未提交改动）"
                } else {
                    "实现类里没有带 IDE 上下文的健康 CLI，按能力取次优"
                }
            } else {
                "读写/测试类 · 任意健康 CLI（按文件读写与恢复能力排序）"
            };
            reasons.insert(node_id.to_string(), json!(reason));
        } else {
            missing += 1;
            reasons.insert(node_id.to_string(), json!("没有可用工具"));
        }
    }
    Ok(ToolResolution {
        names: Value::Object(names),
        reasons: Value::Object(reasons),
        healthy,
        total,
        missing,
    })
}

/// Runtime access for V2.0 launch commands.
/// Milliseconds for the second-precision `YYYY-MM-DDTHH:MM:SSZ` timestamps the
/// daemon writes (`rfc3339_from_ms`). The daemon ships no date crate, so this is
/// the inverse of `civil_from_days`.
fn rfc3339_to_ms(text: &str) -> Option<u64> {
    if text.len() != 20 || !text.ends_with('Z') {
        return None;
    }
    let year: i64 = text.get(0..4)?.parse().ok()?;
    let month: u32 = text.get(5..7)?.parse().ok()?;
    let day: u32 = text.get(8..10)?.parse().ok()?;
    let hour: u64 = text.get(11..13)?.parse().ok()?;
    let minute: u64 = text.get(14..16)?.parse().ok()?;
    let second: u64 = text.get(17..19)?.parse().ok()?;
    if !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
        || hour > 23
        || minute > 59
        || second > 60
    {
        return None;
    }
    let days = days_from_civil(year, month, day);
    if days < 0 {
        return None;
    }
    let seconds = days as u64 * 86_400 + hour * 3600 + minute * 60 + second;
    Some(seconds * 1000)
}

fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let year = year - if month <= 2 { 1 } else { 0 };
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let year_of_era = (year - era * 400) as u64;
    let month_index = if month > 2 { month - 3 } else { month + 9 } as u64;
    let day_of_year = (153 * month_index + 2) / 5 + day as u64 - 1;
    let day_of_era =
        year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era as i64 - 719_468
}

pub struct V2LaunchRuntime {
    db_path: PathBuf,
    instance_id: String,
}

#[derive(Debug, Clone)]
struct StoredPlan {
    execution_plan_id: String,
    work_item_id: String,
    project_id: String,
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

/// Load one `execution_plans` row joined to its Work Item (for `project_id`).
fn load_plan(db: &Db, id: &str) -> Result<Option<StoredPlan>, DbError> {
    db.with(|connection| {
        connection
            .query_row(
                "SELECT ep.execution_plan_id, ep.work_item_id, wi.project_id, \
                        ep.work_item_revision_id, ep.workflow_version_id, \
                        ep.team_version_id, ep.state, ep.snapshot_hash, ep.confidence, \
                        ep.flow_key, ep.title, ep.acceptance_json, ep.crew_mapping_json, \
                        ep.tool_reasons_json, ep.draft_json \
                 FROM execution_plans ep \
                 JOIN work_items wi ON wi.work_item_id = ep.work_item_id \
                 WHERE ep.execution_plan_id = ?1",
                rusqlite::params![id],
                |row| {
                    Ok(StoredPlan {
                        execution_plan_id: row.get(0)?,
                        work_item_id: row.get(1)?,
                        project_id: row.get(2)?,
                        work_item_revision_id: row.get(3)?,
                        workflow_version_id: row.get(4)?,
                        team_version_id: row.get(5)?,
                        state: row.get(6)?,
                        snapshot_hash: row.get(7)?,
                        confidence: row.get(8)?,
                        flow_key: row.get(9)?,
                        title: row.get(10)?,
                        acceptance_json: row.get(11)?,
                        crew_mapping_json: row.get(12)?,
                        tool_reasons_json: row.get(13)?,
                        draft_json: row.get(14)?,
                    })
                },
            )
            .optional()
            .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "read plan", e))
    })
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
                    .map_err(|e| {
                        DbError::sqlite(DbErrorCode::EventReadFailed, "read work item", e)
                    })?;
                let wr: Option<String> = connection
                    .query_row(
                        "SELECT work_item_revision_id FROM work_item_revisions \
                         WHERE work_item_revision_id = ?1 AND work_item_id = ?2",
                        rusqlite::params![work_item_revision_id, work_item_id],
                        |row| row.get(0),
                    )
                    .optional()
                    .map_err(|e| {
                        DbError::sqlite(DbErrorCode::EventReadFailed, "read revision", e)
                    })?;
                let wv: Option<String> = connection
                    .query_row(
                        "SELECT workflow_version_id FROM workflow_versions \
                         WHERE workflow_version_id = ?1",
                        rusqlite::params![workflow_version_id],
                        |row| row.get(0),
                    )
                    .optional()
                    .map_err(|e| {
                        DbError::sqlite(DbErrorCode::EventReadFailed, "read workflow version", e)
                    })?;
                let tv: Option<String> = connection
                    .query_row(
                        "SELECT team_version_id FROM team_versions \
                         WHERE team_version_id = ?1",
                        rusqlite::params![team_version_id],
                        |row| row.get(0),
                    )
                    .optional()
                    .map_err(|e| {
                        DbError::sqlite(DbErrorCode::EventReadFailed, "read team version", e)
                    })?;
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
        let raw_input = optional_str(object, "raw_input");
        let flow_override = optional_str(object, "flow_key").filter(|key| !key.is_empty());
        let inferred = raw_input
            .as_deref()
            .map(|raw| infer_draft(raw, flow_override.as_deref()));
        let confidence = optional_str(object, "confidence").or_else(|| {
            inferred
                .as_ref()
                .and_then(|draft| draft.get("conf").and_then(Value::as_str))
                .map(str::to_string)
        });
        let flow_key = flow_override
            .clone()
            .or_else(|| {
                inferred
                    .as_ref()
                    .and_then(|draft| draft.get("flowKey").and_then(Value::as_str))
                    .map(str::to_string)
            })
            .or_else(|| optional_str(object, "flow_key"));
        let title = optional_str(object, "title")
            .filter(|value| !value.trim().is_empty())
            .or_else(|| {
                inferred
                    .as_ref()
                    .and_then(|draft| draft.get("title").and_then(Value::as_str))
                    .map(str::to_string)
            });
        let acceptance = object.get("acceptance").cloned().unwrap_or_else(|| {
            inferred
                .as_ref()
                .and_then(|draft| draft.get("acc").cloned())
                .unwrap_or_else(|| json!([]))
        });
        let acceptance_json = Some(acceptance.to_string());
        let mut draft = inferred.unwrap_or_else(|| {
            object
                .get("draft_json")
                .and_then(|value| serde_json::from_str::<Value>(&value.to_string()).ok())
                .unwrap_or_else(|| json!({}))
        });
        apply_skipped_flags(&mut draft, object);
        let nodes = draft
            .get("nodes")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let (auto_crew, auto_names) = compute_crew(&db, &team_version_id, &nodes)
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        let explicit_mapping = object
            .get("crew_mapping")
            .cloned()
            .filter(|value| value.is_object());
        let crew_mapping = explicit_mapping.clone().unwrap_or(auto_crew);
        let crew_names = match &explicit_mapping {
            Some(mapping) => crew_names_for(&db, mapping)
                .map_err(|error| DbCommandError::from_db(error, correlation_id))?,
            None => auto_names,
        };
        let crew_mapping_json = Some(crew_mapping.to_string());
        let tool_resolution = resolve_tools(&db, &nodes)
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        let tool_reasons_json = Some(tool_resolution.reasons.to_string());
        if let Some(map) = draft.as_object_mut() {
            if let Some(title) = &title {
                map.insert("title".to_string(), json!(title));
            }
            map.insert("acc".to_string(), acceptance.clone());
            map.insert("flowKey".to_string(), json!(flow_key));
            if let Some(confidence) = &confidence {
                map.insert("conf".to_string(), json!(confidence));
            }
            map.insert("crew_mapping".to_string(), crew_mapping.clone());
            map.insert("crew_names".to_string(), crew_names);
            map.insert("tool_names".to_string(), tool_resolution.names.clone());
            map.insert("tool_reasons".to_string(), tool_resolution.reasons.clone());
            map.insert("env_healthy".to_string(), json!(tool_resolution.healthy));
            map.insert("env_total".to_string(), json!(tool_resolution.total));
        }
        let draft_json = Some(draft.to_string());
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
            "acceptance": acceptance,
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

    /// `execution.createRun`: the only launch submit entry.
    ///
    /// Re-evaluates all four gates against the stored plan (and live CLI /
    /// team state) before creating anything: a caller that bypasses the
    /// disabled UI button still gets rejected when any gate is red, and no
    /// `workflow_runs` row is written. Only an all-green plan creates a Run
    /// and flips `execution_plans.state` to `launched`.
    pub fn create_run(
        &self,
        correlation_id: &str,
        params: &Value,
    ) -> Result<Value, DbCommandError> {
        const ALLOWED: [&str; 3] = ["plan_id", "expected_revision", "idempotency_key"];
        let object = params
            .as_object()
            .ok_or_else(|| invalid(correlation_id, "execution.createRun requires an object"))?;
        if let Some(extra) = object.keys().find(|key| !ALLOWED.contains(&key.as_str())) {
            return Err(invalid(
                correlation_id,
                &format!("ExecutionRunCreate has an undeclared field: {extra}"),
            ));
        }
        let plan_id = required_str(object, "plan_id", correlation_id)?;
        let key = required_str(object, "idempotency_key", correlation_id)?;
        if plan_id.trim().is_empty() || key.trim().is_empty() {
            return Err(invalid(
                correlation_id,
                "plan_id and idempotency_key must not be empty",
            ));
        }
        let expected_revision = object
            .get("expected_revision")
            .and_then(Value::as_i64)
            .ok_or_else(|| invalid(correlation_id, "expected_revision must be an integer"))?;
        if expected_revision < 1 {
            return Err(invalid(
                correlation_id,
                "expected_revision must be a positive integer",
            ));
        }

        let Some(db) = self.open() else {
            return Err(self.unavailable(correlation_id));
        };
        let scope = target_scope_for_path(&self.db_path);
        let scoped = scoped_idempotency_key(METHOD_CREATE_RUN, &scope, key);
        let business = json!({
            "plan_id": plan_id,
            "expected_revision": expected_revision,
        });
        let hash = request_hash(business);

        match read_idempotency_row(&db, &scoped) {
            Ok(Some(row)) => {
                if row.request_hash != hash {
                    return Err(DbCommandError::conflict(
                        "same idempotency_key was used with a different execution.createRun request",
                        false,
                        correlation_id,
                    ));
                }
                if row.state == STATE_COMPLETED {
                    let Some(response) = row.response_json else {
                        return Err(DbCommandError::new(
                            "IPC_ERROR",
                            "completed execution.createRun has no stored result",
                            true,
                            correlation_id,
                        ));
                    };
                    return serde_json::from_str(response.as_str()).map_err(|error| {
                        DbCommandError::new(
                            "IPC_ERROR",
                            format!("stored execution.createRun result is unreadable: {error}"),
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
            }
            Ok(None) => {}
            Err(error) => return Err(DbCommandError::from_db(error, correlation_id)),
        }

        let plan = load_plan(&db, plan_id)
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        let Some(plan) = plan else {
            return Err(DbCommandError::new(
                "EXECUTION_PLAN_NOT_FOUND",
                "execution plan does not exist",
                true,
                correlation_id,
            ));
        };

        // Secondary four-gate validation: never trust the UI's disabled flag.
        let checks = evaluate_checks(&db, &plan);
        let red_names: Vec<&str> = checks
            .iter()
            .filter(|check| !check.ok)
            .map(|check| check.name)
            .collect();
        if !red_names.is_empty() {
            return Err(DbCommandError::new(
                "IPC_INVALID_ARGUMENT",
                format!("四检未全绿：{}", red_names.join("、")),
                false,
                correlation_id,
            ));
        }
        if plan.state == "launched" {
            return Err(DbCommandError::new(
                "IPC_INVALID_ARGUMENT",
                "本次草案已经开工过；撤回或刷新后可重来",
                false,
                correlation_id,
            ));
        }

        // The workflow_runs insert trigger requires the exact workflow/team
        // snapshot recorded on the work item revision; use that snapshot
        // rather than the plan row's copy.
        let revision_snapshot = db
            .with(|connection| {
                connection
                    .query_row(
                        "SELECT work_item_id, workflow_version_id, team_version_id \
                         FROM work_item_revisions WHERE work_item_revision_id = ?1",
                        rusqlite::params![plan.work_item_revision_id],
                        |row| {
                            Ok((
                                row.get::<_, String>(0)?,
                                row.get::<_, String>(1)?,
                                row.get::<_, String>(2)?,
                            ))
                        },
                    )
                    .optional()
                    .map_err(|e| {
                        DbError::sqlite(DbErrorCode::EventReadFailed, "read revision snapshot", e)
                    })
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        let Some((revision_work_item_id, run_workflow_version_id, run_team_version_id)) =
            revision_snapshot
        else {
            return Err(DbCommandError::new(
                "IPC_INVALID_ARGUMENT",
                format!(
                    "work item revision {} does not exist",
                    plan.work_item_revision_id
                ),
                false,
                correlation_id,
            ));
        };
        if revision_work_item_id != plan.work_item_id {
            return Err(DbCommandError::new(
                "IPC_INVALID_ARGUMENT",
                "work item revision does not belong to this plan's work item",
                false,
                correlation_id,
            ));
        }

        let work_item_id = plan.work_item_id.clone();
        let current_revision = db
            .with(|connection| {
                connection
                    .query_row(
                        "SELECT current_revision_no FROM work_items WHERE work_item_id = ?1",
                        rusqlite::params![work_item_id],
                        |row| row.get::<_, i64>(0),
                    )
                    .optional()
                    .map_err(|e| {
                        DbError::sqlite(DbErrorCode::EventReadFailed, "read work item revision", e)
                    })
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        if current_revision != Some(expected_revision) {
            return Err(DbCommandError::new(
                "IPC_INVALID_ARGUMENT",
                format!(
                    "expected_revision {expected_revision} does not match current work item revision {}",
                    current_revision
                        .map(|value| value.to_string())
                        .unwrap_or_else(|| "missing".to_string())
                ),
                true,
                correlation_id,
            ));
        }

        if let Err(error) = begin_persistent(&db, &scoped, METHOD_CREATE_RUN, &hash) {
            return Err(DbCommandError::from_db(error, correlation_id));
        }
        let stamp_ms = now_ms();
        let now = rfc3339_from_ms(stamp_ms);
        let salt = format!("{:016x}", stamp_ms ^ hash_salt(&self.instance_id));

        // V2.0 REQ-V2-07 一次提交：the five-field receipt snapshot is frozen
        // together with the Run (revision snapshot + event payload), not
        // recomputed later from mutable state.
        let draft_value: Value = plan
            .draft_json
            .as_deref()
            .and_then(|text| serde_json::from_str(text).ok())
            .unwrap_or_else(|| json!({}));
        let run_flow_key = plan
            .flow_key
            .clone()
            .filter(|key| !key.is_empty())
            .or_else(|| {
                draft_value
                    .get("flowKey")
                    .and_then(Value::as_str)
                    .map(str::to_string)
            })
            .unwrap_or_default();
        let sessions_est = active_agent_count(&draft_value);
        let (peer_forecast, handoff_forecast) = candidate_forecast(&run_flow_key);
        let candidates_est = peer_forecast + handoff_forecast;
        let knowledge_brought = knowledge_brought_ids(&db, &run_flow_key)
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        let final_title = plan.title.clone().unwrap_or_default();
        let acceptance_snapshot = plan
            .acceptance_json
            .clone()
            .unwrap_or_else(|| "[]".to_string());
        let crew_mapping_snapshot = plan
            .crew_mapping_json
            .as_deref()
            .and_then(|text| serde_json::from_str::<Value>(text).ok())
            .or_else(|| draft_value.get("crew_mapping").cloned())
            .unwrap_or_else(|| json!({}));
        let crew_names_snapshot = draft_value
            .get("crew_names")
            .cloned()
            .unwrap_or_else(|| json!({}));
        let tool_names_snapshot = draft_value
            .get("tool_names")
            .cloned()
            .unwrap_or_else(|| json!({}));
        let tool_reasons_snapshot = plan
            .tool_reasons_json
            .as_deref()
            .and_then(|text| serde_json::from_str::<Value>(text).ok())
            .or_else(|| draft_value.get("tool_reasons").cloned())
            .unwrap_or_else(|| json!({}));
        let flow_name_snapshot = draft_value.get("flowName").cloned().unwrap_or(Value::Null);
        let wf_snapshot = draft_value.get("wf").cloned().unwrap_or(Value::Null);
        let nodes_snapshot = draft_value
            .get("nodes")
            .cloned()
            .unwrap_or_else(|| json!([]));
        let executor_plan_snapshot = json!({
            "flow_key": run_flow_key.clone(),
            "flow_name": flow_name_snapshot.clone(),
            "wf": wf_snapshot.clone(),
            "crew_mapping": crew_mapping_snapshot.clone(),
            "crew_names": crew_names_snapshot.clone(),
            "tool_names": tool_names_snapshot,
            "tool_reasons": tool_reasons_snapshot,
            "sessions_est": sessions_est,
            "candidates_est": candidates_est,
            "knowledge_brought": knowledge_brought.clone(),
        })
        .to_string();
        let workflow_snapshot = json!({
            "flow_key": run_flow_key,
            "flow_name": flow_name_snapshot,
            "wf": wf_snapshot,
            "nodes": nodes_snapshot,
        })
        .to_string();
        let team_snapshot = json!({
            "crew_mapping": crew_mapping_snapshot,
            "crew_names": crew_names_snapshot,
        })
        .to_string();

        let written = db.with_mut(|connection| {
            let tx = connection
                .transaction()
                .map_err(|e| DbError::sqlite(DbErrorCode::EventAppendFailed, "begin run tx", e))?;
            let run_no: i64 = tx
                .query_row(
                    "SELECT COALESCE(MAX(run_no), 0) + 1 FROM workflow_runs WHERE work_item_id = ?1",
                    rusqlite::params![work_item_id],
                    |row| row.get(0),
                )
                .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "query run_no", e))?;
            let workflow_run_id = format!("run-v2-{salt}-{run_no}");
            let stream_id = format!("workflow-run:{workflow_run_id}");
            tx.execute(
                "INSERT INTO workflow_runs \
                 (workflow_run_id, work_item_id, work_item_revision_id, workflow_version_id, \
                  team_version_id, state, run_no, created_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, 'created', ?6, ?7)",
                rusqlite::params![
                    workflow_run_id,
                    work_item_id,
                    plan.work_item_revision_id,
                    run_workflow_version_id,
                    run_team_version_id,
                    run_no,
                    now.as_str(),
                ],
            )
            .map_err(|e| DbError::sqlite(DbErrorCode::EventAppendFailed, "insert workflow_run", e))?;
            tx.execute(
                "INSERT INTO execution_streams \
                 (stream_id, project_id, stream_type, stream_key, work_item_id, workflow_run_id, \
                  next_seq, created_at, updated_at) \
                 VALUES (?1, ?2, 'workflow_run', ?1, ?3, ?4, 1, ?5, ?5)",
                rusqlite::params![
                    stream_id,
                    plan.project_id,
                    work_item_id,
                    workflow_run_id,
                    now.as_str(),
                ],
            )
            .map_err(|e| {
                DbError::sqlite(DbErrorCode::EventAppendFailed, "insert execution_stream", e)
            })?;
            tx.execute(
                "UPDATE execution_plans SET state = 'launched', updated_at = ?2 \
                 WHERE execution_plan_id = ?1",
                rusqlite::params![plan.execution_plan_id, now.as_str()],
            )
            .map_err(|e| DbError::sqlite(DbErrorCode::EventAppendFailed, "mark plan launched", e))?;
            // V2.0 REQ-V2-07 一次提交：同一事务固化需求（标题/验收）、方案
            // （流程/团队/映射）与执行器计划快照到 WorkItem + WorkItemRevision。
            tx.execute(
                "UPDATE work_items SET title = ?2, updated_at = ?3 WHERE work_item_id = ?1",
                rusqlite::params![work_item_id, final_title.as_str(), now.as_str()],
            )
            .map_err(|e| {
                DbError::sqlite(DbErrorCode::EventAppendFailed, "finalize work item title", e)
            })?;
            tx.execute(
                "UPDATE work_item_revisions SET title = ?2, acceptance_criteria_json = ?3, \
                 executor_plan_json = ?4, workflow_snapshot_json = ?5, team_snapshot_json = ?6 \
                 WHERE work_item_revision_id = ?1",
                rusqlite::params![
                    plan.work_item_revision_id,
                    final_title.as_str(),
                    acceptance_snapshot.as_str(),
                    executor_plan_snapshot.as_str(),
                    workflow_snapshot.as_str(),
                    team_snapshot.as_str(),
                ],
            )
            .map_err(|e| {
                DbError::sqlite(
                    DbErrorCode::EventAppendFailed,
                    "finalize revision snapshot",
                    e,
                )
            })?;
            tx.commit()
                .map_err(|e| DbError::sqlite(DbErrorCode::EventAppendFailed, "commit run tx", e))?;
            Ok::<(String, String, i64), DbError>((workflow_run_id, stream_id, run_no))
        });
        let (workflow_run_id, _stream_id, run_no) = match written {
            Ok(values) => values,
            Err(error) => {
                let command_error = DbCommandError::from_db(error, correlation_id);
                let failure = json!({
                    "code": command_error.code,
                    "message": command_error.message,
                    "retryable": command_error.retryable,
                })
                .to_string();
                let _ = finish_persistent(
                    &db,
                    &scoped,
                    METHOD_CREATE_RUN,
                    &hash,
                    &failure,
                    STATE_FAILED,
                );
                return Err(command_error);
            }
        };

        let event = NewEvent {
            event_type: RUN_CREATED.to_string(),
            aggregate_type: RUN_AGGREGATE.to_string(),
            aggregate_id: workflow_run_id.clone(),
            source: EVENT_SOURCE.to_string(),
            correlation_id: Some(correlation_id.to_string()),
            causation_id: None,
            payload_json: json!({
                "workflow_run_id": workflow_run_id,
                "work_item_id": work_item_id,
                "sessions_est": sessions_est,
                "candidates_est": candidates_est,
                "knowledge_brought": knowledge_brought,
            })
            .to_string(),
            occurred_at: now.clone(),
            recorded_at: now,
            canonical_preimage: rule::canonical_preimage(
                RUN_CREATED,
                RUN_AGGREGATE,
                &workflow_run_id,
                None,
                "created",
            ),
        };
        if let Err(error) = EventRepository::new(&db).append(&event) {
            let command_error = DbCommandError::from_db(error, correlation_id);
            let failure = json!({
                "code": command_error.code,
                "message": command_error.message,
                "retryable": command_error.retryable,
            })
            .to_string();
            let _ = finish_persistent(
                &db,
                &scoped,
                METHOD_CREATE_RUN,
                &hash,
                &failure,
                STATE_FAILED,
            );
            return Err(command_error);
        }

        let response = json!({
            "workflow_run_id": workflow_run_id,
            "work_item_id": work_item_id,
            "state": "created",
            "run_no": run_no,
            "sessions_est": sessions_est,
            "candidates_est": candidates_est,
            "knowledge_brought": knowledge_brought,
        });
        finish_persistent(
            &db,
            &scoped,
            METHOD_CREATE_RUN,
            &hash,
            &response.to_string(),
            STATE_COMPLETED,
        )
        .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        Ok(response)
    }

    /// `workflowRun.cancel` (V2.0 REQ-V2-08): withdraw a just-launched Run inside
    /// the 10 s window. The effective elapsed is `max(wall-clock since
    /// created_at, client elapsed_ms)`; anything above 10000 ms is rejected with
    /// `WITHDRAW_WINDOW_EXPIRED` and the prototype copy. Inside the window one
    /// transaction flips the Run to `cancelled` (+ `ended_at`) and returns the
    /// launched plan to `draft` so the untouched draft can be launched again
    /// (new Run, `run_no + 1`); `workflow.run.state.changed` records the trace.
    pub fn cancel_run(
        &self,
        correlation_id: &str,
        params: &Value,
    ) -> Result<Value, DbCommandError> {
        const ALLOWED: [&str; 4] =
            ["workflow_run_id", "reason", "idempotency_key", "elapsed_ms"];
        let object = params
            .as_object()
            .ok_or_else(|| invalid(correlation_id, "workflowRun.cancel requires an object"))?;
        if let Some(extra) = object.keys().find(|key| !ALLOWED.contains(&key.as_str())) {
            return Err(invalid(
                correlation_id,
                &format!("WorkflowRunCancelRequest has an undeclared field: {extra}"),
            ));
        }
        let workflow_run_id = required_str(object, "workflow_run_id", correlation_id)?;
        let reason = required_str(object, "reason", correlation_id)?;
        let key = required_str(object, "idempotency_key", correlation_id)?;
        if workflow_run_id.trim().is_empty() || reason.trim().is_empty() || key.trim().is_empty() {
            return Err(invalid(
                correlation_id,
                "workflow_run_id, reason and idempotency_key must not be empty",
            ));
        }
        let client_elapsed_ms: Option<i64> = match object.get("elapsed_ms") {
            None => None,
            Some(value) => {
                let ms = value
                    .as_i64()
                    .ok_or_else(|| invalid(correlation_id, "elapsed_ms must be an integer"))?;
                if ms < 0 {
                    return Err(invalid(correlation_id, "elapsed_ms must be >= 0"));
                }
                Some(ms)
            }
        };

        let Some(db) = self.open() else {
            return Err(self.unavailable(correlation_id));
        };
        let scope = target_scope_for_path(&self.db_path);
        let scoped = scoped_idempotency_key(METHOD_CANCEL_RUN, &scope, key);
        let business = json!({
            "workflow_run_id": workflow_run_id,
            "reason": reason,
            "elapsed_ms": client_elapsed_ms,
        });
        let hash = request_hash(business);

        match read_idempotency_row(&db, &scoped) {
            Ok(Some(row)) => {
                if row.request_hash != hash {
                    return Err(DbCommandError::conflict(
                        "same idempotency_key was used with a different workflowRun.cancel request",
                        false,
                        correlation_id,
                    ));
                }
                if row.state == STATE_COMPLETED {
                    let Some(response) = row.response_json else {
                        return Err(DbCommandError::new(
                            "IPC_ERROR",
                            "completed workflowRun.cancel has no stored result",
                            true,
                            correlation_id,
                        ));
                    };
                    return serde_json::from_str(response.as_str()).map_err(|error| {
                        DbCommandError::new(
                            "IPC_ERROR",
                            format!("stored workflowRun.cancel result is unreadable: {error}"),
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
            }
            Ok(None) => {}
            Err(error) => return Err(DbCommandError::from_db(error, correlation_id)),
        }

        let run_row: Option<(String, String, i64, String, String)> = db
            .with(|connection| {
                connection
                    .query_row(
                        "SELECT state, created_at, run_no, work_item_id, work_item_revision_id \
                         FROM workflow_runs WHERE workflow_run_id = ?1",
                        rusqlite::params![workflow_run_id],
                        |row| {
                            Ok((
                                row.get::<_, String>(0)?,
                                row.get::<_, String>(1)?,
                                row.get::<_, i64>(2)?,
                                row.get::<_, String>(3)?,
                                row.get::<_, String>(4)?,
                            ))
                        },
                    )
                    .optional()
                    .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "read run", e))
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        let Some((state, created_at, run_no, work_item_id, work_item_revision_id)) = run_row else {
            return Err(DbCommandError::new(
                "WORKFLOW_RUN_NOT_FOUND",
                "workflow run does not exist",
                false,
                correlation_id,
            ));
        };
        if state != "created" && state != "cancelled" {
            return Err(DbCommandError::new(
                "IPC_INVALID_ARGUMENT",
                format!("Run 当前状态为 {state}，不能撤回"),
                false,
                correlation_id,
            ));
        }

        let stamp_ms = now_ms();
        let created_ms = rfc3339_to_ms(&created_at).unwrap_or(stamp_ms);
        let wall_ms = stamp_ms.saturating_sub(created_ms);
        let effective_ms = wall_ms.max(client_elapsed_ms.unwrap_or(0) as u64);
        let run_label = format!("RUN-{run_no:03}");
        let elapsed_seconds = effective_ms as f64 / 1000.0;

        if state == "created" && effective_ms > WITHDRAW_WINDOW_MS {
            return Err(DbCommandError::new(
                "WITHDRAW_WINDOW_EXPIRED",
                format!(
                    "撤回失败：已过 {elapsed_seconds:.1} s（>10 s 窗口），只能走「取消 Run」"
                ),
                false,
                correlation_id,
            ));
        }

        if let Err(error) = begin_persistent(&db, &scoped, METHOD_CANCEL_RUN, &hash) {
            return Err(DbCommandError::from_db(error, correlation_id));
        }
        let now = rfc3339_from_ms(stamp_ms);

        if state == "created" {
            let written = db.with_mut(|connection| {
                let tx = connection.transaction().map_err(|e| {
                    DbError::sqlite(DbErrorCode::EventAppendFailed, "begin withdraw tx", e)
                })?;
                tx.execute(
                    "UPDATE workflow_runs SET state = 'cancelled', ended_at = ?2 \
                     WHERE workflow_run_id = ?1 AND state = 'created'",
                    rusqlite::params![workflow_run_id, now.as_str()],
                )
                .map_err(|e| {
                    DbError::sqlite(DbErrorCode::EventAppendFailed, "cancel workflow_run", e)
                })?;
                tx.execute(
                    "UPDATE execution_plans SET state = 'draft', updated_at = ?3 \
                     WHERE execution_plan_id = ( \
                       SELECT execution_plan_id FROM execution_plans \
                       WHERE work_item_id = ?1 AND work_item_revision_id = ?2 \
                         AND state = 'launched' \
                       ORDER BY updated_at DESC, rowid DESC LIMIT 1 \
                     )",
                    rusqlite::params![work_item_id, work_item_revision_id, now.as_str()],
                )
                .map_err(|e| {
                    DbError::sqlite(DbErrorCode::EventAppendFailed, "revert plan to draft", e)
                })?;
                tx.commit().map_err(|e| {
                    DbError::sqlite(DbErrorCode::EventAppendFailed, "commit withdraw tx", e)
                })?;
                Ok::<(), DbError>(())
            });
            if let Err(error) = written {
                let command_error = DbCommandError::from_db(error, correlation_id);
                let failure = json!({
                    "code": command_error.code,
                    "message": command_error.message,
                    "retryable": command_error.retryable,
                })
                .to_string();
                let _ = finish_persistent(
                    &db,
                    &scoped,
                    METHOD_CANCEL_RUN,
                    &hash,
                    &failure,
                    STATE_FAILED,
                );
                return Err(command_error);
            }
            let event = NewEvent {
                event_type: RUN_STATE_CHANGED.to_string(),
                aggregate_type: RUN_AGGREGATE.to_string(),
                aggregate_id: workflow_run_id.to_string(),
                source: EVENT_SOURCE.to_string(),
                correlation_id: Some(correlation_id.to_string()),
                causation_id: None,
                payload_json: json!({
                    "workflow_run_id": workflow_run_id,
                    "previous_state": "created",
                    "state": "cancelled",
                })
                .to_string(),
                occurred_at: now.clone(),
                recorded_at: now,
                canonical_preimage: rule::canonical_preimage(
                    RUN_STATE_CHANGED,
                    RUN_AGGREGATE,
                    workflow_run_id,
                    Some("created"),
                    "cancelled",
                ),
            };
            if let Err(error) = EventRepository::new(&db).append(&event) {
                let command_error = DbCommandError::from_db(error, correlation_id);
                let failure = json!({
                    "code": command_error.code,
                    "message": command_error.message,
                    "retryable": command_error.retryable,
                })
                .to_string();
                let _ = finish_persistent(
                    &db,
                    &scoped,
                    METHOD_CANCEL_RUN,
                    &hash,
                    &failure,
                    STATE_FAILED,
                );
                return Err(command_error);
            }
        }

        let response = json!({
            "state": "cancelled",
            "message": format!(
                "撤回成功：{elapsed_seconds:.1} s ≤ 10 s · {run_label} → cancelled，草案原样保留"
            ),
            "within_window": true,
            "elapsed_ms": effective_ms,
            "workflow_run_id": workflow_run_id,
        });
        finish_persistent(
            &db,
            &scoped,
            METHOD_CANCEL_RUN,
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
        let plan =
            load_plan(&db, id).map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        let Some(plan) = plan else {
            return Err(DbCommandError::new(
                "EXECUTION_PLAN_NOT_FOUND",
                "execution plan does not exist",
                true,
                correlation_id,
            ));
        };
        let checks = evaluate_checks(&db, &plan);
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
fn evaluate_checks(db: &Db, plan: &StoredPlan) -> Vec<LaunchCheck> {
    let title = plan.title.clone().unwrap_or_default();
    let acc: Vec<String> = plan
        .acceptance_json
        .as_deref()
        .and_then(|text| serde_json::from_str(text).ok())
        .unwrap_or_default();
    let goal_detail = if title.trim().is_empty() {
        GOAL_MISSING_TITLE.to_string()
    } else if title.trim().len() < 6 {
        GOAL_TITLE_TOO_SHORT.to_string()
    } else if acc.len() < 2 {
        GOAL_NOT_ENOUGH_ACCEPTANCE.to_string()
    } else {
        format!("标题与 {} 条验收已就绪", acc.len())
    };
    let goal_ok = !title.trim().is_empty() && title.trim().len() >= 6 && acc.len() >= 2;
    let draft: Value = plan
        .draft_json
        .as_deref()
        .and_then(|text| serde_json::from_str(text).ok())
        .unwrap_or_else(|| json!({}));
    let route_nodes = draft
        .get("nodes")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let route_flow_name = draft
        .get("flowName")
        .and_then(Value::as_str)
        .filter(|name| !name.is_empty())
        .or_else(|| plan.flow_key.as_deref().filter(|key| !key.is_empty()))
        .unwrap_or("未确定");
    let route = route_check(plan.flow_key.as_deref(), route_flow_name, &route_nodes);
    let crew_mapping: std::collections::HashMap<String, String> = plan
        .crew_mapping_json
        .as_deref()
        .and_then(|text| serde_json::from_str(text).ok())
        .unwrap_or_default();
    let crew = crew_check(&route_nodes, &crew_mapping);
    vec![
        LaunchCheck {
            k: "goal",
            name: "目标可执行",
            ok: goal_ok,
            detail: goal_detail,
        },
        route,
        crew,
        env_check(db, &draft),
    ]
}

/// `docs/04 §4` crew gate: every active agent node (not `skipped`) must have a
/// mapped executor. Approval and skipped nodes never count as a gap; wording
/// matches prototype `ldChecks()` (`缺 <节点名>、…` / `<N> 人已匹配`).
fn crew_check(
    nodes: &[Value],
    crew_mapping: &std::collections::HashMap<String, String>,
) -> LaunchCheck {
    let missing_nodes: Vec<String> = nodes
        .iter()
        .filter(|node| node.get("type").and_then(Value::as_str) == Some("agent"))
        .filter(|node| {
            !node
                .get("skipped")
                .and_then(Value::as_bool)
                .unwrap_or(false)
        })
        .filter(|node| {
            node.get("id")
                .and_then(Value::as_str)
                .and_then(|id| crew_mapping.get(id))
                .map(String::is_empty)
                .unwrap_or(true)
        })
        .filter_map(|node| node.get("name").and_then(Value::as_str))
        .map(str::to_string)
        .collect();
    let crew_ok = missing_nodes.is_empty();
    let crew_detail = if !missing_nodes.is_empty() {
        format!("缺 {}", missing_nodes.join("、"))
    } else {
        format!(
            "{} 人已匹配",
            crew_mapping
                .values()
                .collect::<std::collections::HashSet<_>>()
                .len()
        )
    };
    LaunchCheck {
        k: "crew",
        name: "人齐",
        ok: crew_ok,
        detail: crew_detail,
    }
}

/// Preserve user-skipped node flags across draft revisions: the revise path
/// sends `draft_json` carrying the current node ids flagged `skipped` so a
/// re-inferred draft (`raw_input` present) keeps `跳过节点：…` in effect.
fn apply_skipped_flags(draft: &mut Value, params: &serde_json::Map<String, Value>) {
    let Some(provided) = params
        .get("draft_json")
        .and_then(Value::as_str)
        .and_then(|text| serde_json::from_str::<Value>(text).ok())
    else {
        return;
    };
    let skipped_ids: Vec<String> = provided
        .get("nodes")
        .and_then(Value::as_array)
        .map(|nodes| {
            nodes
                .iter()
                .filter(|node| node.get("skipped").and_then(Value::as_bool) == Some(true))
                .filter_map(|node| node.get("id").and_then(Value::as_str))
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    if skipped_ids.is_empty() {
        return;
    }
    if let Some(nodes) = draft.get_mut("nodes").and_then(Value::as_array_mut) {
        for node in nodes {
            let id = node.get("id").and_then(Value::as_str).unwrap_or("");
            if skipped_ids.iter().any(|skipped| skipped == id) {
                node["skipped"] = json!(true);
            }
        }
    }
}

/// `docs/04 §4` route gate: the route is only runnable when a flow is
/// determined and the draft carries at least one node; approval nodes are
/// spelled out in the detail line exactly like prototype `ldChecks()`.
fn route_check(flow_key: Option<&str>, flow_name: &str, nodes: &[Value]) -> LaunchCheck {
    let node_count = nodes.len();
    let has_approval = nodes
        .iter()
        .any(|node| node.get("type").and_then(Value::as_str) == Some("approval"));
    let route_ok = flow_key.map(|key| !key.is_empty()).unwrap_or(false) && node_count > 0;
    let route_detail = format!(
        "{} · {} 个节点{}",
        flow_name,
        node_count,
        if has_approval {
            " · 含人工审批"
        } else {
            ""
        }
    );
    LaunchCheck {
        k: "route",
        name: "路线可跑",
        ok: route_ok,
        detail: route_detail,
    }
}

/// `docs/04 §4` env gate: at least one healthy CLI and every active agent node
/// resolved to a tool. Wording matches prototype `ldChecks()`.
fn env_check(db: &Db, draft: &Value) -> LaunchCheck {
    let catalog = load_cli_catalog(db).unwrap_or_default();
    let healthy = catalog.iter().filter(|candidate| candidate.usable).count();
    let total = catalog.len();
    let tool_names = draft
        .get("tool_names")
        .cloned()
        .unwrap_or_else(|| json!({}));
    let no_tool = draft
        .get("nodes")
        .and_then(Value::as_array)
        .map(|nodes| {
            nodes
                .iter()
                .filter(|node| {
                    node.get("type").and_then(Value::as_str) == Some("agent")
                        && !node
                            .get("skipped")
                            .and_then(Value::as_bool)
                            .unwrap_or(false)
                })
                .filter(|node| {
                    node.get("id")
                        .and_then(Value::as_str)
                        .and_then(|id| tool_names.get(id))
                        .and_then(Value::as_str)
                        .map(str::is_empty)
                        .unwrap_or(true)
                })
                .count()
        })
        .unwrap_or(0);
    env_gate_check(healthy, total, no_tool)
}

/// `docs/04 §4` env gate wording: 0 healthy CLI always leads with the block
/// prefix; `执行器：N 个健康 / 共 M 个` is always present; unresolved active
/// agent nodes append ` · K 个节点没有可执行的工具`. No fallback is implied.
fn env_gate_check(healthy: usize, total: usize, no_tool: usize) -> LaunchCheck {
    let ok = healthy > 0 && no_tool == 0;
    let mut detail = String::new();
    if healthy == 0 {
        detail.push_str("本机没有健康 CLI，开工不可提交 · 去接入 ");
    }
    detail.push_str(&format!("执行器：{healthy} 个健康 / 共 {total} 个"));
    if no_tool > 0 {
        detail.push_str(&format!(" · {no_tool} 个节点没有可执行的工具"));
    }
    LaunchCheck {
        k: "env",
        name: "环境就绪",
        ok,
        detail,
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn v2_flow_keyword_hits_match_prototype() {
        let cases = [
            (
                "对账页要支持差异导出，5 万行以内 3 秒出结果",
                "A",
                "需求驱动",
                9,
                "高",
            ),
            ("补齐回归用例基线", "B", "用例驱动", 6, "高"),
            ("线上接口超时故障修复", "C", "问题驱动", 4, "高"),
            ("权限整改与合规审计", "D", "合规与治理", 4, "高"),
        ];
        for (raw, key, name, nodes, conf) in cases {
            let draft = infer_draft(raw, None);
            assert_eq!(draft["flowKey"], key, "flow for {raw}");
            assert_eq!(draft["flowName"], name, "name for {raw}");
            assert_eq!(draft["conf"], conf, "confidence for {raw}");
            assert_eq!(
                draft["nodes"].as_array().unwrap().len(),
                nodes,
                "nodes for {raw}"
            );
            assert_eq!(
                draft["acc"].as_array().unwrap().len(),
                3,
                "default acceptance for {raw}"
            );
        }
    }

    #[test]
    fn v2_flow_confidence_tie_and_confirmed() {
        // "回归" belongs to B, "接口" belongs to A -> tie -> 中
        let tie = infer_draft("接口回归", None);
        assert_eq!(tie["conf"], "中");
        assert_eq!(tie["cands"].as_array().unwrap().len(), 2);
        // No keyword -> 低, default A
        let none = infer_draft("随便做点事情", None);
        assert_eq!(none["conf"], "低");
        assert_eq!(none["flowKey"], "A");
        // Explicit flow switch keeps keyword confidence (prototype ACTIONS.wizFlow).
        // With best=C, second=A(3), score diff 0 -> 中, exactly as prototype mkDraft().
        let switched = infer_draft("对账页要支持差异导出", Some("C"));
        assert_eq!(switched["flowKey"], "C");
        assert_eq!(switched["conf"], "中");
    }

    #[test]
    fn v2_flow_a_has_8_agents_and_1_approval() {
        let nodes = infer_draft("对账页要支持差异导出", None);
        let nodes = nodes["nodes"].as_array().unwrap();
        assert_eq!(nodes.len(), 9);
        assert_eq!(nodes.iter().filter(|n| n["type"] == "agent").count(), 8);
        assert_eq!(nodes.iter().filter(|n| n["type"] == "approval").count(), 1);
        assert_eq!(nodes[7]["id"], "N8");
        assert_eq!(nodes[7]["name"], "发布审批");
    }
}

#[cfg(test)]
mod crew_tests {
    use super::*;
    use maestro_infrastructure::sqlite::DbConfig;

    fn migrated_db() -> (PathBuf, Db) {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let seq = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "maestro-v2-crew-{}-{}-{}",
            std::process::id(),
            now_ms(),
            seq
        ));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        let path = dir.join("maestro.db");
        let db = Db::open(&DbConfig::new(path.clone())).expect("open db");
        let sql = format!(
            "{}\n{}",
            include_str!("../../../contracts/schema.sql"),
            include_str!("../../../migrations/0007_v1_6_to_v1_7.sql")
        );
        db.with_mut(|connection| {
            connection.execute_batch(&sql).map_err(|error| {
                DbError::sqlite(DbErrorCode::MigrationFailed, "apply schema", error)
            })
        })
        .expect("apply schema");
        (path, db)
    }

    #[test]
    fn v2_crew_mapping_uses_real_team_and_flags_gaps() {
        let (_path, db) = migrated_db();
        let seed = "\
            INSERT INTO team_definitions (team_id, name, status, created_at, updated_at)
            VALUES ('team-test','Crew Test Team','published','t','t');
            INSERT INTO team_versions (team_version_id, team_id, version_no, description, status, created_at, published_at)
            VALUES ('tv-test','team-test',1,'','published','t','t');
            INSERT INTO role_definitions (role_id, name, status, current_version_id, created_at, updated_at)
            VALUES ('builtin:product_manager','产品经理','published',NULL,'t','t'),
                   ('builtin:backend_engineer','后端开发工程师','published',NULL,'t','t'),
                   ('builtin:frontend_engineer','前端开发工程师','published',NULL,'t','t'),
                   ('builtin:qa_engineer','质量测试工程师','published',NULL,'t','t'),
                   ('builtin:technical_support','技术支持工程师','published',NULL,'t','t');
            INSERT INTO employee_profiles (employee_id, display_name, enabled, created_at, updated_at)
            VALUES ('E1','小深',1,'t','t'),('E2','架构师',1,'t','t'),('E3','前端工程师 A',1,'t','t'),
                   ('E4','后端工程师 A',1,'t','t'),('E5','QA 工程师 A',1,'t','t'),
                   ('E6','评审 B',1,'t','t'),('E7','发布经理 C',1,'t','t');
            INSERT INTO employee_role_qualifications (employee_id, role_id, qualification_source, granted_at)
            VALUES ('E1','builtin:product_manager','test','t'),
                   ('E2','builtin:backend_engineer','test','t'),
                   ('E3','builtin:frontend_engineer','test','t'),
                   ('E4','builtin:backend_engineer','test','t'),
                   ('E5','builtin:qa_engineer','test','t'),
                   ('E6','builtin:product_manager','test','t'),
                   ('E7','builtin:technical_support','test','t');
            INSERT INTO team_version_members (team_member_id, team_version_id, employee_id, priority, is_backup, enabled)
            VALUES ('TM1','tv-test','E1',1,0,1),('TM2','tv-test','E2',2,0,1),
                   ('TM3','tv-test','E3',3,0,1),('TM4','tv-test','E4',4,0,1),
                   ('TM5','tv-test','E5',5,0,1),('TM6','tv-test','E6',6,0,1),
                   ('TM7','tv-test','E7',7,0,1);
        ";
        db.with_mut(|conn| {
            conn.execute_batch(seed)
                .map_err(|e| DbError::sqlite(DbErrorCode::MigrationFailed, "seed crew", e))
        })
        .expect("seed crew");

        let nodes = infer_draft("对账页要支持差异导出", None);
        let nodes = nodes["nodes"].as_array().unwrap();
        let (mapping, names) = compute_crew(&db, "tv-test", nodes).expect("compute crew");
        assert_eq!(mapping.as_object().unwrap().len(), 8);
        let distinct: std::collections::HashSet<&str> = mapping
            .as_object()
            .unwrap()
            .values()
            .filter_map(Value::as_str)
            .collect();
        assert_eq!(
            distinct.len(),
            7,
            "7 distinct employees cover 8 agent nodes"
        );
        assert_eq!(names["N1"], "小深");
        assert_eq!(names["N4"], "前端工程师 A");
        assert_eq!(mapping.get("N8"), None, "approval node has no employee");

        // Skipped agent nodes are not assigned at all (revised away).
        let mut skipped_nodes = nodes.to_vec();
        skipped_nodes[3]["skipped"] = json!(true);
        let (mapping, names) =
            compute_crew(&db, "tv-test", &skipped_nodes).expect("compute crew skipped");
        assert_eq!(mapping.get("N4"), None, "skipped node is not assigned");
        assert_eq!(names.get("N4"), None);

        db.with_mut(|conn| {
            conn.execute(
                "DELETE FROM employee_role_qualifications WHERE employee_id='E3'",
                [],
            )
            .map_err(|e| DbError::sqlite(DbErrorCode::MigrationFailed, "remove fe", e))
        })
        .expect("remove fe qualification");
        let (mapping, _) = compute_crew(&db, "tv-test", nodes).expect("compute crew again");
        assert_eq!(
            mapping.get("N4"),
            None,
            "empty role is never silently filled"
        );
    }

    #[test]
    fn v2_crew_gate_excludes_approval_and_skipped_nodes() {
        let draft = infer_draft("对账页要支持差异导出", None);
        let nodes = draft["nodes"].as_array().unwrap().clone();
        let mut mapping: std::collections::HashMap<String, String> =
            std::collections::HashMap::new();
        for (id, emp) in [
            ("N1", "E1"),
            ("N2", "E2"),
            ("N3", "E3"),
            ("N4", "E4"),
            ("N5", "E5"),
            ("N6", "E6"),
            ("N7", "E7"),
            ("N9", "E1"),
        ] {
            mapping.insert(id.to_string(), emp.to_string());
        }
        // Approval node N8 has no mapping and must not be counted as a gap.
        let full = crew_check(&nodes, &mapping);
        assert_eq!(full.k, "crew");
        assert_eq!(full.name, "人齐");
        assert!(full.ok);
        assert_eq!(full.detail, "7 人已匹配");

        // Single role gap: only "前端实现与自测" is missing.
        let mut gap_one = mapping.clone();
        gap_one.remove("N4");
        let one = crew_check(&nodes, &gap_one);
        assert!(!one.ok);
        assert_eq!(one.detail, "缺 前端实现与自测");

        // Multiple gaps join node names with "、".
        let mut gap = gap_one.clone();
        gap.remove("N2");
        let two = crew_check(&nodes, &gap);
        assert_eq!(two.detail, "缺 PRD 基线、前端实现与自测");

        // Skipping the gapped node clears the gap; 6 remaining people matched.
        let mut skipped_nodes = nodes.clone();
        skipped_nodes[3]["skipped"] = json!(true);
        let after_skip = crew_check(&skipped_nodes, &gap_one);
        assert!(after_skip.ok);
        assert_eq!(after_skip.detail, "6 人已匹配");

        // apply_skipped_flags keeps `跳过节点：…` across re-inferred drafts.
        let mut merged = infer_draft("对账页要支持差异导出", None);
        let params = json!({
            "draft_json": r#"{"nodes":[{"id":"N4","skipped":true}]}"#
        });
        apply_skipped_flags(&mut merged, params.as_object().unwrap());
        let merged_nodes = merged["nodes"].as_array().unwrap();
        assert_eq!(merged_nodes[3]["skipped"], json!(true));
        assert!(merged_nodes[0].get("skipped").is_none());
    }
}

#[cfg(test)]
mod tool_tests {
    use super::*;
    use maestro_infrastructure::sqlite::DbConfig;

    fn migrated_db() -> (PathBuf, Db) {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let seq = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "maestro-v2-tool-{}-{}-{}",
            std::process::id(),
            now_ms(),
            seq
        ));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        let path = dir.join("maestro.db");
        let db = Db::open(&DbConfig::new(path.clone())).expect("open db");
        let sql = format!(
            "{}\n{}",
            include_str!("../../../contracts/schema.sql"),
            include_str!("../../../migrations/0007_v1_6_to_v1_7.sql")
        );
        db.with_mut(|connection| {
            connection.execute_batch(&sql).map_err(|error| {
                DbError::sqlite(DbErrorCode::MigrationFailed, "apply schema", error)
            })
        })
        .expect("apply schema");
        (path, db)
    }

    fn seed_prototype_executors(db: &Db) {
        let seed = "\
            INSERT INTO cli_installations
              (installation_id, cli_kind, display_name, executable_path, fingerprint,
               discovery_state, health_state, auth_state, adapter_state,
               capability_snapshot_json, enabled, created_at, updated_at)
            VALUES
              ('ex-dsh','dsh','DeepSeek Harness','/usr/local/bin/dsh','fp-dsh','discovered','healthy','valid','available',
               '{\"files\":true,\"terminal\":true,\"resume\":true,\"ide\":false}',1,'t','t'),
              ('ex-cursor','cursor','Cursor Agent','/usr/local/bin/cursor-agent','fp-cursor','discovered','healthy','valid','available',
               '{\"files\":true,\"terminal\":true,\"resume\":true,\"ide\":true}',1,'t','t'),
              ('ex-codex','codex','Codex CLI','/opt/homebrew/bin/codex','fp-codex','discovered','healthy','valid','available',
               '{\"files\":true,\"terminal\":true,\"resume\":false,\"ide\":false}',1,'t','t'),
              ('ex-claude','claude','Claude Code','/opt/homebrew/bin/claude','fp-claude','discovered','unhealthy','expired','available',
               '{\"files\":true,\"terminal\":true,\"resume\":true,\"ide\":true}',1,'t','t'),
              ('ex-wb','codebuddy','WorkBuddy Code','/Applications/WBCode.app/bin/wb','fp-wb','discovered','healthy','valid','unsupported',
               '{\"files\":true,\"terminal\":true,\"resume\":true,\"ide\":true}',1,'t','t');
        ";
        db.with_mut(|conn| {
            conn.execute_batch(seed)
                .map_err(|e| DbError::sqlite(DbErrorCode::MigrationFailed, "seed executors", e))
        })
        .expect("seed executors");
    }

    #[test]
    fn v2_tool_weights_match_docs_05_section_3() {
        let cursor = CapFlags {
            files: true,
            terminal: true,
            resume: true,
            ide: true,
        };
        let dsh = CapFlags {
            files: true,
            terminal: true,
            resume: true,
            ide: false,
        };
        let codex = CapFlags {
            files: true,
            terminal: true,
            resume: false,
            ide: false,
        };
        let bare = CapFlags::default();
        assert_eq!(score_for(&cursor, true), 7);
        assert_eq!(score_for(&dsh, true), 3);
        assert_eq!(score_for(&codex, true), 2);
        assert_eq!(score_for(&bare, true), -3, "no files -> -3 penalty");
        assert_eq!(score_for(&cursor, false), 4);
        assert_eq!(score_for(&dsh, false), 4);
        assert_eq!(score_for(&codex, false), 3);
    }

    #[test]
    fn v2_tool_resolution_picks_best_healthy_and_explains() {
        let (_path, db) = migrated_db();
        seed_prototype_executors(&db);
        let draft = infer_draft("对账页要支持差异导出", None);
        let nodes = draft["nodes"].as_array().unwrap().clone();
        let resolved = resolve_tools(&db, &nodes).expect("resolve tools");
        assert_eq!(
            resolved.healthy, 3,
            "claude unhealthy + wb no adapter are excluded"
        );
        assert_eq!(resolved.total, 5);
        assert_eq!(resolved.missing, 0);
        // Implementation node N4 -> cursor (7 > dsh 3 > codex 2).
        assert_eq!(resolved.names["N4"], "Cursor Agent");
        assert_eq!(
            resolved.reasons["N4"],
            "实现节点 · 优先有本地 IDE 上下文（看得到未提交改动）"
        );
        // Read/write node N1 ties at 4: directory order keeps dsh first.
        assert_eq!(resolved.names["N1"], "DeepSeek Harness");
        assert_eq!(
            resolved.reasons["N1"],
            "读写/测试类 · 任意健康 CLI（按文件读写与恢复能力排序）"
        );
        // Approval node gets no tool and the human reason.
        assert!(resolved.names.get("N8").is_none());
        assert_eq!(resolved.reasons["N8"], "人工节点 · 不分配执行工具");

        // Remove cursor -> implementation node falls back to dsh with suboptimal wording.
        db.with_mut(|conn| {
            conn.execute(
                "DELETE FROM cli_installations WHERE installation_id='ex-cursor'",
                [],
            )
            .map_err(|e| DbError::sqlite(DbErrorCode::MigrationFailed, "delete cursor", e))
        })
        .expect("delete cursor");
        let resolved = resolve_tools(&db, &nodes).expect("resolve tools again");
        assert_eq!(resolved.names["N4"], "DeepSeek Harness");
        assert_eq!(
            resolved.reasons["N4"],
            "实现类里没有带 IDE 上下文的健康 CLI，按能力取次优"
        );

        // All CLI unhealthy -> zero tools, blocked wording, no fallback.
        db.with_mut(|conn| {
            conn.execute("UPDATE cli_installations SET health_state='unhealthy'", [])
                .map_err(|e| DbError::sqlite(DbErrorCode::MigrationFailed, "all unhealthy", e))
        })
        .expect("all unhealthy");
        let resolved = resolve_tools(&db, &nodes).expect("resolve tools unhealthy");
        assert_eq!(resolved.healthy, 0);
        assert_eq!(resolved.missing, 8, "8 agent nodes have no tool");
        assert!(resolved.names.as_object().unwrap().is_empty());
        assert_eq!(resolved.reasons["N4"], "本机没有健康 CLI —— 开工会被阻断");
    }

    #[test]
    fn v2_route_gate_wording_and_approval_marker() {
        // A/B carry an approval node; C/D do not -> suffix only when present.
        let cases = [
            (
                "对账页要支持差异导出",
                "A",
                "需求驱动",
                9,
                true,
                "需求驱动 · 9 个节点 · 含人工审批",
            ),
            (
                "补齐回归用例基线",
                "B",
                "用例驱动",
                6,
                true,
                "用例驱动 · 6 个节点 · 含人工审批",
            ),
            (
                "线上接口超时故障修复",
                "C",
                "问题驱动",
                4,
                false,
                "问题驱动 · 4 个节点",
            ),
            (
                "权限整改与合规审计",
                "D",
                "合规与治理",
                4,
                false,
                "合规与治理 · 4 个节点",
            ),
        ];
        for (raw, key, name, count, approval, detail) in cases {
            let draft = infer_draft(raw, None);
            let nodes = draft["nodes"].as_array().unwrap();
            let check = route_check(Some(key), name, nodes);
            assert_eq!(check.k, "route");
            assert_eq!(check.name, "路线可跑");
            assert!(check.ok, "route must be green for {key}");
            assert_eq!(nodes.len(), count);
            assert_eq!(check.detail, detail);
            assert_eq!(check.detail.ends_with(" · 含人工审批"), approval);
        }

        // Zero nodes with a flow -> route red, detail keeps flow name.
        let zero = route_check(Some("A"), "需求驱动", &[]);
        assert!(!zero.ok);
        assert_eq!(zero.detail, "需求驱动 · 0 个节点");

        // Undetermined flow key -> route red even with 9 nodes.
        let nodes = infer_draft("对账页要支持差异导出", None)["nodes"]
            .as_array()
            .unwrap()
            .clone();
        let no_flow = route_check(Some(""), "未确定", &nodes);
        assert!(!no_flow.ok);
        assert_eq!(no_flow.detail, "未确定 · 9 个节点 · 含人工审批");
        let missing = route_check(None, "未确定", &nodes);
        assert!(!missing.ok);
    }

    #[test]
    fn v2_env_gate_wording_and_no_fallback() {
        let healthy = env_gate_check(3, 5, 0);
        assert_eq!(healthy.k, "env");
        assert_eq!(healthy.name, "环境就绪");
        assert!(healthy.ok);
        assert_eq!(healthy.detail, "执行器：3 个健康 / 共 5 个");

        let zero = env_gate_check(0, 5, 8);
        assert!(!zero.ok);
        assert_eq!(
            zero.detail,
            "本机没有健康 CLI，开工不可提交 · 去接入 执行器：0 个健康 / 共 5 个 · 8 个节点没有可执行的工具"
        );

        let partial = env_gate_check(3, 5, 1);
        assert!(!partial.ok);
        assert_eq!(
            partial.detail,
            "执行器：3 个健康 / 共 5 个 · 1 个节点没有可执行的工具"
        );

        let zero_no_nodes = env_gate_check(0, 5, 0);
        assert!(!zero_no_nodes.ok);
        assert_eq!(
            zero_no_nodes.detail,
            "本机没有健康 CLI，开工不可提交 · 去接入 执行器：0 个健康 / 共 5 个"
        );
    }

    #[test]
    fn v2_crew_single_role_gap_reports_only_the_fe_node() {
        // Unassign exactly the front-end node (role "fe"): crew gate must be
        // red with the single fixed detail `缺 前端实现与自测`.
        let draft = infer_draft("对账页要支持差异导出", None);
        let nodes = draft["nodes"].as_array().unwrap().clone();
        let mut mapping = std::collections::HashMap::new();
        let mut fe_ids = Vec::new();
        for node in &nodes {
            if node["type"].as_str() != Some("agent") || node["skipped"].as_bool().unwrap_or(false)
            {
                continue;
            }
            let id = node["id"].as_str().unwrap().to_string();
            let is_fe = node["roles"]
                .as_array()
                .map(|roles| roles.iter().any(|role| role.as_str() == Some("fe")))
                .unwrap_or(false);
            if is_fe {
                fe_ids.push(id);
            } else {
                mapping.insert(id, "E-unassigned-test".to_string());
            }
        }
        assert_eq!(fe_ids.len(), 1, "flow A has exactly one front-end node");
        let check = crew_check(&nodes, &mapping);
        assert!(!check.ok);
        assert_eq!(check.k, "crew");
        assert_eq!(check.detail, "缺 前端实现与自测");
        assert_eq!(check.detail.matches('、').count(), 0);
    }

    #[test]
    fn v2_crew_pressure_state_reports_seven_nodes_in_order() {
        // Team left with QA only: every active agent node except the QA node
        // is missing, joined in draft order with `、`.
        let draft = infer_draft("对账页要支持差异导出", None);
        let nodes = draft["nodes"].as_array().unwrap().clone();
        let mut mapping = std::collections::HashMap::new();
        for node in &nodes {
            if node["type"].as_str() != Some("agent") || node["skipped"].as_bool().unwrap_or(false)
            {
                continue;
            }
            let id = node["id"].as_str().unwrap().to_string();
            let is_qa = node["roles"]
                .as_array()
                .map(|roles| roles.iter().any(|role| role.as_str() == Some("qa")))
                .unwrap_or(false);
            if is_qa {
                mapping.insert(id, "E-qa-only".to_string());
            }
        }
        let check = crew_check(&nodes, &mapping);
        assert!(!check.ok);
        assert_eq!(
            check.detail,
            "缺 需求准入、PRD 基线、技术方案与契约、前端实现与自测、后端实现与自测、集成验证、发布后验收与归档"
        );
        assert_eq!(check.detail.matches('、').count(), 6);
        assert_eq!(check.detail.split('、').count(), 7);
    }

    fn seed_submit_fixture(db: &Db) -> String {
        let seed = "\
            INSERT INTO projects (project_id, name, workspace_root, created_at, updated_at)
            VALUES ('p-test','Submit Gate','/tmp','t','t');
            INSERT INTO workflow_definitions (workflow_id, name, status, created_at, updated_at)
            VALUES ('wf-test','WF Test','published','t','t');
            INSERT INTO workflow_versions (workflow_version_id, workflow_id, version_no, status, created_at, published_at)
            VALUES ('wv-test','wf-test',1,'published','t','t');
            INSERT INTO team_definitions (team_id, name, status, created_at, updated_at)
            VALUES ('team-test','Submit Gate Team','published','t','t');
            INSERT INTO team_versions (team_version_id, team_id, version_no, description, status, created_at, published_at)
            VALUES ('tv-test','team-test',1,'','published','t','t');
            INSERT INTO role_definitions (role_id, name, status, current_version_id, created_at, updated_at)
            VALUES ('builtin:product_manager','产品经理','published',NULL,'t','t'),
                   ('builtin:backend_engineer','后端开发工程师','published',NULL,'t','t'),
                   ('builtin:frontend_engineer','前端开发工程师','published',NULL,'t','t'),
                   ('builtin:qa_engineer','质量测试工程师','published',NULL,'t','t'),
                   ('builtin:technical_support','技术支持工程师','published',NULL,'t','t');
            INSERT INTO employee_profiles (employee_id, display_name, enabled, created_at, updated_at)
            VALUES ('E1','小深',1,'t','t'),('E2','架构师',1,'t','t'),('E3','前端工程师 A',1,'t','t'),
                   ('E4','后端工程师 A',1,'t','t'),('E5','QA 工程师 A',1,'t','t'),
                   ('E6','评审 B',1,'t','t'),('E7','发布经理 C',1,'t','t');
            INSERT INTO employee_role_qualifications (employee_id, role_id, qualification_source, granted_at)
            VALUES ('E1','builtin:product_manager','test','t'),
                   ('E2','builtin:backend_engineer','test','t'),
                   ('E3','builtin:frontend_engineer','test','t'),
                   ('E4','builtin:backend_engineer','test','t'),
                   ('E5','builtin:qa_engineer','test','t'),
                   ('E6','builtin:product_manager','test','t'),
                   ('E7','builtin:technical_support','test','t');
            INSERT INTO team_version_members (team_member_id, team_version_id, employee_id, priority, is_backup, enabled)
            VALUES ('TM1','tv-test','E1',1,0,1),('TM2','tv-test','E2',2,0,1),
                   ('TM3','tv-test','E3',3,0,1),('TM4','tv-test','E4',4,0,1),
                   ('TM5','tv-test','E5',5,0,1),('TM6','tv-test','E6',6,0,1),
                   ('TM7','tv-test','E7',7,0,1);
            INSERT INTO work_items (work_item_id, project_id, title, status, current_revision_no, priority, created_at, updated_at)
            VALUES ('wi-test','p-test','对账页要支持差异导出','draft',1,'normal','t','t');
            INSERT INTO work_item_revisions (work_item_revision_id, work_item_id, revision_no, title,
              workflow_version_id, team_version_id, workflow_snapshot_json, team_snapshot_json,
              executor_plan_json, created_at)
            VALUES ('wir-test','wi-test',1,'对账页要支持差异导出','wv-test','tv-test','{}','{}','{}','t');
        ";
        db.with_mut(|conn| {
            conn.execute_batch(seed).map_err(|e| {
                DbError::sqlite(DbErrorCode::MigrationFailed, "seed submit fixture", e)
            })
        })
        .expect("seed submit fixture");

        seed_prototype_executors(db);
        let mut draft = infer_draft("对账页要支持差异导出", None);
        let nodes = draft["nodes"].as_array().cloned().unwrap_or_default();
        let (crew, crew_names) = compute_crew(db, "tv-test", &nodes).expect("crew for submit");
        let resolved = resolve_tools(db, &nodes).expect("tools for submit");
        if let Some(map) = draft.as_object_mut() {
            map.insert("crew_mapping".to_string(), crew.clone());
            map.insert("crew_names".to_string(), crew_names);
            map.insert("tool_names".to_string(), resolved.names.clone());
            map.insert("tool_reasons".to_string(), resolved.reasons.clone());
            map.insert("env_healthy".to_string(), json!(resolved.healthy));
            map.insert("env_total".to_string(), json!(resolved.total));
        }
        let acceptance = draft["acc"].clone();
        db.with_mut(|conn| {
            conn.execute(
                "INSERT INTO execution_plans (execution_plan_id, work_item_id, work_item_revision_id, \
                    workflow_version_id, team_version_id, state, snapshot_hash, confidence, flow_key, \
                    title, acceptance_json, crew_mapping_json, tool_reasons_json, draft_json, \
                    created_at, updated_at) \
                 VALUES ('ep-test','wi-test','wir-test','wv-test','tv-test','draft','hash','高','A', \
                    '对账页要支持差异导出', ?1, ?2, ?3, ?4, 't', 't')",
                rusqlite::params![
                    acceptance.to_string(),
                    crew.to_string(),
                    resolved.reasons.to_string(),
                    draft.to_string(),
                ],
            )
            .map_err(|e| DbError::sqlite(DbErrorCode::MigrationFailed, "insert plan fixture", e))
        })
        .expect("insert plan fixture");
        "ep-test".to_string()
    }

    fn run_count(db: &Db) -> i64 {
        db.with(|connection| {
            connection
                .query_row("SELECT COUNT(*) FROM workflow_runs", [], |row| row.get(0))
                .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "count runs", e))
        })
        .expect("count runs")
    }

    fn plan_state(db: &Db, id: &str) -> String {
        db.with(|connection| {
            connection
                .query_row(
                    "SELECT state FROM execution_plans WHERE execution_plan_id = ?1",
                    rusqlite::params![id],
                    |row| row.get(0),
                )
                .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "plan state", e))
        })
        .expect("plan state")
    }

    #[test]
    fn v2_submit_gate_rechecks_gates_and_creates_run_once() {
        let (path, db) = migrated_db();
        let plan_id = seed_submit_fixture(&db);
        let runtime = V2LaunchRuntime::new(path, "v2-submit-test".to_string());

        // 1. All green: backend submit creates exactly one Run and marks the plan.
        let ok = runtime
            .create_run(
                "cid-submit-green",
                &json!({"plan_id": plan_id, "expected_revision": 1, "idempotency_key": "k-green"}),
            )
            .expect("all-green submit succeeds");
        assert_eq!(ok["work_item_id"], "wi-test");
        assert_eq!(ok["state"], "created");
        assert_eq!(ok["run_no"], 1);
        assert_eq!(ok["sessions_est"], 8, "flow A active agent nodes");
        assert_eq!(ok["candidates_est"], 2, "flow A peer1 + handoff1");
        assert_eq!(ok["knowledge_brought"], json!([]));
        let run_id = ok["workflow_run_id"].as_str().unwrap().to_string();
        assert!(run_id.starts_with("run-v2-"));
        assert_eq!(run_count(&db), 1);
        assert_eq!(plan_state(&db, &plan_id), "launched");
        let created_events: i64 = db
            .with(|connection| {
                connection
                    .query_row(
                        "SELECT COUNT(*) FROM events WHERE event_type='workflow.run.created' AND aggregate_id=?1",
                        rusqlite::params![run_id],
                        |row| row.get(0),
                    )
                    .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "count events", e))
            })
            .expect("count events");
        assert_eq!(
            created_events, 1,
            "workflow.run.created event recorded once"
        );

        // 2. Same idempotency key replays the stored Run, never a second row.
        let replay = runtime
            .create_run(
                "cid-submit-replay",
                &json!({"plan_id": plan_id, "expected_revision": 1, "idempotency_key": "k-green"}),
            )
            .expect("idempotent replay");
        assert_eq!(replay["workflow_run_id"], run_id);
        assert_eq!(run_count(&db), 1);

        // 3. A fresh key cannot launch an already launched plan twice.
        let again = runtime
            .create_run(
                "cid-submit-again",
                &json!({"plan_id": plan_id, "expected_revision": 1, "idempotency_key": "k-again"}),
            )
            .expect_err("launched plan must not create a second run");
        assert!(again.message.contains("已经开工过"), "{}", again.message);
        assert_eq!(run_count(&db), 1);

        // 4. Bypass attempt with a red env gate (all CLI unhealthy) is rejected
        //    server-side and writes no Run; the plan stays draft.
        db.with_mut(|conn| {
            conn.execute(
                "UPDATE execution_plans SET state='draft' WHERE execution_plan_id='ep-test'",
                [],
            )
            .map_err(|e| DbError::sqlite(DbErrorCode::MigrationFailed, "reset plan", e))?;
            conn.execute("UPDATE cli_installations SET health_state='unhealthy'", [])
                .map_err(|e| DbError::sqlite(DbErrorCode::MigrationFailed, "all unhealthy", e))
        })
        .expect("reset plan + unhealthy cli");
        let rejected = runtime
            .create_run(
                "cid-submit-red-env",
                &json!({"plan_id": plan_id, "expected_revision": 1, "idempotency_key": "k-red-env"}),
            )
            .expect_err("red env must be rejected server-side");
        assert_eq!(rejected.code, "IPC_INVALID_ARGUMENT");
        assert_eq!(rejected.message, "四检未全绿：环境就绪");
        assert_eq!(run_count(&db), 1, "rejected submit must not create a Run");
        assert_eq!(plan_state(&db, &plan_id), "draft");

        // 4b. Red route gate (0 nodes) is also rejected before any Run write.
        let mut zero_nodes =
            serde_json::from_str::<Value>(&seed_draft_json(&db)).expect("parse valid draft");
        zero_nodes["nodes"] = json!([]);
        db.with_mut(|conn| {
            conn.execute("UPDATE cli_installations SET health_state='healthy'", [])
                .map_err(|e| DbError::sqlite(DbErrorCode::MigrationFailed, "restore cli", e))?;
            conn.execute(
                "UPDATE execution_plans SET draft_json = ?2 WHERE execution_plan_id = ?1",
                rusqlite::params![plan_id, zero_nodes.to_string()],
            )
            .map_err(|e| DbError::sqlite(DbErrorCode::MigrationFailed, "empty nodes", e))
        })
        .expect("restore cli + empty nodes");
        let no_route = runtime
            .create_run(
                "cid-submit-red-route",
                &json!({"plan_id": plan_id, "expected_revision": 1, "idempotency_key": "k-red-route"}),
            )
            .expect_err("red route must be rejected");
        assert!(
            no_route.message.contains("四检未全绿"),
            "{}",
            no_route.message
        );
        assert!(
            no_route.message.contains("路线可跑"),
            "{}",
            no_route.message
        );
        assert_eq!(run_count(&db), 1);

        // 5. Stale expected_revision is rejected before touching runs.
        let restored_draft = seed_draft_json(&db);
        db.with_mut(|conn| {
            conn.execute(
                "UPDATE execution_plans SET draft_json = ?2 WHERE execution_plan_id = ?1",
                rusqlite::params![plan_id, restored_draft],
            )
            .map_err(|e| DbError::sqlite(DbErrorCode::MigrationFailed, "restore draft", e))
        })
        .expect("restore draft");
        let stale = runtime
            .create_run(
                "cid-submit-stale",
                &json!({"plan_id": plan_id, "expected_revision": 7, "idempotency_key": "k-stale"}),
            )
            .expect_err("stale revision must be rejected");
        assert!(
            stale.message.contains("expected_revision 7"),
            "{}",
            stale.message
        );
        assert_eq!(run_count(&db), 1);

        // 6. Unknown fields / missing plan are strict contract errors.
        let extra = runtime
            .create_run(
                "cid-submit-extra",
                &json!({"plan_id": plan_id, "expected_revision": 1, "idempotency_key": "k-x", "force": true}),
            )
            .expect_err("undeclared field rejected");
        assert!(
            extra.message.contains("undeclared field"),
            "{}",
            extra.message
        );
        let missing = runtime
            .create_run(
                "cid-submit-missing",
                &json!({"plan_id": "ep-nope", "expected_revision": 1, "idempotency_key": "k-missing"}),
            )
            .expect_err("missing plan rejected");
        assert_eq!(missing.code, "EXECUTION_PLAN_NOT_FOUND");
        assert_eq!(run_count(&db), 1);
    }

    #[test]
    fn v2_submit_receipt_snapshot_freezes_five_fields() {
        // V2.0 REQ-V2-07: submit freezes Run 号 / 会话预估 / 已审知识带入 /
        // 知识候选预估 in the same transaction (revision snapshot + event).
        let (path, db) = migrated_db();
        let plan_id = seed_submit_fixture(&db);
        db.with_mut(|conn| {
            conn.execute_batch(
                "INSERT INTO knowledge_entries
                   (knowledge_entry_id, project_id, knowledge_key, category, title,
                    applicability_json, state, created_at, updated_at)
                 VALUES
                   ('K-001','p-test','k.001','domain_rule','对账以财务确认时间为准',
                    '{\"flows\":[\"A\",\"C\",\"D\"]}','active','2026-12-18T00:00:00Z','t'),
                   ('K-006','p-test','k.006','domain_rule','会员等级有效期按自然月',
                    '{\"flows\":[\"A\"]}','active','2026-12-19T00:00:00Z','t'),
                   ('K-004','p-test','k.004','domain_rule','退款冲正的时间归属',
                    '{\"flows\":[\"A\",\"C\"]}','active','2026-12-20T00:00:00Z','t');
                 INSERT INTO knowledge_versions
                   (knowledge_version_id, knowledge_entry_id, version_no, state, summary,
                    content_hash, created_by, reviewer_employee_id, reviewed_at, created_at)
                 VALUES
                   ('kv-001','K-001',3,'approved','summary','h1','E1','E6','2026-12-18T00:00:00Z','2026-12-18T00:00:00Z'),
                   ('kv-006','K-006',1,'approved','summary','h6','E1','E6','2026-12-19T00:00:00Z','2026-12-19T00:00:00Z'),
                   ('kv-004','K-004',1,'candidate','summary','h4','E5',NULL,NULL,'2026-12-20T00:00:00Z');",
            )
            .map_err(|e| DbError::sqlite(DbErrorCode::MigrationFailed, "seed knowledge", e))
        })
        .expect("seed knowledge fixture");
        let runtime = V2LaunchRuntime::new(path, "v2-receipt-test".to_string());
        let ok = runtime
            .create_run(
                "cid-receipt",
                &json!({"plan_id": plan_id, "expected_revision": 1, "idempotency_key": "k-receipt"}),
            )
            .expect("all-green submit succeeds");
        assert_eq!(ok["sessions_est"], 8);
        assert_eq!(ok["candidates_est"], 2);
        assert_eq!(ok["knowledge_brought"], json!(["K-001", "K-006"]));

        let run_id = ok["workflow_run_id"].as_str().unwrap().to_string();
        let (title, executor_plan, workflow_snapshot): (String, String, String) = db
            .with(|connection| {
                connection
                    .query_row(
                        "SELECT wi.title, r.executor_plan_json, r.workflow_snapshot_json \
                         FROM work_items wi JOIN work_item_revisions r \
                           ON r.work_item_id = wi.work_item_id \
                         WHERE r.work_item_revision_id = 'wir-test'",
                        [],
                        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
                    )
                    .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "read snapshot", e))
            })
            .expect("read revision snapshot");
        assert_eq!(title, "对账页要支持差异导出");
        let executor: Value = serde_json::from_str(&executor_plan).expect("executor plan json");
        assert_eq!(executor["sessions_est"], 8);
        assert_eq!(executor["candidates_est"], 2);
        assert_eq!(executor["knowledge_brought"], json!(["K-001", "K-006"]));
        assert!(executor["crew_mapping"].is_object());
        assert_eq!(executor["flow_key"], "A");
        let workflow: Value = serde_json::from_str(&workflow_snapshot).expect("workflow snapshot");
        assert_eq!(workflow["nodes"].as_array().unwrap().len(), 9);

        let payload: String = db
            .with(|connection| {
                connection
                    .query_row(
                        "SELECT payload_json FROM events \
                         WHERE event_type='workflow.run.created' AND aggregate_id=?1",
                        rusqlite::params![run_id],
                        |row| row.get(0),
                    )
                    .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "read event", e))
            })
            .expect("read created event");
        let payload_value: Value = serde_json::from_str(&payload).expect("event payload json");
        assert_eq!(payload_value["sessions_est"], 8);
        assert_eq!(payload_value["candidates_est"], 2);
        assert_eq!(
            payload_value["knowledge_brought"],
            json!(["K-001", "K-006"])
        );
    }

    #[test]
    fn v2_receipt_forecast_and_knowledge_rules_match_prototype() {
        assert_eq!(candidate_forecast("A"), (1, 1));
        assert_eq!(candidate_forecast("B"), (1, 0));
        assert_eq!(candidate_forecast("C"), (0, 1));
        assert_eq!(candidate_forecast("D"), (0, 1));
        let draft = infer_draft("对账页要支持差异导出", None);
        assert_eq!(active_agent_count(&draft), 8, "flow A: 8 active agents");
        let draft_b = infer_draft("补齐回归用例基线", None);
        assert_eq!(active_agent_count(&draft_b), 5, "flow B: 5 active agents");
        assert!(knowledge_applies("{\"flows\":[\"A\",\"C\"]}", "A"));
        assert!(!knowledge_applies("{\"flows\":[\"A\",\"C\"]}", "B"));
        assert!(knowledge_applies("{\"applies\":[\"D\"]}", "D"));
        assert!(!knowledge_applies("{}", "A"));
        assert!(!knowledge_applies("not-json", "A"));
    }

    fn seed_draft_json(db: &Db) -> String {
        // Rebuild a valid all-green draft_json from the stored plan columns.
        let (crew, reasons): (String, String) = db
            .with(|connection| {
                connection
                    .query_row(
                        "SELECT crew_mapping_json, tool_reasons_json FROM execution_plans \
                         WHERE execution_plan_id='ep-test'",
                        [],
                        |row| Ok((row.get(0)?, row.get(1)?)),
                    )
                    .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "read plan", e))
            })
            .expect("read plan json");
        let mut draft = infer_draft("对账页要支持差异导出", None);
        let nodes = draft["nodes"].as_array().cloned().unwrap_or_default();
        let resolved = resolve_tools(db, &nodes).expect("resolve tools restore");
        if let Some(map) = draft.as_object_mut() {
            map.insert("crew_mapping".to_string(), json!(crew));
            map.insert("crew_names".to_string(), json!({}));
            map.insert("tool_names".to_string(), resolved.names.clone());
            map.insert("tool_reasons".to_string(), json!(reasons));
            map.insert("env_healthy".to_string(), json!(resolved.healthy));
            map.insert("env_total".to_string(), json!(resolved.total));
        }
        draft.to_string()
    }

    #[test]
    fn v2_withdraw_window_rules_cancel_run_and_reopen_plan() {
        let (path, db) = migrated_db();
        let plan_id = seed_submit_fixture(&db);
        let runtime = V2LaunchRuntime::new(path, "v2-withdraw-test".to_string());
        let first = runtime
            .create_run(
                "cid-withdraw-create",
                &json!({"plan_id": plan_id, "expected_revision": 1, "idempotency_key": "k-w-create"}),
            )
            .expect("create run");
        let first_id = first["workflow_run_id"].as_str().unwrap().to_string();
        assert_eq!(plan_state(&db, &plan_id), "launched");

        let run_state = |id: &str| -> (String, Option<String>) {
            db.with(|connection| {
                connection
                    .query_row(
                        "SELECT state, ended_at FROM workflow_runs WHERE workflow_run_id = ?1",
                        rusqlite::params![id],
                        |row| Ok((row.get::<_, String>(0)?, row.get::<_, Option<String>>(1)?)),
                    )
                    .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "run state", e))
            })
            .expect("read run state")
        };
        let state_event_count = |id: &str| -> i64 {
            db.with(|connection| {
                connection
                    .query_row(
                        "SELECT COUNT(*) FROM events WHERE event_type='workflow.run.state.changed' AND aggregate_id=?1",
                        rusqlite::params![id],
                        |row| row.get(0),
                    )
                    .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "count state events", e))
            })
            .expect("count state events")
        };

        // 1. Inside the window (client elapsed 9.9 s): run cancelled with ended_at,
        //    plan back to draft, state-changed event appended once.
        let ok = runtime
            .cancel_run(
                "cid-withdraw-99",
                &json!({
                    "workflow_run_id": first_id,
                    "reason": "点错了，撤回改一下",
                    "idempotency_key": "k-w-99",
                    "elapsed_ms": 9900,
                }),
            )
            .expect("9.9 s withdraw succeeds");
        assert_eq!(ok["state"], "cancelled");
        assert_eq!(ok["within_window"], true);
        assert_eq!(ok["elapsed_ms"], 9900);
        assert_eq!(ok["workflow_run_id"], first_id.as_str());
        assert_eq!(
            ok["message"],
            "撤回成功：9.9 s ≤ 10 s · RUN-001 → cancelled，草案原样保留"
        );
        let (state, ended_at) = run_state(&first_id);
        assert_eq!(state, "cancelled");
        assert!(ended_at.is_some(), "cancelled run records ended_at");
        assert_eq!(plan_state(&db, &plan_id), "draft");
        assert_eq!(state_event_count(&first_id), 1);

        // Same idempotency key replays the stored result, never a second event.
        let replay = runtime
            .cancel_run(
                "cid-withdraw-99-replay",
                &json!({
                    "workflow_run_id": first_id,
                    "reason": "点错了，撤回改一下",
                    "idempotency_key": "k-w-99",
                    "elapsed_ms": 9900,
                }),
            )
            .expect("idempotent replay");
        assert_eq!(replay["message"], ok["message"]);
        assert_eq!(state_event_count(&first_id), 1);

        // 2. The untouched draft can be launched again -> new Run, run_no + 1.
        let second = runtime
            .create_run(
                "cid-withdraw-relaunch",
                &json!({"plan_id": plan_id, "expected_revision": 1, "idempotency_key": "k-w-relaunch"}),
            )
            .expect("relaunch after withdraw");
        let second_id = second["workflow_run_id"].as_str().unwrap().to_string();
        assert_eq!(second["run_no"], 2);
        assert_eq!(second["state"], "created");
        assert_eq!(run_count(&db), 2);
        assert_eq!(plan_state(&db, &plan_id), "launched");

        // 3. Past the window (10.1 s): rejected with the fixed copy, Run stays created.
        let expired = runtime
            .cancel_run(
                "cid-withdraw-101",
                &json!({
                    "workflow_run_id": second_id,
                    "reason": "太晚了",
                    "idempotency_key": "k-w-101",
                    "elapsed_ms": 10100,
                }),
            )
            .expect_err("10.1 s withdraw fails");
        assert_eq!(expired.code, "WITHDRAW_WINDOW_EXPIRED");
        assert_eq!(
            expired.message,
            "撤回失败：已过 10.1 s（>10 s 窗口），只能走「取消 Run」"
        );
        assert_eq!(run_state(&second_id).0, "created");
        assert_eq!(plan_state(&db, &plan_id), "launched");
        assert_eq!(state_event_count(&second_id), 0);
        // Repeating with the same key still reports the window error (not cached as failed).
        let again = runtime
            .cancel_run(
                "cid-withdraw-101-again",
                &json!({
                    "workflow_run_id": second_id,
                    "reason": "太晚了",
                    "idempotency_key": "k-w-101",
                    "elapsed_ms": 10100,
                }),
            )
            .expect_err("repeat still fails");
        assert_eq!(again.code, "WITHDRAW_WINDOW_EXPIRED");
        assert_eq!(again.message, expired.message);

        // 4. Unknown run and undeclared fields are strict errors.
        let missing = runtime
            .cancel_run(
                "cid-withdraw-missing",
                &json!({"workflow_run_id": "run-nope", "reason": "x", "idempotency_key": "k-missing"}),
            )
            .expect_err("unknown run");
        assert_eq!(missing.code, "WORKFLOW_RUN_NOT_FOUND");
        let extra = runtime
            .cancel_run(
                "cid-withdraw-extra",
                &json!({"workflow_run_id": second_id, "reason": "x", "idempotency_key": "k-x", "force": true}),
            )
            .expect_err("undeclared field");
        assert!(extra.message.contains("undeclared field"), "{}", extra.message);
    }
}
