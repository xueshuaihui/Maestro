"""Load and index the built-in workflow asset (single source of truth)."""
from __future__ import annotations

import json
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[2]
ASSET_PATH = ROOT / "data" / "builtin-workflows" / "v1.0.0.json"

_CACHE: dict[str, Any] | None = None


def load_asset(path: Path | None = None) -> dict[str, Any]:
    global _CACHE
    if path is None and _CACHE is not None:
        return _CACHE
    target = path or ASSET_PATH
    data = json.loads(Path(target).read_text(encoding="utf-8"))
    if path is None:
        _CACHE = data
    return data


def gates_by_id(asset: dict[str, Any] | None = None) -> dict[str, dict[str, Any]]:
    asset = asset or load_asset()
    return {g["gate_id"]: g for g in asset["gates"]}


def checks_by_id(asset: dict[str, Any] | None = None) -> dict[str, dict[str, Any]]:
    asset = asset or load_asset()
    return {c["id"]: c for c in asset["checks"]}


def checks_for_gate(gate_id: str, asset: dict[str, Any] | None = None) -> list[dict[str, Any]]:
    asset = asset or load_asset()
    gate = gates_by_id(asset)[gate_id]
    by_id = checks_by_id(asset)
    return [by_id[cid] for cid in gate["checks"]]


def veto_for_gate(gate_id: str, asset: dict[str, Any] | None = None) -> dict[str, Any] | None:
    asset = asset or load_asset()
    for veto in asset["vetoes"]:
        if veto["gate_id"] == gate_id:
            return veto
    return None


def workflows_by_key(asset: dict[str, Any] | None = None) -> dict[str, dict[str, Any]]:
    asset = asset or load_asset()
    return {w["workflow_key"]: w for w in asset["workflows"]}


def gate_skippable(workflow_key: str | None, gate_id: str, asset: dict[str, Any] | None = None) -> bool:
    """True only when the workflow asset declares ``gate_id`` optional/croppable."""
    if not workflow_key:
        return False
    wf = workflows_by_key(asset).get(str(workflow_key))
    if not wf:
        return False
    options = wf.get("gate_options") if isinstance(wf.get("gate_options"), dict) else {}
    entry = options.get(gate_id)
    return isinstance(entry, dict) and bool(entry.get("optional") or entry.get("croppable"))


def escalation_def(escalation_id: str, asset: dict[str, Any] | None = None) -> dict[str, Any] | None:
    asset = asset or load_asset()
    for esc in asset["escalations"]:
        if esc["id"] == escalation_id:
            return esc
    return None


def capability_defs(asset: dict[str, Any] | None = None) -> list[dict[str, Any]]:
    asset = asset or load_asset()
    return list(asset["capabilities"])


def metric_defs(asset: dict[str, Any] | None = None) -> list[dict[str, Any]]:
    asset = asset or load_asset()
    return list(asset["metrics"])


def self_check_defs(asset: dict[str, Any] | None = None) -> list[dict[str, Any]]:
    asset = asset or load_asset()
    return list(asset["self_checks"])


def rule_defs(asset: dict[str, Any] | None = None) -> dict[str, dict[str, Any]]:
    asset = asset or load_asset()
    return {r["id"]: r for r in asset["rules"]}


WORKFLOW_GATES = {
    "a_requirement_driven": ["G1", "G2", "G3", "G4", "G5", "G6", "G7", "G8"],
    "b_case_driven": ["G1", "G2c", "G3", "G4", "G5", "G6c", "G7", "G8"],
    "c_incident_driven": ["I1", "I2", "I3"],
    "d_compliance_debt_driven": ["G1d", "G4", "G6", "G7", "E1"],
}
