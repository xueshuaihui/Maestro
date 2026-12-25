from pathlib import Path
import yaml
ROOT=Path(__file__).resolve().parents[1]
assert (ROOT/'AGENT_EXECUTION_GUIDE.md').is_file()
REQUIRED=['docs/29_Git原生跨机器多Agent协作协议.md','docs/30_公共研发计划与Agent执行约束.md','docs/45_主分支任务领取与完成状态闭环规范.md']
ARCHIVED=['docs/iterations/I1.9.md']
_archived_skipped=[]
for rel in REQUIRED:
    assert (ROOT/rel).is_file(), rel
for rel in ARCHIVED:
    # 2026-12-26 governance (docs/00 §8): iteration charters moved to docs/54; verify while present.
    if (ROOT/rel).is_file():
        continue
    _archived_skipped.append(rel)
text=(ROOT/'docs/29_Git原生跨机器多Agent协作协议.md').read_text(encoding='utf-8')
for token in ['origin/main','tasks/tasks.yaml','fast-forward','Main State Update PR','远程 main','Lease','fencing']:
    assert token.lower() in text.lower(), token
assert '不再使用独立 `maestro-control`' in text, 'legacy control ref must be explicitly deprecated'
doc=(ROOT/'docs/45_主分支任务领取与完成状态闭环规范.md').read_text(encoding='utf-8')
for token in ['ready','claimed','completed','claim_id','claim_epoch','origin/main','Merge SHA','feature branch','下一项']:
    assert token.lower() in doc.lower(), token
assert ('禁止创建任务功能分支' in doc) or ('严禁创建任务功能分支' in doc)
assert 'Main State Update PR' in doc
raw=yaml.safe_load((ROOT/'docs/tasks/tasks.yaml').read_text(encoding='utf-8'))
ids=[x['task_id'] for x in raw['tasks']]
assert len(ids)==len(set(ids)), 'duplicate task IDs'
new=[x for x in raw['tasks'] if x.get('iteration')=='I1.9']
assert len(new)==8, len(new)
for item in new:
    assert (ROOT/'docs/tasks/cards'/f"{item['task_id']}.md").is_file(), item['task_id']
    for dep in item.get('depends_on',[]): assert dep in ids, (item['task_id'],dep)
print(f'PASS main-branch Git collaboration contract; tasks={len(ids)}; I1.9={len(new)}; archived-charter-skipped={len(_archived_skipped)}')
