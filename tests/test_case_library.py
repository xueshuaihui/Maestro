"""PROC-002 case library guards.

Keeps the case library honest as it grows. Run:
    .venv/bin/python3 tests/test_case_library.py

Checks
1. scripts/case_lint.py exits 0 (schema, ids, references, drift).
2. Every case file lives under cases/<domain>/ and is named after its cluster.
3. Every scenario id is unique across the whole library and prefixed by its cluster.
4. Every cluster declares at least one requirement that exists in traceability.csv.
5. No two clusters claim exactly the same requirement set with zero scenarios
   of their own kind (guards against the "copy-paste cluster" pattern that made
   the old 109 TCs unverifiable).
6. cases/coverage.json is regenerable and not hand-edited: regenerating must
   produce identical content.
"""
from __future__ import annotations

import json
import subprocess
import sys
import tempfile
from collections import defaultdict
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[1]
CASES = ROOT / "cases"
PY = sys.executable
errors: list[str] = []


def fail(msg: str) -> None:
    errors.append(msg)


# 1. lint must pass
lint = subprocess.run(
    [PY, str(ROOT / "scripts" / "case_lint.py")],
    capture_output=True, text=True, cwd=ROOT,
)
if lint.returncode != 0:
    fail("scripts/case_lint.py failed:\n" + (lint.stdout + lint.stderr)[-3000:])

files = sorted(CASES.glob("*/TC-*.yaml"))
if not files:
    fail("no case files found under cases/*/TC-*.yaml")

req_ids = {
    line.split(",")[0].strip()
    for line in (ROOT / "contracts" / "traceability.csv").read_text(encoding="utf-8-sig").splitlines()[1:]
    if line.strip()
}

seen_scenario: dict[str, Path] = {}
req_sets: dict[tuple[str, ...], list[str]] = defaultdict(list)
automation_counts: defaultdict[str, int] = defaultdict(int)

for path in files:
    doc = yaml.safe_load(path.read_text(encoding="utf-8"))
    if not isinstance(doc, dict):
        fail(f"{path}: not a mapping")
        continue
    cid = doc.get("cluster", "")
    domain = doc.get("domain", "")

    # 2. layout
    if path.parent.name != domain:
        fail(f"{path}: dir '{path.parent.name}' != domain '{domain}'")
    if path.stem != cid:
        fail(f"{path}: filename must equal cluster id '{cid}'")

    # 4. requirements resolve
    rids = doc.get("requirement_ids") or []
    if not rids:
        fail(f"{path}: empty requirement_ids")
    for rid in rids:
        if rid not in req_ids:
            fail(f"{path}: unknown requirement {rid}")
    req_sets[tuple(sorted(rids))].append(cid)

    scen = doc.get("scenarios") or []
    if not scen:
        fail(f"{path}: no scenarios")
    kinds = [s.get("kind") for s in scen if isinstance(s, dict)]
    if "happy" not in kinds:
        fail(f"{path}: no happy scenario")

    for s in scen:
        if not isinstance(s, dict):
            continue
        sid = s.get("id", "")
        # 3. unique + prefixed
        if sid in seen_scenario:
            fail(f"{path}: duplicate scenario {sid} (also {seen_scenario[sid]})")
        seen_scenario[sid] = path
        if not sid.startswith(f"{cid}."):
            fail(f"{path}: scenario {sid} not prefixed by {cid}")
        if not s.get("assertions"):
            fail(f"{path}: {sid} has no assertions")
        if not s.get("steps"):
            fail(f"{path}: {sid} has no steps")
        automation_counts[s.get("automation", "")] += 1

# 5. copy-paste cluster guard: identical requirement set with no scenario-level
#    differentiator (same kind multiset) is suspicious.
for ridset, cids in req_sets.items():
    if len(cids) > 1:
        sig = {}
        for cid in cids:
            path = next(p for p in files if p.stem == cid)
            doc = yaml.safe_load(path.read_text(encoding="utf-8"))
            sig[cid] = sorted(s.get("kind", "") for s in (doc.get("scenarios") or []))
        buckets = defaultdict(list)
        for cid, s in sig.items():
            buckets[tuple(s)].append(cid)
        for bucket in buckets.values():
            if len(bucket) > 1:
                fail(f"clusters {bucket} claim identical requirements {list(ridset)} with identical kind shape")

# 6. coverage.json must be reproducible
cov_path = CASES / "coverage.json"
if cov_path.exists():
    before = cov_path.read_text(encoding="utf-8")
    regen = subprocess.run(
        [PY, str(ROOT / "scripts" / "case_lint.py"), "--write"],
        capture_output=True, text=True, cwd=ROOT,
    )
    if regen.returncode != 0:
        fail("case_lint --write failed during reproducibility check")
    if cov_path.read_text(encoding="utf-8") != before:
        fail("cases/coverage.json was out of date; rerun scripts/case_lint.py --write")
else:
    fail("cases/coverage.json missing; run scripts/case_lint.py --write")

print(f"case files : {len(files)}")
print(f"scenarios  : {len(seen_scenario)}")
print(f"automation : {dict(automation_counts)}")

for e in errors:
    print(f"ERROR {e}")
if errors:
    print(f"\nFAIL: {len(errors)} error(s)")
    sys.exit(1)
print("\nPASS: case library guards green")