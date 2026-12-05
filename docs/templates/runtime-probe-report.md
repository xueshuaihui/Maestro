# Subagent Runtime Capability Probe Report

- Machine Alias:
- Agent CLI / Provider:
- CLI Version:
- OS / Version:
- Probe Date (UTC):
- Launch Mode: native_subagent | separate_agent_cli_process | unsupported
- Profile File: `.maestro/local-worker.yaml` (never commit)

## Capability Results

| Capability | Test Procedure | Result (PASS/FAIL/NOT_TESTED) | Evidence |
|---|---|---|---|
| spawn | Spawn two no-op child Sessions with distinct IDs | | |
| wait_or_join | Wait for each child and collect final exit/result | | |
| independent_session | Verify child contexts/IDs are separate | | |
| pass_scoped_context | Pass distinct task prompt and exact write scope to each | | |
| capture_structured_result | Child writes machine-readable result and parent parses it | | |
| isolated_worktree | Verify children have different Worktree paths and no shared writable tree | | |
| controller_continuation | After first child returns, controller schedules second no-op child without user prompt | | |

## CLI Process Invocation (only if fallback mode is used)

- Executable:
- Exact argument template (no secrets):
- Prompt transport: file | stdin | argument
- Result transport: report_file | stdout_json
- Wait strategy: foreground_process | process_id | session_poll
- Session ID capture method:
- `cli_process.verified`: true | false

## Decision

- Runtime Probe Status: verified | blocked
- All seven required capabilities passed: yes | no
- Task Pool May Open: yes | no
- Blocker / Replacement Runtime Needed:

Do not include API keys, tokens, environment dumps, private prompts, or user secrets. Evidence may include sanitized command lines, test IDs, exit codes, process/session identifiers, and output hashes.
