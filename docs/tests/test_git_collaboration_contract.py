from pathlib import Path
import re, yaml
ROOT = Path(__file__).resolve().parents[1]
assert (ROOT / 'AGENT_EXECUTION_GUIDE.md').is_file()
for rel in ['docs/29_Git原生跨机器多Agent协作协议.md','docs/30_公共研发计划与Agent执行约束.md','iterations/I1.9.md']:
    assert (ROOT / rel).is_file(), rel
text=(ROOT/'docs/29_Git原生跨机器多Agent协作协议.md').read_text(encoding='utf-8')
for token in ['Compare-And-Swap','fast-forward-only','Claim PR','fencing_epoch','origin/main','离线领取','Merge Queue']:
    assert token in text, token
raw=yaml.safe_load((ROOT/'tasks/tasks.yaml').read_text(encoding='utf-8'))
ids=[x['task_id'] for x in raw['tasks']]
assert len(ids)==len(set(ids)), 'duplicate task IDs'
new=[x for x in raw['tasks'] if x.get('iteration')=='I1.9']
assert len(new)==8, len(new)
for item in new:
    assert (ROOT/'tasks/cards'/f"{item['task_id']}.md").is_file(), item['task_id']
    for dep in item.get('depends_on',[]): assert dep in ids, (item['task_id'],dep)
print(f'PASS Git collaboration contract; tasks={len(ids)}; I1.9={len(new)}')
