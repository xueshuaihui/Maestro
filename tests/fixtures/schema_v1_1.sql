PRAGMA foreign_keys = ON;
PRAGMA journal_mode = WAL;

CREATE TABLE IF NOT EXISTS schema_meta (
  key TEXT PRIMARY KEY,
  value TEXT NOT NULL
);
INSERT OR IGNORE INTO schema_meta(key,value) VALUES ('schema_version','1.1.0');

CREATE TABLE IF NOT EXISTS cli_scan_runs (
  scan_id TEXT PRIMARY KEY,
  mode TEXT NOT NULL CHECK(mode IN ('incremental','full','manual')),
  state TEXT NOT NULL CHECK(state IN ('running','completed','partial','failed','cancelled')),
  started_at TEXT NOT NULL,
  finished_at TEXT,
  discovered_count INTEGER NOT NULL DEFAULT 0,
  updated_count INTEGER NOT NULL DEFAULT 0,
  failed_count INTEGER NOT NULL DEFAULT 0,
  summary_json TEXT NOT NULL DEFAULT '{}'
);
CREATE TABLE IF NOT EXISTS cli_installations (
  installation_id TEXT PRIMARY KEY,
  cli_kind TEXT NOT NULL,
  display_name TEXT NOT NULL,
  executable_path TEXT NOT NULL,
  normalized_version TEXT,
  version_raw TEXT,
  fingerprint TEXT NOT NULL,
  adapter_id TEXT,
  adapter_version TEXT,
  transport TEXT,
  protocol_versions_json TEXT NOT NULL DEFAULT '[]',
  capability_snapshot_json TEXT NOT NULL DEFAULT '{}',
  discovery_state TEXT NOT NULL DEFAULT 'discovered' CHECK(discovery_state IN ('discovered','missing','unsupported','duplicate')),
  health_state TEXT NOT NULL DEFAULT 'unknown' CHECK(health_state IN ('unknown','healthy','degraded','unhealthy')),
  auth_state TEXT NOT NULL DEFAULT 'unknown' CHECK(auth_state IN ('unknown','required','valid','expired','failed','not_applicable')),
  adapter_state TEXT NOT NULL DEFAULT 'unsupported' CHECK(adapter_state IN ('unsupported','available','error')),
  source TEXT NOT NULL DEFAULT 'scan',
  last_scan_id TEXT REFERENCES cli_scan_runs(scan_id),
  last_checked_at TEXT,
  last_error TEXT,
  enabled INTEGER NOT NULL DEFAULT 1 CHECK(enabled IN (0,1)),
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_cli_kind_health ON cli_installations(cli_kind, health_state, enabled);
CREATE INDEX IF NOT EXISTS idx_cli_fingerprint ON cli_installations(fingerprint);
CREATE TABLE IF NOT EXISTS cli_scan_candidates (
  candidate_id TEXT PRIMARY KEY,
  scan_id TEXT NOT NULL REFERENCES cli_scan_runs(scan_id) ON DELETE CASCADE,
  candidate_path TEXT NOT NULL,
  source TEXT NOT NULL,
  detection_state TEXT NOT NULL,
  installation_id TEXT REFERENCES cli_installations(installation_id),
  error_code TEXT,
  error_message TEXT,
  probed_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS projects (
  project_id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  description TEXT NOT NULL DEFAULT '',
  status TEXT NOT NULL DEFAULT 'active' CHECK(status IN ('active','archived','deleted')),
  workspace_root TEXT NOT NULL,
  default_branch TEXT NOT NULL DEFAULT 'main',
  settings_json TEXT NOT NULL DEFAULT '{}',
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS project_repositories (
  repository_id TEXT PRIMARY KEY,
  project_id TEXT NOT NULL REFERENCES projects(project_id),
  name TEXT NOT NULL,
  canonical_root TEXT NOT NULL,
  remote_url TEXT,
  default_branch TEXT NOT NULL DEFAULT 'main',
  git_available INTEGER NOT NULL DEFAULT 1 CHECK(git_available IN (0,1)),
  last_head_commit TEXT,
  last_scanned_at TEXT,
  status TEXT NOT NULL DEFAULT 'active' CHECK(status IN ('active','missing','archived')),
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  UNIQUE(project_id, canonical_root)
);
CREATE INDEX IF NOT EXISTS idx_repo_project ON project_repositories(project_id,status);

CREATE TABLE IF NOT EXISTS role_definitions (
  role_id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  status TEXT NOT NULL DEFAULT 'draft' CHECK(status IN ('draft','published','deprecated','archived')),
  current_version_id TEXT,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS role_versions (
  role_version_id TEXT PRIMARY KEY,
  role_id TEXT NOT NULL REFERENCES role_definitions(role_id),
  version_no INTEGER NOT NULL,
  description TEXT NOT NULL DEFAULT '',
  responsibility TEXT NOT NULL DEFAULT '',
  skills_json TEXT NOT NULL DEFAULT '[]',
  capability_requirements_json TEXT NOT NULL DEFAULT '[]',
  input_schema_json TEXT NOT NULL DEFAULT '{}',
  output_schema_json TEXT NOT NULL DEFAULT '{}',
  acceptance_rules_json TEXT NOT NULL DEFAULT '[]',
  status TEXT NOT NULL DEFAULT 'draft' CHECK(status IN ('draft','published','retired')),
  created_at TEXT NOT NULL,
  published_at TEXT,
  UNIQUE(role_id,version_no)
);
CREATE TABLE IF NOT EXISTS employee_profiles (
  employee_id TEXT PRIMARY KEY,
  display_name TEXT NOT NULL,
  description TEXT NOT NULL DEFAULT '',
  skill_tags_json TEXT NOT NULL DEFAULT '[]',
  enabled INTEGER NOT NULL DEFAULT 1 CHECK(enabled IN (0,1)),
  concurrency_limit INTEGER NOT NULL DEFAULT 1 CHECK(concurrency_limit >= 1),
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS employee_role_qualifications (
  employee_id TEXT NOT NULL REFERENCES employee_profiles(employee_id),
  role_id TEXT NOT NULL REFERENCES role_definitions(role_id),
  qualification_source TEXT NOT NULL DEFAULT 'profile',
  granted_at TEXT NOT NULL,
  PRIMARY KEY(employee_id,role_id)
);
CREATE TABLE IF NOT EXISTS team_definitions (
  team_id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  status TEXT NOT NULL DEFAULT 'draft' CHECK(status IN ('draft','published','deprecated','archived')),
  current_version_id TEXT,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS team_versions (
  team_version_id TEXT PRIMARY KEY,
  team_id TEXT NOT NULL REFERENCES team_definitions(team_id),
  version_no INTEGER NOT NULL,
  description TEXT NOT NULL DEFAULT '',
  status TEXT NOT NULL DEFAULT 'draft' CHECK(status IN ('draft','published','retired')),
  created_at TEXT NOT NULL,
  published_at TEXT,
  UNIQUE(team_id,version_no)
);
CREATE TABLE IF NOT EXISTS team_version_members (
  team_member_id TEXT PRIMARY KEY,
  team_version_id TEXT NOT NULL REFERENCES team_versions(team_version_id) ON DELETE CASCADE,
  employee_id TEXT NOT NULL REFERENCES employee_profiles(employee_id),
  priority INTEGER NOT NULL DEFAULT 100,
  is_backup INTEGER NOT NULL DEFAULT 0 CHECK(is_backup IN (0,1)),
  enabled INTEGER NOT NULL DEFAULT 1 CHECK(enabled IN (0,1)),
  UNIQUE(team_version_id,employee_id)
);
CREATE TABLE IF NOT EXISTS team_member_role_qualifications (
  team_member_id TEXT NOT NULL REFERENCES team_version_members(team_member_id) ON DELETE CASCADE,
  role_version_id TEXT NOT NULL REFERENCES role_versions(role_version_id),
  PRIMARY KEY(team_member_id,role_version_id)
);

CREATE TABLE IF NOT EXISTS workflow_definitions (
  workflow_id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  status TEXT NOT NULL DEFAULT 'draft' CHECK(status IN ('draft','published','deprecated','archived')),
  current_version_id TEXT,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS workflow_versions (
  workflow_version_id TEXT PRIMARY KEY,
  workflow_id TEXT NOT NULL REFERENCES workflow_definitions(workflow_id),
  version_no INTEGER NOT NULL,
  description TEXT NOT NULL DEFAULT '',
  definition_json TEXT NOT NULL DEFAULT '{}',
  max_rework_rounds INTEGER NOT NULL DEFAULT 3 CHECK(max_rework_rounds >= 0),
  status TEXT NOT NULL DEFAULT 'draft' CHECK(status IN ('draft','published','retired')),
  created_at TEXT NOT NULL,
  published_at TEXT,
  UNIQUE(workflow_id,version_no)
);
CREATE TABLE IF NOT EXISTS workflow_nodes (
  node_definition_id TEXT PRIMARY KEY,
  workflow_version_id TEXT NOT NULL REFERENCES workflow_versions(workflow_version_id) ON DELETE CASCADE,
  node_key TEXT NOT NULL,
  title TEXT NOT NULL,
  node_type TEXT NOT NULL CHECK(node_type IN ('agent_task','human_task','approval','condition','integration_task')),
  required_role_version_id TEXT REFERENCES role_versions(role_version_id),
  input_schema_json TEXT NOT NULL DEFAULT '{}',
  output_schema_json TEXT NOT NULL DEFAULT '{}',
  instruction_template TEXT NOT NULL DEFAULT '',
  required_capabilities_json TEXT NOT NULL DEFAULT '[]',
  acceptance_rules_json TEXT NOT NULL DEFAULT '[]',
  timeout_policy_json TEXT NOT NULL DEFAULT '{}',
  retry_policy_json TEXT NOT NULL DEFAULT '{}',
  failure_policy_json TEXT NOT NULL DEFAULT '{}',
  node_config_json TEXT NOT NULL DEFAULT '{}',
  UNIQUE(workflow_version_id,node_key)
);
CREATE TABLE IF NOT EXISTS workflow_edges (
  edge_id TEXT PRIMARY KEY,
  workflow_version_id TEXT NOT NULL REFERENCES workflow_versions(workflow_version_id) ON DELETE CASCADE,
  from_node_key TEXT NOT NULL,
  to_node_key TEXT NOT NULL,
  condition_json TEXT NOT NULL DEFAULT '{}',
  dependency_mode TEXT NOT NULL DEFAULT 'all' CHECK(dependency_mode IN ('all','any')),
  UNIQUE(workflow_version_id,from_node_key,to_node_key)
);

CREATE TABLE IF NOT EXISTS work_items (
  work_item_id TEXT PRIMARY KEY,
  project_id TEXT NOT NULL REFERENCES projects(project_id),
  title TEXT NOT NULL,
  status TEXT NOT NULL DEFAULT 'draft' CHECK(status IN ('draft','configured','ready_to_run','running','waiting_human','blocked','ready_for_acceptance','accepted','delivered','cancelled','archived')),
  current_revision_no INTEGER NOT NULL DEFAULT 1,
  priority TEXT NOT NULL DEFAULT 'normal' CHECK(priority IN ('low','normal','high','urgent')),
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS work_item_revisions (
  work_item_revision_id TEXT PRIMARY KEY,
  work_item_id TEXT NOT NULL REFERENCES work_items(work_item_id),
  revision_no INTEGER NOT NULL,
  title TEXT NOT NULL,
  description TEXT NOT NULL DEFAULT '',
  context_json TEXT NOT NULL DEFAULT '{}',
  repository_id TEXT REFERENCES project_repositories(repository_id),
  project_root TEXT,
  base_commit TEXT,
  workflow_version_id TEXT NOT NULL REFERENCES workflow_versions(workflow_version_id),
  team_version_id TEXT NOT NULL REFERENCES team_versions(team_version_id),
  workflow_snapshot_json TEXT NOT NULL,
  team_snapshot_json TEXT NOT NULL,
  role_snapshot_json TEXT NOT NULL DEFAULT '{}',
  executor_plan_json TEXT NOT NULL,
  acceptance_criteria_json TEXT NOT NULL DEFAULT '[]',
  created_at TEXT NOT NULL,
  UNIQUE(work_item_id,revision_no)
);
CREATE TABLE IF NOT EXISTS node_executor_mappings (
  mapping_id TEXT PRIMARY KEY,
  work_item_revision_id TEXT NOT NULL REFERENCES work_item_revisions(work_item_revision_id) ON DELETE CASCADE,
  node_definition_id TEXT NOT NULL REFERENCES workflow_nodes(node_definition_id),
  team_member_id TEXT NOT NULL REFERENCES team_version_members(team_member_id),
  employee_id TEXT NOT NULL REFERENCES employee_profiles(employee_id),
  mapping_type TEXT NOT NULL DEFAULT 'primary' CHECK(mapping_type IN ('primary','backup')),
  rank_no INTEGER NOT NULL DEFAULT 1,
  UNIQUE(work_item_revision_id,node_definition_id,mapping_type,rank_no)
);

CREATE TABLE IF NOT EXISTS workflow_runs (
  workflow_run_id TEXT PRIMARY KEY,
  work_item_id TEXT NOT NULL REFERENCES work_items(work_item_id),
  work_item_revision_id TEXT NOT NULL REFERENCES work_item_revisions(work_item_revision_id),
  workflow_version_id TEXT NOT NULL REFERENCES workflow_versions(workflow_version_id),
  team_version_id TEXT NOT NULL REFERENCES team_versions(team_version_id),
  state TEXT NOT NULL DEFAULT 'created' CHECK(state IN ('created','ready','running','waiting_human','blocked','rework','completed','failed','cancelled')),
  run_no INTEGER NOT NULL DEFAULT 1,
  started_at TEXT,
  ended_at TEXT,
  created_at TEXT NOT NULL,
  UNIQUE(work_item_id,run_no)
);
CREATE TABLE IF NOT EXISTS development_iterations (
  iteration_id TEXT PRIMARY KEY,
  work_item_id TEXT NOT NULL REFERENCES work_items(work_item_id),
  work_item_revision_id TEXT NOT NULL REFERENCES work_item_revisions(work_item_revision_id),
  iteration_no INTEGER NOT NULL,
  current_revision_no INTEGER NOT NULL DEFAULT 1,
  name TEXT NOT NULL,
  goal TEXT NOT NULL DEFAULT '',
  scope_json TEXT NOT NULL DEFAULT '[]',
  exit_criteria_json TEXT NOT NULL DEFAULT '[]',
  status TEXT NOT NULL DEFAULT 'draft' CHECK(status IN ('draft','planned','active','review','completed','cancelled')),
  start_at TEXT,
  end_at TEXT,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  UNIQUE(work_item_id,iteration_no)
);
CREATE TABLE IF NOT EXISTS development_iteration_dependencies (
  iteration_id TEXT NOT NULL REFERENCES development_iterations(iteration_id) ON DELETE CASCADE,
  depends_on_iteration_id TEXT NOT NULL REFERENCES development_iterations(iteration_id),
  created_at TEXT NOT NULL,
  PRIMARY KEY(iteration_id,depends_on_iteration_id),
  CHECK(iteration_id <> depends_on_iteration_id)
);
CREATE INDEX IF NOT EXISTS idx_iteration_dependencies_reverse ON development_iteration_dependencies(depends_on_iteration_id);
CREATE TABLE IF NOT EXISTS development_iteration_revisions (
  iteration_revision_id TEXT PRIMARY KEY,
  iteration_id TEXT NOT NULL REFERENCES development_iterations(iteration_id) ON DELETE CASCADE,
  revision_no INTEGER NOT NULL,
  name TEXT NOT NULL,
  goal TEXT NOT NULL DEFAULT '',
  scope_json TEXT NOT NULL DEFAULT '[]',
  exit_criteria_json TEXT NOT NULL DEFAULT '[]',
  start_at TEXT,
  end_at TEXT,
  status TEXT NOT NULL CHECK(status IN ('draft','planned','active','review','completed','cancelled')),
  created_at TEXT NOT NULL,
  UNIQUE(iteration_id,revision_no)
);
CREATE INDEX IF NOT EXISTS idx_iteration_revision_latest ON development_iteration_revisions(iteration_id,revision_no DESC);
CREATE TABLE IF NOT EXISTS development_tasks (
  development_task_id TEXT PRIMARY KEY,
  work_item_id TEXT NOT NULL REFERENCES work_items(work_item_id),
  work_item_revision_id TEXT NOT NULL REFERENCES work_item_revisions(work_item_revision_id),
  iteration_id TEXT NOT NULL REFERENCES development_iterations(iteration_id),
  task_key TEXT NOT NULL,
  title TEXT NOT NULL,
  description TEXT NOT NULL DEFAULT '',
  scope_json TEXT NOT NULL DEFAULT '[]',
  non_goals_json TEXT NOT NULL DEFAULT '[]',
  task_type TEXT NOT NULL DEFAULT 'implementation' CHECK(task_type IN ('implementation','bugfix','refactor','test','documentation','integration','research')),
  required_role_version_id TEXT REFERENCES role_versions(role_version_id),
  priority TEXT NOT NULL DEFAULT 'normal' CHECK(priority IN ('low','normal','high','urgent')),
  estimate_points INTEGER CHECK(estimate_points IS NULL OR estimate_points BETWEEN 1 AND 21),
  acceptance_criteria_json TEXT NOT NULL DEFAULT '[]',
  status TEXT NOT NULL DEFAULT 'draft' CHECK(status IN ('draft','ready','claimed','in_progress','review','done','blocked','failed','cancelled','superseded')),
  preferred_team_member_id TEXT REFERENCES team_version_members(team_member_id),
  current_revision_no INTEGER NOT NULL DEFAULT 1,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  UNIQUE(work_item_id,task_key)
);
CREATE TABLE IF NOT EXISTS development_task_revisions (
  development_task_revision_id TEXT PRIMARY KEY,
  development_task_id TEXT NOT NULL REFERENCES development_tasks(development_task_id),
  revision_no INTEGER NOT NULL,
  iteration_id TEXT NOT NULL REFERENCES development_iterations(iteration_id),
  description TEXT NOT NULL,
  scope_json TEXT NOT NULL DEFAULT '[]',
  non_goals_json TEXT NOT NULL DEFAULT '[]',
  acceptance_criteria_json TEXT NOT NULL DEFAULT '[]',
  required_role_version_id TEXT REFERENCES role_versions(role_version_id),
  estimate_points INTEGER,
  created_at TEXT NOT NULL,
  UNIQUE(development_task_id,revision_no)
);
CREATE TABLE IF NOT EXISTS development_task_dependencies (
  development_task_id TEXT NOT NULL REFERENCES development_tasks(development_task_id) ON DELETE CASCADE,
  depends_on_task_id TEXT NOT NULL REFERENCES development_tasks(development_task_id),
  dependency_type TEXT NOT NULL DEFAULT 'finish_to_start' CHECK(dependency_type IN ('finish_to_start','artifact_required')),
  created_at TEXT NOT NULL,
  PRIMARY KEY(development_task_id,depends_on_task_id),
  CHECK(development_task_id <> depends_on_task_id)
);
CREATE TABLE IF NOT EXISTS development_task_claims (
  claim_id TEXT PRIMARY KEY,
  development_task_id TEXT NOT NULL REFERENCES development_tasks(development_task_id),
  employee_id TEXT NOT NULL REFERENCES employee_profiles(employee_id),
  team_member_id TEXT REFERENCES team_version_members(team_member_id),
  claim_state TEXT NOT NULL DEFAULT 'active' CHECK(claim_state IN ('active','released','expired','superseded')),
  claimed_at TEXT NOT NULL,
  expires_at TEXT,
  released_at TEXT
);
CREATE INDEX IF NOT EXISTS idx_dev_task_state ON development_tasks(work_item_id,iteration_id,status,priority);
CREATE INDEX IF NOT EXISTS idx_dev_claim_active ON development_task_claims(development_task_id,claim_state);
CREATE UNIQUE INDEX IF NOT EXISTS idx_dev_claim_single_active ON development_task_claims(development_task_id) WHERE claim_state='active';

CREATE TABLE IF NOT EXISTS node_tasks (
  node_task_id TEXT PRIMARY KEY,
  workflow_run_id TEXT NOT NULL REFERENCES workflow_runs(workflow_run_id) ON DELETE CASCADE,
  task_kind TEXT NOT NULL CHECK(task_kind IN ('workflow_node','development_task')),
  node_definition_id TEXT REFERENCES workflow_nodes(node_definition_id),
  node_key TEXT,
  development_task_id TEXT REFERENCES development_tasks(development_task_id),
  generation_no INTEGER NOT NULL DEFAULT 0 CHECK(generation_no >= 0),
  parent_node_task_id TEXT REFERENCES node_tasks(node_task_id),
  title TEXT NOT NULL,
  node_type TEXT NOT NULL CHECK(node_type IN ('agent_task','human_task','approval','condition','integration_task')),
  state TEXT NOT NULL DEFAULT 'blocked' CHECK(state IN ('blocked','ready','assignment_prepared','preflight','starting','running','waiting_input','review','succeeded','failed','interrupted','dispatch_unknown','cancelling','escalated','cancelled','skipped')),
  current_assignment_id TEXT,
  current_attempt_id TEXT,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  CHECK((task_kind='workflow_node' AND node_definition_id IS NOT NULL AND node_key IS NOT NULL AND development_task_id IS NULL AND generation_no=0) OR (task_kind='development_task' AND node_definition_id IS NULL AND node_key IS NULL AND development_task_id IS NOT NULL AND generation_no>=1))
);
CREATE UNIQUE INDEX IF NOT EXISTS idx_workflow_node_task_unique ON node_tasks(workflow_run_id,node_key) WHERE task_kind='workflow_node';
CREATE UNIQUE INDEX IF NOT EXISTS idx_dev_task_generation_unique ON node_tasks(workflow_run_id,development_task_id,generation_no) WHERE task_kind='development_task';
CREATE INDEX IF NOT EXISTS idx_node_task_run_state ON node_tasks(workflow_run_id,state);

CREATE TABLE IF NOT EXISTS task_assignments (
  assignment_id TEXT PRIMARY KEY,
  node_task_id TEXT NOT NULL REFERENCES node_tasks(node_task_id),
  assignment_no INTEGER NOT NULL,
  employee_id TEXT NOT NULL REFERENCES employee_profiles(employee_id),
  cli_installation_id TEXT NOT NULL REFERENCES cli_installations(installation_id),
  cli_fingerprint TEXT NOT NULL,
  adapter_id TEXT NOT NULL,
  adapter_version TEXT,
  protocol_version TEXT,
  working_directory TEXT NOT NULL,
  workspace_id TEXT REFERENCES task_workspaces(workspace_id),
  permission_snapshot_json TEXT NOT NULL DEFAULT '{}',
  capability_snapshot_json TEXT NOT NULL DEFAULT '{}',
  input_artifact_refs_json TEXT NOT NULL DEFAULT '[]',
  snapshot_hash TEXT NOT NULL,
  state TEXT NOT NULL DEFAULT 'prepared' CHECK(state IN ('prepared','preflight_passed','locked','dispatched','released','preflight_failed','start_failed','dispatch_unknown','interrupted','cancelled')),
  idempotency_key TEXT NOT NULL UNIQUE,
  prepared_at TEXT NOT NULL,
  locked_at TEXT,
  released_at TEXT,
  UNIQUE(node_task_id,assignment_no),
  CHECK(state='prepared' OR snapshot_hash <> '')
);
CREATE INDEX IF NOT EXISTS idx_assignment_task_state ON task_assignments(node_task_id,state);

CREATE TABLE IF NOT EXISTS employee_sessions (
  employee_session_id TEXT PRIMARY KEY,
  employee_id TEXT NOT NULL REFERENCES employee_profiles(employee_id),
  project_id TEXT NOT NULL REFERENCES projects(project_id),
  scope_type TEXT NOT NULL CHECK(scope_type IN ('work_item','project_ops','controlled_shared')),
  work_item_id TEXT REFERENCES work_items(work_item_id),
  logical_context_key TEXT NOT NULL,
  state TEXT NOT NULL DEFAULT 'idle' CHECK(state IN ('idle','active','waiting_input','interrupted','closed','error')),
  checkpoint_refs_json TEXT NOT NULL DEFAULT '[]',
  created_at TEXT NOT NULL,
  last_active_at TEXT,
  UNIQUE(employee_id,project_id,logical_context_key),
  CHECK((scope_type='work_item' AND work_item_id IS NOT NULL AND logical_context_key='work-item:' || work_item_id) OR
        (scope_type='project_ops' AND work_item_id IS NULL AND logical_context_key='project-ops:' || project_id) OR
        (scope_type='controlled_shared' AND work_item_id IS NULL AND logical_context_key LIKE 'shared:%'))
);
CREATE TABLE IF NOT EXISTS host_session_bindings (
  binding_id TEXT PRIMARY KEY,
  employee_session_id TEXT NOT NULL REFERENCES employee_sessions(employee_session_id),
  cli_installation_id TEXT NOT NULL REFERENCES cli_installations(installation_id),
  cli_fingerprint TEXT NOT NULL,
  adapter_id TEXT NOT NULL,
  adapter_version TEXT,
  protocol_version TEXT NOT NULL,
  host_session_id TEXT NOT NULL,
  working_directory TEXT NOT NULL,
  capability_snapshot_json TEXT NOT NULL DEFAULT '{}',
  resumable INTEGER NOT NULL DEFAULT 0 CHECK(resumable IN (0,1)),
  state TEXT NOT NULL DEFAULT 'active' CHECK(state IN ('active','idle','interrupted','missing','closed','incompatible')),
  last_seen_at TEXT,
  created_at TEXT NOT NULL,
  UNIQUE(cli_fingerprint,adapter_id,host_session_id)
);
CREATE INDEX IF NOT EXISTS idx_host_binding_employee_session ON host_session_bindings(employee_session_id,state);

CREATE TABLE IF NOT EXISTS task_workspaces (
  workspace_id TEXT PRIMARY KEY,
  node_task_id TEXT NOT NULL UNIQUE REFERENCES node_tasks(node_task_id),
  repository_id TEXT NOT NULL REFERENCES project_repositories(repository_id),
  workspace_type TEXT NOT NULL CHECK(workspace_type IN ('git_worktree','isolated_copy','shared_locked','readonly')),
  canonical_path TEXT NOT NULL,
  branch_name TEXT,
  base_commit TEXT,
  head_commit TEXT,
  dirty_state TEXT NOT NULL DEFAULT 'unknown' CHECK(dirty_state IN ('unknown','clean','dirty','conflict','missing')),
  lease_state TEXT NOT NULL DEFAULT 'available' CHECK(lease_state IN ('available','held','releasing','orphaned','blocked')),
  created_by_maestro INTEGER NOT NULL DEFAULT 1 CHECK(created_by_maestro IN (0,1)),
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  UNIQUE(repository_id,canonical_path)
);
CREATE TABLE IF NOT EXISTS workspace_operations (
  operation_id TEXT PRIMARY KEY,
  workspace_id TEXT NOT NULL REFERENCES task_workspaces(workspace_id),
  operation_type TEXT NOT NULL CHECK(operation_type IN ('create','refresh','capture','merge','remove','repair')),
  state TEXT NOT NULL CHECK(state IN ('pending','running','succeeded','failed','unknown')),
  command_summary TEXT NOT NULL,
  result_json TEXT NOT NULL DEFAULT '{}',
  error_json TEXT NOT NULL DEFAULT '{}',
  started_at TEXT,
  finished_at TEXT,
  created_at TEXT NOT NULL
);
CREATE UNIQUE INDEX IF NOT EXISTS idx_active_workspace_path ON task_workspaces(repository_id,canonical_path) WHERE lease_state IN ('held','releasing');

CREATE TABLE IF NOT EXISTS attempts (
  attempt_id TEXT PRIMARY KEY,
  node_task_id TEXT NOT NULL REFERENCES node_tasks(node_task_id),
  assignment_id TEXT NOT NULL REFERENCES task_assignments(assignment_id),
  sequence_no INTEGER NOT NULL,
  employee_session_id TEXT REFERENCES employee_sessions(employee_session_id),
  binding_id TEXT REFERENCES host_session_bindings(binding_id),
  resumed_from_attempt_id TEXT REFERENCES attempts(attempt_id),
  idempotency_key TEXT NOT NULL UNIQUE,
  state TEXT NOT NULL DEFAULT 'created' CHECK(state IN ('created','starting','running','waiting_input','completed','failed','cancelled','interrupted','dispatch_unknown')),
  input_hash TEXT,
  output_json TEXT,
  error_json TEXT,
  host_message_id TEXT,
  started_at TEXT,
  ended_at TEXT,
  created_at TEXT NOT NULL,
  UNIQUE(node_task_id,sequence_no)
);
CREATE INDEX IF NOT EXISTS idx_attempt_task_state ON attempts(node_task_id,state);
CREATE TABLE IF NOT EXISTS employee_leases (
  employee_id TEXT PRIMARY KEY REFERENCES employee_profiles(employee_id),
  node_task_id TEXT NOT NULL REFERENCES node_tasks(node_task_id),
  attempt_id TEXT REFERENCES attempts(attempt_id),
  lease_token TEXT NOT NULL UNIQUE,
  daemon_instance_id TEXT NOT NULL,
  heartbeat_at TEXT NOT NULL,
  expires_at TEXT NOT NULL,
  created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS defects (
  defect_id TEXT PRIMARY KEY,
  work_item_id TEXT NOT NULL REFERENCES work_items(work_item_id),
  qa_node_task_id TEXT NOT NULL REFERENCES node_tasks(node_task_id),
  qa_attempt_id TEXT REFERENCES attempts(attempt_id),
  target_development_task_id TEXT REFERENCES development_tasks(development_task_id),
  title TEXT NOT NULL,
  description TEXT NOT NULL,
  severity TEXT NOT NULL CHECK(severity IN ('blocker','critical','major','minor','trivial')),
  status TEXT NOT NULL DEFAULT 'open' CHECK(status IN ('open','triaged','in_rework','retesting','closed','accepted_risk','rejected','escalated')),
  reproduction_steps_json TEXT NOT NULL DEFAULT '[]',
  expected_result TEXT,
  actual_result TEXT,
  test_commit_hash TEXT NOT NULL,
  evidence_artifact_ids_json TEXT NOT NULL DEFAULT '[]',
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  closed_at TEXT
);
CREATE TABLE IF NOT EXISTS rework_cycles (
  rework_cycle_id TEXT PRIMARY KEY,
  defect_id TEXT NOT NULL REFERENCES defects(defect_id),
  workflow_run_id TEXT NOT NULL REFERENCES workflow_runs(workflow_run_id),
  development_task_id TEXT NOT NULL REFERENCES development_tasks(development_task_id),
  round_no INTEGER NOT NULL,
  execution_node_task_id TEXT REFERENCES node_tasks(node_task_id),
  fix_attempt_id TEXT REFERENCES attempts(attempt_id),
  fix_commit_hash TEXT,
  qa_retest_node_task_id TEXT REFERENCES node_tasks(node_task_id),
  qa_retest_attempt_id TEXT REFERENCES attempts(attempt_id),
  qa_retest_commit_hash TEXT,
  state TEXT NOT NULL DEFAULT 'opened' CHECK(state IN ('opened','assigned','fixing','fix_review','qa_pending','retesting','reopened','closed','escalated','accepted_risk','cancelled')),
  resolution_note TEXT,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  closed_at TEXT,
  UNIQUE(defect_id,round_no)
);

CREATE TABLE IF NOT EXISTS artifacts (
  artifact_id TEXT PRIMARY KEY,
  project_id TEXT NOT NULL REFERENCES projects(project_id),
  artifact_type TEXT NOT NULL,
  name TEXT NOT NULL,
  uri TEXT NOT NULL,
  relative_path TEXT,
  version_no INTEGER NOT NULL DEFAULT 1,
  content_hash TEXT NOT NULL,
  size_bytes INTEGER,
  media_type TEXT,
  metadata_json TEXT NOT NULL DEFAULT '{}',
  created_at TEXT NOT NULL,
  UNIQUE(project_id,uri,version_no)
);
CREATE TABLE IF NOT EXISTS task_artifacts (
  node_task_id TEXT NOT NULL REFERENCES node_tasks(node_task_id),
  attempt_id TEXT REFERENCES attempts(attempt_id),
  artifact_id TEXT NOT NULL REFERENCES artifacts(artifact_id),
  direction TEXT NOT NULL CHECK(direction IN ('input','output','evidence')),
  created_at TEXT NOT NULL,
  PRIMARY KEY(node_task_id,artifact_id,direction)
);
CREATE TABLE IF NOT EXISTS handoffs (
  handoff_id TEXT PRIMARY KEY,
  source_node_task_id TEXT NOT NULL REFERENCES node_tasks(node_task_id),
  target_node_task_id TEXT NOT NULL REFERENCES node_tasks(node_task_id),
  payload_json TEXT NOT NULL,
  state TEXT NOT NULL DEFAULT 'created' CHECK(state IN ('created','accepted','consumed','expired','rejected')),
  expires_at TEXT,
  created_at TEXT NOT NULL,
  accepted_at TEXT,
  consumed_at TEXT
);
CREATE TABLE IF NOT EXISTS approvals (
  approval_id TEXT PRIMARY KEY,
  node_task_id TEXT NOT NULL REFERENCES node_tasks(node_task_id),
  requested_by TEXT,
  approver_ref TEXT,
  decision TEXT CHECK(decision IS NULL OR decision IN ('approved','rejected','needs_changes','accepted_risk')),
  reason TEXT,
  evidence_refs_json TEXT NOT NULL DEFAULT '[]',
  requested_at TEXT NOT NULL,
  decided_at TEXT
);

CREATE TABLE IF NOT EXISTS events (
  cursor INTEGER PRIMARY KEY AUTOINCREMENT,
  event_id TEXT NOT NULL UNIQUE,
  event_type TEXT NOT NULL,
  aggregate_type TEXT NOT NULL,
  aggregate_id TEXT NOT NULL,
  correlation_id TEXT,
  causation_id TEXT,
  source TEXT NOT NULL,
  payload_json TEXT NOT NULL,
  occurred_at TEXT NOT NULL,
  recorded_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_events_aggregate ON events(aggregate_type,aggregate_id,cursor);
CREATE INDEX IF NOT EXISTS idx_events_correlation ON events(correlation_id);
CREATE TABLE IF NOT EXISTS outbox (
  outbox_id TEXT PRIMARY KEY,
  event_type TEXT NOT NULL,
  aggregate_type TEXT NOT NULL,
  aggregate_id TEXT NOT NULL,
  idempotency_key TEXT NOT NULL UNIQUE,
  payload_json TEXT NOT NULL,
  state TEXT NOT NULL DEFAULT 'pending' CHECK(state IN ('pending','processing','delivered','retry_wait','dispatch_unknown','dead_letter','cancelled')),
  attempts INTEGER NOT NULL DEFAULT 0,
  next_attempt_at TEXT,
  lease_owner TEXT,
  lease_expires_at TEXT,
  last_error TEXT,
  created_at TEXT NOT NULL,
  delivered_at TEXT
);
CREATE INDEX IF NOT EXISTS idx_outbox_state_next ON outbox(state,next_attempt_at);
CREATE TABLE IF NOT EXISTS command_idempotency (
  idempotency_key TEXT PRIMARY KEY,
  command_name TEXT NOT NULL,
  request_hash TEXT NOT NULL,
  response_json TEXT,
  state TEXT NOT NULL CHECK(state IN ('processing','completed','failed','unknown')),
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);
