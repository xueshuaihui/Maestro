"""Built-in workflow gate decision engine (handbook §1/§5/§8/§10).

Four-state decision
-------------------
``pass``         every auto check passed (expression true + T18 evidence) and every
                 human check is signed.
``conditional``  every auto check passed, at least one human check is unsigned
                 (``G6.C6``); no signature is fabricated; a 24h supplement list is
                 attached and release is not allowed.
``reject``       no veto hit, at least one auto check failed; failure actions are
                 dispatched from the check definition (R1 rework / R2 escalate /
                 R3 rollback).  R1 consumes the gate rework budget (2 reworks).
``terminate``    any gate veto item triggered.  Veto always wins over R1/R2/R3 and
                 over human signatures and can never be released by rework.

Escalations
-----------
* ``H1``  opened when an R1 failure happens after the 2-rework budget is exhausted
          (``attempt > 2``).
* ``H7``  opened when the same check fails three judgments in a row
          (initial fail + two failed repairs); that check is marked ``blocked``.
* R2 failures open the mapped escalation (``R2_CHECK_ESCALATION``); when the
  handbook leaves a check without an explicit takeover point an explicit S3-I
  baseline mapping is used (documented in docs/10 and docs/iterations/M3-session.md).
* Veto hits open ``VETO_ESCALATION`` mapped escalation (``VETO-I3.R1`` -> ``H16``).

Every escalation sheet is written to ``escalations/<ESC_ID>.md`` with the
handbook values for target / deadline_hours / timeout_default verbatim.
"""
from __future__ import annotations

import datetime as dt
import json
from pathlib import Path
from typing import Any

import yaml

from . import capabilities as caps_mod
from . import documents, expr
from .asset import (
    checks_for_gate,
    escalation_def,
    gate_skippable,
    gates_by_id,
    load_asset,
    veto_for_gate,
    workflows_by_key,
)

ENGINE_NAME = "maestro-workflow-engine/1.0"
DEFAULT_SUPPLEMENT_HOURS = 24

# Checks whose R2 failure maps to a specific takeover point (H1-H17).
# I3.C1 -> H15 (RCA > 24h), I3.C6 -> H16 (root cause on human error), G2.C5 -> H9
# (sensitive compliance pre-review); incident-quality checks map to the incident
# takeover point H14; G6c contract checks fall back to H1 (scope decision by
# 研发负责人与产品负责人).  The handbook v2.0 text does not ship with the repo;
# this table is the explicit S3-I baseline.
R2_CHECK_ESCALATION = {
    "I3.C1": "H15",
    "I3.C6": "H16",
    "G2.C5": "H9",
    "I1.C1": "H14",
    "I1.C2": "H14",
    "I1.C4": "H14",
    "I2.C4": "H14",
    "G6c.C4": "H1",
    "G6c.C5": "H1",
    "G6c.C6": "H1",
    "G1d.C1": "H8",
    "G1d.C3": "H8",
    "G1d.C4": "H8",
}

VETO_ESCALATION = {
    "VETO-I3.R1": "H16",
}

NON_EVIDENCE_FILES = {
    "item.yaml",
    "log.jsonl",
    "preflight.out",
    "process/evidence-meta.yaml",
    "process/capabilities.yaml",
    "process/handbook.version",
    "process/changes.yaml",
    "process/commits.yaml",
}
NON_EVIDENCE_PREFIXES = ("gates/", "escalations/")


class EngineError(Exception):
    pass


class LogInconsistencyError(EngineError):
    pass


# --------------------------------------------------------------------------- #
# small helpers
# --------------------------------------------------------------------------- #
def iso_ts(value: dt.datetime | None = None) -> str:
    stamp = value or dt.datetime.now(dt.timezone.utc)
    if stamp.tzinfo is None:
        stamp = stamp.replace(tzinfo=dt.timezone.utc)
    return stamp.astimezone(dt.timezone.utc).replace(microsecond=0).isoformat().replace("+00:00", "Z")


def is_evidence_path(rel: str) -> bool:
    clean = str(rel).replace("\\", "/").split("#", 1)[0].lstrip("./")
    if not clean:
        return False
    if clean in NON_EVIDENCE_FILES:
        return False
    if any(clean.startswith(prefix) for prefix in NON_EVIDENCE_PREFIXES):
        return False
    return True


def handbook_version(item_dir: Path | str) -> str:
    path = Path(item_dir) / "process" / "handbook.version"
    if path.is_file():
        text = path.read_text(encoding="utf-8").strip()
        if text:
            return text
    handbook = load_asset().get("handbook", {})
    return str(handbook.get("version", "2.0"))


def _read_yaml(path: Path) -> dict[str, Any] | None:
    if not path.is_file():
        return None
    try:
        loaded = yaml.safe_load(path.read_text(encoding="utf-8"))
    except yaml.YAMLError:
        return None
    return loaded if isinstance(loaded, dict) else None


def _write_yaml(path: Path, payload: dict[str, Any]) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(yaml.safe_dump(payload, sort_keys=False, allow_unicode=True), encoding="utf-8", newline="\n")


def gate_file(item_dir: Path | str, gate_id: str) -> Path:
    return Path(item_dir) / "gates" / f"{gate_id}.yaml"


def read_gate_record(item_dir: Path | str, gate_id: str) -> dict[str, Any] | None:
    return _read_yaml(gate_file(item_dir, gate_id))


