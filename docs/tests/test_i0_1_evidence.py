from pathlib import Path
import json
import sys

ROOT = Path(__file__).resolve().parents[1]
REQUIRED = [f"TASK-I0.1-{i:03d}" for i in range(1, 8)]
missing = []
invalid = []
for task_id in REQUIRED:
    base = ROOT / "spikes/i0.1" / task_id / "evidence"
    for name in ("summary.md", "environment.json", "result.json"):
        if not (base / name).is_file():
            missing.append(f"{task_id}/evidence/{name}")
    result_path = base / "result.json"
    if result_path.is_file():
        try:
            data = json.loads(result_path.read_text(encoding="utf-8"))
            if data.get("task_id") != task_id:
                invalid.append(f"{task_id}: result.task_id mismatch")
            if data.get("status") not in {"PASS", "FAIL", "UNSUPPORTED", "NOT_TESTED", "BLOCKED"}:
                invalid.append(f"{task_id}: invalid status")
        except Exception as exc:
            invalid.append(f"{task_id}: invalid JSON ({exc})")
if missing or invalid:
    if missing:
        print("Missing evidence:")
        for item in missing: print(" -", item)
    if invalid:
        print("Invalid evidence:")
        for item in invalid: print(" -", item)
    sys.exit(1)
print("PASS I0.1 evidence structure: all seven Spike result packages are present and parseable")
