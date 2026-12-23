"""Reusable item fixture builders for the built-in workflow demo script.

Extracted from the S3-A independent acceptance harness (verified baseline) so the
M4 demo can build valid A/B/C/D item packages without importing test-only code.
"""
from __future__ import annotations

import copy
import datetime as dt
import subprocess
import sys
from pathlib import Path
from typing import Any

import yaml

ROOT = Path(__file__).resolve().parents[2]
SCRIPTS = ROOT / "scripts"
if str(SCRIPTS) not in sys.path:
    sys.path.insert(0, str(SCRIPTS))

from workflow_engine import capabilities, case_baseline, documents, engine, metrics  # noqa: E402
from workflow_engine.asset import escalation_def, load_asset  # noqa: E402
from workflow_engine.context import has_vague_words, is_measurable, parse_ts  # noqa: E402
from workflow_engine.preflight_checks import run_preflight  # noqa: E402

PY = sys.executable
STAMP = "2026-12-22T02:00:00Z"
CSTAMP = "2026-12-21T10:00:00Z"
UTC = dt.timezone.utc
_DELETE = object()

def _dump(payload: dict[str, Any]) -> str:
    return yaml.safe_dump(payload, sort_keys=False, allow_unicode=True)


def w_yaml(base: Path, rel: str, payload: dict[str, Any]) -> Path:
    if rel.endswith(".md"):
        return w_md(base, rel, payload, "")
    path = base / rel
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(_dump(payload), encoding="utf-8", newline="\n")
    return path


def w_md(base: Path, rel: str, front: dict[str, Any], body: str = "") -> Path:
    path = base / rel
    path.parent.mkdir(parents=True, exist_ok=True)
    text = "---\n" + _dump(front) + "---\n"
    if body:
        text += "\n" + body.rstrip() + "\n"
    path.write_text(text, encoding="utf-8", newline="\n")
    return path


def w_raw(base: Path, rel: str, text: str) -> Path:
    path = base / rel
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8", newline="\n")
    return path


def split_md(path: Path) -> tuple[dict[str, Any], str]:
    text = path.read_text(encoding="utf-8")
    lines = text.splitlines()
    if not lines or lines[0].strip() != "---":
        return {}, text
    end = next((idx for idx in range(1, len(lines)) if lines[idx].strip() == "---"), None)
    if end is None:
        return {}, text
    front = yaml.safe_load("\n".join(lines[1:end])) or {}
    body = "\n".join(lines[end + 1 :]).lstrip("\n")
    return (front if isinstance(front, dict) else {}), body


def patch_md(base: Path, rel: str, *, updates: dict[str, Any] | None = None, remove: tuple[str, ...] | list[str] = ()) -> None:
    path = base / rel
    front, body = split_md(path)
    for key in remove:
        front.pop(key, None)
        body = "\n".join(line for line in body.splitlines() if key not in line)
    if updates:
        front.update(updates)
    w_md(base, rel, front, body)


def patch_yaml(base: Path, rel: str, updates: dict[str, Any] | None = None, *, remove: tuple[str, ...] = ()) -> None:
    path = base / rel
    doc = yaml.safe_load(path.read_text(encoding="utf-8")) or {}
    for key in remove:
        doc.pop(key, None)
    if updates:
        for key, value in updates.items():
            if value is _DELETE:
                doc.pop(key, None)
            else:
                doc[key] = value
    w_yaml(base, rel, doc)


def t18(ts: str = STAMP, version: str = "2.0", producer: str = "qa-bot") -> dict[str, str]:
    return {"ts": ts, "version": version, "producer": producer}


def approvals(ts: str = STAMP) -> list[dict[str, Any]]:
    return [
        {"role": "product", "name": "张产品", "ts": ts, "decision": "approved"},
        {"role": "qa", "name": "李测试", "ts": ts, "decision": "approved"},
        {"role": "engineering", "name": "王研发", "ts": ts, "decision": "approved"},
    ]


def _merge(base: dict[str, Any], updates: dict[str, Any] | None) -> dict[str, Any]:
    data = copy.deepcopy(base)
    for key, value in (updates or {}).items():
        if value is _DELETE:
            data.pop(key, None)
        else:
            data[key] = copy.deepcopy(value)
    return data


