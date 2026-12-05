from pathlib import Path
import json, yaml
from jsonschema import Draft202012Validator
ROOT=Path(__file__).resolve().parents[1]
cfg=yaml.safe_load((ROOT/'.maestro/collaboration.yaml').read_text(encoding='utf-8'))
assign=yaml.safe_load((ROOT/'.maestro/bootstrap-assignments.yaml').read_text(encoding='utf-8'))
schema=json.loads((ROOT/'.maestro/schemas/bootstrap-assignments.schema.json').read_text(encoding='utf-8'))
Draft202012Validator(schema).validate(assign)
assert cfg['collaboration_enabled'] is False
assert cfg['state_ref']=='refs/heads/main' and cfg['task_state_path']=='tasks/tasks.yaml'
# A fresh baseline (not_initialized) must not pre-assign tasks. Once PROJECT_BOOTSTRAP is
# in_progress the maintainer may record provisional pools (2026-12-05 bootstrap audit).
bootstrap=yaml.safe_load((ROOT/'.maestro/project-bootstrap.yaml').read_text(encoding='utf-8'))
if bootstrap['bootstrap_status']=='not_initialized':
    assert assign['assignments']==[], 'fresh baseline keeps task pools empty until human Kickoff/DoR'

def validate_global(records):
    machines=set(); task_owners={}
    for x in records:
        m=x['machine_alias']; assert m not in machines, f'duplicate machine_alias: {m}'; machines.add(m)
        pool=x.get('task_pool') or [x['task_id']]
        assert pool and pool[0]==x['task_id'], 'legacy task_id must equal task_pool[0]'
        assert len(pool)==len(set(pool)), f'duplicate task inside pool {m}'
        assert x.get('controller_role') in {'project_orchestrator','workstream_orchestrator'}
        assert 1 <= x.get('max_parallel_subagents',1) <= 8
        for tid in pool:
            assert tid not in task_owners, f'Task ID {tid} assigned to both {task_owners.get(tid)} and {m}'
            task_owners[tid]=m
    return task_owners

example=[
 {'machine_alias':'dev-a','task_id':'TASK-A','task_pool':['TASK-A','TASK-C'],'controller_role':'project_orchestrator','max_parallel_subagents':4,'assigned_by':'maintainer','assigned_at_utc':'2026-12-04T00:00:00Z'},
 {'machine_alias':'dev-b','task_id':'TASK-B','task_pool':['TASK-B'],'controller_role':'workstream_orchestrator','max_parallel_subagents':2,'assigned_by':'maintainer','assigned_at_utc':'2026-12-04T00:00:00Z'}]
assert set(validate_global(example))=={'TASK-A','TASK-C','TASK-B'}
for bad in [
 [example[0],{**example[1],'task_id':'TASK-C','task_pool':['TASK-C']}],
 [example[0],{**example[1],'machine_alias':'dev-a'}],
 [example[0],{**example[1],'task_id':'TASK-X','task_pool':['TASK-B','TASK-X']}]
]:
    try: validate_global(bad)
    except AssertionError: pass
    else: raise AssertionError('global assignment uniqueness/legacy pointer violation was not rejected')
# The live file must also satisfy the global machine/task uniqueness invariant.
validate_global(assign['assignments'])
print('PASS bootstrap assignment schema + global machine/task uniqueness validator')
