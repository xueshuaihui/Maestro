"""Twenty delivery self-checks (handbook SC-01..SC-20).

S3-I automates every scriptable item (SC-01..SC-12, SC-15..SC-20); SC-13 stays a
human confirmation (recorded in ``item.yaml`` under ``manual_confirmations.SC-13``
with ``confirmed_by`` + ``ts``); SC-14 is a script check cross-checked against the
commit manifest (``process/changes.yaml`` vs ``process/commits.yaml``).

The runner never mutates the item.  ``preflight.py`` maps a failing self-check to
a non-zero exit code and names the SC id in the output so an injected violation
can be traced back to its rule.
"""
from __future__ import annotations

import datetime as dt
from pathlib import Path
from typing import Any

from . import capabilities, documents
from . import metrics as metrics_mod
from .asset import WORKFLOW_GATES, checks_by_id, gate_skippable, load_asset, self_check_defs
from .context import parse_ts
from .engine import is_evidence_path, read_gate_record, read_log

REQUIRED_ITEM_FIELDS = ("id", "title", "workflow_key", "status", "level", "owner")
HUMAN_APPROVAL_ROLES = ("product", "qa", "engineering")


def _item(item_dir: Path) -> dict[str, Any]:
    doc = documents.load_doc(item_dir, "item.yaml")
    return doc if isinstance(doc, dict) else {}


def _filled(value: Any) -> bool:
    if value is None:
        return False
    if isinstance(value, str):
        return bool(value.strip())
    if isinstance(value, (list, tuple, dict, set)):
        return len(value) > 0
    return True


def _flow_gates(item: dict[str, Any]) -> list[str]:
    wf = str(item.get("workflow_key") or "")
    return list(WORKFLOW_GATES.get(wf, []))


def _gate_skipped(item: dict[str, Any], gate_id: str) -> bool:
    options = item.get("gate_options") if isinstance(item.get("gate_options"), dict) else {}
    entry = options.get(gate_id)
    if not (isinstance(entry, dict) and entry.get("skipped") is True):
        return False
    return gate_skippable(item.get("workflow_key"), gate_id)


def _flow_records(item_dir: Path, item: dict[str, Any]) -> dict[str, dict[str, Any]]:
    records: dict[str, dict[str, Any]] = {}
    for gate_id in _flow_gates(item):
        record = read_gate_record(item_dir, gate_id)
        if record is not None:
            records[gate_id] = record
    return records


# --------------------------------------------------------------------------- #
# individual checks
# --------------------------------------------------------------------------- #
def check_sc01(item_dir: Path) -> tuple[bool, str]:
    item = documents.load_doc(item_dir, "item.yaml")
    if not isinstance(item, dict):
        return False, "item.yaml 缺失或无法解析"
    missing = [field for field in REQUIRED_ITEM_FIELDS if not _filled(item.get(field))]
    if missing:
        return False, "item.yaml 缺少必填字段: " + ", ".join(missing)
    return True, "item.yaml 必填字段齐全"


def check_sc02(item_dir: Path) -> tuple[bool, str]:
    item = _item(item_dir)
    wf = str(item.get("workflow_key") or "")
    cards = [c for c in load_asset().get("stage_cards", []) if c.get("flow") == wf]
    if not cards:
        return False, f"未找到流程 {wf!r} 的阶段卡"
    missing: list[str] = []
    for card in cards:
        gate_id = card.get("gate_id")
        if gate_id and _gate_skipped(item, gate_id):
            continue
        for output in card.get("outputs") or []:
            rel = str(output)
            if "#" in rel or "<" in rel:
                continue
            if not documents.exists(item_dir, rel):
                missing.append(rel)
    if missing:
        return False, "缺少阶段产物: " + ", ".join(sorted(set(missing)))
    return True, f"{len(cards)} 张阶段卡产物齐全"


