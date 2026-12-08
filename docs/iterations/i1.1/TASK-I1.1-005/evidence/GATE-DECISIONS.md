# GATE-DECISIONS — TASK-I1.1-005 (verification round 2)

| Field | Value |
|---|---|
| Task | `TASK-I1.1-005` — SQLite migration, backup and Repository foundation |
| PR | [#70](https://github.com/xueshuaihui/Maestro/pull/70) |
| Reviewed head SHA | `038630f1d43b5e073e2c4130be30b3f1769041ee` |
| Base commit | `4f71f575547d52c3556e8cc2eca28f527d1d92ff` (`main`) |
| Round | 2 (post-fix re-verification of `a572853` → `038630f`) |
| Task status | `claimed_pending_completion` — not yet completed: G-CLIENT is deferred, not passed |

This file is the single index of gate verdicts. It records the verdicts the three
independent round-2 reports actually issued; it does not add any.

| Gate | Verdict | Report carrying it | Reviewed SHA | Why |
|---|---|---|---|---|
| `G-CR` | **APPROVE** | `evidence/reviews/REVIEW-CR2-I1.1-005-20261208T171146Z.md` | `038630f` | 17 of 19 round-1 items CLOSED; CR-005-004 partially closed, CR-005-011 accepted NIT; all new findings are MINOR/NIT, no BLOCKER or MAJOR. |
| `G-AUTO` | **PASS** | `evidence/qa/QA2-I1.1-005-20261208T170855Z.md` | `038630f` | 81 tests passed / 0 failed / 0 ignored; `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` exit 0. |
| `G-INT` | **PASS** | `evidence/qa/QA2-I1.1-005-20261208T170855Z.md` | `038630f` | 12/12 matrix commands exit 0 in an LF worktree; manifest 261/261; cold `--offline --locked` build exit 0. |
| `G-CLIENT` | **DEFERRED_TO_TASK-I1.1-016** | `evidence/verifier/CLIENT-VERIFY-I1.1-005-20261208T164820Z.md` | `038630f` (tested commit); backfill to be recorded at 016's Head SHA | Approved A′ deferral (PCR-I1.1-005-001): this Head SHA exposes no DB controls and no `db.*` commands, so `CLIENT-TASK-I1.1-005-01/-02` cannot run here. Obligation is mandatory at **TASK-I1.1-016's Head SHA**; if either scenario FAILs there, TASK-I1.1-005 reverts from `completed` to `claimed`. |
| `G-E2E` | **NOT_APPLICABLE** | `docs/iterations/i1.1/TASK-I1.1-005/TASK-EXECUTION-PLAN.yaml` | `038630f` | Approved non-applicability reason: 005 only adds an in-process DB execution layer — no installer change, no OS integration surface, no process-topology change; install/uninstall paths belong to 002/015. |
| `G-SEC` | **PASS_WITH_NON_BLOCKING_RESIDUAL** | `evidence/security/SEC2-I1.1-005-20261208T171019Z.md` | `038630f` | Round-1 MAJORs SEC-01/SEC-03 CLOSED; new residuals SEC-R2-01 (MINOR, guard hardening) and SEC-R2-02 (NIT, pre-existing doc/robustness) accepted as non-blocking. |

## G-CLIENT is not a PASS

`G-CLIENT` is recorded as `DEFERRED_TO_TASK-I1.1-016`. It must never be written as
`PASS` for this task, and no evidence file in this directory claims one. The two
deferred scenario IDs are `CLIENT-TASK-I1.1-005-01` (AC-01) and
`CLIENT-TASK-I1.1-005-02` (AC-02); `backfill_head_sha` is `PENDING` until 016's
Head SHA exists. Machine-readable form: `evidence/result.json`.

## Residual register (non-blocking)

Open residuals are listed with severity and follow-up owner in
`evidence/result.json` → `residual_findings` (CR2 `N-1`…`N-11`, `CR-005-004`,
`CR-005-011`; SEC2 `SEC-R2-01`, `SEC-R2-02`; QA2 `F-003`, `F-004`, `F-005`).
Cheap-guard and documentation items are tracked in the backlog; the two items
whose behaviour is exercised by the Diagnostics surface (`SEC-R2-02`, `F-004`)
are owned by `TASK-I1.1-016`.