# --------------------------------------------------------------------------- #
# independent fixture builders
# --------------------------------------------------------------------------- #
def write_item(
    item: Path,
    *,
    wf: str,
    ts: str = STAMP,
    status: str = "in_progress",
    level: str = "L2",
    data_change: bool = True,
    sensitivity: dict[str, Any] | None = None,
    channel: str | None = None,
    gate_options: dict[str, Any] | None = None,
    extra: dict[str, Any] | None = None,
) -> None:
    doc: dict[str, Any] = {
        "id": f"wi-{item.name}",
        "title": "S3-A 验收事项",
        "workflow_key": wf,
        "status": status,
        "level": level,
        "owner": {"human": "owner@example.com"},
        "data_change": data_change,
        "sensitivity": sensitivity or {"funds": False, "permission": False, "data": False},
        "tested_commit": "abc123",
        "head_commit": "abc123",
        "gate_options": gate_options if gate_options is not None else {},
        "manual_confirmations": {
            "SC-13": {"confirmed_by": "owner@example.com", "ts": ts, "note": "交付内容与业务目标一致"}
        },
        "created_at": ts,
        "ts": ts,
        "version": "2.0",
        "producer": "pm",
    }
    if channel:
        doc["channel"] = channel
    if extra:
        doc.update(copy.deepcopy(extra))
    w_yaml(item, "item.yaml", doc)


