from pathlib import Path
import json
import yaml
from jsonschema import Draft202012Validator

ROOT = Path(__file__).resolve().parents[1]

import sys as _sys
_sys.path.insert(0, str(Path(__file__).resolve().parent))
from _docs_offline import need as _need

# 2026-12-26 documentation reset: this guard reads docs/templates/** and the task
# registry docs/tasks/tasks.yaml, both retired with the old documentation tree.
_need(
    [ROOT / "docs/templates/task-execution-plan.yaml", ROOT / "docs/tasks/tasks.yaml"],
    "orchestration templates + task registry (72 contract checks)",
    72,
)

cfg = yaml.safe_load((ROOT / ".maestro/agent-orchestration.yaml").read_text(encoding="utf-8"))
schema = json.loads((ROOT / ".maestro/schemas/agent-orchestration.schema.json").read_text(encoding="utf-8"))
Draft202012Validator(schema).validate(cfg)
assert cfg["execution_mode"] == "delegated_subagent_orchestration"
assert cfg["controller"]["may_implement_product_code"] is False
assert cfg["controller"]["may_review_own_implementation"] is False
assert cfg["continuous_execution"]["enabled"] is True
assert cfg["continuous_execution"]["continue_after_each_task_merge"] is True
assert cfg["continuous_execution"]["never_stop_only_because_one_task_is_done"] is True
assert cfg["controller_runtime"]["must_continue_after_each_task_merge"] is True
assert cfg["controller_runtime"]["must_not_treat_single_task_completion_as_session_completion"] is True
assert "controller_continuation" in cfg["subagents"]["required_runtime_capabilities"]
assert cfg["controller_runtime"]["execution_style"] == "long_running_orchestration_loop"
assert cfg["subagents"]["fallback_when_no_spawn_capability"] == "blocked_do_not_self_implement"
assert cfg["subagents"]["reviewer_must_differ_from_implementer"] is True
assert cfg["subagents"]["qa_verifier_must_differ_from_implementer"] is True

local_worker_schema = json.loads((ROOT / ".maestro/schemas/local-worker.schema.json").read_text(encoding="utf-8"))
local_worker = yaml.safe_load((ROOT / ".maestro/local-worker.example.yaml").read_text(encoding="utf-8"))
Draft202012Validator(local_worker_schema).validate(local_worker)
assert local_worker["agent_runtime"]["subagent_launch_mode"] == "auto-detect"
assert local_worker["agent_runtime"]["runtime_probe"]["status"] == "pending"
assert local_worker["agent_runtime"]["capabilities"]["spawn"] == "unknown"
assert local_worker["agent_runtime"]["cli_process"]["verified"] is False
assert set(local_worker["agent_runtime"]["capabilities"].keys()) == {"spawn", "wait_or_join", "independent_session", "pass_scoped_context", "capture_structured_result", "isolated_worktree", "controller_continuation"}
assert "repository_bootstrap_steward" in cfg["required_role_templates"]
assert "frontend_implementer" in cfg["required_role_templates"]
assert "backend_implementer" in cfg["required_role_templates"]
assert "fix_implementer" in cfg["required_role_templates"]
assert "baseline_auditor" in cfg["required_role_templates"]
assert "environment_probe" in cfg["required_role_templates"]
assert "git_hosting_auditor" in cfg["required_role_templates"]
for schema_name in ["task-execution-plan.schema.json", "subagent-result.schema.json", "client-validation.schema.json"]:
    Draft202012Validator.check_schema(json.loads((ROOT / ".maestro/schemas" / schema_name).read_text(encoding="utf-8")))
task_plan_schema = json.loads((ROOT / ".maestro/schemas/task-execution-plan.schema.json").read_text(encoding="utf-8"))
task_plan_example = yaml.safe_load((ROOT / "docs/templates/task-execution-plan.yaml").read_text(encoding="utf-8"))
Draft202012Validator(task_plan_schema).validate(task_plan_example)
assert task_plan_example["schema_version"] == 2
assert {g["method"] for g in task_plan_example["verification_matrix"]} == set(cfg["verification_policy"]["verification_matrix_methods"])
assert next(g for g in task_plan_example["verification_matrix"] if g["method"] == "real_client_operation")["applicability"] == "required"

