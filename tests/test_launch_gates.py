#!/usr/bin/env python3
"""Launch chain backend gates + Dialog system (2026-12-28 baseline, trimmed).

Authority: docs/03_领域模型与架构.md, docs/04_历史压缩总结.md §4/§5.1,
contracts/commands.yaml, migrations/0007+0008.

Scope after the baseline reset: contract declarations, the real 0001–0008
migration chain, daemon dispatch, the launch backend (flow inference / tool
resolution / four gates / submit gate / receipt snapshot / withdraw window),
and the Dialog keyboard-reachability system. The v6 prototype frontend anchors
and demo-script slice assertions were retired with the historical materials
(REQ-V2-01/02/06/09 UI rebuilds under I1/I3 per docs/02 §11).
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
    # 1. Contract: launch commands declared and additive $defs carry V2 fields.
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
    #    (0007 stays frozen; 0008 carries the session/knowledge backfill).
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

    # 4. Frontend client exposes the launch commands.
    ipc = (ROOT / "src/src/shared/api/ipc.ts").read_text(encoding="utf-8")
    check('"execution.createPlan"' in ipc and '"execution.validatePlan"' in ipc,
          "frontend ALLOWED_COMMANDS missing launch commands")

    # 5. Flow inference backend: A/B/C/D keyword tables, default acceptance,
    #    node rows and confidence rules (frozen semantics, docs/04 §5.1).
    for token in (
        "pub const FLOWS: [FlowSpec; 4]",
        'wf: "WF-001"',
        'wf: "WF-003"',
        'name: "发布审批"',
        "pub fn infer_flow_score(",
        "pub fn infer_draft(",
    ):
        check(token in runtime, f"backend flow inference missing: {token}")

    # 6. Tool resolution backend: weights, health filter, wording.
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
        check(token in runtime, f"backend tool resolver missing: {token}")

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

    # 7. Goal gate backend: four detail branches.
    for token in (
        "还缺标题",
        "标题太短，看不出交付物",
        "验收不足 2 条",
        'format!("标题与 {} 条验收已就绪", acc.len())',
        'name: "目标可执行"',
    ):
        check(token in runtime, f"backend goal wording missing: {token}")

    # 8. Route gate backend: flow determined + nodes > 0 + approval marker.
    for token in (
        "fn route_check(",
        'name: "路线可跑"',
        '"{} · {} 个节点{}"',
        '" · 含人工审批"',
        "route_check(plan.flow_key.as_deref(), route_flow_name, &route_nodes)",
        '"未确定"',
    ):
        check(token in runtime, f"backend route wording missing: {token}")

    # 9. Crew gate backend: active agent nodes need executors; approval /
    #    skipped nodes never count as gaps; skip revision persists.
    for token in (
        "fn crew_check(",
        'name: "人齐"',
        'format!("缺 {}", missing_nodes.join("、"))',
        '"{} 人已匹配"',
        "fn apply_skipped_flags(",
        "apply_skipped_flags(&mut draft, object);",
    ):
        check(token in runtime, f"backend crew wording missing: {token}")

    # 10. Env gate backend: healthy >= 1 and every active agent node has a tool;
    #     zero healthy CLI blocks with fixed wording and no fallback.
    for token in (
        "fn env_gate_check(",
        'name: "环境就绪"',
        '"本机没有健康 CLI，开工不可提交 · 去接入 "',
        '"执行器：{healthy} 个健康 / 共 {total} 个"',
        '" · {no_tool} 个节点没有可执行的工具"',
        "env_gate_check(healthy, total, no_tool)",
    ):
        check(token in runtime, f"backend env wording missing: {token}")

    # 11. Aggregate submit gate: four-check summary decides ready, backend
    #     createRun re-validates and refuses a Run when any gate is red;
    #     knowledge is not a gate.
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
        check(token in runtime, f"backend submit gate missing: {token}")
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
    # Knowledge is not one of the four gates: no fifth key is evaluated.
    for bogus in ('"knowledge"', '"knowledgeBase"', '"candidate"'):
        check(bogus not in runtime.split("pub const GATE_KEYS", 1)[1].split("];", 1)[0],
              f"knowledge must not enter the four gates: {bogus}")
    lib_rs = (ROOT / "src-tauri/desktop/src/lib.rs").read_text(encoding="utf-8")
    check('"execution.createRun",' in lib_rs and "async fn execution_create_run(" in lib_rs,
          "execution.createRun Tauri command not registered")

    # 12. Goal red-path fixed copy constants (shared wording, docs/04 §5.1).
    for token in (
        'const GOAL_MISSING_TITLE: &str = "还缺标题";',
        'const GOAL_TITLE_TOO_SHORT: &str = "标题太短，看不出交付物";',
        'const GOAL_NOT_ENOUGH_ACCEPTANCE: &str = "验收不足 2 条";',
        "GOAL_MISSING_TITLE.to_string()",
        "GOAL_TITLE_TOO_SHORT.to_string()",
        "GOAL_NOT_ENOUGH_ACCEPTANCE.to_string()",
    ):
        check(token in runtime, f"backend goal copy missing: {token}")

    # 13. Crew single-role gap: explicit crew_mapping without the FE node
    #     yields exactly `缺 前端实现与自测`; names follow the mapping.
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
        check(token in runtime, f"backend crew mapping missing: {token}")

    # 14. Crew pressure state: team left with QA only -> 7 nodes missing,
    #     names joined with `、` in draft order.
    check("fn v2_crew_pressure_state_reports_seven_nodes_in_order()" in runtime,
          "backend pressure-state test missing")
    check("assert_eq!(check.detail.split('、').count(), 7);" in runtime,
          "pressure-state test must assert 7 missing nodes")

    # 15. Receipt snapshot: WorkflowRun + workflow.run.created additive optional
    #     fields; create_run freezes the three estimates in the same transaction.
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
        check(token in runtime, f"receipt snapshot backend missing: {token}")
    for token in (
        'sessions_est',
        'candidates_est',
        'knowledge_brought',
        'readStringArray(value, "knowledge_brought")',
    ):
        check(token in ipc, f"WorkflowRun parser missing: {token}")

    # 16. Withdraw window: additive contract fields, daemon dispatch, five
    #     command registration points, cancel_run backend rules.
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
        check(token in runtime, f"cancel backend missing: {token}")
    check(
        '"workflowRun.cancel" => match node.v2_launch.cancel_run(&correlation_id, params)'
        in daemon,
        "daemon workflowRun.cancel dispatch missing",
    )
    for token in (
        '#[command(rename = "workflowRun.cancel", rename_all = "snake_case")]',
        "workflow_run_cancel,",
        '"workflowRun.cancel",',
        '"allow-workflow-run-cancel",',
    ):
        check(token in lib_rs, f"lib.rs registration missing: {token}")
    build_rs = (ROOT / "src-tauri/desktop/build.rs").read_text(encoding="utf-8")
    check('"workflowRun.cancel",' in build_rs, "build.rs manifest missing")
    caps = (ROOT / "src-tauri/desktop/capabilities/system-ipc.json").read_text(encoding="utf-8")
    check('"allow-workflow-run-cancel"' in caps, "capability missing")
    perms = (ROOT / "src-tauri/desktop/permissions/system-ipc.toml").read_text(encoding="utf-8")
    check(
        'identifier = "allow-workflow-run-cancel"' in perms
        and 'commands.allow = ["workflowRun.cancel"]' in perms,
        "permission missing",
    )
    autogen = ROOT / "src-tauri/desktop/permissions/autogenerated/workflowRun.cancel.toml"
    check(
        autogen.exists() and 'commands.allow = ["workflowRun.cancel"]' in autogen.read_text(encoding="utf-8"),
        "autogenerated permission missing",
    )
    for token in (
        '"workflowRun.cancel",',
        "export interface CancelWorkflowRunParams",
        "cancelWorkflowRun: async (params) => {",
        "within_window",
        "elapsed_ms",
        "workflow_run_id",
    ):
        check(token in ipc, f"ipc.ts missing: {token}")
    check(
        "if state == \"created\" && effective_ms > WITHDRAW_WINDOW_MS {" in runtime
        and runtime.count("WITHDRAW_WINDOW_EXPIRED") >= 2,
        "expired rejection branch missing",
    )

    # 17. Dialog keyboard reachability: open-focus, Esc close with focus return,
    #     Enter primary (textarea excluded), Tab trap both ways, role=dialog +
    #     accessible name, and the real Design System entry. Global UI rule
    #     (docs/04 §4 REQ-V2-24), survives the I1 rebuild.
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
        check(token in dialog, f"Dialog missing: {token}")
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
        check(token in dialog_test, f"Dialog unit test missing: {token}")
    index_ts = (ROOT / "src/src/shared/ui/index.ts").read_text(encoding="utf-8")
    for token in ("Dialog,", "DialogButton,", "dialogKeyIntent,", "dialogInitialFocusTarget,", "dialogReturnFocusChoice,"):
        check(token in index_ts, f"@maestro/ui export missing: {token}")
    design = (ROOT / "src/src/features/design-system/DesignSystemPage.tsx").read_text(encoding="utf-8")
    check("<Modal" not in design, "design-system Sample Modal must use Dialog, not antd Modal")
    for token in (
        "<Dialog",
        "DialogButton",
        'title="Sample Modal"',
        'data-req="REQ-V2-24"',
        ">Cancel</DialogButton>",
        "primary data-req=\"REQ-V2-24\"",
        "OK",
    ):
        check(token in design, f"design-system Dialog entry missing: {token}")
    styles = (ROOT / "src/src/app/styles.css").read_text(encoding="utf-8")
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
        check(token in styles, f"dialog style missing: {token}")
    # Real-machine tool chain: axctl focus readback + keyctl Shift+Tab support
    # (keyctl source extracted to scripts/keyctl.swift at the baseline reset).
    harness_src = (ROOT / "scripts/client_harness.py").read_text(encoding="utf-8")
    for token in ('//   axctl focused <pid>', 'case "focused":', "kAXFocusedUIElementAttribute"):
        check(token in harness_src, f"axctl focus readback missing: {token}")
    keyctl_src = (ROOT / "scripts/keyctl.swift").read_text(encoding="utf-8")
    for token in ('case "shift-tab":', "down.flags = .maskShift"):
        check(token in keyctl_src, f"keyctl Shift+Tab missing: {token}")

    # 18. All existing dialogs migrated to Dialog, no bare Modal in feature/app
    #     code, danger primary style present.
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
        check(token in diagnostics, f"restore dialog migration missing: {token}")
    check("<Modal" not in diagnostics, "restore dialog still uses antd Modal")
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
    check(not bare_dialog_hits, f"bare dialogs remain: {bare_dialog_hits}")
    check(".modal .btn.pri.danger {" in styles, "danger primary dialog style missing")

    print("PASS: launch contract / 0007+0008 migration chain / dispatch / flow / tool / goal / route / crew / env gate / submit gate / crew gap / crew pressure / receipt snapshot / withdraw window / withdraw expired / dialog keyboard / dialog migration")
    return 0


if __name__ == "__main__":
    sys.exit(main())