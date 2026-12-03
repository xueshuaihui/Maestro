from pathlib import Path
import re
import yaml
ROOT=Path(__file__).resolve().parents[1]
cfg=yaml.safe_load((ROOT/'.maestro/collaboration.yaml').read_text(encoding='utf-8'))
assign=yaml.safe_load((ROOT/'.maestro/bootstrap-assignments.yaml').read_text(encoding='utf-8'))
bootstrap=yaml.safe_load((ROOT/'.maestro/project-bootstrap.yaml').read_text(encoding='utf-8'))
registry=yaml.safe_load((ROOT/'tasks/tasks.yaml').read_text(encoding='utf-8'))
by={t['task_id']:t for t in registry['tasks']}

# Automatic claim stays disabled until the real hosting double-machine CAS test (I1.9).
assert cfg['collaboration_enabled'] is False and cfg['claim_mode']=='disabled'

# Pre-bootstrap baselines ship no assignment; after bootstrap the manual assignment file is authoritative.
if bootstrap['bootstrap_status']=='not_initialized':
    assert assign['assignments']==[], 'fresh baseline must not pre-assign tasks'

seen=set(); assigned_tasks=set()
for x in assign['assignments']:
    assert re.fullmatch(r'[a-z0-9][a-z0-9-]{1,30}[a-z0-9]', x['machine_alias']), f"invalid machine_alias {x['machine_alias']}"
    assert x['machine_alias'] not in seen, 'one machine assigned more than once'
    assert x['task_id'] not in assigned_tasks, 'one task assigned to multiple machines'
    seen.add(x['machine_alias']); assigned_tasks.add(x['task_id'])
    assert x['task_id'] in by, f"assigned task not in registry: {x['task_id']}"
    task=by[x['task_id']]
    assert task['iteration']==bootstrap['active_iteration'], f"{x['task_id']} is outside the active iteration"
    assert task['status'] in {'ready','in_progress'}, f"{x['task_id']} lifecycle {task['status']} does not permit assignment"
    assert task['readiness']=='ready', f"{x['task_id']} has no complete implementation contract"
    for dep in task.get('depends_on',[]):
        assert by[dep]['status']=='done', f"{x['task_id']} assigned before dependency {dep} is done"

if bootstrap['bootstrap_status']=='complete':
    assert bootstrap['active_iteration'] and bootstrap['active_iteration_status'] in {'kickoff','active','acceptance'}
    assert assign['assignments'], 'completed bootstrap must publish the first manual assignments'
    assert set(bootstrap['initial_parallel_wave'])>=assigned_tasks, 'initial wave must cover the assigned tasks'

print(f"PASS bootstrap assignment rules: collaboration disabled, {len(assign['assignments'])} unique machine/task pairs, aliases valid, lifecycle and dependency gates enforced")