assign_schema = json.loads((ROOT / ".maestro/schemas/bootstrap-assignments.schema.json").read_text(encoding="utf-8"))
assign = yaml.safe_load((ROOT / ".maestro/bootstrap-assignments.yaml").read_text(encoding="utf-8"))
Draft202012Validator(assign_schema).validate(assign)
collab = yaml.safe_load((ROOT / ".maestro/collaboration.yaml").read_text(encoding="utf-8"))
if collab["collaboration_enabled"] is False:
    assert assign["assignments"] == [], "fresh baseline must not pre-assign tasks before Kickoff/DoR"
else:
    # Enabled collaboration (D-7 serialized go-live): machine pools are allowed,
    # but the global uniqueness / legacy-pointer invariants still hold.
    records = assign["assignments"]
    assert records, "enabled collaboration must declare at least one machine assignment"
    seen_machines, seen_tasks = set(), set()
    for x in records:
        m = x["machine_alias"]
        assert m not in seen_machines, f"duplicate machine_alias: {m}"
        seen_machines.add(m)
        pool = x.get("task_pool") or [x["task_id"]]
        assert pool and pool[0] == x["task_id"], f"legacy task_id must equal task_pool[0]: {m}"
        assert len(pool) == len(set(pool)), f"duplicate task inside pool {m}"
        for tid in pool:
            assert tid not in seen_tasks, f"Task ID {tid} assigned to more than one machine"
            seen_tasks.add(tid)

required_files = [
    "docs/41_主Agent持续调度与Subagent编排规范.md",
    "docs/42_任务细化决策分级与人类审批边界.md",
    "docs/templates/subagent-task.md",
    "docs/templates/subagent-result.md",
    "docs/templates/task-execution-plan.yaml",
    "docs/templates/iteration-orchestration-ledger.md",
    "docs/43_标准研发工种角色模板与任务路由矩阵.md",
    "docs/templates/runtime-probe-report.md",
    "docs/templates/roles/client-operation-verifier.md",
    "docs/44_每迭代真实客户端验证与开发修复全验证闭环规范.md",
]
for rel in required_files:
    assert (ROOT / rel).is_file(), rel
role_templates = list((ROOT / "docs/templates/roles").glob("*.md"))
assert len(role_templates) == 20, len(role_templates)
for role_file in role_templates:
    body = role_file.read_text(encoding="utf-8")
    for token in ["Mission", "Required Inputs", "Responsibilities and Constraints", "Required Outputs", "Stop Conditions"]:
        assert token in body, (role_file.name, token)

guide = (ROOT / "AGENT_EXECUTION_GUIDE.md").read_text(encoding="utf-8")
proc = (ROOT / "docs/46_任务事务成本优化与快速推进方案.md").read_text(encoding="utf-8")
doc41 = (ROOT / "docs/41_主Agent持续调度与Subagent编排规范.md").read_text(encoding="utf-8")
doc42 = (ROOT / "docs/42_任务细化决策分级与人类审批边界.md").read_text(encoding="utf-8")
for token in ["Subagent", "task_pool", "不得在第一个任务结束后退出", "Integration/Release", "Head SHA", "分支", "controller_continuation", "docs/templates/roles/"]:
    assert token in guide, token
# PROC-001 retired the per-machine start prompts: their operating content (mode switch,
# workstation model, takeover) is now carried by the guide plus the process spec.
for prompt in [guide, proc]:
    for token in ["Subagent", "CR", "QA", "BLOCKED_SUBAGENT_RUNTIME_UNAVAILABLE", "runtime_probe"]:
        assert token in prompt, token
    assert any(term in prompt for term in ["持续执行", "持续调度", "连续任务", "工位"]), "must require an ongoing task loop"
