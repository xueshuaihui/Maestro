from pathlib import Path
import yaml, json, re
from jsonschema import Draft202012Validator

ROOT=Path(__file__).resolve().parents[1]

import sys as _sys
_sys.path.insert(0, str(Path(__file__).resolve().parent))
from _docs_offline import need as _need
_need([ROOT/"docs/tasks/tasks.yaml"], "task registry (34 registry/client-validation checks)", 34)
reg=yaml.safe_load((ROOT/"docs/tasks/tasks.yaml").read_text(encoding="utf-8"))
client_schema=json.loads((ROOT/".maestro/schemas/client-validation.schema.json").read_text(encoding="utf-8"))
Draft202012Validator.check_schema(client_schema)
plan_schema=json.loads((ROOT/".maestro/schemas/task-execution-plan.schema.json").read_text(encoding="utf-8"))
Draft202012Validator.check_schema(plan_schema)
result_schema=json.loads((ROOT/".maestro/schemas/subagent-result.schema.json").read_text(encoding="utf-8"))
Draft202012Validator.check_schema(result_schema)

tasks=reg["tasks"]
assert len(tasks)==132  # D-14 (2026-12-05): + TASK-I0.1-009 (cross-platform harness); was 128. DB-I1.1-003-001 (2026-12-07): + TASK-I1.1-015 (Desktop↔Daemon wiring); was 129. DB-I1.1-005-001 (2026-12-07): + TASK-I1.1-016 (Desktop/DB Diagnostics wiring, D3); was 130. DB-I1.1-003-002 (2026-12-08): + TASK-I1.1-017 (Desktop↔supervisor wiring, D2); was 131
ids=set()
for task in tasks:
    tid=task["task_id"]; cv=task.get("client_validation")
    assert cv, f"{tid}: missing client_validation"
    Draft202012Validator(client_schema).validate(cv)
    assert cv["required"] is True
    assert cv["verifier_role"]=="client_operation_verifier"
    assert cv["scenarios"], tid
    criteria = task.get("acceptance_criteria_items", [])
    assert criteria, f"{tid}: missing structured acceptance criteria"
    refs = [sc["acceptance_ref"] for sc in cv["scenarios"]]
    assert set(refs) == {f"AC-{i:02d}" for i in range(1, len(criteria)+1)}, (tid, refs, criteria)
    assert len(refs) >= len(criteria), tid
    assert cv["scenario_coverage_rule"] == "every_acceptance_criterion_must_map_to_at_least_one_real_client_scenario"
    for sc in cv["scenarios"]:
        assert sc["scenario_id"] not in ids, sc["scenario_id"]
        ids.add(sc["scenario_id"])
    card=(ROOT/"docs/tasks/cards"/f"{tid}.md").read_text(encoding="utf-8")
    assert "## 强制真实客户端操作验证（V1.9.2）" in card, tid
    assert "docs/44_每迭代真实客户端验证与开发修复全验证闭环规范.md" in card, tid
    for i, criterion in enumerate(criteria, 1):
        assert f"AC-{i:02d}：{criterion}" in card, (tid, i)
    for sc in cv["scenarios"]: assert sc["scenario_id"] in card, (tid,sc["scenario_id"])
    for test_id in ["TC-105","TC-106","TC-109"]: assert test_id in task["test_ids"], (tid,test_id)

by={t["task_id"]:t for t in tasks}
for task in tasks:
    if task["iteration"]=="I0.1" and task["task_id"]!="TASK-I0.1-001":
        assert "TASK-I0.1-001" in task["depends_on"], task["task_id"]
t001=by["TASK-I0.1-001"]["client_validation"]
assert t001["harness_foundation_task"] is True
assert t001["harness_must_be_real_runnable_desktop_app"] is True

# Task Execution Plan scenarios must be executable GUI scripts, not only acceptance prose.
sc_schema = plan_schema["properties"]["client_validation"]["properties"]["scenarios"]["items"]
for field in ["scenario_mode", "preconditions", "ui_steps", "expected_result", "failure_or_recovery", "cleanup_steps"]:
    assert field in sc_schema["required"], field