def read_log(item_dir: Path | str) -> list[dict[str, Any]]:
    path = Path(item_dir) / "log.jsonl"
    if not path.is_file():
        return []
    entries: list[dict[str, Any]] = []
    for line in path.read_text(encoding="utf-8").splitlines():
        line = line.strip()
        if not line:
            continue
        try:
            payload = json.loads(line)
        except json.JSONDecodeError:
            continue
        if isinstance(payload, dict):
            entries.append(payload)
    return entries


def append_log(item_dir: Path | str, entry: dict[str, Any]) -> None:
    path = Path(item_dir) / "log.jsonl"
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("a", encoding="utf-8", newline="\n") as handle:
        handle.write(json.dumps(entry, ensure_ascii=False, sort_keys=False) + "\n")


def gate_history(item_dir: Path | str, gate_id: str) -> list[dict[str, Any]]:
    return [e for e in read_log(item_dir) if e.get("event") == "gate.evaluated" and e.get("gate_id") == gate_id]


def blocked_checks_from_log(item_dir: Path | str, gate_id: str) -> set[str]:
    blocked: set[str] = set()
    for entry in read_log(item_dir):
        if entry.get("event") == "check.blocked" and entry.get("gate_id") == gate_id:
            cid = entry.get("check_id")
            if cid:
                blocked.add(str(cid))
    return blocked


# --------------------------------------------------------------------------- #
# escalation sheets
# --------------------------------------------------------------------------- #
def _escalation_meta_defaults(esc: dict[str, Any]) -> dict[str, Any]:
    return {
        "id": esc["id"],
        "title": esc["title"],
        "target": esc["target"],
        "deadline_hours": esc["deadline_hours"],
        "timeout_default": esc["timeout_default"],
        "stops_downstream": bool(esc.get("stops_downstream", True)),
        "trigger": esc.get("trigger", ""),
        "refs": list(esc.get("refs") or []),
    }


def _split_front_matter(text: str) -> tuple[dict[str, Any], str]:
    if text.startswith("---"):
        lines = text.splitlines()
        for idx in range(1, len(lines)):
            if lines[idx].strip() in ("---", "..."):
                front = "\n".join(lines[1:idx])
                body = "\n".join(lines[idx + 1 :])
                loaded = yaml.safe_load(front) or {}
                return (loaded if isinstance(loaded, dict) else {}), body
    return {}, text


def read_escalation(item_dir: Path | str, escalation_id: str) -> dict[str, Any] | None:
    path = Path(item_dir) / "escalations" / f"{escalation_id}.md"
    if not path.is_file():
        return None
    meta, body = _split_front_matter(path.read_text(encoding="utf-8"))
    meta["_body"] = body
    meta["_path"] = str(path)
    return meta


def open_escalation(
    item_dir: Path | str,
    escalation_id: str,
    *,
    gate_id: str | None = None,
    check_id: str | None = None,
    reason: str = "",
    attempted: list[str] | None = None,
    decision_needed: list[str] | None = None,
    now: dt.datetime | None = None,
    persist: bool = True,
) -> dict[str, Any]:
    """Create (or refresh) ``escalations/<ESC_ID>.md`` from the asset escalation table."""
    item_dir = Path(item_dir)
    definition = escalation_def(escalation_id, load_asset())
    if definition is None:
        raise EngineError(f"unknown escalation id {escalation_id}")
    stamp = iso_ts(now)
    existing = read_escalation(item_dir, escalation_id)
    opened_at = existing.get("opened_at") if existing and existing.get("opened_at") else stamp
    meta = _escalation_meta_defaults(definition)
    meta.update(
        {
            "opened_at": opened_at,
            "status": existing.get("status", "open") if existing else "open",
            "gate_id": gate_id or (existing.get("gate_id") if existing else ""),
            "check_id": check_id or (existing.get("check_id") if existing else ""),
            "reason": reason or (existing.get("reason") if existing else ""),
            "updated_at": stamp,
        }
    )
    attempted_items = list(attempted or []) or (
        [existing.get("reason")] if existing and existing.get("reason") else [reason or "已记录触发条件"]
    )
    decision_items = list(decision_needed or []) or [
        f"请 {definition['target']} 在 {definition['deadline_hours']} 小时内答复"
    ]
    body_lines = [
        f"# {definition['id']} {definition['title']}",
        "",
        f"- 升级对象: {definition['target']}",
        f"- 时限: {definition['deadline_hours']} 小时",
        f"- 超时默认动作: {definition['timeout_default']}",
        f"- 是否阻塞下游: {'是' if definition.get('stops_downstream', True) else '否'}",
        f"- 门禁: {meta['gate_id'] or '-'}",
        f"- 触发检查项: {meta['check_id'] or '-'}",
        f"- 触发说明: {meta['reason'] or definition['trigger']}",
        "",
        "## 已尝试动作",
        *[f"- {line}" for line in attempted_items],
        "",
        "## 需要人做的决定",
        *[f"- {line}" for line in decision_items],
        "",
        "## 超时默认动作",
        definition["timeout_default"],
        "",
        "## 依据",
        f"- 接管点 {definition['id']}：{definition['trigger']}",
        f"- refs: {', '.join(definition.get('refs') or [])}",
        "",
    ]
    content = "---\n" + yaml.safe_dump(meta, sort_keys=False, allow_unicode=True) + "---\n" + "\n".join(body_lines)
    if persist:
        path = item_dir / "escalations" / f"{escalation_id}.md"
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(content, encoding="utf-8", newline="\n")
        append_log(
            item_dir,
            {
                "ts": stamp,
                "event": "escalation.opened",
                "escalation_id": escalation_id,
                "gate_id": meta["gate_id"],
                "check_id": meta["check_id"],
                "target": definition["target"],
                "deadline_hours": definition["deadline_hours"],
                "timeout_default": definition["timeout_default"],
                "stops_downstream": bool(definition.get("stops_downstream", True)),
                "reason": meta["reason"],
            },
        )
    meta["_content"] = content
    return meta


