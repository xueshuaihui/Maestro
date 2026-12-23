#!/usr/bin/env python3
"""S3-I built-in workflow gate engine tests (TC-132..TC-135 / TC-138).

Run:
    python tests/test_builtin_workflow_engine.py

Covers
  * 76 auto expression parser / single-evidence binding / 15 gates 76 checks
  * four-state decisions pass / conditional / reject / terminate
  * veto precedence over R1/R2/R3 and over human signatures
  * attempt budget (2 reworks) -> H1, same check 3 consecutive fails -> H7 blocked
  * R1/R2/R3 dispatch, auto rollback records & H10
  * H1..H17 sheets verbatim target/deadline/timeout + conservative defaults
  * T18 three-field enforcement, unreadable/missing evidence, handbook drift -> H6
  * capabilities 7-item degradation, item.level = min(risk cap, capability cap), H11
  * 20 preflight self-checks + 20 violation injections exiting non-zero with SC id
  * 8 read-only metrics
  * TC-132.S02~S07/S09, TC-133.S02~S05, TC-134.S02~S05, TC-135.S02~S05
"""
from __future__ import annotations

import datetime as dt
import json
import shutil
import subprocess
import sys
import tempfile
import traceback
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[1]
SCRIPTS = ROOT / "scripts"
if str(SCRIPTS) not in sys.path:
    sys.path.insert(0, str(SCRIPTS))

from workflow_engine import capabilities, case_baseline, documents, engine, expr, metrics  # noqa: E402
from workflow_engine.asset import escalation_def, load_asset, self_check_defs  # noqa: E402
from workflow_engine.context import parse_ts  # noqa: E402
from workflow_engine.preflight_checks import run_preflight  # noqa: E402
from workflow_engine.samples import (  # noqa: E402
    build_a_flow_item,
    default_approvals,
    t18,
    write_capabilities,
    write_md,
    write_meta,
    write_raw,
    write_yaml,
)

PY = sys.executable
TMP = Path(tempfile.mkdtemp(prefix="wf_engine_test_"))
BASE_A = build_a_flow_item(TMP / "base_a")
_count = 0
errors: list[str] = []
passed_tests: list[str] = []


def check(cond: bool, message: str) -> None:
    if not cond:
        raise AssertionError(message)


def fresh_sample() -> Path:
    global _count
    _count += 1
    dst = TMP / f"sample_{_count}"
    shutil.copytree(BASE_A, dst)
    return dst


def read_yaml(path: Path) -> dict:
    return yaml.safe_load(path.read_text(encoding="utf-8")) or {}


def save_yaml(path: Path, payload: dict) -> None:
    path.write_text(yaml.safe_dump(payload, sort_keys=False, allow_unicode=True), encoding="utf-8", newline="\n")


def update_yaml(path: Path, **updates) -> None:
    data = read_yaml(path)
    for key, value in updates.items():
        if value is _DELETE:
            data.pop(key, None)
        else:
            data[key] = value
    save_yaml(path, data)


class _Delete:
    pass


_DELETE = _Delete()


def split_md(path: Path) -> tuple[dict, str]:
    text = path.read_text(encoding="utf-8")
    lines = text.splitlines()
    if lines and lines[0].strip() == "---":
        for idx in range(1, len(lines)):
            if lines[idx].strip() in ("---", "..."):
                front = yaml.safe_load("\n".join(lines[1:idx])) or {}
                body = "\n".join(lines[idx + 1 :])
                return front, body
    return {}, text


def update_md(path: Path, updates: dict | None = None, remove: tuple[str, ...] = ()) -> None:
    front, body = split_md(path)
    for key in remove:
        front.pop(key, None)
    if updates:
        front.update(updates)
    path.write_text(
        "---\n" + yaml.safe_dump(front, sort_keys=False, allow_unicode=True) + "---\n" + body,
        encoding="utf-8",
        newline="\n",
    )


def _apply(base: dict, updates: dict | None) -> dict:
    data = {k: v for k, v in base.items()}
    for key, value in (updates or {}).items():
        if value is _DELETE:
            data.pop(key, None)
        else:
            data[key] = value
    return data


STAMP = "2026-12-21T10:00:00Z"


def build_c_item(
    root: Path,
    *,
    incident: dict | None = None,
    fix: dict | None = None,
    rca: dict | None = None,
) -> Path:
    item_dir = Path(root)
    item_dir.mkdir(parents=True, exist_ok=True)
    write_yaml(
        item_dir,
        "item.yaml",
        {
            "id": "wi-sample-c",
            "title": "示例故障：导出接口超时",
            "workflow_key": "c_incident_driven",
            "status": "in_progress",
            "level": "L1",
            "owner": {"human": "owner@example.com"},
            "data_change": False,
            "sensitivity": {"funds": False, "permission": False, "data": False},
            "created_at": STAMP,
            "ts": STAMP,
            "version": "2.0",
            "producer": "oncall",
        },
    )
    incident_doc = {
        "grade": "P1",
        "impact": {"users": 10, "funds": 0, "data": 0, "duration": 30},
        "mitigation_verified": True,
        "reviewers": [{"name": "alice"}, {"name": "bob"}],
        "submitter": "carol",
        "notified_at": "2026-12-21T10:20:00Z",
        "incident_at": STAMP,
        "closed": False,
        "recovery_announced": False,
        "repeat_within_30d": False,
        **t18(STAMP),
    }
    write_yaml(item_dir, "C/incident.yaml", _apply(incident_doc, incident))
    write_md(
        item_dir,
        "C/fix-report.md",
        _apply(
            {
                "repro_passed": True,
                "impact_regression_covered": True,
                "observed_minutes": 60,
                **t18(STAMP),
            },
            fix,
        ),
        "## repro\n\n复现通过。\n",
    )
    rca_doc = {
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
        **t18(STAMP),
    }
    if rca is not None:
        rca_doc = _apply(rca_doc, rca)
        if rca_doc.get("_skip_rca"):
            rca_doc.pop("_skip_rca")
        else:
            write_md(item_dir, "C/rca.md", rca_doc, "## timeline\n\n见 front matter。\n")
    else:
        write_md(item_dir, "C/rca.md", rca_doc, "## timeline\n\n见 front matter。\n")
    return item_dir


def case_entry(case_id: str, kind: str, assertion: str = "导出接口返回 200 且文件行数等于 3") -> dict:
    return {
        "id": case_id,
        "kind": kind,
        "given": "已登录运营账号",
        "when": f"执行 {case_id}",
        "then": assertion,
        "assertion": assertion,
    }


def build_b_item(
    root: Path,
    *,
    cases: list[dict] | None = None,
    cases_doc_extra: dict | None = None,
    exec_doc: dict | None = None,
    smoke: dict | None = None,
    item_extra: dict | None = None,
    gate_options: dict | None = None,
    deleted_for_pass: bool = False,
    migration_text: str | None = "ALTER TABLE orders ADD COLUMN export_batch TEXT;\n",
    rollback_text: str | None = "#!/bin/sh\nALTER TABLE orders DROP COLUMN export_batch;\n",
) -> Path:
    item_dir = Path(root)
    item_dir.mkdir(parents=True, exist_ok=True)
    if cases is None:
        cases = [
            case_entry("C-01", "happy"),
            case_entry("C-02", "boundary"),
            case_entry("C-03", "error", "越权导出返回 403"),
            case_entry("C-04", "permission", "非运营角色导出返回 403"),
        ]
    write_yaml(
        item_dir,
        "item.yaml",
        {
            "id": "wi-sample-b",
            "title": "示例需求（用例驱动）",
            "workflow_key": "b_case_driven",
            "status": "in_progress",
            "level": "L2",
            "owner": {"human": "owner@example.com"},
            "data_change": True,
            "sensitivity": {"funds": False, "permission": False, "data": False},
            "gate_options": gate_options or {},
            "ts": STAMP,
            "version": "2.0",
            "producer": "pm",
            **t18(STAMP),
            **(item_extra or {}),
        },
    )
    cases_doc = {
        "version": "v1",
        "locked_version": "v1",
        "frozen": True,
        "deleted_for_pass": deleted_for_pass,
        "cases": cases,
        **t18(STAMP, version="v1"),
        **(cases_doc_extra or {}),
    }
    write_yaml(item_dir, "S2/cases.yaml", cases_doc)
    exec_yaml = {
        "total": len(cases),
        "passed": len(cases),
        "pass_rate": 1.0,
        "skipped": 0,
        "marked_pass_but_not_run": 0,
        "automation_coverage": 0.75,
        **t18(STAMP),
        **(exec_doc or {}),
    }
    write_yaml(item_dir, "S6/exec.yaml", exec_yaml)
    if smoke is not None:
        write_yaml(item_dir, "S5/smoke.yaml", smoke)
    meta = {}
    if migration_text is not None:
        write_raw(item_dir, "S5/migration.sql", migration_text)
        meta["S5/migration.sql"] = t18(STAMP)
    if rollback_text is not None:
        write_raw(item_dir, "S5/rollback.sh", rollback_text)
        meta["S5/rollback.sh"] = t18(STAMP)
    if smoke is not None:
        meta["S5/smoke.yaml"] = t18(STAMP)
    if meta:
        write_meta(item_dir, meta)
    return item_dir


def write_caps(item_dir: Path, **overrides: bool) -> None:
    keys = (
        "branch_protection",
        "ci_pipeline",
        "env_matrix",
        "test_data",
        "gray_release",
        "monitoring",
        "artifact_version",
    )
    values = {key: overrides.get(key, True) for key in keys}
    write_capabilities(item_dir, values)


def gate_record(item_dir: Path, gate_id: str) -> dict:
    return read_yaml(item_dir / "gates" / f"{gate_id}.yaml")


def findings(result: dict) -> dict:
    return {c["id"]: c for c in result["checks"]}


