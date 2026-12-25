from pathlib import Path
import yaml, json
from jsonschema import Draft202012Validator

ROOT = Path(__file__).resolve().parents[1]

import sys as _sys
_sys.path.insert(0, str(Path(__file__).resolve().parent))
from _docs_offline import need as _need
_need([ROOT / "docs/tasks/tasks.yaml"], "task registry (18 launch-gate checks)", 18)
bootstrap = yaml.safe_load((ROOT / ".maestro/project-bootstrap.yaml").read_text(encoding="utf-8"))
registry = yaml.safe_load((ROOT / "docs/tasks/tasks.yaml").read_text(encoding="utf-8"))
tasks = {t["task_id"]: t for t in registry["tasks"]}
schema = json.loads((ROOT / ".maestro/schemas/project-bootstrap.schema.json").read_text(encoding="utf-8"))
Draft202012Validator(schema).validate(bootstrap)
worker_schema = json.loads((ROOT / ".maestro/schemas/local-worker.schema.json").read_text(encoding="utf-8"))
worker_example = yaml.safe_load((ROOT / ".maestro/local-worker.example.yaml").read_text(encoding="utf-8"))
Draft202012Validator(worker_schema).validate(worker_example)
assert ".maestro/local-worker.yaml" in (ROOT / ".gitignore").read_text(encoding="utf-8")
# Intent is "must not be shipped", i.e. not tracked. Asserting on the filesystem
# made every correctly configured machine red: BUILD §2.3 tells the operator to
# create this file, and it is gitignored on purpose.
import subprocess
_tracked = subprocess.run(
    ["git", "ls-files", "--error-unmatch", ".maestro/local-worker.yaml"],
    cwd=ROOT, capture_output=True, text=True)
assert _tracked.returncode != 0, "machine-local identity must not be shipped (it is tracked)"
if bootstrap["bootstrap_status"] == "not_initialized":
    assert bootstrap["active_iteration"] is None
assert "I0.1" in (ROOT / "docs/12_迭代路线图与里程碑.md").read_text(encoding="utf-8")
assert "PROJECT_BOOTSTRAP → I0.1" in (ROOT / "AGENT_EXECUTION_GUIDE.md").read_text(encoding="utf-8")
assert "I2.0 是 V1.0 之后增强阶段" in (ROOT / "AGENT_EXECUTION_GUIDE.md").read_text(encoding="utf-8")
# PROC-001 retired the two per-machine start prompts (2026-12-14). Machine bootstrap,
# mode switch and takeover now live in the single execution guide, so this gate asserts
# the surviving carriers instead of the removed files.
assert not (ROOT / "START_AGENT_1_FIRST_AGENT.md").exists(), "retired start prompt is back"
assert not (ROOT / "START_AGENT_2_SECOND_AGENT.md").exists(), "retired start prompt is back"
assert (ROOT / "docs/46_任务事务成本优化与快速推进方案.md").exists()
_guide = (ROOT / "AGENT_EXECUTION_GUIDE.md").read_text(encoding="utf-8")
assert "local-worker.yaml" in _guide
assert "MODE=LEGACY" in _guide and "resume.py" in _guide
assert (ROOT / "docs/40_I0.1_技术Spike执行与证据规范.md").exists()

# Every I0.1 task is a Spike, isolated to its own directory; no task may write production code.
for task in (t for t in registry["tasks"] if t["iteration"] == "I0.1"):
    scopes = task.get("write_scopes", [])
    assert scopes, task["task_id"]
    assert all(s.startswith(f"spikes/i0.1/{task['task_id']}/") for s in scopes if s.startswith("spikes/")), task["task_id"]
    assert all(not s.startswith(("src/", "src-tauri/")) for s in scopes), task["task_id"]
    assert task.get("readiness") == "ready"
    if bootstrap["bootstrap_status"] == "not_initialized":
        assert task.get("status") == "ready_for_refinement", "fresh baseline must require Kickoff/DoR before claims"

# The documented order makes I0.1 the first product iteration and keeps I2.0 post-V1.0.
route = (ROOT / "docs/12_迭代路线图与里程碑.md").read_text(encoding="utf-8")
ordered_route = "PROJECT_BOOTSTRAP → I0.1 → I1.1 → I1.2 → I1.3 → I1.4 → I1.5 → I1.6 → I1.7 → I1.8 → V1.0 Release Gate → I1.9 → I2.0"
assert ordered_route in route
print("PASS project launch gates: bootstrap and local worker schemas valid; machine identity excluded from Git; roadmap starts I0.1; I2.0 is post-V1.0; I0.1 task scopes isolated")