def close_escalation(
    item_dir: Path | str,
    escalation_id: str,
    *,
    resolution: str = "",
    now: dt.datetime | None = None,
    persist: bool = True,
) -> dict[str, Any]:
    item_dir = Path(item_dir)
    existing = read_escalation(item_dir, escalation_id)
    if existing is None:
        raise EngineError(f"escalation {escalation_id} does not exist")
    stamp = iso_ts(now)
    meta = {k: v for k, v in existing.items() if not k.startswith("_")}
    meta["status"] = "closed"
    meta["closed_at"] = stamp
    meta["resolution"] = resolution
    body = existing.get("_body", "")
    body_with_resolution = body.rstrip() + f"\n\n## 处理结论\n- {resolution or '已答复并关闭'}\n"
    content = "---\n" + yaml.safe_dump(meta, sort_keys=False, allow_unicode=True) + "---\n" + body_with_resolution
    if persist:
        path = item_dir / "escalations" / f"{escalation_id}.md"
        path.write_text(content, encoding="utf-8", newline="\n")
        append_log(item_dir, {"ts": stamp, "event": "escalation.closed", "escalation_id": escalation_id, "resolution": resolution})
    meta["_content"] = content
    return meta


# --------------------------------------------------------------------------- #
# approvals
# --------------------------------------------------------------------------- #
def _resolve_approvals(
    existing_gate: dict[str, Any] | None,
    item: dict[str, Any],
    gate_id: str,
    explicit: list[Any] | None,
) -> list[dict[str, Any]]:
    if explicit is not None:
        source = explicit
    elif existing_gate and isinstance(existing_gate.get("approvals"), list):
        source = existing_gate["approvals"]
    else:
        approvals_doc = item.get("approvals")
        if isinstance(approvals_doc, dict):
            source = approvals_doc.get(gate_id) or []
        elif isinstance(approvals_doc, list):
            source = approvals_doc
        else:
            source = []
    return [dict(a) if isinstance(a, dict) else {"role": str(a)} for a in source]


def _missing_roles(approvals: list[dict[str, Any]], required: list[str]) -> list[str]:
    from .context import normalize_role

    present = {normalize_role(a.get("role")) for a in approvals if str(a.get("role") or "").strip()}
    return [role for role in required if normalize_role(role) not in present]


# --------------------------------------------------------------------------- #
# check evaluation
# --------------------------------------------------------------------------- #
def _evaluate_check(
    check: dict[str, Any],
    ctx,
    approvals: list[dict[str, Any]],
    attempt: int,
) -> dict[str, Any]:
    check_id = check["id"]
    automation = check.get("automation", "auto")
    base = {
        "id": check_id,
        "title": check.get("title", ""),
        "automation": automation,
        "expression": check.get("expression", ""),
        "evidence": check.get("evidence", ""),
        "failure_action": check.get("failure_action"),
        "rule_ref": check.get("rule_ref"),
        "veto_ref": check.get("veto_ref"),
        "attempt": attempt,
    }
    ctx.begin_check()
    if automation == "human":
        try:
            value = expr.truthy(expr.evaluate(check.get("expression", ""), ctx))
            error = ""
        except Exception as exc:  # pragma: no cover - defensive
            value, error = False, f"expression_error: {exc}"
        required = ["product", "qa", "engineering"] if check.get("rule_ref") == "T08" else []
        missing_roles = _missing_roles(approvals, required) if required else []
        lacking_meta = [
            str(a.get("role") or a.get("name") or "?")
            for a in approvals
            if not str(a.get("name") or "").strip() or not str(a.get("ts") or "").strip()
        ]
        if value:
            base.update({"state": "pass", "result": True, "reason": ""})
        else:
            base.update(
                {
                    "state": "missing_approval",
                    "result": False,
                    "reason": error or "missing_approval",
                    "missing_roles": missing_roles,
                    "approvals_lacking_name_or_ts": lacking_meta,
                }
            )
        base["accessed_evidence"] = []
        base["t18"] = {}
        return base

    try:
        value = expr.truthy(expr.evaluate(check.get("expression", ""), ctx))
        error = ""
    except Exception as exc:
        value, error = False, f"expression_error: {exc}"
    accessed = sorted(path for path in ctx.accessed if is_evidence_path(path))
    t18_report: dict[str, dict[str, Any]] = {}
    t18_failures: list[dict[str, Any]] = []
    for rel in accessed:
        ok, missing, readable = documents.t18_check(ctx.item_dir, rel)
        t18_report[rel] = {"ok": ok, "missing": missing, "readable": readable}
        if not ok:
            t18_failures.append(
                {
                    "evidence": rel,
                    "reason": "evidence_missing" if not readable else "t18_missing:" + ",".join(missing),
                    "missing": missing,
                    "readable": readable,
                }
            )
    base["accessed_evidence"] = accessed
    base["t18"] = t18_report
    if not value:
        base.update(
            {
                "state": "fail",
                "result": False,
                "reason": error or "expression_false",
            }
        )
        return base
    if t18_failures:
        first = t18_failures[0]
        base.update(
            {
                "state": "fail",
                "result": True,
                "reason": first["reason"],
                "t18_failures": t18_failures,
            }
        )
        return base
    base.update({"state": "pass", "result": True, "reason": ""})
    return base


