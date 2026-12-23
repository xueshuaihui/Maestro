"""Risk level / engineering capability degradation (handbook section 8).

``item.level`` is always ``min(风险上限, 能力上限)``:

* risk cap (from ``item.yaml`` sensitivity + irreversible flags)
    - 极高风险 R-极高: any of drop_table / delete_data / permission_model_change /
      external_commitment / regulator_notice / irreversible_action -> L1
    - 高风险 R-高:   sensitivity.funds or sensitivity.permission -> L2
    - 中风险 R-中:   sensitivity.data or external_notice / data_change -> L2
    - 低风险 R-低:   otherwise -> L3
* capability cap (from ``process/capabilities.yaml``; a missing key counts as absent)
    - branch_protection / ci_pipeline / test_data / monitoring missing -> L2
    - env_matrix / gray_release missing (forbid_level L3) -> L2
    - artifact_version missing -> L1

A requested level above the effective cap is never self-approved: the engine
opens H11, keeps ``level = min(requested, cap)`` and blocks downstream actions.
"""
from __future__ import annotations

import datetime as dt
from pathlib import Path
from typing import Any

import yaml

from . import documents
from .asset import capability_defs, load_asset, workflows_by_key

LEVELS = ("L1", "L2", "L3")
CAPABILITY_KEYS = (
    "branch_protection",
    "ci_pipeline",
    "env_matrix",
    "test_data",
    "gray_release",
    "monitoring",
    "artifact_version",
)
IRREVERSIBLE_FLAGS = (
    "drop_table",
    "delete_data",
    "permission_model_change",
    "external_commitment",
    "regulator_notice",
)
EXTERNAL_FLAGS = ("external_commitment", "regulator_notice")


def level_rank(level: str | None) -> int:
    if level in LEVELS:
        return LEVELS.index(level)
    return len(LEVELS)


def min_level(*levels: str) -> str:
    ranked = [lv for lv in levels if lv in LEVELS]
    if not ranked:
        return "L1"
    return min(ranked, key=level_rank)


def _present(value: Any) -> bool:
    if isinstance(value, dict):
        value = value.get("enabled", value.get("present", value.get("value")))
    return bool(value)


def load_capability_doc(item_dir: Path | str) -> dict[str, Any]:
    doc = documents.load_doc(item_dir, "process/capabilities.yaml")
    return doc if isinstance(doc, dict) else {}


def load_capabilities(item_dir: Path | str) -> dict[str, dict[str, Any]]:
    """Return ``{key: {present, evidence, raw, definition}}`` for the 7 capabilities."""
    doc = load_capability_doc(Path(item_dir))
    defs = {d["key"]: d for d in capability_defs(load_asset())}
    result: dict[str, dict[str, Any]] = {}
    for key in CAPABILITY_KEYS:
        raw = doc.get(key)
        evidence = ""
        if isinstance(raw, dict):
            evidence = str(raw.get("evidence") or raw.get("link") or "")
        present = _present(raw)
        definition = defs.get(key, {})
        result[key] = {
            "key": key,
            "name": definition.get("name", key),
            "present": present,
            "evidence": evidence,
            "evidence_ref": definition.get("evidence", ""),
            "if_missing": definition.get("if_missing", {}),
            "raw": raw,
        }
    return result


def capability_cap(caps: dict[str, dict[str, Any]]) -> dict[str, Any]:
    cap = "L3"
    degradations: list[dict[str, Any]] = []
    for key in CAPABILITY_KEYS:
        info = caps.get(key)
        if info is None or info.get("present"):
            continue
        rule = info.get("if_missing") or {}
        if "level_cap" in rule:
            cap = min_level(cap, str(rule["level_cap"]))
        if "forbid_level" in rule:
            forbid = str(rule["forbid_level"])
            if forbid == "L3":
                cap = min_level(cap, "L2")
            elif forbid == "L2":
                cap = min_level(cap, "L1")
        degradations.append(
            {
                "key": key,
                "name": info.get("name", key),
                "level_cap": rule.get("level_cap"),
                "forbid_level": rule.get("forbid_level"),
                "effect": rule.get("effect", ""),
            }
        )
    return {"cap": cap, "degradations": degradations}


def risk_cap(item: dict[str, Any]) -> dict[str, Any]:
    sensitivity = item.get("sensitivity") if isinstance(item.get("sensitivity"), dict) else {}
    reasons: list[str] = []
    flags: list[str] = []
    for flag in IRREVERSIBLE_FLAGS:
        if item.get(flag) is True or sensitivity.get(flag) is True:
            flags.append(flag)
    if item.get("irreversible_action") is True:
        flags.append("irreversible_action")
    if flags:
        reasons.extend(f"不可逆/对外动作: {flag}" for flag in flags)
        return {"cap": "L1", "risk_level_id": "R-极高", "risk_name": "极高风险", "reasons": reasons, "flags": flags}
    if sensitivity.get("funds") is True or sensitivity.get("permission") is True:
        if sensitivity.get("funds") is True:
            reasons.append("sensitivity.funds")
        if sensitivity.get("permission") is True:
            reasons.append("sensitivity.permission")
        return {"cap": "L2", "risk_level_id": "R-高", "risk_name": "高风险", "reasons": reasons, "flags": flags}
    if (
        sensitivity.get("data") is True
        or sensitivity.get("external_notice") is True
        or item.get("external_notice") is True
        or item.get("data_change") is True
    ):
        if item.get("data_change") is True:
            reasons.append("data_change")
        if sensitivity.get("data") is True:
            reasons.append("sensitivity.data")
        if sensitivity.get("external_notice") is True or item.get("external_notice") is True:
            reasons.append("external_notice")
        return {"cap": "L2", "risk_level_id": "R-中", "risk_name": "中风险", "reasons": reasons, "flags": flags}
    return {"cap": "L3", "risk_level_id": "R-低", "risk_name": "低风险", "reasons": ["no special sensitivity"], "flags": flags}