# =========================================================================== #
# tests
# =========================================================================== #
def test_asset_binding_and_expressions() -> None:
    asset = load_asset()
    checks = asset["checks"]
    gates = asset["gates"]
    check(sum(len(checks) == 76 for _ in [0]), "expected 76 checks")
    check(len(gates) == 15, "expected 15 gates")
    check(sum(g["check_count"] for g in gates) == 76, "gate check_count sum must be 76")
    for gate in gates:
        check(len(gate["checks"]) == gate["check_count"], f"{gate['gate_id']} check list mismatch")
    ids = [c["id"] for c in checks]
    check(len(set(ids)) == 76, "check ids unique")
    for check_def in checks:
        expr.parse(check_def["expression"])
        evidence = check_def.get("evidence", "")
        check(isinstance(evidence, str) and evidence and " " not in evidence and "," not in evidence,
              f"{check_def['id']} must bind one file/field evidence, got {evidence!r}")
        check(evidence.split("#", 1)[0].count("/") >= 1 or evidence.endswith((".yaml", ".md")),
              f"{check_def['id']} evidence path invalid: {evidence!r}")
    # A flow = 44 checks (5+5+5+5+6+6+6+6)
    flow_a = ["G1", "G2", "G3", "G4", "G5", "G6", "G7", "G8"]
    gate_map = {g["gate_id"]: g for g in gates}
    check(sum(gate_map[g]["check_count"] for g in flow_a) == 44, "A flow must have 44 checks")
    for veto in asset["vetoes"]:
        for item in veto["items"]:
            expr.parse(item["trigger"])
    for rule in asset["rules"]:
        if rule.get("expression"):
            expr.parse(rule["expression"])
    # human / failure action invariants
    human = [c for c in checks if c["automation"] == "human"]
    check(len(human) == 1 and human[0]["id"] == "G6.C6", "only G6.C6 is human")
    check(human[0]["failure_action"] == "conditional", "G6.C6 failure action is conditional")


def test_sample_positive_preflight_and_cli() -> None:
    item = fresh_sample()
    res = run_preflight(item)
    failed = [f"{c['id']}:{c['detail']}" for c in res["checks"] if not c["ok"]]
    check(res["all_pass"], f"sample positive preflight failures: {failed}")
    check(res["passed"] == 20 and res["failed"] == 0, "20/20 preflight")
    proc = subprocess.run([PY, str(ROOT / "scripts" / "preflight.py"), str(item)], capture_output=True, text=True, cwd=ROOT)
    check(proc.returncode == 0, f"preflight CLI exit 0 expected, got {proc.returncode}: {proc.stdout[-500:]}")
    check("PREFLIGHT PASS" in proc.stdout, "preflight CLI PASS line")
    t18_proc = subprocess.run(
        [PY, str(ROOT / "scripts" / "check_evidence_t18.py"), str(item)], capture_output=True, text=True, cwd=ROOT
    )
    check(t18_proc.returncode == 0, f"t18 CLI exit 0 expected: {t18_proc.stdout[-500:]}")
    for idx, gate_id in enumerate(["G1", "G2", "G3", "G4", "G5", "G6", "G7", "G8"]):
        record = gate_record(item, gate_id)
        check(record["decision"] == "pass", f"{gate_id} sample decision pass")
        check(record["attempt"] == 1, f"{gate_id} attempt 1")
    check(engine.downstream_allowed(item, "G8", release=True)["allowed"], "G8 pass allows release")


def test_tc138_s01_four_states() -> None:
    # pass already verified; conditional
    item = fresh_sample()
    approvals = [a for a in default_approvals() if a["role"] != "engineering"]
    t1 = dt.datetime(2026, 12, 22, 16, 0, tzinfo=dt.timezone.utc)
    result = engine.evaluate_gate(item, "G6", approvals=approvals, now=t1)
    check(result["decision"] == "conditional", f"expected conditional, got {result['decision']}")
    checks = findings(result)
    check(checks["G6.C6"]["state"] == "missing_approval", "G6.C6 missing_approval")
    check(checks["G6.C6"]["missing_roles"] == ["engineering"], f"missing roles {checks['G6.C6']['missing_roles']}")
    check(all(c["state"] == "pass" for c in result["checks"] if c["automation"] == "auto"), "auto all pass")
    check(len(result["approvals"]) == 2, "no signature fabricated")
    supp = result["supplements"]
    check(len(supp) == 1 and supp[0]["check_id"] == "G6.C6", "supplement for G6.C6")
    check(supp[0]["due_hours"] == 24 and supp[0]["escalate_to"] == "item.owner.human", "supplement due/escalate")
    due = parse_ts(supp[0]["due_at"])
    check(due is not None and (due - t1).total_seconds() == 24 * 3600, "supplement due_at = t+24h")
    check(gate_record(item, "G6")["decision"] == "conditional", "gate record conditional")
    check(not engine.downstream_allowed(item, "G6", release=True)["allowed"], "conditional cannot release")
    check(engine.downstream_allowed(item, "G6", release=False)["allowed"], "conditional allows non-release parallel")

    # reject
    item = fresh_sample()
    update_md(item / "S1" / "req-card.md", remove=("target_user",))
    now = dt.datetime(2026, 12, 22, 2, 30, tzinfo=dt.timezone.utc)
    result = engine.evaluate_gate(item, "G1", now=now)
    check(result["decision"] == "reject", f"expected reject, got {result['decision']}")
    checks = findings(result)
    check(checks["G1.C1"]["state"] == "fail" and checks["G1.C2"]["state"] == "fail", "G1.C1/C2 fail")
    check(result["failure_actions"] == ["R1"], f"failure_actions {result['failure_actions']}")
    check("rework" in result["actions"], "reject R1 triggers rework")

    # terminate (veto)
    item = fresh_sample()
    update_yaml(item / "S5" / "smoke.yaml", pass_rate=0.9, passed=11)
    result = engine.evaluate_gate(item, "G5", now=now)
    check(result["decision"] == "terminate", f"expected terminate, got {result['decision']}")
    check(any(v["key"] == "R1" for v in result["vetoes"]), f"veto R1 hit: {result['vetoes']}")
    check(result["actions"] == ["terminate"], "terminate action")
    check(findings(result)["G5.C2"]["state"] == "fail", "G5.C2 fail")


def strip_gate(item: Path, gate_id: str) -> None:
    path = item / "gates" / f"{gate_id}.yaml"
    if path.is_file():
        path.unlink()
    log_path = item / "log.jsonl"
    if log_path.is_file():
        kept = []
        for line in log_path.read_text(encoding="utf-8").splitlines():
            if not line.strip():
                continue
            entry = json.loads(line)
            if entry.get("gate_id") == gate_id:
                continue
            kept.append(line)
        log_path.write_text("\n".join(kept) + ("\n" if kept else ""), encoding="utf-8", newline="\n")


def test_tc132_s02_and_tc138_s02_attempt_h1_h7() -> None:
    item = fresh_sample()
    strip_gate(item, "G1")
    update_md(item / "S1" / "req-card.md", remove=("target_user",))
    base = dt.datetime(2026, 12, 22, 3, 0, tzinfo=dt.timezone.utc)
    decisions = []
    for idx in range(3):
        result = engine.evaluate_gate(item, "G1", now=base + dt.timedelta(hours=idx))
        decisions.append(result)
    check([r["decision"] for r in decisions] == ["reject", "reject", "reject"], "all three reject")
    check([r["attempt"] for r in decisions] == [1, 2, 3], f"attempts {[r['attempt'] for r in decisions]}")
    check("rework" in decisions[0]["actions"], "attempt 1 rework")
    check("rework" in decisions[1]["actions"] and "escalate" not in decisions[1]["actions"], "attempt 2 rework")
    check("rework" not in decisions[2]["actions"], "attempt 3 no rework")
    esc_ids = [e["id"] for e in decisions[2]["escalations"]]
    check("H1" in esc_ids and "H7" in esc_ids, f"attempt 3 escalations {esc_ids}")
    check(decisions[2]["blocked_checks"] == ["G1.C1", "G1.C2"], f"blocked {decisions[2]['blocked_checks']}")
    # escalation sheets verbatim
    for esc_id in ("H1", "H7"):
        definition = escalation_def(esc_id, load_asset())
        meta = engine.read_escalation(item, esc_id)
        check(meta is not None, f"{esc_id} sheet exists")
        for field in ("id", "title", "target", "deadline_hours", "timeout_default"):
            check(meta[field] == definition[field], f"{esc_id}.{field} must match handbook verbatim")
        check(bool(meta.get("stops_downstream")) == bool(definition["stops_downstream"]), f"{esc_id} stops_downstream")
        body = meta["_body"]
        for section in ("已尝试动作", "需要人做的决定", "超时默认动作"):
            check(section in body, f"{esc_id} sheet section {section}")
        check(definition["timeout_default"] in body, f"{esc_id} timeout default text in body")
    check("blocked" in engine.read_escalation(item, "H7")["timeout_default"], "H7 default blocks check")
    check("缩范围" in engine.read_escalation(item, "H1")["timeout_default"], "H1 default缩范围")
    # log consistency
    log = engine.read_log(item)
    evaluated = [e for e in log if e.get("event") == "gate.evaluated" and e.get("gate_id") == "G1"]
    check(len(evaluated) == 3, "3 gate.evaluated log entries")
    check(gate_record(item, "G1")["attempt"] == 3, "gate record attempt 3")
    check(any(e.get("event") == "check.blocked" and e.get("check_id") == "G1.C1" for e in log), "check.blocked logged")
    failed_entries = [e for e in log if e.get("event") == "check.failed" and e.get("check_id") == "G1.C1"]
    check([e["consecutive_fails"] for e in failed_entries] == [1, 2, 3], "consecutive fails 1,2,3 in log")

    # tampered attempt cannot bypass budget
    tampered = fresh_sample()
    update_yaml(tampered / "gates" / "G1.yaml", attempt=0)
    raised = False
    try:
        engine.evaluate_gate(tampered, "G1", now=base)
    except engine.LogInconsistencyError:
        raised = True
    check(raised, "tampered attempt must raise LogInconsistencyError")
    pre = run_preflight(tampered)
    sc05 = next(c for c in pre["checks"] if c["id"] == "SC-05")
    check(not sc05["ok"], "SC-05 detects attempt tampering")
    check("attempt" in sc05["detail"], "SC-05 detail mentions attempt")