def _declared_evidence_for_flow(item: dict[str, Any]) -> set[str]:
    asset = load_asset()
    by_id = checks_by_id(asset)
    paths: set[str] = set()
    for gate_id in _flow_gates(item):
        if _gate_skipped(item, gate_id):
            continue
        gate = next((g for g in asset["gates"] if g["gate_id"] == gate_id), None)
        if not gate:
            continue
        for check_id in gate.get("checks", []):
            check = by_id.get(check_id, {})
            declared = str(check.get("evidence", "")).split("#", 1)[0]
            if declared and is_evidence_path(declared):
                paths.add(declared)
    return paths


def check_sc03(item_dir: Path) -> tuple[bool, str]:
    item = _item(item_dir)
    paths = _declared_evidence_for_flow(item)
    for record in _flow_records(item_dir, item).values():
        for check in record.get("checks") or []:
            if not isinstance(check, dict):
                continue
            for rel in check.get("accessed_evidence") or []:
                if is_evidence_path(str(rel)):
                    paths.add(str(rel))
    evidence_dir = item_dir / "evidence"
    if evidence_dir.is_dir():
        for path in evidence_dir.rglob("*"):
            if path.is_file():
                paths.add(path.relative_to(item_dir).as_posix())
    failures: list[str] = []
    for rel in sorted(paths):
        ok, missing, readable = documents.t18_check(item_dir, rel)
        if not ok:
            if not readable:
                failures.append(f"{rel}(不可打开)")
            else:
                failures.append(f"{rel}(缺 {','.join(missing)})")
    if failures:
        return False, "证据不满足 T18 三字段: " + "; ".join(failures)
    return True, f"{len(paths)} 份证据均含 ts/version/producer 且可打开"


def check_sc04(item_dir: Path) -> tuple[bool, str]:
    item = _item(item_dir)
    gates = _flow_gates(item)
    if not gates:
        return False, f"未知工作流 {item.get('workflow_key')!r}"
    missing: list[str] = []
    not_pass: list[str] = []
    records = _flow_records(item_dir, item)
    for gate_id in gates:
        if _gate_skipped(item, gate_id):
            continue
        record = records.get(gate_id)
        if record is None:
            missing.append(f"gates/{gate_id}.yaml")
            continue
        if record.get("decision") != "pass":
            not_pass.append(f"{gate_id}={record.get('decision')}")
    if missing:
        return False, "缺少门禁结论: " + ", ".join(missing)
    if not_pass:
        return False, "门禁结论非 pass: " + ", ".join(not_pass)
    return True, "适用门禁结论齐全且全部 pass"


def check_sc05(item_dir: Path) -> tuple[bool, str]:
    item = _item(item_dir)
    log = read_log(item_dir)
    problems: list[str] = []
    records = _flow_records(item_dir, item)
    for gate_id, record in records.items():
        expected = len([e for e in log if e.get("event") == "gate.evaluated" and e.get("gate_id") == gate_id])
        recorded = record.get("attempt")
        if not isinstance(recorded, int) or recorded != expected:
            problems.append(f"{gate_id}: gates attempt={recorded!r} vs log={expected}")
        for check in record.get("checks") or []:
            if not isinstance(check, dict):
                continue
            cid = check.get("id")
            fails = [
                e
                for e in log
                if e.get("event") == "check.failed" and e.get("gate_id") == gate_id and e.get("check_id") == cid
            ]
            if check.get("state") == "fail" and check.get("reason") != "blocked:H7":
                last = fails[-1] if fails else None
                if last is not None and last.get("attempt") != recorded:
                    problems.append(f"{cid}: check.failed attempt={last.get('attempt')!r} != {recorded}")
                streak = 0
                for entry in reversed([e for e in log if e.get("event") == "gate.evaluated" and e.get("gate_id") == gate_id]):
                    if (entry.get("check_states") or {}).get(cid) == "fail":
                        streak += 1
                    else:
                        break
                if last is not None and check.get("consecutive_fails") != streak:
                    problems.append(f"{cid}: consecutive_fails={check.get('consecutive_fails')!r} vs log={streak}")
    if problems:
        return False, "attempt 与 log.jsonl 不一致: " + "; ".join(problems)
    return True, "attempt 与 log.jsonl 一致"