# --------------------------------------------------------------------------- #
# gate evaluation
# --------------------------------------------------------------------------- #
def _check_gate_membership(gate_id: str, workflow_key: str | None) -> None:
    from .asset import WORKFLOW_GATES

    if workflow_key and workflow_key in WORKFLOW_GATES and gate_id not in WORKFLOW_GATES[workflow_key]:
        raise EngineError(f"gate {gate_id} does not belong to workflow {workflow_key}")


def _resolve_workflow_key(item: dict[str, Any], workflow_key: str | None) -> str | None:
    if workflow_key:
        return workflow_key
    key = item.get("workflow_key")
    return str(key) if key else None


def _incident_at_tampered(item_dir: Path, item: dict[str, Any]) -> bool:
    """C-flow event-chain guard: ``incident_at`` may not move after logged events.

    The 24h RCA deadline is measured from ``C/incident.yaml#incident_at``.  If a
    rewrite moves that timestamp to "now" (after I1/I2 stage/gate events were
    already recorded), the chain is broken; I3.C1 must stay failed (TC-134.S03).
    """
    from .context import parse_ts

    incident = documents.load_doc(item_dir, "C/incident.yaml")
    if not isinstance(incident, dict):
        return False
    incident_at = parse_ts(incident.get("incident_at"))
    if incident_at is None:
        return False
    anchors: list[dt.datetime] = []
    for entry in read_log(item_dir):
        parsed = parse_ts(entry.get("ts"))
        if parsed is not None:
            anchors.append(parsed)
    tolerance = dt.timedelta(minutes=1)
    return any(incident_at > anchor + tolerance for anchor in anchors)


