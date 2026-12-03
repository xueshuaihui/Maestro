import sqlite3, pathlib, json
ROOT=pathlib.Path(__file__).resolve().parents[1]
old=(ROOT/'tests/fixtures/schema_v1_1.sql').read_text()
mig=(ROOT/'migrations/0002_v1_1_to_v1_2.sql').read_text()
c=sqlite3.connect(':memory:'); c.execute('PRAGMA foreign_keys=ON')
c.executescript(old)
# Build a representative existing V1.1 project with revisioned plan, dependencies, claims, runtime, and artifacts.
def ins(t, **kw):
 cols=','.join(kw); qs=','.join('?' for _ in kw); c.execute(f'INSERT INTO {t} ({cols}) VALUES ({qs})',tuple(kw.values()))
now='2026-12-02T00:00:00Z'
ins('projects',project_id='p1',name='P1',workspace_root='/tmp/p1',created_at=now,updated_at=now)
ins('project_repositories',repository_id='repo1',project_id='p1',name='main',canonical_root='/tmp/p1',created_at=now,updated_at=now)
ins('role_definitions',role_id='role1',name='Backend',created_at=now,updated_at=now)
ins('role_versions',role_version_id='rv1',role_id='role1',version_no=1,status='published',created_at=now)
ins('employee_profiles',employee_id='e1',display_name='Backend Employee',created_at=now,updated_at=now,concurrency_limit=1)
ins('employee_role_qualifications',employee_id='e1',role_id='role1',qualification_source='profile',granted_at=now)
ins('team_definitions',team_id='team1',name='Team',created_at=now,updated_at=now)
ins('team_versions',team_version_id='tv1',team_id='team1',version_no=1,status='published',created_at=now)
ins('team_version_members',team_member_id='tm1',team_version_id='tv1',employee_id='e1')
ins('team_member_role_qualifications',team_member_id='tm1',role_version_id='rv1')
ins('workflow_definitions',workflow_id='wf1',name='WF',created_at=now,updated_at=now)
ins('workflow_versions',workflow_version_id='wfv1',workflow_id='wf1',version_no=1,status='published',created_at=now)
ins('workflow_nodes',node_definition_id='nd1',workflow_version_id='wfv1',node_key='arch',title='Architecture',node_type='agent_task')
ins('workflow_nodes',node_definition_id='nd2',workflow_version_id='wfv1',node_key='qa',title='QA',node_type='agent_task')
ins('workflow_edges',edge_id='we1',workflow_version_id='wfv1',from_node_key='arch',to_node_key='qa')
ins('work_items',work_item_id='wi1',project_id='p1',title='WI',created_at=now,updated_at=now)
ins('work_item_revisions',work_item_revision_id='wir1',work_item_id='wi1',revision_no=1,title='WI',workflow_version_id='wfv1',team_version_id='tv1',workflow_snapshot_json='{}',team_snapshot_json='{}',executor_plan_json='{}',created_at=now)
ins('workflow_runs',workflow_run_id='run1',work_item_id='wi1',work_item_revision_id='wir1',workflow_version_id='wfv1',team_version_id='tv1',created_at=now)
ins('development_iterations',iteration_id='it1',work_item_id='wi1',work_item_revision_id='wir1',iteration_no=1,name='I1',created_at=now,updated_at=now)
ins('development_iterations',iteration_id='it2',work_item_id='wi1',work_item_revision_id='wir1',iteration_no=2,name='I2',created_at=now,updated_at=now)
ins('development_iteration_revisions',iteration_revision_id='itr1',iteration_id='it1',revision_no=1,name='I1',status='planned',created_at=now)
ins('development_iteration_revisions',iteration_revision_id='itr2',iteration_id='it2',revision_no=1,name='I2',status='planned',created_at=now)
ins('development_iteration_dependencies',iteration_id='it2',depends_on_iteration_id='it1',created_at=now)
ins('development_tasks',development_task_id='dt1',work_item_id='wi1',work_item_revision_id='wir1',iteration_id='it1',task_key='BE-1',title='Backend task',required_role_version_id='rv1',created_at=now,updated_at=now)
ins('development_tasks',development_task_id='dt2',work_item_id='wi1',work_item_revision_id='wir1',iteration_id='it2',task_key='QA-1',title='QA task',required_role_version_id='rv1',created_at=now,updated_at=now)
ins('development_task_revisions',development_task_revision_id='dtr1',development_task_id='dt1',revision_no=1,iteration_id='it1',description='BE task',created_at=now)
ins('development_task_revisions',development_task_revision_id='dtr2',development_task_id='dt2',revision_no=1,iteration_id='it2',description='QA task',created_at=now)
ins('development_task_dependencies',development_task_id='dt2',depends_on_task_id='dt1',created_at=now)
ins('development_task_claims',claim_id='claim1',development_task_id='dt1',employee_id='e1',team_member_id='tm1',claimed_at=now)
ins('node_tasks',node_task_id='nt1',workflow_run_id='run1',task_kind='development_task',development_task_id='dt1',generation_no=1,title='Backend task',node_type='agent_task',created_at=now,updated_at=now)
ins('node_tasks',node_task_id='nt2',workflow_run_id='run1',task_kind='workflow_node',node_definition_id='nd2',node_key='qa',title='QA node',node_type='agent_task',created_at=now,updated_at=now)
ins('cli_scan_runs',scan_id='scan1',mode='manual',state='completed',started_at=now,finished_at=now)
ins('cli_installations',installation_id='cli1',cli_kind='dsh',display_name='DSH',executable_path='/bin/dsh',fingerprint='fp1',source='manual',created_at=now,updated_at=now)
ins('task_assignments',assignment_id='a1',node_task_id='nt1',assignment_no=1,employee_id='e1',cli_installation_id='cli1',cli_fingerprint='fp1',adapter_id='dsh-acp',working_directory='/tmp/p1',snapshot_hash='sh1',idempotency_key='id1',prepared_at=now)
ins('attempts',attempt_id='att1',node_task_id='nt1',assignment_id='a1',sequence_no=1,idempotency_key='att-id1',state='completed',created_at=now)
ins('artifacts',artifact_id='art1',project_id='p1',artifact_type='report',name='Report',uri='file:///tmp/p1/report.md',content_hash='hash1',created_at=now)
ins('task_artifacts',node_task_id='nt1',attempt_id='att1',artifact_id='art1',direction='output',created_at=now)
# Run every read-only preflight SELECT against representative V1.1 data.
preflight=(ROOT/'migrations/preflight_v1_2.sql').read_text()
preflight='\n'.join(line for line in preflight.splitlines() if not line.strip().startswith('--'))
issues=[]
for stmt in [x.strip() for x in preflight.split(';') if x.strip()]:
    rows=c.execute(stmt).fetchall()
    if rows: issues.extend(rows)