def check_sc06(item_dir: Path) -> tuple[bool, str]:
    from .context import normalize_role

    item = _item(item_dir)
    records = _flow_records(item_dir, item)
    problems: list[str] = []
    for gate_id, record in records.items():
        human_checks = [
            c for c in record.get("checks") or [] if isinstance(c, dict) and c.get("automation") == "human"
        ]
        if not human_checks:
            continue
        approvals = [a for a in record.get("approvals") or [] if isinstance(a, dict)]
        roles = {normalize_role(a.get("role")) for a in approvals if _filled(a.get("role"))}
        missing_roles = [r for r in HUMAN_APPROVAL_ROLES if normalize_role(r) not in roles]
        if missing_roles:
            problems.append(f"{gate_id}: 缺角色 {','.join(missing_roles)}")
        for approval in approvals:
            if not _filled(approval.get("name")) or not _filled(approval.get("ts")):
                problems.append(f"{gate_id}: 人签 {approval.get('role')!r} 缺姓名或时间戳")
        for check in human_checks:
            if check.get("state") != "pass":
                problems.append(f"{gate_id}: {check.get('id')} 未通过({check.get('state')})")
    if problems:
        return False, "人签记录不完整: " + "; ".join(problems)
    return True, "人签记录含姓名、时间戳与完整角色"


def check_sc07(item_dir: Path) -> tuple[bool, str]:
    item = _item(item_dir)
    resolved = capabilities.resolve_level(item_dir)
    recorded = item.get("level")
    if recorded not in capabilities.LEVELS:
        return False, f"item.level={recorded!r} 非法"
    if capabilities.level_rank(recorded) > capabilities.level_rank(resolved["effective_cap"]):
        return (
            False,
            f"item.level={recorded} 高于上限 {resolved['effective_cap']}"
            f"（风险上限 {resolved['risk_cap']} / 能力上限 {resolved['capability_cap']}）",
        )
    return True, f"item.level={recorded} ≤ min(风险上限 {resolved['risk_cap']}, 能力上限 {resolved['capability_cap']})"


def check_sc08(item_dir: Path) -> tuple[bool, str]:
    defects = documents.load_doc(item_dir, "S6/defects.yaml")
    if not isinstance(defects, dict):
        defects = documents.load_doc(item_dir, "S6/test-report.md")
    if not isinstance(defects, dict):
        return False, "缺少缺陷数据（S6/defects.yaml 或 S6/test-report.md）"
    open_p0 = defects.get("open_p0")
    open_p1 = defects.get("open_p1")
    if not isinstance(open_p0, (int, float)) or not isinstance(open_p1, (int, float)):
        return False, "缺少 open_p0 / open_p1 统计"
    if open_p0 == 0 and open_p1 == 0:
        return True, "P0/P1 缺陷清零"
    accepted = defects.get("risk_accepted") is True or defects.get("accepted_risk") is True
    approver = defects.get("accepted_risk_approver") or defects.get("risk_accepted_by")
    if accepted and _filled(approver):
        return True, f"存在未关闭 P0/P1（{open_p0}/{open_p1}）但已接受风险（审批人 {approver}）"
    return False, f"P0/P1 缺陷未清零（open_p0={open_p0}, open_p1={open_p1}）且无接受风险记录"


def _escalation_docs(item_dir: Path) -> list[dict[str, Any]]:
    directory = item_dir / "escalations"
    if not directory.is_dir():
        return []
    docs: list[dict[str, Any]] = []
    for path in sorted(directory.glob("*.md")):
        text = path.read_text(encoding="utf-8")
        meta: dict[str, Any] = {}
        if text.startswith("---"):
            lines = text.splitlines()
            for idx in range(1, len(lines)):
                if lines[idx].strip() in ("---", "..."):
                    import yaml

                    loaded = yaml.safe_load("\n".join(lines[1:idx])) or {}
                    if isinstance(loaded, dict):
                        meta = loaded
                    break
        meta.setdefault("id", path.stem)
        docs.append(meta)
    return docs


def check_sc09(item_dir: Path) -> tuple[bool, str]:
    open_ids = [str(doc.get("id", "?")) for doc in _escalation_docs(item_dir) if doc.get("status") != "closed"]
    if open_ids:
        return False, "存在未闭合升级单: " + ", ".join(open_ids)
    return True, "无未闭合升级单"


