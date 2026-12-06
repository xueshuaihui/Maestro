from pathlib import Path
import json
import re
import sys

import yaml

ROOT = Path(__file__).resolve().parents[1]

# D-10 (TASK-I0.1-008 PCR, APPROVED 2026-12-05): the original test only asserted
# that evidence packages EXIST, which made TASK-I0.1-008's "done" undecidable.
# Strengthened completion gate:
#   (1) TASK-I0.1-001..007 and TASK-I0.1-009 are all `completed` in tasks.yaml;
#   (2) every dependency result.json status is PASS or UNSUPPORTED;
#   (3) TASK-I0.1-008's own evidence reports PASS with every client scenario PASS;
#   (4) TASK-I0.1-008 has an ADR carrying a sign-off record.
# D-14 (2026-12-05): TASK-I0.1-009 (cross-platform Spike Client Harness) is a new
# dependency of 008, so the strengthened gate covers eight dependency packages;
# 008 must not be closable before the Windows-capable harness exists.
SPIKE_IDS = [f"TASK-I0.1-{i:03d}" for i in range(1, 8)] + ["TASK-I0.1-009"]
DEP_IDS = [f"TASK-I0.1-{i:03d}" for i in range(1, 8)] + ["TASK-I0.1-009"]
SUMMARY_ID = "TASK-I0.1-008"

missing = []
invalid = []

registry = yaml.safe_load((ROOT / "docs/tasks/tasks.yaml").read_text(encoding="utf-8"))
by_id = {t["task_id"]: t for t in registry["tasks"]}
for tid in DEP_IDS:
    status = by_id[tid].get("status")
    if status != "completed":
        invalid.append(f"tasks.yaml: {tid} status is {status!r}, must be completed (D-10 #1)")

for task_id in SPIKE_IDS:
    base = ROOT / "docs/spikes/i0.1" / task_id / "evidence"
    for name in ("summary.md", "environment.json", "result.json"):
        if not (base / name).is_file():
            missing.append(f"{task_id}/evidence/{name}")
    result_path = base / "result.json"
    if result_path.is_file():
        try:
            data = json.loads(result_path.read_text(encoding="utf-8"))
            if data.get("task_id") != task_id:
                invalid.append(f"{task_id}: result.task_id mismatch")
            if data.get("status") not in {"PASS", "UNSUPPORTED"}:
                invalid.append(
                    f"{task_id}: result.status {data.get('status')!r} not in {{PASS, UNSUPPORTED}} (D-10 #2)"
                )
        except Exception as exc:
            invalid.append(f"{task_id}: invalid JSON ({exc})")

# D-10 #3: the summary task itself must report PASS with every client scenario PASS.
summary_result = ROOT / "docs/spikes/i0.1" / SUMMARY_ID / "evidence" / "result.json"
if not summary_result.is_file():
    missing.append(f"{SUMMARY_ID}/evidence/result.json")
else:
    try:
        data = json.loads(summary_result.read_text(encoding="utf-8"))
        if data.get("task_id") != SUMMARY_ID:
            invalid.append(f"{SUMMARY_ID}: result.task_id mismatch")
        if data.get("status") != "PASS":
            invalid.append(f"{SUMMARY_ID}: result.status {data.get('status')!r} must be PASS (D-10 #3)")
        scenarios = data.get("client_scenarios") or []
        if not scenarios:
            invalid.append(f"{SUMMARY_ID}: client_scenarios missing/empty (D-10 #3)")
        for sc in scenarios:
            if sc.get("status") != "PASS":
                invalid.append(
                    f"{SUMMARY_ID}: client scenario {sc.get('scenario_id', '?')} status "
                    f"{sc.get('status')!r} must be PASS (D-10 #3)"
                )
    except Exception as exc:
        invalid.append(f"{SUMMARY_ID}: invalid JSON ({exc})")

# D-10 #4: an ADR under the summary task must exist and carry a sign-off record.
adr_dir = ROOT / "docs/spikes/i0.1" / SUMMARY_ID / "adr"
adr_files = sorted(adr_dir.glob("ADR-*.md")) if adr_dir.is_dir() else []
if not adr_files:
    invalid.append(f"{SUMMARY_ID}: no adr/ADR-*.md found (D-10 #4)")
else:
    signed = [a for a in adr_files if re.search(r"APPROVED|已签署", a.read_text(encoding="utf-8"))]
    if not signed:
        invalid.append(f"{SUMMARY_ID}: no ADR contains a sign-off record (APPROVED/已签署) (D-10 #4)")

if missing or invalid:
    if missing:
        print("Missing evidence:")
        for item in missing: print(" -", item)
    if invalid:
        print("Invalid evidence (D-10 strengthened gate):")
        for item in invalid: print(" -", item)
    sys.exit(1)
print("PASS I0.1 evidence gate (D-10/D-14): eight dependency packages PASS/UNSUPPORTED, "
      f"{SUMMARY_ID} PASS with all client scenarios PASS, ADR sign-off present")
