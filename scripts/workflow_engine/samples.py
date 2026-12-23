"""Sample item packages for tests and demos of the built-in workflow engine.

``build_a_flow_item(root)`` produces a complete, gate-passing A (requirement
driven) item package that also passes all 20 preflight self-checks.  Tests mutate
copies of this package to exercise failures, vetoes and preflight violations.
"""
from __future__ import annotations

import datetime as dt
from pathlib import Path
from typing import Any

import yaml

from . import engine
from .context import parse_ts


def _yaml_text(payload: dict[str, Any]) -> str:
    return yaml.safe_dump(payload, sort_keys=False, allow_unicode=True)


def write_yaml(item_dir: Path, rel: str, payload: dict[str, Any]) -> Path:
    if rel.endswith(".md"):
        return write_md(item_dir, rel, payload, "")
    path = item_dir / rel
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(_yaml_text(payload), encoding="utf-8", newline="\n")
    return path


def write_md(item_dir: Path, rel: str, front: dict[str, Any], body: str = "") -> Path:
    path = item_dir / rel
    path.parent.mkdir(parents=True, exist_ok=True)
    text = "---\n" + _yaml_text(front) + "---\n"
    if body:
        text += "\n" + body.rstrip() + "\n"
    path.write_text(text, encoding="utf-8", newline="\n")
    return path


def write_raw(item_dir: Path, rel: str, text: str) -> Path:
    path = item_dir / rel
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8", newline="\n")
    return path


def write_meta(item_dir: Path, mapping: dict[str, dict[str, Any]]) -> None:
    path = item_dir / "process" / "evidence-meta.yaml"
    existing: dict[str, Any] = {}
    if path.is_file():
        loaded = yaml.safe_load(path.read_text(encoding="utf-8"))
        if isinstance(loaded, dict):
            existing = loaded
    existing.update(mapping)
    write_yaml(item_dir, "process/evidence-meta.yaml", existing)


def t18(ts: str = "2026-12-22T02:00:00Z", version: str = "2.0", producer: str = "qa-bot") -> dict[str, str]:
    return {"ts": ts, "version": version, "producer": producer}


def default_approvals(ts: str = "2026-12-22T15:00:00Z") -> list[dict[str, Any]]:
    return [
        {"role": "product", "name": "张产品", "ts": ts, "decision": "approved"},
        {"role": "qa", "name": "李测试", "ts": ts, "decision": "approved"},
        {"role": "engineering", "name": "王研发", "ts": ts, "decision": "approved"},
    ]


def write_capabilities(item_dir: Path, values: dict[str, bool] | None = None) -> None:
    keys = (
        "branch_protection",
        "ci_pipeline",
        "env_matrix",
        "test_data",
        "gray_release",
        "monitoring",
        "artifact_version",
    )
    payload: dict[str, Any] = {}
    for key in keys:
        enabled = True if values is None else bool(values.get(key, True))
        payload[key] = {"enabled": enabled, "evidence": f"process/capabilities.yaml#{key}"}
    write_yaml(item_dir, "process/capabilities.yaml", payload)


