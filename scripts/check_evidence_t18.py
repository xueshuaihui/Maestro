#!/usr/bin/env python3
"""T18 evidence checker: every evidence file must be readable and carry ts/version/producer.

Usage:
    python scripts/check_evidence_t18.py <item_dir> [rel_path ...]
    python scripts/check_evidence_t18.py <item_dir> --flow     # all evidence referenced by the flow's checks

When no explicit paths are given, the checker scans the evidence referenced by the
flow's gate records (``accessed_evidence``), the flow's declared check evidence,
``evidence/`` and the items of ``D/evidence/index.yaml``.

Exit codes: 0 all evidence valid; 1 violations found; 2 argument / IO error.
"""
from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
if str(ROOT / "scripts") not in sys.path:
    sys.path.insert(0, str(ROOT / "scripts"))

from workflow_engine import documents  # noqa: E402
from workflow_engine.asset import WORKFLOW_GATES, checks_by_id, load_asset  # noqa: E402
from workflow_engine.engine import is_evidence_path, read_gate_record  # noqa: E402


def collect_paths(item_dir: Path) -> list[str]:
    item = documents.load_doc(item_dir, "item.yaml")
    item = item if isinstance(item, dict) else {}
    wf = str(item.get("workflow_key") or "")
    asset = load_asset()
    by_id = checks_by_id(asset)
    paths: set[str] = set()
    for gate_id in WORKFLOW_GATES.get(wf, []):
        record = read_gate_record(item_dir, gate_id)
        if record:
            for check in record.get("checks") or []:
                if isinstance(check, dict):
                    for rel in check.get("accessed_evidence") or []:
                        if is_evidence_path(str(rel)):
                            paths.add(str(rel))
        gate = next((g for g in asset["gates"] if g["gate_id"] == gate_id), None)
        if gate:
            for check_id in gate.get("checks", []):
                check = by_id.get(check_id, {})
                declared = str(check.get("evidence", "")).split("#", 1)[0]
                if declared and is_evidence_path(declared):
                    paths.add(declared)
    evidence_dir = item_dir / "evidence"
    if evidence_dir.is_dir():
        for path in evidence_dir.rglob("*"):
            if path.is_file():
                paths.add(path.relative_to(item_dir).as_posix())
    index = documents.load_doc(item_dir, "D/evidence/index.yaml")
    if isinstance(index, dict) and isinstance(index.get("items"), list):
        for entry in index["items"]:
            if isinstance(entry, dict):
                rel = entry.get("file") or entry.get("path")
                if isinstance(rel, str) and rel.strip():
                    paths.add(rel)
    return sorted(paths)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="T18 evidence three-field checker")
    parser.add_argument("item_dir")
    parser.add_argument("paths", nargs="*", help="explicit evidence paths relative to item_dir")
    parser.add_argument("--json", action="store_true")
    args = parser.parse_args(argv)
    item_dir = Path(args.item_dir)
    if not item_dir.is_dir():
        print(f"check_evidence_t18: item directory not found: {item_dir}", file=sys.stderr)
        return 2
    paths = args.paths or collect_paths(item_dir)
    results = []
    failures = 0
    for rel in paths:
        ok, missing, readable = documents.t18_check(item_dir, rel)
        entry = {"path": rel, "ok": ok, "missing": missing, "readable": readable}
        results.append(entry)
        if not ok:
            failures += 1
    if args.json:
        print(json.dumps({"item_dir": str(item_dir), "total": len(results), "failures": failures, "results": results}, ensure_ascii=False, indent=2))
    else:
        for entry in results:
            if entry["ok"]:
                print(f"OK   {entry['path']}")
            elif not entry["readable"]:
                print(f"FAIL {entry['path']} :: 文件不存在或无法以 UTF-8 打开")
            else:
                print(f"FAIL {entry['path']} :: 缺少 T18 字段 {','.join(entry['missing'])}")
        print(f"T18 {'PASS' if failures == 0 else 'FAIL'} total={len(results)} failures={failures}")
    return 0 if failures == 0 else 1


if __name__ == "__main__":
    raise SystemExit(main())
