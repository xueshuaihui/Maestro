# MANIFEST — V1.10.0

- Product: Maestro V3.2 / target release V1.0
- Engineering docs: V1.10.0
- Database schema: 1.4.0
- ACP: official Rust SDK, stable ACP v1; target Host/OS capability requires real testing
- Tasks: 128 task cards, 360 atomic acceptance criteria, 360 one-to-one mapped client GUI scenarios; task readiness is separate from lifecycle status and active iteration gate
- First product iteration: I0.1; required pre-iteration gate: PROJECT_BOOTSTRAP
- V1.0 main path: I0.1 → I1.1 → I1.2 → I1.3 → I1.4 → I1.5 → I1.6 → I1.7 → I1.8
- Post V1.0: I1.9 → I2.0
- Agent execution model: Orchestrator + delegated Subagents; continuous task-pool scheduling; independent CR/QA/E2E; integration merge and feature-branch cleanup
- Added docs: DOC-041, DOC-042, DOC-043, DOC-044, DOC-045; added orchestration config/schema, local runtime capability and CLI process invocation probe, runtime probe report, and 20 role-specific Subagent prompt templates; main-branch collaboration and task-claim JSON Schemas
- Encoding: UTF-8; ZIP entry names use UTF-8
- Status: Implementation Candidate / User Review Required
- No claim is made that runtime Subagent capability, real Agent Host, OS, Git Hosting, CI or UI E2E certification is already implemented or passed.
- Mandatory task-level real client operation verification with independent Client Operation Verifier; each of 360 ACs maps to a real GUI scenario. Task Execution Plan Schema V2 requires six explicit verification gates; real-client operation is never not_applicable and all other not_applicable decisions require pre-implementation rationale. Every new PR Head SHA invalidates old evidence and triggers the full required verification matrix; iteration-level integrated real-client Demo/Smoke/Regression is mandatory.


## V1.10.0 领取机制基线

- `docs/tasks/tasks.yaml` 在远程 `main` 是唯一任务状态权威。
- Claim 必须先在 main 写入 `claimed` 并远程确认，之后才可创建功能分支。
- 功能 PR 合入 main 并核验 Merge SHA 后，在 main 写入 `completed` 并远程确认；确认前不得 Claim 下一任务。
- `collaboration_enabled=false` 保持关闭状态，等待目标 Git Hosting 真实双机验收。

- Main-branch claim protocol tests: machine-pool global uniqueness, claim/completion schema lifecycle, two-worker main fast-forward CAS race, feature-branch gate and completed-before-next-claim sequence.