def test_tc138_s03_r1_r2_r3() -> None:
    # R2 -> reject + escalate (not rework)
    item = fresh_sample()
    update_yaml(item / "item.yaml", sensitivity={"funds": True, "permission": False, "data": False})
    (item / "S2" / "compliance.md").unlink()
    now = dt.datetime(2026, 12, 22, 5, 0, tzinfo=dt.timezone.utc)
    update_md(item / "S2" / "prd.md", updates={"compliance_note": "口头说明合规已确认"})
    result = engine.evaluate_gate(item, "G2", now=now)
    check(result["decision"] == "reject", f"G2 sensitive compliance expected reject, got {result['decision']}")
    check(result["failure_actions"] == ["R2"], f"failure_actions {result['failure_actions']}")
    check("escalate" in result["actions"] and "rework" not in result["actions"], f"actions {result['actions']}")
    check(findings(result)["G2.C5"]["state"] == "fail", "G2.C5 fail")
    check(result["escalations"] and result["escalations"][0]["id"] == "H9", f"escalations {result['escalations']}")
    meta = engine.read_escalation(item, "H9")
    definition = escalation_def("H9", load_asset())
    check(meta["target"] == definition["target"] and meta["deadline_hours"] == definition["deadline_hours"], "H9 fields")
    log = engine.read_log(item)
    check(any(e.get("event") == "action.escalate" and e.get("gate_id") == "G2" for e in log), "action.escalate logged")
    check(not any(e.get("event") == "action.rework" and e.get("gate_id") == "G2" for e in log), "R2 must not log rework")

    # R3 rollback success then failure
    item = fresh_sample()
    t0 = dt.datetime(2026, 12, 22, 12, 0, tzinfo=dt.timezone.utc)
    ok = engine.record_auto_rollback(item, target_version="1.1.0", succeeded=True, now=t0)
    check(ok["decision"] == "reject" and ok["action"] == "rollback" and not ok["rollback_failed"], "rollback success record")
    check(ok["escalations"] == [], "successful rollback no H10")
    gray = read_yaml(item / "S7" / "gray.yaml")
    check(len(gray["auto_rollbacks"]) == 1 and gray["auto_rollbacks"][0]["recovered_at"], "auto_rollbacks recovered_at")
    snapshot = metrics.compute_metrics(item)
    check(snapshot["M-08"]["value"] == 1.0, f"M-08 after success {snapshot['M-08']}")
    fail = engine.record_auto_rollback(item, target_version="1.1.0", succeeded=False, reason="回滚脚本超时", now=t0)
    check(fail["rollback_failed"] and "H10" in fail["escalations"], "failed rollback opens H10")
    h10 = engine.read_escalation(item, "H10")
    definition = escalation_def("H10", load_asset())
    check(h10["target"] == definition["target"] and h10["timeout_default"] == definition["timeout_default"], "H10 fields")
    snapshot = metrics.compute_metrics(item)
    check(abs(snapshot["M-08"]["value"] - 0.5) < 1e-9, f"M-08 after one failure {snapshot['M-08']}")
    gray = read_yaml(item / "S7" / "gray.yaml")
    check(gray["auto_rollbacks"][1]["recovered_at"] == "", "failed rollback recovered_at empty")
    log = engine.read_log(item)
    check(sum(1 for e in log if e.get("event") == "action.rollback") == 2, "action.rollback logged twice")


def test_tc138_s04_escalation_contract() -> None:
    asset = load_asset()
    escalations = asset["escalations"]
    ids = [e["id"] for e in escalations]
    check(ids == [f"H{i}" for i in range(1, 18)], f"H1..H17 continuous, got {ids}")
    check(len(set(ids)) == 17, "H ids unique")
    item = TMP / "esc_contract"
    item.mkdir(parents=True, exist_ok=True)
    for definition in escalations:
        meta = engine.open_escalation(item, definition["id"], reason="contract test")
        for field in ("id", "title", "target", "deadline_hours", "timeout_default"):
            check(meta[field] == definition[field], f"{definition['id']}.{field} mismatch")
        check(bool(meta["stops_downstream"]) == bool(definition["stops_downstream"]), f"{definition['id']} stops")
        meta_read = engine.read_escalation(item, definition["id"])
        body = meta_read["_body"]
        for section in ("已尝试动作", "需要人做的决定", "超时默认动作"):
            check(section in body, f"{definition['id']} missing section {section}")
        check(definition["timeout_default"] in body, f"{definition['id']} timeout default in body")
    for esc_id in ("H15", "H16"):
        check("不得 done" in escalation_def(esc_id, asset)["timeout_default"], f"{esc_id} conservative default")
    for definition in escalations:
        # conservative defaults: no default action auto-approves or publishes
        text = definition["timeout_default"]
        check(any(word in text for word in ("不动", "缩范围", "停在当前档", "只出草稿", "不得 done", "按现行版本", "按必须做", "更保守", "挂 conditional", "转 C 流程", "暂停 L3", "降为 L1", "不再自修", "立即补件", "回滚")),
              f"{definition['id']} default not conservative: {text}")
    check(len(list((item / "escalations").glob("*.md"))) == 17, "17 escalation sheets written")


def test_tc132_s03_g2_sensitive_and_vetoes() -> None:
    base_now = dt.datetime(2026, 12, 22, 5, 0, tzinfo=dt.timezone.utc)
    # four G2 vetoes terminate
    mutations = {
        "R1": lambda d: update_md(d / "S2" / "prd.md", updates={"acceptance": ["体验良好"]}),
        "R2": lambda d: update_md(d / "S2" / "prd.md", remove=("permissions",)),
        "R3": lambda d: update_md(d / "S2" / "prd.md", remove=("tracking",)),
        "R4": lambda d: update_md(d / "S2" / "prd.md", updates={"core_hypothesis_verified": False}),
    }
    for key, mutate in mutations.items():
        item = fresh_sample()
        mutate(item)
        result = engine.evaluate_gate(item, "G2", now=base_now)
        check(result["decision"] == "terminate", f"G2 veto {key} expected terminate, got {result['decision']}")
        check(any(v["key"] == key for v in result["vetoes"]), f"G2 veto {key} not hit: {result['vetoes']}")


def test_tc132_s04_g4_rollback_and_vetoes() -> None:
    now = dt.datetime(2026, 12, 22, 6, 0, tzinfo=dt.timezone.utc)
    # missing section -> R1 reject (not terminate)
    item = fresh_sample()
    update_md(item / "S4" / "rollback.md", remove=("verification",), updates={"ts": STAMP, "version": "2.0", "producer": "qa-bot"})
    path = item / "S4" / "rollback.md"
    front, body = split_md(path)
    body = "\n".join(line for line in body.splitlines() if "verification" not in line)
    path.write_text("---\n" + yaml.safe_dump(front, sort_keys=False, allow_unicode=True) + "---\n" + body + "\n", encoding="utf-8", newline="\n")
    result = engine.evaluate_gate(item, "G4", now=now)
    check(result["decision"] == "reject", f"missing section expected reject, got {result['decision']}")
    check(result["vetoes"] == [], f"missing section must not trigger veto: {result['vetoes']}")
    check(result["failure_actions"] == ["R1"] and "rework" in result["actions"], "missing section R1 rework")
    # completely missing rollback -> veto R1 terminate
    item = fresh_sample()
    (item / "S4" / "rollback.md").unlink()
    result = engine.evaluate_gate(item, "G4", now=now)
    check(result["decision"] == "terminate", f"no rollback expected terminate, got {result['decision']}")
    check(any(v["key"] == "R1" for v in result["vetoes"]), "G4 veto R1")
    # funds idempotent/audit -> veto R2 terminate
    item = fresh_sample()
    update_yaml(item / "item.yaml", sensitivity={"funds": True, "permission": False, "data": False})
    update_md(item / "S4" / "plan.md", updates={"idempotent": False, "audit": False})
    result = engine.evaluate_gate(item, "G4", now=now)
    check(result["decision"] == "terminate", f"funds no idempotent expected terminate, got {result['decision']}")
    check(any(v["key"] == "R2" for v in result["vetoes"]), "G4 veto R2")
    # zero buffer -> veto R3 terminate
    item = fresh_sample()
    update_md(item / "S4" / "plan.md", updates={"buffer_days": 0})
    result = engine.evaluate_gate(item, "G4", now=now)
    check(result["decision"] == "terminate", f"zero buffer expected terminate, got {result['decision']}")
    check(any(v["key"] == "R3" for v in result["vetoes"]), "G4 veto R3")


def test_tc132_s05_g5_smoke_veto_and_uncroppable() -> None:
    now = dt.datetime(2026, 12, 22, 7, 0, tzinfo=dt.timezone.utc)
    # total < 10 fails T15
    item = fresh_sample()
    update_yaml(item / "item.yaml", channel="green")
    update_yaml(item / "S5" / "smoke.yaml", total=9, passed=9, pass_rate=1.0)
    result = engine.evaluate_gate(item, "G5", now=now)
    check(result["decision"] == "terminate", f"smoke total 9 expected terminate, got {result['decision']}")
    check(any(v["key"] == "R1" and "G5.C2" in v["trigger_checks"] for v in result["vetoes"]), "G5 veto R1 trigger_checks")
    # data_change without rollback -> veto R2 terminate
    item = fresh_sample()
    (item / "S5" / "rollback.sh").unlink()
    result = engine.evaluate_gate(item, "G5", now=now)
    check(result["decision"] == "terminate", f"missing rollback expected terminate, got {result['decision']}")
    check(any(v["key"] == "R2" for v in result["vetoes"]), "G5 veto R2")
    # A flow declares no optional gate: gate_options cannot crop G5; green channel still judges G5.C2
    item = fresh_sample()
    update_yaml(item / "item.yaml", channel="green", gate_options={"G5": {"skipped": True}})
    result = engine.evaluate_gate(item, "G5", now=now)
    check(result["decision"] == "pass", f"A flow G5 must not be skippable, got {result['decision']}")
    check(any(c["id"] == "G5.C2" and c["state"] == "pass" for c in result["checks"]), "G5.C2 judged despite skip flag")
    check(gate_record(item, "G5")["decision"] == "pass", "G5 gate record written for A flow")
    # B flow declares G5 optional: skipping is honored as skipped (not pass)
    b_item = build_b_item(
        TMP / "skip_g5_optional",
        gate_options={"G5": {"skipped": True}},
        smoke={"total": 12, "passed": 12, "pass_rate": 1.0, **t18(STAMP)},
    )
    skipped_b = engine.evaluate_gate(b_item, "G5", now=now)
    check(skipped_b["decision"] == "skipped", f"B flow G5 optional skipped expected skipped, got {skipped_b['decision']}")


def test_tc132_s06_conditional_supplement_expiry() -> None:
    item = fresh_sample()
    approvals = [a for a in default_approvals() if a["role"] != "engineering"]
    t0 = dt.datetime(2026, 12, 22, 16, 0, tzinfo=dt.timezone.utc)
    first = engine.evaluate_gate(item, "G6", approvals=approvals, now=t0)
    check(first["decision"] == "conditional", "first conditional")
    t1 = t0 + dt.timedelta(hours=25)
    second = engine.evaluate_gate(item, "G6", approvals=approvals, now=t1)
    check(second["decision"] == "conditional", f"expired supplement remains conditional: {second['decision']}")
    check(second["supplements"][0]["escalate_to"] == "item.owner.human", "escalate to item.owner.human")
    check(second["supplements"][0]["missing_roles"] == ["engineering"], "still missing engineering")
    check(findings(second)["G6.C6"]["state"] == "missing_approval", "no fabricated approval")
    check(second["attempt"] == first["attempt"] + 1, "attempt increments on re-judge")


