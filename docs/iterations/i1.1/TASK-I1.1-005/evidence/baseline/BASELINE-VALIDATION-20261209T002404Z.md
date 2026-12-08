# Baseline Validation Report — TASK-I1.1-005

| Field | Value |
|---|---|
| RUN_ID | `BASELINE-VALIDATION-20261209T002404Z` |
| Role | Baseline Validation Subagent (independent, read-only) |
| Role template | `docs/templates/roles/baseline-auditor.md` |
| Repo root | `D:\WWW\Maestro` |
| Branch | `main` |
| HEAD SHA (validated) | `74a86f05b65ebd88fa0c585d24f85b98b10753eb` |
| origin/main | `74a86f05b65ebd88fa0c585d24f85b98b10753eb` (HEAD == origin/main) |
| Working tree | clean (`git status --porcelain` empty before and after runs) |
| Interpreter | `C:\Users\xuesh\.dsh\dsh-runtimes\dsh-primary-runtime\dependencies\python\python.exe` |
| Python version | Python 3.12.14 (`main, Sep  1 2026, 14:17:39`) `[MSC v.1944 64 bit (AMD64)]` |
| PyYAML | 6.0.4 |
| jsonschema | 4.26.0 |
| Host shell | Windows PowerShell (`pwsh -Command`) |
| Mandate | `AGENT_EXECUTION_GUIDE.md` §10 (six guards) + three additional contract guards touched by the resumed task |

## Purpose

Independent baseline verification performed before the resumed I1.1-005 task work. The
six commands below are mandated by `AGENT_EXECUTION_GUIDE.md` §10; commands 7–9 were added
because the resumed task touches claim protocol, schema invariants, and client validation.

All commands were executed **from the repo root** (`D:\WWW\Maestro`) with the pinned bundled
interpreter. Each command's combined stdout+stderr was captured and its exact exit code recorded.

## Command / exit code / verdict

| # | Command | Exit code | Verdict |
|---|---|---|---|
| 1 | `python tests/test_task_readiness.py` | `0` | PASS |
| 2 | `python tests/test_document_contracts.py` | `0` | PASS |
| 3 | `python tests/test_doc_encoding.py` | `0` | PASS |
| 4 | `python tests/test_i2_contracts.py` | `0` | PASS |
| 5 | `python tests/test_project_launch_gates.py` | `0` | PASS |
| 6 | `python tests/test_agent_orchestration_contracts.py` | `0` | PASS |
| 7 | `python tests/test_main_branch_claim_protocol.py` | `0` | PASS |
| 8 | `python tests/test_schema_invariants.py` | `0` | PASS |
| 9 | `python tests/test_client_validation_contracts.py` | `0` | PASS |

**Overall: PASS (9/9, exit code 0).** No failing assertion occurred; there are no failure
excerpts to report.

## Verbatim stdout of each command

### 1. `python tests/test_task_readiness.py` — exit 0

```text
PASS task contracts: total=132 spec_ready=132 lifecycle_ready=12 lifecycle_claimed=1 lifecycle_completed=13 in_refinement=106
```

### 2. `python tests/test_document_contracts.py` — exit 0

```text
commands=139 events=60 schema_defs=232 tasks=132 cards=132 requirements=91 tests=108 pages=30
PASS: document contracts, traceability, task graph, page map, local links and prototype syntax
```

### 3. `python tests/test_doc_encoding.py` — exit 0

```text
PASS UTF-8 strict decode: 2232 files (excluded dirs: .git, .mypy_cache, .pytest_cache, .ruff_cache, .venv, .workbuddy, __pycache__, build, dist, node_modules, target, venv; skipped 208 binary payload(s) by suffix)
```

### 4. `python tests/test_i2_contracts.py` — exit 0

```text
PASS I2.0 task, IPC, event and JSON Schema contracts
```

### 5. `python tests/test_project_launch_gates.py` — exit 0

```text
PASS project launch gates: bootstrap and local worker schemas valid; machine identity excluded from Git; roadmap starts I0.1; I2.0 is post-V1.0; I0.1 task scopes isolated
```

### 6. `python tests/test_agent_orchestration_contracts.py` — exit 0

```text
PASS Agent orchestration contracts; required_files=12; roles=20; tasks=132; pool_a=5; pool_b=4
```

### 7. `python tests/test_main_branch_claim_protocol.py` — exit 0

