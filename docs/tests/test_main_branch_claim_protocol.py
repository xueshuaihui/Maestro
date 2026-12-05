from pathlib import Path
import subprocess, tempfile, yaml, json
from jsonschema import Draft202012Validator
ROOT=Path(__file__).resolve().parents[1]

def txt(p): return (ROOT/p).read_text(encoding='utf-8')

# There is one status authority and no active secondary control ref.
cfg=yaml.safe_load(txt('.maestro/collaboration.yaml'))
assert cfg['state_ref']=='refs/heads/main'
assert cfg['task_state_path']=='tasks/tasks.yaml'
assert cfg['claim_mode'] in {'disabled','main_branch_fast_forward_cas','serialized_main_update_pr'}
assert cfg['main_claim_policy']['feature_branch_creation_requires_confirmed_claim'] is True
assert cfg['main_claim_policy']['next_claim_requires_previous_task_completed_on_main'] is True
assert cfg['main_claim_policy']['feature_branch_may_modify_task_state'] is False
assert cfg['collaboration_enabled'] is False, 'real target Git Hosting concurrency validation has not been run in this document-only baseline'

claim_schema=json.loads(txt('.maestro/schemas/task-claim.schema.json'))
Draft202012Validator.check_schema(claim_schema)
base_task={'task_id':'TASK-SCHEMA-001','readiness':'ready'}
Draft202012Validator(claim_schema).validate({**base_task,'status':'ready'})
claim={'claim_id':'claim-1','claim_epoch':1,'owner_machine':'dev-a','owner_controller':'project_orchestrator','agent_runtime':'agent-cli','claimed_at_utc':'2026-12-04T08:00:00Z','heartbeat_at_utc':'2026-12-04T08:00:00Z','lease_expires_at_utc':'2026-12-04T08:10:00Z','base_sha':'a'*40,'task_spec_sha256':'b'*64}
Draft202012Validator(claim_schema).validate({**base_task,'status':'claimed','claim':claim})
completion={'pull_request_url':'https://example.invalid/pr/1','merge_commit_sha':'c'*40,'verified_head_sha':'d'*40,'completed_at_utc':'2026-12-04T12:00:00Z','evidence_refs':['cr-report','qa-report','client-report']}
Draft202012Validator(claim_schema).validate({**base_task,'status':'completed','claim':claim,'completion':completion})
for invalid in [{**base_task,'status':'claimed'}, {**base_task,'status':'completed','claim':claim}, {**base_task,'status':'ready','completion':completion}]:
    assert list(Draft202012Validator(claim_schema).iter_errors(invalid)), f'invalid lifecycle state accepted: {invalid}'

for p in ['docs/45_主分支任务领取与完成状态闭环规范.md','AGENT_EXECUTION_GUIDE.md','START_AGENT_1_FIRST_AGENT.md','START_AGENT_2_SECOND_AGENT.md','docs/41_主Agent持续调度与Subagent编排规范.md']:
    s=txt(p)
    assert 'tasks/tasks.yaml' in s, p
    assert ('claimed' in s or 'status=claimed' in s) and 'completed' in s, p
    assert 'origin/main' in s or 'main' in s, p

doc=txt('docs/45_主分支任务领取与完成状态闭环规范.md')
assert doc.index('远程 `main` 已确认') < doc.index('## 5. 创建功能分支与实施')
assert '只有远程 `main` 已确认该任务为 `completed`' in doc
assert 'Claim ID/epoch' in doc or 'claim_id' in doc
assert 'force-with-lease' in doc

# Check all backlog Task IDs remain unique and all baseline tasks are not silently claimed.
tasks=yaml.safe_load(txt('tasks/tasks.yaml'))['tasks']
ids=[x['task_id'] for x in tasks]
assert len(ids)==len(set(ids))
assert all(t.get('status')=='ready_for_refinement' for t in tasks), 'fresh project must not silently open or claim tasks'

# Test the exact Git fast-forward race on origin/main: two clients start from the same main commit,
# then try to publish competing task state commits. Exactly one first attempt can succeed.
def git(*args,cwd,check=True):
    return subprocess.run(['git',*args],cwd=cwd,text=True,stdout=subprocess.PIPE,stderr=subprocess.PIPE,check=check)
with tempfile.TemporaryDirectory() as td:
    base=Path(td); bare=base/'origin.git'; a=base/'machine-a'; b=base/'machine-b'
    git('init','--bare',str(bare),cwd=base)
    git('clone',str(bare),str(a),cwd=base)
    git('config','user.email','a@example.invalid',cwd=a); git('config','user.name','Machine A',cwd=a)
    (a/'tasks').mkdir(); (a/'tasks/tasks.yaml').write_text('tasks:\n- task_id: TASK-1\n  status: ready\n',encoding='utf-8')
    git('add','tasks/tasks.yaml',cwd=a); git('commit','-m','baseline',cwd=a); git('branch','-M','main',cwd=a); git('push','-u','origin','main',cwd=a)
    git('symbolic-ref','HEAD','refs/heads/main',cwd=bare)
    git('clone',str(bare),str(b),cwd=base)
    git('config','user.email','b@example.invalid',cwd=b); git('config','user.name','Machine B',cwd=b)
    # Both machines have the same baseline main.
    for repo,claim in [(a,'claim-a'),(b,'claim-b')]:
        git('fetch','origin','main',cwd=repo)
        git('checkout','-B','main','origin/main',cwd=repo)
        (repo/'tasks/tasks.yaml').write_text(f'tasks:\n- task_id: TASK-1\n  status: claimed\n  claim_id: {claim}\n',encoding='utf-8')
        git('add','tasks/tasks.yaml',cwd=repo); git('commit','-m',claim,cwd=repo)
    first=git('push','origin','HEAD:refs/heads/main',cwd=a,check=False)
    second=git('push','origin','HEAD:refs/heads/main',cwd=b,check=False)
    assert first.returncode==0, first.stderr
    assert second.returncode!=0, 'two concurrent Claim commits from one baseline must not both publish'
    git('fetch','origin','main',cwd=b)
    state=git('show','origin/main:tasks/tasks.yaml',cwd=b).stdout
    assert 'claim-a' in state and 'claim-b' not in state

print(f'PASS main-branch claim protocol source contract + bare remote race; tasks={len(tasks)}')