valid_plan = {
  "schema_version": 2, "parent_task_id": "TASK-TEST-001", "task_spec_sha256": "a" * 64, "base_commit": "abcdef0123456",
  "work_packages": [{"work_package_id":"WP-1","required_role":"desktop_implementer","objective":"test","scope":["src"],"non_goals":[],"write_scopes":["src"],"depends_on":[],"input_refs":[],"output_contract":["app"],"acceptance_criteria":["AC-01"],"test_commands":[],"test_environment":[],"parallel_group":"sequential","decision_level":"D0","human_approval_required":False}],
  "verification_matrix": [
    {"gate_id":"G-CR","method":"code_review","applicability":"required","required_role":"code_reviewer","rationale":"independent review","evidence_requirements":["review_sha"]},
    {"gate_id":"G-AUTO","method":"automated_unit_lint_typecheck","applicability":"required","required_role":"qa_verifier","rationale":"run automated checks","evidence_requirements":["commands"]},
    {"gate_id":"G-INT","method":"integration_contract_regression","applicability":"required","required_role":"qa_verifier","rationale":"run integration tests","evidence_requirements":["results"]},
    {"gate_id":"G-CLIENT","method":"real_client_operation","applicability":"required","required_role":"client_operation_verifier","rationale":"mandatory real GUI","evidence_requirements":["tested_commit_sha","client_build_id","scenario_results","screenshots_or_recording","sanitized_logs"]},
    {"gate_id":"G-E2E","method":"e2e_os_host","applicability":"not_applicable","required_role":"e2e_device_tester","rationale":"no expanded platform scope","non_applicability_reason":"example has no additional OS or Host target","evidence_requirements":["scope_review"]},
    {"gate_id":"G-SEC","method":"security_performance_accessibility","applicability":"not_applicable","required_role":"security_reviewer_or_specialist","rationale":"no security/performance-sensitive change","non_applicability_reason":"example does not touch security or critical performance","evidence_requirements":["risk_review"]}
  ],
  "risks":[], "decision_briefs":[],
  "client_validation":{"required":True,"verifier_role":"client_operation_verifier","client_kind":"maestro_desktop_client","entrypoint":"app","platform_scope":["macOS"],"scenarios":[{"scenario_id":"CLIENT-TEST-001-01","operation":"open feature","acceptance_ref":"AC-01","scenario_mode":"feature_path","preconditions":["app installed"],"ui_steps":["open app","click feature"],"expected_result":"feature shown","failure_or_recovery":"show error state","cleanup_steps":["remove fixture"]}],"evidence_required":["sha","build","os","session","steps","screenshot","logs"],"verification_loop":"after_each_fix_new_sha_rerun_every_required_verification_method_until_all_pass"}
}
Draft202012Validator(plan_schema).validate(valid_plan)
# Every verification method must appear once; real-client verification can never be waived.
methods_expected={"code_review","automated_unit_lint_typecheck","integration_contract_regression","real_client_operation","e2e_os_host","security_performance_accessibility"}
assert {g["method"] for g in valid_plan["verification_matrix"]} == methods_expected
invalid_matrix=json.loads(json.dumps(valid_plan)); invalid_matrix["verification_matrix"][3]["applicability"]="not_applicable"; invalid_matrix["verification_matrix"][3]["non_applicability_reason"]="not allowed"
assert list(Draft202012Validator(plan_schema).iter_errors(invalid_matrix)), "real client operation must remain required"
invalid_client_evidence=json.loads(json.dumps(valid_plan)); invalid_client_evidence["verification_matrix"][3]["evidence_requirements"]=["recording"]
assert list(Draft202012Validator(plan_schema).iter_errors(invalid_client_evidence)), "real client gate must require SHA/build/scenario/recording evidence"
invalid_na=json.loads(json.dumps(valid_plan)); invalid_na["verification_matrix"][4].pop("non_applicability_reason")
assert list(Draft202012Validator(plan_schema).iter_errors(invalid_na)), "not_applicable needs a pre-implementation reason"
invalid_smoke=json.loads(json.dumps(valid_plan)); invalid_smoke["client_validation"]["scenarios"][0]["scenario_mode"]="client_regression_smoke"
assert list(Draft202012Validator(plan_schema).iter_errors(invalid_smoke)), "client_regression_smoke must include mode_rationale"
invalid_plan=json.loads(json.dumps(valid_plan)); invalid_plan["client_validation"]["scenarios"][0].pop("ui_steps")
assert list(Draft202012Validator(plan_schema).iter_errors(invalid_plan)), "scenario without GUI steps must fail schema"

