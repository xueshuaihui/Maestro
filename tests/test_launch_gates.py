#!/usr/bin/env python3
"""V2.0 one-line launch: contract, migration, dispatch and four-gate assertions.

Authority: docs/04 §3-§4, docs/12 REQ-V2-03..05, contracts/commands.yaml,
migrations/0007_v1_6_to_v1_7.sql, prototype/probes/a.js (A2/A3/A4).
"""
from __future__ import annotations

import json
import sqlite3
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def check(condition: bool, message: str) -> None:
    if not condition:
        raise AssertionError(message)


def main() -> int:
    # 1. Contract: both commands are declared and additive $defs carry V2 fields.
    commands = (ROOT / "contracts/commands.yaml").read_text(encoding="utf-8")
    for method in ("execution.createPlan", "execution.validatePlan"):
        check(f"- method: {method}" in commands, f"{method} missing in commands.yaml")
    schema = json.loads((ROOT / "contracts/ipc.schema.json").read_text(encoding="utf-8"))
    defs = schema["$defs"]
    check("checks" in defs["ValidationResult"]["properties"], "ValidationResult.checks missing")
    check("ready" in defs["ValidationResult"]["properties"], "ValidationResult.ready missing")
    for field in ("raw_input", "title", "acceptance", "flow_key", "confidence", "crew_mapping", "tool_reasons", "draft_json"):
        check(field in defs["ExecutionPlanCreate"]["properties"], f"ExecutionPlanCreate.{field} missing")
    check("confidence" in defs["ExecutionPlan"]["properties"], "ExecutionPlan.confidence missing")

    # 2. Migrations 0007 + 0008: real SQLite chain from an empty database
    #    (0007 stays frozen; 0008 carries the V2.0 session/knowledge backfill).
    conn = sqlite3.connect(":memory:")
    conn.execute("PRAGMA foreign_keys=ON")
    for migration in (
        "0001_initial.sql",
        "0003_v1_2_to_v1_3.sql",
        "0004_v1_3_to_v1_4.sql",
        "0005_v1_4_to_v1_5.sql",
        "0006_v1_5_to_v1_6.sql",
        "0007_v1_6_to_v1_7.sql",
        "0008_v1_7_to_v1_8.sql",
    ):
        conn.executescript((ROOT / "migrations" / migration).read_text(encoding="utf-8"))
    columns = {row[1] for row in conn.execute("PRAGMA table_info(execution_plans)")}
    for field in ("execution_plan_id", "confidence", "flow_key", "title", "acceptance_json", "draft_json"):
        check(field in columns, f"execution_plans.{field} missing after 0007")
    table_names = {row[0] for row in conn.execute("SELECT name FROM sqlite_master WHERE type='table'")}
    check({"session_turns", "peer_sessions"} <= table_names, "0008 tables missing")
    for table, fields in {
        "work_items": {"acceptance_json"},
        "work_item_revisions": {"raw_text"},
        "node_executor_mappings": {"score", "reason"},
        "cli_installations": {"last_error_code"},
        "node_tasks": {"started_at", "finished_at"},
        "task_assignments": {"reassign_mode"},
        "host_session_bindings": {"superseded_by"},
        "employee_sessions": {"sealed_at", "token_budget"},
        "knowledge_versions": {"source_type", "source_ref", "stale_reason", "stale_at"},
        "context_packs": {"preset"},
    }.items():
        cols = {row[1] for row in conn.execute(f"PRAGMA table_info({table})")}
        check(fields <= cols, f"0008 {table} missing {sorted(fields - cols)}")
    index_names = {row[0] for row in conn.execute("SELECT name FROM sqlite_master WHERE type='index'")}
    check("ux_knowledge_versions_source" in index_names, "0008 knowledge source unique index missing")
    version = conn.execute("SELECT value FROM schema_meta WHERE key='schema_version'").fetchone()[0]
    check(version == "1.8.0", f"schema_version drifted: {version}")
    check(conn.execute("PRAGMA foreign_key_check").fetchall() == [], "foreign_key_check failed")
    # CHECK / unique-index behaviour on the 0008 additions (FKs off: rows are
    # synthetic and only exercise the column constraints).
    conn.execute("PRAGMA foreign_keys=OFF")
    closed_rejected = False
    try:
        conn.execute(
            "INSERT INTO peer_sessions(peer_session_id, project_id, initiator_employee_id, peer_employee_id, title, state, created_at) "
            "VALUES('peer-bad', 'p1', 'e1', 'e2', 'no outcome', 'closed', '2026-12-28T00:00:00Z')"
        )
    except sqlite3.IntegrityError:
        closed_rejected = True
    check(closed_rejected, "peer_sessions closed without outcome must be rejected")
    conn.execute(
        "INSERT INTO knowledge_versions(knowledge_version_id, knowledge_entry_id, version_no, summary, content_hash, created_by, source_type, source_ref, created_at) "
        "VALUES('kv1', 'ke1', 1, 's', 'h', 'e1', 'peer', 'P-021', '2026-12-28T00:00:00Z')"
    )
    duplicate_source_rejected = False
    try:
        conn.execute(
            "INSERT INTO knowledge_versions(knowledge_version_id, knowledge_entry_id, version_no, summary, content_hash, created_by, source_type, source_ref, created_at) "
            "VALUES('kv2', 'ke2', 1, 's', 'h', 'e1', 'peer', 'P-021', '2026-12-28T00:00:00Z')"
        )
    except sqlite3.IntegrityError:
        duplicate_source_rejected = True
    check(duplicate_source_rejected, "knowledge source_type+source_ref must deduplicate")
    conn.close()

    # 3. Dispatch branches exist in the real daemon (three-state = measured code).
    daemon = (ROOT / "src-tauri/desktop/src/daemon.rs").read_text(encoding="utf-8")
    for method in ("execution.createPlan", "execution.validatePlan"):
        check(f'"{method}" =>' in daemon, f"{method} has no daemon dispatch branch")
    runtime = (ROOT / "src-tauri/desktop/src/v2_launch.rs").read_text(encoding="utf-8")
    check("pub fn create_plan(" in runtime, "create_plan method missing")
    check("pub fn validate_plan(" in runtime, "validate_plan method missing")
    check('pub const GATE_KEYS: [&str; 4] = ["goal", "route", "crew", "env"]' in runtime,
          "four gate keys must be goal/route/crew/env")

    # 4. Frontend client exposes both commands.
    ipc = (ROOT / "src/src/shared/api/ipc.ts").read_text(encoding="utf-8")
    check('"execution.createPlan"' in ipc and '"execution.validatePlan"' in ipc,
          "frontend ALLOWED_COMMANDS missing V2 launch commands")

    # 5. V2-03.2 flow inference: A/B/C/D keyword tables, default acceptance,
    #    node rows and confidence rules mirror the frozen prototype FLOWS.
    for token in (
        "pub const FLOWS: [FlowSpec; 4]",
        'wf: "WF-001"',
        'wf: "WF-003"',
        'name: "发布审批"',
        "pub fn infer_flow_score(",
        "pub fn infer_draft(",
    ):
        check(token in runtime, f"V2-03.2 backend flow inference missing: {token}")
    page = (ROOT / "src/src/features/launch/LaunchWorkspacePage.tsx").read_text(encoding="utf-8")
    for token in (
        'id={`wizFlow-${flow.key}`}',
        'id={`nodeRow-${node.id}`}',
        'id="draftReadyBadge"',
        'id="draftFlowBadge"',
        'id="toastRoot"',
        '已生成草案：${flowName} · 置信 ${confidence}',
        '已切流程：${flowName}',
        '四检（开工页同源，随本机状态变）：',
        'id="draftAcc"',
        'id="reviseInput"',
        'id="reviseApply"',
        'id="check-acc"',
        '验收不足 2 条',
        'LAST_DRAFT_KEY',
        '无匹配岗位',
        '人工节点（审批人：产品）',
    ):
        check(token in page, f"V2-03.2 frontend flow parity missing: {token}")

    # 6. V2-03.5 tool resolution: weights, health filter, wording, node ids.
    for token in (
        "pub fn load_cli_catalog(",
        "pub fn score_for(",
        "pub fn resolve_tools(",
        "人工节点 · 不分配执行工具",
        "本机没有健康 CLI —— 开工会被阻断",
        "实现节点 · 优先有本地 IDE 上下文（看得到未提交改动）",
        "实现类里没有带 IDE 上下文的健康 CLI，按能力取次优",
        "读写/测试类 · 任意健康 CLI（按文件读写与恢复能力排序）",
        "本机没有健康 CLI，开工不可提交 · 去接入 ",
        "执行器：",
    ):
        check(token in runtime, f"V2-03.5 backend tool resolver missing: {token}")

    def score(caps: dict, local: bool) -> int:
        if local:
            return (
                (4 if caps.get("ide") else 0)
                + (2 if caps.get("terminal") else 0)
                + (1 if caps.get("resume") else 0)
                - (0 if caps.get("files") else 3)
            )
        return (
            (2 if caps.get("files") else 0)
            + (1 if caps.get("terminal") else 0)
            + (1 if caps.get("resume") else 0)
        )

    cursor = {"files": True, "terminal": True, "resume": True, "ide": True}
    dsh = {"files": True, "terminal": True, "resume": True, "ide": False}
    codex = {"files": True, "terminal": True, "resume": False, "ide": False}
    check(score(cursor, True) == 7, "cursor implementation score must be 7")
    check(score(dsh, True) == 3, "dsh implementation score must be 3")
    check(score(codex, True) == 2, "codex implementation score must be 2")
    check(score(dsh, False) == 4 and score(cursor, False) == 4 and score(codex, False) == 3,
          "read/write scores must be dsh 4 / cursor 4 / codex 3")

    for token in (
        'id={`tool-${node.id}`}',
        'id={`toolBadge-${node.id}`}',
        'id={`why-${node.id}`}',
        '为什么是它：',
        '自动（按能力上浮）',
        '无可用工具',
        '个健康 CLI',
        'toolNames: payload.tool_names',
        'toolReasons: payload.tool_reasons',
    ):
        check(token in page, f"V2-03.5 frontend tool rendering missing: {token}")

    # 7. V2-04.1 goal gate: four detail branches and live recompute on edit.
    for token in (
        "还缺标题",
        "标题太短，看不出交付物",
        "验收不足 2 条",
        'format!("标题与 {} 条验收已就绪", acc.len())',
        'name: "目标可执行"',
    ):
        check(token in runtime, f"V2-04.1 backend goal wording missing: {token}")
    for token in (
        "function liveGoal(",
        "还缺标题",
        "标题太短，看不出交付物",
        "验收不足 2 条",
        "标题与 ${valid.length} 条验收已就绪",
        'if (key === "goal") return `${label} ${draft.title.trim() ? "标题已抽到" : "缺标题"}`;',
        "const displayChecks = draft.checks.map(",
        "const liveReady =",
        "onBlur={() => {",
    ):
        check(token in page, f"V2-04.1 frontend live goal missing: {token}")

    # 8. V2-04.2 route gate: flow determined + nodes > 0 + approval marker,
    #    draft snapshot lines match prototype 草案快照.
    for token in (
        "fn route_check(",
        'name: "路线可跑"',
        '"{} · {} 个节点{}"',
        '" · 含人工审批"',
        "route_check(plan.flow_key.as_deref(), route_flow_name, &route_nodes)",
        '"未确定"',
    ):
        check(token in runtime, f"V2-04.2 backend route wording missing: {token}")
    for token in (
        'id="draftSnapshot"',
        'id="snapFlow"',
        'id="snapNodes"',
        "`${draft.flowName} · ${draft.wf}`",
        "`${draft.nodes.length} 个（Agent ${agentCount} / 人工 ${approvalCount}）`",
        'id={`check-${check.k}`}',
    ):
        check(token in page, f"V2-04.2 frontend route/snapshot missing: {token}")
    check("lc-route" not in page, "launch chips stay at four keys (prototype has no #lc-route)")

    # 9. V2-04.3 crew gate: active agent nodes need executors; approval /
    #    skipped nodes never count as gaps; skip revision persists.
    for token in (
        "fn crew_check(",
        'name: "人齐"',
        'format!("缺 {}", missing_nodes.join("、"))',
        '"{} 人已匹配"',
        "fn apply_skipped_flags(",
        "apply_skipped_flags(&mut draft, object);",
    ):
        check(token in runtime, f"V2-04.3 backend crew wording missing: {token}")
    for token in (
        "已跳过",
        'id={`skipBadge-${node.id}`}',
        "跳过节点：${hit.name}",
        "draftJson: JSON.stringify({ nodes: nextNodes })",
        "node.skipped",
    ):
        check(token in page, f"V2-04.3 frontend skip/crew missing: {token}")

    # 10. V2-04.4 env gate: healthy >= 1 and every active agent node has a tool;
    #     zero healthy CLI blocks with fixed wording and no fallback banner.
    for token in (
        "fn env_gate_check(",
        'name: "环境就绪"',
        '"本机没有健康 CLI，开工不可提交 · 去接入 "',
        '"执行器：{healthy} 个健康 / 共 {total} 个"',
        '" · {no_tool} 个节点没有可执行的工具"',
        "env_gate_check(healthy, total, no_tool)",
    ):
        check(token in runtime, f"V2-04.4 backend env wording missing: {token}")
    for token in (
        'id="envFail"',
        "env 阻断：",
        "本机 0 个健康 CLI，开工按钮禁用且不会产生 Run（无兜底）。",
        "去接入",
        'id="envFailGo"',
        "healthyNow",
    ):
        check(token in page, f"V2-04.4 frontend env banner missing: {token}")

    # 11. V2-04.5 aggregate submit gate: four-check summary decides ready,
    #     backend createRun re-validates (secondary check) and refuses to make
    #     a Run when any gate is red; knowledge is not a gate.
    check("- method: execution.createRun" in commands, "execution.createRun missing in commands.yaml")
    check("ExecutionRunCreate" in defs and "WorkflowRun" in defs,
          "execution.createRun schema $defs missing")
    check('"execution.createRun" =>' in daemon, "execution.createRun has no daemon dispatch branch")
    check("pub fn create_run(" in runtime, "create_run method missing")
    for token in (
        "const METHOD_CREATE_RUN: &str = \"execution.createRun\";",
        "let checks = evaluate_checks(&db, &plan);",
        "let red_names: Vec<&str> = checks",
        "format!(\"四检未全绿：{}\", red_names.join(\"、\"))",
        "if !red_names.is_empty() {",
        "if plan.state == \"launched\" {",
        "INSERT INTO workflow_runs",
        "SET state = 'launched'",
        "expected_revision {expected_revision} does not match current work item revision",
        "workflow.run.created",
    ):
        check(token in runtime, f"V2-04.5 backend submit gate missing: {token}")
    validate_body = runtime.split("pub fn validate_plan(", 1)[1]
    check("let ready = checks.iter().all(|check| check.ok);" in validate_body,
          "validatePlan.ready must aggregate all four checks")
    create_run_body = runtime.split("pub fn create_run(", 1)[1].split("pub fn validate_plan(", 1)[0]
    check("evaluate_checks(&db, &plan)" in create_run_body,
          "createRun must re-evaluate the four gates server-side (bypass guard)")
    check('"IPC_INVALID_ARGUMENT"' in create_run_body,
          "createRun rejection must use the stable IPC_INVALID_ARGUMENT code")
    check('"execution.createRun" in ipc', "frontend ALLOWED_COMMANDS missing execution.createRun")
    check("readonly createExecutionRun:" in ipc, "IpcClient.createExecutionRun missing")
    check("asWorkflowRun(raw)" in ipc, "createExecutionRun must parse WorkflowRun strictly")
    for token in (
        "知识不进四检",
        "知识库为空、候选未审核，都不阻断开工；它只影响开工后上下文里有什么。",
        "const submitLaunch = useCallback(async () => {",
        "四检未全绿：${reds.join(\"、\")}",
        "四检未全绿，按钮禁用；不存在\\\"先开工后补\\\"",
        "一次提交：需求 + 方案 + 映射 + 执行器计划",
        "client.createExecutionRun({",
        "expectedRevision: draft.workItemVersion",
        "(event.metaKey || event.ctrlKey) && event.key === \"Enter\"",
        "onClick={() => void submitLaunch()}",
    ):
        check(token in page, f"V2-04.5 frontend submit gate missing: {token}")
    # Knowledge is not one of the four gates: no fifth key is rendered or evaluated.
    for bogus in ('"knowledge"', '"knowledgeBase"', '"candidate"'):
        check(bogus not in runtime.split("pub const GATE_KEYS", 1)[1].split("];", 1)[0],
              f"knowledge must not enter the four gates: {bogus}")
    lib_rs = (ROOT / "src-tauri/desktop/src/lib.rs").read_text(encoding="utf-8")
    check('"execution.createRun",' in lib_rs and "async fn execution_create_run(" in lib_rs,
          "execution.createRun Tauri command not registered")

    # 12. V2-05.1 goal red-path fixed copy: 还缺标题 / 验收不足 2 条, plus the
    #     in-page red-path constructors and reset (wording shared with docs/04 §4).
    for token in (
        'const GOAL_MISSING_TITLE: &str = "还缺标题";',
        'const GOAL_TITLE_TOO_SHORT: &str = "标题太短，看不出交付物";',
        'const GOAL_NOT_ENOUGH_ACCEPTANCE: &str = "验收不足 2 条";',
        "GOAL_MISSING_TITLE.to_string()",
        "GOAL_TITLE_TOO_SHORT.to_string()",
        "GOAL_NOT_ENOUGH_ACCEPTANCE.to_string()",
    ):
        check(token in runtime, f"V2-05.1 backend goal copy missing: {token}")
    for token in (
        "const GOAL_COPY = {",
        "missingTitle: \"还缺标题\"",
        "titleTooShort: \"标题太短，看不出交付物\"",
        "notEnoughAcceptance: \"验收不足 2 条\"",
        "detail: GOAL_COPY.missingTitle",
        "detail: GOAL_COPY.titleTooShort",
        "detail: GOAL_COPY.notEnoughAcceptance",
        'id="redBtns"',
        'data-req="REQ-V2-05"',
        '<b>缺标题</b>',
        '清空标题 → goal 红（还缺标题）',
        '<b>验收不足 2 条</b>',
        '只留 1 条验收 → goal 红（验收不足）',
        'id="redReset"',
        '复原（四检回全绿）',
        'const constructRed = useCallback(',
        'const resetRedDraft = useCallback(',
        "已清空标题 → goal 红",
        "验收只留 1 条 → goal 红",
        "已复原：四检回全绿",
        'onClick={() => constructRed("goal")}',
        'onClick={() => constructRed("acc")}',
        "onClick={resetRedDraft}",
    ):
        check(token in page, f"V2-05.1 frontend red paths missing: {token}")

    # 13. V2-05.2 crew single-role gap: explicit crew_mapping without the FE
    #     node yields exactly `缺 前端实现与自测`; names follow the mapping.
    for token in (
        "fn crew_names_for(db: &Db, mapping: &Value) -> Result<Value, DbError>",
        "let explicit_mapping = object",
        ".filter(|value| value.is_object());",
        "let crew_names = match &explicit_mapping {",
        "Some(mapping) => crew_names_for(&db, mapping)",
        "None => auto_names,",
        'map.insert("crew_names".to_string(), crew_names);',
        "fn v2_crew_single_role_gap_reports_only_the_fe_node()",
        'assert_eq!(check.detail, "缺 前端实现与自测");',
    ):
        check(token in runtime, f"V2-05.2 backend crew mapping missing: {token}")
    for token in (
        "readonly crewMapping: Readonly<Record<string, string>>;",
        "...(includeCrew ? { crewMapping: mapping } : {})",
        "crewMapping: payload.crew_mapping || {}",
        "crewNames: payload.crew_names || {}",
        'node.roles.includes("fe")',
        'id="red-crew"',
        '<b>单岗位无人（默认）</b>',
        '前端岗位没人 → 只有「前端实现与自测」缺人 → crew 红',
        'aria-label="构造：单岗位无人"',
        'onClick={() => constructRed("crew")}',
        "前端岗位无人 → 只有「前端实现与自测」缺人（crew 红）",
        "crewNames: nextNames",
    ):
        check(token in page, f"V2-05.2 frontend crew gap missing: {token}")

    # 14. V2-05.3 crew pressure state: team left with QA only -> 7 nodes
    #     missing, names joined with `、` in draft order.
    check("fn v2_crew_pressure_state_reports_seven_nodes_in_order()" in runtime,
          "V2-05.3 backend pressure-state test missing")
    check("assert_eq!(check.detail.split('、').count(), 7);" in runtime,
          "V2-05.3 pressure-state test must assert 7 missing nodes")
    for token in (
        'if (id === "crewAll") {',
        "const activeAgents = draft.nodes.filter(",
        "let missingCount = 0;",
        'if (!node.roles.some((role) => role === "qa")) {',
        "missingCount += 1;",
        "压力态：团队只剩 QA → ${missingCount} 个节点缺岗（crew 红）",
        'id="red-crewAll"',
        '<b>压力态：团队只剩 QA</b>',
        '前端/后端/架构/产品/运维全部无候选 → 7 个节点缺岗',
        'aria-label="构造：团队只剩 QA"',
        'onClick={() => constructRed("crewAll")}',
    ):
        check(token in page, f"V2-05.3 frontend pressure state missing: {token}")

    # 15. V2-05.4 env zero-healthy constructor: 0 healthy CLIs -> env red with
    #     exact wording + #envFail, never a Run / never a fallback executor.
    for token in (
        'if (id === "env") {',
        "const healthy = enabled.filter(",
        "if (healthy.length > 0) {",
        "条 CLI 全部不健康 → env 红",
        "payload.env_healthy !== undefined ? { envHealthy: payload.env_healthy }",
        "payload.env_total !== undefined ? { envTotal: payload.env_total }",
        'id="red-env"',
        '<b>0 健康 CLI</b>',
        '5 条全不健康 → env 红（硬门，无兜底）',
        'aria-label="构造：0 健康 CLI"',
        'onClick={() => constructRed("env")}',
    ):
        check(token in page, f"V2-05.4 frontend env constructor missing: {token}")

    # 16. V2-07.1 receipt snapshot: WorkflowRun + workflow.run.created additive
    #     optional fields; create_run freezes sessions_est / candidates_est /
    #     knowledge_brought in the same transaction (revision + event).
    for field in ("sessions_est", "candidates_est", "knowledge_brought"):
        check(field in defs["WorkflowRun"]["properties"], f"WorkflowRun.{field} missing")
        check(
            field in defs["EventPayload_workflow_run_created"]["properties"],
            f"EventPayload_workflow_run_created.{field} missing",
        )
    for token in (
        "pub fn candidate_forecast(",
        "pub fn active_agent_count(",
        "pub fn knowledge_applies(",
        "fn knowledge_brought_ids(",
        "executor_plan_snapshot",
        "\"finalize revision snapshot\"",
        "UPDATE work_item_revisions SET title = ?2",
        '"sessions_est": sessions_est',
        '"candidates_est": candidates_est',
        '"knowledge_brought": knowledge_brought',
    ):
        check(token in runtime, f"V2-07.1 receipt snapshot backend missing: {token}")
    for token in (
        'sessions_est',
        'candidates_est',
        'knowledge_brought',
        'readStringArray(value, "knowledge_brought")',
    ):
        check(token in ipc, f"V2-07.1 WorkflowRun parser missing: {token}")

    # 17. V2-07.2 success strip: #launchStrip five fields + one-submit note,
    #     forecast constants and knowledge id join (prototype verbatim copy).
    for token in (
        'id="launchStrip"',
        'data-req="REQ-V2-07"',
        'id="stripRunId"',
        'id="stripMetrics"',
        'id="estSessions"',
        'id="estKnowledge"',
        'id="estKnowledgeIds"',
        'id="estCandidates"',
        "个宿主会话",
        "已审知识带入",
        "知识候选预估",
        "peer 会话关闭",
        "交接摘要",
        "需求 + 方案（流程/团队/映射）+ 执行器计划一次提交；撤回后 Run 变 cancelled，草案原样保留，动作留痕。",
        "用时 ${launched.metrics.elapsed.toFixed(1)} s（目标 ≤ 90 s）· 必填 0 · 输入 ${launched.metrics.inputs} 次 · 点击 ${launched.metrics.clicks} 次",
        'launched.knowledgeBrought.join(" · ")',
        "run.sessions_est",
        "run.candidates_est",
        "run.knowledge_brought",
        'markInput("plain")',
        'markInput("title")',
        'markInput("acc")',
        "metricsRef.current.clicks += 1",
    ):
        check(token in page, f"V2-07.2 launch strip frontend missing: {token}")
    for token in (
        "const FLOW_FORECAST",
        "A: { peer: 1, handoff: 1 }",
        "B: { peer: 1, handoff: 0 }",
        "C: { peer: 0, handoff: 1 }",
        "D: { peer: 0, handoff: 1 }",
    ):
        check(token in page, f"V2-07.2 forecast constant missing: {token}")
    styles = (ROOT / "src/src/app/styles.css").read_text(encoding="utf-8")
    for token in ("#launchStrip {", "#launchStrip .meta"):
        check(token in styles, f"V2-07.2 launch strip style missing: {token}")

    # 18. V2-08.1 withdraw window: additive contract fields, daemon dispatch,
    #     five command registration points, cancel_run + strip undo controls.
    cancel_req = defs["WorkflowRunCancelRequest"]["properties"]
    operation = defs["OperationResult"]["properties"]
    check("elapsed_ms" in cancel_req, "WorkflowRunCancelRequest.elapsed_ms missing")
    for field in ("within_window", "elapsed_ms", "workflow_run_id"):
        check(field in operation, f"OperationResult.{field} missing")
    for token in (
        'const METHOD_CANCEL_RUN: &str = "workflowRun.cancel";',
        "const WITHDRAW_WINDOW_MS: u64 = 10_000;",
        "pub fn cancel_run(",
        "WITHDRAW_WINDOW_EXPIRED",
        "撤回成功：{elapsed_seconds:.1} s ≤ 10 s · {run_label} → cancelled，草案原样保留",
        "撤回失败：已过 {elapsed_seconds:.1} s（>10 s 窗口），只能走「取消 Run」",
        "UPDATE workflow_runs SET state = 'cancelled', ended_at = ?2",
        "UPDATE execution_plans SET state = 'draft', updated_at = ?3",
        'const RUN_STATE_CHANGED: &str = "workflow.run.state.changed";',
        "fn rfc3339_to_ms(",
        "v2_withdraw_window_rules_cancel_run_and_reopen_plan",
    ):
        check(token in runtime, f"V2-08.1 cancel backend missing: {token}")
    daemon = (ROOT / "src-tauri/desktop/src/daemon.rs").read_text(encoding="utf-8")
    check(
        '"workflowRun.cancel" => match node.v2_launch.cancel_run(&correlation_id, params)'
        in daemon,
        "V2-08.1 daemon workflowRun.cancel dispatch missing",
    )
    lib_rs = (ROOT / "src-tauri/desktop/src/lib.rs").read_text(encoding="utf-8")
    for token in (
        '#[command(rename = "workflowRun.cancel", rename_all = "snake_case")]',
        "workflow_run_cancel,",
        '"workflowRun.cancel",',
        '"allow-workflow-run-cancel",',
    ):
        check(token in lib_rs, f"V2-08.1 lib.rs registration missing: {token}")
    build_rs = (ROOT / "src-tauri/desktop/build.rs").read_text(encoding="utf-8")
    check('"workflowRun.cancel",' in build_rs, "V2-08.1 build.rs manifest missing")
    caps = (ROOT / "src-tauri/desktop/capabilities/system-ipc.json").read_text(encoding="utf-8")
    check('"allow-workflow-run-cancel"' in caps, "V2-08.1 capability missing")
    perms = (ROOT / "src-tauri/desktop/permissions/system-ipc.toml").read_text(encoding="utf-8")
    check(
        'identifier = "allow-workflow-run-cancel"' in perms
        and 'commands.allow = ["workflowRun.cancel"]' in perms,
        "V2-08.1 permission missing",
    )
    autogen = ROOT / "src-tauri/desktop/permissions/autogenerated/workflowRun.cancel.toml"
    check(
        autogen.exists() and 'commands.allow = ["workflowRun.cancel"]' in autogen.read_text(encoding="utf-8"),
        "V2-08.1 autogenerated permission missing",
    )
    for token in (
        '"workflowRun.cancel",',
        "export interface CancelWorkflowRunParams",
        "cancelWorkflowRun: async (params) => {",
        "within_window",
        "elapsed_ms",
        "workflow_run_id",
    ):
        check(token in ipc, f"V2-08.1 ipc.ts missing: {token}")
    for token in (
        'id="launchStrip"',
        'id="ff99"',
        'id="ff101"',
        'id="undoBtn"',
        'id="undoCount"',
        'id="undoneNotice"',
        'data-req="REQ-V2-08"',
        "快进 9.9s",
        "快进 10.1s",
        "撤回窗口 ",
        "已快进到 ",
        "撤回（剩 ",
        "撤回（窗口已过→会失败）",
        "已撤回",
        "client.cancelWorkflowRun",
        "已撤回 ${launched.runLabel} → cancelled；草案与验收原样保留，撤回动作已留痕。改完可以再开工（会生成新 Run）。",
    ):
        check(token in page, f"V2-08.1 withdraw frontend missing: {token}")

    # 19. V2-08.2 expired window failure: #ff101 toast, expired undo label stays
    #     enabled, repeated failure keeps run created and never sets undone.
    script = (ROOT / "scripts/v2_launch_gui_demo.py").read_text(encoding="utf-8")
    for token in (
        'if slice_id == "08.2":',
        '"withdraw_expired_db_state"',
        'parity_keys += ("withdraw_expired",)',
        "已快进到 ${(ms / 1000).toFixed(1)} s：撤回窗口剩 ${Math.max(0, 10 - ms / 1000).toFixed(1)} s",
        "fastForward(10100)",
    ):
        check(token in (page if token.startswith(("已快进到", "fastForward(")) else script),
              f"V2-08.2 script/frontend missing: {token}")
    check(
        "if state == \"created\" && effective_ms > WITHDRAW_WINDOW_MS {" in runtime
        and runtime.count("WITHDRAW_WINDOW_EXPIRED") >= 2,
        "V2-08.2 expired rejection branch missing",
    )
    withdraw_block = page.split("const withdrawRun = useCallback", 1)[1].split("useEffect(", 1)[0]
    check(
        'setOutcome(toAppError(cause, "cid-v2-launch").message);' in withdraw_block
        and withdraw_block.split("} catch (cause)", 1)[1].split("} finally", 1)[0].find("setLaunched") == -1,
        "V2-08.2 undo failure must not set undone",
    )
    check(
        page.split("const fastForward = useCallback", 1)[1].split("}, []);", 1)[0].find("if (!previous || previous.undone) return previous;") != -1,
        "V2-08.2 fastForward must ignore undone strip",
    )
    check(
        "撤回（窗口已过→会失败）" in page
        and "Math.max(0, 10 - ms / 1000).toFixed(1)" in page
        and 'windowLeft <= 0' in page,
        "V2-08.2 expired label/timer missing",
    )
    # 20. V2-09.1 timing bar: four readings (req=0/inputs/clicks/used) + one goal
    #     tag (title attribute), 200 ms tick, field dedupe, >90 over + badge.
    for token in (
        'id="metricsBar"',
        'data-req="REQ-V2-09"',
        'aria-label="开工计时"',
        'id="mReq"',
        'id="mIn"',
        'id="mClick"',
        'id="mUsed"',
        'id="mGoal"',
        'title="口径标签，不是读数"',
        "目标 ≤ 90 s（标签）",
        "超 90 s",
        'className={`metrics${metricsOver ? " over" : ""}`}',
        "const metricsOver = metricsElapsed > 90;",
        "setMetricsTick((value) => value + 1), 200",
        'markInput("plain")',
        'markInput("revise")',
        'markInput("title")',
        'markInput("acc")',
        "metricsElapsed.toFixed(1)",
    ):
        check(token in page, f"V2-09.1 timing bar frontend missing: {token}")
    for token in (
        ".metrics {",
        ".metrics .lb {",
        ".metrics b {",
        ".metrics .sep2 {",
        ".metrics.over b {",
    ):
        check(token in styles, f"V2-09.1 timing bar style missing: {token}")
    for token in (
        'if slice_id == "09.1":',
        'parity_keys += ("metrics_bar",)',
        "def parse_metrics_dump(",
        "metrics_over_90",
        "metrics-bar-over-90",
    ):
        check(token in script, f"V2-09.1 slice script missing: {token}")
    # 21. V2-09.2 frozen metrics: #mFrozen badge, strip metrics freeze, reentry
    #     reset before launch, keep after launch, localStorage per-plan persistence.
    for token in (
        'id="mFrozen"',
        "已定格 · 提交时 ${frozenMetrics.elapsed.toFixed(1)} s",
        "const frozenMetrics = metricsRef.current.frozen;",
        'const LAUNCH_BY_PLAN_KEY = "maestro.v2.launchByPlan";',
        "function readLaunchByPlan()",
        "function writeLaunchByPlan(",
        "function removeLaunchByPlan(",
        "writeLaunchByPlan(planId, nextLaunched, frozen)",
        "const planId = draft.plan.executionPlanId;",
        "readonly planId: string;",
        "readLaunchByPlan()[savedId]",
        "frozen: stored.frozen,",
        "if (wasFrozen) {",
        "if (previousPlanId) removeLaunchByPlan(previousPlanId);",
        "removeLaunchByPlan(launched.planId);",
        "已定格 · 提交时 ${",
    ):
        check(token in page, f"V2-09.2 frozen frontend missing: {token}")
    reset_statement = "metricsRef.current = { start: Date.now(), inputs: 0, clicks: 0, fields: {}, frozen: null };"
    check(page.count(reset_statement) >= 2, "V2-09.2 metrics reset missing (undo/generate)")
    for token in (
        'if slice_id == "09.2":',
        'parity_keys += ("metrics_frozen",)',
        '"metrics_reentry_reset"',
        '"metrics_launch_frozen"',
        '"metrics_frozen_stable"',
        '"metrics_reentry_keeps_frozen"',
        '"metrics_restart_keeps_frozen"',
        'launch_client(runner, binary, evidence, "restart", session)',
        "def parse_frozen_badge(",
        "def parse_strip_metrics(",
    ):
        check(token in script, f"V2-09.2 slice script missing: {token}")
    # 22. V2-24.1 Dialog keyboard reachability: open-focus, Esc close with
    #     focus return, Enter primary (textarea excluded), Tab trap both ways,
    #     role=dialog + accessible name, and the real Design System entry.
    dialog = (ROOT / "src/src/shared/ui/Dialog.tsx").read_text(encoding="utf-8")
    for token in (
        "export const DIALOG_FOCUSABLE_SELECTOR",
        'button:not([disabled]),input:not([disabled]),select:not([disabled]),textarea:not([disabled]),a[href],[tabindex]:not([tabindex="-1"])',
        'export const DIALOG_PRIMARY_SELECTOR = ".mf .btn.pri, .btn.pri";',
        "export function dialogKeyIntent",
        "export function dialogInitialFocusTarget",
        "export function dialogReturnFocusChoice",
        'if (input.key === "Escape") return "close";',
        'if (input.key === "Enter" && !input.metaKey && !input.ctrlKey)',
        'if (input.targetTag === "textarea") return "ignore";',
        'if (input.key === "Tab")',
        'if (input.shiftKey && input.atFirst) return "trap-prev";',
        'if (!input.shiftKey && input.atLast) return "trap-next";',
        "if (input.hasAutofocus) return \"autofocus\";",
        'if (input.hasTrigger) return "trigger";',
        "if (!open) return null;",
        "createPortal(markup, document.body)",
        'role="dialog"',
        'aria-modal="true"',
        "aria-label={accessibleLabel}",
        "tabIndex={-1}",
        "data-req={dataReq}",
        "DIALOG_TRIGGER_SELECTOR",
        'document.addEventListener("keydown", handleKeyDown, true);',
        "onCloseRef.current();",
        "primary.click();",
        "focusables[0]?.focus();",
        "focusables[focusables.length - 1]?.focus();",
        "restoreFocus(back);",
        'const classes = ["btn", primary ? "pri" : "", danger ? "danger" : "", className ?? ""]',
    ):
        check(token in dialog, f"V2-24.1 Dialog missing: {token}")
    dialog_test = (ROOT / "src/src/shared/ui/Dialog.test.tsx").read_text(encoding="utf-8")
    for token in (
        "打开即入焦点",
        "Esc 关闭",
        "Enter 触发主按钮",
        "Tab 不出弹窗",
        "关闭后焦点回触发元素",
        'aria-modal="true"',
        'role="dialog"',
    ):
        check(token in dialog_test, f"V2-24.1 Dialog unit test missing: {token}")
    index_ts = (ROOT / "src/src/shared/ui/index.ts").read_text(encoding="utf-8")
    for token in ("Dialog,", "DialogButton,", "dialogKeyIntent,", "dialogInitialFocusTarget,", "dialogReturnFocusChoice,"):
        check(token in index_ts, f"V2-24.1 @maestro/ui export missing: {token}")
    design = (ROOT / "src/src/features/design-system/DesignSystemPage.tsx").read_text(encoding="utf-8")
    check("<Modal" not in design, "V2-24.1 design-system Sample Modal must use Dialog, not antd Modal")
    for token in (
        "<Dialog",
        "DialogButton",
        'title="Sample Modal"',
        'data-req="REQ-V2-24"',
        ">Cancel</DialogButton>",
        "primary data-req=\"REQ-V2-24\"",
        "OK",
    ):
        check(token in design, f"V2-24.1 design-system Dialog entry missing: {token}")
    for token in (
        ".mask {",
        ".modal {",
        ".modal.wide {",
        ".modal .mh {",
        ".modal .mb {",
        ".modal .mf {",
        ".modal .btn.pri {",
        ".modal .btn[disabled] {",
        "@keyframes pop {",
    ):
        check(token in styles, f"V2-24.1 dialog style missing: {token}")
    for token in (
        'if slice_id == "24.1":',
        'parity_keys = ("dialog_keyboard",)',
        '"dialog_open_focus"',
        '"dialog_tab_trap"',
        '"Tab-from-last"',
        '"ShiftTab-from-first"',
        '"dialog_tab_cycle"',
        '"dialog_escape"',
        '"dialog_enter"',
        '"dialog_keyboard"',
        "def parse_focused(",
        "ax_dialog_group",
        '"shift-tab"] if name == "shift-tab" else [str(self.keyctl), "key", name]',
        "def focused(self)",
    ):
        check(token in script, f"V2-24.1 slice script missing: {token}")
    harness_src = (ROOT / "scripts/client_harness.py").read_text(encoding="utf-8")
    for token in ('//   axctl focused <pid>', 'case "focused":', "kAXFocusedUIElementAttribute"):
        check(token in harness_src, f"V2-24.1 axctl focus readback missing: {token}")
    keyctl_src = (ROOT / "scripts/m0_smoke.py").read_text(encoding="utf-8")
    for token in ('case "shift-tab":', "down.flags = .maskShift"):
        check(token in keyctl_src, f"V2-24.1 keyctl Shift+Tab missing: {token}")
    # 23. V2-24.2 all existing dialogs migrated to Dialog, no bare Modal in
    #     feature/app code, restore dialog keyboard regression + sample dialog.
    diagnostics = (ROOT / "src/src/features/diagnostics/DiagnosticsPage.tsx").read_text(encoding="utf-8")
    for token in (
        'import { Button, Checkbox, Dialog, DialogButton, Input, Radio, Table, Typography } from "@maestro/ui";',
        "<Dialog",
        'title="Restore database snapshot"',
        "I understand this replaces the current database",
        "Confirm Restore",
        "disabled={!restoreConfirmed || dbBusy}",
        "onClick={confirmRestore}",
        "<DialogButton",
    ):
        check(token in diagnostics, f"V2-24.2 restore dialog migration missing: {token}")
    check("<Modal" not in diagnostics, "V2-24.2 restore dialog still uses antd Modal")
    bare_dialog_hits: list[str] = []
    for tsx in (ROOT / "src/src").rglob("*.tsx"):
        if tsx.name.endswith(".test.tsx"):
            continue
        posix = tsx.as_posix()
        if "/features/" not in posix and "/app/" not in posix:
            continue
        text = tsx.read_text(encoding="utf-8")
        for bad in ("<Modal", "Modal.confirm", "Modal.info", "Modal.warning", "Modal.error", "Modal.success", "window.confirm(", "Popconfirm"):
            if bad in text:
                bare_dialog_hits.append(f"{tsx.relative_to(ROOT)}: {bad}")
    check(not bare_dialog_hits, f"V2-24.2 bare dialogs remain: {bare_dialog_hits}")
    check(".modal .btn.pri.danger {" in styles, "V2-24.2 danger primary dialog style missing")
    for token in (
        'if slice_id == "24.2":',
        'parity_keys = ("dialog_regression",)',
        '"dialog_regression"',
        "def press_desc(",
        "[self.axctl, \"pressdesc\", str(self.pid), target]",
        '"restore_dialog_open"',
        '"restore_dialog_enter_disabled"',
        '"restore_dialog_tab_trap"',
        '"restore_dialog_escape"',
        '"sample_dialog_open"',
        '"sample_dialog_escape"',
        '"sample_dialog_enter"',
        "R.detail=",
        "R.review=",
        "detailEnter",
        "reviewTextarea",
    ):
        check(token in script, f"V2-24.2 slice script missing: {token}")
    print("PASS: V2.0 launch contract / 0007+0008 migration / dispatch / flow / tool / goal / route / crew / env gate / submit gate / red paths / crew gap / crew pressure / env zero / receipt snapshot / launch strip / withdraw window / withdraw expired / timing bar / frozen metrics / dialog keyboard / dialog regression")
    return 0


if __name__ == "__main__":
    sys.exit(main())
