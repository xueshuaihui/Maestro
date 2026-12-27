#!/usr/bin/env python3
"""V2.0 real-client GUI verification with prototype interaction parity.

Uses the same real macOS AXUIElement driver and real release binary as
scripts/client_harness.py; never mocks, never calls IPC/API in place of GUI.
For each slice it writes evidence/REQ-V2-<slice>/{report.json,gate.json,
prototype-diff.md,screenshots/*,logs/*}.
"""
from __future__ import annotations

import argparse
import json
import os
import re
import sqlite3
import shutil
import socket
import subprocess
import sys
import time
from contextlib import contextmanager
from datetime import datetime, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))
import client_harness as harness  # noqa: E402
import m0_smoke  # noqa: E402

BASELINE = Path("/Users/xuesh/WorkBuddy/2026-12-22-21-55-14/V2.0-原型交互对照基线.json")
SHOT = Path(
    "/Users/xuesh/Library/Application Support/Doubao/Default/.doubao/agent_mode/"
    "workspace/.skills/html/scripts/shot.py"
)
VERSION = "V2.0.0"
INPUT = "对账页要支持差异导出，5 万行以内 3 秒出结果"
UPDATES_STATE = (
    Path.home() / "Library/Application Support/local.maestro.desktop/runtime/updates/state"
)
PACK_POINTERS = ("active.json", "boot.json")
_active_process: list = []

# Prototype FLOWS keyword sentences used by slice 03.2.
FLOW_INPUTS = [
    ("A", "对账页要支持差异导出", "需求驱动", "WF-001", 9, "高"),
    ("B", "补齐回归用例基线", "用例驱动", "WF-002", 6, "高"),
    ("C", "线上接口超时故障修复", "问题驱动", "WF-003", 4, "高"),
    ("D", "权限整改与合规审计", "合规与治理", "WF-002", 4, "高"),
]

ANCHOR_TOKENS = {
    "#plainInput": "一句话输入",
    "#genDraft": "生成开工方案",
    "#launchChecks": "四检（开工页同源，随本机状态变）：",
    "#draftTitle": "标题（可以改；没有一个必填项）",
    "#draftAcc": "验收（每条一行，goal 要求 ≥2 条）",
    "#nodeList": "节点 × 人 × 工具",
    "#draftReadyBadge": "未全绿",
    "#checks": "目标可执行",
    "#wizFlow-A": "需求驱动",
    "#wizFlow-B": "用例驱动",
    "#wizFlow-C": "问题驱动",
    "#wizFlow-D": "合规与治理",
    "#nodeRow-N1..N9": "节点 × 人 × 工具 9 个节点 = 8 Agent + 1 人工审批",
    "#wizFlow-A/B/C/D": "切换流程（可改建议，非结论）",
    "#lc-acc": "acc 3 条验收",
    "#reviseInput": "一句话修订",
    "#reviseApply": "改这一处",
    "#check-acc": "3 条验收已就绪",
    "#lc-crew": "crew 7 人匹配",
    "#check-crew": "7 人已匹配",
    "#emp-N1..N9": "人工节点（审批人：产品）",
    "#tool-N1..N9": "自动（按能力上浮）",
    "#toolBadge-N1..N9": "Cursor Agent",
    "#why-N1..N9": "为什么是它：",
    "#lc-env": "env 3 个健康 CLI",
    "#check-env": "执行器：3 个健康 / 共 5 个",
    "#lc-goal": "goal 缺标题",
    "#check-goal": "目标可执行",
    "#check-route": "路线可跑",
    "#nodeRow-N4": "前端实现与自测",
    "#envFail": "env 阻断：",
    "#launchBtn": "开工 ⌘↵",
    "知识不进四检卡": "知识库为空、候选未审核，都不阻断开工；它只影响开工后上下文里有什么。",
    "#redBtns [data-act=red][data-id=goal]": "清空标题 → goal 红（还缺标题）",
    "#redBtns [data-act=red][data-id=acc]": "只留 1 条验收 → goal 红（验收不足）",
    "#redBtns [data-act=red][data-id=crew]": "前端岗位没人 → 只有「前端实现与自测」缺人 → crew 红",
    "#emp-N4": "无匹配岗位",
    "#redBtns [data-act=red][data-id=crewAll]": "前端/后端/架构/产品/运维全部无候选 → 7 个节点缺岗",
    "#redBtns [data-act=red][data-id=env]": "5 条全不健康 → env 红（硬门，无兜底）",
    "#redReset": "复原（四检回全绿）",
    "#launchStrip": "✓ 已开工",
    "#stripRunId": "RUN-",
    "#stripMetrics": "（目标 ≤ 90 s）· 必填 0",
    "#estSessions": "个宿主会话",
    "#estKnowledge": "已审知识带入",
    "#estKnowledgeIds": "K-001 · K-006 · K-002 · K-003",
    "#estCandidates": "知识候选预估",
    "#undoBtn": "撤回（剩",
    "#ff99": "快进 9.9s",
    "#ff101": "快进 10.1s",
    "#undoCount": "撤回窗口",
    "#undoneNotice": "已撤回 ",
    "#metricsBar": "必填",
    "#mReq": "必填",
    "#mIn": "输入",
    "#mClick": "点击",
    "#mUsed": "已用",
    "#mGoal": "目标 ≤ 90 s（标签）",
    "#mFrozen": "已定格 · 提交时",
    "#modal": "Sample Modal",
    ".mf .btn.pri": "OK",
}


def stamp() -> str:
    return datetime.now(timezone.utc).isoformat()


def evidence_fields() -> dict[str, str]:
    return {"ts": stamp(), "version": VERSION, "producer": "scripts/v2_launch_gui_demo.py"}


def run(runner: harness.Runner, cmd: list[str], cwd: Path | None = None):
    return runner.run(cmd, cwd=str(cwd) if cwd else None)


SEED_TEAM_VERSION = "tv-v2-standard"
SEED_EMPLOYEES = [
    ("E1-v2", "小深", "builtin:product_manager"),
    ("E2-v2", "架构师", "builtin:backend_engineer"),
    ("E3-v2", "前端工程师 A", "builtin:frontend_engineer"),
    ("E4-v2", "后端工程师 A", "builtin:backend_engineer"),
    ("E5-v2", "QA 工程师 A", "builtin:qa_engineer"),
    ("E6-v2", "评审 B", "builtin:product_manager"),
    ("E7-v2", "发布经理 C", "builtin:technical_support"),
]


def seed_standard_team() -> dict:
    """Create a real 7-employee standard team in the live app DB as a GUI fixture."""
    db_path = Path.home() / "Library/Application Support/local.maestro.desktop/maestro.db"
    conn = sqlite3.connect(str(db_path))
    try:
        conn.execute(
            "INSERT OR IGNORE INTO team_definitions (team_id,name,status,created_at,updated_at) "
            "VALUES ('team-v2-standard','V2 标准团队','published','t','t')"
        )
        conn.execute(
            "INSERT OR IGNORE INTO team_versions "
            "(team_version_id,team_id,version_no,description,status,created_at,published_at) "
            "VALUES (?, 'team-v2-standard', 1, '', 'published','t','t')",
            (SEED_TEAM_VERSION,),
        )
        for idx, (emp_id, name, role_id) in enumerate(SEED_EMPLOYEES, start=1):
            conn.execute(
                "INSERT OR IGNORE INTO employee_profiles "
                "(employee_id,display_name,enabled,created_at,updated_at) VALUES (?,?,1,'t','t')",
                (emp_id, name),
            )
            conn.execute(
                "INSERT OR IGNORE INTO employee_role_qualifications "
                "(employee_id,role_id,qualification_source,granted_at) VALUES (?,?,'v2-fixture','t')",
                (emp_id, role_id),
            )
            conn.execute(
                "INSERT OR IGNORE INTO team_version_members "
                "(team_member_id,team_version_id,employee_id,priority,is_backup,enabled) "
                "VALUES (?,?,?,?,0,1)",
                (f"tm-v2-{idx}", SEED_TEAM_VERSION, emp_id, idx),
            )
        conn.commit()
    finally:
        conn.close()
    return {"team_version": SEED_TEAM_VERSION, "employees": len(SEED_EMPLOYEES)}


def set_fe_qualification(enabled: bool) -> None:
    """Temporarily remove / restore the FE role qualification to test gap handling."""
    db_path = Path.home() / "Library/Application Support/local.maestro.desktop/maestro.db"
    conn = sqlite3.connect(str(db_path))
    try:
        if enabled:
            conn.execute(
                "INSERT OR IGNORE INTO employee_role_qualifications "
                "(employee_id,role_id,qualification_source,granted_at) "
                "VALUES ('E3-v2','builtin:frontend_engineer','v2-fixture','t')"
            )
        else:
            conn.execute(
                "DELETE FROM employee_role_qualifications "
                "WHERE employee_id='E3-v2' AND role_id='builtin:frontend_engineer'"
            )
        conn.commit()
    finally:
        conn.close()


CLI_FIXTURE = [
    ("v2-cli-dsh", "dsh", "DeepSeek Harness", "discovered", "healthy", "valid", "available",
     {"files": True, "terminal": True, "resume": True, "ide": False}, 1),
    ("v2-cli-cursor", "cursor", "Cursor Agent", "discovered", "healthy", "valid", "available",
     {"files": True, "terminal": True, "resume": True, "ide": True}, 1),
    ("v2-cli-codex", "codex", "Codex CLI", "discovered", "healthy", "valid", "available",
     {"files": True, "terminal": True, "resume": False, "ide": False}, 1),
    ("v2-cli-claude", "claude", "Claude Code", "discovered", "unhealthy", "expired", "available",
     {"files": True, "terminal": True, "resume": True, "ide": True}, 1),
    ("v2-cli-wb", "codebuddy", "WorkBuddy Code", "discovered", "healthy", "valid", "unsupported",
     {"files": True, "terminal": True, "resume": True, "ide": True}, 1),
]


@contextmanager
def prototype_cli_fixture():
    """Mirror the prototype's five executors in the live DB for slice 03.5."""
    db_path = Path.home() / "Library/Application Support/local.maestro.desktop/maestro.db"
    conn = sqlite3.connect(str(db_path))
    disabled: list[str] = []
    try:
        disabled = [row[0] for row in conn.execute(
            "SELECT installation_id FROM cli_installations WHERE enabled = 1"
        ).fetchall()]
        conn.execute("UPDATE cli_installations SET enabled = 0 WHERE enabled = 1")
        conn.execute("DELETE FROM cli_installations WHERE source = 'v2-fixture'")
        for idx, (iid, kind, name, discovery, health, auth, adapter, caps, enabled) in enumerate(CLI_FIXTURE):
            conn.execute(
                "INSERT INTO cli_installations "
                "(installation_id, cli_kind, display_name, executable_path, normalized_version, "
                " version_raw, fingerprint, discovery_state, health_state, auth_state, adapter_state, "
                " protocol_versions_json, capability_snapshot_json, source, enabled, created_at, updated_at) "
                "VALUES (?,?,?,?,?,?,?,?,?,?,?,'[\"1\"]',?,'v2-fixture',?,'t','t')",
                (iid, kind, name, f"/fixture/{iid}", "fixture", "fixture", f"fp-{iid}",
                 discovery, health, auth, adapter, json.dumps(caps), enabled),
            )
        conn.commit()
        yield {"rows": len(CLI_FIXTURE), "disabled_existing": len(disabled)}
    finally:
        conn.execute("DELETE FROM cli_installations WHERE source = 'v2-fixture'")
        if disabled:
            placeholders = ",".join("?" for _ in disabled)
            conn.execute(
                f"UPDATE cli_installations SET enabled = 1 WHERE installation_id IN ({placeholders})",
                disabled,
            )
        conn.commit()
        conn.close()


def set_fixture_cli_unhealthy() -> None:
    db_path = Path.home() / "Library/Application Support/local.maestro.desktop/maestro.db"
    conn = sqlite3.connect(str(db_path))
    try:
        conn.execute(
            "UPDATE cli_installations SET health_state = 'unhealthy', auth_state = 'expired' "
            "WHERE source = 'v2-fixture'"
        )
        conn.commit()
    finally:
        conn.close()


def set_fixture_cli_healthy() -> None:
    """Restore each fixture CLI to its original health/auth state."""
    db_path = Path.home() / "Library/Application Support/local.maestro.desktop/maestro.db"
    conn = sqlite3.connect(str(db_path))
    try:
        for iid, health, auth in (
            ("v2-cli-dsh", "healthy", "valid"),
            ("v2-cli-cursor", "healthy", "valid"),
            ("v2-cli-codex", "healthy", "valid"),
            ("v2-cli-claude", "unhealthy", "expired"),
            ("v2-cli-wb", "healthy", "valid"),
        ):
            conn.execute(
                "UPDATE cli_installations SET health_state = ?, auth_state = ? "
                "WHERE installation_id = ?",
                (health, auth, iid),
            )
        conn.commit()
    finally:
        conn.close()


def clear_knowledge_tables() -> dict:
    """Empty the knowledge base and candidate versions (not a launch gate).

    Used by slice 04.5 to prove that an empty knowledge base and zero
    reviewed candidates never block the four gates: counts are recorded
    before/after and restored is not needed because the rows are fixtures.
    """
    db_path = Path.home() / "Library/Application Support/local.maestro.desktop/maestro.db"
    conn = sqlite3.connect(str(db_path))
    try:
        entries = int(conn.execute("SELECT COUNT(*) FROM knowledge_entries").fetchone()[0])
        candidates = int(
            conn.execute(
                "SELECT COUNT(*) FROM knowledge_versions WHERE state = 'candidate'"
            ).fetchone()[0]
        )
        conn.execute("DELETE FROM knowledge_versions")
        conn.execute("DELETE FROM knowledge_entries")
        conn.commit()
        entries_after = int(conn.execute("SELECT COUNT(*) FROM knowledge_entries").fetchone()[0])
        candidates_after = int(
            conn.execute(
                "SELECT COUNT(*) FROM knowledge_versions WHERE state = 'candidate'"
            ).fetchone()[0]
        )
        return {
            "entries_before": entries,
            "candidates_before": candidates,
            "entries_after": entries_after,
            "candidates_after": candidates_after,
        }
    finally:
        conn.close()


def work_item_revision_no(plan_id: str) -> int:
    """Current optimistic revision of the Work Item behind a plan row."""
    db_path = Path.home() / "Library/Application Support/local.maestro.desktop/maestro.db"
    conn = sqlite3.connect(str(db_path))
    try:
        row = conn.execute(
            "SELECT wi.current_revision_no FROM work_items wi "
            "JOIN execution_plans ep ON ep.work_item_id = wi.work_item_id "
            "WHERE ep.execution_plan_id = ?",
            (plan_id,),
        ).fetchone()
        if not row:
            raise RuntimeError(f"no work item for plan {plan_id}")
        return int(row[0])
    finally:
        conn.close()


def ipc_call(method: str, params: dict, cid: str) -> dict:
    """One direct loopback JSON-RPC call to the real daemon (bypasses the UI)."""
    runtime = UPDATES_STATE.parent.parent
    record = json.loads((runtime / "daemon.json").read_text(encoding="utf-8"))
    envelope = {
        "auth": record["token"],
        "request": {"jsonrpc": "2.0", "id": cid, "method": method, "params": params},
    }
    with socket.create_connection(("127.0.0.1", int(record["port"])), timeout=10) as sock:
        sock.sendall((json.dumps(envelope) + "\n").encode())
        data = b""
        while not data.endswith(b"\n"):
            chunk = sock.recv(65536)
            if not chunk:
                break
            data += chunk
    shell = json.loads(data.decode())
    return shell.get("response", shell)


def workflow_run_count() -> int:
    db_path = Path.home() / "Library/Application Support/local.maestro.desktop/maestro.db"
    conn = sqlite3.connect(str(db_path))
    try:
        return int(conn.execute("SELECT COUNT(*) FROM workflow_runs").fetchone()[0])
    finally:
        conn.close()


KNOWLEDGE_FIXTURE = [
    ("K-001", "domain_rule", "对账以财务确认时间为准", ["A", "C", "D"], "approved", "2026-12-18T00:00:00Z"),
    ("K-006", "domain_rule", "会员等级有效期按自然月", ["A"], "approved", "2026-12-19T00:00:00Z"),
    ("K-002", "implementation_pattern", "对账页复用数据表与导出组件", ["A"], "approved", "2026-12-20T00:00:00Z"),
    ("K-003", "testing_pattern", "5 万行差异比对性能基线", ["A", "B"], "approved", "2026-12-21T00:00:00Z"),
    ("K-004", "domain_rule", "退款冲正的时间归属", ["A", "C"], "candidate", "2026-12-22T00:00:00Z"),
]


def seed_knowledge_fixture() -> dict:
    """Seed approved/candidate knowledge mirroring the prototype KNOWLEDGE list."""
    db_path = Path.home() / "Library/Application Support/local.maestro.desktop/maestro.db"
    conn = sqlite3.connect(str(db_path))
    try:
        conn.execute(
            "DELETE FROM knowledge_versions WHERE knowledge_entry_id NOT IN ("
            + ",".join("?" for _ in KNOWLEDGE_FIXTURE)
            + ")",
            [row[0] for row in KNOWLEDGE_FIXTURE],
        )
        conn.execute(
            "DELETE FROM knowledge_entries WHERE knowledge_entry_id NOT IN ("
            + ",".join("?" for _ in KNOWLEDGE_FIXTURE)
            + ")",
            [row[0] for row in KNOWLEDGE_FIXTURE],
        )
        for kid, category, title, flows, state, created in KNOWLEDGE_FIXTURE:
            conn.execute(
                "INSERT OR REPLACE INTO knowledge_entries "
                "(knowledge_entry_id, project_id, knowledge_key, category, title, "
                " applicability_json, sensitivity, state, created_at, updated_at) "
                "VALUES (?,?,?,?,?,?,?,?,?,?)",
                (kid, "project-m0", f"k.{kid.lower()}", category, title,
                 json.dumps({"flows": flows}), "project", "active", created, created),
            )
            approved = state == "approved"
            conn.execute(
                "INSERT OR REPLACE INTO knowledge_versions "
                "(knowledge_version_id, knowledge_entry_id, version_no, state, summary, "
                " content_hash, created_by, reviewer_employee_id, reviewed_at, created_at) "
                "VALUES (?,?,?,?,?,?,?,?,?,?)",
                (f"kv-{kid}", kid, 1, state, title, f"hash-{kid}",
                 "E1-v2" if approved else "E5-v2",
                 "E6-v2" if approved else None,
                 created if approved else None, created),
            )
        conn.commit()
        entries = int(conn.execute("SELECT COUNT(*) FROM knowledge_entries").fetchone()[0])
        approved_count = int(
            conn.execute("SELECT COUNT(*) FROM knowledge_versions WHERE state='approved'").fetchone()[0]
        )
        return {"entries": entries, "approved": approved_count}
    finally:
        conn.close()


def latest_submit_snapshot() -> dict:
    """Read the newest workflow_runs row + revision snapshot + created event."""
    db_path = Path.home() / "Library/Application Support/local.maestro.desktop/maestro.db"
    conn = sqlite3.connect(str(db_path))
    conn.row_factory = sqlite3.Row
    try:
        run = conn.execute(
            "SELECT workflow_run_id, work_item_id, work_item_revision_id, state, run_no "
            "FROM workflow_runs ORDER BY rowid DESC LIMIT 1"
        ).fetchone()
        if run is None:
            raise RuntimeError("no workflow_runs row")
        rev = conn.execute(
            "SELECT title, acceptance_criteria_json, executor_plan_json, "
            "workflow_snapshot_json, team_snapshot_json "
            "FROM work_item_revisions WHERE work_item_revision_id = ?1",
            (run["work_item_revision_id"],),
        ).fetchone()
        ev = conn.execute(
            "SELECT payload_json FROM events "
            "WHERE event_type='workflow.run.created' AND aggregate_id = ?1 "
            "ORDER BY rowid DESC LIMIT 1",
            (run["workflow_run_id"],),
        ).fetchone()
        return {
            "run": dict(run),
            "revision_title": rev["title"] if rev else None,
            "acceptance_criteria_json": rev["acceptance_criteria_json"] if rev else None,
            "executor_plan": json.loads(rev["executor_plan_json"]) if rev and rev["executor_plan_json"] else None,
            "workflow_snapshot": json.loads(rev["workflow_snapshot_json"]) if rev and rev["workflow_snapshot_json"] else None,
            "team_snapshot": json.loads(rev["team_snapshot_json"]) if rev and rev["team_snapshot_json"] else None,
            "event_payload": json.loads(ev["payload_json"]) if ev else None,
        }
    finally:
        conn.close()


def latest_run_row() -> dict:
    db_path = Path.home() / "Library/Application Support/local.maestro.desktop/maestro.db"
    conn = sqlite3.connect(str(db_path))
    conn.row_factory = sqlite3.Row
    try:
        row = conn.execute(
            "SELECT workflow_run_id, state, run_no, ended_at FROM workflow_runs "
            "ORDER BY rowid DESC LIMIT 1"
        ).fetchone()
        if row is None:
            raise RuntimeError("no workflow_runs row")
        return dict(row)
    finally:
        conn.close()


def run_state_of(run_id: str) -> str | None:
    db_path = Path.home() / "Library/Application Support/local.maestro.desktop/maestro.db"
    conn = sqlite3.connect(str(db_path))
    try:
        row = conn.execute(
            "SELECT state FROM workflow_runs WHERE workflow_run_id = ?1", (run_id,)
        ).fetchone()
        return row[0] if row else None
    finally:
        conn.close()


def plan_state_of(plan_id: str) -> str | None:
    db_path = Path.home() / "Library/Application Support/local.maestro.desktop/maestro.db"
    conn = sqlite3.connect(str(db_path))
    try:
        row = conn.execute(
            "SELECT state FROM execution_plans WHERE execution_plan_id = ?1", (plan_id,)
        ).fetchone()
        return row[0] if row else None
    finally:
        conn.close()


@contextmanager
def no_fixture():
    yield None


def latest_plan_row() -> dict:
    """Read the most recent execution_plans row (GUI fixtures for slice 04.2)."""
    db_path = Path.home() / "Library/Application Support/local.maestro.desktop/maestro.db"
    conn = sqlite3.connect(str(db_path))
    try:
        row = conn.execute(
            "SELECT execution_plan_id, flow_key, draft_json FROM execution_plans "
            "ORDER BY rowid DESC LIMIT 1"
        ).fetchone()
        if not row:
            raise RuntimeError("no execution_plans row to use as route fixture")
        return {"id": row[0], "flow_key": row[1], "draft_json": row[2]}
    finally:
        conn.close()


def update_plan_row(plan_id: str, flow_key: str, draft_json: str) -> None:
    db_path = Path.home() / "Library/Application Support/local.maestro.desktop/maestro.db"
    conn = sqlite3.connect(str(db_path))
    try:
        conn.execute(
            "UPDATE execution_plans SET flow_key = ?, draft_json = ? WHERE execution_plan_id = ?",
            (flow_key, draft_json, plan_id),
        )
        conn.commit()
    finally:
        conn.close()


def launch_client(
    runner: harness.Runner,
    binary: Path,
    evidence: Path,
    tag: str,
    session: "GuiSession",
) -> None:
    """Relaunch the real client after a DB fixture, reusing the same GUI session."""
    process = runner.popen(
        [str(binary)],
        cwd=str(ROOT),
        stdout_path=str(evidence / "logs" / f"client-{tag}-stdout.log"),
        stderr_path=str(evidence / "logs" / f"client-{tag}-stderr.log"),
    )
    _active_process.clear()
    _active_process.append(process)
    session.pid = process.pid
    for _ in range(60):
        if "AXWindow" in session.refresh() and "Maestro Daemon · 已连接" in session.dump:
            break
        time.sleep(0.5)
    if "AXWindow" not in session.dump:
        raise RuntimeError(f"real client AXWindow never appeared after relaunch ({tag})")


def stop_client(runner: harness.Runner, binary: Path) -> None:
    if _active_process:
        harness.cleanup_process(runner, _active_process[0], binary)
        _active_process.clear()
    clear_stale_daemon_publication()


def clear_stale_daemon_publication() -> None:
    """Clean crash evidence from a previous harness-killed client before launching.

    The product deliberately blocks daemon respawn on a stale publication
    (PCR-I1.1-015-003). This verification harness terminates the client between
    scenarios, so before each launch it removes the publication only when its
    recorded pid is provably dead, preserving the stale lock as evidence.
    """
    runtime = UPDATES_STATE.parent.parent
    pub = runtime / "daemon.json"
    if not pub.is_file():
        return
    try:
        data = json.loads(pub.read_text(encoding="utf-8"))
        pid = int(data.get("pid", 0))
        if pid > 0:
            os.kill(pid, 0)
            return  # live daemon: do not touch
    except (OSError, ValueError, TypeError):
        pass
    pub.unlink(missing_ok=True)
    lock = runtime / "daemon.lock"
    if lock.is_file():
        lock.rename(runtime / f"daemon.lock.stale-{time.time_ns()}-{os.getpid()}-0")


@contextmanager
def builtin_ui_only():
    """Temporarily stash the active remote runtime pack pointer so the real
    release binary serves the built-in UI compiled from local src/.
    """
    stash = Path("/tmp") / f"maestro-v2-pack-{time.time_ns()}"
    stash.mkdir(parents=True, exist_ok=True)
    moved: list[tuple[Path, Path]] = []
    for name in PACK_POINTERS:
        src = UPDATES_STATE / name
        if src.is_file():
            dst = stash / name
            shutil.move(str(src), str(dst))
            moved.append((src, dst))
    try:
        yield bool(moved)
    finally:
        for src, dst in moved:
            shutil.move(str(dst), str(src))
        shutil.rmtree(stash, ignore_errors=True)


class GuiSession:
    def __init__(self, runner: harness.Runner, axctl: str, keyctl: Path, pid: int, evidence: Path):
        self.runner = runner
        self.axctl = axctl
        self.keyctl = keyctl
        self.pid = pid
        self.evidence = evidence
        self.steps: list[dict] = []
        self.dump = ""
        self.flow_dumps: dict[str, str] = {}
        self.switch_dump = ""
        self.reloaded_dump = ""
        self.phase_dumps: dict[str, str] = {}

    def refresh(self) -> str:
        self.dump = run(self.runner, [self.axctl, "dump", str(self.pid), "80"]).stdout
        return self.dump

    def press(self, target: str, expects: list[str]) -> None:
        result = None
        for _ in range(30):
            found = run(self.runner, [self.axctl, "find", str(self.pid), target]).stdout
            if any(
                ("AXButton" in line or "AXMenuItem" in line) and f"T=[{target}]" in line
                for line in found.splitlines()
            ):
                result = run(self.runner, [self.axctl, "press", str(self.pid), target])
                if result.returncode == 0:
                    break
            time.sleep(0.5)
        if result is None:
            result = run(self.runner, [self.axctl, "press", str(self.pid), target])
        missing = expects
        for _ in range(20):
            self.refresh()
            missing = [token for token in expects if token not in self.dump]
            if not missing:
                break
            time.sleep(0.5)
        self.steps.append({
            "action": "press", "target": target, "exit": result.returncode,
            "expect_contains": expects, "missing": missing,
            "verdict": "PASS" if result.returncode == 0 and not missing else "FAIL",
        })

    def press_desc(self, needle: str, expects: list[str]) -> None:
        """Press an element whose AX title or description contains `needle`."""
        found = run(self.runner, [self.axctl, "find", str(self.pid), needle]).stdout
        titles = [m.group(1) for m in re.finditer(r"T=\[([^\]]*)\]", found) if needle in m.group(1)]
        descs = [m.group(1) for m in re.finditer(r"D=\[([^\]]*)\]", found) if needle in m.group(1)]
        if titles:
            target = titles[0]
            result = run(self.runner, [self.axctl, "press", str(self.pid), target])
        elif descs:
            target = descs[0]
            result = run(self.runner, [self.axctl, "pressdesc", str(self.pid), target])
        else:
            target = needle
            result = run(self.runner, [self.axctl, "pressdesc", str(self.pid), target])
        missing = expects
        for _ in range(20):
            self.refresh()
            missing = [token for token in expects if token not in self.dump]
            if not missing:
                break
            time.sleep(0.4)
        self.steps.append({
            "action": "press_desc", "target": target, "exit": result.returncode,
            "expect_contains": expects, "missing": missing,
            "verdict": "PASS" if result.returncode == 0 and not missing else "FAIL",
        })

    def shortcut(self, key: str, expects: list[str], label: str) -> None:
        """Send a real keyboard shortcut (e.g. Cmd+Return) to the client."""
        run(self.runner, [str(self.keyctl), "activate", str(self.pid)])
        result = run(self.runner, [str(self.keyctl), key])
        missing: list[str] = expects
        for _ in range(20):
            time.sleep(0.5)
            self.refresh()
            missing = [token for token in expects if token not in self.dump]
            if not missing:
                break
        self.steps.append({
            "action": "shortcut", "target": label, "key": key,
            "exit": result.returncode, "expect_contains": expects, "missing": missing,
            "verdict": "PASS" if result.returncode == 0 and not missing else "FAIL",
        })

    def focus_and_clear(self, target: str) -> bool:
        """Focus a field via AX then clear it with real CGEvent keystrokes."""
        run(self.runner, [str(self.keyctl), "activate", str(self.pid)])
        focused = False
        for _ in range(20):
            found = run(self.runner, [str(self.axctl), "find", str(self.pid), target]).stdout
            if target in found:
                r = run(self.runner, [str(self.axctl), "press", str(self.pid), target])
                if r.returncode == 0:
                    focused = True
                    break
            time.sleep(0.5)
        run(self.runner, [str(self.keyctl), "clear"])
        return focused

    def type_into(self, target: str, value: str) -> None:
        """Focus a controlled React input via AX and type real CGEvent
        keystrokes so React's onChange actually fires."""
        focused = self.focus_and_clear(target)
        typed = run(self.runner, [str(self.keyctl), "type", value]) if value else None
        time.sleep(0.5)
        self.refresh()
        ok_exit = typed is None or typed.returncode == 0
        readback = (value == "") or (value in self.dump)
        self.steps.append({
            "action": "type_into", "target": target, "value": value,
            "exit": 0 if typed is None else typed.returncode, "focused": focused,
            "readback": readback,
            "verdict": "PASS" if focused and ok_exit and readback else "FAIL",
        })

    def type_lines(self, target: str, lines: list[str]) -> None:
        """Focus, clear, then type multiple lines separated by real Return keys."""
        focused = self.focus_and_clear(target)
        codes: list[int] = []
        for idx, line in enumerate(lines):
            if idx > 0:
                codes.append(run(self.runner, [str(self.keyctl), "key", "Return"]).returncode)
            if line:
                codes.append(run(self.runner, [str(self.keyctl), "type", line]).returncode)
        time.sleep(0.5)
        self.refresh()
        readback = all(line in self.dump for line in lines)
        self.steps.append({
            "action": "type_lines", "target": target, "value": lines,
            "exit": codes, "focused": focused, "readback": readback,
            "verdict": "PASS" if focused and all(c == 0 for c in codes) and readback else "FAIL",
        })

    def dump_read(
        self, expects: list[str], label: str, absent: list[str] | None = None
    ) -> None:
        self.refresh()
        missing = [token for token in expects if token not in self.dump]
        unexpected = [token for token in (absent or []) if token in self.dump]
        self.steps.append({
            "action": "dump_read", "target": label,
            "expect_contains": expects, "missing": missing,
            "expect_absent": absent or [], "unexpected": unexpected,
            "verdict": "PASS" if not missing and not unexpected else "FAIL",
        })

    def focused(self) -> str:
        """AX readback of the focused UI element (REQ-V2-24 keyboard checks)."""
        result = run(self.runner, [self.axctl, "focused", str(self.pid)])
        return result.stdout.strip() if result.returncode == 0 else ""

    def key(self, name: str) -> int:
        """Send a real key (Tab / shift-tab / Return / Escape) via CGEvent."""
        argv = [str(self.keyctl), "shift-tab"] if name == "shift-tab" else [str(self.keyctl), "key", name]
        return run(self.runner, argv).returncode

    def screenshot(self, name: str) -> None:
        dest = self.evidence / "screenshots" / name
        result = run(self.runner, ["screencapture", "-x", str(dest)])
        self.steps.append({
            "action": "screenshot", "target": name, "exit": result.returncode,
            "bytes": dest.stat().st_size if dest.exists() else 0,
            "verdict": "PASS" if result.returncode == 0 and dest.exists() and dest.stat().st_size > 0 else "FAIL",
        })