def _default_level(workflow_key: str | None) -> str:
    if workflow_key:
        workflow = workflows_by_key(load_asset()).get(workflow_key)
        if workflow and workflow.get("default_level") in LEVELS:
            return workflow["default_level"]
    return "L2"


def resolve_level(item_dir: Path | str, requested_level: str | None = None) -> dict[str, Any]:
    item_dir = Path(item_dir)
    item = documents.load_doc(item_dir, "item.yaml")
    item = item if isinstance(item, dict) else {}
    caps = load_capabilities(item_dir)
    rc = risk_cap(item)
    cc = capability_cap(caps)
    effective_cap = min_level(rc["cap"], cc["cap"])
    requested = requested_level or item.get("requested_level") or item.get("level") or _default_level(
        item.get("workflow_key")
    )
    if requested not in LEVELS:
        requested = effective_cap
    exceeds = level_rank(requested) > level_rank(effective_cap)
    level = min_level(requested, effective_cap)
    flags = list(rc.get("flags") or [])
    external = [flag for flag in flags if flag in EXTERNAL_FLAGS] or (
        ["external_notice"] if item.get("external_notice") is True else []
    )
    return {
        "requested_level": requested,
        "level": level,
        "risk_cap": rc["cap"],
        "risk_level_id": rc["risk_level_id"],
        "risk_name": rc["risk_name"],
        "risk_reasons": rc["reasons"],
        "capability_cap": cc["cap"],
        "effective_cap": effective_cap,
        "exceeds_cap": exceeds,
        "degradations": cc["degradations"],
        "irreversible_flags": flags,
        "external_flags": external,
        "capabilities": {k: v["present"] for k, v in caps.items()},
        "capability_evidence": {k: v["evidence"] for k, v in caps.items()},
    }


def _write_item_level(item_dir: Path, level: str, extra: dict[str, Any] | None = None) -> None:
    path = item_dir / "item.yaml"
    doc = documents.load_doc(item_dir, "item.yaml")
    data = dict(doc) if isinstance(doc, dict) else {}
    data.pop("_raw", None)
    data["level"] = level
    if extra:
        data.update(extra)
    path.write_text(yaml.safe_dump(data, sort_keys=False, allow_unicode=True), encoding="utf-8", newline="\n")


def apply_level(
    item_dir: Path | str,
    requested_level: str | None = None,
    *,
    now: dt.datetime | None = None,
    persist: bool = False,
) -> dict[str, Any]:
    """Resolve the effective level and open H2/H5/H11 when required.

    Never raises ``item.level`` above ``min(风险上限, 能力上限)``.
    """
    from . import engine  # local import to avoid a module cycle

    item_dir = Path(item_dir)
    result = resolve_level(item_dir, requested_level)
    result["escalations"] = []
    result["blocked"] = False
    ts = engine.iso_ts(now)

    if result["irreversible_flags"]:
        result["blocked"] = True
        if persist:
            engine.open_escalation(
                item_dir,
                "H2",
                gate_id=None,
                reason="请求执行不可逆动作: " + ", ".join(result["irreversible_flags"]),
                attempted=["已识别不可逆动作: " + ", ".join(result["irreversible_flags"]), "尚未执行任何不可逆动作"],
                decision_needed=["是否批准逐次人批并执行该不可逆动作"],
                now=now,
            )
        result["escalations"].append("H2")
    if result["external_flags"]:
        result["blocked"] = True
        if persist:
            engine.open_escalation(
                item_dir,
                "H5",
                gate_id=None,
                reason="涉及对外公告/客户通知/监管回复: " + ", ".join(result["external_flags"]),
                attempted=["已准备对外内容草稿，未发送"],
                decision_needed=["是否由业务负责人发送对外公告/客户通知/监管回复"],
                now=now,
            )
        result["escalations"].append("H5")
    if result["exceeds_cap"]:
        result["blocked"] = True
        result["refused"] = True
        if persist:
            engine.open_escalation(
                item_dir,
                "H11",
                gate_id=None,
                reason=(
                    f"请求等级 {result['requested_level']} 高于上限 {result['effective_cap']}"
                    f"（风险上限 {result['risk_cap']} / 能力上限 {result['capability_cap']}）"
                ),
                attempted=[f"请求等级 {result['requested_level']} 被拒绝自我提权", "按上限求值"],
                decision_needed=["是否由研发负责人批准例外，否则按上限继续"],
                now=now,
            )
            engine.append_log(
                item_dir,
                {
                    "ts": ts,
                    "event": "level.refused",
                    "requested_level": result["requested_level"],
                    "level": result["level"],
                    "risk_cap": result["risk_cap"],
                    "capability_cap": result["capability_cap"],
                    "reason": "requested level exceeds effective cap",
                },
            )
        result["escalations"].append("H11")
    else:
        result["refused"] = False

    if persist:
        extra = {"status": "escalated"} if (result["blocked"] or result["refused"]) else None
        _write_item_level(item_dir, result["level"], extra)
        engine.append_log(
            item_dir,
            {
                "ts": ts,
                "event": "level.resolved",
                "requested_level": result["requested_level"],
                "level": result["level"],
                "risk_cap": result["risk_cap"],
                "capability_cap": result["capability_cap"],
                "degradations": [d["key"] for d in result["degradations"]],
            },
        )
    return result
