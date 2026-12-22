from pathlib import Path
import sqlite3, uuid
ROOT=Path(__file__).resolve().parents[1]
sql=(ROOT/'contracts/schema.sql').read_text(encoding='utf-8')
c=sqlite3.connect(':memory:')
c.execute('PRAGMA foreign_keys=ON')
c.executescript(sql)
now='2026-12-02T00:00:00Z'
def ins(t, **kw):
    cols=','.join(kw); qs=','.join('?' for _ in kw)
    c.execute(f'INSERT INTO {t} ({cols}) VALUES ({qs})', tuple(kw.values()))
def must_fail(label, fn):
    try:
        fn()
    except sqlite3.IntegrityError:
        print('PASS reject:',label); return
    raise AssertionError('expected integrity rejection: '+label)
def must_pass(label, fn):
    fn(); print('PASS accept:',label)
# Core context
ins('projects',project_id='p1',name='P1',workspace_root='/tmp/p1',created_at=now,updated_at=now)
ins('project_repositories',repository_id='repo1',project_id='p1',name='main',canonical_root='/tmp/p1',created_at=now,updated_at=now)
ins('role_definitions',role_id='role1',name='Engineer',created_at=now,updated_at=now)
ins('role_versions',role_version_id='rv1',role_id='role1',version_no=1,status='published',created_at=now)
ins('employee_profiles',employee_id='e1',display_name='E1',created_at=now,updated_at=now)
ins('employee_profiles',employee_id='e2',display_name='E2',created_at=now,updated_at=now)
ins('employee_role_qualifications',employee_id='e1',role_id='role1',qualification_source='profile',granted_at=now)
ins('team_definitions',team_id='team1',name='Team',created_at=now,updated_at=now)
ins('team_versions',team_version_id='tv1',team_id='team1',version_no=1,status='published',created_at=now)
ins('team_version_members',team_member_id='tm1',team_version_id='tv1',employee_id='e1')
ins('team_version_members',team_member_id='tm2',team_version_id='tv1',employee_id='e2')
ins('team_member_role_qualifications',team_member_id='tm1',role_version_id='rv1')
ins('workflow_definitions',workflow_id='wf1',name='Workflow',created_at=now,updated_at=now)
ins('workflow_versions',workflow_version_id='wfv1',workflow_id='wf1',version_no=1,status='published',created_at=now)
ins('workflow_nodes',node_definition_id='nd1',workflow_version_id='wfv1',node_key='dev',title='Dev',node_type='agent_task',required_role_version_id='rv1')
ins('workflow_nodes',node_definition_id='nd2',workflow_version_id='wfv1',node_key='qa',title='QA',node_type='agent_task')
ins('work_items',work_item_id='wi1',project_id='p1',title='WI1',created_at=now,updated_at=now)
ins('work_item_revisions',work_item_revision_id='wir1',work_item_id='wi1',revision_no=1,title='WI1',workflow_version_id='wfv1',team_version_id='tv1',workflow_snapshot_json='{}',team_snapshot_json='{}',executor_plan_json='{}',repository_id='repo1',created_at=now)
ins('node_executor_mappings',mapping_id='map1',work_item_revision_id='wir1',node_definition_id='nd1',team_member_id='tm1',employee_id='e1')
ins('workflow_runs',workflow_run_id='run1',work_item_id='wi1',work_item_revision_id='wir1',workflow_version_id='wfv1',team_version_id='tv1',created_at=now)
ins('development_iterations',iteration_id='it1',work_item_id='wi1',work_item_revision_id='wir1',iteration_no=1,name='Iteration 1',created_at=now,updated_at=now)
ins('development_iteration_revisions',iteration_revision_id='itr1',iteration_id='it1',work_item_revision_id='wir1',revision_no=1,name='I1',status='planned',created_at=now)
ins('development_tasks',development_task_id='dt1',work_item_id='wi1',work_item_revision_id='wir1',iteration_id='it1',task_key='DEV-1',title='Dev Task',required_role_version_id='rv1',created_at=now,updated_at=now)
ins('development_task_revisions',development_task_revision_id='dtr1',development_task_id='dt1',revision_no=1,work_item_revision_id='wir1',iteration_id='it1',iteration_revision_id='itr1',title='Dev Task',description='Do dev',required_role_version_id='rv1',created_at=now)
ins('development_task_claims',claim_id='claim1',development_task_id='dt1',development_task_revision_id='dtr1',employee_id='e1',team_member_id='tm1',claim_state='active',claimed_at=now)
ins('node_tasks',node_task_id='ntdev',workflow_run_id='run1',task_kind='development_task',development_task_id='dt1',development_task_revision_id='dtr1',generation_no=1,title='Dev Task',node_type='agent_task',state='running',created_at=now,updated_at=now)
ins('node_tasks',node_task_id='ntqa',workflow_run_id='run1',task_kind='workflow_node',node_definition_id='nd2',node_key='qa',generation_no=0,title='QA',node_type='agent_task',state='running',created_at=now,updated_at=now)
ins('cli_scan_runs',scan_id='scan1',mode='manual',state='completed',started_at=now,finished_at=now)
ins('cli_installations',installation_id='cli1',cli_kind='dsh',display_name='DSH',executable_path='/bin/dsh',fingerprint='fp1',source='manual',created_at=now,updated_at=now)
ins('task_workspaces',workspace_id='ws1',node_task_id='ntdev',repository_id='repo1',workspace_type='git_worktree',canonical_path='/tmp/p1/wt-dev',branch_name='agent/dev',base_commit='base1',created_at=now,updated_at=now)
ins('task_assignments',assignment_id='a1',node_task_id='ntdev',assignment_no=1,employee_id='e1',cli_installation_id='cli1',cli_fingerprint='fp1',adapter_id='dsh-acp',protocol_version='1',working_directory='/tmp/p1/wt-dev',workspace_id='ws1',snapshot_hash='s1',idempotency_key='assign1',prepared_at=now,state='locked')
ins('task_assignments',assignment_id='a2',node_task_id='ntqa',assignment_no=1,employee_id='e2',cli_installation_id='cli1',cli_fingerprint='fp1',adapter_id='dsh-acp',protocol_version='1',working_directory='/tmp/p1/wt-qa',snapshot_hash='s2',idempotency_key='assign2',prepared_at=now,state='locked')
ins('employee_sessions',employee_session_id='es1',employee_id='e1',project_id='p1',scope_type='work_item',work_item_id='wi1',logical_context_key='work-item:wi1',created_at=now)
ins('employee_sessions',employee_session_id='es2',employee_id='e2',project_id='p1',scope_type='work_item',work_item_id='wi1',logical_context_key='work-item:wi1',created_at=now)
ins('host_session_bindings',binding_id='b1',employee_session_id='es1',cli_installation_id='cli1',cli_fingerprint='fp1',adapter_id='dsh-acp',protocol_version='1',host_session_id='host1',working_directory='/tmp/p1/wt-dev',created_at=now)
ins('host_session_bindings',binding_id='b2',employee_session_id='es2',cli_installation_id='cli1',cli_fingerprint='fp1',adapter_id='dsh-acp',protocol_version='1',host_session_id='host2',working_directory='/tmp/p1/wt-qa',created_at=now)
ins('attempts',attempt_id='att1',node_task_id='ntdev',assignment_id='a1',sequence_no=1,employee_session_id='es1',binding_id='b1',idempotency_key='attempt1',state='completed',created_at=now)
ins('attempts',attempt_id='att2',node_task_id='ntqa',assignment_id='a2',sequence_no=1,employee_session_id='es2',binding_id='b2',idempotency_key='attempt2',state='completed',created_at=now)
ins('employee_leases',employee_id='e1',node_task_id='ntdev',attempt_id='att1',lease_token='lease1',daemon_instance_id='daemon1',heartbeat_at=now,expires_at=now,created_at=now)
ins('artifacts',artifact_id='art1',project_id='p1',artifact_type='report',name='QA report',uri='file:///tmp/p1/qa.md',content_hash='hash1',created_at=now)
ins('task_artifacts',task_artifact_id='ta1',node_task_id='ntqa',attempt_id='att2',artifact_id='art1',direction='evidence',created_at=now)
ins('defects',defect_id='def1',work_item_id='wi1',qa_node_task_id='ntqa',qa_attempt_id='att2',target_development_task_id='dt1',title='Bug',description='Bug desc',severity='major',test_commit_hash='base1',created_at=now,updated_at=now)
ins('rework_cycles',rework_cycle_id='rw1',defect_id='def1',workflow_run_id='run1',development_task_id='dt1',round_no=1,execution_node_task_id='ntdev',fix_attempt_id='att1',fix_commit_hash='fixsha',qa_retest_node_task_id='ntqa',qa_retest_attempt_id='att2',qa_retest_commit_hash='fixsha',state='retesting',created_at=now,updated_at=now)
# Valid baseline + notification data
ins('events',event_id='ev1',event_type='defect.created',aggregate_type='defect',aggregate_id='def1',source='daemon',payload_json='{}',occurred_at=now,recorded_at=now)
ins('notifications',notification_id='not1',event_id='ev1',dedupe_key='ev1:inbox',category='execution_failure',severity='warning',aggregate_type='defect',aggregate_id='def1',title='Defect created',created_at=now)
# Positive close gate
must_pass('handoff within one workflow run', lambda: ins('handoffs',handoff_id='h1',source_node_task_id='ntdev',target_node_task_id='ntqa',payload_json='{}',created_at=now))
must_pass('close rework with QA retest on exact fix commit', lambda: c.execute("UPDATE rework_cycles SET state='closed',closed_at=? WHERE rework_cycle_id='rw1'",(now,)))
# Negative invariants
must_fail('team member role must be a subset of employee global roles', lambda: ins('team_member_role_qualifications',team_member_id='tm2',role_version_id='rv1'))
must_fail('executor mapping must satisfy required role version', lambda: ins('node_executor_mappings',mapping_id='map-bad',work_item_revision_id='wir1',node_definition_id='nd1',team_member_id='tm2',employee_id='e2'))
must_fail('development task claim must use role-qualified team member', lambda: ins('development_task_claims',claim_id='claim-bad',development_task_id='dt1',development_task_revision_id='dtr1',employee_id='e2',team_member_id='tm2',claim_state='active',claimed_at=now))
must_fail('assignment employee must be qualified by team snapshot', lambda: ins('task_assignments',assignment_id='a-bad-emp',node_task_id='ntdev',assignment_no=2,employee_id='e2',cli_installation_id='cli1',cli_fingerprint='fp1',adapter_id='dsh-acp',working_directory='/tmp/p1/wt-dev',workspace_id='ws1',snapshot_hash='bad',idempotency_key='bad-emp',prepared_at=now,state='locked'))
must_fail('employee concurrency remains serial in V1.0', lambda: ins('employee_profiles',employee_id='e3',display_name='E3',concurrency_limit=2,created_at=now,updated_at=now))
must_fail('iteration must bind same Work Item revision', lambda: ins('development_iterations',iteration_id='badit',work_item_id='wi1',work_item_revision_id='wir-x',iteration_no=2,name='bad',created_at=now,updated_at=now))
must_fail('duplicate active assignment per node task', lambda: ins('task_assignments',assignment_id='a1b',node_task_id='ntdev',assignment_no=2,employee_id='e1',cli_installation_id='cli1',cli_fingerprint='fp1',adapter_id='dsh-acp',working_directory='/tmp/p1/wt-dev',snapshot_hash='s3',idempotency_key='assign1b',prepared_at=now,state='locked'))
must_fail('node task current assignment must belong to the node task', lambda: c.execute("UPDATE node_tasks SET current_assignment_id='a2' WHERE node_task_id='ntdev'"))
must_fail('attempt must use assignment for same node task', lambda: ins('attempts',attempt_id='att-bad',node_task_id='ntqa',assignment_id='a1',sequence_no=3,employee_session_id='es1',binding_id='b1',idempotency_key='attemptbad',created_at=now))
must_fail('employee lease must match attempt owner', lambda: ins('employee_leases',employee_id='e2',node_task_id='ntqa',attempt_id='att1',lease_token='leasebad',daemon_instance_id='daemon1',heartbeat_at=now,expires_at=now,created_at=now))
must_fail('artifact attempt must belong to node task', lambda: ins('task_artifacts',task_artifact_id='ta-bad',node_task_id='ntqa',attempt_id='att1',artifact_id='art1',direction='evidence',created_at=now))
must_fail('assignment workdir must match Workspace', lambda: c.execute("INSERT INTO task_assignments(assignment_id,node_task_id,assignment_no,employee_id,cli_installation_id,cli_fingerprint,adapter_id,protocol_version,working_directory,workspace_id,snapshot_hash,idempotency_key,prepared_at) VALUES('a-bad','ntdev',2,'e1','cli1','fp1','dsh-acp','1','/wrong','ws1','s','a-bad',?)",(now,)))
must_fail('active host binding uniqueness per Employee Session and CLI', lambda: ins('host_session_bindings',binding_id='b1dup',employee_session_id='es1',cli_installation_id='cli1',cli_fingerprint='fp1',adapter_id='dsh-acp',protocol_version='1',host_session_id='host1b',working_directory='/tmp/p1/wt-dev',created_at=now))
must_fail('rework cannot close without same commit', lambda: c.execute("UPDATE rework_cycles SET state='reopened',qa_retest_commit_hash='oldsha' WHERE rework_cycle_id='rw1'"))
# Cross-work-item dependency FK protection
ins('projects',project_id='p2',name='P2',workspace_root='/tmp/p2',created_at=now,updated_at=now)
ins('project_repositories',repository_id='repo2',project_id='p2',name='main',canonical_root='/tmp/p2',created_at=now,updated_at=now)
ins('work_items',work_item_id='wi2',project_id='p2',title='WI2',created_at=now,updated_at=now)
ins('work_item_revisions',work_item_revision_id='wir2',work_item_id='wi2',revision_no=1,title='WI2',workflow_version_id='wfv1',team_version_id='tv1',workflow_snapshot_json='{}',team_snapshot_json='{}',executor_plan_json='{}',repository_id='repo2',created_at=now)
ins('workflow_runs',workflow_run_id='run2',work_item_id='wi2',work_item_revision_id='wir2',workflow_version_id='wfv1',team_version_id='tv1',created_at=now)
ins('node_tasks',node_task_id='ntqa2',workflow_run_id='run2',task_kind='workflow_node',node_definition_id='nd2',node_key='qa',generation_no=0,title='QA2',node_type='agent_task',created_at=now,updated_at=now)
ins('development_iterations',iteration_id='it2',work_item_id='wi2',work_item_revision_id='wir2',iteration_no=1,name='I2',created_at=now,updated_at=now)
ins('development_iteration_revisions',iteration_revision_id='itr2',iteration_id='it2',work_item_revision_id='wir2',revision_no=1,name='I2',status='planned',created_at=now)
must_fail('iteration dependency cannot cross Work Item Revision', lambda: ins('development_iteration_revision_dependencies',iteration_revision_id='itr1',depends_on_iteration_revision_id='itr2',work_item_revision_id='wir1',created_at=now))
must_fail('development node task cannot cross Run Work Item Revision', lambda: ins('node_tasks',node_task_id='nt-cross',workflow_run_id='run2',task_kind='development_task',development_task_id='dt1',development_task_revision_id='dtr1',generation_no=1,title='bad scope',node_type='agent_task',created_at=now,updated_at=now))
must_fail('handoff cannot cross workflow run', lambda: ins('handoffs',handoff_id='h-bad',source_node_task_id='ntqa',target_node_task_id='ntqa2',payload_json='{}',created_at=now))
must_fail('workspace repository must match Work Item revision', lambda: ins('task_workspaces',workspace_id='ws-bad',node_task_id='ntqa2',repository_id='repo1',workspace_type='git_worktree',canonical_path='/tmp/p2/wt-bad',created_at=now,updated_at=now))
must_fail('artifact cannot cross project boundary', lambda: (ins('artifacts',artifact_id='art2',project_id='p2',artifact_type='report',name='P2 Report',uri='file:///tmp/p2/report.md',content_hash='hash2',created_at=now), ins('task_artifacts',task_artifact_id='ta-cross',node_task_id='ntqa',attempt_id='att2',artifact_id='art2',direction='evidence',created_at=now)))
must_fail('defect QA node must belong to same Work Item', lambda: ins('defects',defect_id='def-bad',work_item_id='wi1',qa_node_task_id='ntqa2',title='bad',description='bad',severity='minor',test_commit_hash='x',created_at=now,updated_at=now))
must_fail('rework fix attempt must belong to execution node', lambda: ins('rework_cycles',rework_cycle_id='rw-bad',defect_id='def1',workflow_run_id='run1',development_task_id='dt1',round_no=2,execution_node_task_id='ntdev',fix_attempt_id='att2',fix_commit_hash='fix2',created_at=now,updated_at=now))
ins('employee_sessions',employee_session_id='es3',employee_id='e1',project_id='p2',scope_type='work_item',work_item_id='wi2',logical_context_key='work-item:wi2',created_at=now)
ins('host_session_bindings',binding_id='b3',employee_session_id='es3',cli_installation_id='cli1',cli_fingerprint='fp1',adapter_id='dsh-acp',protocol_version='1',host_session_id='host3',working_directory='/tmp/p1/wt-dev',created_at=now)
must_fail('attempt cannot use another Work Item Employee Session', lambda: ins('attempts',attempt_id='att-cross-session',node_task_id='ntdev',assignment_id='a1',sequence_no=3,employee_session_id='es3',binding_id='b3',idempotency_key='att-cross-session',created_at=now))
ins('cli_installations',installation_id='cli2',cli_kind='cursor',display_name='Cursor',executable_path='/bin/cursor',fingerprint='fp2',source='manual',created_at=now,updated_at=now)
ins('host_session_bindings',binding_id='b4',employee_session_id='es1',cli_installation_id='cli2',cli_fingerprint='fp2',adapter_id='cursor-acp',protocol_version='1',host_session_id='host4',working_directory='/tmp/p1/wt-dev',created_at=now)
must_fail('attempt Host Binding CLI must match Assignment CLI', lambda: ins('attempts',attempt_id='att-cross-cli',node_task_id='ntdev',assignment_id='a1',sequence_no=4,employee_session_id='es1',binding_id='b4',idempotency_key='att-cross-cli',created_at=now))
print('foreign_key_check',c.execute('PRAGMA foreign_key_check').fetchall())
assert not c.execute('PRAGMA foreign_key_check').fetchall()
# TASK-I1.1-017 (WP-A): additive-only contract guards. Kept in this existing
# guard file so no new top-level Python test file is introduced.
import json as _json
import re as _re
import yaml as _yaml
_contract_schema = _json.loads((ROOT / 'contracts/ipc.schema.json').read_text(encoding='utf-8'))
_commands_doc = _yaml.safe_load((ROOT / 'contracts/commands.yaml').read_text(encoding='utf-8'))
_events_doc = _yaml.safe_load((ROOT / 'contracts/events.yaml').read_text(encoding='utf-8'))
_lib_source = (ROOT / 'src-tauri/desktop/src/lib.rs').read_text(encoding='utf-8')
_lib_match = _re.search(r'assert_eq!\(identity\.contract_version,\s*"([0-9.]+)"\)', _lib_source)
_titles = _contract_schema['title'].rsplit(' ', 1)[-1]
assert _commands_doc['contract_version'] == '1.11.0', 'commands.yaml version drift'
assert _events_doc['contract_version'] == '1.11.0', 'events.yaml version drift'
assert _titles == '1.11.0', 'ipc.schema.json title version drift'
assert _lib_match is not None and _lib_match.group(1) == '1.11.0', 'desktop lib.rs assertion drift'
# M0 D6: one additive command (execution.dispatchPrompt) and one additive
# $def (ExecutionDispatchRequest) were appended; these exact counts record the
# new frozen baseline rather than relaxing any earlier assertion.
assert len(_contract_schema['$defs']) == 258, '$defs count drifted'
assert len(_commands_doc['commands']) == 154, 'command count drifted'
assert len(_events_doc['events']) == 62, 'event count drifted'
_status = _contract_schema['$defs']['SystemStatus']
_expected_types = {
    'daemon_state': 'string', 'db_state': 'string', 'active_runs': 'integer',
    'scan_state': 'string', 'instance_id': 'string', 'pid': 'non_negative_integer',
    'parent_pid': 'non_negative_integer', 'heartbeat_seq': 'non_negative_integer',
    'heartbeat_at': 'string', 'started_at': 'string', 'uptime_ms': 'non_negative_integer',
    'reason': 'string',
}
_props = _status['properties']
assert set(_props) == set(_expected_types), 'SystemStatus field set drifted'
for _name, _expected in _expected_types.items():
    _spec = _props[_name]
    if _expected == 'non_negative_integer':
        assert _spec.get('type') == 'integer' and _spec.get('minimum') == 0, f'{_name} is not a non-negative integer'
    else:
        assert _spec.get('type') == _expected, f'{_name} type drifted'
assert _status['required'] == ['daemon_state', 'db_state'], 'SystemStatus required drifted'
assert _status['additionalProperties'] is True, 'SystemStatus additionalProperties drifted'
# Non-vacuous self-check: a deleted existing field or a retyped pid must fail.
for _victim in ('daemon_state', 'db_state', 'active_runs', 'scan_state'):
    _copy = _json.loads(_json.dumps(_status))
    del _copy['properties'][_victim]
    assert set(_copy['properties']) != set(_expected_types), f'negative check failed for {_victim}'
_copy = _json.loads(_json.dumps(_status))
_copy['properties']['pid'] = {'type': 'string'}
assert _copy['properties']['pid'].get('minimum') != 0, 'negative pid retype check failed'
print('PASS: TASK-I1.1-017 additive-only contract invariants')
print('ALL INVARIANT TESTS PASSED')