for token in ["claim", "complete", "workstations", "dor_precheck", "gate.json"]:
    assert token in proc, token
assert "never_stop_only_because_one_task_is_done" in str(cfg["continuous_execution"])
assert "Implementer、CR、QA、Client Operation Verifier、E2E 必须至少是不同的 Agent Session" in doc41
assert "controller_continuation" in doc41
assert "runtime_probe.status != verified" in doc41
assert "Feature Branch 推送并创建 PR 后" in doc41
assert "Frontend / Backend / Desktop / Daemon / Adapter Implementer" in doc41
assert cfg["verification_policy"]["every_task_requires_real_client_operation_verification"] is True
assert cfg["verification_policy"]["every_iteration_exit_requires_integrated_real_client_demo"] is True
assert cfg["verification_policy"]["task_execution_plan_schema_version"] == 2
assert cfg["verification_policy"]["every_execution_plan_requires_verification_matrix"] is True
assert cfg["verification_policy"]["real_client_operation_cannot_be_not_applicable"] is True
assert cfg["verification_policy"]["no_implementer_spawn_before_verification_matrix_validated"] is True
assert cfg["subagents"]["client_verifier_must_differ_from_implementer"] is True
assert "real_client_operation_verification_passed" in cfg["delivery_pipeline"]["merge_gates"]
assert "合并后" in doc41 and "删除" in doc41
assert "D0" in doc42 and "D1" in doc42 and "D2" in doc42 and "D3" in doc42
assert "Decision Brief" in doc42
assert "每个任务必须 spawn 独立 `Client Operation Verifier`" in doc41
assert "新 Head SHA" in doc41

# Every task in the recommended I0.1 pools exists, the pools do not overlap, and all declared deps exist.
registry = yaml.safe_load((ROOT / "docs/tasks/tasks.yaml").read_text(encoding="utf-8"))
tasks = {t["task_id"]: t for t in registry["tasks"]}
pool_a = ["TASK-I0.1-001", "TASK-I0.1-004", "TASK-I0.1-005", "TASK-I0.1-006", "TASK-I0.1-008"]
pool_b = ["TASK-I0.1-002", "TASK-I0.1-003", "TASK-I0.1-007", "TASK-I0.1-009"]
assert not (set(pool_a) & set(pool_b))
for task_id in pool_a + pool_b:
    assert task_id in tasks, task_id
for t in tasks.values():
    assert t["client_validation"]["required"] is True, t["task_id"]
    assert t["client_validation"]["verifier_role"] == "client_operation_verifier"
    for dep in t.get("depends_on", []):
        assert dep in tasks, (t["task_id"], dep)

assert "TASK-I0.1-001" in tasks["TASK-I0.1-002"]["depends_on"]
assert "TASK-I0.1-001" in tasks["TASK-I0.1-007"]["depends_on"]
# D-14 (2026-12-05): the Windows-capable harness (009) is a hard prerequisite for the
# machine-B client gates and for the I0.1 summary task; 009 stays inside its own spike dir.
assert "TASK-I0.1-009" in tasks, "TASK-I0.1-009 missing"
assert "TASK-I0.1-009" in tasks["TASK-I0.1-008"]["depends_on"], "008 must not be closable before the Windows harness exists"
for tid in ("TASK-I0.1-002", "TASK-I0.1-003", "TASK-I0.1-007"):
    assert "TASK-I0.1-009" in tasks[tid]["depends_on"], (tid, "must depend on the cross-platform harness")
    assert tasks[tid]["client_validation"]["entrypoint"] == "docs/spikes/i0.1/TASK-I0.1-009/client-harness/", tid
assert all(s.startswith("docs/spikes/i0.1/TASK-I0.1-009/") for s in tasks["TASK-I0.1-009"]["write_scopes"])
print(f"PASS Agent orchestration contracts; required_files={len(required_files)}; roles={len(role_templates)}; tasks={len(tasks)}; pool_a={len(pool_a)}; pool_b={len(pool_b)}")