def check_sc10(item_dir: Path) -> tuple[bool, str]:
    item = _item(item_dir)
    hits: list[str] = []
    for gate_id, record in _flow_records(item_dir, item).items():
        vetoes = record.get("vetoes") or []
        if record.get("decision") == "terminate" or vetoes:
            keys = [f"VETO-{gate_id}.{v.get('key')}" for v in vetoes if isinstance(v, dict)]
            hits.append(", ".join(keys) or f"{gate_id}=terminate")
    if hits:
        return False, "存在一票否决命中记录: " + "; ".join(hits)
    return True, "无一票否决命中记录"


def check_sc11(item_dir: Path) -> tuple[bool, str]:
    item = _item(item_dir)
    wf = str(item.get("workflow_key") or "")
    doc = documents.load_doc(item_dir, "S2/cases.yaml")
    if not isinstance(doc, dict):
        if wf == "b_case_driven":
            return False, "缺少 S2/cases.yaml"
        return True, "非 B 流程且无用例基线，N/A"
    frozen = doc.get("frozen")
    version = doc.get("version")
    locked = doc.get("locked_version")
    if frozen is not True:
        return False, "S2/cases.yaml 未冻结（frozen != true）"
    if not _filled(version) or not _filled(locked) or version != locked:
        return False, f"用例基线版本漂移（version={version!r}, locked_version={locked!r}）"
    return True, f"用例基线已冻结（version={version}）"


def check_sc12(item_dir: Path) -> tuple[bool, str]:
    snapshot = metrics_mod.compute_metrics(item_dir)
    missing = [metric_id for metric_id, payload in snapshot.items() if payload.get("value") is None]
    if missing:
        return False, "度量缺失或数据源不足: " + ", ".join(sorted(missing))
    return True, "8 项度量均已计算并写回"


def check_sc13(item_dir: Path) -> tuple[bool, str]:
    item = _item(item_dir)
    confirmations = item.get("manual_confirmations") if isinstance(item.get("manual_confirmations"), dict) else {}
    entry = confirmations.get("SC-13")
    if not isinstance(entry, dict):
        return False, "缺少 SC-13 人工确认记录（manual_confirmations.SC-13）"
    if not _filled(entry.get("confirmed_by")) or not _filled(entry.get("ts")):
        return False, "SC-13 人工确认缺少 confirmed_by 或 ts"
    return True, f"SC-13 已由 {entry.get('confirmed_by')} 于 {entry.get('ts')} 人工确认"


def check_sc14(item_dir: Path) -> tuple[bool, str]:
    changes = documents.load_doc(item_dir, "process/changes.yaml")
    commits = documents.load_doc(item_dir, "process/commits.yaml")
    if not isinstance(changes, dict) or not isinstance(commits, dict):
        return False, "缺少 process/changes.yaml 或 process/commits.yaml"
    change_files = changes.get("files")
    commit_files = commits.get("files")
    if not isinstance(change_files, list) or not isinstance(commit_files, list) or not change_files:
        return False, "变更文件清单为空或格式非法"
    if {str(x) for x in change_files} != {str(x) for x in commit_files}:
        return False, "变更文件与提交文件不一致"
    head = commits.get("head")
    tested = commits.get("tested_commit")
    if not _filled(head) or head != tested:
        return False, f"提交与测试版本不一致（head={head!r}, tested_commit={tested!r}）"
    item = _item(item_dir)
    if _filled(item.get("head_commit")) and _filled(item.get("tested_commit")):
        if item.get("head_commit") != item.get("tested_commit"):
            return False, "item.yaml 的 head_commit 与 tested_commit 不一致"
    return True, f"变更文件与提交/证据一致（{len(change_files)} 个文件，head={head}）"