def write_common_docs(item: Path, *, ts: str = STAMP) -> None:
    meta = t18(ts)
    caps = {
        key: {"enabled": True, "evidence": f"process/capabilities.yaml#{key}"}
        for key in (
            "branch_protection",
            "ci_pipeline",
            "env_matrix",
            "test_data",
            "gray_release",
            "monitoring",
            "artifact_version",
        )
    }
    w_yaml(item, "process/capabilities.yaml", caps)
    w_raw(item, "process/handbook.version", "2.0\n")
    w_yaml(
        item,
        "process/changes.yaml",
        {"files": ["src/export.rs", "src/api.rs"], "ts": ts, "version": "2.0", "producer": "dev"},
    )
    w_yaml(
        item,
        "process/commits.yaml",
        {
            "head": "abc123",
            "tested_commit": "abc123",
            "files": ["src/export.rs", "src/api.rs"],
            "ts": ts,
            "version": "2.0",
            "producer": "dev",
        },
    )
    w_yaml(item, "process/backup.yaml", {"backup_point": "bk-001", **meta})
    w_yaml(item, "process/restore-drill.yaml", {"drilled_at": ts, "ok": True, **meta})
    w_yaml(
        item,
        "process/evidence-meta.yaml",
        {
            "S5/ci.log": meta,
            "S5/branch.txt": meta,
            "S5/migration.sql": meta,
            "S5/rollback.sh": meta,
        },
    )

    # S1
    w_md(
        item,
        "S1/req-card.md",
        {
            **meta,
            "background": "运营需要导出订单数据用于对账",
            "target_user": "运营专员",
            "goal": "支持按时间范围导出订单 CSV",
            "success_metrics": "导出成功率 >= 99%，P95 响应 < 3s",
            "out_of_scope": "不支持自定义 SQL 导出",
            "acceptance": [
                "选择 7 天范围导出返回 200 且文件行数等于订单数",
                "单次导出超过 10 万行时返回 413 并提示缩小范围",
            ],
        },
        "## background\n\n运营对账场景。\n",
    )
    # S2
    w_md(
        item,
        "S2/prd.md",
        {
            **meta,
            "problem": "运营手工拼 SQL 对账效率低且易错",
            "stories": ["作为运营，我可以按时间范围导出订单 CSV"],
            "flow": "选择范围 -> 校验权限 -> 生成异步任务 -> 下载文件",
            "data": "订单表、导出任务表；字段矩阵见附录",
            "permissions": "仅运营角色可导出，需二次鉴权",
            "nonfunctional": "10 万行导出 P95 < 3s，失败可重试",
            "acceptance": ["导出接口返回 200 且文件行数等于订单数", "越权导出返回 403"],
            "tracking": "export_clicked / export_succeeded / export_failed 三个埋点",
            "core_hypothesis_verified": True,
        },
        "## field_matrix\n\n| 字段 | 类型 | 权限 |\n|---|---|---|\n| order_id | string | 运营 |\n",
    )
    w_md(
        item,
        "S2/compliance.md",
        {**meta, "scope": "订单导出", "clauses": ["个人信息保护法 第 13 条"], "reviewer": "法务甲"},
        "## scope\n\n订单导出涉敏字段脱敏。\n",
    )
    # S3
    w_md(
        item,
        "S3/design-review.md",
        {
            **meta,
            "decision": "approved",
            "test_strategy": "接口测试 + 边界 10 万行 + 权限越权用例",
            "risks": [{"risk": "大文件导出内存溢出", "owner": "架构师甲", "mitigation": "流式写出"}],
            "findings": [{"finding": "导出任务需限流", "decision": "accepted", "reason": "避免挤占在线流量"}],
        },
        "## decision\n\n评审通过。\n",
    )
    w_yaml(
        item,
        "S3/contract.md",
        {"endpoints": ["POST /api/orders/export", "GET /api/orders/export/{id}"], **meta},
    )
    # S4
    w_yaml(
        item,
        "S4/plan.md",
        {
            "review_status": "approved",
            "idempotent": True,
            "audit": True,
            "buffer_days": 2,
            "dependencies": ["运营角色权限已上线"],
            **meta,
        },
    )
    w_md(
        item,
        "S4/rollback.md",
        {
            "trigger": "导出错误率 > 1% 持续 5 分钟",
            "executor": "值班研发",
            "verification": "核查导出成功率恢复至 99.9% 且无积压任务",
            "verified": True,
            **meta,
        },
        "## trigger\n\n错误率超阈。\n\n## executor\n\n值班研发。\n\n## verification\n\n核查成功率。\n",
    )
    w_yaml(item, "S4/capacity.md", {"estimate": "2 核 4G 实例，500 QPS、峰值导出 20 并发", **meta})
    # S5
    w_md(
        item,
        "S5/self-test.md",
        {
            "passed": True,
            "code_review": "approved",
            "open_findings": 0,
            "ci_manual_record": "本地记录",
            "branch_manual_record": "人工核对：main 分支保护已核对",
            **meta,
        },
        "## self_test\n\n自测通过。\n",
    )
    w_yaml(item, "S5/smoke.yaml", {"total": 12, "passed": 12, "pass_rate": 1.0, **meta})
    w_raw(item, "S5/ci.log", "status: passed\ncommit: abc123\n")
    w_raw(item, "S5/branch.txt", "protected: true\nbranch: main\n")
    w_raw(item, "S5/migration.sql", "ALTER TABLE orders ADD COLUMN export_batch TEXT;\n")
    w_raw(item, "S5/rollback.sh", "#!/bin/sh\nALTER TABLE orders DROP COLUMN export_batch;\n")
    # S6
    w_md(item, "S6/test-plan.md", {**meta, "scope": "订单导出全链路 + 权限 + 边界 10 万行"}, "## scope\n\n覆盖导出与权限。\n")
    w_md(
        item,
        "S6/test-report.md",
        {
            **meta,
            "executed_rate": 1.0,
            "regression_coverage": 1.0,
            "performance_passed": True,
            "security_passed": True,
            "goal_result": "通过",
        },
        "## test_result\n\n全量通过。\n",
    )
    w_yaml(
        item,
        "S6/defects.yaml",
        {
            "open_p0": 0,
            "open_p1": 0,
            "blocking_open": 0,
            "online_without_case": 0,
            "pre_release_closed": 3,
            "post_release_found": 0,
            **meta,
        },
    )
    w_yaml(
        item,
        "S6/exec.yaml",
        {
            "total": 20,
            "passed": 20,
            "pass_rate": 1.0,
            "skipped": 0,
            "marked_pass_but_not_run": 0,
            "automation_coverage": 0.75,
            **meta,
        },
    )
    # S7
    w_md(
        item,
        "S7/release.md",
        {
            **meta,
            "release_version": "1.2.0",
            "window": "周六 02:00-04:00",
            "gray_manual_record": "人工灰度记录：10% -> 50% -> 100%",
            "changelog_updated": True,
            "released_at": ts,
        },
        "## release_notes\n\n新增订单导出。\n",
    )
    w_yaml(item, "S7/monitoring.yaml", {"alerts": [{"name": "export_error_rate", "threshold": "1%"}], **meta})
    w_yaml(
        item,
        "S7/gray.yaml",
        {"stages": [{"name": "canary", "percent": 10}], "auto_rollbacks": [], "observed_hours": 26, **meta},
    )
    # S8 / S9 / archive / evidence
    w_md(item, "S8/verify.md", {"passed": True, "metrics_ok": True, "docs_updated": True, "observed_hours": 26, **meta}, "## verify\n\n指标正常。\n")
    w_md(
        item,
        "S9/retro.md",
        {**meta, "goal_result": "达标", "what_well": "评审充分", "what_bad": "联调偏晚", "actions": ["提前联调"]},
        "## retro\n\n复盘完成。\n",
    )
    w_yaml(item, "S9/actions.yaml", {"items": [{"action": "提前联调", "owner": "研发甲", "due": "2026-12-30"}], **meta})
    w_yaml(item, "archive-manifest.yaml", {"items": ["S1/req-card.md", "S7/release.md", "S8/verify.md"], **meta})
    w_yaml(item, "evidence/release-evidence.yaml", {"summary": "发布与验收证据", **meta})


