import json, pathlib, yaml, sqlite3
ROOT=pathlib.Path(__file__).resolve().parents[1]

import sys as _sys
_sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from _docs_offline import need as _need
_need([ROOT/'docs/tasks/tasks.yaml'], 'task registry (7 I2.0 traceability checks)', 7)
cmd=yaml.safe_load((ROOT/'contracts/commands.yaml').read_text(encoding='utf-8'))
evt=yaml.safe_load((ROOT/'contracts/events.yaml').read_text(encoding='utf-8'))
reg=yaml.safe_load((ROOT/'docs/tasks/tasks.yaml').read_text(encoding='utf-8'))
methods={x['method'] for x in cmd['commands']}
for m in ['executionLog.append','executionLog.list','projectArtifact.create','projectArtifact.review','projectIssue.create','projectDecision.create','knowledge.createVersion','knowledge.reviewVersion','contextPack.build']:
    assert m in methods, m
for e in ['execution_log.appended','artifact.revision_created','project_issue.changed','project_decision.changed','knowledge.approved','context_pack.built']:
    assert e in {x['event_type'] for x in evt['events']}, e
ids={x['task_id'] for x in reg['tasks']}
new=[x for x in reg['tasks'] if x['iteration']=='I2.0']
assert len(new)==9
for t in new:
    assert t['task_id'] in ids and t.get('write_scopes') and t.get('test_commands') and t.get('implementation_steps')
    assert (ROOT/'docs/tasks/cards'/f"{t['task_id']}.md").exists()
for p in (ROOT/'contracts/schemas').glob('*.json'):
    json.loads(p.read_text(encoding='utf-8'))
ipc=json.loads((ROOT/'contracts/ipc.schema.json').read_text(encoding='utf-8'))
for c in cmd['commands']:
    for field in ('params_schema','result_schema'):
        ref=c[field].split('#')[-1]
        if ref.startswith('/$defs/'):
            assert ref.split('/')[-1] in ipc['$defs'], (c['method'],ref)
for e in evt['events']:
    ref=e['payload_schema'].split('#')[-1]
    if ref.startswith('/$defs/'):
        assert ref.split('/')[-1] in ipc['$defs'], (e['event_type'],ref)

print('PASS I2.0 task, IPC, event and JSON Schema contracts')
