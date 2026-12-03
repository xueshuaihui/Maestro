from pathlib import Path
import yaml
ROOT=Path(__file__).resolve().parents[1]
cfg=yaml.safe_load((ROOT/'.maestro/collaboration.yaml').read_text(encoding='utf-8'))
assign=yaml.safe_load((ROOT/'.maestro/bootstrap-assignments.yaml').read_text(encoding='utf-8'))
assert cfg['collaboration_enabled'] is False and cfg['claim_mode']=='disabled'
assert assign['assignments']==[]
seen=set(); assigned_tasks=set()
for x in assign['assignments']:
    assert x['machine_alias'] not in seen, 'one machine assigned more than once'
    assert x['task_id'] not in assigned_tasks, 'one task assigned to multiple machines'
    seen.add(x['machine_alias']); assigned_tasks.add(x['task_id'])
print('PASS bootstrap assignment defaults: collaboration disabled, no duplicate machine aliases')