def build_a_flow_item(
    root: Path | str,
    *,
    approvals: list[dict[str, Any]] | None = None,
    base_ts: dt.datetime | None = None,
    with_gates: bool = True,
) -> Path:
    """Create a complete A-flow item package under ``root`` and return its path."""
    item_dir = Path(root)
    item_dir.mkdir(parents=True, exist_ok=True)
    base = base_ts or dt.datetime(2026, 12, 22, 2, 0, tzinfo=dt.timezone.utc)
    stamp = engine.iso_ts(base)
    ts = t18(stamp)

    write_yaml(
        item_dir,
        "item.yaml",
        {
            "id": "wi-sample-a",
            "title": "示例需求：订单导出",
            "workflow_key": "a_requirement_driven",
            "status": "done",
            "level": "L2",
            "owner": {"human": "owner@example.com"},
            "data_change": True,
            "sensitivity": {"funds": False, "permission": False, "data": False},
            "tested_commit": "abc123",
            "head_commit": "abc123",
            "gate_options": {},
            "manual_confirmations": {
                "SC-13": {"confirmed_by": "owner@example.com", "ts": stamp, "note": "交付内容与业务目标一致"}
            },
            "created_at": stamp,
        },
    )
    write_capabilities(item_dir)
    write_raw(item_dir, "process/handbook.version", "2.0\n")
    write_yaml(
        item_dir,
        "process/changes.yaml",
        {"files": ["src/export.rs", "src/api.rs"], "ts": stamp, "version": "2.0", "producer": "dev"},
    )
    write_yaml(
        item_dir,
        "process/commits.yaml",
        {
            "head": "abc123",
            "tested_commit": "abc123",
            "files": ["src/export.rs", "src/api.rs"],
            "ts": stamp,
            "version": "2.0",
            "producer": "dev",
        },
    )
    write_yaml(item_dir, "process/backup.yaml", {"backup_point": "bk-001", **ts})
    write_yaml(item_dir, "process/restore-drill.yaml", {"drilled_at": stamp, "ok": True, **ts})

    # S1
    write_md(
        item_dir,
        "S1/req-card.md",
        {
            **ts,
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
    write_md(
        item_dir,
        "S2/prd.md",
        {
            **ts,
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
    write_md(
        item_dir,
        "S2/compliance.md",
        {**ts, "scope": "订单导出", "clauses": ["个人信息保护法 第 13 条"], "reviewer": "法务甲"},
        "## scope\n\n订单导出涉敏字段脱敏。\n",
    )

    # S3
    write_md(
        item_dir,
        "S3/design-review.md",
        {
            **ts,
            "decision": "approved",
            "test_strategy": "接口测试 + 边界 10 万行 + 权限越权用例",
            "risks": [{"risk": "大文件导出内存溢出", "owner": "架构师甲", "mitigation": "流式写出"}],
            "findings": [{"finding": "导出任务需限流", "decision": "accepted", "reason": "避免挤占在线流量"}],
        },
        "## decision\n\n评审通过。\n",
    )
    write_yaml(item_dir, "S3/contract.md", {"endpoints": ["POST /api/orders/export", "GET /api/orders/export/{id}"], **ts})

    # S4
    write_yaml(
        item_dir,
        "S4/plan.md",
        {
            "review_status": "approved",
            "idempotent": True,
            "audit": True,
            "buffer_days": 2,
            "dependencies": ["运营角色权限已上线"],
            **ts,
        },
    )
    write_md(
        item_dir,
        "S4/rollback.md",
        {
            "trigger": "导出错误率 > 1% 持续 5 分钟",
            "executor": "值班研发",
            "verification": "核查导出成功率恢复至 99.9% 且无积压任务",
            "verified": True,
            **ts,
        },
        "## trigger\n\n错误率超阈。\n\n## executor\n\n值班研发。\n\n## verification\n\n核查成功率。\n",
    )
    write_yaml(item_dir, "S4/capacity.md", {"estimate": "2 核 4G 实例，500 QPS、峰值导出 20 并发", **ts})

    # S5
    write_md(
        item_dir,
        "S5/self-test.md",
        {"passed": True, "code_review": "approved", "open_findings": 0, "ci_manual_record": "本地记录", **ts},
        "## self_test\n\n自测通过。\n",
    )
    write_yaml(item_dir, "S5/smoke.yaml", {"total": 12, "passed": 12, "pass_rate": 1.0, "ts": stamp, "version": "2.0", "producer": "qa-bot"})
    write_raw(item_dir, "S5/ci.log", "status: passed\ncommit: abc123\n")
    write_raw(item_dir, "S5/branch.txt", "protected: true\nbranch: main\n")
    write_raw(item_dir, "S5/migration.sql", "ALTER TABLE orders ADD COLUMN export_batch TEXT;\n")
    write_raw(item_dir, "S5/rollback.sh", "#!/bin/sh\nALTER TABLE orders DROP COLUMN export_batch;\n")
    write_meta(
        item_dir,
        {
            "S5/ci.log": ts,
            "S5/branch.txt": ts,
            "S5/migration.sql": ts,
            "S5/rollback.sh": ts,
        },
    )

    # S6
    write_md(item_dir, "S6/test-plan.md", {**ts, "scope": "订单导出全链路 + 权限 + 边界 10 万行"}, "## scope\n\n覆盖导出与权限。\n")
    write_md(
        item_dir,
        "S6/test-report.md",
        {
            **ts,
            "executed_rate": 1.0,
            "regression_coverage": 1.0,
            "performance_passed": True,
            "security_passed": True,
            "goal_result": "通过",
        },
        "## test_result\n\n全量通过。\n",
    )
    write_yaml(
        item_dir,
        "S6/defects.yaml",
        {
            "open_p0": 0,
            "open_p1": 0,
            "blocking_open": 0,
            "online_without_case": 0,
            "pre_release_closed": 3,
            "post_release_found": 0,
            **ts,
        },
    )
    write_yaml(
        item_dir,
        "S6/exec.yaml",
        {
            "total": 20,
            "passed": 20,
            "skipped": 0,
            "marked_pass_but_not_run": 0,
            "automation_coverage": 0.75,
            **ts,
        },
    )

    # S7
    write_md(
        item_dir,
        "S7/release.md",
        {
            **ts,
            "version": "1.2.0",
            "window": "周六 02:00-04:00",
            "gray_manual_record": "人工灰度记录：10% -> 50% -> 100%",
            "changelog_updated": True,
            "released_at": stamp,
        },
        "## release_notes\n\n新增订单导出。\n",
    )
    write_yaml(item_dir, "S7/monitoring.yaml", {"alerts": [{"name": "export_error_rate", "threshold": "1%"}], **ts})
    write_yaml(item_dir, "S7/gray.yaml", {"stages": [{"name": "canary", "percent": 10}], "auto_rollbacks": [], "observed_hours": 26, **ts})

    # S8 / S9 / archive
    write_md(item_dir, "S8/verify.md", {**ts, "passed": True, "metrics_ok": True, "docs_updated": True, "observed_hours": 26}, "## verify\n\n指标正常。\n")
    write_md(item_dir, "S9/retro.md", {**ts, "goal_result": "达标", "what_well": "评审充分", "what_bad": "联调偏晚", "actions": ["提前联调"]}, "## retro\n\n复盘完成。\n")
    write_yaml(item_dir, "S9/actions.yaml", {"items": [{"action": "提前联调", "owner": "研发甲", "due": "2026-12-30"}], **ts})
    write_yaml(item_dir, "archive-manifest.yaml", {"items": ["S1/req-card.md", "S7/release.md", "S8/verify.md"], **ts})
    write_yaml(item_dir, "evidence/release-evidence.yaml", {"summary": "发布与验收证据", **ts})

    if with_gates:
        base_gates = [e for e in engine.read_log(item_dir) if e.get("event") == "gate.evaluated"]
        if not base_gates:
            for idx, gate_id in enumerate(["G1", "G2", "G3", "G4", "G5", "G6", "G7", "G8"]):
                gate_now = base + dt.timedelta(hours=idx)
                engine.mark_stage_started(item_dir, f"S{idx + 1}", gate_id=gate_id, now=gate_now)
                gate_approvals = approvals if approvals is not None else default_approvals(engine.iso_ts(gate_now))
                result = engine.evaluate_gate(
                    item_dir,
                    gate_id,
                    approvals=gate_approvals if gate_id == "G6" else [],
                    now=gate_now,
                )
                if result["decision"] != "pass":
                    raise AssertionError(f"sample A item expected {gate_id} pass, got {result['decision']}: {result['checks']}")
    return item_dir


def parse_stamp(text: str) -> dt.datetime:
    stamp = parse_ts(text)
    assert stamp is not None
    return stamp