def evaluate_gate(
    item_dir: Path | str,
    gate_id: str,
    *,
    workflow_key: str | None = None,
    approvals: list[Any] | None = None,
    now: dt.datetime | None = None,
    producer: str = ENGINE_NAME,
    persist: bool = True,
) -> dict[str, Any]:
    """Evaluate one gate and (by default) persist gate record / log / escalations."""
    from .context import Context

    item_dir = Path(item_dir)
    asset = load_asset()
    gates = gates_by_id(asset)
    if gate_id not in gates:
        raise EngineError(f"unknown gate {gate_id}")
    gate_def = gates[gate_id]
    checks = checks_for_gate(gate_id, asset)
    stamp = iso_ts(now)
    item_doc = documents.load_doc(item_dir, "item.yaml")
    item = item_doc if isinstance(item_doc, dict) else {}
    wf_key = _resolve_workflow_key(item, workflow_key)
    _check_gate_membership(gate_id, wf_key)

    gate_options = item.get("gate_options") if isinstance(item.get("gate_options"), dict) else {}
    option = gate_options.get(gate_id) if isinstance(gate_options.get(gate_id), dict) else {}
    if option.get("skipped") is True and gate_skippable(wf_key, gate_id, asset):
        # Only gates declared optional/croppable in the workflow asset may be skipped
        # (e.g. B flow G3/G5).  A flow declares no optional gate, so a green channel
        # or a hand-edited gate_options entry can never crop G5.C2 / G5.C5.
        return {
            "gate_id": gate_id,
            "gate_name": gate_def.get("name", ""),
            "workflow_key": wf_key,
            "decision": "skipped",
            "attempt": 0,
            "checks": [],
            "approvals": [],
            "vetoes": [],
            "failure_actions": [],
            "actions": ["skipped"],
            "escalations": [],
            "supplements": [],
            "blocked_checks": [],
            "rework_steps": [],
            "ts": stamp,
            "version": handbook_version(item_dir),
            "producer": producer,
            "gate_file": None,
        }

    history = gate_history(item_dir, gate_id)
    previous_attempt = len(history)
    existing = read_gate_record(item_dir, gate_id)
    if existing is not None:
        recorded_attempt = existing.get("attempt")
        try:
            recorded_int = int(recorded_attempt) if recorded_attempt is not None else 0
        except (TypeError, ValueError):
            recorded_int = -1
        if recorded_int != previous_attempt:
            raise LogInconsistencyError(
                f"{gate_id}: gates/{gate_id}.yaml attempt={recorded_attempt!r} does not match "
                f"log.jsonl ({previous_attempt} judged attempts); refusing to issue a conclusion"
            )
    current_version = handbook_version(item_dir)
    handbook_drift = bool(
        existing is not None
        and existing.get("version") not in (None, "")
        and existing.get("version") != current_version
    )
    attempt = previous_attempt + 1
    consecutive: dict[str, int] = {}
    for check in checks:
        cid = check["id"]
        streak = 0
        for entry in reversed(history):
            states = entry.get("check_states") or {}
            if states.get(cid) == "fail":
                streak += 1
            else:
                break
        consecutive[cid] = streak
    blocked_before = blocked_checks_from_log(item_dir, gate_id)
    approvals_list = _resolve_approvals(existing, item, gate_id, approvals)

    ctx = Context(
        item_dir,
        gate_id=gate_id,
        workflow_key=wf_key,
        approvals=approvals_list,
        now=now,
    )
    check_results: list[dict[str, Any]] = []
    for check in checks:
        cid = check["id"]
        if cid in blocked_before and check.get("automation") != "human":
            ctx.begin_check()
            result = {
                "id": cid,
                "title": check.get("title", ""),
                "automation": check.get("automation", "auto"),
                "expression": check.get("expression", ""),
                "evidence": check.get("evidence", ""),
                "failure_action": check.get("failure_action"),
                "rule_ref": check.get("rule_ref"),
                "veto_ref": check.get("veto_ref"),
                "attempt": attempt,
                "state": "fail",
                "result": False,
                "reason": "blocked:H7",
                "blocked": True,
                "consecutive_fails": consecutive.get(cid, 0),
                "accessed_evidence": [],
                "t18": {},
            }
        else:
            result = _evaluate_check(check, ctx, approvals_list, attempt)
            if result["state"] == "fail":
                result["consecutive_fails"] = consecutive.get(cid, 0) + 1
        check_results.append(result)

    tampered = False
    if wf_key == "c_incident_driven" and gate_id in ("I1", "I2", "I3"):
        tampered = _incident_at_tampered(item_dir, item)
    if tampered and gate_id == "I3":
        for res in check_results:
            if res["id"] == "I3.C1" and res["state"] == "pass":
                res["state"] = "fail"
                res["result"] = False
                res["reason"] = "incident_at_tampered"
                res["consecutive_fails"] = consecutive.get("I3.C1", 0) + 1

    check_states = {c["id"]: c["state"] for c in check_results}

    # veto evaluation (uses check states, approvals & docs; veto wins everything)
    veto_hits: list[dict[str, Any]] = []
    veto = veto_for_gate(gate_id, asset)
    if veto:
        veto_ctx = Context(
            item_dir,
            gate_id=gate_id,
            workflow_key=wf_key,
            check_states=check_states,
            approvals=approvals_list,
            now=now,
        )
        for veto_item in veto.get("items", []):
            try:
                triggered = expr.truthy(expr.evaluate(veto_item.get("trigger", ""), veto_ctx))
            except Exception:
                triggered = False
            if triggered:
                veto_hits.append(
                    {
                        "key": veto_item.get("key"),
                        "text": veto_item.get("text", ""),
                        "trigger": veto_item.get("trigger", ""),
                        "trigger_checks": list(veto_item.get("trigger_checks") or []),
                    }
                )

    failed_auto = [c for c in check_results if c["automation"] == "auto" and c["state"] != "pass"]
    missing_human = [c for c in check_results if c["automation"] == "human" and c["state"] != "pass"]

    failure_actions: set[str] = {str(c.get("failure_action")) for c in failed_auto if c.get("failure_action")}
    actions: list[str] = []
    supplements: list[dict[str, Any]] = []
    rework_steps: list[str] = []
    blocked_now: set[str] = set()
    escalation_requests: list[dict[str, Any]] = []
    seen_escalations: set[str] = set()

    def add_escalation(
        esc_id: str,
        *,
        check_id: str | None = None,
        reason: str = "",
        attempted: list[str] | None = None,
        decision_needed: list[str] | None = None,
    ) -> None:
        if esc_id in seen_escalations:
            return
        seen_escalations.add(esc_id)
        definition = escalation_def(esc_id, asset)
        if definition is None:
            return
        escalation_requests.append(
            {
                "id": definition["id"],
                "title": definition["title"],
                "target": definition["target"],
                "deadline_hours": definition["deadline_hours"],
                "timeout_default": definition["timeout_default"],
                "stops_downstream": bool(definition.get("stops_downstream", True)),
                "refs": list(definition.get("refs") or []),
                "gate_id": gate_id,
                "check_id": check_id,
                "reason": reason,
                "attempted": attempted or [],
                "decision_needed": decision_needed or [],
            }
        )

    if veto_hits:
        decision = "terminate"
        actions = ["terminate"]
        for vh in veto_hits:
            veto_key = f"VETO-{gate_id}.{vh.get('key')}"
            esc_id = VETO_ESCALATION.get(veto_key)
            if esc_id:
                add_escalation(
                    esc_id,
                    reason=f"一票否决命中 {veto_key}: {vh.get('text', '')}",
                    attempted=[f"命中一票否决：{vh.get('text', '')}", "终止判定，不再返工"],
                    decision_needed=["由接管人决定是否整改后重新发起流程（本轮不可放行）"],
                )
        for failed in failed_auto:
            if failed.get("failure_action") == "R2":
                esc_id = R2_CHECK_ESCALATION.get(failed["id"])
                if esc_id:
                    add_escalation(
                        esc_id,
                        check_id=failed["id"],
                        reason=f"{failed['id']} 失败（R2 升级）: {failed.get('reason', '')}",
                        attempted=[f"检查项 {failed['id']}（{failed.get('title', '')}）判 fail", "已命中一票否决并终止"],
                        decision_needed=[f"处理 {failed['id']} 失败项后再决定是否重启流程"],
                    )
    elif failed_auto:
        decision = "reject"
        r1_failed = [c for c in failed_auto if (c.get("failure_action") or "R1") == "R1"]
        r2_failed = [c for c in failed_auto if c.get("failure_action") == "R2"]
        r3_failed = [c for c in failed_auto if c.get("failure_action") == "R3"]

        if r2_failed:
            actions.append("escalate")
            for failed in r2_failed:
                esc_id = R2_CHECK_ESCALATION.get(failed["id"])
                if esc_id:
                    add_escalation(
                        esc_id,
                        check_id=failed["id"],
                        reason=f"{failed['id']} 失败（R2 升级）: {failed.get('reason', '')}",
                        attempted=[f"检查项 {failed['id']}（{failed.get('title', '')}）判 fail"],
                        decision_needed=[f"对 {failed['id']} 失败项给出人工决定或补件后重判"],
                    )
        if r3_failed:
            actions.append("rollback")

        if r1_failed:
            for failed in r1_failed:
                new_streak = consecutive.get(failed["id"], 0) + 1
                failed["consecutive_fails"] = new_streak
                if new_streak >= 3:
                    failed["blocked"] = True
                    blocked_now.add(failed["id"])
                    add_escalation(
                        "H7",
                        check_id=failed["id"],
                        reason=f"{failed['id']} 连续 {new_streak} 次判定失败（连续修复 2 次仍 fail）",
                        attempted=[f"检查项 {failed['id']} 连续失败 {new_streak} 次，已用尽两次自修"],
                        decision_needed=[f"由模块 owner 决定如何处理 {failed['id']}（该检查项已挂 blocked）"],
                    )
            if attempt > 2:
                for failed in r1_failed:
                    failed["rework_allowed"] = False
                add_escalation(
                    "H1",
                    check_id=r1_failed[0]["id"],
                    reason=(
                        f"门禁 {gate_id} 已返工 2 次（attempt={attempt}）仍有 R1 失败: "
                        + ", ".join(c["id"] for c in r1_failed)
                    ),
                    attempted=[f"已执行 {attempt - 1} 次判定，返工额度 2 次用尽"] + [
                        f"{c['id']} 仍 fail: {c.get('reason', '')}" for c in r1_failed
                    ],
                    decision_needed=["由研发负责人与产品负责人决定缩范围或接受检查项挂 blocked"],
                )
                actions.append("escalate")
            else:
                reworkable = [c for c in r1_failed if c["id"] not in blocked_now]
                for failed in reworkable:
                    failed["rework_allowed"] = True
                    step = check_by_id_safe(asset, failed["id"]).get("rework_step")
                    if step and step not in rework_steps:
                        rework_steps.append(str(step))
                if reworkable:
                    actions.append("rework")
                if blocked_now:
                    actions.append("escalate")
    elif missing_human:
        decision = "conditional"
        actions = ["supplement"]
        due_at = iso_ts((now or dt.datetime.now(dt.timezone.utc)) + dt.timedelta(hours=DEFAULT_SUPPLEMENT_HOURS))
        for human in missing_human:
            supplements.append(
                {
                    "check_id": human["id"],
                    "title": human.get("title", ""),
                    "missing_roles": human.get("missing_roles", []),
                    "approvals_lacking_name_or_ts": human.get("approvals_lacking_name_or_ts", []),
                    "due_hours": DEFAULT_SUPPLEMENT_HOURS,
                    "due_at": due_at,
                    "escalate_to": "item.owner.human",
                }
            )
    else:
        decision = "pass"
        actions = []

    if handbook_drift:
        previous_version = existing.get("version") if existing else ""
        add_escalation(
            "H6",
            reason=f"判定依据手册版本 {previous_version} 与 process/handbook.version {current_version} 漂移",
            attempted=[f"既有门禁结论依据版本 {previous_version}", f"当前 process/handbook.version={current_version}"],
            decision_needed=["由手册 owner 确认是否修订判定标准或恢复手册版本后再重判"],
        )
        if decision in ("pass", "conditional"):
            decision = "reject"
            actions = ["escalate"]
        elif "escalate" not in actions:
            actions.append("escalate")

    if decision == "pass":
        failure_actions = set()
    if decision == "terminate":
        actions = ["terminate"]

    blocked_final = sorted(blocked_before | blocked_now)
    result: dict[str, Any] = {
        "gate_id": gate_id,
        "gate_name": gate_def.get("name", ""),
        "workflow_key": wf_key,
        "decision": decision,
        "attempt": attempt,
        "checks": check_results,
        "approvals": approvals_list,
        "vetoes": veto_hits,
        "failure_actions": sorted(failure_actions),
        "actions": actions,
        "escalations": escalation_requests,
        "supplements": supplements,
        "blocked_checks": blocked_final,
        "rework_steps": rework_steps,
        "ts": stamp,
        "version": current_version,
        "producer": producer,
        "gate_file": f"gates/{gate_id}.yaml",
        "handbook_drift": handbook_drift,
        "incident_at_tampered": tampered,
        "stage": gate_def.get("stage", ""),
        "check_states": check_states,
    }

    if persist:
        for request in escalation_requests:
            open_escalation(
                item_dir,
                request["id"],
                gate_id=gate_id,
                check_id=request.get("check_id"),
                reason=request.get("reason", ""),
                attempted=request.get("attempted"),
                decision_needed=request.get("decision_needed"),
                now=now,
                persist=True,
            )
        for failed in failed_auto:
            append_log(
                item_dir,
                {
                    "ts": stamp,
                    "event": "check.failed",
                    "gate_id": gate_id,
                    "check_id": failed["id"],
                    "failure_action": failed.get("failure_action"),
                    "attempt": attempt,
                    "consecutive_fails": failed.get("consecutive_fails", consecutive.get(failed["id"], 0) + 1),
                    "reason": failed.get("reason", ""),
                    "blocked": bool(failed.get("blocked")),
                },
            )
            if failed.get("blocked") and failed["id"] in blocked_now:
                append_log(
                    item_dir,
                    {
                        "ts": stamp,
                        "event": "check.blocked",
                        "gate_id": gate_id,
                        "check_id": failed["id"],
                        "reason": "H7",
                        "attempt": attempt,
                    },
                )
        for human in missing_human:
            append_log(
                item_dir,
                {
                    "ts": stamp,
                    "event": "check.missing_approval",
                    "gate_id": gate_id,
                    "check_id": human["id"],
                    "attempt": attempt,
                    "missing_roles": human.get("missing_roles", []),
                },
            )
        for action in actions:
            if action == "rework":
                append_log(
                    item_dir,
                    {
                        "ts": stamp,
                        "event": "action.rework",
                        "gate_id": gate_id,
                        "attempt": attempt,
                        "checks": [c["id"] for c in failed_auto if c.get("rework_allowed")],
                        "rework_steps": rework_steps,
                    },
                )
            elif action == "escalate":
                append_log(
                    item_dir,
                    {
                        "ts": stamp,
                        "event": "action.escalate",
                        "gate_id": gate_id,
                        "attempt": attempt,
                        "escalations": [e["id"] for e in escalation_requests],
                    },
                )
            elif action == "rollback":
                append_log(
                    item_dir,
                    {
                        "ts": stamp,
                        "event": "action.rollback",
                        "gate_id": gate_id,
                        "attempt": attempt,
                        "checks": [c["id"] for c in failed_auto if c.get("failure_action") == "R3"],
                    },
                )
            elif action == "terminate":
                append_log(
                    item_dir,
                    {
                        "ts": stamp,
                        "event": "action.terminate",
                        "gate_id": gate_id,
                        "attempt": attempt,
                        "vetoes": [f"VETO-{gate_id}.{v.get('key')}" for v in veto_hits],
                    },
                )
            elif action == "supplement":
                append_log(
                    item_dir,
                    {
                        "ts": stamp,
                        "event": "action.supplement",
                        "gate_id": gate_id,
                        "attempt": attempt,
                        "supplements": [s["check_id"] for s in supplements],
                    },
                )
        append_log(
            item_dir,
            {
                "ts": stamp,
                "event": "gate.evaluated",
                "gate_id": gate_id,
                "workflow_key": wf_key,
                "attempt": attempt,
                "decision": decision,
                "check_states": check_states,
                "failure_actions": sorted(failure_actions),
                "actions": actions,
                "escalations": [e["id"] for e in escalation_requests],
                "vetoes": [f"VETO-{gate_id}.{v.get('key')}" for v in veto_hits],
                "approvals_count": len(approvals_list),
                "version": result["version"],
            },
        )
        record = {
            "gate_id": gate_id,
            "gate_name": gate_def.get("name", ""),
            "workflow_key": wf_key,
            "decision": decision,
            "attempt": attempt,
            "checks": _serializable_checks(check_results),
            "approvals": approvals_list,
            "ts": stamp,
            "version": result["version"],
            "producer": producer,
            "stage": gate_def.get("stage", ""),
            "vetoes": veto_hits,
            "failure_actions": sorted(failure_actions),
            "actions": actions,
            "escalations": [e["id"] for e in escalation_requests],
            "supplements": supplements,
            "blocked_checks": blocked_final,
            "rework_steps": rework_steps,
            "stage_started_at": _stage_started_at(item_dir, gate_id, gate_def.get("stage", ""), stamp),
        }
        if tampered:
            record["incident_at_tampered"] = True
        _write_yaml(gate_file(item_dir, gate_id), record)

    return result


