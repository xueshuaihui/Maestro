# Gate Owner Decisions — TASK-I1.1-010

Verified head: `7b77d065072bee130e697e4e49b378cf4a2db9e2`

| ID | Finding | Decision | Rationale |
|---|---|---|---|
| D-1 | PCR-001 DoR BLOCKED (non-existent asset scopes) | ACCEPT D2 in-place scope expansion | Actual observability code lives in desktop/daemon/frontend; AC unchanged; two frozen client scenarios retained. |
| D-2 | Planner invented CLIENT-TASK-I1.1-010-03 | REJECT | No such frozen scenario; failure/recovery stays inside the two scenarios' `failure_or_recovery` fields. |
| D-3 | CR F-01 out-of-scope checksum manifest | ACCEPT PCR-002 state PR | CI requires manifest sync; existing state PR precedent; gate-owner exception would weaken diff⊆scope判据. |
| D-4 | CR F-02 causation suffix / Diagnostics direct render | ACCEPT fix | Strict regex + allowlist and redaction before render; tests added; SEC2/CR2 confirmed closed. |
| D-5 | CR F-03 bearer redaction only first occurrence | ACCEPT fix | All-occurrence deterministic redaction; negative test added. |
| D-6 | G-E2E Windows WebView2 NOT_TESTED | ACCEPT non-blocking residual | No Windows host in this session; macOS native GUI and real daemon paths PASS; DOC-044 allows grounded NOT_TESTED. |
| D-7 | G-SEC Unicode/ANSI residual | ACCEPT non-blocking residual | Unreachable from current log paths and outside frozen AC-02 credential scope. |
| D-8 | QA2 F-01 untracked binary in shared worktree | ACCEPT as environmental | Clean checkout at same SHA passed; guard and evidence untouched. |
| D-9 | Round-1 gate reports | RETAIN for audit, not evidence | New Head SHA invalidates earlier evidence; final verdicts use CR2/QA2/SEC2/E2E2/round-20261212-final only. |
