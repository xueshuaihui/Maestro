# Subagent Task Contract

- Run ID:
- Parent Task ID:
- Work Package ID:
- Role:
- Required Agent Runtime / Session isolation:
- Plan Commit / Task Spec SHA:
- Base Commit:
- Branch / Worktree:
- Exact Write Scopes:
- Read-only References:
- Objective:
- In Scope:
- Out of Scope:
- Dependencies already merged:
- Input Artifacts / Hashes:
- Acceptance Criteria:
- Required Test Commands:
- Environment / OS / Host requirements:
- Safety and permission constraints:
- Expected output files / evidence:
- Handoff target role:
- Stop conditions (only scope/security/integrity blocker):

## Mandatory rules

1. Work only in the assigned branch/worktree and write scopes.
2. Do not change approved requirements/contracts without a Plan Change Request.
3. Report evidence and exact commands/exit codes; never claim an untested platform passes.
4. Do not perform another role's independent review or QA gate.
5. Return a structured result based on `docs/templates/subagent-result.md`.

## Mandatory Real Client Operation Verification
- Client Validation Required: true
- Client Kind / Entry Point:
- Scenario Manifest / Scenario IDs:
- Acceptance Criteria Mapping:
- Target OS / Client Build Requirements:
- Expected Screenshots / Screen Recording / Sanitized Logs:
- The Client Operation Verifier must use an independent Session and must test the exact PR Head SHA.
- Every fix that creates a new Head SHA invalidates prior verification and requires the full mandatory matrix to be rerun.