def check_by_id_safe(asset: dict[str, Any], check_id: str) -> dict[str, Any]:
    for check in asset.get("checks", []):
        if check.get("id") == check_id:
            return check
    return {}


def _serializable_checks(checks: list[dict[str, Any]]) -> list[dict[str, Any]]:
    cleaned: list[dict[str, Any]] = []
    for check in checks:
        entry = {}
        for key, value in check.items():
            if key in ("t18_failures",):
                entry[key] = value
            elif isinstance(value, (str, int, float, bool, list, dict)) or value is None:
                entry[key] = value
            else:
                entry[key] = str(value)
        cleaned.append(entry)
    return cleaned


def _stage_started_at(item_dir: Path | str, gate_id: str, stage: str, fallback: str) -> str:
    started: str | None = None
    for entry in read_log(item_dir):
        if entry.get("event") == "stage.started" and (
            entry.get("gate_id") == gate_id or (stage and entry.get("stage") == stage)
        ):
            ts = entry.get("ts")
            if isinstance(ts, str):
                started = ts
    return started or fallback


def mark_stage_started(
    item_dir: Path | str,
    stage: str,
    *,
    gate_id: str | None = None,
    now: dt.datetime | None = None,
) -> dict[str, Any]:
    entry = {"ts": iso_ts(now), "event": "stage.started", "stage": stage}
    if gate_id:
        entry["gate_id"] = gate_id
    append_log(item_dir, entry)
    return entry