```text
NEGATIVE-OK rejected: enabled + claim_mode: disabled -> collaboration schema requires an active claim mode
opened(ready)=12 all_in_a_pool=True
claimed=1 completed=13 claimed_owners=['dev-machine-b']
NEGATIVE-OK rejected: (a) claimed task outside every pool -> task TASK-I0.1-999 is claimed but assigned to no machine pool
NEGATIVE-OK rejected: (b) claimed task whose claim fails task-claim.schema.json -> task TASK-I0.1-001: claimed payload fails task-claim.schema.json -> 'base_sha' is a required property
NEGATIVE-OK rejected: (c) two claimed tasks on the same machine -> machine dev-machine-a holds 2 claimed tasks ['TASK-I0.1-001', 'TASK-I0.1-004']: DOC-045 allows one uncompleted parent task per controller
NEGATIVE-OK rejected: (d) completed task without a completion object -> task TASK-I0.1-001: completed payload fails task-claim.schema.json -> 'completion' is a required property
NEGATIVE-OK rejected: claimed task owned by a machine whose pool does not hold it -> task TASK-I0.1-001: claim.owner_machine 'dev-machine-b' is not the machine whose pool holds it ('dev-machine-a')
NEGATIVE-OK rejected: ready task outside every pool -> task TASK-I0.1-999 is opened (status: ready) but assigned to no machine pool
NEGATIVE-OK rejected: task carrying claim_id in a non-claimed status -> task TASK-I0.1-001 must not carry a pre-seeded claim_id
NEGATIVE-OK rejected: legacy in_progress status (not a DOC-045 state) -> task TASK-I0.1-001 has a status outside the D-9 vocabulary: 'in_progress'
POSITIVE-OK accepted: claimed with a schema-valid claim, and completed with claim+completion
NEGATIVE-OK rejected: serialized mode with cas_verified: true -> serialized mode must not claim CAS was verified (fail-closed)
PASS main-branch claim protocol source contract + bare remote race; tasks=132
```

### 8. `python tests/test_schema_invariants.py` — exit 0

```text
PASS accept: handoff within one workflow run
PASS accept: close rework with QA retest on exact fix commit
PASS reject: team member role must be a subset of employee global roles
PASS reject: executor mapping must satisfy required role version
PASS reject: development task claim must use role-qualified team member
PASS reject: assignment employee must be qualified by team snapshot
PASS reject: employee concurrency remains serial in V1.0
PASS reject: iteration must bind same Work Item revision
PASS reject: duplicate active assignment per node task
PASS reject: node task current assignment must belong to the node task
PASS reject: attempt must use assignment for same node task
PASS reject: employee lease must match attempt owner
PASS reject: artifact attempt must belong to node task
PASS reject: assignment workdir must match Workspace
PASS reject: active host binding uniqueness per Employee Session and CLI
PASS reject: rework cannot close without same commit
PASS reject: iteration dependency cannot cross Work Item Revision
PASS reject: development node task cannot cross Run Work Item Revision
PASS reject: handoff cannot cross workflow run
PASS reject: workspace repository must match Work Item revision
PASS reject: artifact cannot cross project boundary
PASS reject: defect QA node must belong to same Work Item
PASS reject: rework fix attempt must belong to execution node
PASS reject: attempt cannot use another Work Item Employee Session
PASS reject: attempt Host Binding CLI must match Assignment CLI
foreign_key_check []
ALL INVARIANT TESTS PASSED
```

### 9. `python tests/test_client_validation_contracts.py` — exit 0

```text
PASS client validation contracts: tasks=132, acceptance_criteria=373, scenarios=373, verification_methods=6, iterations=11, sessions=10
```

## Failure excerpts

None. All nine guards exited `0` and printed their success line. No assertion failed, so there is
no first-failing-assertion excerpt to quote.

## Observations / caveats

- `HEAD` was identical before and after the run: `74a86f05b65ebd88fa0c585d24f85b98b10753eb`,
  and `git status --porcelain` was empty both times — the guards are read-only and left no
  tracked or untracked changes.
- Guard 7 (`test_main_branch_claim_protocol.py`) exercises a bare-remote race and prints only
  `NEGATIVE-OK`/`POSITIVE-OK` lines; this is its expected pass output, matching its final
  `PASS ... tasks=132` line.
- Guard 8 prints only per-invariant `PASS` lines plus `ALL INVARIANT TESTS PASSED` with
  `foreign_key_check []`; this is its expected pass output.
- The jsonschema `__version__` access emitted a `DeprecationWarning` in the *environment probe*
  only (not in any guard), because 4.26.0 deprecates that attribute; the installed version is
  4.26.0 as pinned.
- These results validate only the baseline at this exact HEAD SHA. Any commit after this SHA
  invalidates this report for the resumed task and requires a fresh baseline run.