def parse_metrics_dump(dump: str) -> dict:
    """Read the five #metricsBar slots from an axctl dump (ordered V= texts)."""
    values = re.findall(r"V=\[([^\]]*)\]", dump)
    for i in range(len(values) - 11):
        if (
            values[i] == "必填"
            and values[i + 2] == "输入"
            and values[i + 4] == "次"
            and values[i + 5] == "点击"
            and values[i + 7] == "次"
            and values[i + 8] == "已用"
            and values[i + 10] == "秒"
            and values[i + 11] == "目标 ≤ 90 s（标签）"
        ):
            return {
                "req": values[i + 1],
                "inputs": values[i + 3],
                "clicks": values[i + 6],
                "used": values[i + 9],
                "goal": values[i + 11],
                "over_badge": "超 90 s" in values[i + 12 : i + 14],
            }
    return {}


def parse_frozen_badge(dump: str) -> str | None:
    match = re.search(r"V=\[已定格 · 提交时 (\d+\.\d) s\]", dump)
    return match.group(1) if match else None


def parse_strip_metrics(dump: str) -> dict:
    match = re.search(
        r"V=\[用时 (\d+\.\d) s（目标 ≤ 90 s）· 必填 0 · 输入 (\d+) 次 · 点击 (\d+) 次\]",
        dump,
    )
    if not match:
        return {}
    return {"elapsed": match.group(1), "inputs": match.group(2), "clicks": match.group(3)}


def parse_focused(text: str) -> dict:
    """Parse `axctl focused` output (`AXButton T=[OK] D=[] ...`)."""
    match = re.match(r"^(AX\w+)\s+T=\[([^\]]*)\]", (text or "").strip())
    return {"role": match.group(1) if match else "", "title": match.group(2) if match else "", "raw": (text or "").strip()}