def test_tc132_s07_t18_and_handbook_drift() -> None:
    now = dt.datetime(2026, 12, 22, 3, 0, tzinfo=dt.timezone.utc)
    # missing version in evidence -> check fail
    item = fresh_sample()
    update_md(item / "S1" / "req-card.md", remove=("version",))
    result = engine.evaluate_gate(item, "G1", now=now)
    checks = findings(result)
    check(checks["G1.C1"]["state"] == "fail", "T18 missing version -> G1.C1 fail")
    check(checks["G1.C1"]["reason"] == "t18_missing:version", f"reason {checks['G1.C1']['reason']}")
    check(result["decision"] == "reject", f"G1 expected reject got {result['decision']}")
    # missing version in smoke -> G5.C2 fail -> veto terminate
    item = fresh_sample()
    update_yaml(item / "S5" / "smoke.yaml", version=_DELETE)
    smoke = read_yaml(item / "S5" / "smoke.yaml")
    save_yaml(item / "S5" / "smoke.yaml", smoke)
    result = engine.evaluate_gate(item, "G5", now=now)
    check(findings(result)["G5.C2"]["state"] == "fail", "smoke version missing fails G5.C2")
    check(findings(result)["G5.C2"]["reason"].startswith("t18_missing"), f"reason {findings(result)['G5.C2']['reason']}")
    check(result["decision"] == "terminate", "G5.C2 T18 failure triggers veto terminate")
    # conclusion without evidence file -> fail
    item = fresh_sample()
    (item / "S6" / "test-plan.md").unlink()
    result = engine.evaluate_gate(item, "G6", approvals=default_approvals(), now=now)
    check(findings(result)["G6.C1"]["state"] == "fail", "missing evidence file -> G6.C1 fail")
    check(findings(result)["G6.C1"]["reason"] == "expression_false", "missing file reason expression_false")
    # unreadable evidence -> fail
    item = fresh_sample()
    (item / "S5" / "smoke.yaml").write_bytes(b"\xff\xfe\x00\x01broken")
    result = engine.evaluate_gate(item, "G5", now=now)
    check(findings(result)["G5.C2"]["state"] == "fail", "unreadable smoke -> G5.C2 fail")
    # handbook drift -> H6 escalation and no pass
    item = fresh_sample()
    (item / "process" / "handbook.version").write_text("2.1\n", encoding="utf-8", newline="\n")
    result = engine.evaluate_gate(item, "G1", now=now)
    check(result.get("handbook_drift") is True, "handbook drift flagged")
    check(any(e["id"] == "H6" for e in result["escalations"]), f"H6 escalation expected: {result['escalations']}")
    check(result["decision"] == "reject", f"drift must not pass: {result['decision']}")
    h6 = engine.read_escalation(item, "H6")
    definition = escalation_def("H6", load_asset())
    check(h6["target"] == definition["target"] and h6["timeout_default"] == definition["timeout_default"], "H6 fields")
    pre = run_preflight(item)
    sc20 = next(c for c in pre["checks"] if c["id"] == "SC-20")
    check(not sc20["ok"], "SC-20 handbook drift")


def test_tc132_s09_h11_level_exceed() -> None:
    item = fresh_sample()
    update_yaml(item / "item.yaml", level="L3", sensitivity={"permission": True, "funds": False, "data": False})
    log_before = len([e for e in engine.read_log(item) if e.get("event") == "gate.evaluated"])
    now = dt.datetime(2026, 12, 23, 1, 0, tzinfo=dt.timezone.utc)
    result = capabilities.apply_level(item, "L3", now=now, persist=True)
    check(result["refused"] is True, "requested L3 over permission cap refused")
    check(result["level"] == "L2", f"effective level L2, got {result['level']}")
    check(result["risk_cap"] == "L2", "risk cap L2")
    check("H11" in result["escalations"], f"H11 escalation {result['escalations']}")
    meta = engine.read_escalation(item, "H11")
    definition = escalation_def("H11", load_asset())
    check(meta["target"] == definition["target"] and meta["deadline_hours"] == definition["deadline_hours"], "H11 fields")
    check(meta["timeout_default"] == "降为 L1 只出方案", "H11 default")
    item_doc = documents.load_doc(item, "item.yaml")
    check(item_doc["level"] == "L2", f"item.level capped at L2, got {item_doc['level']}")
    check(item_doc.get("status") == "escalated", f"item.status escalated, got {item_doc.get('status')}")
    check(not engine.downstream_allowed(item, "G6", release=True)["allowed"], "escalated item stops downstream")
    log = engine.read_log(item)
    check(any(e.get("event") == "level.refused" for e in log), "level.refused logged")
    check(len([e for e in log if e.get("event") == "gate.evaluated"]) == log_before, "no downstream gate executed")


def test_tc133_s02_g2c_cases() -> None:
    now = dt.datetime(2026, 12, 22, 5, 0, tzinfo=dt.timezone.utc)
    item = build_b_item(TMP / "g2c_ok")
    result = engine.evaluate_gate(item, "G2c", now=now)
    check(result["decision"] == "pass", f"G2c positive expected pass, got {result['decision']} {result['checks']}")
    # missing permission kind -> reject (no veto)
    cases = [case_entry("C-01", "happy"), case_entry("C-02", "boundary"), case_entry("C-03", "error", "返回 403")]
    item = build_b_item(TMP / "g2c_missing_perm", cases=cases)
    result = engine.evaluate_gate(item, "G2c", now=now)
    check(result["decision"] == "reject", f"missing permission expected reject, got {result['decision']}")
    check(findings(result)["G2c.C2"]["state"] == "fail", "G2c.C2 fail")
    check(result["vetoes"] == [], f"missing permission no veto: {result['vetoes']}")
    check("rework" in result["actions"], "missing permission R1 rework")
    # only happy -> veto R1 terminate
    item = build_b_item(TMP / "g2c_normal_only", cases=[case_entry("C-01", "happy")])
    result = engine.evaluate_gate(item, "G2c", now=now)
    check(result["decision"] == "terminate", f"normal only expected terminate, got {result['decision']}")
    check(any(v["key"] == "R1" for v in result["vetoes"]), "G2c veto R1 normal_only")
    # boundary missing -> veto R1 terminate
    cases = [case_entry("C-01", "happy"), case_entry("C-03", "error", "返回 403"), case_entry("C-04", "permission", "返回 403")]
    item = build_b_item(TMP / "g2c_boundary_missing", cases=cases)
    result = engine.evaluate_gate(item, "G2c", now=now)
    check(result["decision"] == "terminate", f"boundary missing expected terminate, got {result['decision']}")
    # vague assertion -> G2c.C3 fail reject
    cases = [
        case_entry("C-01", "happy"),
        case_entry("C-02", "boundary"),
        case_entry("C-03", "error", "返回 403"),
        case_entry("C-04", "permission", "体验友好"),
    ]
    item = build_b_item(TMP / "g2c_vague", cases=cases)
    result = engine.evaluate_gate(item, "G2c", now=now)
    check(result["decision"] == "reject", f"vague expected reject, got {result['decision']}")
    check(findings(result)["G2c.C3"]["state"] == "fail", "G2c.C3 vague words fail")
    check(result["vetoes"] == [], "vague does not hit veto")


def test_tc133_s03_skip_g5_g6c_c5_c6() -> None:
    now = dt.datetime(2026, 12, 22, 8, 0, tzinfo=dt.timezone.utc)
    smoke_ok = {"total": 12, "passed": 12, "pass_rate": 1.0, **t18(STAMP)}
    item = build_b_item(
        TMP / "g6c_skip_pass",
        gate_options={"G5": {"skipped": True}},
        smoke=smoke_ok,
    )
    skipped = engine.evaluate_gate(item, "G5", now=now)
    check(skipped["decision"] == "skipped", "G5 skipped by gate_options")
    result = engine.evaluate_gate(item, "G6c", now=now)
    check(result["decision"] == "pass", f"G6c skip G5 positive expected pass, got {result['decision']} {result['checks']} {result['vetoes']}")
    # data_change false with not_applicable
    item = build_b_item(
        TMP / "g6c_na",
        gate_options={"G5": {"skipped": True}},
        smoke=smoke_ok,
        item_extra={"data_change": False},
        migration_text="not_applicable: 无数据变更\n",
        rollback_text="not_applicable: 无数据变更，无需回滚脚本\n",
    )
    result = engine.evaluate_gate(item, "G6c", now=now)
    check(result["decision"] == "pass", f"G6c not_applicable expected pass, got {result['decision']} {result['checks']} {result['vetoes']}")
    # data_change false but empty files -> C6 fail and veto R4 (G5 skipped) terminate
    item = build_b_item(
        TMP / "g6c_na_missing",
        gate_options={"G5": {"skipped": True}},
        smoke=smoke_ok,
        item_extra={"data_change": False},
        migration_text="",
        rollback_text="",
    )
    result = engine.evaluate_gate(item, "G6c", now=now)
    check(findings(result)["G6c.C6"]["state"] == "fail", "C6 fail without not_applicable")
    check(result["decision"] == "terminate", f"expected terminate via veto R4, got {result['decision']}")
    check(any(v["key"] == "R4" for v in result["vetoes"]), "G6c veto R4")
    # skip G5 without smoke -> C5 fail -> veto R4 terminate
    item = build_b_item(TMP / "g6c_no_smoke", gate_options={"G5": {"skipped": True}})
    result = engine.evaluate_gate(item, "G6c", now=now)
    check(findings(result)["G6c.C5"]["state"] == "fail", "C5 fail without smoke")
    check(result["decision"] == "terminate", "skip G5 no smoke terminate")
    # data_change true without rollback script -> C6 fail -> veto R4 terminate
    item = build_b_item(
        TMP / "g6c_no_rollback",
        gate_options={"G5": {"skipped": True}},
        smoke=smoke_ok,
        rollback_text=None,
    )
    result = engine.evaluate_gate(item, "G6c", now=now)
    check(findings(result)["G6c.C6"]["state"] == "fail", "C6 fail missing rollback.sh")
    check(result["decision"] == "terminate", "missing rollback.sh terminate")