def write_a_docs(item: Path, *, ts: str = STAMP, item_extra: dict[str, Any] | None = None, **item_fields: Any) -> Path:
    item.mkdir(parents=True, exist_ok=True)
    write_item(item, wf="a_requirement_driven", ts=ts, extra=item_extra, **item_fields)
    write_common_docs(item, ts=ts)
    return item


def case_entry(case_id: str, kind: str, assertion: str = "导出接口返回 200 且文件行数等于 3") -> dict[str, Any]:
    return {
        "id": case_id,
        "kind": kind,
        "given": "已登录运营账号",
        "when": f"执行 {case_id}",
        "then": assertion,
        "assertion": assertion,
    }


def default_cases() -> list[dict[str, Any]]:
    return [
        case_entry("C-01", "happy"),
        case_entry("C-02", "boundary"),
        case_entry("C-03", "error", "越权导出返回 403"),
        case_entry("C-04", "permission", "非运营角色导出返回 403"),
    ]


def write_b_docs(
    item: Path,
    *,
    cases: list[dict[str, Any]] | None = None,
    cases_doc_extra: dict[str, Any] | None = None,
    exec_doc: dict[str, Any] | None = None,
    smoke: dict[str, Any] | None = None,
    gate_options: dict[str, Any] | None = None,
    item_extra: dict[str, Any] | None = None,
    migration_text: Any = "default",
    rollback_text: Any = "default",
    ts: str = STAMP,
) -> Path:
    item.mkdir(parents=True, exist_ok=True)
    if gate_options is None:
        gate_options = {"G3": {"skipped": True}, "G5": {"skipped": True}}
    write_item(item, wf="b_case_driven", ts=ts, gate_options=gate_options, extra=item_extra)
    write_common_docs(item, ts=ts)
    case_list = copy.deepcopy(cases if cases is not None else default_cases())
    cases_doc = {
        "version": "v1",
        "locked_version": "v1",
        "frozen": True,
        "deleted_for_pass": False,
        "cases": case_list,
        **t18(ts, version="v1"),
    }
    if cases_doc_extra:
        cases_doc.update(copy.deepcopy(cases_doc_extra))
    w_yaml(item, "S2/cases.yaml", cases_doc)
    exec_yaml: dict[str, Any] = {
        "total": len(case_list),
        "passed": len(case_list),
        "pass_rate": 1.0,
        "skipped": 0,
        "marked_pass_but_not_run": 0,
        "automation_coverage": 0.75,
        **t18(ts),
    }
    if exec_doc:
        exec_yaml.update(copy.deepcopy(exec_doc))
    w_yaml(item, "S6/exec.yaml", exec_yaml)
    if smoke is not None:
        w_yaml(item, "S5/smoke.yaml", smoke)
    for rel, payload in (("S5/migration.sql", migration_text), ("S5/rollback.sh", rollback_text)):
        if payload == "default":
            continue
        if payload is None:
            path = item / rel
            if path.is_file():
                path.unlink()
        else:
            w_raw(item, rel, str(payload))
    return item


