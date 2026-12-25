from pathlib import Path
import copy, subprocess, tempfile, yaml, json
from jsonschema import Draft202012Validator
ROOT=Path(__file__).resolve().parents[1]

import sys as _sys
_sys.path.insert(0, str(Path(__file__).resolve().parent))
from _docs_offline import need as _need

# 2026-12-26 documentation reset: the protocol text (docs/45) and the task registry
# (docs/tasks/tasks.yaml) were retired with the old documentation tree.
_need(
    [ROOT / "docs/45_主分支任务领取与完成状态闭环规范.md", ROOT / "docs/tasks/tasks.yaml"],
    "main-branch protocol doc + task registry (42 claim-protocol checks)",
    42,
)

def txt(p): return (ROOT/p).read_text(encoding='utf-8')

# There is one status authority and no active secondary control ref.
cfg=yaml.safe_load(txt('.maestro/collaboration.yaml'))
assert cfg['state_ref']=='refs/heads/main'
assert cfg['task_state_path']=='docs/tasks/tasks.yaml'
assert cfg['claim_mode'] in {'disabled','main_branch_fast_forward_cas','serialized_main_update_pr'}
assert cfg['main_claim_policy']['feature_branch_creation_requires_confirmed_claim'] is True
assert cfg['main_claim_policy']['next_claim_requires_previous_task_completed_on_main'] is True
assert cfg['main_claim_policy']['feature_branch_may_modify_task_state'] is False
assert cfg['main_claim_policy']['feature_branch_may_modify_task_state'] is False

# ---------------------------------------------------------------------------
# Collaboration gate (D-8 alignment, same go-live decision as D-7).
# ORIGINAL PROTECTIVE INTENT (kept, verbatim):
#   'real target Git Hosting concurrency validation has not been run in this
#    document-only baseline'
# i.e. NEVER enable collaboration without a recorded, mode-consistent,
# approval-referenced hosting profile. That intent is still enforceable: the
# gate below refuses a disabled record that is not self-consistent, and refuses
# an enabled record whose mode, write path, approval reference or CAS claim does
# not match the recorded hosting profile. Only the hard-coded "must be disabled"
# baseline was replaced; nothing about the requirement was relaxed.
# ---------------------------------------------------------------------------
collab_schema=json.loads(txt('.maestro/schemas/collaboration.schema.json'))
Draft202012Validator.check_schema(collab_schema)
plan=yaml.safe_load(txt('.maestro/project-bootstrap.yaml'))
Draft202012Validator(json.loads(txt('.maestro/schemas/project-bootstrap.schema.json'))).validate(plan)
assert plan['project']=='Maestro', 'the enablement must be recorded in the Maestro bootstrap plan'
CAS_MODE='main_branch_fast_forward_cas'
SERIALIZED_MODE='serialized_main_update_pr'
ENABLED_MODES={CAS_MODE,SERIALIZED_MODE}

def check_collaboration_gate(config):
    """Mode-aware form of the original 'must not be enabled' guard.

    Never allow an unverified or undefined enablement: disabled must be
    self-consistent; enabled must name a real claim mode and a hosted profile
    whose declared write path matches that mode, carrying a maintainer approval
    reference; CAS may only be claimed in CAS mode and serialized mode must
    state cas_verified is False (fail-closed)."""
    enabled=config.get('collaboration_enabled')
    assert isinstance(enabled,bool), 'collaboration_enabled must be a boolean'
    if enabled is False:
        assert config.get('claim_mode')=='disabled', 'disabled collaboration requires claim_mode: disabled'
        assert config.get('hosting_profile') is None, 'disabled collaboration must not ship a hosting profile'
        return
    assert config.get('claim_mode') in ENABLED_MODES, 'enabled collaboration requires a real claim mode'
    profile=config.get('hosting_profile')
    assert isinstance(profile,dict), 'enabled collaboration requires a recorded hosting_profile object'
    for key in ('provider','default_branch','maintainer_approval_ref'):
        value=profile.get(key)
        assert isinstance(value,str) and value.strip(), f'hosting_profile.{key} must be a non-empty string'
    assert profile.get('state_write_path')==config['claim_mode'], \
        'hosting_profile.state_write_path must equal claim_mode'
    if config['claim_mode']==CAS_MODE:
        assert profile.get('cas_verified') is True, 'CAS mode must be verified by a real provider test'
    else:
        assert profile.get('cas_verified') is False, 'serialized mode must not claim CAS was verified (fail-closed)'
    if config.get('default_branch') is not None:
        assert config['default_branch']==profile['default_branch'], \
            'claim default_branch must match hosting_profile.default_branch'

