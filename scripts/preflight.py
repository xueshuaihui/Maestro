#!/usr/bin/env python3
"""Delivery preflight: run the 20 handbook self-checks (SC-01..SC-20).

Usage:
    python scripts/preflight.py <item_dir> [--json] [--out PATH]

Exit codes: 0 all 20 self-checks pass; 1 at least one check failed (the failing
SC ids are printed); 2 argument / IO error.
"""
from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
if str(ROOT / "scripts") not in sys.path:
    sys.path.insert(0, str(ROOT / "scripts"))

from workflow_engine.preflight_checks import run_preflight  # noqa: E402


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Built-in workflow delivery preflight (SC-01..SC-20)")
    parser.add_argument("item_dir", help="item package directory (contains item.yaml)")
    parser.add_argument("--json", action="store_true", help="print JSON result")
    parser.add_argument("--out", help="write JSON result to this path")
    args = parser.parse_args(argv)

    item_dir = Path(args.item_dir)
    if not item_dir.is_dir():
        print(f"preflight: item directory not found: {item_dir}", file=sys.stderr)
        return 2
    try:
        result = run_preflight(item_dir)
    except OSError as exc:
        print(f"preflight: IO error: {exc}", file=sys.stderr)
        return 2

    if args.out:
        out_path = Path(args.out)
        out_path.parent.mkdir(parents=True, exist_ok=True)
        out_path.write_text(json.dumps(result, ensure_ascii=False, indent=2) + "\n", encoding="utf-8", newline="\n")

    if args.json:
        print(json.dumps(result, ensure_ascii=False, indent=2))
    else:
        for check in result["checks"]:
            status = "PASS" if check["ok"] else "FAIL"
            line = f"{check['id']} {status} [{check['automation']}] {check['title']} :: {check['detail']}"
            print(line)
        print(f"PREFLIGHT {'PASS' if result['all_pass'] else 'FAIL'} passed={result['passed']}/{result['total']} failed={result['failed']}")
    return 0 if result["all_pass"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