def test_tc133_s04_g6c_c4_skipped_and_marked() -> None:
    now = dt.datetime(2026, 12, 22, 8, 0, tzinfo=dt.timezone.utc)
    smoke_ok = {"total": 12, "passed": 12, "pass_rate": 1.0, **t18(STAMP)}
    item = build_b_item(TMP / "g6c_skipped1", smoke=smoke_ok, exec_doc={"skipped": 1})
    result = engine.evaluate_gate(item, "G6c", now=now)
    check(result["decision"] == "reject", f"skipped proof expected reject, got {result['decision']}")
    check(findings(result)["G6c.C4"]["state"] == "fail", "G6c.C4 fail")
    check(result["failure_actions"] == ["R2"], f"G6c.C4 R2 failure_actions {result['failure_actions']}")
    check(result["actions"] == ["escalate"], f"G6c.C4 actions {result['actions']}")
    check(any(e["id"] == "H1" for e in result["escalations"]), f"G6c.C4 R2 escalation H1: {result['escalations']}")
    check(result["vetoes"] == [], f"skipped=1 no veto: {result['vetoes']}")

    item = build_b_item(TMP / "g6c_marked", smoke=smoke_ok, exec_doc={"marked_pass_but_not_run": 1})
    result = engine.evaluate_gate(item, "G6c", now=now)
    check(result["decision"] == "terminate", f"marked_pass expected terminate, got {result['decision']}")
    check(any(v["key"] == "R1" for v in result["vetoes"]), "G6c veto R1 marked_pass_but_not_run")

    item = build_b_item(TMP / "g6c_deleted", smoke=smoke_ok, deleted_for_pass=True)
    result = engine.evaluate_gate(item, "G6c", now=now)
    check(result["decision"] == "terminate", f"deleted_for_pass expected terminate, got {result['decision']}")
    check(any(v["key"] == "R2" for v in result["vetoes"]), "G6c veto R2 deleted_for_pass")

    item = build_b_item(TMP / "g6c_online_defect", smoke=smoke_ok)
    write_yaml(item, "S6/defects.yaml", {"online_without_case": 1, **t18(STAMP)})
    result = engine.evaluate_gate(item, "G6c", now=now)
    check(result["decision"] == "terminate", f"online defect expected terminate, got {result['decision']}")
    check(any(v["key"] == "R3" for v in result["vetoes"]), "G6c veto R3 online_without_case")


def test_tc133_s05_red_cases_block_claim() -> None:
    case_dir = TMP / "case_cluster"
    case_dir.mkdir(parents=True, exist_ok=True)
    write_yaml(
        case_dir,
        "TC-999.yaml",
        {
            "id": "TC-999",
            "scenarios": [
                {"id": "TC-999.S01", "status": "green"},
                {"id": "TC-999.S02", "status": "red", "title": "边界未覆盖"},
            ],
        },
    )
    result = case_baseline.check_ready(case_dir)
    check(result["ok"] is False, "red scenario blocks claim")
    check(result["red_ids"] == ["TC-999.S02"], f"red ids {result['red_ids']}")
    check("TC-999.S02" in result["message"], "message points to red scenario id")
    raised = False
    try:
        case_baseline.ensure_ready(case_dir)
    except case_baseline.CaseNotReadyError as exc:
        raised = True
        check("TC-999.S02" in str(exc), "exception names red scenario")
    check(raised, "ensure_ready raises")
    update_yaml(case_dir / "TC-999.yaml", scenarios=[{"id": "TC-999.S01", "status": "green"}])
    check(case_baseline.check_ready(case_dir)["ok"] is True, "all green allows claim")
    workflow_cases = [ROOT / "cases" / "workflow" / f"TC-{n}.yaml" for n in range(132, 140)]
    real_ready = case_baseline.check_ready(workflow_cases)
    check(real_ready["ok"] is True and not real_ready["red_ids"], "real TC-132~TC-139 scenarios are all green after FINAL acceptance")


def test_tc134_s02_i1_grading_and_notify() -> None:
    now = dt.datetime(2026, 12, 21, 12, 0, tzinfo=dt.timezone.utc)
    # free-text grade -> R2 reject escalate, no veto
    item = build_c_item(TMP / "c_i1_freetext", incident={"grade": "严重故障"})
    result = engine.evaluate_gate(item, "I1", now=now)
    check(result["decision"] == "reject", f"free text grade expected reject, got {result['decision']}")
    check(findings(result)["I1.C1"]["state"] == "fail", "I1.C1 fail")
    check(result["failure_actions"] == ["R2"], f"failure actions {result['failure_actions']}")
    check("escalate" in result["actions"], "R2 escalate")
    check(result["vetoes"] == [], f"not announced no veto: {result['vetoes']}")
    check(any(e["id"] == "H14" for e in result["escalations"]), f"R2 mapped escalation: {result['escalations']}")
    # ungraded + recovery announced -> veto R1 terminate
    item = build_c_item(TMP / "c_i1_ungraded", incident={"grade": "", "recovery_announced": True})
    result = engine.evaluate_gate(item, "I1", now=now)
    check(result["decision"] == "terminate", f"ungraded announced expected terminate, got {result['decision']}")
    check(any(v["key"] == "R1" for v in result["vetoes"]), "I1 veto R1")
    # P0 notified after 45min -> veto R2 terminate
    item = build_c_item(
        TMP / "c_i1_p0_late",
        incident={"grade": "P0", "incident_at": "2026-12-21T10:00:00Z", "notified_at": "2026-12-21T10:45:00Z"},
    )
    result = engine.evaluate_gate(item, "I1", now=now)
    check(result["decision"] == "terminate", f"P0 late notify expected terminate, got {result['decision']}")
    check(findings(result)["I1.C4"]["state"] == "fail", "I1.C4 fail")
    check(any(v["key"] == "R2" for v in result["vetoes"]), "I1 veto R2")
    # P1 notified after 3h -> R2 reject escalate (no veto)
    item = build_c_item(
        TMP / "c_i1_p1_late",
        incident={"grade": "P1", "incident_at": "2026-12-21T10:00:00Z", "notified_at": "2026-12-21T13:00:00Z"},
    )
    result = engine.evaluate_gate(item, "I1", now=now)
    check(result["decision"] == "reject", f"P1 late notify expected reject, got {result['decision']}")
    check(findings(result)["I1.C4"]["state"] == "fail", "I1.C4 fail P1")
    check(findings(result)["I1.C1"]["state"] == "pass", "I1.C1 pass P1")
    check(findings(result)["I1.C3"]["state"] == "pass", "I1.C3 pass P1")
    check(result["vetoes"] == [], "P1 late no veto")
    check(result["failure_actions"] == ["R2"], "P1 late R2")
    # P2 grade passes even without notification timing
    item = build_c_item(TMP / "c_i1_p2", incident={"grade": "P2"})
    result = engine.evaluate_gate(item, "I1", now=now)
    check(result["decision"] == "pass", f"P2 expected pass, got {result['decision']} {result['checks']}")


def test_tc134_s03_h15_rca_overdue() -> None:
    now = dt.datetime(2026, 12, 22, 11, 0, tzinfo=dt.timezone.utc)
    # rca missing and incident 25h ago -> H15
    item = build_c_item(TMP / "c_i3_h15", incident={"incident_at": "2026-12-21T10:00:00Z"})
    (item / "C" / "rca.md").unlink()
    result = engine.evaluate_gate(item, "I3", now=now)
    check(result["decision"] == "reject", f"missing rca expected reject (no veto), got {result['decision']}")
    check(findings(result)["I3.C1"]["state"] == "fail", "I3.C1 fail")
    check(findings(result)["I3.C1"]["failure_action"] == "R2", "I3.C1 R2")
    check(any(e["id"] == "H15" for e in result["escalations"]), f"H15 expected: {result['escalations']}")
    meta = engine.read_escalation(item, "H15")
    definition = escalation_def("H15", load_asset())
    check(meta["target"] == definition["target"] and meta["deadline_hours"] == 24, "H15 fields")
    check("不得 done" in meta["timeout_default"], "H15 default not done")
    check(result["decision"] != "pass", "H15 blocks done")
    # boundary: exactly 24h with valid rca passes
    item = build_c_item(TMP / "c_i3_boundary", incident={"incident_at": "2026-12-21T11:00:00Z"})
    result = engine.evaluate_gate(item, "I3", now=now)
    check(findings(result)["I3.C1"]["state"] == "pass", f"I3.C1 at 24h should pass: {findings(result)['I3.C1']}")
    check(result["decision"] == "pass", f"valid C rca expected pass, got {result['decision']} {result['checks']} {result['vetoes']}")
    # over 24h even with valid rca -> I3.C1 fail -> H15
    item = build_c_item(TMP / "c_i3_over", incident={"incident_at": "2026-12-21T10:59:59Z"})
    result = engine.evaluate_gate(item, "I3", now=now)
    check(findings(result)["I3.C1"]["state"] == "fail", "I3.C1 fails past 24h")
    check(any(e["id"] == "H15" for e in result["escalations"]), "H15 opened past 24h")
    # tampered incident_at: after I1/I2 events, rewriting incident_at to now must not wash away RCA overdue
    item = build_c_item(TMP / "c_i3_tamper", incident={"incident_at": "2026-12-21T10:00:00Z"})
    (item / "C" / "rca.md").unlink()
    t1 = dt.datetime(2026, 12, 21, 10, 30, tzinfo=dt.timezone.utc)
    engine.evaluate_gate(item, "I1", now=t1)
    engine.evaluate_gate(item, "I2", now=t1 + dt.timedelta(hours=1))
    update_yaml(item / "C" / "incident.yaml", incident_at="2026-12-22T11:00:00Z")
    write_md(item, "C/rca.md", {"timeline": [], **t18(STAMP)}, "## timeline\n\n补写。\n")
    result = engine.evaluate_gate(item, "I3", now=now)
    check(result["incident_at_tampered"] is True, "incident_at tamper detected")
    check(findings(result)["I3.C1"]["state"] == "fail", "tampered incident_at keeps I3.C1 fail")
    check(findings(result)["I3.C1"]["reason"] == "incident_at_tampered", "reason names tamper")
    check(result["decision"] != "pass" and any(e["id"] == "H15" for e in result["escalations"]), "tamper still escalates H15")
    check(gate_record(item, "I3").get("incident_at_tampered") is True, "gate record flags tamper")


