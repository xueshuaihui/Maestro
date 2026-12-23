"""Read-only metrics for a built-in workflow item package (handbook M-01..M-08).

Every metric is derived purely by reading the item directory (gates/*.yaml,
log.jsonl, escalations/*.md, evidence/, S6/exec.yaml, S7/gray.yaml, defects).
Nothing in this module writes to disk.
"""
from __future__ import annotations

import datetime as dt
import re
from pathlib import Path
from typing import Any

from . import documents
from .asset import load_asset, metric_defs

_TARGET_RE = re.compile(r"^\s*(>=|<=|==|>|<)\s*([0-9]+(?:\.[0-9]+)?)\s*(h)?\s*$")


def _read_gate_records(item_dir: Path) -> list[dict[str, Any]]:
    gates_dir = item_dir / "gates"
    if not gates_dir.is_dir():
        return []
    records: list[dict[str, Any]] = []
    for path in sorted(gates_dir.glob("*.yaml")):
        doc = documents.load_doc(item_dir, f"gates/{path.name}")
        if isinstance(doc, dict):
            records.append(doc)
    return records


def _log(item_dir: Path) -> list[dict[str, Any]]:
    from .engine import read_log

    return read_log(item_dir)


def _gate_cycle_hours(records: list[dict[str, Any]], log: list[dict[str, Any]], gate: dict[str, Any], ts: dt.datetime | None) -> float:
    stage = gate.get("stage")
    start = None
    for entry in log:
        if entry.get("event") == "stage.started" and (entry.get("stage") == stage or entry.get("gate_id") == gate.get("gate_id")):
            from .context import parse_ts

            parsed = parse_ts(entry.get("ts"))
            if parsed is not None:
                start = parsed
    from .context import parse_ts

    end = parse_ts(gate.get("ts"))
    started = parse_ts(gate.get("stage_started_at")) or start
    if end is None or started is None:
        return 0.0
    return max(0.0, (end - started).total_seconds() / 3600.0)


def _parse_target(target: str) -> tuple[str, float] | None:
    match = _TARGET_RE.match(str(target or ""))
    if not match:
        return None
    return match.group(1), float(match.group(2))


def _met(value: float | None, target: str) -> bool | None:
    if value is None:
        return None
    parsed = _parse_target(target)
    if parsed is None:
        return None
    op, bound = parsed
    if op == ">=":
        return value >= bound
    if op == "<=":
        return value <= bound
    if op == "==":
        return abs(value - bound) < 1e-9
    if op == ">":
        return value > bound
    if op == "<":
        return value < bound
    return None


def _escalation_rate(item_dir: Path) -> tuple[float, int]:
    from .engine import read_escalation

    directory = item_dir / "escalations"
    if not directory.is_dir():
        return 1.0, 0
    total = 0
    resolved = 0
    for path in sorted(directory.glob("*.md")):
        meta = read_escalation(item_dir, path.stem) or {}
        total += 1
        if meta.get("status") != "closed":
            continue
        from .context import parse_ts

        opened = parse_ts(meta.get("opened_at"))
        closed = parse_ts(meta.get("closed_at"))
        deadline = meta.get("deadline_hours")
        if opened is None or closed is None or not isinstance(deadline, (int, float)):
            continue
        if (closed - opened).total_seconds() / 3600.0 <= float(deadline) + 1e-9:
            resolved += 1
    return (resolved / total if total else 1.0), total


def _evidence_paths(item_dir: Path) -> list[str]:
    paths: list[str] = []
    evidence_dir = item_dir / "evidence"
    if evidence_dir.is_dir():
        for path in sorted(evidence_dir.rglob("*")):
            if path.is_file():
                paths.append(path.relative_to(item_dir).as_posix())
    index = documents.load_doc(item_dir, "D/evidence/index.yaml")
    if isinstance(index, dict) and isinstance(index.get("items"), list):
        for entry in index["items"]:
            if isinstance(entry, dict):
                rel = entry.get("file") or entry.get("path")
                if isinstance(rel, str) and rel.strip() and rel not in paths:
                    paths.append(rel)
    return paths