print('preflight issues',issues)
assert not issues, f'preflight returned conflicts: {issues}'
# Negative preflight case: legacy rows that violate V1.2's serial Employee lease rule must be reported.
bad=sqlite3.connect(':memory:'); bad.execute('PRAGMA foreign_keys=ON'); bad.executescript(old)
bad.execute("INSERT INTO employee_profiles(employee_id,display_name,concurrency_limit,created_at,updated_at) VALUES('bad-employee','Bad Employee',2,?,?)",(now,now))
bad_issues=[]
for stmt in [x.strip() for x in preflight.split(';') if x.strip()]:
    rows=bad.execute(stmt).fetchall()
    if rows: bad_issues.extend(rows)
print('expected preflight rejection',bad_issues)
assert any(row[0]=='employee_concurrency_not_one' for row in bad_issues), 'preflight failed to report concurrency_limit != 1'
bad.close()
# preserve counters before migration
before={t:c.execute(f'SELECT COUNT(*) FROM {t}').fetchone()[0] for t in ['development_iteration_dependencies','development_task_dependencies','development_task_claims','node_tasks','task_artifacts','artifacts','workflow_edges']}
print('before',before)
try:
 c.executescript(mig)
 print('migrated', c.execute("select value from schema_meta where key='schema_version'").fetchone())
 print('fk',c.execute('pragma foreign_key_check').fetchall())
 # Every trigger in the V1.2 target fixture must also exist after upgrade. The migration
 # may additionally install six legacy-column compatibility guards for old clients.
 import re
 snapshot_sql=(ROOT/'tests/fixtures/schema_v1_2.sql').read_text()
 trigger_names=lambda sql:set(re.findall(r'CREATE TRIGGER(?: IF NOT EXISTS)?\s+(\w+)',sql,re.I))
 snapshot_triggers=trigger_names(snapshot_sql)
 migrated_triggers={r[0] for r in c.execute("SELECT name FROM sqlite_master WHERE type='trigger'")}
 assert snapshot_triggers <= migrated_triggers, f'missing migrated triggers: {sorted(snapshot_triggers-migrated_triggers)}'
 assert 'trg_rework_close_commit_match' in migrated_triggers
 # V1.0 concurrency remains serialized after upgrade.
 try:
  c.execute("UPDATE employee_profiles SET concurrency_limit=2 WHERE employee_id='e1'")
  raise AssertionError('migration did not install employee concurrency guard')
 except sqlite3.IntegrityError:
  print('PASS migrated trigger: employee concurrency_limit remains 1')
 print('trigger parity',len(snapshot_triggers),'snapshot triggers present; migration extras',sorted(migrated_triggers-snapshot_triggers))
 print('new iteration deps',c.execute('select * from development_iteration_revision_dependencies').fetchall())
 print('new task deps',c.execute('select * from development_task_revision_dependencies').fetchall())
 print('claims',c.execute('select development_task_id,development_task_revision_id from development_task_claims').fetchall())
 print('node refs',c.execute('select task_kind,development_task_id,development_task_revision_id from node_tasks').fetchall())
 print('artifact rows',c.execute('select task_artifact_id,node_task_id,attempt_id,artifact_id,direction from task_artifacts').fetchall())
 print('counts', {t:c.execute(f'SELECT COUNT(*) FROM {t}').fetchone()[0] for t in ['development_iteration_revision_dependencies','development_task_revision_dependencies','development_task_claims','node_tasks','task_artifacts','artifacts','workflow_edges']})
except Exception as e:
 print('MIGRATION ERROR',type(e).__name__,e); raise
