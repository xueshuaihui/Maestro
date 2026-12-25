import pathlib, yaml
ROOT=pathlib.Path(__file__).resolve().parents[1]

import sys as _sys
_sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from _docs_offline import need as _need
_need([ROOT/'docs/tasks/tasks.yaml'], 'task registry (16 claim/completion payload checks)', 16)
reg=yaml.safe_load((ROOT/'docs/tasks/tasks.yaml').read_text(encoding='utf-8'))
tasks=reg['tasks']; by={t['task_id']:t for t in tasks}
assert len(by)==len(tasks), 'duplicate task ids'

# Claim/completion payload gate (D-9, DOC-045). This lives here, in a test the CI
# workflow actually runs, because the authoritative protocol guard
# (tests/test_main_branch_claim_protocol.py) is NOT wired into ci.yml — a
# `leases_released_at_utc` field outside .maestro/schemas/task-claim.schema.json
# was introduced by the TASK-I1.1-014 and -015 status PRs and went unnoticed on
# main for two merges. Re-checking the same schema here means any future drift
# fails `documentation guards` instead of only failing a locally-run script.
import json as _json
from jsonschema import Draft202012Validator as _Validator
_claim_schema=_json.loads((ROOT/'.maestro/schemas/task-claim.schema.json').read_text(encoding='utf-8'))
_claim_validator=_Validator(_claim_schema)
for t in tasks:
    if t.get('status') in {'claimed','completed'}:
        _errors=sorted(_claim_validator.iter_errors(t), key=lambda e: list(e.path))
        assert not _errors, \
            f"{t['task_id']}: {t['status']} payload fails task-claim.schema.json -> {_errors[0].message}"

for t in tasks:
    for dep in t.get('depends_on',[]): assert dep in by, f"{t['task_id']} missing dependency {dep}"
    card=ROOT/'docs/tasks/cards'/f"{t['task_id']}.md"
    assert card.exists(), f"missing task card {t['task_id']}"
    readiness=t.get('readiness','needs_refinement')
    assert readiness in {'ready','conditional','needs_refinement','blocked'}
    lifecycle=t.get('status','ready_for_refinement')
    # D-9: DOC-045 canonical lifecycle values are `claimed` and `completed`; the
    # older vocabulary had neither (`done` was used where DOC-045 says
    # `completed`). `done` and `in_progress` are kept ONLY as legacy aliases so
    # pre-existing data still parses; new state writes must use `claimed` /
    # `completed`. See ledger D-9.
    assert lifecycle in {'ready_for_refinement','ready','claimed','in_progress','completed','blocked','done'}
    if lifecycle in {'ready','claimed','in_progress','completed','done'}:
        assert readiness == 'ready', f'{t["task_id"]}: lifecycle {lifecycle} requires complete implementation contract'
    if readiness=='ready':
        for key in ['write_scopes','test_commands','implementation_steps','acceptance_criteria','design_refs','contract_refs']:
            assert t.get(key), f"{t['task_id']} missing {key}"
        assert all((ROOT/p).exists() or p.startswith(('src-tauri/','src/','.maestro/','.github/','deploy/','tests/','docs/','contracts/','migrations/','scripts/','evidence/','decisions/')) for p in t['write_scopes']), f"invalid scope path {t['task_id']}"
        body=card.read_text(encoding='utf-8')
        status_match=__import__('re').search(r'^\| 状态 \| ([^|]+) \|$|^- Status: ([^\n]+)$', body, __import__('re').M)
        card_status=(status_match.group(1) or status_match.group(2)).strip() if status_match else None
        # Card mirror (D-9): every DOC-045 state that a task can actually be in
        # — `ready`, `claimed`, `in_progress`, `completed`, `done` — requires the
        # card's `| 状态 |` row to equal the lifecycle value, because
        # tasks/tasks.yaml is the single state authority (DOC-045 §2.1) and the
        # card must not advertise a stale state. `claimed`/`completed` get the
        # same treatment as the previously recognised states.
        assert card_status==lifecycle, f"task/card lifecycle status mismatch: {t['task_id']}"
        readiness_match=__import__('re').search(r'^\*\*Readiness:\*\* `([^`]+)`$|^\| 就绪度 \| ([^|]+) \|$', body, __import__('re').M)
        card_readiness=(readiness_match.group(1) or readiness_match.group(2)).strip() if readiness_match else None
        assert card_readiness==readiness, f"task/card readiness mismatch: {t['task_id']}"
        assert all(x in body for x in t['test_ids']), f"task card missing test IDs {t['task_id']}"
        assert ('## Implementation Contract' in body or '## 写入范围' in body), f"task card missing implementation contract {t['task_id']}"
        for path in t['write_scopes']:
            assert f'`{path}`' in body, f"task card missing write scope {path}: {t['task_id']}"
        for command in t['test_commands']:
            assert command in body, f"task card missing test command {command}: {t['task_id']}"
        for ref in t['design_refs'] + t['contract_refs']:
            assert f'`{ref}`' in body, f"task card missing reference {ref}: {t['task_id']}"
# cycle detection
visiting=set();done=set()
def visit(n):
    if n in visiting: raise AssertionError(f'dependency cycle at {n}')
    if n in done:return
    visiting.add(n)
    for d in by[n].get('depends_on',[]):visit(d)
    visiting.remove(n);done.add(n)
for n in by:visit(n)
ready=[t for t in tasks if t.get('readiness')=='ready']
assert len(ready)==len(tasks), f'all tasks must have complete implementation contracts: ready={len(ready)} total={len(tasks)}'
print(f'PASS task contracts: total={len(tasks)} spec_ready={len(ready)} lifecycle_ready={sum(t.get("status")=="ready" for t in tasks)} lifecycle_claimed={sum(t.get("status")=="claimed" for t in tasks)} lifecycle_completed={sum(t.get("status")=="completed" for t in tasks)} in_refinement={sum(t.get("status")=="ready_for_refinement" for t in tasks)}')