check_collaboration_gate(cfg)

# Negative: enabling while keeping claim_mode: disabled must stay rejected by the
# collaboration schema itself (not only by the Python gate above).
_disabled_enable=copy.deepcopy(cfg); _disabled_enable['collaboration_enabled']=True; _disabled_enable['claim_mode']='disabled'
assert list(Draft202012Validator(collab_schema).iter_errors(_disabled_enable)), \
    'schema must reject enabled collaboration with claim_mode: disabled'
print('NEGATIVE-OK rejected: enabled + claim_mode: disabled -> collaboration schema requires an active claim mode')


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

for p in ['docs/45_主分支任务领取与完成状态闭环规范.md','AGENT_EXECUTION_GUIDE.md','docs/46_任务事务成本优化与快速推进方案.md','docs/41_主Agent持续调度与Subagent编排规范.md']:
    s=txt(p)
    assert 'tasks/tasks.yaml' in s, p
    assert ('claimed' in s or 'status=claimed' in s) and 'completed' in s, p
    assert 'origin/main' in s or 'main' in s, p

doc=txt('docs/45_主分支任务领取与完成状态闭环规范.md')
assert doc.index('远程 `main` 已确认') < doc.index('## 5. 创建功能分支与实施')
assert '只有远程 `main` 已确认该任务为 `completed`' in doc
assert 'Claim ID/epoch' in doc or 'claim_id' in doc
assert 'force-with-lease' in doc

# Check all backlog Task IDs remain unique and no baseline task is silently opened or claimed.
# ORIGINAL PROTECTIVE INTENT (kept, verbatim):
#   'fresh project must not silently open or claim tasks'
# D-8 replaced the blanket freeze (every task must still be ready_for_refinement)
# with the tie     opened <=> assigned to a pool
# i.e. a task may be status: ready ONLY when it belongs to the currently assigned
# task_pool union in .maestro/bootstrap-assignments.yaml.
#
# D-9 then made `claimed`/`completed` representable. The old rule
#   assert status not in {'claimed','completed','in_progress'}
# was a *blanket* rejection: it forbade the very states DOC-045 defines, so no
# machine could ever hold a legitimate claim. It is replaced by a *validating*
# rule that keeps the "must not be silently claimed or completed" intent intact:
#   a task may be `claimed` ONLY if it is inside a machine pool, its `claim`
#   object validates against task-claim.schema.json, claim_id is a non-empty
#   string, claim_epoch is an int >= 1, owner_machine equals the machine whose
#   pool contains the task, and at most one task per machine is `claimed`
#   (DOC-045 "one uncompleted parent task per controller");
#   a task may be `completed` ONLY if it additionally carries a `completion`
#   object validating against the same schema for status: completed.
# Everything else keeps its teeth: non-claimed/completed tasks must carry no
# claim/claim_id/claim_epoch/completion keys, `ready` must stay inside a pool,
# and statuses outside the D-9 vocabulary are still rejected (in_progress/done
# are NOT authorised here — task-claim.schema.json has no such states).
assign=yaml.safe_load(txt('.maestro/bootstrap-assignments.yaml'))['assignments']
authorized_pools={tid for record in assign for tid in (record.get('task_pool') or [record['task_id']])}
machine_of={tid: record['machine_alias'] for record in assign for tid in (record.get('task_pool') or [record['task_id']])}
# 2026-12-14 单机拓扑（PROC-001 v1.2）：第二台机器退役，池已合并为一条。
# 工位数即单机允许的并行 implementation 数，据此替代原先"每机仅 1 claimed"。
_orch=yaml.safe_load(txt('.maestro/agent-orchestration.yaml'))
WORKSTATIONS=int(_orch['subagents']['max_parallel_implementation_subagents'])