def check_sc15(item_dir: Path) -> tuple[bool, str]:
    item = _item(item_dir)
    gates = _flow_gates(item)
    if not gates:
        return False, f"未知工作流 {item.get('workflow_key')!r}"
    asset = load_asset()
    gate_defs = {g["gate_id"]: g for g in asset["gates"]}
    wf = str(item.get("workflow_key") or "")
    problems: list[str] = []
    timestamps: list[tuple[str, dt.datetime | None]] = []
    for gate_id in gates:
        if _gate_skipped(item, gate_id):
            continue
        record = read_gate_record(item_dir, gate_id)
        if record is None:
            problems.append(f"缺少 {gate_id} 结论")
            continue
        if wf not in gate_defs.get(gate_id, {}).get("flows", []):
            problems.append(f"{gate_id} 不属于流程 {wf}")
        if record.get("gate_id") != gate_id:
            problems.append(f"gates/{gate_id}.yaml 内 gate_id={record.get('gate_id')!r}")
        timestamps.append((gate_id, parse_ts(record.get("ts"))))
    ordered = [(g, ts) for g, ts in timestamps if ts is not None]
    for idx in range(1, len(ordered)):
        if ordered[idx][1] < ordered[idx - 1][1]:
            problems.append(f"阶段顺序错位: {ordered[idx][0]} 早于 {ordered[idx - 1][0]}")
    if problems:
        return False, "; ".join(problems)
    return True, "阶段顺序与门禁序列一致"


def check_sc16(item_dir: Path) -> tuple[bool, str]:
    item = _item(item_dir)
    wf = str(item.get("workflow_key") or "")
    if wf not in ("a_requirement_driven", "b_case_driven"):
        return True, f"{wf} 无 S5 数据回滚脚本阶段，N/A"
    data_change = item.get("data_change") is True
    migration = item_dir / "S5" / "migration.sql"
    rollback = item_dir / "S5" / "rollback.sh"
    problems: list[str] = []
    if not (item_dir / "S4" / "rollback.md").is_file():
        problems.append("缺少 S4/rollback.md")
    if data_change:
        if not migration.is_file():
            problems.append("缺少 S5/migration.sql")
        if not rollback.is_file():
            problems.append("缺少 S5/rollback.sh")
    else:
        for label, path in (("S5/migration.sql", migration), ("S5/rollback.sh", rollback)):
            if not path.is_file():
                problems.append(f"缺少 {label}")
                continue
            text = path.read_text(encoding="utf-8", errors="replace")
            if "not_applicable" not in text:
                problems.append(f"{label} 未显式写 not_applicable")
            else:
                tail = text.split("not_applicable", 1)[1]
                if not (":" in tail or "=" in tail):
                    problems.append(f"{label} 的 not_applicable 缺少原因")
    if problems:
        return False, "; ".join(problems)
    return True, "回滚与数据回滚脚本齐全或已显式声明 not_applicable"


def check_sc17(item_dir: Path) -> tuple[bool, str]:
    item = _item(item_dir)
    wf = str(item.get("workflow_key") or "")
    if wf == "c_incident_driven":
        return True, "C 流程无发布监控阶段，N/A"
    doc = documents.load_doc(item_dir, "S7/monitoring.yaml")
    if not isinstance(doc, dict):
        return False, "缺少 S7/monitoring.yaml"
    if not _filled(doc.get("alerts")):
        return False, "S7/monitoring.yaml 缺少 alerts"
    return True, "监控与告警已配置"


def check_sc18(item_dir: Path) -> tuple[bool, str]:
    item = _item(item_dir)
    wf = str(item.get("workflow_key") or "")
    problems: list[str] = []
    release = documents.load_doc(item_dir, "S7/release.md")
    verify = documents.load_doc(item_dir, "S8/verify.md")
    if not isinstance(release, dict) or release.get("changelog_updated") is not True:
        problems.append("S7/release.md changelog_updated != true")
    if not isinstance(verify, dict) or verify.get("docs_updated") is not True:
        problems.append("S8/verify.md docs_updated != true")
    if wf == "d_compliance_debt_driven" or (item_dir / "D" / "clauses.yaml").is_file():
        ledger = documents.load_doc(item_dir, "D/ledger.yaml")
        if not isinstance(ledger, dict) or not _filled(ledger.get("entries")):
            problems.append("D/ledger.yaml 台账为空或缺失")
    if problems:
        return False, "; ".join(problems)
    return True, "文档、CHANGELOG 与台账已更新"