# Every iteration charter and session record has client + full verification gates.
# 2026-12-26 governance (docs/00 §8): docs/iterations/** is archived to docs/54, so the
# enumeration only runs while the tree exists; the archived count is reported, never hidden.
_iterdir=ROOT/"docs/iterations"
iterations=sorted(_iterdir.glob("I*.md")) if _iterdir.is_dir() else []
charters=[p for p in iterations if not p.name.endswith("-session.md")]
sessions=[p for p in iterations if p.name.endswith("-session.md")]
if not _iterdir.is_dir():
    print(f"ARCHIVED: docs/iterations charter/session enumeration skipped (0 of >=10 charters visible; conclusions in docs/54)")
else:
    assert len(charters)>=10, len(charters)
for p in charters:
    body=p.read_text(encoding="utf-8")
    assert "强制真实客户端验证与修复全验证闭环" in body, p.name
    assert "真实客户端 Demo" in body, p.name
    assert "verification_matrix" in body and "Schema V2" in body, p.name
for p in sessions:
    body=p.read_text(encoding="utf-8")
    assert "每任务客户端真实操作验证记录" in body, p.name
    assert "Fix → Full Reverification Loop" in body, p.name
    assert "六类验证矩阵记录（Schema V2）" in body, p.name

# Mandatory workflow references and no conditional-only client gate.
for rel in ["docs/41_主Agent持续调度与Subagent编排规范.md","docs/25_标准产品研发工作流与阶段门禁.md","AGENT_EXECUTION_GUIDE.md","docs/46_任务事务成本优化与快速推进方案.md"]:
    body=(ROOT/rel).read_text(encoding="utf-8")
    assert "Client Operation Verifier" in body or "client_operation_verifier" in body, rel
    assert "完整必需验证矩阵" in body or "完整必需验证" in body or "全量必需验证" in body, rel

# Result schema condition: verifier role must carry structured client evidence.
valid={"run_id":"r1","parent_task_id":"TASK-1","work_package_id":"WP-1","role":"client_operation_verifier","status":"PASS","base_sha":"abcdef1","changed_files":[],"tests":[],"environment":{},"evidence_refs":["evidence/client.png"],"known_limitations":[],"next_role":"orchestrator","handoff_summary":"done","client_operation_validation":{"tested_commit_sha":"abcdef1","client_build_id":"build1","client_version":"1.0","os_version":"macOS 15","tester_session_id":"s1","scenario_results":[{"scenario_id":"CLIENT-1","result":"PASS","steps":["click Start"],"expected":"running","actual":"running"}],"evidence_refs":["evidence/client.png"]}}
Draft202012Validator(result_schema).validate(valid)
invalid=dict(valid); invalid.pop("client_operation_validation")
assert list(Draft202012Validator(result_schema).iter_errors(invalid)), "client verifier without evidence should fail schema"

print(f"PASS client validation contracts: tasks={len(tasks)}, acceptance_criteria={sum(len(t.get('acceptance_criteria_items', [])) for t in tasks)}, scenarios={len(ids)}, verification_methods=6, iterations={len(charters)}, sessions={len(sessions)}")

ledger=(ROOT/"docs/templates/iteration-orchestration-ledger.md").read_text(encoding="utf-8")
assert "Per-task Six-Gate Verification Matrix (Schema V2)" in ledger
