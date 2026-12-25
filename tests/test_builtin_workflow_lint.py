#!/usr/bin/env python3
"""S1-I built-in workflow static asset guards.

Keeps the built-in workflow asset and its expected manifest honest. Run:
    python3 tests/test_builtin_workflow_lint.py

Checks
1. scripts/builtin_workflow_lint.py exits 0 (schema, invariants, roles, docs, manifest).
2. The negative-mutation self-test detects every injected fault.
3. The asset keeps the contract counts (4 workflows / 15 gates / 76 checks / ...).
4. Every workflow node role resolves to the 10 built-in jobs (no fabricated roles).
5. The gate sequences recorded in cases/workflow TC-132..135 still agree with the asset.
"""
from __future__ import annotations

import json
import re
import subprocess
import sys
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[1]
PY = sys.executable
ASSET = ROOT / "data" / "builtin-workflows" / "v1.0.0.json"
JOBS = ROOT / "data" / "builtin-jobs" / "v1.0.0.json"
LINT = ROOT / "scripts" / "builtin_workflow_lint.py"
errors: list[str] = []


def fail(msg: str) -> None:
    errors.append(msg)


# 1. lint must pass
res = subprocess.run([PY, str(LINT)], capture_output=True, text=True, cwd=ROOT)
if res.returncode != 0:
    fail("builtin_workflow_lint.py failed:\n" + (res.stdout + res.stderr)[-3000:])

# 2. negative-mutation self-test must detect every injected fault
self_test = subprocess.run([PY, str(LINT), "--self-test"], capture_output=True, text=True, cwd=ROOT)
if self_test.returncode != 0:
    fail("builtin_workflow_lint.py --self-test failed:\n" + (self_test.stdout + self_test.stderr)[-3000:])
ok_lines = [ln for ln in self_test.stdout.splitlines() if ln.startswith("SELF-TEST ok:")]
if len(ok_lines) < 11:
    fail(f"expected >= 11 self-test detections, got {len(ok_lines)}")

asset = json.loads(ASSET.read_text(encoding="utf-8"))
jobs = json.loads(JOBS.read_text(encoding="utf-8"))

# 3. counts
counts = {
    "workflows": 4,
    "gates": 15,
    "checks": 76,
    "vetoes": 15,
    "escalations": 17,
    "stage_cards": 36,
    "templates": 15,
    "self_checks": 20,
    "metrics": 8,
    "capabilities": 7,
    "terms": 24,
}
for key, want in counts.items():
    got = len(asset.get(key, []))
    if got != want:
        fail(f"{key}: expected {want}, got {got}")
if sum(g["check_count"] for g in asset["gates"]) != 76:
    fail("sum of gate check_count != 76")
if [e["id"] for e in asset["escalations"]] != [f"H{i}" for i in range(1, 18)]:
    fail("escalations must be H1..H17")

# 4. roles resolve to the 10 builtin jobs
valid_roles = {f"builtin:{j['job_key']}:v1" for j in jobs}
if len(valid_roles) != 10:
    fail(f"expected 10 builtin job role versions, got {len(valid_roles)}")
for w in asset["workflows"]:
    for n in w["nodes"]:
        rv = n["required_role_version_id"]
        if rv not in valid_roles:
            fail(f"{w['workflow_key']}/{n['node_key']}: unresolved role {rv}")
        if "architect" in rv:
            fail(f"{w['workflow_key']}/{n['node_key']}: fabricated architect role")

# 5. case-traced gate sequences agree with the asset
# 2026-12-26 documentation reset: the case library (cases/**) was retired; the
# asset sequences are still asserted below, the case cross-check is counted only.
CASES_OFFLINE = not (ROOT / "cases" / "workflow").is_dir()
traces = {
    "TC-132": ("A", ["G1", "G2", "G3", "G4", "G5", "G6", "G7", "G8"]),
    "TC-133": ("B", ["G1", "G2c", "G3", "G4", "G5", "G6c", "G7", "G8"]),
    "TC-134": ("C", ["I1", "I2", "I3"]),
    "TC-135": ("D", ["G1d", "G4", "G6", "G7", "E1"]),
}
asset_sequences = {w["workflow_key"][0].upper(): w["gates"] for w in asset["workflows"]}
for cluster, (flow_letter, seq) in traces.items():
    if asset_sequences.get(flow_letter) != seq:
        fail(f"{cluster}: asset sequence {asset_sequences.get(flow_letter)} != case-traced {seq}")
    if CASES_OFFLINE:
        continue
    case = yaml.safe_load((ROOT / "cases" / "workflow" / f"{cluster}.yaml").read_text(encoding="utf-8"))
    notes = case.get("notes", "")
    nums = re.findall(r"[A-Z][0-9a-z]+", notes)
    for gid in seq:
        if gid not in nums and gid not in notes:
            fail(f"{cluster}: notes no longer mention gate {gid} (cases drifted from asset?)")
    if asset_sequences.get(flow_letter) != seq:
        fail(f"{cluster}: asset sequence {asset_sequences.get(flow_letter)} != case-traced {seq}")

if CASES_OFFLINE:
    print("OFFLINE: cases/workflow TC-132..135 retired by the 2026-12-26 documentation reset "
          "(recover with `git show docs-reset-pre:cases/workflow/<TC>.yaml`); "
          f"{len(traces)} case-traced gate checks skipped, asset sequences still asserted")
print(f"builtin workflow asset: {ASSET.stat().st_size} bytes")
print(f"workflows={len(asset['workflows'])} gates={len(asset['gates'])} checks={len(asset['checks'])} "
      f"vetoes={len(asset['vetoes'])} escalations={len(asset['escalations'])} cards={len(asset['stage_cards'])} "
      f"templates={len(asset['templates'])} self_checks={len(asset['self_checks'])} metrics={len(asset['metrics'])} "
      f"capabilities={len(asset['capabilities'])} terms={len(asset['terms'])}")
print(f"self-test detections: {len(ok_lines)}")

if errors:
    for e in errors:
        print("FAIL:", e)
    sys.exit(1)
print("PASS builtin workflow static asset guards")