def compute_metrics(item_dir: Path | str, now: dt.datetime | None = None) -> dict[str, dict[str, Any]]:
    """Compute the 8 handbook metrics read-only.

    Returns ``{M-01: {id, key, name, value, target, met, formula, source, display}}``.
    ``value`` is ``None`` when the source data is missing (no fabrication).
    """
    item_dir = Path(item_dir)
    defs = {m["id"]: m for m in metric_defs(load_asset())}
    records = _read_gate_records(item_dir)
    log = _log(item_dir)
    results: dict[str, dict[str, Any]] = {}

    def store(metric_id: str, value: float | None, display: str = "") -> None:
        definition = defs.get(metric_id, {})
        target = str(definition.get("target", ""))
        results[metric_id] = {
            "id": metric_id,
            "key": definition.get("key", ""),
            "name": definition.get("name", ""),
            "value": value,
            "display": display,
            "target": target,
            "met": _met(value, target),
            "formula": definition.get("formula", ""),
            "source": definition.get("source", ""),
        }

    # M-01 first pass rate: attempt==1 and decision==pass / judged gates
    judged = [g for g in records if g.get("decision") in ("pass", "conditional", "reject", "terminate")]
    first_pass = [g for g in judged if g.get("decision") == "pass" and int(g.get("attempt") or 0) == 1]
    if judged:
        store("M-01", len(first_pass) / len(judged), f"{len(first_pass)}/{len(judged)}")
    else:
        store("M-01", None, "0/0")

    # M-02 rework rate: checks judged with attempt>1 / judged checks
    total_checks = 0
    reworked = 0
    for gate in records:
        for check in gate.get("checks") or []:
            if not isinstance(check, dict):
                continue
            total_checks += 1
            try:
                if int(check.get("attempt") or 1) > 1:
                    reworked += 1
            except (TypeError, ValueError):
                pass
    if total_checks:
        store("M-02", reworked / total_checks, f"{reworked}/{total_checks}")
    else:
        store("M-02", None, "0/0")

    # M-03 gate cycle time (hours)
    cycles = [_gate_cycle_hours(records, log, g, now) for g in judged]
    if cycles:
        value = sum(cycles) / len(cycles)
        store("M-03", value, f"{value:.2f}h")
    else:
        store("M-03", None, "")

    # M-04 escaped defect rate
    defects = documents.load_doc(item_dir, "S6/defects.yaml")
    if not isinstance(defects, dict):
        defects = documents.load_doc(item_dir, "S6/test-report.md")
    if isinstance(defects, dict):
        post = defects.get("post_release_found")
        pre = defects.get("pre_release_closed")
        if isinstance(post, (int, float)) and isinstance(pre, (int, float)) and pre > 0:
            store("M-04", float(post) / float(pre), f"{post}/{pre}")
        else:
            store("M-04", None, "")
    else:
        store("M-04", None, "")

    # M-05 escalation resolution within deadline
    rate, total_escalations = _escalation_rate(item_dir)
    store("M-05", rate, f"{total_escalations} escalations")

    # M-06 evidence completeness (T18 + readable)
    evidence_paths = _evidence_paths(item_dir)
    if evidence_paths:
        good = 0
        for rel in evidence_paths:
            ok, _missing, _readable = documents.t18_check(item_dir, rel)
            if ok:
                good += 1
        store("M-06", good / len(evidence_paths), f"{good}/{len(evidence_paths)}")
    else:
        store("M-06", None, "0/0")

    # M-07 regression automation coverage
    exec_doc = documents.load_doc(item_dir, "S6/exec.yaml")
    coverage: float | None = None
    if isinstance(exec_doc, dict):
        value = exec_doc.get("automation_coverage")
        if isinstance(value, (int, float)):
            coverage = float(value)
        else:
            auto = exec_doc.get("high_freq_automated")
            total = exec_doc.get("high_freq_total")
            if isinstance(auto, (int, float)) and isinstance(total, (int, float)) and total:
                coverage = float(auto) / float(total)
    store("M-07", coverage, "" if coverage is None else f"{coverage:.2f}")

    # M-08 auto rollback success rate
    gray = documents.load_doc(item_dir, "S7/gray.yaml")
    rollbacks = gray.get("auto_rollbacks") if isinstance(gray, dict) else None
    if isinstance(rollbacks, list):
        if not rollbacks:
            store("M-08", 1.0, "0/0")
        else:
            recovered = sum(
                1
                for entry in rollbacks
                if isinstance(entry, dict)
                and isinstance(entry.get("recovered_at"), str)
                and entry["recovered_at"].strip()
            )
            store("M-08", recovered / len(rollbacks), f"{recovered}/{len(rollbacks)}")
    else:
        store("M-08", None, "")

    return results


def observed_hours(item_dir: Path | str, now: dt.datetime | None = None) -> float | None:
    """Post-release observation window in hours (G8 veto input)."""
    item_dir = Path(item_dir)
    for rel in ("S7/gray.yaml", "S8/verify.md"):
        doc = documents.load_doc(item_dir, rel)
        if isinstance(doc, dict) and isinstance(doc.get("observed_hours"), (int, float)):
            return float(doc["observed_hours"])
    item = documents.load_doc(item_dir, "item.yaml")
    if isinstance(item, dict):
        metrics = item.get("metrics")
        if isinstance(metrics, dict) and isinstance(metrics.get("observed_hours"), (int, float)):
            return float(metrics["observed_hours"])
    return None


__all__ = ["compute_metrics", "observed_hours"]