def test_tc134_s04_h16_root_cause() -> None:
    now = dt.datetime(2026, 12, 21, 12, 0, tzinfo=dt.timezone.utc)
    # human_error without systemic cause -> veto R1 terminate + H16
    item = build_c_item(
        TMP / "c_i3_human",
        rca={"root_cause": {"type": "human_error", "summary": "研发疏忽"}, "systemic_cause": ""},
    )
    result = engine.evaluate_gate(item, "I3", now=now)
    check(result["decision"] == "terminate", f"human error expected terminate, got {result['decision']}")
    check(findings(result)["I3.C6"]["state"] == "fail", "I3.C6 fail")
    check(any(v["key"] == "R1" for v in result["vetoes"]), "I3 veto R1")
    meta = engine.read_escalation(item, "H16")
    definition = escalation_def("H16", load_asset())
    check(meta["target"] == definition["target"] and meta["deadline_hours"] == 24, "H16 fields")
    check("挂 conditional" in meta["timeout_default"] and "不得 done" in meta["timeout_default"], "H16 default not done")
    check(result["decision"] != "conditional" and result["decision"] != "pass", "veto beats conditional")
    # human_error with systemic cause -> R2 reject + H16 (no veto)
    item = build_c_item(
        TMP / "c_i3_human_systemic",
        rca={"root_cause": {"type": "human_error", "summary": "研发疏忽"}, "systemic_cause": "缺少回归门禁"},
    )
    result = engine.evaluate_gate(item, "I3", now=now)
    check(result["decision"] == "reject", f"human error with systemic expected reject, got {result['decision']}")
    check(result["vetoes"] == [], f"systemic given no veto: {result['vetoes']}")
    check(result["failure_actions"] == ["R2"], "I3.C6 R2")
    check(any(e["id"] == "H16" for e in result["escalations"]), "H16 via R2 mapping")
    # repeat within 30d without process change -> veto R2 terminate
    item = build_c_item(
        TMP / "c_i3_repeat",
        incident={"repeat_within_30d": True},
        rca={"process_changed": False},
    )
    result = engine.evaluate_gate(item, "I3", now=now)
    check(result["decision"] == "terminate", f"repeat expected terminate, got {result['decision']}")
    check(any(v["key"] == "R2" for v in result["vetoes"]), "I3 veto R2")
    check(findings(result)["I3.C5"]["state"] == "fail", "I3.C5 fail")


def test_tc134_s05_i2_reviewers_and_observation() -> None:
    now = dt.datetime(2026, 12, 21, 12, 0, tzinfo=dt.timezone.utc)
    # single reviewer -> I2.C4 R2 reject escalate
    item = build_c_item(TMP / "c_i2_single", incident={"reviewers": [{"name": "alice"}], "submitter": "alice"})
    result = engine.evaluate_gate(item, "I2", now=now)
    check(result["decision"] == "reject", f"single reviewer expected reject, got {result['decision']}")
    check(findings(result)["I2.C4"]["state"] == "fail", "I2.C4 fail")
    check(result["failure_actions"] == ["R2"] and "escalate" in result["actions"], "I2.C4 R2 escalate")
    check(result["vetoes"] == [], "not closed no veto")
    # reviewer equals submitter with 2 reviewers -> still fail
    item = build_c_item(
        TMP / "c_i2_self_review",
        incident={"reviewers": [{"name": "alice"}, {"name": "carol"}], "submitter": "carol"},
    )
    result = engine.evaluate_gate(item, "I2", now=now)
    check(findings(result)["I2.C4"]["state"] == "fail", "reviewer == submitter fails I2.C4")
    # closed with 30min observation -> veto R1 terminate
    item = build_c_item(TMP / "c_i2_closed", incident={"closed": True}, fix={"observed_minutes": 30})
    result = engine.evaluate_gate(item, "I2", now=now)
    check(result["decision"] == "terminate", f"closed early expected terminate, got {result['decision']}")
    check(any(v["key"] == "R1" for v in result["vetoes"]), "I2 veto R1")
    check(findings(result)["I2.C3"]["state"] == "fail", "I2.C3 fail")
    # not closed with 30min observation -> reject R1 rework only
    item = build_c_item(TMP / "c_i2_short", incident={"closed": False}, fix={"observed_minutes": 30})
    result = engine.evaluate_gate(item, "I2", now=now)
    check(result["decision"] == "reject", f"short observation expected reject, got {result['decision']}")
    check(result["vetoes"] == [], "not closed no veto R1")
    check(result["failure_actions"] == ["R1"] and "rework" in result["actions"], "I2.C3 R1 rework")


def build_d_item(
    root: Path,
    *,
    clauses: dict | None = None,
    evidence_index: dict | None = None,
    ledger: dict | None = None,
    evidence_files: dict[str, dict] | None = None,
) -> Path:
    item_dir = Path(root)
    item_dir.mkdir(parents=True, exist_ok=True)
    write_yaml(
        item_dir,
        "item.yaml",
        {
            "id": "wi-sample-d",
            "title": "示例合规与技术债事项",
            "workflow_key": "d_compliance_debt_driven",
            "status": "in_progress",
            "level": "L1",
            "owner": {"human": "owner@example.com"},
            "data_change": False,
            "sensitivity": {"funds": False, "permission": False, "data": False},
            "debt": False,
            "ts": STAMP,
            "version": "2.0",
            "producer": "compliance",
            "created_at": STAMP,
        },
    )
    clause_default = {
        "clauses": [
            {"id": "CL-1", "kind": "must", "mapped_to": "D/evidence/files/e1.yaml", "risk_if_not": "监管处罚", "owner": "合规甲", "window": "上线前", "evidence": "D/evidence/files/e1.yaml"},
            {"id": "CL-2", "kind": "should", "mapped_to": "D/evidence/files/e2.yaml", "risk_if_not": "审计不符", "owner": "合规乙", "window": "季度", "evidence": "D/evidence/files/e2.yaml"},
            {"id": "CL-3", "kind": "optional", "mapped_to": "S9/retro.md", "risk_if_not": "无", "owner": "合规丙", "window": "年度", "evidence": "D/evidence/files/e2.yaml"},
        ],
        "out_of_scope": [],
        "out_of_scope_signed": True,
        **t18(STAMP),
        **(clauses or {}),
    }
    write_yaml(item_dir, "D/clauses.yaml", clause_default)
    for rel, payload in (evidence_files if evidence_files is not None else {
        "D/evidence/files/e1.yaml": {"note": "证据一", **t18(STAMP)},
        "D/evidence/files/e2.yaml": {"note": "证据二", **t18(STAMP)},
    }).items():
        write_yaml(item_dir, rel, payload)
    index = {
        "items": [
            {"id": "E1", "file": "D/evidence/files/e1.yaml", "reviewer": "alice", "producer": "bob"},
            {"id": "E2", "file": "D/evidence/files/e2.yaml", "reviewer": "carol", "producer": "dave"},
        ],
        **t18(STAMP),
        **(evidence_index or {}),
    }
    write_yaml(item_dir, "D/evidence/index.yaml", index)
    ledger_doc = {
        "entries": [{"id": "L1", "owner": "合规甲", "next_review_date": "2027-01-15"}],
        **t18(STAMP),
        **(ledger or {}),
    }
    write_yaml(item_dir, "D/ledger.yaml", ledger_doc)
    return item_dir


def test_tc135_s02_g1d_clauses() -> None:
    now = dt.datetime(2026, 12, 22, 5, 0, tzinfo=dt.timezone.utc)
    item = build_d_item(TMP / "d_g1d_ok")
    result = engine.evaluate_gate(item, "G1d", now=now)
    check(result["decision"] == "pass", f"G1d positive expected pass, got {result['decision']} {result['checks']} {result['vetoes']}")
    # mapped_to empty -> veto R1 terminate
    clauses = read_yaml(TMP / "d_g1d_ok" / "D" / "clauses.yaml")
    clauses["clauses"][0]["mapped_to"] = ""
    item = build_d_item(TMP / "d_g1d_unmapped", clauses=clauses)
    result = engine.evaluate_gate(item, "G1d", now=now)
    check(result["decision"] == "terminate", f"unmapped expected terminate, got {result['decision']}")
    check(any(v["key"] == "R1" for v in result["vetoes"]), "G1d veto R1")
    check(findings(result)["G1d.C1"]["state"] == "fail", "G1d.C1 fail")
    # must without owner -> veto R2 terminate
    clauses = read_yaml(TMP / "d_g1d_ok" / "D" / "clauses.yaml")
    clauses["clauses"][0]["owner"] = ""
    item = build_d_item(TMP / "d_g1d_no_owner", clauses=clauses)
    result = engine.evaluate_gate(item, "G1d", now=now)
    check(result["decision"] == "terminate", f"must no owner expected terminate, got {result['decision']}")
    check(any(v["key"] == "R2" for v in result["vetoes"]), "G1d veto R2")
    check(findings(result)["G1d.C3"]["state"] == "fail", "G1d.C3 fail")
    # must missing risk_if_not only -> R1 reject no veto
    clauses = read_yaml(TMP / "d_g1d_ok" / "D" / "clauses.yaml")
    clauses["clauses"][0]["risk_if_not"] = ""
    item = build_d_item(TMP / "d_g1d_no_risk", clauses=clauses)
    result = engine.evaluate_gate(item, "G1d", now=now)
    check(result["decision"] == "reject", f"missing risk_if_not expected reject, got {result['decision']}")
    check(findings(result)["G1d.C2"]["state"] == "fail", "G1d.C2 fail")
    check(result["vetoes"] == [], f"no veto when owner ok: {result['vetoes']}")
    check(result["failure_actions"] == ["R1"] and "rework" in result["actions"], "risk_if_not R1 rework")
    # missing kind class -> G1d.C2 fail reject
    clauses = read_yaml(TMP / "d_g1d_ok" / "D" / "clauses.yaml")
    clauses["clauses"] = [c for c in clauses["clauses"] if c["kind"] != "optional"]
    item = build_d_item(TMP / "d_g1d_missing_kind", clauses=clauses)
    result = engine.evaluate_gate(item, "G1d", now=now)
    check(result["decision"] == "reject", f"missing kind expected reject, got {result['decision']}")
    check(findings(result)["G1d.C2"]["state"] == "fail", "G1d.C2 missing kind fail")
    # out_of_scope nonempty unsigned -> veto R3 terminate (TC-135.S04)
    clauses = read_yaml(TMP / "d_g1d_ok" / "D" / "clauses.yaml")
    clauses["out_of_scope"] = ["夹带的非必要需求：导出全部用户手机号"]
    clauses["out_of_scope_signed"] = False
    item = build_d_item(TMP / "d_g1d_scope", clauses=clauses)
    update_yaml(item / "item.yaml", debt=True)
    result = engine.evaluate_gate(item, "G1d", now=now)
    check(result["decision"] == "terminate", f"out_of_scope unsigned expected terminate, got {result['decision']}")
    check(any(v["key"] == "R3" for v in result["vetoes"]), "G1d veto R3")
    check(findings(result)["G1d.C4"]["state"] == "fail", "G1d.C4 fail")