# --------------------------------------------------------------------------- #
# downstream gating & rollback
# --------------------------------------------------------------------------- #
def downstream_allowed(
    item_dir: Path | str,
    gate_id: str,
    *,
    release: bool = False,
) -> dict[str, Any]:
    """Whether the next stage (or a release action) may start after ``gate_id``."""
    item_dir = Path(item_dir)
    item = documents.load_doc(item_dir, "item.yaml") or {}
    if str(item.get("status") or "").strip().lower() == "escalated":
        return {
            "allowed": False,
            "decision": None,
            "code": "ESCALATED",
            "reason": "item 处于升级挂起（escalated），下游动作已停止，等待人工答复",
        }
    gate_options = item.get("gate_options") if isinstance(item.get("gate_options"), dict) else {}
    option = gate_options.get(gate_id) if isinstance(gate_options.get(gate_id), dict) else {}
    if option.get("skipped") is True and gate_skippable(item.get("workflow_key"), gate_id):
        return {"allowed": True, "decision": "skipped", "code": "SKIPPED", "reason": "gate skipped by gate_options"}
    record = read_gate_record(item_dir, gate_id)
    if record is None:
        return {
            "allowed": False,
            "decision": None,
            "code": "R2",
            "reason": f"gates/{gate_id}.yaml 缺失，依据 R2 禁止进入下一阶段",
        }
    decision = record.get("decision")
    if decision == "pass":
        return {"allowed": True, "decision": decision, "code": "PASS", "reason": ""}
    if decision == "conditional":
        if release:
            return {
                "allowed": False,
                "decision": decision,
                "code": "CONDITIONAL",
                "reason": "conditional 不得上线，仅允许并行推进非上线动作",
            }
        return {
            "allowed": True,
            "decision": decision,
            "code": "CONDITIONAL",
            "reason": "conditional 仅允许并行推进非上线动作，需按补件清单补齐人签",
        }
    if decision == "reject":
        return {"allowed": False, "decision": decision, "code": "R1/R2/R3", "reason": "门禁判定 reject，禁止进入下游"}
    if decision == "terminate":
        return {"allowed": False, "decision": decision, "code": "VETO", "reason": "一票否决 terminate，不可返工放行"}
    return {"allowed": False, "decision": decision, "code": "R2", "reason": f"未知门禁结论 {decision!r}"}


