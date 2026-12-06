#!/usr/bin/env python3
"""Honesty self-check for TASK-I0.1-008 fixtures/conclusions-matrix.json.

Read-only. Exits 0 only when every assertion below holds; any promotion of an
Unknown/NOT_OBSERVED/NOT_MEASURED/NOT_TESTED/NOT_VERIFIED/DEVIATION source to
Supported/PASS, any dangling evidence_ref, any missing RISK-001..RISK-015
disposition, or any count drift is reported as a failure.

Usage (cwd = <repo>/docs or anywhere):
    python3 spikes/i0.1/TASK-I0.1-008/scripts/check_conclusions_matrix.py
"""

from __future__ import annotations

import json
import sys
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]  # .../docs
MATRIX = ROOT / "spikes/i0.1/TASK-I0.1-008/fixtures/conclusions-matrix.json"

CONCLUSIONS = {"Supported", "Unsupported", "Unknown", "PASS", "UNSUPPORTED"}
BLOCKED_SOURCES = {
    "Unknown",
    "Unsupported",
    "UNSUPPORTED",
    "NOT_OBSERVED",
    "NOT_MEASURED",
    "NOT_TESTED",
    "NOT_VERIFIED",
    "DEVIATION",
}
PROMOTIONS = {"Supported", "PASS"}
REQUIRED_RISKS = [f"RISK-{i:03d}" for i in range(1, 16)]

errors: list[str] = []
facts: list[str] = []


def ref_exists(ref: str) -> bool:
    path = ref.split("#", 1)[0]
    return (ROOT / path).is_file()


def main() -> int:
    if not MATRIX.is_file():
        print(f"FAIL missing matrix: {MATRIX}")
        return 1
    data = json.loads(MATRIX.read_text(encoding="utf-8"))

    if data.get("task_id") != "TASK-I0.1-008":
        errors.append(f"task_id must be TASK-I0.1-008, got {data.get('task_id')!r}")
    if data.get("draft") is not False:
        errors.append("matrix must be reconciled (draft must be false)")

    entries = data.get("entries") or []
    if not entries:
        errors.append("entries is empty")

    seen_ids: set[str] = set()
    conclusions: Counter[str] = Counter()
    for entry in entries:
        eid = entry.get("id", "?")
        if not eid or eid in seen_ids:
            errors.append(f"entry id missing or duplicated: {eid!r}")
        seen_ids.add(eid)
        for field in ("capability", "source_task", "conclusion", "source_status", "evidence_ref"):
            if not entry.get(field):
                errors.append(f"{eid}: missing field {field}")
        conclusion = entry.get("conclusion")
        source = entry.get("source_status")
        if conclusion not in CONCLUSIONS:
            errors.append(f"{eid}: conclusion {conclusion!r} outside {sorted(CONCLUSIONS)}")
        else:
            conclusions[conclusion] += 1
        if source in BLOCKED_SOURCES and conclusion in PROMOTIONS:
            errors.append(
                f"{eid}: PROMOTION - source_status {source} recorded as conclusion {conclusion}"
            )
        if conclusion in {"Unknown", "Unsupported", "UNSUPPORTED"} and not entry.get("fallback"):
            errors.append(f"{eid}: {conclusion} requires a non-empty fallback")
        ref = entry.get("evidence_ref")
        if ref and not ref_exists(ref):
            errors.append(f"{eid}: evidence_ref does not exist: {ref}")

    risks = data.get("risk_register") or []
    risk_ids = [r.get("risk_id") for r in risks]
    missing = [r for r in REQUIRED_RISKS if r not in risk_ids]
    if missing:
        errors.append(f"risk_register missing: {missing}")
    extra = [r for r in risk_ids if r not in REQUIRED_RISKS]
    if extra:
        errors.append(f"risk_register has unknown ids: {extra}")
    if len(risk_ids) != len(set(risk_ids)):
        errors.append("risk_register has duplicate risk_id")
    risk_conclusions: Counter[str] = Counter()
    for risk in risks:
        rid = risk.get("risk_id", "?")
        conclusion = risk.get("conclusion")
        if conclusion not in CONCLUSIONS:
            errors.append(f"{rid}: conclusion {conclusion!r} outside vocabulary")
        else:
            risk_conclusions[conclusion] += 1
        source = risk.get("source_status")
        if source in BLOCKED_SOURCES and conclusion in PROMOTIONS:
            errors.append(f"{rid}: PROMOTION - {source} recorded as {conclusion}")
        if not risk.get("fallback"):
            errors.append(f"{rid}: missing fallback")
        ref = risk.get("evidence_ref")
        if not ref:
            errors.append(f"{rid}: missing evidence_ref")
        elif not ref_exists(ref):
            errors.append(f"{rid}: evidence_ref does not exist: {ref}")

    conditions = data.get("i1_1_entry_conditions") or []
    if not conditions:
        errors.append("i1_1_entry_conditions is empty")
    for index, condition in enumerate(conditions):
        if not condition.get("condition"):
            errors.append(f"i1_1_entry_conditions[{index}]: empty condition")
        ref = condition.get("evidence_ref")
        if not ref:
            errors.append(f"i1_1_entry_conditions[{index}]: missing evidence_ref")
        elif not ref_exists(ref):
            errors.append(f"i1_1_entry_conditions[{index}]: evidence_ref does not exist: {ref}")

    counts = data.get("counts") or {}
    expected = {
        "entries_total": len(entries),
        "supported_or_pass": conclusions["Supported"] + conclusions["PASS"],
        "unsupported_or_unsupported_conclusion": conclusions["Unsupported"]
        + conclusions["UNSUPPORTED"],
        "unknown": conclusions["Unknown"],
        "risk_register_total": len(risks),
        "risk_unknown_or_unsupported": risk_conclusions["Unknown"]
        + risk_conclusions["Unsupported"]
        + risk_conclusions["UNSUPPORTED"],
    }
    for key, value in expected.items():
        if counts.get(key) != value:
            errors.append(f"counts.{key}={counts.get(key)!r}, recomputed {value}")
    by_conclusion = counts.get("by_conclusion") or {}
    for key in ("Supported", "PASS", "Unsupported", "UNSUPPORTED", "Unknown"):
        if by_conclusion.get(key) != conclusions[key]:
            errors.append(
                f"counts.by_conclusion.{key}={by_conclusion.get(key)!r}, "
                f"recomputed {conclusions[key]}"
            )

    if errors:
        print("FAIL conclusions-matrix self-check")
        for error in errors:
            print(" -", error)
        return 1

    facts.append(f"entries={len(entries)} by_conclusion={dict(conclusions)}")
    facts.append(f"risks={len(risks)} risk_by_conclusion={dict(risk_conclusions)}")
    facts.append(f"i1_1_entry_conditions={len(conditions)}")
    facts.append(f"i1_1_must_not_claim={len(data.get('i1_1_must_not_claim') or [])}")
    print("PASS conclusions-matrix self-check (no promotion, all evidence_ref exist, "
          "RISK-001..RISK-015 covered, i1_1_entry_conditions non-empty)")
    for fact in facts:
        print("  ", fact)
    return 0


if __name__ == "__main__":
    sys.exit(main())