def run_gui_scenario(
    session: GuiSession,
    slice_id: str,
    binary: Path,
    runner: harness.Runner,
    evidence: Path,
) -> None:
    session.press("需求工作台", ["一句话开工", "生成开工方案"])
    if slice_id == "03.3":
        session.type_into("一句话输入", "对账页要支持差异导出")
        session.press("生成开工方案", ["acc 3 条验收", "3 条验收已就绪", "对账差异清单可导出"])
        session.phase_dumps["default"] = session.dump
        session.screenshot("v2-03.3-default.png")
        session.type_into("一句话修订", "只留一条验收")
        session.press("改这一处", ["acc 1 条验收", "验收不足 2 条", "未全绿"])
        session.phase_dumps["one"] = session.dump
        session.screenshot("v2-03.3-one-acc.png")
        session.type_into("一句话修订", "再加一条验收：导出要带时间戳")
        session.press("改这一处", ["acc 2 条验收", "2 条验收已就绪", "导出要带时间戳"])
        session.phase_dumps["two"] = session.dump
        session.screenshot("v2-03.3-two-acc.png")
        # Relaunch real client: verify DB-backed draft survives reload.
        old = runner.popen  # keep runner handle stable
        harness.cleanup_process(runner, _active_process[0], binary)
        clear_stale_daemon_publication()
        process = old(
            [str(binary)],
            cwd=str(ROOT),
            stdout_path=str(evidence / "logs" / "client-reload-stdout.log"),
            stderr_path=str(evidence / "logs" / "client-reload-stderr.log"),
        )
        _active_process[0] = process
        session.pid = process.pid
        for _ in range(60):
            if "AXWindow" in session.refresh() and "Maestro Daemon · 已连接" in session.dump:
                break
            time.sleep(0.5)
        session.press("需求工作台", ["一句话开工", "生成开工方案"])
        session.dump_read(["acc 2 条验收", "导出要带时间戳"], "restored-after-daemon")
        session.dump_read(
            ["acc 2 条验收", "导出要带时间戳", "2 条验收已就绪"],
            "reload-persistence",
        )
        session.reloaded_dump = session.dump
        session.screenshot("v2-03.3-reload.png")
        return
    if slice_id == "04.1":
        session.type_into("一句话输入", "对账页要支持差异导出")
        session.press("生成开工方案", ["可开工", "标题与 3 条验收已就绪", "acc 3 条验收"])
        session.phase_dumps["initial"] = session.dump
        session.type_into("草案标题", "")
        session.dump_read(
            ["goal 缺标题", "还缺标题", "未全绿", "四检未全绿，按钮禁用"],
            "goal-empty-title",
        )
        session.phase_dumps["empty"] = session.dump
        session.screenshot("v2-04.1-empty-title.png")
        session.type_into("草案标题", "对账")
        session.dump_read(
            ["goal 标题已抽到", "标题太短，看不出交付物", "未全绿"],
            "goal-short-title",
        )
        session.phase_dumps["short"] = session.dump
        session.screenshot("v2-04.1-short-title.png")
        session.type_into("草案标题", "对账页差异导出")
        session.dump_read(
            ["goal 标题已抽到", "标题与 3 条验收已就绪", "可开工"],
            "goal-good-title",
        )
        session.phase_dumps["good"] = session.dump
        session.type_into("草案验收", "对账差异清单可导出")
        session.dump_read(
            ["acc 1 条验收", "验收不足 2 条", "未全绿", "四检未全绿，按钮禁用"],
            "goal-one-acc",
        )
        session.phase_dumps["one"] = session.dump
        session.screenshot("v2-04.1-one-acc.png")
        session.type_into("一句话修订", "再加一条验收：导出要带时间戳")
        session.press("改这一处", [
            "acc 2 条验收", "标题与 2 条验收已就绪", "2 条验收已就绪", "可开工",
        ])
        session.dump_read(
            ["acc 2 条验收", "标题与 2 条验收已就绪", "2 条验收已就绪", "可开工"],
            "goal-two-acc",
        )
        session.phase_dumps["two"] = session.dump
        session.screenshot("v2-04.1-two-acc.png")
        return
    if slice_id == "03.5":
        session.type_into("一句话输入", "对账页要支持差异导出")
        session.press("生成开工方案", [
            "env 3 个健康 CLI",
            "执行器：3 个健康 / 共 5 个",
            "自动（按能力上浮）",
            "为什么是它：",
            "实现节点 · 优先有本地 IDE 上下文（看得到未提交改动）",
            "读写/测试类 · 任意健康 CLI（按文件读写与恢复能力排序）",
            "人工节点 · 不分配执行工具",
            "Cursor Agent",
            "DeepSeek Harness",
        ])
        session.dump_read(
            ["N1", "N4", "N8", "无可用工具"],
            "tool-resolution-full",
            absent=["本机没有健康 CLI —— 开工会被阻断"],
        )
        session.phase_dumps["full"] = session.dump
        session.screenshot("v2-03.5-full-tools.png")
        set_fixture_cli_unhealthy()
        session.type_into("一句话输入", "对账页要支持差异导出")
        session.press("生成开工方案", [
            "env 0 个健康 CLI",
            "本机没有健康 CLI，开工不可提交 · 去接入 执行器：0 个健康 / 共 5 个",
            "本机没有健康 CLI —— 开工会被阻断",
            "8 个节点没有可执行的工具",
            "无可用工具",
        ])
        session.phase_dumps["zero"] = session.dump
        session.screenshot("v2-03.5-zero-cli.png")
        return
    if slice_id == "04.3":
        session.type_into("一句话输入", "对账页要支持差异导出")
        session.press("生成开工方案", [
            "crew 7 人匹配", "7 人已匹配", "人齐",
            "前端工程师 A", "人工节点（审批人：产品）", "可开工",
        ])
        session.dump_read(
            ["人齐", "7 人已匹配", "crew 7 人匹配",
             "节点 × 人 × 工具 9 个节点 = 8 Agent + 1 人工审批"],
            "crew-full-team",
            absent=["缺 前端实现与自测", "crew 缺岗位"],
        )
        session.phase_dumps["full"] = session.dump
        session.screenshot("v2-04.3-full-team.png")
        set_fe_qualification(False)
        try:
            session.type_into("一句话输入", "对账页要支持差异导出")
            session.press("生成开工方案", [
                "crew 缺岗位", "缺 前端实现与自测", "无匹配岗位", "未全绿",
            ])
            session.dump_read(
                ["人齐", "缺 前端实现与自测", "crew 缺岗位", "无匹配岗位", "未全绿"],
                "crew-gap-fe",
                absent=["7 人已匹配"],
            )
            session.phase_dumps["gap"] = session.dump
            session.screenshot("v2-04.3-gap-fe.png")
            session.type_into("一句话修订", "跳过节点：前端实现与自测")
            session.press("改这一处", [
                "已改一处：跳过节点：前端实现与自测",
                "已跳过", "6 人已匹配", "crew 6 人匹配", "可开工",
            ])
            session.dump_read(
                ["已跳过", "6 人已匹配", "crew 6 人匹配", "可开工"],
                "crew-skip-fe",
                absent=["缺 前端实现与自测", "crew 缺岗位", "未全绿"],
            )
            session.phase_dumps["skip"] = session.dump
            session.screenshot("v2-04.3-skip-fe.png")
        finally:
            set_fe_qualification(True)
        return
    if slice_id == "04.4":
        session.type_into("一句话输入", "对账页要支持差异导出")
        session.press("生成开工方案", [
            "env 3 个健康 CLI",
            "执行器：3 个健康 / 共 5 个",
            "环境就绪",
            "可开工",
        ])
        session.dump_read(
            ["env 3 个健康 CLI", "执行器：3 个健康 / 共 5 个", "可开工"],
            "env-healthy",
            absent=["env 0 个健康 CLI", "env 阻断：", "四检未全绿，按钮禁用"],
        )
        session.phase_dumps["healthy"] = session.dump
        session.screenshot("v2-04.4-env-healthy.png")

        set_fixture_cli_unhealthy()
        runs_before = workflow_run_count()
        session.type_into("一句话输入", "对账页要支持差异导出")
        session.press("生成开工方案", [
            "env 0 个健康 CLI",
            "本机没有健康 CLI，开工不可提交 · 去接入 执行器：0 个健康 / 共 5 个 · 8 个节点没有可执行的工具",
            "env 阻断：",
            "本机 0 个健康 CLI，开工按钮禁用且不会产生 Run（无兜底）。",
            "去接入",
            "未全绿",
            "四检未全绿，按钮禁用",
        ])
        session.dump_read(
            ["env 0 个健康 CLI",
             "本机没有健康 CLI，开工不可提交 · 去接入 执行器：0 个健康 / 共 5 个 · 8 个节点没有可执行的工具",
             "env 阻断：",
             "本机 0 个健康 CLI，开工按钮禁用且不会产生 Run（无兜底）。",
             "去接入",
             "未全绿",
             "四检未全绿，按钮禁用"],
            "env-zero-blocked",
            absent=["env 3 个健康 CLI", "执行器：3 个健康 / 共 5 个",
                    "一次提交：需求 + 方案 + 映射 + 执行器计划"],
        )
        # Attempt the blocked launch through the GUI: no Run row may be created.
        attempt = run(runner, [session.axctl, "press", str(session.pid), "开工 ⌘↵"])
        time.sleep(1.0)
        runs_after = workflow_run_count()
        session.steps.append({
            "action": "launch_attempt", "target": "开工 ⌘↵",
            "exit": attempt.returncode, "stderr": attempt.stderr[-200:],
            "runs_before": runs_before, "runs_after": runs_after,
            "verdict": "PASS" if runs_before == runs_after else "FAIL",
        })
        session.dump_read(
            ["未全绿", "四检未全绿，按钮禁用", "env 阻断："],
            "env-still-blocked-after-launch-attempt",
        )
        session.phase_dumps["zero"] = session.dump
        session.screenshot("v2-04.4-env-zero-blocked.png")

        set_fixture_cli_healthy()
        session.type_into("一句话输入", "对账页要支持差异导出")
        session.press("生成开工方案", [
            "env 3 个健康 CLI",
            "执行器：3 个健康 / 共 5 个",
            "可开工",
        ])
        session.dump_read(
            ["env 3 个健康 CLI", "执行器：3 个健康 / 共 5 个", "可开工"],
            "env-restored",
            absent=["env 0 个健康 CLI", "env 阻断：", "四检未全绿，按钮禁用"],
        )
        session.phase_dumps["restored"] = session.dump
        session.screenshot("v2-04.4-env-restored.png")
        return
    if slice_id == "07.1":
        fixture_info = seed_knowledge_fixture()
        session.steps.append({
            "action": "seed_knowledge", "target": "knowledge_entries+versions",
            **fixture_info,
            "verdict": "PASS" if fixture_info["entries"] == 5 and fixture_info["approved"] == 4 else "FAIL",
        })
        session.type_into("一句话输入", "对账页要支持差异导出")
        session.press("生成开工方案", [
            "可开工", "开工 ⌘↵",
            "一次提交：需求 + 方案 + 映射 + 执行器计划",
        ])
        runs_before = workflow_run_count()
        session.press("开工 ⌘↵", ["已开工：RUN-", "· created"])
        session.dump_read(["已开工：RUN-", "· created"], "launch-receipt-toast")
        session.phase_dumps["launched"] = session.dump
        session.screenshot("v2-07.1-launched.png")
        runs_after = workflow_run_count()
        snap = latest_submit_snapshot()
        plan = snap["executor_plan"] or {}
        event_payload = snap["event_payload"] or {}
        knowledge_ids = ["K-001", "K-006", "K-002", "K-003"]
        session.steps.append({
            "action": "submit_snapshot", "target": "workflow_runs+revision+event",
            "snapshot": snap,
            "runs_before": runs_before, "runs_after": runs_after,
            "verdict": "PASS" if (
                runs_after == runs_before + 1
                and snap["run"]["state"] == "created"
                and plan.get("sessions_est") == 8
                and plan.get("candidates_est") == 2
                and plan.get("knowledge_brought") == knowledge_ids
                and isinstance(plan.get("crew_mapping"), dict)
                and len(plan["crew_mapping"]) == 8
                and len(set(plan["crew_mapping"].values())) == 7
                and plan.get("flow_key") == "A"
                and event_payload.get("sessions_est") == 8
                and event_payload.get("candidates_est") == 2
                and event_payload.get("knowledge_brought") == knowledge_ids
            ) else "FAIL",
        })
        return
    if slice_id == "07.2":
        fixture_info = seed_knowledge_fixture()
        session.steps.append({
            "action": "seed_knowledge", "target": "knowledge_entries+versions",
            **fixture_info,
            "verdict": "PASS" if fixture_info["entries"] == 5 and fixture_info["approved"] == 4 else "FAIL",
        })
        session.type_into("一句话输入", "对账页要支持差异导出")
        session.press("生成开工方案", ["可开工", "开工 ⌘↵"])
        runs_before = workflow_run_count()
        strip_expect = [
            "✓ 已开工", "RUN-", "（目标 ≤ 90 s）· 必填 0",
            "8 个宿主会话", "已审知识带入", "4 条",
            "K-001 · K-006 · K-002 · K-003", "知识候选预估", "2 条",
            "peer 会话关闭 1 · 交接摘要 1",
            "需求 + 方案（流程/团队/映射）+ 执行器计划一次提交；撤回后 Run 变 cancelled，草案原样保留，动作留痕。",
        ]
        session.press("开工 ⌘↵", strip_expect)
        session.dump_read(strip_expect, "launch-strip-five-fields")
        session.phase_dumps["launched"] = session.dump
        session.screenshot("v2-07.2-launched-strip.png")
        runs_after = workflow_run_count()
        session.steps.append({
            "action": "workflow_runs_count", "target": "after-submit",
            "runs_before": runs_before, "runs_after": runs_after,
            "verdict": "PASS" if runs_after == runs_before + 1 else "FAIL",
        })
        return
    if slice_id == "08.1":
        fixture_info = seed_knowledge_fixture()
        session.steps.append({
            "action": "seed_knowledge", "target": "knowledge_entries+versions",
            **fixture_info,
            "verdict": "PASS" if fixture_info["entries"] == 5 and fixture_info["approved"] == 4 else "FAIL",
        })
        session.type_into("一句话输入", "对账页要支持差异导出")
        session.press("生成开工方案", ["可开工", "开工 ⌘↵"])
        runs_before = workflow_run_count()
        session.press("开工 ⌘↵", [
            "✓ 已开工", "撤回窗口 ", "撤回（剩", "快进 9.9s", "快进 10.1s",
        ])
        session.dump_read(
            ["✓ 已开工", "撤回窗口 ", "撤回（剩", "快进 9.9s", "快进 10.1s"],
            "launch-strip-withdraw-controls",
        )
        run_row = latest_run_row()
        run_id = str(run_row["workflow_run_id"])
        run_label = f"RUN-{int(run_row['run_no']):03d}"
        plan_id = str(latest_plan_row()["id"])
        session.phase_dumps["launched"] = session.dump
        session.screenshot("v2-08.1-launched.png")

        session.press("快进 9.9s", ["已快进到 9.9 s：撤回窗口剩 0.1 s"])
        session.dump_read(
            ["已快进到 9.9 s：撤回窗口剩 0.1 s", "撤回（剩 0.1s）"],
            "ff99-toast-and-window",
        )
        session.phase_dumps["ff99"] = session.dump
        session.screenshot("v2-08.1-ff99.png")

        success_toast = f"撤回成功：9.9 s ≤ 10 s · {run_label} → cancelled，草案原样保留"
        notice = (
            f"已撤回 {run_label} → cancelled；草案与验收原样保留，撤回动作已留痕。"
            "改完可以再开工（会生成新 Run）。"
        )
        session.press("撤回（剩 0.1s）", [success_toast, "已撤回 "])
        session.dump_read([success_toast, notice], "withdraw-success-notice")
        session.phase_dumps["undone"] = session.dump
        session.screenshot("v2-08.1-undone.png")
        state_after = run_state_of(run_id)
        plan_state_after = plan_state_of(plan_id)

        session.press("开工 ⌘↵", ["已开工：RUN-", "✓ 已开工"])
        session.dump_read(
            ["✓ 已开工", "撤回窗口 ", "快进 9.9s"],
            "relaunched-new-run",
            absent=[f"已撤回 {run_label}"],
        )
        session.phase_dumps["relaunched"] = session.dump
        session.screenshot("v2-08.1-relaunched.png")
        runs_after = workflow_run_count()
        new_row = latest_run_row()
        session.steps.append({
            "action": "withdraw_db_state", "target": "workflow_runs+execution_plans",
            "run_id": run_id, "run_label": run_label,
            "run_state_after": state_after,
            "plan_state_after": plan_state_after,
            "runs_before": runs_before, "runs_after": runs_after,
            "relaunch_run_no": new_row["run_no"],
            "relaunch_run_id": new_row["workflow_run_id"],
            "relaunch_state": new_row["state"],
            "verdict": "PASS" if (
                state_after == "cancelled"
                and plan_state_after == "draft"
                and runs_after == runs_before + 2
                and new_row["state"] == "created"
                and new_row["workflow_run_id"] != run_id
                and int(new_row["run_no"]) == int(run_row["run_no"]) + 1
            ) else "FAIL",
        })
        return
    if slice_id == "08.2":
        fixture_info = seed_knowledge_fixture()
        session.steps.append({
            "action": "seed_knowledge", "target": "knowledge_entries+versions",
            **fixture_info,
            "verdict": "PASS" if fixture_info["entries"] == 5 and fixture_info["approved"] == 4 else "FAIL",
        })
        session.type_into("一句话输入", "对账页要支持差异导出")
        session.press("生成开工方案", ["可开工", "开工 ⌘↵"])
        runs_before = workflow_run_count()
        session.press("开工 ⌘↵", [
            "✓ 已开工", "撤回窗口 ", "撤回（剩", "快进 9.9s", "快进 10.1s",
        ])
        session.dump_read(
            ["✓ 已开工", "撤回窗口 ", "撤回（剩", "快进 9.9s", "快进 10.1s"],
            "launch-strip-expired-controls",
        )
        run_row = latest_run_row()
        run_id = str(run_row["workflow_run_id"])
        run_label = f"RUN-{int(run_row['run_no']):03d}"
        plan_id = str(latest_plan_row()["id"])
        session.phase_dumps["launched"] = session.dump
        session.screenshot("v2-08.2-launched.png")

        session.press("快进 10.1s", ["已快进到 10.1 s：撤回窗口剩 0.0 s"])
        session.dump_read(
            [
                "已快进到 10.1 s：撤回窗口剩 0.0 s",
                "撤回窗口 ",
                "0.0s",
                "撤回（窗口已过→会失败）",
            ],
            "ff101-toast-and-expired-label",
        )
        session.phase_dumps["ff101"] = session.dump
        session.screenshot("v2-08.2-ff101.png")

        fail_toast = "撤回失败：已过 10.1 s（>10 s 窗口），只能走「取消 Run」"
        session.press("撤回（窗口已过→会失败）", [fail_toast])
        session.dump_read(
            [fail_toast, "✓ 已开工", "撤回（窗口已过→会失败）"],
            "withdraw-expired-failure-first",
            absent=["已撤回 "],
        )
        session.phase_dumps["fail1"] = session.dump
        session.screenshot("v2-08.2-fail1.png")
        state_after_first = run_state_of(run_id)
        plan_state_after = plan_state_of(plan_id)

        session.press("撤回（窗口已过→会失败）", [fail_toast])
        session.dump_read(
            [fail_toast, "✓ 已开工", "撤回（窗口已过→会失败）"],
            "withdraw-expired-failure-second",
            absent=["已撤回 "],
        )
        session.phase_dumps["fail2"] = session.dump
        session.screenshot("v2-08.2-fail2.png")
        state_after_second = run_state_of(run_id)
        runs_after = workflow_run_count()
        session.steps.append({
            "action": "withdraw_expired_db_state",
            "target": "workflow_runs+execution_plans",
            "run_id": run_id, "run_label": run_label,
            "run_state_after_first": state_after_first,
            "run_state_after_second": state_after_second,
            "plan_state_after": plan_state_after,
            "fail_count": 2,
            "runs_before": runs_before, "runs_after": runs_after,
            "verdict": "PASS" if (
                state_after_first == "created"
                and state_after_second == "created"
                and plan_state_after == "launched"
                and runs_after == runs_before + 1
            ) else "FAIL",
        })
        return
    if slice_id == "09.1":
        if "已定格 · 提交时" in session.dump:
            # A previous run may have persisted an active launch; create a fresh
            # draft and re-enter so the timing-bar slice always starts unlaunched.
            session.type_into("一句话输入", "对账页要支持差异导出")
            session.press("生成开工方案", ["可开工", "开工 ⌘↵"])
            session.press("团队库", ["新建团队草稿"])
            session.press("需求工作台", ["一句话开工", "生成开工方案"])
            time.sleep(0.5)
            session.refresh()
        session.dump_read(
            ["必填", "输入", "点击", "已用", "目标 ≤ 90 s（标签）"],
            "metrics-bar-initial",
        )
        m_initial = parse_metrics_dump(session.dump)
        session.phase_dumps["initial"] = session.dump
        session.screenshot("v2-09.1-initial.png")
        session.steps.append({
            "action": "metrics_readings", "target": "initial",
            "readings": m_initial,
            "verdict": "PASS" if (
                m_initial.get("req") == "0"
                and m_initial.get("inputs") == "0"
                and m_initial.get("clicks") == "0"
                and m_initial.get("goal") == "目标 ≤ 90 s（标签）"
                and re.match(r"^\d+\.\d$", str(m_initial.get("used") or ""))
                and not m_initial.get("over_badge")
            ) else "FAIL",
        })

        session.type_into("一句话输入", "对账页要支持差异导出")
        time.sleep(0.4)
        session.refresh()
        m_input = parse_metrics_dump(session.dump)
        session.phase_dumps["input"] = session.dump
        session.steps.append({
            "action": "metrics_readings", "target": "after-plain-input",
            "readings": m_input,
            "verdict": "PASS" if (
                m_input.get("inputs") == "1" and m_input.get("clicks") == "0"
            ) else "FAIL",
        })

        session.press("生成开工方案", ["可开工", "开工 ⌘↵"])
        time.sleep(0.4)
        session.refresh()
        m_generated = parse_metrics_dump(session.dump)
        session.phase_dumps["generated"] = session.dump
        session.steps.append({
            "action": "metrics_readings", "target": "after-generate",
            "readings": m_generated,
            "verdict": "PASS" if (
                m_generated.get("inputs") == "1"
                and int(m_generated.get("clicks") or "0") >= 1
            ) else "FAIL",
        })

        session.type_into("草案标题", "对账差异导出")
        session.type_into("草案标题", "对账差异导出页")
        time.sleep(0.4)
        session.refresh()
        m_edited = parse_metrics_dump(session.dump)
        session.phase_dumps["edited"] = session.dump
        session.screenshot("v2-09.1-edited.png")
        session.steps.append({
            "action": "metrics_readings", "target": "after-title-edited-twice",
            "readings": m_edited,
            "verdict": "PASS" if (
                m_edited.get("inputs") == "2"
                and m_edited.get("clicks") == m_generated.get("clicks")
            ) else "FAIL",
        })

        deadline = time.time() + 125
        over = False
        while time.time() < deadline:
            session.refresh()
            if "超 90 s" in session.dump:
                over = True
                break
            time.sleep(1.0)
        session.dump_read(
            ["超 90 s", "目标 ≤ 90 s（标签）", "已用"],
            "metrics-bar-over-90",
        )
        m_over = parse_metrics_dump(session.dump)
        session.phase_dumps["over"] = session.dump
        session.screenshot("v2-09.1-over90.png")
        session.steps.append({
            "action": "metrics_over_90",
            "target": "metricsBar",
            "readings": m_over,
            "badge_seen": over,
            "verdict": "PASS" if (
                over
                and m_over.get("over_badge") is True
                and float(m_over.get("used") or "0") > 90.0
                and m_over.get("inputs") == "2"
            ) else "FAIL",
        })
        return
    if slice_id == "09.2":
        # Prepare a clean, unlaunched draft deterministically even when a
        # previous run left a persisted launch in localStorage.
        session.type_into("一句话输入", "对账页要支持差异导出")
        session.press("生成开工方案", ["可开工", "开工 ⌘↵"])
        session.press("团队库", ["新建团队草稿"])
        session.press("需求工作台", ["一句话开工", "生成开工方案"])
        time.sleep(0.5)
        session.refresh()

        # Real step 1: draft with T1 elapsed, inputs/clicks counted.
        session.type_into("一句话输入", "对账页要支持差异导出")
        session.press("生成开工方案", ["可开工", "开工 ⌘↵"])
        time.sleep(0.5)
        session.refresh()
        drafted_metrics = parse_metrics_dump(session.dump)
        drafted_badge = parse_frozen_badge(session.dump)
        session.phase_dumps["drafted"] = session.dump
        session.screenshot("v2-09.2-drafted.png")
        session.steps.append({
            "action": "metrics_frozen_readings", "target": "drafted-before-launch",
            "readings": drafted_metrics, "frozen_badge": drafted_badge,
            "verdict": "PASS" if (
                drafted_metrics.get("inputs") == "1"
                and int(drafted_metrics.get("clicks") or "0") >= 1
                and re.match(r"^\d+\.\d$", str(drafted_metrics.get("used") or ""))
                and float(drafted_metrics.get("used") or "0") > 0.0
                and drafted_badge is None
                and "✓ 已开工" not in session.dump
            ) else "FAIL",
        })

        # Real step 2: leave and return before launch -> timer restarts at 0.
        session.press("团队库", ["新建团队草稿"])
        session.press("需求工作台", ["可开工", "开工 ⌘↵", "必填"])
        time.sleep(0.5)
        session.refresh()
        reset_metrics = parse_metrics_dump(session.dump)
        reset_badge = parse_frozen_badge(session.dump)
        session.phase_dumps["reset"] = session.dump
        session.screenshot("v2-09.2-reentered-reset.png")
        session.steps.append({
            "action": "metrics_reentry_reset", "target": "reenter-before-launch",
            "readings": reset_metrics, "frozen_badge": reset_badge,
            "verdict": "PASS" if (
                reset_metrics.get("inputs") == "0"
                and reset_metrics.get("clicks") == "0"
                and reset_metrics.get("req") == "0"
                and float(reset_metrics.get("used") or "99") < 2.0
                and reset_badge is None
                and "✓ 已开工" not in session.dump
            ) else "FAIL",
        })

        # Real step 3: input + generate + launch -> freeze.
        session.type_into("一句话输入", "对账页要支持差异导出")
        session.press("生成开工方案", ["可开工", "开工 ⌘↵"])
        prelaunch_metrics = parse_metrics_dump(session.dump)
        session.phase_dumps["prelaunch"] = session.dump
        session.press("开工 ⌘↵", [
            "✓ 已开工", "已定格 · 提交时", "撤回窗口 ", "用时 ",
        ])
        time.sleep(0.5)
        session.refresh()
        frozen_metrics = parse_metrics_dump(session.dump)
        frozen_badge = parse_frozen_badge(session.dump)
        strip_metrics = parse_strip_metrics(session.dump)
        run_row = latest_run_row()
        run_label = f"RUN-{int(run_row['run_no']):03d}"
        session.phase_dumps["launched"] = session.dump
        session.screenshot("v2-09.2-frozen.png")
        session.steps.append({
            "action": "metrics_launch_frozen", "target": "launch-freeze",
            "readings": frozen_metrics, "frozen_badge": frozen_badge,
            "strip_metrics": strip_metrics, "run_label": run_label,
            "prelaunch_inputs": prelaunch_metrics.get("inputs"),
            "prelaunch_clicks": prelaunch_metrics.get("clicks"),
            "verdict": "PASS" if (
                frozen_badge is not None
                and strip_metrics.get("elapsed") == frozen_badge
                and strip_metrics.get("inputs") == frozen_metrics.get("inputs")
                and strip_metrics.get("clicks") == frozen_metrics.get("clicks")
                and frozen_metrics.get("used") == frozen_badge
                and frozen_metrics.get("inputs") == "1"
                and int(frozen_metrics.get("clicks") or "0") >= 1
                and run_label in session.dump
                and f"已定格 · 提交时 {frozen_badge} s" in session.dump
                and f"用时 {strip_metrics.get('elapsed')} s（目标 ≤ 90 s）· 必填 0 · 输入 {strip_metrics.get('inputs')} 次 · 点击 {strip_metrics.get('clicks')} 次" in session.dump
            ) else "FAIL",
        })

        # Real step 4: wait 1.5 s -> frozen values unchanged.
        time.sleep(1.6)
        session.refresh()
        stable_metrics = parse_metrics_dump(session.dump)
        stable_badge = parse_frozen_badge(session.dump)
        stable_strip = parse_strip_metrics(session.dump)
        session.phase_dumps["stable"] = session.dump
        session.screenshot("v2-09.2-after-1.5s.png")
        session.steps.append({
            "action": "metrics_frozen_stable", "target": "after-1.6s",
            "readings": stable_metrics, "frozen_badge": stable_badge,
            "strip_metrics": stable_strip,
            "verdict": "PASS" if (
                stable_badge == frozen_badge
                and stable_metrics.get("used") == frozen_metrics.get("used")
                and stable_metrics.get("inputs") == frozen_metrics.get("inputs")
                and stable_metrics.get("clicks") == frozen_metrics.get("clicks")
                and stable_strip == strip_metrics
            ) else "FAIL",
        })

        # Real step 5: leave and return after launch -> frozen values kept.
        session.press("团队库", ["新建团队草稿"])
        session.press("需求工作台", ["已定格 · 提交时", "✓ 已开工", "用时 "])
        time.sleep(0.5)
        session.refresh()
        reenter_metrics = parse_metrics_dump(session.dump)
        reenter_badge = parse_frozen_badge(session.dump)
        reenter_strip = parse_strip_metrics(session.dump)
        session.phase_dumps["reentered"] = session.dump
        session.screenshot("v2-09.2-reentered-kept.png")
        session.steps.append({
            "action": "metrics_reentry_keeps_frozen", "target": "reenter-after-launch",
            "readings": reenter_metrics, "frozen_badge": reenter_badge,
            "strip_metrics": reenter_strip,
            "verdict": "PASS" if (
                reenter_badge == frozen_badge
                and reenter_metrics.get("used") == frozen_metrics.get("used")
                and reenter_strip == strip_metrics
                and run_label in session.dump
            ) else "FAIL",
        })

        # Real step 6: restart the real client -> localStorage keeps launched+frozen.
        stop_client(runner, binary)
        launch_client(runner, binary, evidence, "restart", session)
        session.press("需求工作台", ["已定格 · 提交时", "✓ 已开工", "用时 "])
        time.sleep(0.5)
        session.refresh()
        restart_metrics = parse_metrics_dump(session.dump)
        restart_badge = parse_frozen_badge(session.dump)
        restart_strip = parse_strip_metrics(session.dump)
        session.phase_dumps["restarted"] = session.dump
        session.screenshot("v2-09.2-restarted.png")
        session.steps.append({
            "action": "metrics_restart_keeps_frozen", "target": "client-restart",
            "readings": restart_metrics, "frozen_badge": restart_badge,
            "strip_metrics": restart_strip, "run_label": run_label,
            "verdict": "PASS" if (
                restart_badge == frozen_badge
                and restart_metrics.get("used") == frozen_metrics.get("used")
                and restart_strip == strip_metrics
                and run_label in session.dump
                and "✓ 已开工" in session.dump
            ) else "FAIL",
        })
        return
    if slice_id == "05.4":
        session.type_into("一句话输入", "对账页要支持差异导出")
        session.press("生成开工方案", [
            "可开工", "env 3 个健康 CLI", "执行器：3 个健康 / 共 5 个",
        ])
        session.dump_read(
            ["四种红都能当场构造", "0 健康 CLI",
             "5 条全不健康 → env 红（硬门，无兜底）", "env 3 个健康 CLI"],
            "env-path-visible",
        )
        session.phase_dumps["initial"] = session.dump
        session.screenshot("v2-05.4-initial.png")

        runs_before = workflow_run_count()
        set_fixture_cli_unhealthy()
        try:
            session.press("构造：0 健康 CLI", [
                "5 条 CLI 全部不健康 → env 红",
                "本机没有健康 CLI，开工不可提交 · 去接入 执行器：0 个健康 / 共 5 个 · 8 个节点没有可执行的工具",
                "env 0 个健康 CLI",
                "env 阻断：",
                "本机 0 个健康 CLI，开工按钮禁用且不会产生 Run（无兜底）。",
                "未全绿",
                "四检未全绿，按钮禁用；不存在\"先开工后补\"",
            ])
            session.dump_read(
                ["5 条 CLI 全部不健康 → env 红", "本机没有健康 CLI，开工不可提交 · 去接入 执行器：0 个健康 / 共 5 个 · 8 个节点没有可执行的工具", "env 0 个健康 CLI",
                 "env 阻断：",
                 "本机 0 个健康 CLI，开工按钮禁用且不会产生 Run（无兜底）。",
                 "去接入", "未全绿",
                 "四检未全绿，按钮禁用；不存在\"先开工后补\""],
                "env-zero-red",
                absent=["一次提交：需求 + 方案 + 映射 + 执行器计划", "env 3 个健康 CLI"],
            )
            session.phase_dumps["env"] = session.dump
            session.screenshot("v2-05.4-env-red.png")

            runs_after_construct = workflow_run_count()
            session.steps.append({
                "action": "workflow_runs_count", "target": "after-env-zero-construct",
                "runs_before": runs_before, "runs_after": runs_after_construct,
                "verdict": "PASS" if runs_after_construct == runs_before else "FAIL",
            })

            red_plan = latest_plan_row()
            red_rev = work_item_revision_no(red_plan["id"])
            bypass = ipc_call(
                "execution.createRun",
                {
                    "plan_id": red_plan["id"],
                    "expected_revision": red_rev,
                    "idempotency_key": f"v2-054-env0-{time.time_ns()}",
                },
                "cid-v2-054-env0",
            )
            runs_after_bypass = workflow_run_count()
            bypass_error = bypass.get("error") if isinstance(bypass, dict) else None
            bypass_message = (
                str((bypass_error or {}).get("message", ""))
                if isinstance(bypass_error, dict)
                else ""
            )
            session.steps.append({
                "action": "ipc_env0_bypass", "target": "execution.createRun",
                "plan_id": red_plan["id"], "expected_revision": red_rev,
                "error": bypass_error, "response": bypass,
                "runs_before": runs_before, "runs_after": runs_after_bypass,
                "verdict": "PASS" if (
                    "四检未全绿：环境就绪" in bypass_message
                    and runs_after_bypass == runs_before
                ) else "FAIL",
            })
        finally:
            set_fixture_cli_healthy()

        session.press("复原（四检回全绿）", [
            "已复原：四检回全绿", "可开工", "env 3 个健康 CLI",
            "执行器：3 个健康 / 共 5 个",
            "一次提交：需求 + 方案 + 映射 + 执行器计划",
        ])
        session.dump_read(
            ["已复原：四检回全绿", "可开工", "env 3 个健康 CLI",
             "执行器：3 个健康 / 共 5 个",
             "一次提交：需求 + 方案 + 映射 + 执行器计划"],
            "env-zero-restored",
            absent=["env 阻断：", "本机没有健康 CLI", "未全绿"],
        )
        session.phase_dumps["restored"] = session.dump
        runs_after_reset = workflow_run_count()
        session.steps.append({
            "action": "workflow_runs_count", "target": "after-env-zero-reset",
            "runs_before": runs_before, "runs_after": runs_after_reset,
            "verdict": "PASS" if runs_after_reset == runs_before else "FAIL",
        })
        return
    if slice_id == "05.3":
        session.type_into("一句话输入", "对账页要支持差异导出")
        session.press("生成开工方案", ["可开工", "crew 7 人匹配", "7 人已匹配", "前端工程师 A"])
        session.dump_read(
            ["四种红都能当场构造", "压力态：团队只剩 QA",
             "前端/后端/架构/产品/运维全部无候选 → 7 个节点缺岗"],
            "crewAll-path-visible",
        )
        session.phase_dumps["initial"] = session.dump
        session.screenshot("v2-05.3-initial.png")

        session.press("构造：团队只剩 QA", [
            "压力态：团队只剩 QA → 7 个节点缺岗（crew 红）",
            "缺 需求准入、PRD 基线、技术方案与契约、前端实现与自测、后端实现与自测、集成验证、发布后验收与归档", "crew 缺岗位", "未全绿",
            "四检未全绿，按钮禁用；不存在\"先开工后补\"",
        ])
        session.dump_read(
            ["压力态：团队只剩 QA → 7 个节点缺岗（crew 红）",
             "缺 需求准入、PRD 基线、技术方案与契约、前端实现与自测、后端实现与自测、集成验证、发布后验收与归档", "crew 缺岗位", "未全绿",
             "四检未全绿，按钮禁用；不存在\"先开工后补\"",
             "无匹配岗位", "QA 工程师 A"],
            "crewAll-pressure-red",
            absent=["7 人已匹配", "一次提交：需求 + 方案 + 映射 + 执行器计划"],
        )
        session.phase_dumps["crewAll"] = session.dump
        session.screenshot("v2-05.3-crewAll-red.png")

        session.press("复原（四检回全绿）", [
            "已复原：四检回全绿", "可开工", "7 人已匹配", "crew 7 人匹配",
            "一次提交：需求 + 方案 + 映射 + 执行器计划",
        ])
        session.dump_read(
            ["已复原：四检回全绿", "可开工", "7 人已匹配", "crew 7 人匹配",
             "前端工程师 A", "QA 工程师 A"],
            "crewAll-restored",
            absent=["缺 需求准入", "未全绿", "无匹配岗位"],
        )
        session.phase_dumps["restored"] = session.dump
        return
    if slice_id == "05.2":
        session.type_into("一句话输入", "对账页要支持差异导出")
        session.press("生成开工方案", ["可开工", "crew 7 人匹配", "7 人已匹配", "前端工程师 A"])
        session.dump_read(
            ["四种红都能当场构造", "单岗位无人（默认）",
             "前端岗位没人 → 只有「前端实现与自测」缺人 → crew 红"],
            "crew-path-visible",
        )
        session.phase_dumps["initial"] = session.dump
        session.screenshot("v2-05.2-initial.png")

        session.press("构造：单岗位无人", [
            "前端岗位无人 → 只有「前端实现与自测」缺人（crew 红）",
            "缺 前端实现与自测", "crew 缺岗位", "未全绿",
            "四检未全绿，按钮禁用；不存在\"先开工后补\"",
        ])
        session.dump_read(
            ["前端岗位无人 → 只有「前端实现与自测」缺人（crew 红）",
             "缺 前端实现与自测", "crew 缺岗位", "未全绿",
             "四检未全绿，按钮禁用；不存在\"先开工后补\"",
             "无匹配岗位", "人齐"],
            "crew-single-gap-red",
            absent=["7 人已匹配", "一次提交：需求 + 方案 + 映射 + 执行器计划"],
        )
        session.phase_dumps["crew"] = session.dump
        session.screenshot("v2-05.2-crew-red.png")

        session.press("复原（四检回全绿）", [
            "已复原：四检回全绿", "可开工", "7 人已匹配", "crew 7 人匹配",
            "一次提交：需求 + 方案 + 映射 + 执行器计划",
        ])
        session.dump_read(
            ["已复原：四检回全绿", "可开工", "7 人已匹配", "crew 7 人匹配",
             "前端工程师 A"],
            "crew-restored",
            absent=["缺 前端实现与自测", "未全绿", "无匹配岗位"],
        )
        session.phase_dumps["restored"] = session.dump
        return
    if slice_id == "05.1":
        session.type_into("一句话输入", "对账页要支持差异导出")
        session.press("生成开工方案", ["可开工", "标题与 3 条验收已就绪", "acc 3 条验收"])
        session.dump_read(
            ["四种红都能当场构造", "缺标题", "清空标题 → goal 红（还缺标题）",
             "验收不足 2 条", "只留 1 条验收 → goal 红（验收不足）", "复原（四检回全绿）"],
            "red-paths-visible",
        )
        session.phase_dumps["initial"] = session.dump
        session.screenshot("v2-05.1-red-paths.png")

        # goal 红：点「构造（缺标题）」清空并持久化标题，读固定文案与禁用按钮。
        session.press("构造：缺标题", [
            "已清空标题 → goal 红", "还缺标题", "未全绿",
            "四检未全绿，按钮禁用；不存在\"先开工后补\"",
        ])
        session.dump_read(
            ["已清空标题 → goal 红", "还缺标题", "目标可执行", "未全绿",
             "四检未全绿，按钮禁用；不存在\"先开工后补\""],
            "goal-red-from-panel",
            absent=["一次提交：需求 + 方案 + 映射 + 执行器计划"],
        )
        session.phase_dumps["goal"] = session.dump
        session.screenshot("v2-05.1-goal-red.png")

        session.press("复原（四检回全绿）", [
            "已复原：四检回全绿", "可开工", "标题与 3 条验收已就绪",
            "一次提交：需求 + 方案 + 映射 + 执行器计划",
        ])
        session.dump_read(
            ["已复原：四检回全绿", "可开工", "标题与 3 条验收已就绪", "acc 3 条验收"],
            "goal-restored-from-panel",
            absent=["未全绿", "四检未全绿，按钮禁用"],
        )
        session.phase_dumps["goal_restored"] = session.dump

        # goal 红第二种：只留 1 条验收。
        session.press("构造：验收不足 2 条", [
            "验收只留 1 条 → goal 红", "验收不足 2 条", "acc 1 条验收", "未全绿",
            "四检未全绿，按钮禁用；不存在\"先开工后补\"",
        ])
        session.dump_read(
            ["验收只留 1 条 → goal 红", "验收不足 2 条", "acc 1 条验收", "未全绿",
             "四检未全绿，按钮禁用；不存在\"先开工后补\""],
            "acc-red-from-panel",
            absent=["一次提交：需求 + 方案 + 映射 + 执行器计划"],
        )
        session.phase_dumps["acc"] = session.dump
        session.screenshot("v2-05.1-acc-red.png")

        session.press("复原（四检回全绿）", [
            "已复原：四检回全绿", "可开工", "acc 3 条验收", "标题与 3 条验收已就绪",
        ])
        session.dump_read(
            ["已复原：四检回全绿", "可开工", "acc 3 条验收", "标题与 3 条验收已就绪",
             "一次提交：需求 + 方案 + 映射 + 执行器计划"],
            "acc-restored-from-panel",
            absent=["未全绿", "四检未全绿，按钮禁用"],
        )
        session.phase_dumps["acc_restored"] = session.dump
        return
    if slice_id == "04.5":
        # 1) Full green: four gates all ok, button enabled, knowledge card shown.
        session.type_into("一句话输入", "对账页要支持差异导出")
        session.press("生成开工方案", [
            "可开工", "开工 ⌘↵",
            "一次提交：需求 + 方案 + 映射 + 执行器计划",
            "知识不进四检",
            "知识库为空、候选未审核，都不阻断开工；它只影响开工后上下文里有什么。",
            "目标可执行", "路线可跑", "人齐", "环境就绪",
        ])
        session.dump_read(
            ["可开工", "开工 ⌘↵", "一次提交：需求 + 方案 + 映射 + 执行器计划",
             "知识不进四检", "知识库为空、候选未审核，都不阻断开工；它只影响开工后上下文里有什么。",
             "目标可执行", "路线可跑", "人齐", "环境就绪", "执行器：3 个健康 / 共 5 个"],
            "four-gates-green",
            absent=["未全绿", "四检未全绿，按钮禁用", "env 阻断："],
        )
        session.phase_dumps["green"] = session.dump
        session.screenshot("v2-04.5-green.png")

        # 2) goal 红: clear the title through the real GUI, then try the ⌘↵ shortcut.
        session.type_into("草案标题", "")
        session.dump_read(
            ["未全绿", "四检未全绿，按钮禁用；不存在\"先开工后补\"", "还缺标题"],
            "goal-red",
            absent=["一次提交：需求 + 方案 + 映射 + 执行器计划"],
        )
        session.screenshot("v2-04.5-goal-red.png")
        session.shortcut("cmdreturn", ["四检未全绿：目标可执行"], "goal-red-hotkey")
        session.phase_dumps["goal"] = session.dump
        session.type_into("草案标题", "对账页差异导出")
        session.dump_read(
            ["可开工", "一次提交：需求 + 方案 + 映射 + 执行器计划"],
            "goal-restored",
            absent=["未全绿"],
        )

        # 3) route 红: mutate the stored plan to 0 nodes, relaunch the real client.
        original = latest_plan_row()
        stop_client(runner, binary)
        zero_draft = json.loads(original["draft_json"])
        zero_draft["nodes"] = []
        update_plan_row(
            original["id"], original["flow_key"],
            json.dumps(zero_draft, ensure_ascii=False),
        )
        launch_client(runner, binary, evidence, "route-red", session)
        session.press("需求工作台", [
            "未全绿", "需求驱动 · 0 个节点", "路线可跑",
            "四检未全绿，按钮禁用；不存在\"先开工后补\"",
        ])
        session.dump_read(
            ["未全绿", "需求驱动 · 0 个节点",
             "四检未全绿，按钮禁用；不存在\"先开工后补\""],
            "route-red",
            absent=["一次提交：需求 + 方案 + 映射 + 执行器计划"],
        )
        session.screenshot("v2-04.5-route-red.png")
        session.shortcut("cmdreturn", ["四检未全绿：路线可跑"], "route-red-hotkey")
        session.phase_dumps["route"] = session.dump

        # Restore the real plan row, relaunch, back to all green.
        stop_client(runner, binary)
        update_plan_row(original["id"], original["flow_key"], original["draft_json"])
        launch_client(runner, binary, evidence, "restored", session)
        session.press("需求工作台", [
            "可开工", "需求驱动 · 9 个节点 · 含人工审批",
            "一次提交：需求 + 方案 + 映射 + 执行器计划",
        ])
        session.dump_read(
            ["可开工", "需求驱动 · 9 个节点 · 含人工审批",
             "一次提交：需求 + 方案 + 映射 + 执行器计划"],
            "route-restored",
            absent=["未全绿"],
        )

        # 4) crew 红: frontend qualification removed, regenerate.
        set_fe_qualification(False)
        try:
            session.type_into("一句话输入", "对账页要支持差异导出")
            session.press("生成开工方案", [
                "crew 缺岗位", "缺 前端实现与自测", "未全绿",
                "四检未全绿，按钮禁用；不存在\"先开工后补\"",
            ])
            session.dump_read(
                ["未全绿", "缺 前端实现与自测",
                 "四检未全绿，按钮禁用；不存在\"先开工后补\""],
                "crew-red",
                absent=["一次提交：需求 + 方案 + 映射 + 执行器计划"],
            )
            session.screenshot("v2-04.5-crew-red.png")
            session.shortcut("cmdreturn", ["四检未全绿：人齐"], "crew-red-hotkey")
            session.phase_dumps["crew"] = session.dump
        finally:
            set_fe_qualification(True)

        # 5) env 红: all five CLI unhealthy, regenerate.
        set_fixture_cli_unhealthy()
        try:
            session.type_into("一句话输入", "对账页要支持差异导出")
            session.press("生成开工方案", [
                "env 0 个健康 CLI", "env 阻断：", "未全绿",
                "四检未全绿，按钮禁用；不存在\"先开工后补\"",
            ])
            session.dump_read(
                ["env 0 个健康 CLI", "env 阻断：", "未全绿",
                 "四检未全绿，按钮禁用；不存在\"先开工后补\""],
                "env-red",
                absent=["一次提交：需求 + 方案 + 映射 + 执行器计划"],
            )
            session.screenshot("v2-04.5-env-red.png")
            session.shortcut("cmdreturn", ["四检未全绿：环境就绪"], "env-red-hotkey")
            session.phase_dumps["env"] = session.dump
        finally:
            set_fixture_cli_healthy()

        # 6) Empty knowledge base + zero candidates, then back to all green.
        cleared = clear_knowledge_tables()
        session.steps.append({
            "action": "knowledge_clear", "target": "knowledge_entries+candidates",
            **cleared,
            "verdict": "PASS" if cleared["entries_after"] == 0 and cleared["candidates_after"] == 0 else "FAIL",
        })
        session.type_into("一句话输入", "对账页要支持差异导出")
        session.press("生成开工方案", [
            "可开工", "一次提交：需求 + 方案 + 映射 + 执行器计划",
            "知识不进四检",
            "知识库为空、候选未审核，都不阻断开工；它只影响开工后上下文里有什么。",
        ])
        session.dump_read(
            ["可开工", "一次提交：需求 + 方案 + 映射 + 执行器计划",
             "知识库为空、候选未审核，都不阻断开工；它只影响开工后上下文里有什么。"],
            "restored-with-empty-knowledge",
            absent=["未全绿", "四检未全绿，按钮禁用"],
        )
        session.phase_dumps["restored"] = session.dump
        session.screenshot("v2-04.5-restored-green.png")

        # 7) Bypass the UI: call execution.createRun directly while env is red
        #    (CLI fixture toggled unhealthy) -> backend secondary check rejects
        #    and no Run row is written.
        green_plan = latest_plan_row()
        expected_rev = work_item_revision_no(green_plan["id"])
        set_fixture_cli_unhealthy()
        runs_before_bypass = workflow_run_count()
        bypass = ipc_call(
            "execution.createRun",
            {
                "plan_id": green_plan["id"],
                "expected_revision": expected_rev,
                "idempotency_key": f"v2-045-bypass-{time.time_ns()}",
            },
            "cid-v2-045-bypass",
        )
        runs_after_bypass = workflow_run_count()
        set_fixture_cli_healthy()
        bypass_error = bypass.get("error") if isinstance(bypass, dict) else None
        bypass_message = str((bypass_error or {}).get("message", "")) if isinstance(bypass_error, dict) else ""
        session.steps.append({
            "action": "ipc_bypass_submit", "target": "execution.createRun",
            "plan_id": green_plan["id"], "expected_revision": expected_rev,
            "error": bypass_error, "response": bypass,
            "runs_before": runs_before_bypass, "runs_after": runs_after_bypass,
            "verdict": "PASS" if (
                "四检未全绿：环境就绪" in bypass_message
                and runs_before_bypass == runs_after_bypass
            ) else "FAIL",
        })

        # 8) Same backend entry with all gates green creates exactly one Run,
        #    and a replay with the same idempotency key returns the same Run.
        runs_before_green = workflow_run_count()
        green_key = f"v2-045-green-{time.time_ns()}"
        green_submit = ipc_call(
            "execution.createRun",
            {
                "plan_id": green_plan["id"],
                "expected_revision": expected_rev,
                "idempotency_key": green_key,
            },
            "cid-v2-045-green",
        )
        runs_after_green = workflow_run_count()
        replay = ipc_call(
            "execution.createRun",
            {
                "plan_id": green_plan["id"],
                "expected_revision": expected_rev,
                "idempotency_key": green_key,
            },
            "cid-v2-045-replay",
        )
        runs_after_replay = workflow_run_count()
        green_result = green_submit.get("result") if isinstance(green_submit, dict) else None
        replay_result = replay.get("result") if isinstance(replay, dict) else None
        green_run_id = str((green_result or {}).get("workflow_run_id", ""))
        session.steps.append({
            "action": "ipc_submit_green", "target": "execution.createRun",
            "result": green_result, "replay_result": replay_result,
            "response": green_submit, "replay_response": replay,
            "runs_before": runs_before_green, "runs_after": runs_after_green,
            "runs_after_replay": runs_after_replay,
            "verdict": "PASS" if (
                green_run_id.startswith("run-v2-")
                and (green_result or {}).get("state") == "created"
                and runs_after_green == runs_before_green + 1
                and (replay_result or {}).get("workflow_run_id") == green_run_id
                and runs_after_replay == runs_after_green
            ) else "FAIL",
        })
        return
    if slice_id == "03.4":
        session.type_into("一句话输入", "对账页要支持差异导出")
        session.press("生成开工方案", [
            "crew 7 人匹配", "7 人已匹配", "前端工程师 A", "人工节点（审批人：产品）",
        ])
        session.dump_read(
            ["节点 × 人 × 工具 9 个节点 = 8 Agent + 1 人工审批", "小深", "发布经理 C"],
            "full-team-mapping",
            absent=["无匹配岗位"],
        )
        session.phase_dumps["full"] = session.dump
        session.screenshot("v2-03.4-full-team.png")
        set_fe_qualification(False)
        try:
            session.type_into("一句话输入", "对账页要支持差异导出")
            session.press("生成开工方案", ["crew 缺岗位", "无匹配岗位", "缺 前端实现与自测"])
            session.phase_dumps["gap"] = session.dump
            session.screenshot("v2-03.4-missing-fe.png")
        finally:
            set_fe_qualification(True)
        return
    if slice_id == "03.2":
        for key, text, name, wf, count, conf in FLOW_INPUTS:
            session.type_into("一句话输入", text)
            session.press("生成开工方案", [
                f"已生成草案：{name} · 置信 {conf}",
                f"{name} · {count} 个节点",
            ])
            session.dump_read(
                ["目标可执行", "路线可跑", "人齐", "环境就绪", "开工 ⌘↵",
                 "置信 " + conf, wf, "人工审批"],
                f"flow-{key}-nodes",
            )
            session.flow_dumps[key] = session.dump
            (session.evidence / "logs" / f"axdump-03.2-flow-{key}.txt").write_text(
                session.dump, encoding="utf-8"
            )
            session.screenshot(f"v2-03.2-flow-{key}.png")
        # Flow switch: prototype ACTIONS.wizFlow keeps keyword confidence.
        session.type_into("一句话输入", FLOW_INPUTS[0][1])
        session.press("生成开工方案", ["已生成草案：需求驱动 · 置信 高"])
        session.press("用例驱动", ["已切流程：用例驱动", "用例驱动 · 6 个节点"])
        session.switch_dump = session.dump
        session.screenshot("v2-03.2-flow-switch.png")
        return
    if slice_id == "04.2":
        session.type_into("一句话输入", "对账页要支持差异导出")
        session.press("生成开工方案", [
            "路线可跑",
            "需求驱动 · 9 个节点 · 含人工审批",
            "需求驱动 · WF-001",
            "9 个（Agent 8 / 人工 1）",
            "可开工",
        ])
        session.dump_read(
            ["路线可跑", "需求驱动 · 9 个节点 · 含人工审批", "需求驱动 · WF-001",
             "9 个（Agent 8 / 人工 1）", "可开工"],
            "route-flow-A",
            absent=["未全绿"],
        )
        session.phase_dumps["A"] = session.dump
        session.screenshot("v2-04.2-flow-A.png")

        original = latest_plan_row()
        # Fixture (a): flow determined + 0 nodes -> route red.
        stop_client(runner, binary)
        zero_draft = json.loads(original["draft_json"])
        zero_draft["nodes"] = []
        update_plan_row(
            original["id"], original["flow_key"],
            json.dumps(zero_draft, ensure_ascii=False),
        )
        launch_client(runner, binary, evidence, "zero", session)
        session.press("需求工作台", [
            "路线可跑", "需求驱动 · 0 个节点", "未全绿", "四检未全绿，按钮禁用",
        ])
        session.dump_read(
            ["路线可跑", "需求驱动 · 0 个节点", "未全绿", "四检未全绿，按钮禁用"],
            "route-red-zero-nodes",
            absent=["需求驱动 · 9 个节点 · 含人工审批", "一次提交：需求 + 方案 + 映射 + 执行器计划"],
        )
        session.phase_dumps["zero"] = session.dump
        session.screenshot("v2-04.2-route-red-zero-nodes.png")

        # Fixture (b): no flow key / no flow name, 9 nodes -> route red.
        stop_client(runner, binary)
        noflow_draft = json.loads(original["draft_json"])
        noflow_draft.pop("flowName", None)
        noflow_draft["flowKey"] = ""
        update_plan_row(
            original["id"], "",
            json.dumps(noflow_draft, ensure_ascii=False),
        )
        launch_client(runner, binary, evidence, "noflow", session)
        session.press("需求工作台", [
            "路线可跑", "未确定 · 9 个节点", "未全绿", "四检未全绿，按钮禁用",
        ])
        session.dump_read(
            ["路线可跑", "未确定 · 9 个节点", "未全绿", "四检未全绿，按钮禁用"],
            "route-red-no-flow",
            absent=["需求驱动 · 9 个节点 · 含人工审批", "一次提交：需求 + 方案 + 映射 + 执行器计划"],
        )
        session.phase_dumps["noflow"] = session.dump
        session.screenshot("v2-04.2-route-red-no-flow.png")

        # Restore the real plan row, then switch B/C/D through the UI.
        stop_client(runner, binary)
        update_plan_row(original["id"], original["flow_key"], original["draft_json"])
        launch_client(runner, binary, evidence, "restored", session)
        session.press("需求工作台", [
            "路线可跑", "需求驱动 · 9 个节点 · 含人工审批", "可开工",
        ])
        session.dump_read(
            ["路线可跑", "需求驱动 · 9 个节点 · 含人工审批", "需求驱动 · WF-001",
             "9 个（Agent 8 / 人工 1）", "可开工"],
            "route-restored",
            absent=["未全绿"],
        )
        session.press("用例驱动", [
            "已切流程：用例驱动",
            "用例驱动 · 6 个节点 · 含人工审批",
            "用例驱动 · WF-002",
            "6 个（Agent 5 / 人工 1）",
            "可开工",
        ])
        session.dump_read(
            ["路线可跑", "用例驱动 · 6 个节点 · 含人工审批", "用例驱动 · WF-002",
             "6 个（Agent 5 / 人工 1）", "可开工"],
            "route-flow-B",
            absent=["需求驱动 · 9 个节点", "未全绿"],
        )
        session.phase_dumps["B"] = session.dump
        session.screenshot("v2-04.2-flow-B.png")
        session.press("问题驱动", [
            "已切流程：问题驱动",
            "问题驱动 · 4 个节点",
            "问题驱动 · WF-003",
            "4 个（Agent 4 / 人工 0）",
            "可开工",
        ])
        session.dump_read(
            ["路线可跑", "问题驱动 · 4 个节点", "问题驱动 · WF-003",
             "4 个（Agent 4 / 人工 0）", "可开工"],
            "route-flow-C",
            absent=["问题驱动 · 4 个节点 · 含人工审批", "未全绿"],
        )
        session.phase_dumps["C"] = session.dump
        session.screenshot("v2-04.2-flow-C.png")
        session.press("合规与治理", [
            "已切流程：合规与治理",
            "合规与治理 · 4 个节点",
            "合规与治理 · WF-002",
            "4 个（Agent 4 / 人工 0）",
            "可开工",
        ])
        session.dump_read(
            ["路线可跑", "合规与治理 · 4 个节点", "合规与治理 · WF-002",
             "4 个（Agent 4 / 人工 0）", "可开工"],
            "route-flow-D",
            absent=["合规与治理 · 4 个节点 · 含人工审批", "未全绿"],
        )
        session.phase_dumps["D"] = session.dump
        session.screenshot("v2-04.2-flow-D.png")
        return
    if slice_id == "24.2":
        session.press("Dev / Diagnostics", ["Open Design System", "Backup Now", "Restore…"])
        # Pick a real backup row from the app's backup listing (radio aria-label).
        session.press_desc("Select backup", ["Backup ID", "Restore…"])
        session.press("Restore…", [
            "Restore database snapshot", "I understand this replaces the current database",
            "Cancel", "Confirm Restore",
        ])
        time.sleep(0.4)
        session.refresh()
        restore_open_dump = session.dump
        restore_focus = parse_focused(session.focused())
        restore_ax = bool(re.search(r"AXGroup T=\[Restore database snapshot\]", restore_open_dump))
        session.phase_dumps["restore-open"] = restore_open_dump
        session.screenshot("v2-24.2-restore-open.png")
        session.steps.append({
            "action": "restore_dialog_open", "target": "Restore database snapshot",
            "ax_dialog_group": restore_ax,
            "dump_tokens": {
                k: k in restore_open_dump for k in (
                    "Restore database snapshot", "I understand this replaces the current database",
                    "Cancel", "Confirm Restore",
                )
            },
            "initial_focus": restore_focus,
            "verdict": "PASS" if (
                restore_ax
                and all(k in restore_open_dump for k in (
                    "Restore database snapshot", "I understand this replaces the current database",
                    "Cancel", "Confirm Restore",
                ))
                and restore_focus.get("role") == "AXCheckBox"
            ) else "FAIL",
        })

        # Disabled primary: Enter must not submit or close the dialog.
        exit_enter_disabled = session.key("Return")
        time.sleep(0.3)
        session.refresh()
        enter_disabled_dump = session.dump
        session.phase_dumps["restore-enter-disabled"] = enter_disabled_dump
        session.steps.append({
            "action": "restore_dialog_enter_disabled", "target": "Confirm Restore disabled",
            "exit": exit_enter_disabled,
            "still_open": "Restore database snapshot" in enter_disabled_dump,
            "verdict": "PASS" if (
                exit_enter_disabled == 0 and "Restore database snapshot" in enter_disabled_dump
            ) else "FAIL",
        })

        # Tab trap: checkbox(first) -> Cancel(last) -> wraps to checkbox; Shift+Tab wraps back.
        cycle_restore: list[dict] = []
        for key_name in ("Tab", "Tab", "shift-tab"):
            session.key(key_name)
            time.sleep(0.2)
            session.refresh()
            cycle_restore.append({
                "key": key_name,
                "focus": parse_focused(session.focused()),
                "still_open": "Restore database snapshot" in session.dump,
            })
        session.phase_dumps["restore-tab"] = session.dump
        session.screenshot("v2-24.2-restore-tab.png")
        restore_titles = [item["focus"].get("title", "") for item in cycle_restore]
        session.steps.append({
            "action": "restore_dialog_tab_trap", "target": "checkbox/Cancel cycle",
            "sequence": cycle_restore,
            "verdict": "PASS" if (
                all(item["still_open"] for item in cycle_restore)
                and len(restore_titles) == 3
                and restore_titles[0] == "Cancel"
                and restore_titles[1].startswith("I understand this replaces")
                and restore_titles[2] == "Cancel"
            ) else "FAIL",
        })

        # Escape closes and returns focus to the trigger button.
        exit_restore_esc = session.key("Escape")
        time.sleep(0.4)
        session.refresh()
        restore_esc_dump = session.dump
        restore_esc_focus = parse_focused(session.focused())
        session.phase_dumps["restore-esc"] = restore_esc_dump
        session.screenshot("v2-24.2-restore-esc-closed.png")
        session.steps.append({
            "action": "restore_dialog_escape", "target": "Escape-close-return-focus",
            "exit": exit_restore_esc,
            "closed": "Restore database snapshot" not in restore_esc_dump,
            "focus": restore_esc_focus,
            "verdict": "PASS" if (
                exit_restore_esc == 0
                and "Restore database snapshot" not in restore_esc_dump
                and restore_esc_focus.get("title") == "Restore…"
            ) else "FAIL",
        })

        # Second migrated dialog: Design System Sample Modal regression.
        session.press("Open Design System", ["Open Modal"])
        session.press("Open Modal", ["Sample Modal", "Cancel", "OK"])
        time.sleep(0.4)
        session.refresh()
        sample_open_dump = session.dump
        sample_focus = parse_focused(session.focused())
        session.phase_dumps["sample-open"] = sample_open_dump
        session.screenshot("v2-24.2-sample-open.png")
        session.key("Tab")
        time.sleep(0.2)
        session.refresh()
        sample_tab_focus = parse_focused(session.focused())
        session.steps.append({
            "action": "sample_dialog_open", "target": "Sample Modal",
            "ax_dialog_group": bool(re.search(r"AXGroup T=\[Sample Modal\]", sample_open_dump)),
            "initial_focus": sample_focus,
            "tab_focus": sample_tab_focus,
            "verdict": "PASS" if (
                re.search(r"AXGroup T=\[Sample Modal\]", sample_open_dump)
                and sample_focus.get("title") == "OK"
                and sample_tab_focus.get("title") == "Cancel"
            ) else "FAIL",
        })
        exit_sample_esc = session.key("Escape")
        time.sleep(0.4)
        session.refresh()
        sample_esc_dump = session.dump
        sample_esc_focus = parse_focused(session.focused())
        session.phase_dumps["sample-esc"] = sample_esc_dump
        session.steps.append({
            "action": "sample_dialog_escape", "target": "Escape-close-return-focus",
            "exit": exit_sample_esc,
            "closed": "Sample Modal" not in sample_esc_dump,
            "focus": sample_esc_focus,
            "verdict": "PASS" if (
                exit_sample_esc == 0 and "Sample Modal" not in sample_esc_dump
                and sample_esc_focus.get("title") == "Open Modal"
            ) else "FAIL",
        })
        session.press("Open Modal", ["Sample Modal", "Cancel", "OK"])
        time.sleep(0.4)
        session.refresh()
        sample_reopen_focus = parse_focused(session.focused())
        exit_sample_enter = session.key("Return")
        time.sleep(0.4)
        session.refresh()
        sample_enter_dump = session.dump
        sample_enter_focus = parse_focused(session.focused())
        session.phase_dumps["sample-enter"] = sample_enter_dump
        session.screenshot("v2-24.2-sample-enter-closed.png")
        session.steps.append({
            "action": "sample_dialog_enter", "target": "Enter-triggers-primary",
            "exit": exit_sample_enter,
            "reopened_focus": sample_reopen_focus,
            "closed": "Sample Modal" not in sample_enter_dump,
            "focus": sample_enter_focus,
            "verdict": "PASS" if (
                exit_sample_enter == 0
                and sample_reopen_focus.get("title") == "OK"
                and "Sample Modal" not in sample_enter_dump
                and sample_enter_focus.get("title") == "Open Modal"
            ) else "FAIL",
        })
        return
    if slice_id == "24.1":
        session.press("Dev / Diagnostics", ["Open Design System"])
        session.press("Open Design System", ["Design System", "Open Modal"])
        session.press("Open Modal", ["Sample Modal", "Cancel", "OK"])
        time.sleep(0.4)
        session.refresh()
        open_dump = session.dump
        initial_focus = parse_focused(session.focused())
        ax_dialog = bool(re.search(r"AXGroup T=\[Sample Modal\] D=\[Sample Modal\]", open_dump))
        session.phase_dumps["open"] = open_dump
        session.screenshot("v2-24.1-open.png")
        session.steps.append({
            "action": "dialog_open_focus", "target": "Sample Modal",
            "dump_tokens": {k: k in open_dump for k in ("Sample Modal", "Cancel", "OK")},
            "ax_dialog_group": ax_dialog,
            "initial_focus": initial_focus,
            "verdict": "PASS" if (
                all(k in open_dump for k in ("Sample Modal", "Cancel", "OK"))
                and ax_dialog
                and initial_focus.get("role") == "AXButton"
                and initial_focus.get("title") == "OK"
            ) else "FAIL",
        })

        # Tab on the primary (last focusable) wraps to the first control.
        exit_tab = session.key("Tab")
        time.sleep(0.3)
        session.refresh()
        focus_tab_wrap = parse_focused(session.focused())
        session.phase_dumps["tab-last"] = session.dump
        session.screenshot("v2-24.1-tab-wrap.png")
        session.steps.append({
            "action": "dialog_tab_trap", "target": "Tab-from-last",
            "exit": exit_tab, "focus": focus_tab_wrap,
            "still_open": "Sample Modal" in session.dump,
            "verdict": "PASS" if (
                exit_tab == 0 and focus_tab_wrap.get("title") == "Cancel"
                and "Sample Modal" in session.dump
            ) else "FAIL",
        })

        # Shift+Tab on the first control wraps to the last (primary).
        exit_shift_tab = session.key("shift-tab")
        time.sleep(0.3)
        session.refresh()
        focus_shift_wrap = parse_focused(session.focused())
        session.phase_dumps["tab-first"] = session.dump
        session.steps.append({
            "action": "dialog_tab_trap", "target": "ShiftTab-from-first",
            "exit": exit_shift_tab, "focus": focus_shift_wrap,
            "still_open": "Sample Modal" in session.dump,
            "verdict": "PASS" if (
                exit_shift_tab == 0 and focus_shift_wrap.get("title") == "OK"
                and "Sample Modal" in session.dump
            ) else "FAIL",
        })

        # Repeated Tab keeps cycling inside {Cancel, OK} and never leaves.
        cycle: list[str] = []
        for _ in range(4):
            session.key("Tab")
            time.sleep(0.15)
            session.refresh()
            cycle.append(parse_focused(session.focused()).get("title", ""))
        session.phase_dumps["tab-cycle"] = session.dump
        session.steps.append({
            "action": "dialog_tab_cycle", "target": "4xTab",
            "focus_titles": cycle,
            "still_open": "Sample Modal" in session.dump,
            "verdict": "PASS" if (
                cycle == ["Cancel", "OK", "Cancel", "OK"]
                and "Sample Modal" in session.dump
                and all(t in ("Cancel", "OK") for t in cycle)
            ) else "FAIL",
        })

        # Escape closes and returns focus to the trigger button.
        exit_esc = session.key("Escape")
        time.sleep(0.4)
        session.refresh()
        esc_dump = session.dump
        focus_after_esc = parse_focused(session.focused())
        session.phase_dumps["esc"] = esc_dump
        session.screenshot("v2-24.1-esc-closed.png")
        session.steps.append({
            "action": "dialog_escape", "target": "Escape-close-return-focus",
            "exit": exit_esc, "closed": "Sample Modal" not in esc_dump,
            "focus": focus_after_esc,
            "verdict": "PASS" if (
                exit_esc == 0 and "Sample Modal" not in esc_dump
                and focus_after_esc.get("title") == "Open Modal"
            ) else "FAIL",
        })

        # Reopen, Enter triggers the primary button (OK) and closes, focus returns.
        session.press("Open Modal", ["Sample Modal", "Cancel", "OK"])
        time.sleep(0.4)
        session.refresh()
        reopened_focus = parse_focused(session.focused())
        exit_enter = session.key("Return")
        time.sleep(0.4)
        session.refresh()
        enter_dump = session.dump
        focus_after_enter = parse_focused(session.focused())
        session.phase_dumps["enter"] = enter_dump
        session.screenshot("v2-24.1-enter-primary.png")
        session.steps.append({
            "action": "dialog_enter", "target": "Enter-triggers-primary",
            "exit": exit_enter, "reopened_focus": reopened_focus,
            "closed": "Sample Modal" not in enter_dump,
            "focus": focus_after_enter,
            "verdict": "PASS" if (
                exit_enter == 0
                and reopened_focus.get("title") == "OK"
                and "Sample Modal" not in enter_dump
                and focus_after_enter.get("title") == "Open Modal"
            ) else "FAIL",
        })
        return
    # Default: 03.1 contract/migration/dispatch path.
    session.type_into("一句话输入", INPUT)
    session.press("生成开工方案", ["草案与四检", "四检（开工页同源，随本机状态变）："])
    session.dump_read(
        ["标题（可以改；没有一个必填项）", "验收（每条一行，goal 要求 ≥2 条）",
         "目标可执行", "路线可跑", "人齐", "环境就绪", "开工 ⌘↵"],
        "draft-and-four-gates",
    )
    session.screenshot(f"v2-{slice_id}-draft.png")