def write_c_docs(
    item: Path,
    *,
    incident: dict[str, Any] | None = None,
    fix: dict[str, Any] | None = None,
    rca: dict[str, Any] | None = None,
    skip_rca: bool = False,
    item_extra: dict[str, Any] | None = None,
    ts: str = CSTAMP,
) -> Path:
    item.mkdir(parents=True, exist_ok=True)
    write_item(item, wf="c_incident_driven", ts=ts, level="L1", data_change=False, extra=item_extra)
    write_common_docs(item, ts=ts)
    incident_doc = _merge(
        {
            "grade": "P1",
            "impact": {"users": 10, "funds": 0, "data": 0, "duration": 30},
            "mitigation_verified": True,
            "reviewers": [{"name": "alice"}, {"name": "bob"}],
            "submitter": "carol",
            "notified_at": "2026-12-21T10:20:00Z",
            "incident_at": ts,
            "closed": False,
            "recovery_announced": False,
            "repeat_within_30d": False,
            **t18(ts),
        },
        incident,
    )
    w_yaml(item, "C/incident.yaml", incident_doc)
    fix_doc = _merge(
        {
            "repro_passed": True,
            "impact_regression_covered": True,
            "observed_minutes": 60,
            **t18(ts),
        },
        fix,
    )
    w_md(item, "C/fix-report.md", fix_doc, "## repro\n\n复现通过。\n")
    rca_doc = _merge(
        {
            "timeline": [
                {"at": "2026-12-21T10:00:00Z", "event": "告警触发"},
                {"at": "2026-12-21T10:05:00Z", "event": "定位慢查询"},
                {"at": "2026-12-21T10:12:00Z", "event": "止血限流"},
                {"at": "2026-12-21T10:20:00Z", "event": "恢复确认"},
                {"at": "2026-12-21T11:00:00Z", "event": "修复上线"},
            ],
            "root_cause": {"type": "system", "summary": "缺少回归门禁"},
            "systemic_cause": "缺少回归门禁",
            "root_cause_layers": ["直接原因：索引缺失", "流程原因：评审遗漏", "机制原因：缺少门禁"],
            "actions": [
                {"kind": "monitoring", "owner": "运维甲", "due": "2026-12-30", "verify": "告警演练"},
                {"kind": "test_case", "owner": "测试乙", "due": "2026-12-31", "verify": "回归用例通过"},
                {"kind": "process", "owner": "研发丙", "due": "2027-01-05", "verify": "流程评审记录"},
            ],
            "process_changed": True,
            **t18(ts),
        },
        rca,
    )
    if not skip_rca:
        w_md(item, "C/rca.md", rca_doc, "## timeline\n\n见 front matter。\n")
    w_md(item, "S7/hotfix.md", {"summary": "紧急热修记录", **t18(ts)}, "## hotfix\n\n热修已记录。\n")
    return item


def default_clauses(ts: str = STAMP) -> dict[str, Any]:
    return {
        "clauses": [
            {
                "id": "CL-1",
                "kind": "must",
                "mapped_to": "D/evidence/files/e1.yaml",
                "risk_if_not": "监管处罚",
                "owner": "合规甲",
                "window": "上线前",
                "evidence": "D/evidence/files/e1.yaml",
            },
            {
                "id": "CL-2",
                "kind": "should",
                "mapped_to": "D/evidence/files/e2.yaml",
                "risk_if_not": "审计不符",
                "owner": "合规乙",
                "window": "季度",
                "evidence": "D/evidence/files/e2.yaml",
            },
            {
                "id": "CL-3",
                "kind": "optional",
                "mapped_to": "S9/retro.md",
                "risk_if_not": "无",
                "owner": "合规丙",
                "window": "年度",
                "evidence": "D/evidence/files/e2.yaml",
            },
        ],
        "out_of_scope": [],
        "out_of_scope_signed": True,
        **t18(ts),
    }


def default_evidence_index(ts: str = STAMP) -> dict[str, Any]:
    return {
        "items": [
            {"id": "E1", "file": "D/evidence/files/e1.yaml", "reviewer": "alice", "producer": "bob"},
            {"id": "E2", "file": "D/evidence/files/e2.yaml", "reviewer": "carol", "producer": "dave"},
        ],
        **t18(ts),
    }