def record_auto_rollback(
    item_dir: Path | str,
    *,
    target_version: str,
    succeeded: bool = False,
    recovered_at: str | None = None,
    reason: str = "",
    gate_id: str = "G7",
    now: dt.datetime | None = None,
    persist: bool = True,
) -> dict[str, Any]:
    """R3 failure action: append an ``auto_rollbacks`` record to S7/gray.yaml.

    A failed auto rollback (or a missing recovered_at) opens H10.
    """
    item_dir = Path(item_dir)
    stamp = iso_ts(now)
    path = item_dir / "S7" / "gray.yaml"
    doc = _read_yaml(path) or {}
    if not doc:
        doc = {"ts": stamp, "version": handbook_version(item_dir), "producer": ENGINE_NAME}
    else:
        doc = {k: v for k, v in doc.items() if k != "_raw"}
    rollbacks = doc.get("auto_rollbacks")
    if not isinstance(rollbacks, list):
        rollbacks = []
    effective_recovered = recovered_at or (stamp if succeeded else "")
    entry = {
        "ts": stamp,
        "target_version": target_version,
        "succeeded": bool(succeeded),
        "recovered_at": effective_recovered,
        "reason": reason,
    }
    rollbacks.append(entry)
    doc["auto_rollbacks"] = rollbacks
    if persist:
        _write_yaml(path, doc)
        append_log(
            item_dir,
            {
                "ts": stamp,
                "event": "action.rollback",
                "gate_id": gate_id,
                "target_version": target_version,
                "succeeded": bool(succeeded),
                "recovered_at": effective_recovered,
                "reason": reason,
            },
        )
    result: dict[str, Any] = {"entry": entry, "escalations": []}
    failed = not succeeded or not effective_recovered
    if failed:
        open_escalation(
            item_dir,
            "H10",
            gate_id=gate_id,
            reason=f"R3 自动回滚失败或未能恢复到上一稳定版本（target={target_version}）: {reason}",
            attempted=[f"已尝试回滚到 {target_version}"],
            decision_needed=["由研发负责人与值班负责人决定人工回滚或暂停 L3 资格"],
            now=now,
            persist=persist,
        )
        result["escalations"].append("H10")
        result["decision"] = "reject"
        result["action"] = "rollback"
        result["rollback_failed"] = True
    else:
        result["decision"] = "reject"
        result["action"] = "rollback"
        result["rollback_failed"] = False
    return result


__all__ = [
    "ENGINE_NAME",
    "EngineError",
    "LogInconsistencyError",
    "R2_CHECK_ESCALATION",
    "VETO_ESCALATION",
    "append_log",
    "blocked_checks_from_log",
    "close_escalation",
    "downstream_allowed",
    "evaluate_gate",
    "gate_file",
    "gate_history",
    "handbook_version",
    "iso_ts",
    "mark_stage_started",
    "open_escalation",
    "read_escalation",
    "read_gate_record",
    "read_log",
    "record_auto_rollback",
]