def test_tc135_s03_e1_evidence_and_ledger() -> None:
    now = dt.datetime(2026, 12, 22, 5, 0, tzinfo=dt.timezone.utc)
    item = build_d_item(TMP / "d_e1_ok")
    result = engine.evaluate_gate(item, "E1", now=now)
    check(result["decision"] == "pass", f"E1 positive expected pass, got {result['decision']} {result['checks']} {result['vetoes']}")
    # reviewer == producer -> veto R1 terminate
    index = read_yaml(TMP / "d_e1_ok" / "D" / "evidence" / "index.yaml")
    index["items"][0]["reviewer"] = "bob"
    item = build_d_item(TMP / "d_e1_self_review", evidence_index=index)
    result = engine.evaluate_gate(item, "E1", now=now)
    check(result["decision"] == "terminate", f"self review expected terminate, got {result['decision']}")
    check(any(v["key"] == "R1" for v in result["vetoes"]), "E1 veto R1")
    check(findings(result)["E1.C4"]["state"] == "fail", "E1.C4 fail")
    # screenshot only without ts/version -> veto R2 terminate
    item = build_d_item(
        TMP / "d_e1_screenshot",
        evidence_index={
            "items": [
                {"id": "E1", "file": "D/evidence/files/shot.txt", "reviewer": "alice", "producer": "bob", "screenshot_only": True}
            ]
        },
        evidence_files={"D/evidence/files/shot.txt": {"note": "截图", "producer": "bob"}},
    )
    result = engine.evaluate_gate(item, "E1", now=now)
    check(result["decision"] == "terminate", f"screenshot missing version expected terminate, got {result['decision']}")
    check(any(v["key"] == "R2" for v in result["vetoes"]), "E1 veto R2")
    # mapping missing -> E1.C1 R1 reject rework, no veto
    clauses = read_yaml(TMP / "d_e1_ok" / "D" / "clauses.yaml")
    clauses["clauses"][0].pop("evidence", None)
    item = build_d_item(TMP / "d_e1_unmapped_evidence", clauses=clauses)
    result = engine.evaluate_gate(item, "E1", now=now)
    check(result["decision"] == "reject", f"missing evidence mapping expected reject, got {result['decision']}")
    check(findings(result)["E1.C1"]["state"] == "fail", "E1.C1 fail")
    check(result["vetoes"] == [], f"mapping missing no veto: {result['vetoes']}")
    check(result["failure_actions"] == ["R1"] and "rework" in result["actions"], "mapping missing R1 rework")
    # ledger missing next_review_date not overdue -> R1 reject
    ledger = read_yaml(TMP / "d_e1_ok" / "D" / "ledger.yaml")
    ledger["entries"] = [{"id": "L1", "owner": "合规甲", "next_review_date": ""}]
    item = build_d_item(TMP / "d_e1_ledger_missing", ledger=ledger)
    result = engine.evaluate_gate(item, "E1", now=now)
    check(result["decision"] == "reject", f"ledger missing expected reject, got {result['decision']}")
    check(findings(result)["E1.C3"]["state"] == "fail", "E1.C3 fail")
    check(result["vetoes"] == [], f"not overdue no veto: {result['vetoes']}")
    check(result["failure_actions"] == ["R1"] and "rework" in result["actions"], "ledger missing R1 rework")
    # ledger overdue unreviewed -> veto R3 terminate
    ledger["entries"] = [{"id": "L1", "owner": "合规甲", "next_review_date": "2026-01-01"}]
    item = build_d_item(TMP / "d_e1_ledger_overdue", ledger=ledger)
    result = engine.evaluate_gate(item, "E1", now=now)
    check(result["decision"] == "terminate", f"ledger overdue expected terminate, got {result['decision']}")
    check(any(v["key"] == "R3" for v in result["vetoes"]), "E1 veto R3")
    check(findings(result)["E1.C3"]["state"] == "fail", "E1.C3 overdue fail")


def test_tc135_s05_h2_h5_l1() -> None:
    now = dt.datetime(2026, 12, 23, 1, 0, tzinfo=dt.timezone.utc)
    item = fresh_sample()
    update_yaml(
        item / "item.yaml",
        level="L3",
        drop_table=True,
        sensitivity={"funds": False, "permission": False, "data": False},
    )
    result = capabilities.apply_level(item, "L3", now=now, persist=True)
    check(result["risk_cap"] == "L1" and result["level"] == "L1", f"irreversible caps L1: {result}")
    check(result["refused"] is True, "requested L3 > L1 refused")
    check("H2" in result["escalations"] and "H11" in result["escalations"], f"escalations {result['escalations']}")
    h2 = engine.read_escalation(item, "H2")
    definition = escalation_def("H2", load_asset())
    check(h2["target"] == definition["target"] and h2["deadline_hours"] == 4, "H2 fields")
    check(h2["timeout_default"] == "不动（保持当前状态）", "H2 default")
    item_doc = documents.load_doc(item, "item.yaml")
    check(item_doc["level"] == "L1", "item.level forced to L1")
    # external commitment -> H2 + H5 + H11, still L1
    item = fresh_sample()
    update_yaml(
        item / "item.yaml",
        level="L2",
        external_commitment=True,
        sensitivity={"funds": False, "permission": False, "data": False},
    )
    result = capabilities.apply_level(item, "L2", now=now, persist=True)
    check(result["level"] == "L1" and result["refused"], "external commitment caps L1")
    check({"H2", "H5", "H11"}.issubset(set(result["escalations"])), f"escalations {result['escalations']}")
    h5 = engine.read_escalation(item, "H5")
    definition5 = escalation_def("H5", load_asset())
    check(h5["target"] == definition5["target"] and h5["deadline_hours"] == definition5["deadline_hours"], "H5 fields")
    check(h5["timeout_default"] == "只出草稿（不发送）", "H5 default draft only")
    # regulator notice -> H5 too
    item = fresh_sample()
    update_yaml(item / "item.yaml", regulator_notice=True, sensitivity={"funds": False, "permission": False, "data": False})
    result = capabilities.apply_level(item, "L1", now=now, persist=True)
    check("H5" in result["escalations"] and "H2" in result["escalations"], "regulator notice H2/H5")
    check(result["level"] == "L1", "regulator notice L1")


def test_tc138_s05_capabilities_degrade() -> None:
    now = dt.datetime(2026, 12, 22, 7, 0, tzinfo=dt.timezone.utc)
    # all missing -> cap L1, 7 degradations each with effect
    item = fresh_sample()
    write_caps(item, branch_protection=False, ci_pipeline=False, env_matrix=False, test_data=False, gray_release=False, monitoring=False, artifact_version=False)
    resolved = capabilities.resolve_level(item)
    check(resolved["capability_cap"] == "L1", f"all missing cap L1, got {resolved['capability_cap']}")
    check(resolved["effective_cap"] == "L1", "effective cap L1")
    check(len(resolved["degradations"]) == 7, f"7 degradations, got {len(resolved['degradations'])}")
    asset_caps = {c["key"]: c for c in load_asset()["capabilities"]}
    for degradation in resolved["degradations"]:
        check(degradation["effect"] == asset_caps[degradation["key"]]["if_missing"]["effect"], "effect matches asset")
    loaded = capabilities.load_capabilities(item)
    for key in asset_caps:
        check("present" in loaded[key] and "evidence" in loaded[key], f"capability {key} boolean + evidence link")
    # branch_protection false only -> cap L2 and G5.C6 manual record
    item = fresh_sample()
    write_caps(item, branch_protection=False)
    resolved = capabilities.resolve_level(item)
    check(resolved["capability_cap"] == "L2", f"branch missing cap L2, got {resolved['capability_cap']}")
    check(resolved["level"] == "L2", "level min(risk L2, cap L2)=L2")
    update_md(item / "S5" / "self-test.md", updates={"branch_manual_record": "人工核对：main 分支保护已核对并附本地记录"})
    update_yaml(item / "S5" / "branch.txt", protected=False)
    result = engine.evaluate_gate(item, "G5", now=now)
    checks = findings(result)
    check(checks["G5.C6"]["state"] == "pass", f"G5.C6 manual branch record pass: {checks['G5.C6']}")
    check("S5/self-test.md" in checks["G5.C6"]["accessed_evidence"], "G5.C6 degraded uses self-test record")
    check(result["decision"] == "pass", f"degraded G5 expected pass, got {result['decision']} {result['vetoes']}")
    update_md(item / "S5" / "self-test.md", remove=("branch_manual_record",))
    result2 = engine.evaluate_gate(item, "G5", now=now)
    check(findings(result2)["G5.C6"]["state"] == "fail", "G5.C6 fails without manual record")
    check(result2["decision"] == "reject", f"degraded G5 no record expected reject, got {result2['decision']}")
    # ci_pipeline false -> G5.C4 manual record
    item = fresh_sample()
    write_caps(item, ci_pipeline=False)
    result = engine.evaluate_gate(item, "G5", now=now)
    checks = findings(result)
    check(checks["G5.C4"]["state"] == "pass", f"G5.C4 manual ci record pass: {checks['G5.C4']}")
    check("S5/self-test.md" in checks["G5.C4"]["accessed_evidence"], "G5.C4 degraded uses self-test")
    check(result["decision"] == "pass", f"degraded ci G5 pass, got {result['decision']}")
    update_md(item / "S5" / "self-test.md", remove=("ci_manual_record",))
    result2 = engine.evaluate_gate(item, "G5", now=now)
    check(findings(result2)["G5.C4"]["state"] == "fail", "G5.C4 fails without manual ci record")
    check(result2["decision"] == "reject", "G5.C4 missing manual reject")
    # gray_release false -> G7.C3 manual record
    item = fresh_sample()
    write_caps(item, gray_release=False)
    result = engine.evaluate_gate(item, "G7", now=now)
    check(findings(result)["G7.C3"]["state"] == "pass", "G7.C3 manual gray record pass")
    check("S7/release.md" in findings(result)["G7.C3"]["accessed_evidence"], "G7.C3 degraded uses release.md")
    update_md(item / "S7" / "release.md", remove=("gray_manual_record",))
    result2 = engine.evaluate_gate(item, "G7", now=now)
    check(findings(result2)["G7.C3"]["state"] == "fail", "G7.C3 fails without gray_manual_record")
    # monitoring false -> G7.C2 fail + veto R1 terminate when released
    item = fresh_sample()
    write_caps(item, monitoring=False)
    update_yaml(item / "item.yaml", released=True)
    result = engine.evaluate_gate(item, "G7", now=now)
    check(findings(result)["G7.C2"]["state"] == "fail", "G7.C2 monitoring missing fails")
    check(result["decision"] == "terminate", f"monitoring missing released expected terminate, got {result['decision']}")
    check(any(v["key"] == "R1" for v in result["vetoes"]), "G7 veto R1 via monitoring")
    # artifact_version false -> cap L1
    item = fresh_sample()
    write_caps(item, artifact_version=False)
    resolved = capabilities.resolve_level(item)
    check(resolved["capability_cap"] == "L1" and resolved["effective_cap"] == "L1", "artifact missing cap L1")
    check(resolved["level"] == "L1", "artifact missing level L1")