def default_ledger(ts: str = STAMP) -> dict[str, Any]:
    return {"entries": [{"id": "L1", "owner": "合规甲", "next_review_date": "2027-12-31"}], **t18(ts)}


def write_d_docs(
    item: Path,
    *,
    clauses: dict[str, Any] | None = None,
    evidence_index: dict[str, Any] | None = None,
    ledger: dict[str, Any] | None = None,
    evidence_files: dict[str, dict[str, Any]] | None = None,
    item_extra: dict[str, Any] | None = None,
    ts: str = STAMP,
) -> Path:
    item.mkdir(parents=True, exist_ok=True)
    write_item(item, wf="d_compliance_debt_driven", ts=ts, level="L1", data_change=False, extra=item_extra)
    write_common_docs(item, ts=ts)
    clause_doc = {**default_clauses(ts), **(clauses or {})}
    w_yaml(item, "D/clauses.yaml", clause_doc)
    files = (
        evidence_files
        if evidence_files is not None
        else {
            "D/evidence/files/e1.yaml": {"note": "证据一", **t18(ts)},
            "D/evidence/files/e2.yaml": {"note": "证据二", **t18(ts)},
        }
    )
    for rel, payload in files.items():
        w_yaml(item, rel, payload)
    index_doc = {**default_evidence_index(ts), **(evidence_index or {})}
    w_yaml(item, "D/evidence/index.yaml", index_doc)
    ledger_doc = {**default_ledger(ts), **(ledger or {})}
    w_yaml(item, "D/ledger.yaml", ledger_doc)
    return item



def a_flow_run(item: Path, base: dt.datetime) -> dict[str, dict[str, Any]]:
    seq = ["G1", "G2", "G3", "G4", "G5", "G6", "G7", "G8"]
    out: dict[str, dict[str, Any]] = {}
    for idx, gate_id in enumerate(seq):
        now = base + dt.timedelta(hours=idx + 1)
        engine.mark_stage_started(item, f"S{idx + 1}", gate_id=gate_id, now=now - dt.timedelta(minutes=15))
        appro = approvals(engine.iso_ts(now)) if gate_id == "G6" else []
        out[gate_id] = engine.evaluate_gate(item, gate_id, approvals=appro, now=now)
    return out


def b_flow_run(item: Path, base: dt.datetime) -> dict[str, dict[str, Any]]:
    seq = ["G1", "G2c", "G3", "G4", "G5", "G6c", "G7", "G8"]
    out: dict[str, dict[str, Any]] = {}
    for idx, gate_id in enumerate(seq):
        now = base + dt.timedelta(hours=idx + 1)
        if gate_id not in ("G3", "G5"):
            engine.mark_stage_started(item, f"S{idx + 1}", gate_id=gate_id, now=now - dt.timedelta(minutes=15))
        out[gate_id] = engine.evaluate_gate(item, gate_id, approvals=[], now=now)
    return out


def c_flow_run(item: Path, base: dt.datetime) -> dict[str, dict[str, Any]]:
    seq = ["I1", "I2", "I3"]
    out: dict[str, dict[str, Any]] = {}
    for idx, gate_id in enumerate(seq):
        now = base + dt.timedelta(hours=idx + 1)
        engine.mark_stage_started(item, gate_id, gate_id=gate_id, now=now - dt.timedelta(minutes=15))
        out[gate_id] = engine.evaluate_gate(item, gate_id, approvals=[], now=now)
    return out


def d_flow_run(item: Path, base: dt.datetime) -> dict[str, dict[str, Any]]:
    seq = ["G1d", "G4", "G6", "G7", "E1"]
    out: dict[str, dict[str, Any]] = {}
    for idx, gate_id in enumerate(seq):
        now = base + dt.timedelta(hours=idx + 1)
        engine.mark_stage_started(item, gate_id, gate_id=gate_id, now=now - dt.timedelta(minutes=15))
        appro = approvals(engine.iso_ts(now)) if gate_id == "G6" else []
        out[gate_id] = engine.evaluate_gate(item, gate_id, approvals=appro, now=now)
    return out

