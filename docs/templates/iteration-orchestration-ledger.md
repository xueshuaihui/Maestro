# <ITERATION-ID> Orchestration Run Ledger

- Iteration:
- Plan Commit:
- Orchestrator Machine Alias:
- Controller Role:
- Task Pool:
- Runtime Subagent Mode: native_subagent | separate_cli_process | blocked
- Max Parallel Subagents:
- Last Sync SHA:
- Updated At:

## Queue Summary

| Task ID | State | Current Role/Session | Branch | PR | Head SHA | CR | QA | Client Operation | Verified SHA | E2E | Fix Round | Merge SHA | Cleanup | Blocker / Next Action |
|---|---|---|---|---|---|---|---|---|---|---|---|

## Decisions / Approvals

| Decision ID | Level | Recommendation | Approval State | Affected Tasks |
|---|---|---|---|---|

## Handoffs

| From Role | To Role | Artifact / Commit | Accepted At | Status |
|---|---|---|---|---|

## Iteration Exit Evidence

- [ ] All required parent tasks merged
- [ ] Required CR/QA/E2E reports attached
- [ ] Merge commits verified on default branch
- [ ] Feature branches cleaned or cleanup_pending explicitly listed
- [ ] Risks and ADRs updated
- [ ] Iteration Exit Criteria verified

## Mandatory Client Operation Evidence

| Task ID | Scenario IDs | Tested Commit SHA | Client Build | OS | Verifier Session | Result | Screenshot/Recording/Logs |
|---|---|---|---|---|---|---|---|

## Fix → Full Reverification Loop

| Round | Finding IDs | Fix Commit | New Head SHA | Matrix SHA | CR | Automated | Integration/Contract/Regression | Real Client | E2E/OS/Host | Security/Perf/A11y | All Gates |
|---|---|---|---|---|---|---|---|---|

## Iteration Candidate Client Demo
- Candidate SHA:
- Build ID / Version:
- OS / Architecture:
- Core flows / expected / actual:
- Tester Session:
- Screenshot/recording/log evidence:
- Smoke/Regression result:
- Final result: NOT_TESTED


## Per-task Six-Gate Verification Matrix (Schema V2)
每个任务必须有六类 Gate 的 applicability、执行角色、tested SHA、状态和证据引用。真实客户端 Gate 永远 required；其他 not_applicable 必须有开发前的 Planner 理由。

| Task ID | Gate Method | Applicability | Required Role | Tested Head SHA | Status | Evidence Ref / Not-Applicable Reason |
|---|---|---|---|---|---|---|
| | code_review | required / not_applicable | code_reviewer | | NOT_TESTED | |
| | automated_unit_lint_typecheck | required / not_applicable | qa_verifier | | NOT_TESTED | |
| | integration_contract_regression | required / not_applicable | qa_verifier | | NOT_TESTED | |
| | real_client_operation | required (never N/A) | client_operation_verifier | | NOT_TESTED | |
| | e2e_os_host | required / not_applicable | e2e_device_tester | | NOT_TESTED | |
| | security_performance_accessibility | required / not_applicable | security_reviewer_or_specialist | | NOT_TESTED | |