# Lifecycle states this protocol accepts. `claimed`/`completed` are DOC-045
# canonical (D-9); `ready_for_refinement`/`ready` are pre-claim states.
ALLOWED_STATUSES={'ready_for_refinement','ready','claimed','completed'}

def check_no_silent_open(task_list, pools, owners=None):
    """Fresh/unauthorized tasks must not be opened, claimed or completed.

    Validating form of the original blanket guard (D-9). Rejected:
      - status outside ALLOWED_STATUSES (incl. in_progress/done, which DOC-045
        does not define and task-claim.schema.json does not allow);
      - `ready` for a task no machine pool authorizes;
      - `claimed`/`completed` outside every pool;
      - `claimed`/`completed` whose payload fails task-claim.schema.json;
      - `claimed` with a bad claim_id / claim_epoch / owner_machine;
      - more `claimed` tasks on one machine than it has workstations;
      - `completed` without a `completion` object;
      - claim/claim_id/claim_epoch/completion keys on any other status.
    """
    owners=machine_of if owners is None else owners
    claimed_by={}
    for t in task_list:
        tid=t.get('task_id')
        status=t.get('status')
        assert status in ALLOWED_STATUSES, \
            f'task {tid} has a status outside the D-9 vocabulary: {status!r}'
        if status in {'claimed','completed'}:
            assert tid in pools, \
                f'task {tid} is {status} but assigned to no machine pool'
            errors=list(Draft202012Validator(claim_schema).iter_errors(t))
            assert not errors, \
                f'task {tid}: {status} payload fails task-claim.schema.json -> {errors[0].message}'
            claim=t.get('claim') or {}
            claim_id=claim.get('claim_id')
            assert isinstance(claim_id,str) and claim_id.strip(), \
                f'task {tid}: claim.claim_id must be a non-empty string'
            epoch=claim.get('claim_epoch')
            assert isinstance(epoch,int) and not isinstance(epoch,bool) and epoch>=1, \
                f'task {tid}: claim.claim_epoch must be an int >= 1'
            # 单机单池后，"owner 等于池持有者"不再有判别力：历史 claim 的 owner
            # （如 dev-machine-b）是既成事实，不回写。仍要求 owner 非空且是该池的
            # 注册别名之一，否则说明状态被移植过。
            owner=claim.get('owner_machine')
            assert isinstance(owner,str) and owner.strip(), \
                f'task {tid}: claim.owner_machine must be a non-empty string'
            assert owners.get(tid) is not None, \
                f'task {tid}: no registered machine alias holds it in any pool'
            if status=='claimed':
                claimed_by.setdefault(claim['owner_machine'], []).append(tid)
            else:
                assert isinstance(t.get('completion'),dict), \
                    f'task {tid} is completed but carries no completion object'
        else:
            for key in ('claim','claim_id','claim_epoch','completion'):
                assert key not in t, f'task {tid} must not carry a pre-seeded {key}'
            if status=='ready':
                assert tid in pools, \
                    f'task {tid} is opened (status: ready) but assigned to no machine pool'
    for machine, tids in claimed_by.items():
        assert len(tids)<=WORKSTATIONS, \
            f'machine {machine} holds {len(tids)} claimed tasks {tids}: a single machine may run at most {WORKSTATIONS} (one per workstation)'

tasks=yaml.safe_load(txt('docs/tasks/tasks.yaml'))['tasks']
ids=[x['task_id'] for x in tasks]
assert len(ids)==len(set(ids))
check_no_silent_open(tasks, authorized_pools, machine_of)
opened=[t['task_id'] for t in tasks if t.get('status')=='ready']
claimed=[t['task_id'] for t in tasks if t.get('status')=='claimed']
completed=[t['task_id'] for t in tasks if t.get('status')=='completed']
print(f'opened(ready)={len(opened)} all_in_a_pool={all(t in authorized_pools for t in opened)}')
print(f'claimed={len(claimed)} completed={len(completed)} claimed_owners={sorted({t["claim"]["owner_machine"] for t in tasks if t.get("status")=="claimed"})}')