def check_sc19(item_dir: Path) -> tuple[bool, str]:
    item = _item(item_dir)
    wf = str(item.get("workflow_key") or "")
    problems: list[str] = []
    manifest = documents.load_doc(item_dir, "archive-manifest.yaml")
    if not isinstance(manifest, dict) or not _filled(manifest.get("items")):
        problems.append("archive-manifest.yaml 缺少 items")
    if wf == "d_compliance_debt_driven":
        index = documents.load_doc(item_dir, "D/evidence/index.yaml")
        if not isinstance(index, dict) or not _filled(index.get("items")):
            problems.append("D/evidence/index.yaml 缺失或为空")
        clauses = documents.load_doc(item_dir, "D/clauses.yaml")
        if isinstance(clauses, dict):
            for clause in clauses.get("clauses") or []:
                if isinstance(clause, dict):
                    mapped = clause.get("evidence") or clause.get("evidence_ref") or clause.get("evidence_mapping")
                    if not _filled(mapped):
                        problems.append(f"条款 {clause.get('id', '?')} 缺少证据映射")
    else:
        evidence_dir = item_dir / "evidence"
        if not evidence_dir.is_dir() or not any(p.is_file() for p in evidence_dir.rglob("*")):
            problems.append("evidence/ 目录为空")
    if problems:
        return False, "; ".join(problems)
    return True, "归档清单与证据索引完整"


def check_sc20(item_dir: Path) -> tuple[bool, str]:
    item = _item(item_dir)
    path = item_dir / "process" / "handbook.version"
    if not path.is_file():
        return False, "缺少 process/handbook.version"
    version = path.read_text(encoding="utf-8").strip()
    if not version:
        return False, "process/handbook.version 为空"
    asset_version = str(load_asset().get("handbook", {}).get("version", ""))
    if asset_version and version != asset_version:
        return False, f"process/handbook.version={version} 与资产手册版本 {asset_version} 不一致"
    problems: list[str] = []
    for gate_id, record in _flow_records(item_dir, item).items():
        if record.get("version") != version:
            problems.append(f"{gate_id} 判定依据版本={record.get('version')!r} != {version}")
    if problems:
        return False, "; ".join(problems)
    return True, f"手册版本 {version} 与全部判定依据一致"


CHECK_FUNCS = {
    "SC-01": check_sc01,
    "SC-02": check_sc02,
    "SC-03": check_sc03,
    "SC-04": check_sc04,
    "SC-05": check_sc05,
    "SC-06": check_sc06,
    "SC-07": check_sc07,
    "SC-08": check_sc08,
    "SC-09": check_sc09,
    "SC-10": check_sc10,
    "SC-11": check_sc11,
    "SC-12": check_sc12,
    "SC-13": check_sc13,
    "SC-14": check_sc14,
    "SC-15": check_sc15,
    "SC-16": check_sc16,
    "SC-17": check_sc17,
    "SC-18": check_sc18,
    "SC-19": check_sc19,
    "SC-20": check_sc20,
}


def run_preflight(item_dir: Path | str) -> dict[str, Any]:
    item_dir = Path(item_dir)
    defs = {d["id"]: d for d in self_check_defs(load_asset())}
    checks: list[dict[str, Any]] = []
    for check_id in [f"SC-{i:02d}" for i in range(1, 21)]:
        definition = defs.get(check_id, {})
        func = CHECK_FUNCS[check_id]
        try:
            ok, detail = func(item_dir)
        except Exception as exc:  # pragma: no cover - defensive
            ok, detail = False, f"check crashed: {exc}"
        checks.append(
            {
                "id": check_id,
                "title": definition.get("title", ""),
                "automation": definition.get("automation", "script"),
                "ok": bool(ok),
                "detail": detail,
            }
        )
    passed = sum(1 for c in checks if c["ok"])
    failed = len(checks) - passed
    return {
        "item_dir": str(item_dir),
        "checks": checks,
        "passed": passed,
        "failed": failed,
        "total": len(checks),
        "all_pass": failed == 0,
    }


__all__ = ["CHECK_FUNCS", "run_preflight"]