def prototype_probe_js(slice_id: str) -> str:
    common = """  const $=s=>document.querySelector(s);
  const fire=(el,t)=>el.dispatchEvent(new Event(t,{bubbles:true}));
  const R={};
  try{
    $('#nav-launch').click();
    R.launch={
      launchChecks:$('#launchChecks')?$('#launchChecks').innerText.replace(/\\s+/g,' '):null,
      plainInput:$('#plainInput')?$('#plainInput').id:null,
      genDraft:$('#genDraft')?$('#genDraft').innerText:null,
      stripe:document.body.innerText.indexOf('生成方案不占执行器，也不建 Run')>=0,
    };
    const gen=(text,flowKey)=>{
      $('#nav-launch').click();
      const input=$('#plainInput');
      input.value=text; fire(input,'input'); fire(input,'change');
      $('#genDraft').click();
      const toasts=Array.from(document.querySelectorAll('#toastRoot .toast'));
      const lastToast=toasts.length?toasts[toasts.length-1].innerText.replace(/\\s+/g,' ').trim():null;
      const d=window.__v6.state().draft;
      const flowName=lastToast&&lastToast.indexOf('已生成草案：')>=0
        ? lastToast.split('已生成草案：')[1].split(' · ')[0] : null;
      return {
        input:text,
        flowKey:d.flowKey, flowName:flowName,
        conf:d.conf, nodes:d.nodes.length,
        agents:d.nodes.filter(n=>n.type==='agent').length,
        approvals:d.nodes.filter(n=>n.type==='approval').length,
        acc:d.acc.slice(),
        toast:lastToast,
        draftReadyBadge:$('#draftReadyBadge')?$('#draftReadyBadge').innerText:null,
        draftAcc:$('#draftAcc')?$('#draftAcc').value:null,
        checks:Array.from(document.querySelectorAll('#checks .check')).map(x=>x.innerText.replace(/\\s+/g,' ')),
        launchBtn:$('#launchBtn')?{disabled:$('#launchBtn').hasAttribute('disabled'),text:$('#launchBtn').innerText}:null,
        launchChecks:$('#launchChecks')?$('#launchChecks').innerText.replace(/\\s+/g,' '):null,
        nodeList:$('#nodeList')?true:false,
      };
    };
"""
    if slice_id == "03.2":
        gen_calls = "\n".join(
            f"    R.flow{key}=gen({json.dumps(text, ensure_ascii=False)});"
            for key, text, *_ in FLOW_INPUTS
        )
        return (
            "(() => {\n" + common + gen_calls + "\n"
            "    gen('对账页要支持差异导出');\n"
            "    $('#nav-wizard').click();\n"
            "    $('#wizFlow-B').click();\n"
            "    const sw=window.__v6.state().draft;\n"
            "    const ts=Array.from(document.querySelectorAll('#toastRoot .toast'));\n"
            "    R.switch={flowKey:sw.flowKey,conf:sw.conf,nodes:sw.nodes.length,"
            "toast:ts.length?ts[ts.length-1].innerText.replace(/\\s+/g,' ').trim():null};\n"
            "  }catch(e){ R.error=e.message; }\n"
            "  return JSON.stringify(R);\n})()"
        )
    if slice_id == "03.3":
        return (
            "(() => {\n" + common
            + "    R.initial=gen('对账页要支持差异导出');\n"
            + "    const setAcc=v=>{const el=$('#draftAcc'); el.value=v; fire(el,'input'); fire(el,'change');"
            "  const d=window.__v6.state().draft;"
            "  return {acc:d.acc.slice(), chip:$('#lc-acc')?$('#lc-acc').innerText.replace(/\\s+/g,' '):null,"
            "goalReason:window.__v6.checkReason().goal};};\n"
            + "    R.one=setAcc('对账差异清单可导出');\n"
            + "    R.two=setAcc('对账差异清单可导出\\n导出要带时间戳');\n"
            + "  }catch(e){ R.error=e.message; }\n"
            + "  return JSON.stringify(R);\n})()"
        )
    if slice_id == "04.1":
        return (
            "(() => {\n" + common
            + "    const snap=()=>{"
            "$('#nav-launch').click();"
            "const goalChip=$('#lc-goal')?$('#lc-goal').innerText.replace(/\\s+/g,' '):null;"
            "const accChip=$('#lc-acc')?$('#lc-acc').innerText.replace(/\\s+/g,' '):null;"
            "$('#nav-draft').click();"
            "return {goalChip,accChip,"
            "goalCheck:$('#check-goal')?$('#check-goal').innerText.replace(/\\s+/g,' '):null,"
            "badge:$('#draftReadyBadge')?$('#draftReadyBadge').innerText:null,"
            "btnDisabled:$('#launchBtn')?$('#launchBtn').hasAttribute('disabled'):null};};\n"
            + "    R.initial=gen('对账页要支持差异导出');\n"
            + "    const setTitle=v=>{const el=$('#draftTitle'); el.value=v; fire(el,'input'); fire(el,'change'); return snap();};\n"
            + "    const setAcc=v=>{const el=$('#draftAcc'); el.value=v; fire(el,'input'); fire(el,'change'); return snap();};\n"
            + "    R.empty=setTitle('');\n"
            + "    R.short=setTitle('对账');\n"
            + "    R.good=setTitle('对账页差异导出');\n"
            + "    R.one=setAcc('对账差异清单可导出');\n"
            + "    R.two=setAcc('对账差异清单可导出\\n导出要带时间戳');\n"
            + "  }catch(e){ R.error=e.message; }\n"
            + "  return JSON.stringify(R);\n})()"
        )
    if slice_id == "03.5":
        return (
            "(() => {\n" + common
            + "    const ids=['N1','N2','N3','N4','N5','N6','N7','N8','N9'];\n"
            + "    const snap=()=>({"
            "badges:Object.fromEntries(ids.map(i=>{const el=document.getElementById('toolBadge-'+i);return [i, el?el.innerText.replace(/\\s+/g,' ').trim():null];})),"
            "whys:Object.fromEntries(ids.map(i=>{const el=document.getElementById('why-'+i);return [i, el?el.innerText.replace(/\\s+/g,' ').trim():null];})),"
            "tools:Object.fromEntries(ids.map(i=>{const el=document.getElementById('tool-'+i);return [i, el?(el.value!==undefined?el.value:el.innerText.trim()):null];})),"
            "checkEnv:$('#check-env')?$('#check-env').innerText.replace(/\\s+/g,' ').trim():null});\n"
            + "    R.full=gen('对账页要支持差异导出');\n"
            + "    R.fullSnap=snap();\n"
            + "    $('#nav-launch').click();\n"
            + "    R.fullEnvChip=$('#lc-env')?$('#lc-env').innerText.replace(/\\s+/g,' '):null;\n"
            + "    $('#nav-draft').click();\n"
            + "    $('[data-act=red][data-id=env]').click();\n"
            + "    R.zeroSnap=snap();\n"
            + "    $('#nav-launch').click();\n"
            + "    R.zeroEnvChip=$('#lc-env')?$('#lc-env').innerText.replace(/\\s+/g,' '):null;\n"
            + "  }catch(e){ R.error=e.message; }\n"
            + "  return JSON.stringify(R);\n})()"
        )
    if slice_id == "03.4":
        return (
            "(() => {\n" + common
            + "    R.full=gen('对账页要支持差异导出');\n"
            + "    R.fullEmps=Array.from(document.querySelectorAll('#nodeList [id^=emp-]'))"
            ".map(x=>x.innerText.replace(/\\s+/g,' ').trim());\n"
            + "    R.fullCheckCrew=window.__v6.checkReason().crew;\n"
            + "    R.fullApproval=$('#emp-N8')?$('#emp-N8').innerText.replace(/\\s+/g,' ').trim():null;\n"
            + "    $('#nav-launch').click();\n"
            + "    R.fullCrewChip=$('#lc-crew')?$('#lc-crew').innerText.replace(/\\s+/g,' '):null;\n"
            + "    $('#nav-draft').click();\n"
            + "    $('[data-act=red][data-id=crew]').click();\n"
            + "    R.gap={reason:window.__v6.checkReason().crew,"
            "badge:$('#emp-N4')?$('#emp-N4').innerText.replace(/\\s+/g,' ').trim():null};\n"
            + "    $('#nav-launch').click();\n"
            + "    R.gapChip=$('#lc-crew')?$('#lc-crew').innerText.replace(/\\s+/g,' '):null;\n"
            + "  }catch(e){ R.error=e.message; }\n"
            + "  return JSON.stringify(R);\n})()"
        )
    if slice_id == "04.2":
        return (
            "(() => {\n" + common
            + "    const toast=()=>{const ts=Array.from(document.querySelectorAll('#toastRoot .toast'));"
            "return ts.length?ts[ts.length-1].innerText.replace(/\\s+/g,' ').trim():null;};\n"
            + "    const snap=()=>{"
            "const d=window.__v6.state().draft;"
            "const cards=Array.from(document.querySelectorAll('.card'));"
            "const card=cards.find(c=>{const h=c.querySelector('h3'); return !!(h && h.innerText.trim()==='草案快照');});"
            "const kv=card?Array.from(card.querySelectorAll('.kv > div')).map(x=>x.innerText.replace(/\\s+/g,' ').trim()):[];"
            "const pick=k=>{const i=kv.indexOf(k); return i>=0?kv[i+1]:null;};"
            "return {flowKey:d.flowKey, nodes:d.nodes.length,"
            "agents:d.nodes.filter(n=>n.type==='agent').length,"
            "approvals:d.nodes.filter(n=>n.type==='approval').length,"
            "snapFlow:pick('流程'), snapNodes:pick('节点'),"
            "checkRoute:$('#check-route')?$('#check-route').innerText.replace(/\\s+/g,' ').trim():null,"
            "badge:$('#draftReadyBadge')?$('#draftReadyBadge').innerText:null,"
            "btnDisabled:$('#launchBtn')?$('#launchBtn').hasAttribute('disabled'):null,"
            "launchBtn:$('#launchBtn')?{disabled:$('#launchBtn').hasAttribute('disabled'),text:$('#launchBtn').innerText}:null,"
            "checks:Array.from(document.querySelectorAll('#checks .check')).map(x=>x.innerText.replace(/\\s+/g,' '))};};\n"
            + "    R.gen=gen('对账页要支持差异导出');\n"
            + "    $('#nav-launch').click();\n"
            + "    R.lcRouteLaunch=!!$('#lc-route');\n"
            + "    $('#nav-draft').click();\n"
            + "    R.A=(()=>{const s=snap(); s.toast=toast(); s.lcRouteDraft=!!$('#lc-route'); return s;})();\n"
            + "    const sw=k=>{"
            "$('#nav-wizard').click();"
            "$('#wizFlow-'+k).click();"
            "const t=toast();"
            "$('#nav-draft').click();"
            "const s=snap(); s.toast=t; return s;};\n"
            + "    R.B=sw('B'); R.C=sw('C'); R.D=sw('D');\n"
            + "  }catch(e){ R.error=e.message; }\n"
            + "  return JSON.stringify(R);\n})()"
        )
    if slice_id == "04.4":
        return (
            "(() => {\n" + common
            + "    const snap=()=>{"
            "$('#nav-draft').click();"
            "const checkEnv=$('#check-env')?$('#check-env').innerText.replace(/\\s+/g,' ').trim():null;"
            "const envFailEl=$('#envFail');"
            "const envFail=envFailEl?envFailEl.innerText.replace(/\\s+/g,' ').trim():null;"
            "const badge=$('#draftReadyBadge')?$('#draftReadyBadge').innerText:null;"
            "const btn=$('#launchBtn')?{disabled:$('#launchBtn').hasAttribute('disabled'),text:$('#launchBtn').innerText}:null;"
            "$('#nav-launch').click();"
            "const envChip=$('#lc-env')?$('#lc-env').innerText.replace(/\\s+/g,' ').trim():null;"
            "$('#nav-draft').click();"
            "return {envChip, checkEnv, envFail, badge, btn};};\n"
            + "    R.full=gen('对账页要支持差异导出');\n"
            + "    R.healthy=snap();\n"
            + "    $('#nav-draft').click();\n"
            + "    $('[data-act=red][data-id=env]').click();\n"
            + "    R.zero=snap();\n"
            + "    $('#nav-executors').click();\n"
            + "    $('[data-act=toggleAllBad]').click();\n"
            + "    gen('对账页要支持差异导出');\n"
            + "    R.restored=snap();\n"
            + "  }catch(e){ R.error=e.message; }\n"
            + "  return JSON.stringify(R);\n})()"
        )
    if slice_id == "07.1":
        return (
            "(() => {\n" + common
            + "    const toast=()=>{const ts=Array.from(document.querySelectorAll('#toastRoot .toast'));"
            "return ts.length?ts[ts.length-1].innerText.replace(/\\s+/g,' ').trim():null;};\n"
            + "    R.gen=gen('对账页要支持差异导出');\n"
            + "    const before=window.__v6.state().launched;\n"
            + "    $('#launchBtn').click();\n"
            + "    const L=window.__v6.state().launched;\n"
            + "    R.receipt={toast:toast(),"
            "runId:L?L.runId:null,"
            "sessionsEst:L?L.sessionsEst:null,"
            "candidates:L?L.candidates:null,"
            "knowledgeBrought:L?L.knowledgeBrought.map(k=>k.id):null,"
            "hadLaunchedBefore:!!before,"
            "stripRunId:$('#stripRunId')?$('#stripRunId').innerText:null};\n"
            + "  }catch(e){ R.error=e.message; }\n"
            + "  return JSON.stringify(R);\n})()"
        )
    if slice_id == "07.2":
        return (
            "(() => {\n" + common
            + "    const txt=(sel)=>{const el=document.querySelector(sel);"
            "return el?el.innerText.replace(/\\s+/g,' ').trim():null;};\n"
            + "    R.gen=gen('对账页要支持差异导出');\n"
            + "    const before=!!(window.__v6.state().launched);\n"
            + "    $('#launchBtn').click();\n"
            + "    const notes=Array.from(document.querySelectorAll('#launchStrip .tiny.muted'))"
            ".map(e=>e.innerText.replace(/\\s+/g,' ').trim());\n"
            + "    R.strip={exists:!!document.querySelector('#launchStrip'),"
            "hadLaunchedBefore:before,"
            "title:txt('#launchStrip .t span'),"
            "runId:txt('#stripRunId'),"
            "metrics:txt('#stripMetrics'),"
            "sessions:txt('#estSessions'),"
            "knowledge:txt('#estKnowledge'),"
            "knowledgeIds:txt('#estKnowledgeIds'),"
            "candidates:txt('#estCandidates'),"
            "notes:notes};\n"
            + "  }catch(e){ R.error=e.message; }\n"
            + "  return JSON.stringify(R);\n})()"
        )
    if slice_id == "08.1":
        return (
            "(async () => {\n" + common
            + "    const sleep=(ms)=>new Promise(r=>setTimeout(r,ms));\n"
            + "    const txt=(sel)=>{const el=document.querySelector(sel);"
            "return el?el.innerText.replace(/\\s+/g,' ').trim():null;};\n"
            + "    const toast=()=>{const ts=Array.from(document.querySelectorAll('#toastRoot .toast'));"
            "return ts.length?ts[ts.length-1].innerText.replace(/\\s+/g,' ').trim():null;};\n"
            + "    R.gen=gen('对账页要支持差异导出');\n"
            + "    $('#launchBtn').click();\n"
            + "    await sleep(150);\n"
            + "    const launched={stripExists:!!document.querySelector('#launchStrip'),"
            "runId:txt('#stripRunId'),countdown:txt('#undoCount'),undoLabel:txt('#undoBtn')};\n"
            + "    $('#ff99').click();\n"
            + "    await sleep(350);\n"
            + "    const ff99={toast:toast(),countdown:txt('#undoCount'),undoLabel:txt('#undoBtn')};\n"
            + "    $('#undoBtn').click();\n"
            + "    await sleep(120);\n"
            + "    const run=window.__v6.run();\n"
            + "    const undone={toast:toast(),notice:txt('#undoneNotice'),"
            "stripExists:!!document.querySelector('#launchStrip'),"
            "runState:run?run.state:null};\n"
            + "    $('#launchBtn').click();\n"
            + "    await sleep(120);\n"
            + "    const relaunched={toast:toast(),runId:txt('#stripRunId'),"
            "stripExists:!!document.querySelector('#launchStrip'),"
            "noticeAbsent:!document.querySelector('#undoneNotice')};\n"
            + "    R.withdraw={launched:launched,ff99:ff99,undone:undone,relaunched:relaunched};\n"
            + "  }catch(e){ R.error=e.message; }\n"
            + "  return JSON.stringify(R);\n})()"
        )
    if slice_id == "08.2":
        return (
            "(async () => {\n" + common
            + "    const sleep=(ms)=>new Promise(r=>setTimeout(r,ms));\n"
            + "    const txt=(sel)=>{const el=document.querySelector(sel);"
            "return el?el.innerText.replace(/\\s+/g,' ').trim():null;};\n"
            + "    const toast=()=>{const ts=Array.from(document.querySelectorAll('#toastRoot .toast'));"
            "return ts.length?ts[ts.length-1].innerText.replace(/\\s+/g,' ').trim():null;};\n"
            + "    const undoDisabled=()=>{const b=document.querySelector('#undoBtn');"
            "return b?!!b.disabled:null;};\n"
            + "    R.gen=gen('对账页要支持差异导出');\n"
            + "    $('#launchBtn').click();\n"
            + "    await sleep(150);\n"
            + "    const launched={stripExists:!!document.querySelector('#launchStrip'),"
            "runId:txt('#stripRunId'),countdown:txt('#undoCount'),undoLabel:txt('#undoBtn')};\n"
            + "    $('#ff101').click();\n"
            + "    await sleep(350);\n"
            + "    const ff101={toast:toast(),countdown:txt('#undoCount'),undoLabel:txt('#undoBtn'),"
            "disabled:undoDisabled()};\n"
            + "    $('#undoBtn').click();\n"
            + "    await sleep(120);\n"
            + "    const run1=window.__v6.run();\n"
            + "    const fail1={toast:toast(),noticeAbsent:!document.querySelector('#undoneNotice'),"
            "stripExists:!!document.querySelector('#launchStrip'),"
            "runState:run1?run1.state:null,undoLabel:txt('#undoBtn'),disabled:undoDisabled()};\n"
            + "    $('#undoBtn').click();\n"
            + "    await sleep(120);\n"
            + "    const run2=window.__v6.run();\n"
            + "    const fail2={toast:toast(),noticeAbsent:!document.querySelector('#undoneNotice'),"
            "stripExists:!!document.querySelector('#launchStrip'),"
            "runState:run2?run2.state:null,undoLabel:txt('#undoBtn'),disabled:undoDisabled()};\n"
            + "    R.withdraw={launched:launched,ff101:ff101,fail1:fail1,fail2:fail2};\n"
            + "  }catch(e){ R.error=e.message; }\n"
            + "  return JSON.stringify(R);\n})()"
        )
    if slice_id == "09.1":
        return (
            "(async () => {\n" + common
            + "    const sleep=(ms)=>new Promise(r=>setTimeout(r,ms));\n"
            + "    const txt=(sel)=>{const el=document.querySelector(sel);"
            "return el?el.innerText.replace(/\\s+/g,' ').trim():null;};\n"
            + "    const read=()=>({bar:txt('#metricsBar'),req:txt('#mReq'),inputs:txt('#mIn'),"
            "clicks:txt('#mClick'),used:txt('#mUsed'),goal:txt('#mGoal'),"
            "goalTitle:$('#mGoal')?$('#mGoal').getAttribute('title'):null,"
            "over:!!$('#metricsBar')&&/over/.test($('#metricsBar').className),"
            "badge:!!$('#metricsBar')&&$('#metricsBar').innerText.indexOf('超 90 s')>=0});\n"
            + "    const setVal=(sel,v)=>{const el=$(sel); if(!el) throw new Error('missing '+sel);"
            "el.value=v; fire(el,'input'); fire(el,'change');};\n"
            + "    const initial=read();\n"
            + "    setVal('#plainInput','对账页要支持差异导出');\n"
            + "    await sleep(260);\n"
            + "    const afterInput=read();\n"
            + "    $('#genDraft').click();\n"
            + "    await sleep(260);\n"
            + "    const afterGen=read();\n"
            + "    setVal('#draftTitle','对账差异导出');\n"
            + "    await sleep(260);\n"
            + "    const afterEdit1={read:read(),inputs:window.__v6.metrics().inputs,fields:Object.keys(window.__v6.metrics().fields)};\n"
            + "    setVal('#draftTitle','对账差异导出页');\n"
            + "    await sleep(260);\n"
            + "    const afterEdit2={read:read(),inputs:window.__v6.metrics().inputs,fields:Object.keys(window.__v6.metrics().fields)};\n"
            + "    window.__v6.state().metrics.start=Date.now()-95000;\n"
            + "    if(typeof render==='function') render();\n"
            + "    await sleep(350);\n"
            + "    const over={read:read(),elapsed:window.__v6.metrics().start};\n"
            + "    const d=window.__v6.state().draft;\n"
            + "    R.draft={launchBtn:$('#launchBtn')?{disabled:$('#launchBtn').hasAttribute('disabled'),text:$('#launchBtn').innerText}:null,"
            "checks:Array.from(document.querySelectorAll('#checks .check')).map(x=>x.innerText.replace(/\\s+/g,' ')),"
            "draftTitle:$('#draftTitle')?$('#draftTitle').value:null,"
            "draftAcc:$('#draftAcc')?$('#draftAcc').value:null};\n"
            + "    R.metrics={initial:initial,afterInput:afterInput,afterGen:afterGen,"
            "afterEdit1:afterEdit1,afterEdit2:afterEdit2,over:over};\n"
            + "  }catch(e){ R.error=e.message; }\n"
            + "  return JSON.stringify(R);\n})()"
        )
    if slice_id == "09.2":
        return (
            "(async () => {\n" + common
            + "    const sleep=(ms)=>new Promise(r=>setTimeout(r,ms));\n"
            + "    const txt=(sel)=>{const el=document.querySelector(sel);"
            "return el?el.innerText.replace(/\\s+/g,' ').trim():null;};\n"
            + "    const setVal=(sel,v)=>{const el=$(sel); if(!el) throw new Error('missing '+sel);"
            "el.value=v; fire(el,'input'); fire(el,'change');};\n"
            + "    const read=()=>({bar:txt('#metricsBar'),req:txt('#mReq'),inputs:txt('#mIn'),"
            "clicks:txt('#mClick'),used:txt('#mUsed'),frozen:txt('#mFrozen'),goal:txt('#mGoal'),"
            "strip:txt('#stripMetrics'),stripExists:!!$('#launchStrip'),runId:txt('#stripRunId'),"
            "m:window.__v6.metrics()});\n"
            + "    $('#nav-launch').click();\n"
            + "    setVal('#plainInput','对账页要支持差异导出');\n"
            + "    $('#genDraft').click();\n"
            + "    await sleep(300);\n"
            + "    const drafted=read();\n"
            + "    $('#nav-draft').click(); $('#nav-launch').click();\n"
            + "    await sleep(120);\n"
            + "    const reentered=read();\n"
            + "    setVal('#plainInput','对账页要支持差异导出');\n"
            + "    $('#genDraft').click();\n"
            + "    await sleep(300);\n"
            + "    $('#launchBtn').click();\n"
            + "    await sleep(200);\n"
            + "    const launched=read();\n"
            + "    await sleep(1600);\n"
            + "    const after15s=read();\n"
            + "    $('#nav-launch').click();\n"
            + "    await sleep(150);\n"
            + "    const reenteredLaunchPage=read();\n"
            + "    $('#nav-draft').click();\n"
            + "    await sleep(150);\n"
            + "    const reenteredLaunched=read();\n"
            + "    R.draft={launchBtn:$('#launchBtn')?{disabled:$('#launchBtn').hasAttribute('disabled'),text:$('#launchBtn').innerText}:null,"
            "checks:Array.from(document.querySelectorAll('#checks .check')).map(x=>x.innerText.replace(/\\s+/g,' ')),"
            "draftTitle:$('#draftTitle')?$('#draftTitle').value:null,"
            "draftAcc:$('#draftAcc')?$('#draftAcc').value:null};\n"
            + "    R.metricsFrozen={drafted:drafted,reentered:reentered,launched:launched,"
            "after15s:after15s,reenteredLaunchPage:reenteredLaunchPage,"
            "reenteredLaunched:reenteredLaunched};\n"
            + "  }catch(e){ R.error=e.message; }\n"
            + "  return JSON.stringify(R);\n})()"
        )
    if slice_id == "24.2":
        return (
            "(async () => {\n" + common
            + "    const sleep=(ms)=>new Promise(r=>setTimeout(r,ms));\n"
            + "    const txt=(el)=>el?el.innerText.replace(/\\s+/g,' ').trim():null;\n"
            + "    try{\n"
            + "      const modal=()=>document.querySelector('#modal');\n"
            + "      const focusables=(root)=>Array.from(root.querySelectorAll('button:not([disabled]),input:not([disabled]),select:not([disabled]),textarea:not([disabled]),[tabindex]:not([tabindex=\"-1\"])'));\n"
            + "      // Dialog A: node detail (run page, no .mf primary).\n"
            + "      $('#nav-launch').click();\n"
            + "      const pin=$('#plainInput'); pin.value='对账页要支持差异导出'; fire(pin,'input'); fire(pin,'change');\n"
            + "      $('#genDraft').click();\n"
            + "      $('#launchBtn').click();\n"
            + "      await sleep(60);\n"
            + "      $('#nav-run').click();\n"
            + "      await sleep(40);\n"
            + "      const dtrig=$('#detail-N1');\n"
            + "      if(!dtrig) throw new Error('no detail trigger');\n"
            + "      dtrig.click();\n"
            + "      await sleep(40);\n"
            + "      const dm=modal();\n"
            + "      const dlist=dm?focusables(dm):[];\n"
            + "      const dfirst=dlist[0], dlast=dlist[dlist.length-1];\n"
            + "      const da0=document.activeElement;\n"
            + "      R.detail={exists:!!dm, role:dm?dm.getAttribute('role'):null,"
            " ariaModal:dm?dm.getAttribute('aria-modal'):null, dataReq:dm?dm.getAttribute('data-req'):null,"
            " title:dm?txt(dm.querySelector('.mh h3')):null, hasFooterPrimary:!!(dm&&dm.querySelector('.mf .btn.pri')),"
            " focusInside:!!(dm&&dm.contains(da0)), focusTag:da0&&da0.tagName||null, focusCount:dlist.length};\n"
            + "      window.dispatchEvent(new KeyboardEvent('keydown',{key:'Tab',bubbles:true}));\n"
            + "      const dTab=document.activeElement;\n"
            + "      window.dispatchEvent(new KeyboardEvent('keydown',{key:'Tab',shiftKey:true,bubbles:true}));\n"
            + "      const dShift=document.activeElement;\n"
            + "      R.detailTab={staysInside:!!(dm&&dm.contains(dTab)&&dm.contains(dShift)),"
            " tabFirst:dTab===dfirst, shiftLast:dShift===dlast, single:dlist.length===1};\n"
            + "      window.dispatchEvent(new KeyboardEvent('keydown',{key:'Enter',bubbles:true}));\n"
            + "      await sleep(30);\n"
            + "      R.detailEnter={staysOpen:!!modal(), closed:!modal()};\n"
            + "      window.dispatchEvent(new KeyboardEvent('keydown',{key:'Escape',bubbles:true}));\n"
            + "      await sleep(30);\n"
            + "      const da1=document.activeElement;\n"
            + "      R.detailEscape={closed:!modal(), focusBackToTrigger:da1===dtrig, activeId:da1&&da1.id||null};\n"
            + "      // Dialog B: knowledge review (footer primary + textarea).\n"
            + "      $('#nav-knowledge').click();\n"
            + "      await sleep(40);\n"
            + "      const rtrig=document.querySelector('[data-act=review]');\n"
            + "      if(!rtrig) throw new Error('no review trigger');\n"
            + "      rtrig.click();\n"
            + "      await sleep(40);\n"
            + "      const rm=modal();\n"
            + "      const rprim=rm?rm.querySelector('.mf .btn.pri'):null;\n"
            + "      const rlist=rm?focusables(rm):[];\n"
            + "      const rfirst=rlist[0], rlast=rlist[rlist.length-1];\n"
            + "      R.review={exists:!!rm, role:rm?rm.getAttribute('role'):null,"
            " ariaModal:rm?rm.getAttribute('aria-modal'):null, dataReq:rm?rm.getAttribute('data-req'):null,"
            " title:rm?txt(rm.querySelector('.mh h3')):null, primary:rm?txt(rprim):null,"
            " hasFooterPrimary:!!(rm&&rm.querySelector('.mf .btn.pri')),"
            " focusPrimary:document.activeElement===rprim};\n"
            + "      window.dispatchEvent(new KeyboardEvent('keydown',{key:'Tab',bubbles:true}));\n"
            + "      const afterForward=document.activeElement;\n"
            + "      window.dispatchEvent(new KeyboardEvent('keydown',{key:'Tab',shiftKey:true,bubbles:true}));\n"
            + "      const afterBack=document.activeElement;\n"
            + "      R.reviewTab={fromLastToFirst:afterForward===rfirst, fromFirstToLast:afterBack===rlast};\n"
            + "      const toasts=()=>Array.from(document.querySelectorAll('#toastRoot .toast'));\n"
            + "      const t0=toasts().length;\n"
            + "      const ta=document.querySelector('#reviewNote');\n"
            + "      let taEnter={skipped:true};\n"
            + "      if(ta){ ta.focus(); ta.dispatchEvent(new KeyboardEvent('keydown',{key:'Enter',bubbles:true}));"
            " taEnter={stillOpen:!!modal(), toastDelta:toasts().length-t0}; }\n"
            + "      R.reviewTextarea=taEnter;\n"
            + "      if(rprim){ rprim.focus(); rprim.dispatchEvent(new KeyboardEvent('keydown',{key:'Enter',bubbles:true})); }\n"
            + "      await sleep(40);\n"
            + "      const lastToast=toasts().length?toasts()[toasts().length-1].innerText.replace(/\\s+/g,' ').trim():null;\n"
            + "      R.reviewEnter={toast:lastToast, stillOpen:!!modal()};\n"
            + "      window.dispatchEvent(new KeyboardEvent('keydown',{key:'Escape',bubbles:true}));\n"
            + "      await sleep(40);\n"
            + "      const ra1=document.activeElement;\n"
            + "      R.reviewEscape={closed:!modal(), focusBackToTrigger:ra1===rtrig, activeAct:ra1&&ra1.getAttribute?ra1.getAttribute('data-act'):null};\n"
            + "    }catch(e){ R.error=String(e&&e.message||e); }\n"
            + "  }catch(e){ R.error=e.message; }\n"
            + "  return JSON.stringify(R);\n})()"
        )
    if slice_id == "24.1":
        return (
            "(async () => {\n" + common
            + "    const sleep=(ms)=>new Promise(r=>setTimeout(r,ms));\n"
            + "    const txt=(el)=>el?el.innerText.replace(/\\s+/g,' ').trim():null;\n"
            + "    try{\n"
            + "      $('#nav-knowledge').click();\n"
            + "      const trig=document.querySelector('[data-act=review]');\n"
            + "      if(!trig) throw new Error('no review trigger');\n"
            + "      trig.click();\n"
            + "      await sleep(60);\n"
            + "      const modal=()=>document.querySelector('#modal');\n"
            + "      const m=modal();\n"
            + "      const focusables=(root)=>Array.from(root.querySelectorAll('button:not([disabled]),input:not([disabled]),select:not([disabled]),textarea:not([disabled]),[tabindex]:not([tabindex=\"-1\"])'));\n"
            + "      const prim=m?m.querySelector('.mf .btn.pri'):null;\n"
            + "      const list=m?focusables(m):[];\n"
            + "      const first=list[0], last=list[list.length-1];\n"
            + "      const a0=document.activeElement;\n"
            + "      R.open={exists:!!m, role:m?m.getAttribute('role'):null, ariaModal:m?m.getAttribute('aria-modal'):null,"
            " ariaLabel:m?m.getAttribute('aria-label'):null, dataReq:m?m.getAttribute('data-req'):null,"
            " title:m?txt(m.querySelector('.mh h3')):null, primary:m?txt(prim):null,"
            " primaryInFooter:!!(m&&m.querySelector('.mf .btn.pri')),"
            " focusInitial:{isPrimary:a0===prim, id:a0&&a0.id||null, tag:a0&&a0.tagName||null}};\n"
            + "      window.dispatchEvent(new KeyboardEvent('keydown',{key:'Tab',bubbles:true}));\n"
            + "      const afterForward=document.activeElement;\n"
            + "      window.dispatchEvent(new KeyboardEvent('keydown',{key:'Tab',shiftKey:true,bubbles:true}));\n"
            + "      const afterBack=document.activeElement;\n"
            + "      R.tabTrap={fromLastToFirst:afterForward===first, fromFirstToLast:afterBack===last,"
            " firstId:first&&first.id||null, lastId:last&&last.id||null};\n"
            + "      const toasts=()=>Array.from(document.querySelectorAll('#toastRoot .toast'));\n"
            + "      const t0=toasts().length;\n"
            + "      const ta=document.querySelector('#reviewNote');\n"
            + "      let taEnter={skipped:true};\n"
            + "      if(ta){ ta.focus(); ta.dispatchEvent(new KeyboardEvent('keydown',{key:'Enter',bubbles:true}));"
            " taEnter={stillOpen:!!modal(), toastDelta:toasts().length-t0, activeTag:document.activeElement.tagName}; }\n"
            + "      R.enterTextarea=taEnter;\n"
            + "      if(prim){ prim.focus(); prim.dispatchEvent(new KeyboardEvent('keydown',{key:'Enter',bubbles:true})); }\n"
            + "      await sleep(40);\n"
            + "      const lastToast=toasts().length?toasts()[toasts().length-1].innerText.replace(/\\s+/g,' ').trim():null;\n"
            + "      R.enterPrimary={toast:lastToast, stillOpen:!!modal()};\n"
            + "      window.dispatchEvent(new KeyboardEvent('keydown',{key:'Escape',bubbles:true}));\n"
            + "      await sleep(40);\n"
            + "      const a1=document.activeElement;\n"
            + "      R.escape={closed:!modal(), focusBackToTrigger:a1===trig, activeAct:a1&&a1.getAttribute?a1.getAttribute('data-act'):null};\n"
            + "    }catch(e){ R.error=String(e&&e.message||e); }\n"
            + "  }catch(e){ R.error=e.message; }\n"
            + "  return JSON.stringify(R);\n})()"
        )
    if slice_id == "05.4":
        return (
            "(() => {\n" + common
            + "    const toast=()=>{const ts=Array.from(document.querySelectorAll('#toastRoot .toast'));"
            "return ts.length?ts[ts.length-1].innerText.replace(/\\s+/g,' ').trim():null;};\n"
            + "    const snap=()=>{"
            "$('#nav-draft').click();"
            "const paths=Array.from(document.querySelectorAll('#redBtns .path')).map(p=>({"
            "label:(p.querySelector('b')?p.querySelector('b').innerText.replace(/\\s+/g,' ').trim():null),"
            "desc:(p.querySelector('.d')?p.querySelector('.d').innerText.replace(/\\s+/g,' ').trim():null)}));"
            "const chip=()=>{$('#nav-launch').click();const c=$('#lc-env')?$('#lc-env').innerText.replace(/\\s+/g,' ').trim():null;$('#nav-draft').click();return c;};"
            "return {paths:paths,"
            "checkEnv:$('#check-env')?$('#check-env').innerText.replace(/\\s+/g,' ').trim():null,"
            "envFail:$('#envFail')?$('#envFail').innerText.replace(/\\s+/g,' ').trim():null,"
            "envChip:chip(),"
            "badge:$('#draftReadyBadge')?$('#draftReadyBadge').innerText:null,"
            "btnDisabled:$('#launchBtn')?$('#launchBtn').hasAttribute('disabled'):null,"
            "toast:toast()};};\n"
            + "    R.gen=gen('对账页要支持差异导出');\n"
            + "    R.initial=snap();\n"
            + "    $('[data-act=red][data-id=env]').click();\n"
            + "    R.env=snap();\n"
            + "    $('#redReset').click();\n"
            + "    R.restored=snap();\n"
            + "  }catch(e){ R.error=e.message; }\n"
            + "  return JSON.stringify(R);\n})()"
        )
    if slice_id == "05.3":
        return (
            "(() => {\n" + common
            + "    const toast=()=>{const ts=Array.from(document.querySelectorAll('#toastRoot .toast'));"
            "return ts.length?ts[ts.length-1].innerText.replace(/\\s+/g,' ').trim():null;};\n"
            + "    const snap=()=>{"
            "$('#nav-draft').click();"
            "const paths=Array.from(document.querySelectorAll('#redBtns .path')).map(p=>({"
            "label:(p.querySelector('b')?p.querySelector('b').innerText.replace(/\\s+/g,' ').trim():null),"
            "desc:(p.querySelector('.d')?p.querySelector('.d').innerText.replace(/\\s+/g,' ').trim():null)}));"
            "const emps=Array.from(document.querySelectorAll('#nodeList [id^=emp-]'));"
            "const chip=()=>{$('#nav-launch').click();const c=$('#lc-crew')?$('#lc-crew').innerText.replace(/\\s+/g,' ').trim():null;$('#nav-draft').click();return c;};"
            "return {paths:paths,"
            "crewCheck:$('#check-crew')?$('#check-crew').innerText.replace(/\\s+/g,' ').trim():null,"
            "empN7:$('#emp-N7')?$('#emp-N7').innerText.replace(/\\s+/g,' ').trim():null,"
            "missingEmpNodes:emps.filter(e=>e.innerText.trim()==='无匹配岗位').length,"
            "crewChip:chip(),"
            "badge:$('#draftReadyBadge')?$('#draftReadyBadge').innerText:null,"
            "btnDisabled:$('#launchBtn')?$('#launchBtn').hasAttribute('disabled'):null,"
            "toast:toast()};};\n"
            + "    R.gen=gen('对账页要支持差异导出');\n"
            + "    R.initial=snap();\n"
            + "    $('[data-act=red][data-id=crewAll]').click();\n"
            + "    R.crewAll=snap();\n"
            + "    $('#redReset').click();\n"
            + "    R.restored=snap();\n"
            + "  }catch(e){ R.error=e.message; }\n"
            + "  return JSON.stringify(R);\n})()"
        )
    if slice_id == "05.2":
        return (
            "(() => {\n" + common
            + "    const toast=()=>{const ts=Array.from(document.querySelectorAll('#toastRoot .toast'));"
            "return ts.length?ts[ts.length-1].innerText.replace(/\\s+/g,' ').trim():null;};\n"
            + "    const snap=()=>{"
            "$('#nav-draft').click();"
            "const paths=Array.from(document.querySelectorAll('#redBtns .path')).map(p=>({"
            "label:(p.querySelector('b')?p.querySelector('b').innerText.replace(/\\s+/g,' ').trim():null),"
            "desc:(p.querySelector('.d')?p.querySelector('.d').innerText.replace(/\\s+/g,' ').trim():null)}));"
            "const emps=Array.from(document.querySelectorAll('#nodeList [id^=emp-]'));"
            "const chip=()=>{$('#nav-launch').click();const c=$('#lc-crew')?$('#lc-crew').innerText.replace(/\\s+/g,' ').trim():null;$('#nav-draft').click();return c;};"
            "return {paths:paths,"
            "crewCheck:$('#check-crew')?$('#check-crew').innerText.replace(/\\s+/g,' ').trim():null,"
            "empN4:$('#emp-N4')?$('#emp-N4').innerText.replace(/\\s+/g,' ').trim():null,"
            "missingEmpNodes:emps.filter(e=>e.innerText.trim()==='无匹配岗位').length,"
            "crewChip:chip(),"
            "badge:$('#draftReadyBadge')?$('#draftReadyBadge').innerText:null,"
            "btnDisabled:$('#launchBtn')?$('#launchBtn').hasAttribute('disabled'):null,"
            "toast:toast()};};\n"
            + "    R.gen=gen('对账页要支持差异导出');\n"
            + "    R.initial=snap();\n"
            + "    $('[data-act=red][data-id=crew]').click();\n"
            + "    R.crew=snap();\n"
            + "    $('#redReset').click();\n"
            + "    R.restored=snap();\n"
            + "  }catch(e){ R.error=e.message; }\n"
            + "  return JSON.stringify(R);\n})()"
        )
    if slice_id == "05.1":
        return (
            "(() => {\n" + common
            + "    const toast=()=>{const ts=Array.from(document.querySelectorAll('#toastRoot .toast'));"
            "return ts.length?ts[ts.length-1].innerText.replace(/\\s+/g,' ').trim():null;};\n"
            + "    const snap=()=>{"
            "$('#nav-draft').click();"
            "const paths=Array.from(document.querySelectorAll('#redBtns .path')).map(p=>({"
            "label:(p.querySelector('b')?p.querySelector('b').innerText.replace(/\\s+/g,' ').trim():null),"
            "desc:(p.querySelector('.d')?p.querySelector('.d').innerText.replace(/\\s+/g,' ').trim():null)}));"
            "return {paths:paths,"
            "reset:$('#redReset')?$('#redReset').innerText.replace(/\\s+/g,' ').trim():null,"
            "checkGoal:$('#check-goal')?$('#check-goal').innerText.replace(/\\s+/g,' ').trim():null,"
            "badge:$('#draftReadyBadge')?$('#draftReadyBadge').innerText:null,"
            "btnDisabled:$('#launchBtn')?$('#launchBtn').hasAttribute('disabled'):null,"
            "toast:toast()};};\n"
            + "    R.gen=gen('对账页要支持差异导出');\n"
            + "    R.initial=snap();\n"
            + "    $('[data-act=red][data-id=goal]').click();\n"
            + "    R.goal=snap();\n"
            + "    $('#redReset').click();\n"
            + "    R.goalRestored=snap();\n"
            + "    $('[data-act=red][data-id=acc]').click();\n"
            + "    R.acc=snap();\n"
            + "    $('#redReset').click();\n"
            + "    R.accRestored=snap();\n"
            + "  }catch(e){ R.error=e.message; }\n"
            + "  return JSON.stringify(R);\n})()"
        )
    if slice_id == "04.5":
        return (
            "(() => {\n" + common
            + "    const toast=()=>{const ts=Array.from(document.querySelectorAll('#toastRoot .toast'));"
            "return ts.length?ts[ts.length-1].innerText.replace(/\\s+/g,' ').trim():null;};\n"
            + "    const snap=()=>{"
            "$('#nav-draft').click();"
            "const checks=Array.from(document.querySelectorAll('#checks .check'));"
            "const redNames=checks.filter(x=>x.classList.contains('no'))"
            ".map(x=>{const nm=x.querySelector('.nm'); return nm?nm.innerText.replace(/\\s+/g,' ').trim().split(' ')[0].trim():'';});"
            "const btn=$('#launchBtn');"
            "const hint=btn&&btn.nextElementSibling?btn.nextElementSibling.innerText.replace(/\\s+/g,' ').trim():null;"
            "const cards=Array.from(document.querySelectorAll('.card'));"
            "const kcard=cards.find(c=>{const h=c.querySelector('h3'); return !!(h && h.innerText.trim()==='知识不进四检');});"
            "return {checkKeys:checks.map(x=>x.id.replace('check-','')),"
            "badge:$('#draftReadyBadge')?$('#draftReadyBadge').innerText:null,"
            "btn:btn?{disabled:btn.hasAttribute('disabled'),text:btn.innerText}:null,"
            "hint:hint,"
            "knowledgeCard:kcard?kcard.innerText.replace(/\\s+/g,' ').trim():null,"
            "redNames:redNames,"
            "expectedToast:redNames.length?('四检未全绿：'+redNames.join('、')):null,"
            "toast:toast()};};\n"
            + "    R.gen=gen('对账页要支持差异导出');\n"
            + "    R.green=snap();\n"
            + "    $('#nav-draft').click();\n"
            + "    $('[data-act=red][data-id=goal]').click();\n"
            + "    R.goal=snap();\n"
            + "    $('#nav-draft').click();\n"
            + "    $('[data-act=red][data-id=reset]').click();\n"
            + "    $('[data-act=red][data-id=crew]').click();\n"
            + "    R.crew=snap();\n"
            + "    $('#nav-draft').click();\n"
            + "    $('[data-act=red][data-id=reset]').click();\n"
            + "    $('[data-act=red][data-id=env]').click();\n"
            + "    R.env=snap();\n"
            + "    $('#nav-draft').click();\n"
            + "    $('[data-act=red][data-id=reset]').click();\n"
            + "    R.restored=snap();\n"
            + "  }catch(e){ R.error=e.message; }\n"
            + "  return JSON.stringify(R);\n})()"
        )
    if slice_id == "04.3":
        return (
            "(() => {\n" + common
            + "    const toast=()=>{const ts=Array.from(document.querySelectorAll('#toastRoot .toast'));"
            "return ts.length?ts[ts.length-1].innerText.replace(/\\s+/g,' ').trim():null;};\n"
            + "    const snap=()=>{"
            "$('#nav-draft').click();"
            "const d=window.__v6.state().draft;"
            "const crewCheck=$('#check-crew')?$('#check-crew').innerText.replace(/\\s+/g,' ').trim():null;"
            "$('#nav-launch').click();"
            "const crewChip=$('#lc-crew')?$('#lc-crew').innerText.replace(/\\s+/g,' ').trim():null;"
            "$('#nav-draft').click();"
            "return {crewCheck, crewChip,"
            "n4Emp:$('#emp-N4')?$('#emp-N4').innerText.replace(/\\s+/g,' ').trim():null,"
            "n4Row:$('#nodeRow-N4')?$('#nodeRow-N4').innerText.replace(/\\s+/g,' ').trim():null,"
            "skipped:d.nodes.filter(n=>n.skipped).length,"
            "mappingCount:new Set(Object.values(d.mapping)).size,"
            "badge:$('#draftReadyBadge')?$('#draftReadyBadge').innerText:null,"
            "toast:toast()};};\n"
            + "    R.full=gen('对账页要支持差异导出');\n"
            + "    R.fullSnap=snap();\n"
            + "    $('#nav-draft').click();\n"
            + "    $('[data-act=red][data-id=crew]').click();\n"
            + "    R.gapSnap=snap();\n"
            + "    const ri=$('#reviseInput'); ri.value='跳过节点：前端实现与自测'; fire(ri,'input'); fire(ri,'change');\n"
            + "    $('#reviseApply').click();\n"
            + "    R.skipSnap=snap();\n"
            + "  }catch(e){ R.error=e.message; }\n"
            + "  return JSON.stringify(R);\n})()"
        )
    return (
        "(() => {\n" + common
        + f"    R.draft=gen({json.dumps(INPUT, ensure_ascii=False)});\n"
        + "  }catch(e){ R.error=e.message; }\n"
        + "  return JSON.stringify(R);\n})()"
    )