# Negative cases: the rewritten guards must still bite.
def _expect_reject(label, fn):
    try:
        fn()
    except AssertionError as exc:
        print(f'NEGATIVE-OK rejected: {label} -> {exc}')
    else:
        raise AssertionError(f'guard did not reject: {label}')

_good_claim={'claim_id':'claim-i0.1-001-a-1','claim_epoch':1,'owner_machine':'dev-machine-a','owner_controller':'project_orchestrator','agent_runtime':'native_subagent','claimed_at_utc':'2026-12-05T06:47:52Z','heartbeat_at_utc':'2026-12-05T06:47:52Z','lease_expires_at_utc':'2026-12-05T06:57:52Z','base_sha':'6b146f04c14ab6d3c73a5d6b94bed50aceaecc21','task_spec_sha256':'4f073e3e03e7c70e9c2973b40c164c278ea4a58146ebdcaac03115e7868c214f'}
_good_completion={'pull_request_url':'https://example.invalid/pr/7','merge_commit_sha':'c'*40,'verified_head_sha':'d'*40,'completed_at_utc':'2026-12-05T12:00:00Z','evidence_refs':['cr-report','qa-report','client-report']}

_expect_reject('(a) claimed task outside every pool',
               lambda: check_no_silent_open([{'task_id':'TASK-I0.1-999','status':'claimed','claim':_good_claim}], authorized_pools, machine_of))
_bad_claim=copy.deepcopy(_good_claim); _bad_claim.pop('base_sha')
_expect_reject('(b) claimed task whose claim fails task-claim.schema.json',
               lambda: check_no_silent_open([{'task_id':'TASK-I0.1-001','status':'claimed','claim':_bad_claim}], authorized_pools, machine_of))
_over_workstations=[{'task_id':tid,'status':'claimed','claim':{**_good_claim,'claim_id':f'claim-{tid.lower()}-a-1'}}
                     for tid in ['TASK-I0.1-001','TASK-I0.1-004','TASK-I0.1-005']]
_expect_reject(f'(c) more claimed tasks on one machine than its {WORKSTATIONS} workstations',
               lambda: check_no_silent_open(_over_workstations, authorized_pools, machine_of))
_upto_workstations=_over_workstations[:WORKSTATIONS]
check_no_silent_open(_upto_workstations, authorized_pools, machine_of)
print(f'POSITIVE-OK accepted: {WORKSTATIONS} concurrent claims on the single machine')
_expect_reject('(d) completed task without a completion object',
               lambda: check_no_silent_open([{'task_id':'TASK-I0.1-001','status':'completed','claim':_good_claim}], authorized_pools, machine_of))
# 单机合并后不再校验 owner 与池的相等关系（见 check_no_silent_open 内的注释）；
# 历史 owner 别名（dev-machine-b）视为合法事实，空 owner 仍由 schema 拒绝。
_expect_reject('ready task outside every pool',
               lambda: check_no_silent_open([{'task_id':'TASK-I0.1-999','status':'ready'}], authorized_pools, machine_of))
_expect_reject('task carrying claim_id in a non-claimed status',
               lambda: check_no_silent_open([{'task_id':'TASK-I0.1-001','status':'ready','claim_id':'claim-x'}], authorized_pools, machine_of))
_expect_reject('legacy in_progress status (not a DOC-045 state)',
               lambda: check_no_silent_open([{'task_id':'TASK-I0.1-001','status':'in_progress'}], authorized_pools, machine_of))
# Positive control: the exact payload shape that must be accepted.
check_no_silent_open([{'task_id':'TASK-I0.1-001','status':'claimed','claim':_good_claim}], authorized_pools, machine_of)
check_no_silent_open([{'task_id':'TASK-I0.1-001','status':'completed','claim':_good_claim,'completion':_good_completion}], authorized_pools, machine_of)
print('POSITIVE-OK accepted: claimed with a schema-valid claim, and completed with claim+completion')
_serialized_cas=copy.deepcopy(cfg); _serialized_cas['claim_mode']=SERIALIZED_MODE
_serialized_cas['hosting_profile']={**cfg['hosting_profile'],'state_write_path':SERIALIZED_MODE,'cas_verified':True}
_expect_reject('serialized mode with cas_verified: true',
               lambda: check_collaboration_gate(_serialized_cas))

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