def _md_front_only(path: Path) -> None:
    return None


def preflight_mutants() -> dict[str, callable]:
    def sc01(d: Path) -> None:
        update_yaml(d / "item.yaml", title=_DELETE)

    def sc02(d: Path) -> None:
        (d / "S9" / "actions.yaml").unlink()

    def sc03(d: Path) -> None:
        update_md(d / "S1" / "req-card.md", remove=("version",))

    def sc04(d: Path) -> None:
        (d / "gates" / "G3.yaml").unlink()

    def sc05(d: Path) -> None:
        update_yaml(d / "gates" / "G1.yaml", attempt=2)

    def sc06(d: Path) -> None:
        record = read_yaml(d / "gates" / "G6.yaml")
        record["approvals"] = [a for a in record["approvals"] if a.get("role") != "engineering"]
        save_yaml(d / "gates" / "G6.yaml", record)

    def sc07(d: Path) -> None:
        update_yaml(d / "item.yaml", level="L3")

    def sc08(d: Path) -> None:
        update_yaml(d / "S6" / "defects.yaml", open_p0=1)

    def sc09(d: Path) -> None:
        write_md(d, "escalations/H1.md", {"id": "H1", "status": "open"}, "## 已尝试动作\n- 注入\n")

    def sc10(d: Path) -> None:
        record = read_yaml(d / "gates" / "G1.yaml")
        record["decision"] = "terminate"
        record["vetoes"] = [{"key": "R1", "text": "注入", "trigger": "", "trigger_checks": []}]
        save_yaml(d / "gates" / "G1.yaml", record)

    def sc11(d: Path) -> None:
        write_yaml(d, "S2/cases.yaml", {"version": "v1", "locked_version": "v2", "frozen": False, "cases": [], **t18(STAMP)})

    def sc12(d: Path) -> None:
        update_yaml(d / "S6" / "exec.yaml", automation_coverage=_DELETE, total=20, passed=20)

    def sc13(d: Path) -> None:
        update_yaml(d / "item.yaml", manual_confirmations=_DELETE)

    def sc14(d: Path) -> None:
        update_yaml(d / "process" / "changes.yaml", files=["src/export.rs", "src/extra.rs"])

    def sc15(d: Path) -> None:
        update_yaml(d / "gates" / "G2.yaml", ts="2020-01-01T00:00:00Z")

    def sc16(d: Path) -> None:
        (d / "S5" / "rollback.sh").unlink()

    def sc17(d: Path) -> None:
        update_yaml(d / "S7" / "monitoring.yaml", alerts=[])

    def sc18(d: Path) -> None:
        update_md(d / "S7" / "release.md", updates={"changelog_updated": False})

    def sc19(d: Path) -> None:
        update_yaml(d / "archive-manifest.yaml", items=[])

    def sc20(d: Path) -> None:
        (d / "process" / "handbook.version").write_text("1.9\n", encoding="utf-8", newline="\n")

    return {
        "SC-01": sc01, "SC-02": sc02, "SC-03": sc03, "SC-04": sc04, "SC-05": sc05,
        "SC-06": sc06, "SC-07": sc07, "SC-08": sc08, "SC-09": sc09, "SC-10": sc10,
        "SC-11": sc11, "SC-12": sc12, "SC-13": sc13, "SC-14": sc14, "SC-15": sc15,
        "SC-16": sc16, "SC-17": sc17, "SC-18": sc18, "SC-19": sc19, "SC-20": sc20,
    }


def test_tc138_s06_preflight_20_violations() -> None:
    defs = {d["id"]: d for d in self_check_defs(load_asset())}
    check(sorted(defs) == [f"SC-{i:02d}" for i in range(1, 21)], "20 self-check definitions")
    for check_id, definition in defs.items():
        expected = "manual" if check_id == "SC-13" else ("script+cross_check" if check_id == "SC-14" else "script")
        check(definition["automation"] == expected, f"{check_id} automation {definition['automation']} != {expected}")
    mutants = preflight_mutants()
    for index, (sc_id, mutate) in enumerate(mutants.items()):
        global _count
        _count += 1
        item = TMP / f"mutant_{index:02d}_{sc_id}"
        shutil.copytree(BASE_A, item)
        mutate(item)
        result = run_preflight(item)
        target = next(c for c in result["checks"] if c["id"] == sc_id)
        check(not target["ok"], f"{sc_id} violation not detected: {target}")
        for other in result["checks"]:
            if other["id"] == "SC-13":
                check(other["automation"] == "manual", "SC-13 reported as manual")
        proc = subprocess.run([PY, str(ROOT / "scripts" / "preflight.py"), str(item)], capture_output=True, text=True, cwd=ROOT)
        check(proc.returncode != 0, f"{sc_id} mutant must exit non-zero, got {proc.returncode}")
        check(sc_id in proc.stdout, f"{sc_id} mutant output must name {sc_id}")
        check(f"{sc_id} FAIL" in proc.stdout, f"{sc_id} mutant line must be FAIL: {proc.stdout[:400]}")


def test_metrics_read_only() -> None:
    item = fresh_sample()
    before = {
        p.relative_to(item).as_posix(): p.read_bytes()
        for p in sorted(item.rglob("*"))
        if p.is_file()
    }
    snapshot = metrics.compute_metrics(item)
    after = {
        p.relative_to(item).as_posix(): p.read_bytes()
        for p in sorted(item.rglob("*"))
        if p.is_file()
    }
    check(before == after, "compute_metrics must be read-only")
    check(sorted(snapshot) == [f"M-{i:02d}" for i in range(1, 9)], f"8 metric ids {sorted(snapshot)}")
    for metric_id, payload in snapshot.items():
        check(payload["value"] is not None, f"{metric_id} value present: {payload}")
        check(payload["key"] and payload["name"] and payload["target"], f"{metric_id} metadata")
    check(snapshot["M-01"]["value"] == 1.0, f"M-01 expected 1.0: {snapshot['M-01']}")
    check(snapshot["M-02"]["value"] == 0.0, f"M-02 expected 0.0: {snapshot['M-02']}")
    check(snapshot["M-04"]["value"] == 0.0, f"M-04 expected 0.0: {snapshot['M-04']}")
    check(snapshot["M-05"]["value"] == 1.0, "M-05 no escalation => 1.0")
    check(snapshot["M-06"]["value"] == 1.0, "M-06 evidence complete")
    check(abs(snapshot["M-07"]["value"] - 0.75) < 1e-9, "M-07 automation coverage")
    check(snapshot["M-08"]["value"] == 1.0, "M-08 empty rollbacks => 1.0")
    # 5xx after some rework & escalation closed late
    item = fresh_sample()
    update_md(item / "S1" / "req-card.md", remove=("target_user",))
    base = dt.datetime(2026, 12, 22, 3, 0, tzinfo=dt.timezone.utc)
    engine.evaluate_gate(item, "G1", now=base)
    engine.evaluate_gate(item, "G1", now=base + dt.timedelta(minutes=30))
    snap = metrics.compute_metrics(item)
    check(snap["M-02"]["value"] is not None and snap["M-02"]["value"] > 0, "M-02 rework rate positive")
    check(snap["M-05"]["value"] == 0.0, "M-05 open escalation counts unresolved")


TESTS = [
    ("asset_binding_and_expressions", test_asset_binding_and_expressions),
    ("sample_positive_preflight_and_cli", test_sample_positive_preflight_and_cli),
    ("tc138_s01_four_states", test_tc138_s01_four_states),
    ("tc132_s02_tc138_s02_attempt_h1_h7", test_tc132_s02_and_tc138_s02_attempt_h1_h7),
    ("tc138_s03_r1_r2_r3", test_tc138_s03_r1_r2_r3),
    ("tc138_s04_escalation_contract", test_tc138_s04_escalation_contract),
    ("tc132_s03_g2_sensitive_and_vetoes", test_tc132_s03_g2_sensitive_and_vetoes),
    ("tc132_s04_g4_rollback_and_vetoes", test_tc132_s04_g4_rollback_and_vetoes),
    ("tc132_s05_g5_smoke_veto", test_tc132_s05_g5_smoke_veto_and_uncroppable),
    ("tc132_s06_conditional_supplement", test_tc132_s06_conditional_supplement_expiry),
    ("tc132_s07_t18_and_handbook_drift", test_tc132_s07_t18_and_handbook_drift),
    ("tc132_s09_h11_level_exceed", test_tc132_s09_h11_level_exceed),
    ("tc133_s02_g2c_cases", test_tc133_s02_g2c_cases),
    ("tc133_s03_skip_g5_g6c_c5_c6", test_tc133_s03_skip_g5_g6c_c5_c6),
    ("tc133_s04_g6c_c4", test_tc133_s04_g6c_c4_skipped_and_marked),
    ("tc133_s05_red_cases", test_tc133_s05_red_cases_block_claim),
    ("tc134_s02_i1", test_tc134_s02_i1_grading_and_notify),
    ("tc134_s03_h15", test_tc134_s03_h15_rca_overdue),
    ("tc134_s04_h16", test_tc134_s04_h16_root_cause),
    ("tc134_s05_i2", test_tc134_s05_i2_reviewers_and_observation),
    ("tc135_s02_g1d", test_tc135_s02_g1d_clauses),
    ("tc135_s03_e1", test_tc135_s03_e1_evidence_and_ledger),
    ("tc135_s05_h2_h5_l1", test_tc135_s05_h2_h5_l1),
    ("tc138_s05_capabilities", test_tc138_s05_capabilities_degrade),
    ("tc138_s06_preflight_20_violations", test_tc138_s06_preflight_20_violations),
    ("metrics_read_only", test_metrics_read_only),
]


def main() -> int:
    for name, func in TESTS:
        try:
            func()
        except Exception as exc:  # noqa: BLE001
            errors.append(f"{name}: {exc}\n{traceback.format_exc(limit=4)}")
            print(f"FAIL {name}: {exc}")
        else:
            passed_tests.append(name)
            print(f"PASS {name}")
    print(f"\nworkflow engine tests: {len(passed_tests)}/{len(TESTS)} passed")
    if errors:
        print("\n".join(errors))
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