def prototype_check(runner: harness.Runner, slice_id: str, evidence: Path) -> dict:
    if not SHOT.is_file():
        return {"status": "SKIP", "reason": f"shot.py unavailable: {SHOT}"}
    probe = evidence / "logs" / f"prototype-{slice_id}.js"
    probe.write_text(prototype_probe_js(slice_id), encoding="utf-8")
    proc = run(
        runner,
        [sys.executable, str(SHOT), "maestro_v6_demo.html", "--eval-file", str(probe), "--json", "json"],
        ROOT / "prototype",
    )
    if proc.returncode != 0:
        return {"status": "FAIL", "reason": proc.stderr[-500:]}
    payload = json.loads(proc.stdout)
    raw = payload["views"]["desktop"]["eval"]["result"]
    dom = json.loads(raw) if isinstance(raw, str) else raw
    shot_dest = evidence / "screenshots" / f"prototype-{slice_id}.png"
    run(runner, ["screencapture", "-x", str(shot_dest)])
    return {"status": "PASS", "dom": dom, "screenshot": str(shot_dest.relative_to(ROOT))}


def compute_parity(
    slice_id: str,
    dom: dict,
    dump: str,
    steps: list[dict],
    flow_dumps: dict[str, str],
    switch_dump: str,
    reloaded_dump: str = "",
    phase_dumps: dict[str, str] | None = None,
) -> tuple[list[dict], dict]:
    if slice_id == "03.2":
        dump = "\n".join([dump] + list(flow_dumps.values()) + [switch_dump])
    if slice_id == "03.3" and phase_dumps:
        dump = "\n".join([dump, reloaded_dump] + list(phase_dumps.values()))
    if slice_id == "03.4" and phase_dumps:
        dump = "\n".join([dump] + list(phase_dumps.values()))
    if slice_id == "03.5" and phase_dumps:
        dump = "\n".join([dump] + list(phase_dumps.values()))
    if slice_id == "04.1" and phase_dumps:
        dump = "\n".join([dump] + list(phase_dumps.values()))
    if slice_id == "04.2" and phase_dumps:
        dump = "\n".join([dump] + list(phase_dumps.values()))
    if slice_id == "04.3" and phase_dumps:
        dump = "\n".join([dump] + list(phase_dumps.values()))
    if slice_id == "04.4" and phase_dumps:
        dump = "\n".join([dump] + list(phase_dumps.values()))
    if slice_id == "04.5" and phase_dumps:
        dump = "\n".join([dump] + list(phase_dumps.values()))
    if slice_id == "05.1" and phase_dumps:
        dump = "\n".join([dump] + list(phase_dumps.values()))
    if slice_id == "05.2" and phase_dumps:
        dump = "\n".join([dump] + list(phase_dumps.values()))
    if slice_id == "05.3" and phase_dumps:
        dump = "\n".join([dump] + list(phase_dumps.values()))
    if slice_id == "05.4" and phase_dumps:
        dump = "\n".join([dump] + list(phase_dumps.values()))
    if slice_id == "07.1" and phase_dumps:
        dump = "\n".join([dump] + list(phase_dumps.values()))
    if slice_id == "07.2" and phase_dumps:
        dump = "\n".join([dump] + list(phase_dumps.values()))
    if slice_id == "08.1" and phase_dumps:
        dump = "\n".join([dump] + list(phase_dumps.values()))
    if slice_id == "08.2" and phase_dumps:
        dump = "\n".join([dump] + list(phase_dumps.values()))
    if slice_id == "09.1" and phase_dumps:
        dump = "\n".join([dump] + list(phase_dumps.values()))
    if slice_id == "09.2" and phase_dumps:
        dump = "\n".join([dump] + list(phase_dumps.values()))
    if slice_id == "24.1" and phase_dumps:
        dump = "\n".join([dump] + list(phase_dumps.values()))
    if slice_id == "24.2" and phase_dumps:
        dump = "\n".join([dump] + list(phase_dumps.values()))
    step_by_target = {(s["action"], s.get("target")): s for s in steps}
    checks = []
    for anchor in BASELINE_ANCHORS[slice_id]:
        if anchor == "#draftReadyBadge":
            found = "未全绿" if "未全绿" in dump else ("可开工" if "可开工" in dump else "")
            checks.append({"anchor": anchor, "status": "PASS" if found else "DIFF",
                           "readback": found or "未全绿|可开工"})
            continue
        if anchor == "#lc-route":
            # Prototype `launchChecks()` renders exactly four chips
            # (goal/acc/crew/env); `#lc-route` does not exist in the read-only
            # prototype DOM. Parity therefore means both sides agree on absence;
            # the route gate itself is compared via `#check-route`.
            proto_lc_route = bool(
                dom.get("lcRouteLaunch") or (dom.get("A") or {}).get("lcRouteDraft")
            )
            checks.append({
                "anchor": anchor,
                "status": "PASS" if not proto_lc_route else "DIFF",
                "readback": "原型 DOM 无 #lc-route（launchChecks 固定 goal/acc/crew/env 四个 chip）；真机同样不渲染该 chip，route 以 #check-route 对照",
            })
            continue
        token = ANCHOR_TOKENS.get(anchor, "")
        if slice_id == "08.2" and anchor == "#undoBtn":
            token = "撤回（窗口已过→会失败）"
        ok = False
        if ("type_into", token) in step_by_target:
            ok = step_by_target[("type_into", token)]["verdict"] == "PASS"
        elif ("press", token) in step_by_target:
            ok = step_by_target[("press", token)]["verdict"] == "PASS"
        elif token and token in dump:
            ok = True
        checks.append({"anchor": anchor, "status": "PASS" if ok else "DIFF", "readback": token})

    launch = dom.get("launch", {})
    draft = dom.get("draft") or dom.get("flowA") or dom.get("initial") or dom.get("full") or dom.get("A") or dom.get("gen") or {}
    if slice_id in ("05.1", "05.2", "05.3", "05.4"):
        draft = dom.get("gen") or {}
    parity: dict = {
        "launch_stripe": {
            "prototype": launch.get("stripe"),
            "real_client": "生成方案不占执行器，也不建 Run" in dump,
        },
        "launch_checks_label": {
            "prototype": "四检（开工页同源，随本机状态变）：" in (launch.get("launchChecks") or ""),
            "real_client": "四检（开工页同源，随本机状态变）：" in dump,
        },
        "launch_btn": {
            "prototype": draft.get("launchBtn"),
            "real_client_text": "开工 ⌘↵" if "开工 ⌘↵" in dump else None,
        },
        "check_names": {
            "prototype": [c.split(" ")[1] for c in draft.get("checks", []) if len(c.split(" ")) > 1],
            "real_client": [k for k in ("目标可执行", "路线可跑", "人齐", "环境就绪") if k in dump],
        },
        "draft_title": {
            "prototype": draft.get("draftTitle"),
            "real_client": "对账页要支持差异导出" in dump,
        },
        "draft_acceptance": {
            "prototype": draft.get("draftAcc"),
            "real_client": all(
                x in dump for x in ("对账差异清单可导出", "5 万行以内 3 秒出结果", "有回归用例并通过")
            ),
        },
        "dynamic_check_details": {
            "status": "DEFERRED",
            "prototype": draft.get("checks"),
            "note": "本机 CLI/岗位与原型模拟机不同；由 REQ-V2-03.2~05.4 逐条对齐",
        },
    }
    if slice_id == "03.2":
        flows = []
        for key, text, name, wf, count, conf in FLOW_INPUTS:
            proto = dom.get(f"flow{key}", {})
            step_name = f"dump_read:flow-{key}-nodes"
            step = next((s for s in steps if s["action"] + ":" + s.get("target", "") == step_name), None)
            flow_dump = flow_dumps.get(key, "")
            expected_tokens = [f"已生成草案：{name} · 置信 {conf}", f"{name} · {count} 个节点", wf]
            flows.append({
                "key": key,
                "prototype": {
                    "flowKey": proto.get("flowKey"), "flowName": proto.get("flowName"),
                    "conf": proto.get("conf"), "nodes": proto.get("nodes"),
                    "agents": proto.get("agents"), "approvals": proto.get("approvals"),
                    "toast": proto.get("toast"),
                },
                "real_client": {token: token in flow_dump for token in expected_tokens},
                "step": step["verdict"] if step else "MISSING",
                "match": (
                    proto.get("flowKey") == key
                    and proto.get("conf") == conf
                    and proto.get("nodes") == count
                    and proto.get("flowName") == name
                    and (step is not None and step["verdict"] == "PASS")
                    and all(token in flow_dump for token in expected_tokens)
                ),
            })
        sw = dom.get("switch", {})
        parity["flows"] = {"items": flows, "match": all(f["match"] for f in flows)}
        parity["flow_switch"] = {
            "prototype": {"flowKey": sw.get("flowKey"), "conf": sw.get("conf"), "toast": sw.get("toast")},
            "real_client": "已切流程：用例驱动" in switch_dump,
            "match": (
                sw.get("flowKey") == "B"
                and sw.get("toast") == "已切流程：用例驱动"
                and "已切流程：用例驱动" in switch_dump
                and "用例驱动 · 6 个节点" in switch_dump
            ),
        }
    parity["launch_stripe"]["match"] = (
        parity["launch_stripe"]["prototype"] == parity["launch_stripe"]["real_client"]
    )
    parity["launch_checks_label"]["match"] = (
        parity["launch_checks_label"]["prototype"] == parity["launch_checks_label"]["real_client"]
    )
    parity["launch_btn"]["match"] = (
        parity["launch_btn"]["prototype"] is not None
        and parity["launch_btn"]["real_client_text"] == parity["launch_btn"]["prototype"]["text"]
    )
    parity["check_names"]["match"] = (
        parity["check_names"]["prototype"] == parity["check_names"]["real_client"]
    )
    parity["draft_title"]["match"] = parity["draft_title"]["real_client"]
    parity["draft_acceptance"]["match"] = parity["draft_acceptance"]["real_client"]
    if slice_id == "03.3":
        step_names = {
            "default": "press:生成开工方案",
            "one": "press:改这一处",
            "restore": "press:改这一处",
        }
        first_revise = next((s for s in steps if s["action"] + ":" + s.get("target", "") == step_names["one"]), None)
        second_revise = next((s for s in reversed(steps) if s["action"] + ":" + s.get("target", "") == step_names["restore"]), None)
        reload_step = next((s for s in steps if s["action"] + ":" + s.get("target", "") == "dump_read:reload-persistence"), None)
        parity["acceptance_edits"] = {
            "prototype": {
                "initial": dom.get("initial", {}).get("acc"),
                "one": dom.get("one", {}),
                "two": dom.get("two", {}),
            },
            "real_client": {
                "default": "acc 3 条验收" in dump and "3 条验收已就绪" in dump,
                "one": "acc 1 条验收" in dump and "验收不足 2 条" in dump,
                "two": "acc 2 条验收" in dump and "2 条验收已就绪" in dump and "导出要带时间戳" in dump,
                "reload": "acc 2 条验收" in reloaded_dump and "导出要带时间戳" in reloaded_dump,
            },
            "steps": {
                "default": step_by_target.get(("press", "生成开工方案"), {}).get("verdict"),
                "one": first_revise["verdict"] if first_revise else None,
                "two": second_revise["verdict"] if second_revise else None,
                "reload": reload_step["verdict"] if reload_step else None,
            },
            "match": (
                len(dom.get("initial", {}).get("acc") or []) == 3
                and len(dom.get("one", {}).get("acc") or []) == 1
                and dom.get("one", {}).get("goalReason") == "验收不足 2 条"
                and len(dom.get("two", {}).get("acc") or []) == 2
                and "导出要带时间戳" in (dom.get("two", {}).get("acc") or [])
                and "acc 3 条验收" in dump and "acc 1 条验收" in dump
                and "验收不足 2 条" in dump and "acc 2 条验收" in dump
                and "acc 2 条验收" in reloaded_dump and "导出要带时间戳" in reloaded_dump
                and all(s["verdict"] == "PASS" for s in steps)
            ),
        }
    if slice_id == "03.4":
        full_dump = phase_dumps.get("full", "") if phase_dumps else ""
        gap_dump = phase_dumps.get("gap", "") if phase_dumps else ""
        full_step = next((s for s in steps if s.get("target") == "full-team-mapping"), None)
        gap_step = next((s for s in steps if s.get("target") == "生成开工方案" and "crew 缺岗位" in (s.get("expect_contains") or [])), None)
        proto_gap = dom.get("gap", {})
        parity["crew_mapping"] = {
            "prototype": {
                "chip": dom.get("fullCrewChip"),
                "checkCrew": dom.get("fullCheckCrew"),
                "approvalsNode": "人工节点（审批人：产品）",
                "gapChip": dom.get("gapChip"),
                "gapReason": proto_gap.get("reason"),
                "gapBadge": proto_gap.get("badge"),
            },
            "real_client": {
                "full_chip": "crew 7 人匹配" in full_dump,
                "full_check": "7 人已匹配" in full_dump,
                "approval_node": "人工节点（审批人：产品）" in full_dump,
                "no_gap_in_full": "无匹配岗位" not in full_dump,
                "gap_chip": "crew 缺岗位" in gap_dump,
                "gap_reason": "缺 前端实现与自测" in gap_dump,
                "gap_badge": "无匹配岗位" in gap_dump,
                "full_step": full_step["verdict"] if full_step else None,
                "gap_step": gap_step["verdict"] if gap_step else None,
            },
            "match": (
                dom.get("fullCrewChip") == "crew 7 人匹配"
                and dom.get("fullCheckCrew") == "7 人已匹配"
                and proto_gap.get("reason") == "缺 前端实现与自测"
                and "crew 7 人匹配" in full_dump
                and "7 人已匹配" in full_dump
                and "人工节点（审批人：产品）" in full_dump
                and "无匹配岗位" not in full_dump
                and "crew 缺岗位" in gap_dump
                and "缺 前端实现与自测" in gap_dump
                and "无匹配岗位" in gap_dump
                and full_step is not None and full_step["verdict"] == "PASS"
                and gap_step is not None and gap_step["verdict"] == "PASS"
            ),
        }
    if slice_id == "03.5":
        full_dump = phase_dumps.get("full", "") if phase_dumps else ""
        zero_dump = phase_dumps.get("zero", "") if phase_dumps else ""
        full_snap = dom.get("fullSnap") or {}
        zero_snap = dom.get("zeroSnap") or {}
        full_badges = full_snap.get("badges") or {}
        full_whys = full_snap.get("whys") or {}
        zero_badges = zero_snap.get("badges") or {}
        zero_whys = zero_snap.get("whys") or {}
        zero_check = (zero_snap.get("checkEnv") or "")
        real_full = {
            "cursor_n4": "Cursor Agent" in full_dump and full_badges.get("N4") == "Cursor Agent",
            "dsh_n1": "DeepSeek Harness" in full_dump and full_badges.get("N1") == "DeepSeek Harness",
            "codex_excluded": "Codex CLI" not in full_dump and "Codex CLI" not in (full_badges.values() if isinstance(full_badges, dict) else []),
            "ide_reason": "实现节点 · 优先有本地 IDE 上下文（看得到未提交改动）" in full_dump
                and full_whys.get("N4", "").endswith("实现节点 · 优先有本地 IDE 上下文（看得到未提交改动）"),
            "rw_reason": "读写/测试类 · 任意健康 CLI（按文件读写与恢复能力排序）" in full_dump
                and full_whys.get("N1", "").endswith("读写/测试类 · 任意健康 CLI（按文件读写与恢复能力排序）"),
            "human_reason": "人工节点 · 不分配执行工具" in full_dump
                and full_whys.get("N8", "").endswith("人工节点 · 不分配执行工具"),
            "auto_policy": "自动（按能力上浮）" in full_dump,
            "env_chip": ("env 3 个健康 CLI" in full_dump) == (dom.get("fullEnvChip") == "env 3 个健康 CLI"),
            "env_check": "执行器：3 个健康 / 共 5 个" in full_dump,
            "zero_blocked": "本机没有健康 CLI —— 开工会被阻断" in zero_dump
                and zero_whys.get("N4", "").endswith("本机没有健康 CLI —— 开工会被阻断"),
            "zero_badges": "无可用工具" in zero_dump
                and zero_badges.get("N4") == "无可用工具",
            "zero_env_chip": "env 0 个健康 CLI" in zero_dump
                and dom.get("zeroEnvChip") == "env 0 个健康 CLI",
            "zero_env_check": "本机没有健康 CLI，开工不可提交 · 去接入 执行器：0 个健康 / 共 5 个 · 8 个节点没有可执行的工具" in zero_dump
                and "8 个节点没有可执行的工具" in zero_check,
        }
        parity["tool_resolution"] = {
            "prototype": {
                "fullBadges": full_badges,
                "fullWhys": full_whys,
                "fullEnvChip": dom.get("fullEnvChip"),
                "zeroBadges": zero_badges,
                "zeroWhys": zero_whys,
                "zeroEnvChip": dom.get("zeroEnvChip"),
                "zeroCheckEnv": zero_check,
            },
            "real_client": real_full,
            "match": (
                full_badges.get("N4") == "Cursor Agent"
                and full_badges.get("N1") == "DeepSeek Harness"
                and full_badges.get("N8") == "无可用工具"
                and full_whys.get("N4", "").endswith("实现节点 · 优先有本地 IDE 上下文（看得到未提交改动）")
                and full_whys.get("N1", "").endswith("读写/测试类 · 任意健康 CLI（按文件读写与恢复能力排序）")
                and full_whys.get("N8", "").endswith("人工节点 · 不分配执行工具")
                and dom.get("fullEnvChip") == "env 3 个健康 CLI"
                and zero_badges.get("N4") == "无可用工具"
                and zero_whys.get("N4", "").endswith("本机没有健康 CLI —— 开工会被阻断")
                and dom.get("zeroEnvChip") == "env 0 个健康 CLI"
                and all(real_full.values())
            ),
        }
    if slice_id == "04.1":
        phase = phase_dumps or {}

        def has(name: str, token: str) -> bool:
            return token in phase.get(name, "")

        real = {
            "empty": has("empty", "goal 缺标题") and has("empty", "还缺标题")
                and has("empty", "未全绿") and has("empty", "四检未全绿，按钮禁用"),
            "short": has("short", "goal 标题已抽到") and has("short", "标题太短，看不出交付物")
                and has("short", "未全绿"),
            "good": has("good", "标题与 3 条验收已就绪") and has("good", "可开工"),
            "one": has("one", "acc 1 条验收") and has("one", "验收不足 2 条")
                and has("one", "未全绿") and has("one", "四检未全绿，按钮禁用"),
            "two": has("two", "acc 2 条验收") and has("two", "标题与 2 条验收已就绪")
                and has("two", "2 条验收已就绪") and has("two", "可开工"),
        }
        proto = {key: dom.get(key) for key in ("empty", "short", "good", "one", "two")}
        em = proto.get("empty") or {}
        sh = proto.get("short") or {}
        go = proto.get("good") or {}
        on = proto.get("one") or {}
        tw = proto.get("two") or {}
        parity["goal_gate"] = {
            "prototype": proto,
            "real_client": real,
            "match": (
                em.get("goalChip") == "goal 缺标题"
                and "还缺标题" in (em.get("goalCheck") or "")
                and em.get("badge") == "未全绿" and em.get("btnDisabled") is True
                and sh.get("goalChip") == "goal 标题已抽到"
                and "标题太短，看不出交付物" in (sh.get("goalCheck") or "")
                and sh.get("badge") == "未全绿" and sh.get("btnDisabled") is True
                and go.get("goalChip") == "goal 标题已抽到"
                and "标题与 3 条验收已就绪" in (go.get("goalCheck") or "")
                and go.get("badge") == "可开工" and go.get("btnDisabled") is False
                and on.get("accChip") == "acc 1 条验收"
                and "验收不足 2 条" in (on.get("goalCheck") or "")
                and on.get("badge") == "未全绿" and on.get("btnDisabled") is True
                and tw.get("accChip") == "acc 2 条验收"
                and "标题与 2 条验收已就绪" in (tw.get("goalCheck") or "")
                and tw.get("badge") == "可开工" and tw.get("btnDisabled") is False
                and all(real.values())
            ),
        }
    if slice_id == "04.2":
        phase = phase_dumps or {}

        def has2(name: str, token: str) -> bool:
            return token in phase.get(name, "")

        real = {
            "A": has2("A", "需求驱动 · 9 个节点 · 含人工审批")
                and has2("A", "需求驱动 · WF-001")
                and has2("A", "9 个（Agent 8 / 人工 1）")
                and has2("A", "可开工"),
            "B": has2("B", "已切流程：用例驱动")
                and has2("B", "用例驱动 · 6 个节点 · 含人工审批")
                and has2("B", "用例驱动 · WF-002")
                and has2("B", "6 个（Agent 5 / 人工 1）")
                and has2("B", "可开工"),
            "C": has2("C", "已切流程：问题驱动")
                and has2("C", "问题驱动 · 4 个节点")
                and has2("C", "问题驱动 · WF-003")
                and has2("C", "4 个（Agent 4 / 人工 0）")
                and has2("C", "可开工")
                and not has2("C", "问题驱动 · 4 个节点 · 含人工审批"),
            "D": has2("D", "已切流程：合规与治理")
                and has2("D", "合规与治理 · 4 个节点")
                and has2("D", "合规与治理 · WF-002")
                and has2("D", "4 个（Agent 4 / 人工 0）")
                and has2("D", "可开工")
                and not has2("D", "合规与治理 · 4 个节点 · 含人工审批"),
            "zero_nodes": has2("zero", "需求驱动 · 0 个节点")
                and has2("zero", "未全绿")
                and has2("zero", "四检未全绿，按钮禁用"),
            "no_flow": has2("noflow", "未确定 · 9 个节点")
                and has2("noflow", "未全绿")
                and has2("noflow", "四检未全绿，按钮禁用"),
        }
        proto = {key: dom.get(key) for key in ("A", "B", "C", "D")}
        pa, pb, pc, pd = (proto.get(key) or {} for key in ("A", "B", "C", "D"))
        parity["route_gate"] = {
            "prototype": proto,
            "real_client": real,
            "anchor_resolution": {
                "#lc-route": {
                    "prototype_present": bool(
                        dom.get("lcRouteLaunch") or (pa or {}).get("lcRouteDraft")
                    ),
                    "real_client_present": "lc-route" in (ROOT / "src/src/features/launch/LaunchWorkspacePage.tsx").read_text(encoding="utf-8"),
                    "note": "只读原型的 launchChecks() 固定四个 chip（goal/acc/crew/env），没有 #lc-route；真机同样不渲染，route 检以 #check-route 与草案快照对照",
                },
            },
            "match": (
                pa.get("snapFlow") == "需求驱动 · WF-001"
                and pa.get("snapNodes") == "9 个（Agent 8 / 人工 1）"
                and "路线可跑" in (pa.get("checkRoute") or "")
                and "需求驱动 · 9 个节点 · 含人工审批" in (pa.get("checkRoute") or "")
                and pa.get("badge") == "可开工" and pa.get("btnDisabled") is False
                and pb.get("snapFlow") == "用例驱动 · WF-002"
                and pb.get("snapNodes") == "6 个（Agent 5 / 人工 1）"
                and "用例驱动 · 6 个节点 · 含人工审批" in (pb.get("checkRoute") or "")
                and pb.get("toast") == "已切流程：用例驱动"
                and pc.get("snapFlow") == "问题驱动 · WF-003"
                and pc.get("snapNodes") == "4 个（Agent 4 / 人工 0）"
                and "问题驱动 · 4 个节点" in (pc.get("checkRoute") or "")
                and "含人工审批" not in (pc.get("checkRoute") or "")
                and pc.get("toast") == "已切流程：问题驱动"
                and pd.get("snapFlow") == "合规与治理 · WF-002"
                and pd.get("snapNodes") == "4 个（Agent 4 / 人工 0）"
                and "合规与治理 · 4 个节点" in (pd.get("checkRoute") or "")
                and "含人工审批" not in (pd.get("checkRoute") or "")
                and pd.get("toast") == "已切流程：合规与治理"
                and dom.get("lcRouteLaunch") is False
                and pa.get("lcRouteDraft") is False
                and all(real.values())
            ),
        }
    if slice_id == "04.3":
        phase = phase_dumps or {}

        def has3(name: str, token: str) -> bool:
            return token in phase.get(name, "")

        real = {
            "full": has3("full", "7 人已匹配")
                and has3("full", "crew 7 人匹配")
                and has3("full", "人齐")
                and not has3("full", "缺 前端实现与自测"),
            "gap": has3("gap", "缺 前端实现与自测")
                and has3("gap", "crew 缺岗位")
                and has3("gap", "无匹配岗位")
                and has3("gap", "未全绿"),
            "skip": has3("skip", "已跳过")
                and has3("skip", "6 人已匹配")
                and has3("skip", "crew 6 人匹配")
                and has3("skip", "可开工")
                and not has3("skip", "缺 前端实现与自测")
                and not has3("skip", "未全绿"),
        }
        fs = dom.get("fullSnap") or {}
        gs = dom.get("gapSnap") or {}
        ss = dom.get("skipSnap") or {}
        parity["crew_gate"] = {
            "prototype": {"full": fs, "gap": gs, "skip": ss},
            "real_client": real,
            "match": (
                "7 人已匹配" in (fs.get("crewCheck") or "")
                and fs.get("crewChip") == "crew 7 人匹配"
                and "缺 前端实现与自测" in (gs.get("crewCheck") or "")
                and gs.get("crewChip") == "crew 缺岗位"
                and gs.get("n4Emp") == "无匹配岗位"
                and gs.get("badge") == "未全绿"
                and "6 人已匹配" in (ss.get("crewCheck") or "")
                and ss.get("crewChip") == "crew 6 人匹配"
                and "已跳过" in (ss.get("n4Row") or "")
                and ss.get("skipped") == 1
                and ss.get("badge") == "可开工"
                and all(real.values())
            ),
        }
    if slice_id == "04.4":
        phase = phase_dumps or {}

        def has4(name: str, token: str) -> bool:
            return token in phase.get(name, "")

        attempt = next(
            (s for s in steps if s.get("action") == "launch_attempt"), None
        )
        real = {
            "healthy": has4("healthy", "env 3 个健康 CLI")
                and has4("healthy", "执行器：3 个健康 / 共 5 个")
                and has4("healthy", "可开工")
                and not has4("healthy", "env 阻断："),
            "zero": has4("zero", "env 0 个健康 CLI")
                and has4(
                    "zero",
                    "本机没有健康 CLI，开工不可提交 · 去接入 执行器：0 个健康 / 共 5 个 · 8 个节点没有可执行的工具",
                )
                and has4("zero", "env 阻断：")
                and has4("zero", "本机 0 个健康 CLI，开工按钮禁用且不会产生 Run（无兜底）。")
                and has4("zero", "去接入")
                and has4("zero", "未全绿")
                and has4("zero", "四检未全绿，按钮禁用"),
            "restored": has4("restored", "env 3 个健康 CLI")
                and has4("restored", "执行器：3 个健康 / 共 5 个")
                and has4("restored", "可开工")
                and not has4("restored", "env 阻断："),
            "no_run_created_on_blocked_launch": (
                attempt is not None
                and attempt.get("runs_before") is not None
                and attempt.get("runs_before") == attempt.get("runs_after")
            ),
        }
        ph = dom.get("healthy") or {}
        pz = dom.get("zero") or {}
        pr = dom.get("restored") or {}
        parity["env_gate"] = {
            "prototype": {"healthy": ph, "zero": pz, "restored": pr},
            "real_client": real,
            "launch_attempt": attempt,
            "match": (
                ph.get("envChip") == "env 3 个健康 CLI"
                and "执行器：3 个健康 / 共 5 个" in (ph.get("checkEnv") or "")
                and ph.get("envFail") is None
                and ph.get("badge") == "可开工"
                and (ph.get("btn") or {}).get("disabled") is False
                and pz.get("envChip") == "env 0 个健康 CLI"
                and "本机没有健康 CLI，开工不可提交 · 去接入 执行器：0 个健康 / 共 5 个 · 8 个节点没有可执行的工具"
                    in (pz.get("checkEnv") or "")
                and "env 阻断：" in (pz.get("envFail") or "")
                and "本机 0 个健康 CLI，开工按钮禁用且不会产生 Run（无兜底）。"
                    in (pz.get("envFail") or "")
                and "去接入" in (pz.get("envFail") or "")
                and pz.get("badge") == "未全绿"
                and (pz.get("btn") or {}).get("disabled") is True
                and pr.get("envChip") == "env 3 个健康 CLI"
                and pr.get("envFail") is None
                and pr.get("badge") == "可开工"
                and all(real.values())
            ),
        }
    if slice_id == "07.1":
        phase = phase_dumps or {}
        pr = dom.get("receipt") or {}
        snap_step = next((s for s in steps if s.get("action") == "submit_snapshot"), None)
        snapshot = (snap_step or {}).get("snapshot") or {}
        plan = snapshot.get("executor_plan") or {}
        event_payload = snapshot.get("event_payload") or {}
        real_ids = plan.get("knowledge_brought")
        proto_ids = pr.get("knowledgeBrought")
        real = {
            "launch_clicked": snap_step is not None and snap_step.get("verdict") == "PASS",
            "toast_format": bool(re.search(r"已开工：RUN-\d{3} · created", phase.get("launched", ""))),
            "sessions_est": plan.get("sessions_est"),
            "candidates_est": plan.get("candidates_est"),
            "knowledge_brought": real_ids,
            "crew_mapping_size": len(plan.get("crew_mapping") or {}),
            "crew_distinct": len(set((plan.get("crew_mapping") or {}).values())),
            "event_payload": {
                "sessions_est": event_payload.get("sessions_est"),
                "candidates_est": event_payload.get("candidates_est"),
                "knowledge_brought": event_payload.get("knowledge_brought"),
            },
        }
        proto_ok = (
            bool(re.match(r"^RUN-\d{3}$", str(pr.get("runId") or "")))
            and pr.get("sessionsEst") == 8
            and pr.get("candidates") == 2
            and proto_ids == ["K-001", "K-006", "K-002", "K-003"]
            and pr.get("hadLaunchedBefore") is False
            and bool(re.match(
                r"^已开工：需求、方案、映射一次提交 · 用时 \d+\.\d s$",
                str(pr.get("toast") or ""),
            ))
        )
        parity["receipt_snapshot"] = {
            "prototype": pr,
            "real_client": real,
            "match": (
                proto_ok
                and all(real[k] for k in ("launch_clicked", "toast_format"))
                and real["sessions_est"] == pr.get("sessionsEst")
                and real["candidates_est"] == pr.get("candidates")
                and real_ids == proto_ids
                and real["crew_mapping_size"] == 8
                and real["crew_distinct"] == 7
                and real["event_payload"]["sessions_est"] == 8
                and real["event_payload"]["candidates_est"] == 2
                and real["event_payload"]["knowledge_brought"] == proto_ids
            ),
            "note": "Run 号数值两侧不同（原型 RUN-042 / 真机按真实 run_no），按 /^RUN-\\d{3}$/ 格式对照；真机 toast 在 07.2 对齐原型文案",
        }
    if slice_id == "07.2":
        phase = phase_dumps or {}
        pr = dom.get("strip") or {}
        text = phase.get("launched", "") or dump
        metrics_re = re.compile(
            r"用时 \d+\.\d s（目标 ≤ 90 s）· 必填 0 · 输入 \d+ 次 · 点击 \d+ 次"
        )
        real_metrics = metrics_re.search(text)
        proto_metrics = metrics_re.search(str(pr.get("metrics") or ""))
        submit_note = "需求 + 方案（流程/团队/映射）+ 执行器计划一次提交；撤回后 Run 变 cancelled，草案原样保留，动作留痕。"
        cand_note = "peer 会话关闭 1 · 交接摘要 1"
        notes = pr.get("notes") or []
        real = {
            "strip_title": "✓ 已开工" in text,
            "run_id_format": bool(re.search(r"RUN-\d{3}", text)),
            "metrics": real_metrics.group(0) if real_metrics else None,
            "sessions": "8 个宿主会话" in text,
            "knowledge_label": "已审知识带入" in text,
            "knowledge": "4 条" in text,
            "knowledge_ids": "K-001 · K-006 · K-002 · K-003" in text,
            "candidates_label": "知识候选预估" in text,
            "candidates": "2 条" in text,
            "submit_note": submit_note in text,
            "candidates_note": cand_note in text,
        }
        proto_ok = (
            pr.get("exists") is True
            and pr.get("hadLaunchedBefore") is False
            and pr.get("title") == "✓ 已开工"
            and bool(re.match(r"^RUN-\d{3}$", str(pr.get("runId") or "")))
            and pr.get("sessions") == "8 个宿主会话"
            and pr.get("knowledge") == "4 条"
            and pr.get("knowledgeIds") == "K-001 · K-006 · K-002 · K-003"
            and pr.get("candidates") == "2 条"
            and any(str(n).startswith(submit_note) for n in notes)
            and any(cand_note in str(n) for n in notes)
            and proto_metrics is not None
        )
        parity["launch_strip"] = {
            "prototype": pr,
            "real_client": real,
            "match": (
                proto_ok
                and all(
                    real[k]
                    for k in (
                        "strip_title", "run_id_format", "sessions", "knowledge",
                        "knowledge_ids", "knowledge_label", "candidates",
                        "candidates_label", "submit_note", "candidates_note",
                    )
                )
                and real["metrics"] is not None
            ),
            "note": "Run 号两侧数值不同（原型 RUN-042 / 真机按真实 run_no），按 /^RUN-\\d{3}$/ 对照；用时/输入/点击为真实读数，只对照「X.X s / N 次」格式（原型 0.0 s / 1 次 / 2 次）。",
        }
    if slice_id == "08.1":
        phase = phase_dumps or {}
        pw = dom.get("withdraw") or {}
        pl = pw.get("launched") or {}
        pf = pw.get("ff99") or {}
        pu = pw.get("undone") or {}
        pr = pw.get("relaunched") or {}
        db_step = next(
            (s for s in steps if s.get("action") == "withdraw_db_state"), None
        ) or {}
        launched_dump = phase.get("launched", "")
        ff99_dump = phase.get("ff99", "")
        undone_dump = phase.get("undone", "")
        relaunched_dump = phase.get("relaunched", "")
        real_run_label = str(db_step.get("run_label") or "")
        success_toast = (
            f"撤回成功：9.9 s ≤ 10 s · {real_run_label} → cancelled，草案原样保留"
        )
        notice = (
            f"已撤回 {real_run_label} → cancelled；草案与验收原样保留，撤回动作已留痕。"
            "改完可以再开工（会生成新 Run）。"
        )

        def normalize(value: str) -> str:
            return re.sub(r"RUN-\d{3}", "RUN-NNN", value or "")

        real = {
            "launched_controls": all(
                token in launched_dump
                for token in ("✓ 已开工", "撤回窗口", "撤回（剩", "快进 9.9s", "快进 10.1s")
            ),
            "launched_countdown": bool(re.search(r"\d+\.\ds", launched_dump)),
            "ff99_toast": "已快进到 9.9 s：撤回窗口剩 0.1 s" in ff99_dump,
            "ff99_countdown": "0.1s" in ff99_dump and "撤回（剩 0.1s）" in ff99_dump,
            "undo_toast": success_toast in undone_dump,
            "undone_notice": notice in undone_dump,
            "strip_hidden_after_undo": "✓ 已开工" not in undone_dump
            and "撤回窗口" not in undone_dump,
            "run_state_after": db_step.get("run_state_after"),
            "plan_state_after": db_step.get("plan_state_after"),
            "relaunch_new_run": bool(db_step.get("relaunch_run_no"))
            and db_step.get("relaunch_state") == "created"
            and db_step.get("relaunch_run_id") != db_step.get("run_id")
            and "✓ 已开工" in relaunched_dump
            and "撤回窗口" in relaunched_dump
            and f"已撤回 {real_run_label}" not in relaunched_dump,
        }
        proto_ok = (
            pl.get("stripExists") is True
            and bool(re.match(r"^RUN-\d{3}$", str(pl.get("runId") or "")))
            and bool(re.match(r"^\d+\.\ds$", str(pl.get("countdown") or "")))
            and bool(re.match(r"^撤回（剩 \d+\.\ds）$", str(pl.get("undoLabel") or "")))
            and pf.get("toast") == "已快进到 9.9 s：撤回窗口剩 0.1 s"
            and pf.get("countdown") == "0.1s"
            and pf.get("undoLabel") == "撤回（剩 0.1s）"
            and pu.get("stripExists") is False
            and pu.get("runState") == "cancelled"
            and normalize(str(pu.get("toast") or "")) == normalize(success_toast)
            and normalize(str(pu.get("notice") or "")) == normalize(notice)
            and pr.get("stripExists") is True
            and pr.get("noticeAbsent") is True
            and bool(re.match(r"^RUN-\d{3}$", str(pr.get("runId") or "")))
            and pr.get("runId") != pl.get("runId")
            and bool(re.match(
                r"^已开工：需求、方案、映射一次提交 · 用时 \d+\.\d s$",
                str(pr.get("toast") or ""),
            ))
        )
        parity["withdraw_window"] = {
            "prototype": pw,
            "real_client": real,
            "match": (
                proto_ok
                and all(
                    real[k]
                    for k in (
                        "launched_controls", "launched_countdown", "ff99_toast",
                        "ff99_countdown", "undo_toast", "undone_notice",
                        "strip_hidden_after_undo", "relaunch_new_run",
                    )
                )
                and real["run_state_after"] == "cancelled"
                and real["plan_state_after"] == "draft"
                and pu.get("runState") == real["run_state_after"]
                and normalize(str(pu.get("toast") or "")) == normalize(success_toast)
                and normalize(str(pu.get("notice") or "")) == normalize(notice)
            ),
            "note": "Run 号两侧数值不同（原型 RUN-042→043 / 真机按真实 run_no），撤回 toast 与 #undoneNotice 去掉 RUN-NNN 后逐字对照；原型倒计时/按钮文案随 wall-clock 变化，真机在快进 9.9s 后由 simElapsed 固定为 0.1s。",
        }
    if slice_id == "08.2":
        phase = phase_dumps or {}
        pw = dom.get("withdraw") or {}
        pl = pw.get("launched") or {}
        pf = pw.get("ff101") or {}
        p1 = pw.get("fail1") or {}
        p2 = pw.get("fail2") or {}
        db_step = next(
            (s for s in steps if s.get("action") == "withdraw_expired_db_state"), None
        ) or {}
        launched_dump = phase.get("launched", "")
        ff101_dump = phase.get("ff101", "")
        fail1_dump = phase.get("fail1", "")
        fail2_dump = phase.get("fail2", "")
        fail_toast = "撤回失败：已过 10.1 s（>10 s 窗口），只能走「取消 Run」"
        real = {
            "launched_controls": all(
                token in launched_dump
                for token in ("✓ 已开工", "撤回窗口", "快进 9.9s", "快进 10.1s")
            ),
            "ff101_toast": "已快进到 10.1 s：撤回窗口剩 0.0 s" in ff101_dump,
            "ff101_countdown": "0.0s" in ff101_dump,
            "ff101_label": "撤回（窗口已过→会失败）" in ff101_dump,
            "fail1_toast": fail_toast in fail1_dump,
            "fail1_notice_absent": "已撤回 " not in fail1_dump,
            "fail1_strip_visible": "✓ 已开工" in fail1_dump
            and "撤回窗口" in fail1_dump,
            "fail2_toast": fail_toast in fail2_dump,
            "fail2_notice_absent": "已撤回 " not in fail2_dump,
            "run_state_after_first": db_step.get("run_state_after_first"),
            "run_state_after_second": db_step.get("run_state_after_second"),
            "plan_state_after": db_step.get("plan_state_after"),
            "fail_count": db_step.get("fail_count"),
        }
        proto_ok = (
            pl.get("stripExists") is True
            and bool(re.match(r"^RUN-\d{3}$", str(pl.get("runId") or "")))
            and pf.get("toast") == "已快进到 10.1 s：撤回窗口剩 0.0 s"
            and pf.get("countdown") == "0.0s"
            and pf.get("undoLabel") == "撤回（窗口已过→会失败）"
            and pf.get("disabled") is False
            and p1.get("toast") == fail_toast
            and p1.get("noticeAbsent") is True
            and p1.get("stripExists") is True
            and p1.get("runState") == "ready"
            and p1.get("undoLabel") == "撤回（窗口已过→会失败）"
            and p1.get("disabled") is False
            and p2.get("toast") == fail_toast
            and p2.get("noticeAbsent") is True
            and p2.get("stripExists") is True
            and p2.get("runState") == "ready"
        )
        parity["withdraw_expired"] = {
            "prototype": pw,
            "real_client": real,
            "match": (
                proto_ok
                and all(
                    real[k]
                    for k in (
                        "launched_controls", "ff101_toast", "ff101_countdown",
                        "ff101_label", "fail1_toast", "fail1_notice_absent",
                        "fail1_strip_visible", "fail2_toast",
                        "fail2_notice_absent",
                    )
                )
                and real["run_state_after_first"] == "created"
                and real["run_state_after_second"] == "created"
                and real["plan_state_after"] == "launched"
                and real["fail_count"] == 2
                and p1.get("runState") == "ready"
                and p2.get("runState") == "ready"
            ),
            "note": "超窗失败文案与 #undoBtn 文案两侧逐字一致（无 RUN 号差异）；原型点击后由 100 ms tick 刷新倒计时/按钮，探针等待 350 ms 读取，真机由 simElapsed 即时定格 0.0s「撤回（窗口已过→会失败）」。原型未撤回态 Run state 为 `ready`（原型交互态命名），真机 DB `workflow_runs.state` 为 `created`（契约态命名），按语义对照 `ready ↔ created`（撤回成功后两侧同为 `cancelled`，见 08.1）；plan 保持 `launched`。",
        }
    if slice_id == "09.1":
        phase = phase_dumps or {}
        pm = dom.get("metrics") or {}
        p_init = pm.get("initial") or {}
        p_in = pm.get("afterInput") or {}
        p_gen = pm.get("afterGen") or {}
        p_e1 = (pm.get("afterEdit1") or {}).get("read") or {}
        p_e2 = (pm.get("afterEdit2") or {}).get("read") or {}
        p_over = (pm.get("over") or {}).get("read") or {}
        r_init = parse_metrics_dump(phase.get("initial", ""))
        r_in = parse_metrics_dump(phase.get("input", ""))
        r_gen = parse_metrics_dump(phase.get("generated", ""))
        r_edit = parse_metrics_dump(phase.get("edited", ""))
        r_over = parse_metrics_dump(phase.get("over", ""))

        def int_or_none(value):
            try:
                return int(str(value))
            except (TypeError, ValueError):
                return None

        def float_or_none(value):
            try:
                return float(str(value))
            except (TypeError, ValueError):
                return None

        real = {
            "req_zero": all(
                item.get("req") == "0" for item in (r_init, r_in, r_gen, r_edit, r_over)
            ),
            "goal_text": r_init.get("goal") == "目标 ≤ 90 s（标签）",
            "inputs_trajectory_0_1_1_2_2": [
                item.get("inputs") for item in (r_init, r_in, r_gen, r_edit, r_over)
            ] == ["0", "1", "1", "2", "2"],
            "clicks_start_0": r_init.get("clicks") == "0",
            "clicks_increase_on_generate": (int_or_none(r_gen.get("clicks")) or 0) >= 1,
            "clicks_stable_on_title_edit": r_edit.get("clicks") == r_gen.get("clicks"),
            "over_badge": r_over.get("over_badge") is True,
            "over_used_gt_90": (float_or_none(r_over.get("used")) or 0.0) > 90.0,
            "no_early_over": not r_gen.get("over_badge") and not r_edit.get("over_badge"),
            "click_counts_match_prototype": (
                r_gen.get("clicks") == p_gen.get("clicks")
                and r_edit.get("clicks") == p_e2.get("clicks")
            ),
        }
        proto_ok = (
            p_init.get("req") == "0"
            and p_init.get("inputs") == "0"
            and p_init.get("clicks") == "0"
            and p_init.get("goal") == "目标 ≤ 90 s（标签）"
            and p_init.get("goalTitle") == "口径标签，不是读数"
            and p_in.get("inputs") == "1"
            and p_gen.get("inputs") == "1"
            and (int_or_none(p_gen.get("clicks")) or 0) >= 1
            and p_e1.get("inputs") == "2"
            and p_e2.get("inputs") == "2"
            and p_e1.get("clicks") == p_gen.get("clicks")
            and p_e2.get("clicks") == p_gen.get("clicks")
            and p_init.get("over") is False
            and p_gen.get("over") is False
            and p_over.get("over") is True
            and p_over.get("badge") is True
            and (float_or_none(p_over.get("used")) or 0.0) > 90.0
        )
        parity["metrics_bar"] = {
            "prototype": {
                "initial": p_init, "afterInput": p_in, "afterGen": p_gen,
                "afterEdit1": p_e1, "afterEdit2": p_e2, "over": p_over,
            },
            "real_client": {
                **real,
                "initial": r_init, "afterInput": r_in,
                "afterGenerate": r_gen, "afterEdited": r_edit, "over": r_over,
            },
            "match": proto_ok and all(real.values()),
            "note": "四读数与目标标签两侧同构：必填恒 0；输入 0→1（一句话）→1（生成不增）→2（标题首次编辑 +1；同一字段再编辑不增）；点击随生成按钮 +1、标题编辑不增；已用读数格式 X.X 秒，真机真实等待至 90.4 s 出现「超 90 s」徽标且 >90.0，原型由探针把 start 拨回 95 s 并 render+350ms tick 得到同构态（真机 95 s 等待不必要）。#mGoal 的 title=「口径标签，不是读数」与 .metrics.over 红样式由 tests/test_launch_gates.py 第 20 段与截图 evidence/REQ-V2-09.1/screenshots/v2-09.1-over90.png 佐证（axctl dump 不暴露 class/title 属性）。",
        }
    if slice_id == "09.2":
        phase = phase_dumps or {}
        pm = dom.get("metricsFrozen") or {}
        p_drafted = pm.get("drafted") or {}
        p_reset = pm.get("reentered") or {}
        p_launched = pm.get("launched") or {}
        p_stable = pm.get("after15s") or {}
        p_reenter_page = pm.get("reenteredLaunchPage") or {}
        p_reenter = pm.get("reenteredLaunched") or {}

        def r_state(name):
            text = phase.get(name, "")
            return {
                "metrics": parse_metrics_dump(text),
                "frozen": parse_frozen_badge(text),
                "strip": parse_strip_metrics(text),
                "strip_exists": "✓ 已开工" in text and "撤回窗口" in text,
                "run_label_present": bool(re.search(r"RUN-\d{3}", text)),
            }

        r_drafted = r_state("drafted")
        r_reset = r_state("reset")
        r_launched = r_state("launched")
        r_stable = r_state("stable")
        r_reenter = r_state("reentered")
        r_restart = r_state("restarted")

        def frozen_text_ok(value):
            return bool(re.match(r"^已定格 · 提交时 \d+\.\d s$", str(value or "")))

        def strip_text_ok(strip, bar):
            return (
                bool(strip)
                and strip.get("elapsed") == bar.get("used")
                and strip.get("inputs") == bar.get("inputs")
                and strip.get("clicks") == bar.get("clicks")
            )

        launched_badge = r_launched["frozen"]
        launched_strip = r_launched["strip"]
        real = {
            "drafted_before_launch": (
                r_drafted["metrics"].get("inputs") == "1"
                and int(r_drafted["metrics"].get("clicks") or "0") >= 1
                and bool(re.match(r"^\d+\.\d$", str(r_drafted["metrics"].get("used") or "")))
                and float(r_drafted["metrics"].get("used") or "0") > 0.0
                and r_drafted["frozen"] is None
                and not r_drafted["strip_exists"]
            ),
            "reentry_resets_before_launch": (
                r_reset["metrics"].get("inputs") == "0"
                and r_reset["metrics"].get("clicks") == "0"
                and float(r_reset["metrics"].get("used") or "99") < 2.0
                and r_reset["frozen"] is None
                and not r_reset["strip_exists"]
            ),
            "launch_frozen_badge": bool(launched_badge)
            and f"已定格 · 提交时 {launched_badge} s" in phase.get("launched", ""),
            "launch_frozen_equals_strip": (
                bool(launched_strip)
                and launched_strip.get("elapsed") == launched_badge
                and strip_text_ok(launched_strip, r_launched["metrics"])
                and r_launched["strip_exists"]
                and r_launched["run_label_present"]
            ),
            "frozen_stable_after_1_6s": (
                r_stable["frozen"] == launched_badge
                and r_stable["strip"] == launched_strip
                and r_stable["metrics"].get("used") == r_launched["metrics"].get("used")
                and r_stable["metrics"].get("inputs") == r_launched["metrics"].get("inputs")
                and r_stable["metrics"].get("clicks") == r_launched["metrics"].get("clicks")
            ),
            "reenter_keeps_frozen": (
                r_reenter["frozen"] == launched_badge
                and r_reenter["strip"] == launched_strip
                and r_reenter["metrics"].get("used") == r_launched["metrics"].get("used")
                and r_reenter["strip_exists"]
            ),
            "restart_keeps_frozen": (
                r_restart["frozen"] == launched_badge
                and r_restart["strip"] == launched_strip
                and r_restart["metrics"].get("used") == r_launched["metrics"].get("used")
                and r_restart["strip_exists"]
                and r_restart["run_label_present"]
            ),
        }
        badge_match = re.match(
            r"^已定格 · 提交时 (\d+\.\d) s$", str(p_launched.get("frozen") or "")
        )
        strip_match = re.match(
            r"^用时 (\d+\.\d) s（目标 ≤ 90 s）· 必填 0 · 输入 (\d+) 次 · 点击 (\d+) 次$",
            str(p_launched.get("strip") or ""),
        )
        pfrozen = ((p_launched.get("m") or {}).get("frozen") or {})
        proto_ok = (
            p_drafted.get("inputs") == "1"
            and int(p_drafted.get("clicks") or "0") >= 1
            and bool(re.match(r"^\d+\.\d$", str(p_drafted.get("used") or "")))
            and p_drafted.get("frozen") is None
            and p_drafted.get("stripExists") is False
            and p_reset.get("inputs") == "0"
            and p_reset.get("clicks") == "0"
            and float(p_reset.get("used") or "99") < 2.0
            and p_reset.get("frozen") is None
            and p_reset.get("stripExists") is False
            and frozen_text_ok(p_launched.get("frozen"))
            and bool(pfrozen)
            and p_launched.get("stripExists") is True
            and bool(badge_match)
            and bool(strip_match)
            and badge_match.group(1) == strip_match.group(1)
            and int(strip_match.group(2)) == int(pfrozen.get("inputs", -1))
            and int(strip_match.group(3)) == int(pfrozen.get("clicks", -1))
            and p_stable.get("frozen") == p_launched.get("frozen")
            and p_stable.get("strip") == p_launched.get("strip")
            and p_stable.get("used") == p_launched.get("used")
            and p_reenter.get("frozen") == p_launched.get("frozen")
            and p_reenter.get("strip") == p_launched.get("strip")
            and p_reenter.get("used") == p_launched.get("used")
            and p_reenter.get("stripExists") is True
            and p_reenter_page.get("frozen") == p_launched.get("frozen")
            and p_reenter_page.get("used") == p_launched.get("used")
            and p_reenter_page.get("inputs") == p_launched.get("inputs")
            and p_reenter_page.get("clicks") == p_launched.get("clicks")
        )
        parity["metrics_frozen"] = {
            "prototype": {
                "drafted": p_drafted, "reentered": p_reset, "launched": p_launched,
                "after15s": p_stable, "reenteredLaunchPage": p_reenter_page,
                "reenteredLaunched": p_reenter,
            },
            "real_client": {
                **real,
                "drafted": r_drafted, "reset": r_reset, "launched": r_launched,
                "stable": r_stable, "reentered": r_reenter, "restarted": r_restart,
            },
            "match": proto_ok and all(real.values()) and (
                launched_badge is not None
                and launched_strip.get("elapsed") == launched_badge
            ),
            "note": "定格徽标「已定格 · 提交时 X.X s」与 strip「用时 X.X s（目标 ≤ 90 s）· 必填 0 · 输入 N 次 · 点击 N 次」两侧同构，数值取各自真实冻结时刻（原型约 0.5 s / 真机按实测），按同值关系与格式对照；未开工重进两侧均清零（已用 <2.0、输入/点击 0、无徽标无 strip）；已开工重进后计量条冻结值保持（原型在开工页校验计量条、回到草案页 strip 仍在且值相同；真机为单页，切走再回同时保留计量条与 strip）。原型为单会话内存态（无 localStorage），客户端重启后仍保持定格与 strip 为真机按任务要求新增的 localStorage 持久化（maestro.v2.launchByPlan 按 plan 存 launched+frozen），真机重启步骤已验证，原型侧无对应机制并在此说明。",
        }
    if slice_id == "05.4":
        phase = phase_dumps or {}

        def has5(name: str, token: str) -> bool:
            return token in phase.get(name, "")

        env_exact = "本机没有健康 CLI，开工不可提交 · 去接入 执行器：0 个健康 / 共 5 个 · 8 个节点没有可执行的工具"
        env_banner = "env 阻断：本机 0 个健康 CLI，开工按钮禁用且不会产生 Run（无兜底）。"
        env_toast = "5 条 CLI 全部不健康 → env 红"
        hint_ready = "一次提交：需求 + 方案 + 映射 + 执行器计划"
        hint_not_ready = '四检未全绿，按钮禁用；不存在"先开工后补"'
        pi = dom.get("initial") or {}
        pe = dom.get("env") or {}
        pr = dom.get("restored") or {}
        count_steps = [x for x in steps if x.get("action") == "workflow_runs_count"]
        bypass_step = next((x for x in steps if x.get("action") == "ipc_env0_bypass"), None)

        def path_of(snap_obj: dict, label: str):
            for item in snap_obj.get("paths") or []:
                if item.get("label") == label:
                    return item
            return None

        proto_path = path_of(pi, "0 健康 CLI")
        real = {
            "initial": has5("initial", "四种红都能当场构造")
                and has5("initial", "0 健康 CLI")
                and has5("initial", "5 条全不健康 → env 红（硬门，无兜底）")
                and has5("initial", "env 3 个健康 CLI")
                and has5("initial", "执行器：3 个健康 / 共 5 个")
                and has5("initial", "可开工"),
            "env": has5("env", env_toast) and has5("env", env_exact)
                and has5("env", "env 0 个健康 CLI")
                and has5("env", "env 阻断：")
                and has5("env", "本机 0 个健康 CLI，开工按钮禁用且不会产生 Run（无兜底）。")
                and has5("env", "去接入") and has5("env", "未全绿")
                and has5("env", hint_not_ready) and not has5("env", hint_ready)
                and not has5("env", "env 3 个健康 CLI"),
            "restored": has5("restored", "已复原：四检回全绿")
                and has5("restored", "可开工") and has5("restored", "env 3 个健康 CLI")
                and has5("restored", "执行器：3 个健康 / 共 5 个")
                and not has5("restored", "env 阻断：")
                and not has5("restored", "本机没有健康 CLI")
                and not has5("restored", "未全绿") and has5("restored", hint_ready),
            "runs_unchanged": (
                len(count_steps) == 2
                and all(x.get("verdict") == "PASS" for x in count_steps)
                and bypass_step is not None
                and bypass_step.get("verdict") == "PASS"
            ),
        }
        proto_ok = (
            proto_path == {
                "label": "0 健康 CLI",
                "desc": "5 条全不健康 → env 红（硬门，无兜底）",
            }
            and pe.get("toast") == env_toast
            and ("! 环境就绪 env " + env_exact) == (pe.get("checkEnv") or "")
            and (pe.get("envFail") or "").startswith(env_banner)
            and "去接入" in (pe.get("envFail") or "")
            and pe.get("envChip") == "env 0 个健康 CLI"
            and pe.get("badge") == "未全绿" and pe.get("btnDisabled") is True
            and ("✓ 环境就绪 env 执行器：3 个健康 / 共 5 个") == (pi.get("checkEnv") or "")
            and pi.get("envFail") is None
            and pi.get("envChip") == "env 3 个健康 CLI"
            and pi.get("badge") == "可开工" and pi.get("btnDisabled") is False
            and ("✓ 环境就绪 env 执行器：3 个健康 / 共 5 个") == (pr.get("checkEnv") or "")
            and pr.get("envFail") is None
            and pr.get("envChip") == "env 3 个健康 CLI"
            and pr.get("badge") == "可开工" and pr.get("btnDisabled") is False
            and pr.get("toast") == "已复原：四检回全绿"
        )
        parity["env_zero"] = {
            "prototype": {k: dom.get(k) for k in ("initial", "env", "restored")},
            "prototype_path": proto_path,
            "real_client": real,
            "steps": {"counts": count_steps, "bypass": bypass_step},
            "match": proto_ok and all(real.values()),
        }
    if slice_id == "05.3":
        phase = phase_dumps or {}

        def has5(name: str, token: str) -> bool:
            return token in phase.get(name, "")

        missing7 = "缺 需求准入、PRD 基线、技术方案与契约、前端实现与自测、后端实现与自测、集成验证、发布后验收与归档"
        hint_ready = "一次提交：需求 + 方案 + 映射 + 执行器计划"
        hint_not_ready = '四检未全绿，按钮禁用；不存在"先开工后补"'
        pi = dom.get("initial") or {}
        pc = dom.get("crewAll") or {}
        pr = dom.get("restored") or {}

        def path_of(snap_obj: dict, label: str):
            for item in snap_obj.get("paths") or []:
                if item.get("label") == label:
                    return item
            return None

        proto_path = path_of(pi, "压力态：团队只剩 QA")
        pressure_dump = phase.get("crewAll", "")
        real = {
            "initial": has5("initial", "四种红都能当场构造")
                and has5("initial", "压力态：团队只剩 QA")
                and has5("initial", "前端/后端/架构/产品/运维全部无候选 → 7 个节点缺岗")
                and has5("initial", "7 人已匹配") and has5("initial", "crew 7 人匹配")
                and has5("initial", "可开工"),
            "crewAll": has5("crewAll", "压力态：团队只剩 QA → 7 个节点缺岗（crew 红）")
                and has5("crewAll", missing7)
                and has5("crewAll", "crew 缺岗位") and has5("crewAll", "未全绿")
                and has5("crewAll", hint_not_ready)
                and not has5("crewAll", "7 人已匹配") and not has5("crewAll", hint_ready),
            "missing_node_count": pressure_dump.count("无匹配岗位") == 7,
            "qa_node_kept": has5("crewAll", "QA 工程师 A"),
            "restored": has5("restored", "已复原：四检回全绿")
                and has5("restored", "可开工") and has5("restored", "7 人已匹配")
                and has5("restored", "crew 7 人匹配") and has5("restored", "前端工程师 A")
                and not has5("restored", "缺 需求准入")
                and not has5("restored", "未全绿") and not has5("restored", "无匹配岗位")
                and has5("restored", hint_ready),
        }
        proto_ok = (
            proto_path == {
                "label": "压力态：团队只剩 QA",
                "desc": "前端/后端/架构/产品/运维全部无候选 → 7 个节点缺岗",
            }
            and "7 人已匹配" in (pi.get("crewCheck") or "")
            and pi.get("missingEmpNodes") == 0
            and pi.get("crewChip") == "crew 7 人匹配"
            and pi.get("badge") == "可开工" and pi.get("btnDisabled") is False
            and pc.get("crewCheck") == ("! 人齐 crew " + missing7)
            and pc.get("empN7") == "QA 工程师 A"
            and pc.get("missingEmpNodes") == 7
            and pc.get("crewChip") == "crew 缺岗位"
            and pc.get("badge") == "未全绿" and pc.get("btnDisabled") is True
            and pc.get("toast") == "压力态：团队只剩 QA → 7 个节点缺岗（crew 红）"
            and "人已匹配" in (pr.get("crewCheck") or "")
            and "缺 " not in (pr.get("crewCheck") or "")
            and pr.get("missingEmpNodes") == 0
            and "人匹配" in (pr.get("crewChip") or "")
            and pr.get("badge") == "可开工" and pr.get("btnDisabled") is False
            and pr.get("toast") == "已复原：四检回全绿"
        )
        parity["crew_pressure"] = {
            "prototype": {k: dom.get(k) for k in ("initial", "crewAll", "restored")},
            "prototype_path": proto_path,
            "real_client": real,
            "note": "复原后两侧都回全绿；原型 reset 按 poolFor[0] 复用候选得 6 人已匹配，真机走后端负载均衡重算得 7 人已匹配",
            "match": proto_ok and all(real.values()),
        }
    if slice_id == "05.2":
        phase = phase_dumps or {}

        def has5(name: str, token: str) -> bool:
            return token in phase.get(name, "")

        hint_ready = "一次提交：需求 + 方案 + 映射 + 执行器计划"
        hint_not_ready = '四检未全绿，按钮禁用；不存在"先开工后补"'
        pi = dom.get("initial") or {}
        pc = dom.get("crew") or {}
        pr = dom.get("restored") or {}

        def path_of(snap_obj: dict, label: str):
            for item in snap_obj.get("paths") or []:
                if item.get("label") == label:
                    return item
            return None

        proto_path = path_of(pi, "单岗位无人（默认）")
        crew_dump = phase.get("crew", "")
        real = {
            "initial": has5("initial", "四种红都能当场构造")
                and has5("initial", "单岗位无人（默认）")
                and has5("initial", "前端岗位没人 → 只有「前端实现与自测」缺人 → crew 红")
                and has5("initial", "7 人已匹配") and has5("initial", "crew 7 人匹配")
                and has5("initial", "可开工"),
            "crew": has5("crew", "前端岗位无人 → 只有「前端实现与自测」缺人（crew 红）")
                and has5("crew", "缺 前端实现与自测")
                and "缺 前端实现与自测、" not in crew_dump
                and has5("crew", "crew 缺岗位") and has5("crew", "无匹配岗位")
                and has5("crew", "未全绿") and has5("crew", hint_not_ready)
                and not has5("crew", "7 人已匹配") and not has5("crew", hint_ready),
            "crew_gap_count": crew_dump.count("无匹配岗位") == 1,
            "restored": has5("restored", "已复原：四检回全绿")
                and has5("restored", "可开工") and has5("restored", "7 人已匹配")
                and has5("restored", "crew 7 人匹配") and has5("restored", "前端工程师 A")
                and not has5("restored", "缺 前端实现与自测")
                and not has5("restored", "未全绿") and not has5("restored", "无匹配岗位")
                and has5("restored", hint_ready),
        }
        proto_ok = (
            proto_path == {
                "label": "单岗位无人（默认）",
                "desc": "前端岗位没人 → 只有「前端实现与自测」缺人 → crew 红",
            }
            and "7 人已匹配" in (pi.get("crewCheck") or "")
            and pi.get("empN4") != "无匹配岗位" and pi.get("missingEmpNodes") == 0
            and pi.get("crewChip") == "crew 7 人匹配"
            and pi.get("badge") == "可开工" and pi.get("btnDisabled") is False
            and "缺 前端实现与自测" in (pc.get("crewCheck") or "")
            and "、" not in (pc.get("crewCheck") or "")
            and pc.get("empN4") == "无匹配岗位" and pc.get("missingEmpNodes") == 1
            and pc.get("crewChip") == "crew 缺岗位"
            and pc.get("badge") == "未全绿" and pc.get("btnDisabled") is True
            and pc.get("toast") == "前端岗位无人 → 只有「前端实现与自测」缺人（crew 红）"
            and "7 人已匹配" in (pr.get("crewCheck") or "")
            and pr.get("empN4") != "无匹配岗位" and pr.get("missingEmpNodes") == 0
            and pr.get("crewChip") == "crew 7 人匹配"
            and pr.get("badge") == "可开工" and pr.get("btnDisabled") is False
            and pr.get("toast") == "已复原：四检回全绿"
        )
        parity["crew_single_gap"] = {
            "prototype": {k: dom.get(k) for k in ("initial", "crew", "restored")},
            "prototype_path": proto_path,
            "real_client": real,
            "match": proto_ok and all(real.values()),
        }
    if slice_id == "05.1":
        phase = phase_dumps or {}

        def has5(name: str, token: str) -> bool:
            return token in phase.get(name, "")

        hint_ready = "一次提交：需求 + 方案 + 映射 + 执行器计划"
        hint_not_ready = '四检未全绿，按钮禁用；不存在"先开工后补"'
        pi = dom.get("initial") or {}
        pg = dom.get("goal") or {}
        pgr = dom.get("goalRestored") or {}
        pa = dom.get("acc") or {}
        par = dom.get("accRestored") or {}

        def path_of(snap_obj: dict, label: str):
            for item in snap_obj.get("paths") or []:
                if item.get("label") == label:
                    return item
            return None

        proto_goal_path = path_of(pi, "缺标题")
        proto_acc_path = path_of(pi, "验收不足 2 条")
        real = {
            "initial": has5("initial", "四种红都能当场构造")
                and has5("initial", "清空标题 → goal 红（还缺标题）")
                and has5("initial", "只留 1 条验收 → goal 红（验收不足）")
                and has5("initial", "复原（四检回全绿）")
                and has5("initial", "可开工"),
            "goal": has5("goal", "已清空标题 → goal 红")
                and has5("goal", "还缺标题") and has5("goal", "未全绿")
                and has5("goal", "目标可执行")
                and has5("goal", hint_not_ready) and not has5("goal", hint_ready),
            "goal_restored": has5("goal_restored", "已复原：四检回全绿")
                and has5("goal_restored", "可开工")
                and has5("goal_restored", "标题与 3 条验收已就绪")
                and not has5("goal_restored", "未全绿")
                and not has5("goal_restored", hint_not_ready)
                and has5("goal_restored", hint_ready),
            "acc": has5("acc", "验收只留 1 条 → goal 红")
                and has5("acc", "验收不足 2 条") and has5("acc", "acc 1 条验收")
                and has5("acc", "未全绿") and has5("acc", hint_not_ready)
                and not has5("acc", hint_ready),
            "acc_restored": has5("acc_restored", "已复原：四检回全绿")
                and has5("acc_restored", "可开工") and has5("acc_restored", "acc 3 条验收")
                and not has5("acc_restored", "未全绿")
                and not has5("acc_restored", hint_not_ready)
                and has5("acc_restored", hint_ready),
        }
        proto_ok = (
            proto_goal_path == {"label": "缺标题", "desc": "清空标题 → goal 红（还缺标题）"}
            and proto_acc_path == {"label": "验收不足 2 条", "desc": "只留 1 条验收 → goal 红（验收不足）"}
            and pi.get("reset") == "复原（四检回全绿）"
            and pi.get("badge") == "可开工" and pi.get("btnDisabled") is False
            and "还缺标题" in (pg.get("checkGoal") or "")
            and pg.get("badge") == "未全绿" and pg.get("btnDisabled") is True
            and pg.get("toast") == "已清空标题 → goal 红"
            and pgr.get("badge") == "可开工" and pgr.get("btnDisabled") is False
            and pgr.get("toast") == "已复原：四检回全绿"
            and "验收不足 2 条" in (pa.get("checkGoal") or "")
            and pa.get("badge") == "未全绿" and pa.get("btnDisabled") is True
            and pa.get("toast") == "验收只留 1 条 → goal 红"
            and par.get("badge") == "可开工" and par.get("btnDisabled") is False
            and par.get("toast") == "已复原：四检回全绿"
        )
        parity["red_paths"] = {
            "prototype": {k: dom.get(k) for k in ("initial", "goal", "goalRestored", "acc", "accRestored")},
            "prototype_goal_path": proto_goal_path,
            "prototype_acc_path": proto_acc_path,
            "real_client": real,
            "match": proto_ok and all(real.values()),
        }
    if slice_id == "04.5":
        phase = phase_dumps or {}

        def has5(name: str, token: str) -> bool:
            return token in phase.get(name, "")

        hint_ready = "一次提交：需求 + 方案 + 映射 + 执行器计划"
        hint_not_ready = '四检未全绿，按钮禁用；不存在"先开工后补"'
        knowledge = "知识库为空、候选未审核，都不阻断开工；它只影响开工后上下文里有什么。"
        pg = dom.get("green") or {}
        pgoal = dom.get("goal") or {}
        pcrew = dom.get("crew") or {}
        penv = dom.get("env") or {}
        prest = dom.get("restored") or {}
        k_step = next((x for x in steps if x.get("action") == "knowledge_clear"), None)
        bypass_step = next((x for x in steps if x.get("action") == "ipc_bypass_submit"), None)
        submit_step = next((x for x in steps if x.get("action") == "ipc_submit_green"), None)
        badge_ready = "V=[可开工]"
        badge_red = "V=[未全绿]"
        real = {
            "green": badge_ready in phase.get("green", "") and has5("green", hint_ready)
                and has5("green", "知识不进四检") and has5("green", knowledge)
                and all(k in phase.get("green", "") for k in ("目标可执行", "路线可跑", "人齐", "环境就绪"))
                and not has5("green", hint_not_ready),
            "goal_red": badge_red in phase.get("goal", "") and has5("goal", hint_not_ready)
                and has5("goal", "还缺标题") and has5("goal", "四检未全绿：目标可执行")
                and not has5("goal", hint_ready),
            "crew_red": badge_red in phase.get("crew", "") and has5("crew", hint_not_ready)
                and has5("crew", "缺 前端实现与自测") and has5("crew", "四检未全绿：人齐")
                and badge_ready not in phase.get("crew", ""),
            "env_red": badge_red in phase.get("env", "") and has5("env", hint_not_ready)
                and has5("env", "四检未全绿：环境就绪")
                and badge_ready not in phase.get("env", ""),
            "route_red": badge_red in phase.get("route", "") and has5("route", hint_not_ready)
                and has5("route", "需求驱动 · 0 个节点") and has5("route", "四检未全绿：路线可跑")
                and badge_ready not in phase.get("route", ""),
            "restored_with_empty_knowledge": badge_ready in phase.get("restored", "")
                and has5("restored", hint_ready) and has5("restored", "知识不进四检")
                and has5("restored", knowledge) and not has5("restored", hint_not_ready),
            "knowledge_cleared": (
                k_step is not None
                and k_step.get("entries_after") == 0
                and k_step.get("candidates_after") == 0
            ),
            "bypass_rejected_no_run": (
                bypass_step is not None
                and bypass_step.get("verdict") == "PASS"
                and bypass_step.get("runs_before") == bypass_step.get("runs_after")
            ),
            "green_submit_creates_run": (
                submit_step is not None and submit_step.get("verdict") == "PASS"
            ),
        }
        proto_ok = (
            pg.get("checkKeys") == ["goal", "route", "crew", "env"]
            and pg.get("badge") == "可开工"
            and (pg.get("btn") or {}).get("disabled") is False
            and (pg.get("btn") or {}).get("text") == "开工 ⌘↵"
            and pg.get("hint") == hint_ready
            and knowledge in (pg.get("knowledgeCard") or "")
            and pgoal.get("badge") == "未全绿"
            and (pgoal.get("btn") or {}).get("disabled") is True
            and pgoal.get("hint") == hint_not_ready
            and pgoal.get("expectedToast") == "四检未全绿：目标可执行"
            and pcrew.get("badge") == "未全绿"
            and (pcrew.get("btn") or {}).get("disabled") is True
            and pcrew.get("hint") == hint_not_ready
            and pcrew.get("expectedToast") == "四检未全绿：人齐"
            and penv.get("badge") == "未全绿"
            and (penv.get("btn") or {}).get("disabled") is True
            and penv.get("hint") == hint_not_ready
            and penv.get("expectedToast") == "四检未全绿：环境就绪"
            and prest.get("badge") == "可开工"
            and (prest.get("btn") or {}).get("disabled") is False
            and prest.get("hint") == hint_ready
        )
        parity["four_gate"] = {
            "prototype": {
                "green": pg, "goal": pgoal, "crew": pcrew, "env": penv, "restored": prest,
            },
            "real_client": real,
            "steps": {
                "knowledge_clear": k_step,
                "bypass_submit": bypass_step,
                "green_submit": submit_step,
            },
            "match": proto_ok and all(real.values()),
        }
    if slice_id == "24.2":
        dd = dom.get("detail") or {}
        dt = dom.get("detailTab") or {}
        de = dom.get("detailEnter") or {}
        desc = dom.get("detailEscape") or {}
        rv = dom.get("review") or {}
        rt = dom.get("reviewTab") or {}
        rta = dom.get("reviewTextarea") or {}
        re_ = dom.get("reviewEnter") or {}
        resc = dom.get("reviewEscape") or {}

        def step_of(action: str) -> dict | None:
            return next((x for x in steps if x["action"] == action), None)

        r_restore_open = step_of("restore_dialog_open")
        r_restore_enter = step_of("restore_dialog_enter_disabled")
        r_restore_tab = step_of("restore_dialog_tab_trap")
        r_restore_esc = step_of("restore_dialog_escape")
        r_sample_open = step_of("sample_dialog_open")
        r_sample_esc = step_of("sample_dialog_escape")
        r_sample_enter = step_of("sample_dialog_enter")
        proto_ok = (
            dd.get("exists") is True and dd.get("role") == "dialog"
            and dd.get("ariaModal") == "true" and dd.get("dataReq") == "REQ-V2-24"
            and dd.get("hasFooterPrimary") is False
            and dd.get("focusInside") is True
            and dt.get("staysInside") is True
            and dt.get("tabFirst") is True and dt.get("shiftLast") is True
            and de.get("staysOpen") is True
            and desc.get("closed") is True and desc.get("focusBackToTrigger") is True
            and rv.get("exists") is True and rv.get("role") == "dialog"
            and rv.get("ariaModal") == "true" and rv.get("dataReq") == "REQ-V2-24"
            and rv.get("hasFooterPrimary") is True
            and rv.get("focusPrimary") is True
            and rt.get("fromLastToFirst") is True and rt.get("fromFirstToLast") is True
            and rta.get("stillOpen") is True and rta.get("toastDelta") == 0
            and re_.get("stillOpen") is True and "审核人必选" in (re_.get("toast") or "")
            and resc.get("closed") is True and resc.get("focusBackToTrigger") is True
        )
        real_ok = all(
            step is not None and step.get("verdict") == "PASS"
            for step in (
                r_restore_open, r_restore_enter, r_restore_tab, r_restore_esc,
                r_sample_open, r_sample_esc, r_sample_enter,
            )
        )
        parity["dialog_regression"] = {
            "prototype": {
                "detail": dd, "detailTab": dt, "detailEnter": de, "detailEscape": desc,
                "review": rv, "reviewTab": rt, "reviewTextarea": rta,
                "reviewEnter": re_, "reviewEscape": resc,
            },
            "real_client": {
                "restore_open": r_restore_open, "restore_enter_disabled": r_restore_enter,
                "restore_tab": r_restore_tab, "restore_escape": r_restore_esc,
                "sample_open": r_sample_open, "sample_escape": r_sample_esc,
                "sample_enter": r_sample_enter,
            },
            "content": {
                "prototype_dialogs": {"detail": dd.get("title"), "review": rv.get("title"), "review_primary": rv.get("primary")},
                "real_dialogs": {
                    "restore": {"title": "Restore database snapshot", "trigger": "Restore…", "primary": "Confirm Restore", "cancel": "Cancel"},
                    "sample": {"title": "Sample Modal", "trigger": "Open Modal", "primary": "OK", "cancel": "Cancel"},
                },
                "note": "原型两个弹窗（无主按钮的节点详情 / 有主按钮的审核）与真机两个迁移弹窗（恢复确认禁用态主按钮 / 示例主按钮）逐弹窗验证同一 #modal 键盘契约；标题与按钮文案按各自真实场景记录，行为断言逐项一致。",
            },
            "match": proto_ok and real_ok,
        }
    if slice_id == "24.1":
        pd = dom.get("open") or {}
        pt = dom.get("tabTrap") or {}
        pta = dom.get("enterTextarea") or {}
        pe = dom.get("enterPrimary") or {}
        pesc = dom.get("escape") or {}
        r_open = next((x for x in steps if x["action"] == "dialog_open_focus"), None)
        r_tab_last = next((x for x in steps if x["action"] == "dialog_tab_trap" and x.get("target") == "Tab-from-last"), None)
        r_tab_first = next((x for x in steps if x["action"] == "dialog_tab_trap" and x.get("target") == "ShiftTab-from-first"), None)
        r_cycle = next((x for x in steps if x["action"] == "dialog_tab_cycle"), None)
        r_esc = next((x for x in steps if x["action"] == "dialog_escape"), None)
        r_enter = next((x for x in steps if x["action"] == "dialog_enter"), None)
        proto_ok = (
            pd.get("exists") is True
            and pd.get("role") == "dialog"
            and pd.get("ariaModal") == "true"
            and bool(pd.get("ariaLabel"))
            and pd.get("dataReq") == "REQ-V2-24"
            and pd.get("primaryInFooter") is True
            and (pd.get("focusInitial") or {}).get("isPrimary") is True
            and pt.get("fromLastToFirst") is True
            and pt.get("fromFirstToLast") is True
            and pta.get("stillOpen") is True
            and pta.get("toastDelta") == 0
            and pe.get("stillOpen") is True
            and "审核人必选" in (pe.get("toast") or "")
            and pesc.get("closed") is True
            and pesc.get("focusBackToTrigger") is True
        )
        real_ok = all(
            step is not None and step.get("verdict") == "PASS"
            for step in (r_open, r_tab_last, r_tab_first, r_cycle, r_esc, r_enter)
        )
        parity["dialog_keyboard"] = {
            "prototype": {
                "open": pd, "tabTrap": pt, "enterTextarea": pta,
                "enterPrimary": pe, "escape": pesc,
            },
            "real_client": {
                "open": r_open, "tab_last": r_tab_last, "tab_first": r_tab_first,
                "tab_cycle": r_cycle, "escape": r_esc, "enter": r_enter,
            },
            "content": {
                "prototype_title": pd.get("title"),
                "prototype_primary": pd.get("primary"),
                "real_title": "Sample Modal",
                "real_primary": "OK",
                "real_trigger": "Open Modal",
                "role_readback": {
                    "prototype": "document.querySelector('#modal').getAttribute('role') === 'dialog'",
                    "real_client": "role=dialog + aria-label 在 WebKit AX 映射为 AXGroup T=[Sample Modal] D=[Sample Modal]（见 dialog_open_focus.ax_dialog_group）；DOM 属性由 tests/test_launch_gates.py 第 22 段锁定",
                },
                "note": "原型取知识库审核弹窗验证通用 #modal 键盘契约（五行为同一实现），真机取设计系统页示例弹窗；标题/主按钮文案按各自真实场景记录，行为断言逐项一致。",
            },
            "match": proto_ok and real_ok,
        }
    return checks, parity


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--slice", default="03.1")
    parser.add_argument("--evidence-dir")
    args = parser.parse_args()

    slice_id = args.slice
    evidence = Path(args.evidence_dir) if args.evidence_dir else ROOT / "evidence" / f"REQ-V2-{slice_id}"
    (evidence / "logs").mkdir(parents=True, exist_ok=True)
    (evidence / "screenshots").mkdir(parents=True, exist_ok=True)
    baseline = json.loads(BASELINE.read_text(encoding="utf-8"))["tasks"][slice_id]
    global BASELINE_ANCHORS
    BASELINE_ANCHORS = {slice_id: baseline["anchors"]}
    runner = harness.Runner()
    simple_args = argparse.Namespace(axctl=None)
    axctl, axctl_source = harness.prepare_axctl(runner, simple_args, evidence)
    key_src = evidence / "tools" / "keyctl.swift"
    keyctl = evidence / "tools" / "keyctl"
    key_src.write_text(m0_smoke.KEYCTL_SWIFT, encoding="utf-8")
    if not keyctl.is_file():
        compiled = run(runner, ["swiftc", "-O", str(key_src), "-o", str(keyctl)])
        if compiled.returncode != 0:
            raise RuntimeError(f"keyctl compile failed: {compiled.stderr[-500:]}")
    binary = harness.binary_path("/Users/xuesh/.maestro/cargo-target")
    if not binary.is_file():
        raise SystemExit(f"release client missing: {binary}")

    fixture = seed_standard_team() if slice_id in ("03.4", "04.3", "04.5", "05.1", "05.2", "05.3", "05.4") else None
    cli_context = prototype_cli_fixture() if slice_id in ("03.5", "04.4", "04.5", "05.1", "05.4") else no_fixture()
    pack_stashed = False
    clear_stale_daemon_publication()
    cli_fixture = None
    with builtin_ui_only() as pack_stashed, cli_context as cli_fixture:
        process = runner.popen(
            [str(binary)],
            cwd=str(ROOT),
            stdout_path=str(evidence / "logs" / "client-stdout.log"),
            stderr_path=str(evidence / "logs" / "client-stderr.log"),
        )
        _active_process.clear()
        _active_process.append(process)
        try:
            session = GuiSession(runner, axctl, keyctl, process.pid, evidence)
            for _ in range(60):
                if "AXWindow" in session.refresh() and "Maestro Daemon · 已连接" in session.dump:
                    break
                time.sleep(0.5)
            if "AXWindow" not in session.dump:
                raise RuntimeError("real client AXWindow never appeared")
            run_gui_scenario(session, slice_id, binary, runner, evidence)
            (evidence / "logs" / f"axdump-{slice_id}.txt").write_text(session.dump, encoding="utf-8")
            for phase_name, phase_text in session.phase_dumps.items():
                (evidence / "logs" / f"axdump-{slice_id}-{phase_name}.txt").write_text(
                    phase_text, encoding="utf-8"
                )
        finally:
            harness.cleanup_process(runner, process, binary)

    proto = prototype_check(runner, slice_id, evidence)
    checks, parity = compute_parity(
        slice_id, proto.get("dom", {}), session.dump, session.steps,
        session.flow_dumps, session.switch_dump, session.reloaded_dump,
        session.phase_dumps,
    )
    parity_keys = (
        "launch_stripe", "launch_checks_label", "launch_btn",
        "check_names", "draft_title", "draft_acceptance",
    )
    if slice_id == "03.2":
        parity_keys += ("flows", "flow_switch")
    if slice_id == "03.3":
        parity_keys += ("acceptance_edits",)
    if slice_id == "03.4":
        parity_keys += ("crew_mapping",)
    if slice_id == "03.5":
        parity_keys += ("tool_resolution",)
    if slice_id == "04.1":
        parity_keys += ("goal_gate",)
    if slice_id == "04.2":
        parity_keys += ("route_gate",)
    if slice_id == "04.3":
        parity_keys += ("crew_gate",)
    if slice_id == "04.4":
        parity_keys += ("env_gate",)
    if slice_id == "04.5":
        parity_keys += ("four_gate",)
    if slice_id == "05.1":
        parity_keys += ("red_paths",)
    if slice_id == "05.2":
        parity_keys += ("crew_single_gap",)
    if slice_id == "05.3":
        parity_keys += ("crew_pressure",)
    if slice_id == "05.4":
        parity_keys += ("env_zero",)
    if slice_id == "07.1":
        parity_keys += ("receipt_snapshot",)
    if slice_id == "07.2":
        parity_keys += ("launch_strip",)
    if slice_id == "08.1":
        parity_keys += ("withdraw_window",)
    if slice_id == "08.2":
        parity_keys += ("withdraw_expired",)
    if slice_id == "09.1":
        parity_keys += ("metrics_bar",)
    if slice_id == "09.2":
        parity_keys += ("metrics_frozen",)
    if slice_id == "24.1":
        parity_keys = ("dialog_keyboard",)
    if slice_id == "24.2":
        parity_keys = ("dialog_regression",)
    all_pass = (
        all(step["verdict"] == "PASS" for step in session.steps)
        and all(c["status"] == "PASS" for c in checks)
        and proto["status"] == "PASS"
        and all(parity[k]["match"] for k in parity_keys)
    )
    if slice_id in ("24.1", "24.2"):
        # The dialog slices do not exercise the launch-page defaults; keep the
        # evidence parity block limited to the keys this slice actually judges.
        for unexercised in (
            "launch_stripe", "launch_checks_label", "launch_btn", "check_names",
            "draft_title", "draft_acceptance", "dynamic_check_details",
        ):
            parity.pop(unexercised, None)
    diff_lines = [
        f"# Prototype interaction parity · REQ-V2-{slice_id}",
        "",
        f"- ts: {stamp()}",
        f"- baseline task: {slice_id}",
        f"- prototype status: {proto['status']}",
        f"- built-in UI forced (stale pack stashed): {pack_stashed}",
        f"- real client steps: {len(session.steps)} / PASS {sum(s['verdict'] == 'PASS' for s in session.steps)}",
        "",
        "| Anchor | Status | AX readback |",
        "|---|---|---|",
    ]
    diff_lines += [f"| `{c['anchor']}` | {c['status']} | `{c['readback']}` |" for c in checks]
    diff_lines += ["", "## Parity detail", "", "```json",
                   json.dumps(parity, ensure_ascii=False, indent=2), "```"]
    diff_lines += ["", "## Prototype DOM", "", "```json",
                   json.dumps(proto.get("dom", {}), ensure_ascii=False, indent=2), "```"]
    (evidence / "prototype-diff.md").write_text("\n".join(diff_lines) + "\n", encoding="utf-8")

    report = {
        "evidence": evidence_fields(),
        "slice": slice_id,
        "binary": str(binary),
        "axctl_source": axctl_source,
        "builtin_ui_only": pack_stashed,
        "fixture": fixture,
        "cli_fixture": cli_fixture,
        "steps": session.steps,
        "prototype": proto,
        "anchors": checks,
        "parity": parity,
        "verdict": "PASS" if all_pass else "FAIL",
    }
    (evidence / "report.json").write_text(json.dumps(report, ensure_ascii=False, indent=2), encoding="utf-8")
    gate = {
        "evidence": evidence_fields(),
        "scenario": f"V2-{slice_id}-gui-parity",
        "verdict": "PASS" if all_pass else "FAIL",
        "steps": {s["action"] + ":" + s.get("target", ""): s["verdict"] for s in session.steps},
        "prototype_diff": str((evidence / "prototype-diff.md").relative_to(ROOT)),
    }
    (evidence / "gate.json").write_text(json.dumps(gate, ensure_ascii=False, indent=2), encoding="utf-8")
    print(json.dumps({"verdict": report["verdict"], "steps": len(session.steps), "prototype": proto["status"]}, ensure_ascii=False))
    return 0 if all_pass else 1


if __name__ == "__main__":
    sys.exit(main())
