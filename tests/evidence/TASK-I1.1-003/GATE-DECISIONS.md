# Gate Owner Decisions — TASK-I1.1-003

Verified head: `f029a979e5297e122f38015f02db63d71536e3be`

| ID | Gate / finding | Decision | Rationale |
|---|---|---|---|
| D-1 | G-CR round 1 BLOCKER-1 (passive instance decision, no cross-process lock) | ACCEPT fix via PCR-I1.1-003-002 | 015 `spawn_gate` is only an in-process Mutex; atomic `create_new`/advisory lock is required by AC-01. Scope expanded by audited state PR #84, AC/client scenarios unchanged. |
| D-2 | G-CR round 1 MAJOR-2 (TC-034/042/105/106/109 mapping) | ACCEPT fix | Final head has explicit TC tests/mapping in `IMPLEMENTATION-NOTES.md`; TC-105 is explicitly G-CLIENT-owned, not skipped. |
| D-3 | G-SEC round 2 SEC2-01/02 HIGH (rename/check-unlink TOCTOU) | ACCEPT fix | Replaced with kernel advisory lock held on stable descriptor; no check-then-rename/remove race remains; SEC3 PASS_WITH_NON_BLOCKING_RESIDUAL. |
| D-4 | G-SEC round 2 SEC2-03 MEDIUM (force-restart overlap) | ACCEPT fix | Lock is held until real process exit and publication is cross-checked before bind/publish; E2E3 46/46 assertions pass. |
| D-5 | G-SEC round 3 residuals SEC3-R1/R2/R3 | ACCEPT as non-blocking | Lock contains no secret and lives in per-user runtime dir; JSON depth is bounded; Windows advisory-lock branch is compile-checked but no Windows host is available this session. |
| D-6 | G-CLIENT abnormal-exit stimulus | ACCEPT with disclosure | Activity Monitor row was not AX-operable; a real `kill -9` on the real daemon PID was used. All three scenarios were observed through the real client GUI, CID/screenshots/logs bound to the final head. |
| D-7 | Earlier round-1/2 gate reports | RETAIN for audit, not evidence | New Head SHAs invalidate earlier evidence; final verdicts use CR3/QA3/SEC3/E2E3/round-20261212-final only. |
