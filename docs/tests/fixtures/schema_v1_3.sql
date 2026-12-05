PRAGMA foreign_keys = ON;
PRAGMA journal_mode = WAL;

CREATE TABLE IF NOT EXISTS schema_meta (
  key TEXT PRIMARY KEY,
  value TEXT NOT NULL
);
INSERT OR IGNORE INTO schema_meta(key,value) VALUES ('schema_version','1.3.0');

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
  resource_kind TEXT NOT NULL DEFAULT 'cli_executable' CHECK(resource_kind IN ('cli_executable','desktop_app','ide_extension','local_endpoint','unknown')),
  source TEXT NOT NULL,
  detection_state TEXT NOT NULL,
  installation_id TEXT REFERENCES cli_installations(installation_id),
  error_code TEXT,
  error_message TEXT,
  probed_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS agent_client_apps (
  app_installation_id TEXT PRIMARY KEY,
  client_kind TEXT NOT NULL,
  display_name TEXT NOT NULL,
  resource_kind TEXT NOT NULL CHECK(resource_kind IN ('desktop_app','ide_extension','local_endpoint','developer_tool')),
  bundle_or_package_id TEXT,
  install_path TEXT,
  executable_path TEXT,
  version_raw TEXT,
  normalized_version TEXT,
  fingerprint TEXT NOT NULL,
  discovery_state TEXT NOT NULL DEFAULT 'discovered' CHECK(discovery_state IN ('discovered','missing','duplicate','unclassified')),
  adapter_state TEXT NOT NULL DEFAULT 'unsupported' CHECK(adapter_state IN ('unsupported','pending_validation','available','error')),
  capability_snapshot_json TEXT NOT NULL DEFAULT '{}',
  discovery_sources_json TEXT NOT NULL DEFAULT '[]',
  last_scan_id TEXT REFERENCES cli_scan_runs(scan_id),
  last_checked_at TEXT,
  last_error TEXT,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  UNIQUE(client_kind, fingerprint)
);
CREATE INDEX IF NOT EXISTS idx_agent_client_kind_state ON agent_client_apps(client_kind, discovery_state, adapter_state);
CREATE INDEX IF NOT EXISTS idx_agent_client_fingerprint ON agent_client_apps(fingerprint);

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
  concurrency_limit INTEGER NOT NULL DEFAULT 1 CHECK(concurrency_limit = 1),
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
  UNIQUE(workflow_version_id,from_node_key,to_node_key),
  FOREIGN KEY(workflow_version_id,from_node_key) REFERENCES workflow_nodes(workflow_version_id,node_key),
  FOREIGN KEY(workflow_version_id,to_node_key) REFERENCES workflow_nodes(workflow_version_id,node_key),
  CHECK(from_node_key <> to_node_key)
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
CREATE TABLE IF NOT EXISTS development_iteration_revisions (
  iteration_revision_id TEXT PRIMARY KEY,
  iteration_id TEXT NOT NULL REFERENCES development_iterations(iteration_id) ON DELETE CASCADE,
  work_item_revision_id TEXT NOT NULL REFERENCES work_item_revisions(work_item_revision_id),
  revision_no INTEGER NOT NULL,
  name TEXT NOT NULL,
  goal TEXT NOT NULL DEFAULT '',
  scope_json TEXT NOT NULL DEFAULT '[]',
  exit_criteria_json TEXT NOT NULL DEFAULT '[]',
  start_at TEXT,
  end_at TEXT,
  status TEXT NOT NULL CHECK(status IN ('draft','planned','active','review','completed','cancelled')),
  created_at TEXT NOT NULL,
  UNIQUE(iteration_id,revision_no),
  UNIQUE(iteration_revision_id,work_item_revision_id),
  UNIQUE(iteration_revision_id,iteration_id,work_item_revision_id)
);
CREATE INDEX IF NOT EXISTS idx_iteration_revision_latest ON development_iteration_revisions(iteration_id,revision_no DESC);
CREATE TABLE IF NOT EXISTS development_iteration_revision_dependencies (
  iteration_revision_id TEXT NOT NULL,
  depends_on_iteration_revision_id TEXT NOT NULL,
  work_item_revision_id TEXT NOT NULL REFERENCES work_item_revisions(work_item_revision_id),
  created_at TEXT NOT NULL,
  PRIMARY KEY(iteration_revision_id,depends_on_iteration_revision_id),
  FOREIGN KEY(iteration_revision_id,work_item_revision_id) REFERENCES development_iteration_revisions(iteration_revision_id,work_item_revision_id),
  FOREIGN KEY(depends_on_iteration_revision_id,work_item_revision_id) REFERENCES development_iteration_revisions(iteration_revision_id,work_item_revision_id),
  CHECK(iteration_revision_id <> depends_on_iteration_revision_id)
);
CREATE INDEX IF NOT EXISTS idx_iteration_revision_dependencies_reverse ON development_iteration_revision_dependencies(depends_on_iteration_revision_id);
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
  work_item_revision_id TEXT NOT NULL REFERENCES work_item_revisions(work_item_revision_id),
  iteration_id TEXT NOT NULL REFERENCES development_iterations(iteration_id),
  iteration_revision_id TEXT NOT NULL REFERENCES development_iteration_revisions(iteration_revision_id),
  title TEXT NOT NULL,
  description TEXT NOT NULL,
  scope_json TEXT NOT NULL DEFAULT '[]',
  non_goals_json TEXT NOT NULL DEFAULT '[]',
  task_type TEXT NOT NULL DEFAULT 'implementation' CHECK(task_type IN ('implementation','bugfix','refactor','test','documentation','integration','research')),
  priority TEXT NOT NULL DEFAULT 'normal' CHECK(priority IN ('low','normal','high','urgent')),
  acceptance_criteria_json TEXT NOT NULL DEFAULT '[]',
  required_role_version_id TEXT REFERENCES role_versions(role_version_id),
  estimate_points INTEGER CHECK(estimate_points IS NULL OR estimate_points BETWEEN 1 AND 21),
  input_artifacts_json TEXT NOT NULL DEFAULT '[]',
  created_at TEXT NOT NULL,
  UNIQUE(development_task_id,revision_no),
  UNIQUE(development_task_revision_id,development_task_id),
  UNIQUE(development_task_revision_id,work_item_revision_id),
  FOREIGN KEY(iteration_revision_id,iteration_id,work_item_revision_id) REFERENCES development_iteration_revisions(iteration_revision_id,iteration_id,work_item_revision_id)
);
CREATE TABLE IF NOT EXISTS development_task_revision_dependencies (
  development_task_revision_id TEXT NOT NULL,
  depends_on_task_revision_id TEXT NOT NULL,
  work_item_revision_id TEXT NOT NULL REFERENCES work_item_revisions(work_item_revision_id),
  dependency_type TEXT NOT NULL DEFAULT 'finish_to_start' CHECK(dependency_type IN ('finish_to_start','artifact_required')),
  created_at TEXT NOT NULL,
  PRIMARY KEY(development_task_revision_id,depends_on_task_revision_id),
  FOREIGN KEY(development_task_revision_id,work_item_revision_id) REFERENCES development_task_revisions(development_task_revision_id,work_item_revision_id),
  FOREIGN KEY(depends_on_task_revision_id,work_item_revision_id) REFERENCES development_task_revisions(development_task_revision_id,work_item_revision_id),
  CHECK(development_task_revision_id <> depends_on_task_revision_id)
);
CREATE INDEX IF NOT EXISTS idx_dev_task_revision_dependencies_reverse ON development_task_revision_dependencies(depends_on_task_revision_id);
CREATE TABLE IF NOT EXISTS development_task_claims (
  claim_id TEXT PRIMARY KEY,
  development_task_id TEXT NOT NULL REFERENCES development_tasks(development_task_id),
  development_task_revision_id TEXT NOT NULL,
  employee_id TEXT NOT NULL REFERENCES employee_profiles(employee_id),
  team_member_id TEXT REFERENCES team_version_members(team_member_id),
  claim_state TEXT NOT NULL DEFAULT 'active' CHECK(claim_state IN ('active','released','expired','superseded')),
  claimed_at TEXT NOT NULL,
  expires_at TEXT,
  released_at TEXT,
  FOREIGN KEY(development_task_revision_id,development_task_id) REFERENCES development_task_revisions(development_task_revision_id,development_task_id)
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
  development_task_revision_id TEXT,
  generation_no INTEGER NOT NULL DEFAULT 0 CHECK(generation_no >= 0),
  parent_node_task_id TEXT REFERENCES node_tasks(node_task_id),
  title TEXT NOT NULL,
  node_type TEXT NOT NULL CHECK(node_type IN ('agent_task','human_task','approval','condition','integration_task')),
  state TEXT NOT NULL DEFAULT 'blocked' CHECK(state IN ('blocked','ready','assignment_prepared','preflight','starting','running','waiting_input','review','succeeded','failed','interrupted','dispatch_unknown','cancelling','escalated','cancelled','skipped')),
  current_assignment_id TEXT,
  current_attempt_id TEXT,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  CHECK((task_kind='workflow_node' AND node_definition_id IS NOT NULL AND node_key IS NOT NULL AND development_task_id IS NULL AND development_task_revision_id IS NULL AND generation_no=0) OR (task_kind='development_task' AND node_definition_id IS NULL AND node_key IS NULL AND development_task_id IS NOT NULL AND development_task_revision_id IS NOT NULL AND generation_no>=1)),
  FOREIGN KEY(development_task_revision_id,development_task_id) REFERENCES development_task_revisions(development_task_revision_id,development_task_id)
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
CREATE UNIQUE INDEX IF NOT EXISTS idx_assignment_one_live_per_node_task ON task_assignments(node_task_id) WHERE state IN ('prepared','preflight_passed','locked','dispatched','dispatch_unknown','interrupted');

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
CREATE UNIQUE INDEX IF NOT EXISTS idx_host_binding_one_active_per_cli ON host_session_bindings(employee_session_id,cli_fingerprint,adapter_id) WHERE state='active';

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
  UNIQUE(defect_id,round_no),
  CHECK(qa_retest_commit_hash IS NULL OR (fix_commit_hash IS NOT NULL AND qa_retest_commit_hash = fix_commit_hash)),
  CHECK(state <> 'closed' OR (fix_attempt_id IS NOT NULL AND qa_retest_attempt_id IS NOT NULL AND fix_commit_hash IS NOT NULL AND qa_retest_commit_hash = fix_commit_hash))
);
CREATE UNIQUE INDEX IF NOT EXISTS idx_rework_one_active_cycle_per_defect ON rework_cycles(defect_id) WHERE state IN ('opened','assigned','fixing','fix_review','qa_pending','retesting','reopened','escalated');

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
  task_artifact_id TEXT PRIMARY KEY,
  node_task_id TEXT NOT NULL REFERENCES node_tasks(node_task_id),
  attempt_id TEXT REFERENCES attempts(attempt_id),
  artifact_id TEXT NOT NULL REFERENCES artifacts(artifact_id),
  direction TEXT NOT NULL CHECK(direction IN ('input','output','evidence')),
  created_at TEXT NOT NULL
);
CREATE UNIQUE INDEX IF NOT EXISTS idx_task_artifact_attempt_unique ON task_artifacts(node_task_id,attempt_id,artifact_id,direction) WHERE attempt_id IS NOT NULL;
CREATE UNIQUE INDEX IF NOT EXISTS idx_task_artifact_unscoped_unique ON task_artifacts(node_task_id,artifact_id,direction) WHERE attempt_id IS NULL;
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
CREATE TABLE IF NOT EXISTS notifications (
  notification_id TEXT PRIMARY KEY,
  event_id TEXT NOT NULL REFERENCES events(event_id),
  dedupe_key TEXT NOT NULL UNIQUE,
  category TEXT NOT NULL CHECK(category IN ('approval','permission','execution_failure','dispatch_unknown','rework_escalated','human_waiting','acceptance','system')),
  severity TEXT NOT NULL CHECK(severity IN ('info','attention','warning','critical')),
  aggregate_type TEXT NOT NULL,
  aggregate_id TEXT NOT NULL,
  project_id TEXT REFERENCES projects(project_id),
  work_item_id TEXT REFERENCES work_items(work_item_id),
  title TEXT NOT NULL,
  body TEXT NOT NULL DEFAULT '',
  action_route TEXT,
  action_payload_json TEXT NOT NULL DEFAULT '{}',
  created_at TEXT NOT NULL,
  read_at TEXT,
  dismissed_at TEXT,
  os_delivery_state TEXT NOT NULL DEFAULT 'pending' CHECK(os_delivery_state IN ('pending','sent','permission_denied','unsupported','failed','not_requested')),
  os_delivery_attempts INTEGER NOT NULL DEFAULT 0 CHECK(os_delivery_attempts >= 0)
);
CREATE INDEX IF NOT EXISTS idx_notifications_inbox ON notifications(dismissed_at,read_at,created_at DESC);
CREATE INDEX IF NOT EXISTS idx_notifications_project ON notifications(project_id,created_at DESC);
CREATE TABLE IF NOT EXISTS notification_preferences (
  category TEXT PRIMARY KEY CHECK(category IN ('approval','permission','execution_failure','dispatch_unknown','rework_escalated','human_waiting','acceptance','system')),
  in_app_enabled INTEGER NOT NULL DEFAULT 1 CHECK(in_app_enabled IN (0,1)),
  os_enabled INTEGER NOT NULL DEFAULT 1 CHECK(os_enabled IN (0,1)),
  quiet_hours_json TEXT NOT NULL DEFAULT '{}',
  updated_at TEXT NOT NULL,
  version INTEGER NOT NULL DEFAULT 1
);
INSERT OR IGNORE INTO notification_preferences(category,in_app_enabled,os_enabled,quiet_hours_json,updated_at,version)
SELECT category,1,CASE WHEN category IN ('approval','permission','dispatch_unknown','rework_escalated') THEN 1 ELSE 0 END,'{}',strftime('%Y-%m-%dT%H:%M:%fZ','now'),1
FROM (SELECT 'approval' AS category UNION ALL SELECT 'permission' UNION ALL SELECT 'execution_failure' UNION ALL SELECT 'dispatch_unknown' UNION ALL SELECT 'rework_escalated' UNION ALL SELECT 'human_waiting' UNION ALL SELECT 'acceptance' UNION ALL SELECT 'system');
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

CREATE TRIGGER IF NOT EXISTS trg_employee_concurrency_insert
BEFORE INSERT ON employee_profiles
WHEN NEW.concurrency_limit <> 1
BEGIN SELECT RAISE(ABORT,'V1.0 employee concurrency_limit must equal 1'); END;
CREATE TRIGGER IF NOT EXISTS trg_employee_concurrency_update
BEFORE UPDATE OF concurrency_limit ON employee_profiles
WHEN NEW.concurrency_limit <> 1
BEGIN SELECT RAISE(ABORT,'V1.0 employee concurrency_limit must equal 1'); END;

-- Cross-aggregate consistency constraints that cannot be represented by single-column FKs.
CREATE TRIGGER IF NOT EXISTS trg_iteration_workitem_revision_insert
BEFORE INSERT ON development_iterations
WHEN NOT EXISTS (SELECT 1 FROM work_item_revisions r WHERE r.work_item_revision_id=NEW.work_item_revision_id AND r.work_item_id=NEW.work_item_id)
BEGIN SELECT RAISE(ABORT,'iteration must reference a revision of the same work item'); END;
CREATE TRIGGER IF NOT EXISTS trg_iteration_workitem_revision_update
BEFORE UPDATE OF work_item_id,work_item_revision_id ON development_iterations
WHEN NOT EXISTS (SELECT 1 FROM work_item_revisions r WHERE r.work_item_revision_id=NEW.work_item_revision_id AND r.work_item_id=NEW.work_item_id)
BEGIN SELECT RAISE(ABORT,'iteration must reference a revision of the same work item'); END;

CREATE TRIGGER IF NOT EXISTS trg_iteration_revision_scope_insert
BEFORE INSERT ON development_iteration_revisions
WHEN NOT EXISTS (SELECT 1 FROM development_iterations i WHERE i.iteration_id=NEW.iteration_id AND i.work_item_revision_id=NEW.work_item_revision_id)
BEGIN SELECT RAISE(ABORT,'iteration revision must match its parent iteration plan revision'); END;
CREATE TRIGGER IF NOT EXISTS trg_iteration_revision_scope_update
BEFORE UPDATE OF iteration_id,work_item_revision_id ON development_iteration_revisions
WHEN NOT EXISTS (SELECT 1 FROM development_iterations i WHERE i.iteration_id=NEW.iteration_id AND i.work_item_revision_id=NEW.work_item_revision_id)
BEGIN SELECT RAISE(ABORT,'iteration revision must match its parent iteration plan revision'); END;

CREATE TRIGGER IF NOT EXISTS trg_development_task_scope_insert
BEFORE INSERT ON development_tasks
WHEN NOT EXISTS (
  SELECT 1 FROM development_iterations i
  JOIN work_item_revisions r ON r.work_item_revision_id=NEW.work_item_revision_id AND r.work_item_id=NEW.work_item_id
  WHERE i.iteration_id=NEW.iteration_id AND i.work_item_id=NEW.work_item_id AND i.work_item_revision_id=NEW.work_item_revision_id
)
BEGIN SELECT RAISE(ABORT,'development task, iteration and work item revision must share the same plan scope'); END;
CREATE TRIGGER IF NOT EXISTS trg_development_task_scope_update
BEFORE UPDATE OF work_item_id,work_item_revision_id,iteration_id ON development_tasks
WHEN NOT EXISTS (
  SELECT 1 FROM development_iterations i
  JOIN work_item_revisions r ON r.work_item_revision_id=NEW.work_item_revision_id AND r.work_item_id=NEW.work_item_id
  WHERE i.iteration_id=NEW.iteration_id AND i.work_item_id=NEW.work_item_id AND i.work_item_revision_id=NEW.work_item_revision_id
)
BEGIN SELECT RAISE(ABORT,'development task, iteration and work item revision must share the same plan scope'); END;

CREATE TRIGGER IF NOT EXISTS trg_development_task_revision_scope_insert
BEFORE INSERT ON development_task_revisions
WHEN NOT EXISTS (
  SELECT 1 FROM development_tasks d
  JOIN development_iteration_revisions ir ON ir.iteration_revision_id=NEW.iteration_revision_id
  WHERE d.development_task_id=NEW.development_task_id AND d.iteration_id=NEW.iteration_id
    AND d.work_item_revision_id=NEW.work_item_revision_id
    AND ir.iteration_id=NEW.iteration_id AND ir.work_item_revision_id=NEW.work_item_revision_id
)
BEGIN SELECT RAISE(ABORT,'development task revision must match task, iteration and work item revision'); END;
CREATE TRIGGER IF NOT EXISTS trg_development_task_revision_scope_update
BEFORE UPDATE OF development_task_id,iteration_id,work_item_revision_id,iteration_revision_id ON development_task_revisions
WHEN NOT EXISTS (
  SELECT 1 FROM development_tasks d
  JOIN development_iteration_revisions ir ON ir.iteration_revision_id=NEW.iteration_revision_id
  WHERE d.development_task_id=NEW.development_task_id AND d.iteration_id=NEW.iteration_id
    AND d.work_item_revision_id=NEW.work_item_revision_id
    AND ir.iteration_id=NEW.iteration_id AND ir.work_item_revision_id=NEW.work_item_revision_id
)
BEGIN SELECT RAISE(ABORT,'development task revision must match task, iteration and work item revision'); END;

CREATE TRIGGER IF NOT EXISTS trg_workflow_run_snapshot_insert
BEFORE INSERT ON workflow_runs
WHEN NOT EXISTS (
 SELECT 1 FROM work_item_revisions r WHERE r.work_item_revision_id=NEW.work_item_revision_id
 AND r.work_item_id=NEW.work_item_id AND r.workflow_version_id=NEW.workflow_version_id AND r.team_version_id=NEW.team_version_id
)
BEGIN SELECT RAISE(ABORT,'workflow run must use the exact workflow/team snapshot from its work item revision'); END;
CREATE TRIGGER IF NOT EXISTS trg_workflow_run_snapshot_update
BEFORE UPDATE OF work_item_id,work_item_revision_id,workflow_version_id,team_version_id ON workflow_runs
WHEN NOT EXISTS (
 SELECT 1 FROM work_item_revisions r WHERE r.work_item_revision_id=NEW.work_item_revision_id
 AND r.work_item_id=NEW.work_item_id AND r.workflow_version_id=NEW.workflow_version_id AND r.team_version_id=NEW.team_version_id
)
BEGIN SELECT RAISE(ABORT,'workflow run must use the exact workflow/team snapshot from its work item revision'); END;

CREATE TRIGGER IF NOT EXISTS trg_executor_mapping_snapshot_insert
BEFORE INSERT ON node_executor_mappings
WHEN NOT EXISTS (
 SELECT 1 FROM work_item_revisions r
 JOIN workflow_nodes n ON n.node_definition_id=NEW.node_definition_id AND n.workflow_version_id=r.workflow_version_id
 JOIN team_version_members m ON m.team_member_id=NEW.team_member_id AND m.team_version_id=r.team_version_id AND m.employee_id=NEW.employee_id
 WHERE r.work_item_revision_id=NEW.work_item_revision_id
)
BEGIN SELECT RAISE(ABORT,'executor mapping must reference node and member from the work item revision snapshots'); END;
CREATE TRIGGER IF NOT EXISTS trg_executor_mapping_snapshot_update
BEFORE UPDATE OF work_item_revision_id,node_definition_id,team_member_id,employee_id ON node_executor_mappings
WHEN NOT EXISTS (
 SELECT 1 FROM work_item_revisions r
 JOIN workflow_nodes n ON n.node_definition_id=NEW.node_definition_id AND n.workflow_version_id=r.workflow_version_id
 JOIN team_version_members m ON m.team_member_id=NEW.team_member_id AND m.team_version_id=r.team_version_id AND m.employee_id=NEW.employee_id
 WHERE r.work_item_revision_id=NEW.work_item_revision_id
)
BEGIN SELECT RAISE(ABORT,'executor mapping must reference node and member from the work item revision snapshots'); END;

CREATE TRIGGER IF NOT EXISTS trg_assignment_workspace_scope_insert
BEFORE INSERT ON task_assignments
WHEN NEW.workspace_id IS NOT NULL AND NOT EXISTS (
 SELECT 1 FROM task_workspaces w WHERE w.workspace_id=NEW.workspace_id AND w.node_task_id=NEW.node_task_id AND w.canonical_path=NEW.working_directory
)
BEGIN SELECT RAISE(ABORT,'assignment workspace must belong to the same node task and working directory'); END;
CREATE TRIGGER IF NOT EXISTS trg_assignment_workspace_scope_update
BEFORE UPDATE OF workspace_id,node_task_id,working_directory ON task_assignments
WHEN NEW.workspace_id IS NOT NULL AND NOT EXISTS (
 SELECT 1 FROM task_workspaces w WHERE w.workspace_id=NEW.workspace_id AND w.node_task_id=NEW.node_task_id AND w.canonical_path=NEW.working_directory
)
BEGIN SELECT RAISE(ABORT,'assignment workspace must belong to the same node task and working directory'); END;

CREATE TRIGGER IF NOT EXISTS trg_attempt_assignment_scope_insert
BEFORE INSERT ON attempts
WHEN NOT EXISTS (SELECT 1 FROM task_assignments a WHERE a.assignment_id=NEW.assignment_id AND a.node_task_id=NEW.node_task_id)
 OR (NEW.employee_session_id IS NOT NULL AND NOT EXISTS (
   SELECT 1 FROM task_assignments a JOIN employee_sessions s ON s.employee_session_id=NEW.employee_session_id
   WHERE a.assignment_id=NEW.assignment_id AND a.node_task_id=NEW.node_task_id AND a.employee_id=s.employee_id
 ))
 OR (NEW.binding_id IS NOT NULL AND NOT EXISTS (
   SELECT 1 FROM host_session_bindings b WHERE b.binding_id=NEW.binding_id AND b.employee_session_id=NEW.employee_session_id
 ))
BEGIN SELECT RAISE(ABORT,'attempt assignment, employee session and host binding must be consistent'); END;
CREATE TRIGGER IF NOT EXISTS trg_attempt_assignment_scope_update
BEFORE UPDATE OF assignment_id,node_task_id,employee_session_id,binding_id ON attempts
WHEN NOT EXISTS (SELECT 1 FROM task_assignments a WHERE a.assignment_id=NEW.assignment_id AND a.node_task_id=NEW.node_task_id)
 OR (NEW.employee_session_id IS NOT NULL AND NOT EXISTS (
   SELECT 1 FROM task_assignments a JOIN employee_sessions s ON s.employee_session_id=NEW.employee_session_id
   WHERE a.assignment_id=NEW.assignment_id AND a.node_task_id=NEW.node_task_id AND a.employee_id=s.employee_id
 ))
 OR (NEW.binding_id IS NOT NULL AND NOT EXISTS (
   SELECT 1 FROM host_session_bindings b WHERE b.binding_id=NEW.binding_id AND b.employee_session_id=NEW.employee_session_id
 ))
BEGIN SELECT RAISE(ABORT,'attempt assignment, employee session and host binding must be consistent'); END;

CREATE TRIGGER IF NOT EXISTS trg_lease_attempt_scope_insert
BEFORE INSERT ON employee_leases
WHEN NEW.attempt_id IS NOT NULL AND NOT EXISTS (
 SELECT 1 FROM attempts a JOIN task_assignments x ON x.assignment_id=a.assignment_id
 WHERE a.attempt_id=NEW.attempt_id AND a.node_task_id=NEW.node_task_id AND x.employee_id=NEW.employee_id
)
BEGIN SELECT RAISE(ABORT,'employee lease must match attempt, node task and assigned employee'); END;
CREATE TRIGGER IF NOT EXISTS trg_lease_attempt_scope_update
BEFORE UPDATE OF employee_id,node_task_id,attempt_id ON employee_leases
WHEN NEW.attempt_id IS NOT NULL AND NOT EXISTS (
 SELECT 1 FROM attempts a JOIN task_assignments x ON x.assignment_id=a.assignment_id
 WHERE a.attempt_id=NEW.attempt_id AND a.node_task_id=NEW.node_task_id AND x.employee_id=NEW.employee_id
)
BEGIN SELECT RAISE(ABORT,'employee lease must match attempt, node task and assigned employee'); END;

CREATE TRIGGER IF NOT EXISTS trg_task_artifact_attempt_scope_insert
BEFORE INSERT ON task_artifacts
WHEN NEW.attempt_id IS NOT NULL AND NOT EXISTS (SELECT 1 FROM attempts a WHERE a.attempt_id=NEW.attempt_id AND a.node_task_id=NEW.node_task_id)
BEGIN SELECT RAISE(ABORT,'task artifact attempt must belong to the same node task'); END;
CREATE TRIGGER IF NOT EXISTS trg_task_artifact_attempt_scope_update
BEFORE UPDATE OF attempt_id,node_task_id ON task_artifacts
WHEN NEW.attempt_id IS NOT NULL AND NOT EXISTS (SELECT 1 FROM attempts a WHERE a.attempt_id=NEW.attempt_id AND a.node_task_id=NEW.node_task_id)
BEGIN SELECT RAISE(ABORT,'task artifact attempt must belong to the same node task'); END;

CREATE TRIGGER IF NOT EXISTS trg_rework_cycle_scope_insert
BEFORE INSERT ON rework_cycles
WHEN NOT EXISTS (
 SELECT 1 FROM defects d JOIN workflow_runs r ON r.workflow_run_id=NEW.workflow_run_id
 JOIN development_tasks t ON t.development_task_id=NEW.development_task_id
 WHERE d.defect_id=NEW.defect_id AND d.work_item_id=r.work_item_id AND t.work_item_id=r.work_item_id
 AND (NEW.execution_node_task_id IS NULL OR EXISTS (SELECT 1 FROM node_tasks n WHERE n.node_task_id=NEW.execution_node_task_id AND n.workflow_run_id=NEW.workflow_run_id AND n.task_kind='development_task' AND n.development_task_id=NEW.development_task_id))
 AND (NEW.qa_retest_node_task_id IS NULL OR EXISTS (SELECT 1 FROM node_tasks q WHERE q.node_task_id=NEW.qa_retest_node_task_id AND q.workflow_run_id=NEW.workflow_run_id AND q.task_kind='workflow_node'))
)
BEGIN SELECT RAISE(ABORT,'rework cycle defect, run, development task and execution nodes must share scope'); END;
CREATE TRIGGER IF NOT EXISTS trg_rework_cycle_scope_update
BEFORE UPDATE OF defect_id,workflow_run_id,development_task_id,execution_node_task_id,qa_retest_node_task_id ON rework_cycles
WHEN NOT EXISTS (
 SELECT 1 FROM defects d JOIN workflow_runs r ON r.workflow_run_id=NEW.workflow_run_id
 JOIN development_tasks t ON t.development_task_id=NEW.development_task_id
 WHERE d.defect_id=NEW.defect_id AND d.work_item_id=r.work_item_id AND t.work_item_id=r.work_item_id
 AND (NEW.execution_node_task_id IS NULL OR EXISTS (SELECT 1 FROM node_tasks n WHERE n.node_task_id=NEW.execution_node_task_id AND n.workflow_run_id=NEW.workflow_run_id AND n.task_kind='development_task' AND n.development_task_id=NEW.development_task_id))
 AND (NEW.qa_retest_node_task_id IS NULL OR EXISTS (SELECT 1 FROM node_tasks q WHERE q.node_task_id=NEW.qa_retest_node_task_id AND q.workflow_run_id=NEW.workflow_run_id AND q.task_kind='workflow_node'))
)
BEGIN SELECT RAISE(ABORT,'rework cycle defect, run, development task and execution nodes must share scope'); END;

-- Strict cross-aggregate invariants: fresh databases and upgraded databases must behave identically.
CREATE TRIGGER IF NOT EXISTS trg_work_item_revision_repository_scope_insert
BEFORE INSERT ON work_item_revisions
WHEN NEW.repository_id IS NOT NULL AND NOT EXISTS (
 SELECT 1 FROM work_items w JOIN project_repositories r ON r.repository_id=NEW.repository_id
 WHERE w.work_item_id=NEW.work_item_id AND r.project_id=w.project_id
)
BEGIN SELECT RAISE(ABORT,'work item revision repository must belong to the same project'); END;
CREATE TRIGGER IF NOT EXISTS trg_work_item_revision_repository_scope_update
BEFORE UPDATE OF work_item_id,repository_id ON work_item_revisions
WHEN NEW.repository_id IS NOT NULL AND NOT EXISTS (
 SELECT 1 FROM work_items w JOIN project_repositories r ON r.repository_id=NEW.repository_id
 WHERE w.work_item_id=NEW.work_item_id AND r.project_id=w.project_id
)
BEGIN SELECT RAISE(ABORT,'work item revision repository must belong to the same project'); END;

CREATE TRIGGER IF NOT EXISTS trg_employee_session_scope_project_insert
BEFORE INSERT ON employee_sessions
WHEN NOT EXISTS (
 SELECT 1 FROM projects p WHERE p.project_id=NEW.project_id
 AND (NEW.work_item_id IS NULL OR EXISTS (SELECT 1 FROM work_items w WHERE w.work_item_id=NEW.work_item_id AND w.project_id=p.project_id))
)
BEGIN SELECT RAISE(ABORT,'employee session work item must belong to the same project'); END;
CREATE TRIGGER IF NOT EXISTS trg_employee_session_scope_project_update
BEFORE UPDATE OF project_id,work_item_id ON employee_sessions
WHEN NOT EXISTS (
 SELECT 1 FROM projects p WHERE p.project_id=NEW.project_id
 AND (NEW.work_item_id IS NULL OR EXISTS (SELECT 1 FROM work_items w WHERE w.work_item_id=NEW.work_item_id AND w.project_id=p.project_id))
)
BEGIN SELECT RAISE(ABORT,'employee session work item must belong to the same project'); END;

CREATE TRIGGER IF NOT EXISTS trg_node_task_run_scope_insert
BEFORE INSERT ON node_tasks
WHEN NOT EXISTS (
 SELECT 1 FROM workflow_runs r
 WHERE r.workflow_run_id=NEW.workflow_run_id
 AND (
   (NEW.task_kind='workflow_node' AND EXISTS (SELECT 1 FROM workflow_nodes n WHERE n.node_definition_id=NEW.node_definition_id AND n.workflow_version_id=r.workflow_version_id AND n.node_key=NEW.node_key))
   OR
   (NEW.task_kind='development_task' AND EXISTS (
      SELECT 1 FROM development_tasks d JOIN development_task_revisions dr ON dr.development_task_id=d.development_task_id
      WHERE d.development_task_id=NEW.development_task_id AND dr.development_task_revision_id=NEW.development_task_revision_id
        AND d.work_item_id=r.work_item_id AND d.work_item_revision_id=r.work_item_revision_id
        AND dr.work_item_revision_id=r.work_item_revision_id
   ))
 )
)
BEGIN SELECT RAISE(ABORT,'node task must belong to the workflow run revision and its workflow definition'); END;
CREATE TRIGGER IF NOT EXISTS trg_node_task_run_scope_update
BEFORE UPDATE OF workflow_run_id,task_kind,node_definition_id,node_key,development_task_id,development_task_revision_id ON node_tasks
WHEN NOT EXISTS (
 SELECT 1 FROM workflow_runs r
 WHERE r.workflow_run_id=NEW.workflow_run_id
 AND (
   (NEW.task_kind='workflow_node' AND EXISTS (SELECT 1 FROM workflow_nodes n WHERE n.node_definition_id=NEW.node_definition_id AND n.workflow_version_id=r.workflow_version_id AND n.node_key=NEW.node_key))
   OR
   (NEW.task_kind='development_task' AND EXISTS (
      SELECT 1 FROM development_tasks d JOIN development_task_revisions dr ON dr.development_task_id=d.development_task_id
      WHERE d.development_task_id=NEW.development_task_id AND dr.development_task_revision_id=NEW.development_task_revision_id
        AND d.work_item_id=r.work_item_id AND d.work_item_revision_id=r.work_item_revision_id
        AND dr.work_item_revision_id=r.work_item_revision_id
   ))
 )
)
BEGIN SELECT RAISE(ABORT,'node task must belong to the workflow run revision and its workflow definition'); END;

CREATE TRIGGER IF NOT EXISTS trg_executor_mapping_required_role_insert
BEFORE INSERT ON node_executor_mappings
WHEN EXISTS (
 SELECT 1 FROM work_item_revisions r
 JOIN workflow_nodes n ON n.node_definition_id=NEW.node_definition_id AND n.workflow_version_id=r.workflow_version_id
 WHERE r.work_item_revision_id=NEW.work_item_revision_id AND n.required_role_version_id IS NOT NULL
 AND NOT EXISTS (SELECT 1 FROM team_member_role_qualifications q WHERE q.team_member_id=NEW.team_member_id AND q.role_version_id=n.required_role_version_id)
)
BEGIN SELECT RAISE(ABORT,'executor team member does not hold the workflow node required role version'); END;
CREATE TRIGGER IF NOT EXISTS trg_executor_mapping_required_role_update
BEFORE UPDATE OF work_item_revision_id,node_definition_id,team_member_id ON node_executor_mappings
WHEN EXISTS (
 SELECT 1 FROM work_item_revisions r
 JOIN workflow_nodes n ON n.node_definition_id=NEW.node_definition_id AND n.workflow_version_id=r.workflow_version_id
 WHERE r.work_item_revision_id=NEW.work_item_revision_id AND n.required_role_version_id IS NOT NULL
 AND NOT EXISTS (SELECT 1 FROM team_member_role_qualifications q WHERE q.team_member_id=NEW.team_member_id AND q.role_version_id=n.required_role_version_id)
)
BEGIN SELECT RAISE(ABORT,'executor team member does not hold the workflow node required role version'); END;

CREATE TRIGGER IF NOT EXISTS trg_task_workspace_repository_scope_insert
BEFORE INSERT ON task_workspaces
WHEN NOT EXISTS (
 SELECT 1 FROM node_tasks n JOIN workflow_runs r ON r.workflow_run_id=n.workflow_run_id
 JOIN work_item_revisions wr ON wr.work_item_revision_id=r.work_item_revision_id
 WHERE n.node_task_id=NEW.node_task_id AND wr.repository_id=NEW.repository_id
)
BEGIN SELECT RAISE(ABORT,'task workspace repository must match the work item revision repository'); END;
CREATE TRIGGER IF NOT EXISTS trg_task_workspace_repository_scope_update
BEFORE UPDATE OF node_task_id,repository_id ON task_workspaces
WHEN NOT EXISTS (
 SELECT 1 FROM node_tasks n JOIN workflow_runs r ON r.workflow_run_id=n.workflow_run_id
 JOIN work_item_revisions wr ON wr.work_item_revision_id=r.work_item_revision_id
 WHERE n.node_task_id=NEW.node_task_id AND wr.repository_id=NEW.repository_id
)
BEGIN SELECT RAISE(ABORT,'task workspace repository must match the work item revision repository'); END;

CREATE TRIGGER IF NOT EXISTS trg_assignment_employee_team_scope_insert
BEFORE INSERT ON task_assignments
WHEN NOT EXISTS (
 SELECT 1 FROM node_tasks n JOIN workflow_runs r ON r.workflow_run_id=n.workflow_run_id
 JOIN work_item_revisions wr ON wr.work_item_revision_id=r.work_item_revision_id
 JOIN team_version_members m ON m.team_version_id=wr.team_version_id AND m.employee_id=NEW.employee_id AND m.enabled=1
 LEFT JOIN workflow_nodes wn ON n.task_kind='workflow_node' AND wn.node_definition_id=n.node_definition_id
 LEFT JOIN development_task_revisions dr ON n.task_kind='development_task' AND dr.development_task_revision_id=n.development_task_revision_id
 WHERE n.node_task_id=NEW.node_task_id
 AND (COALESCE(wn.required_role_version_id,dr.required_role_version_id) IS NULL OR EXISTS (
   SELECT 1 FROM team_member_role_qualifications q WHERE q.team_member_id=m.team_member_id AND q.role_version_id=COALESCE(wn.required_role_version_id,dr.required_role_version_id)
 ))
)
BEGIN SELECT RAISE(ABORT,'task assignment employee must be an enabled qualified member of the work item team snapshot'); END;
CREATE TRIGGER IF NOT EXISTS trg_assignment_employee_team_scope_update
BEFORE UPDATE OF node_task_id,employee_id ON task_assignments
WHEN NOT EXISTS (
 SELECT 1 FROM node_tasks n JOIN workflow_runs r ON r.workflow_run_id=n.workflow_run_id
 JOIN work_item_revisions wr ON wr.work_item_revision_id=r.work_item_revision_id
 JOIN team_version_members m ON m.team_version_id=wr.team_version_id AND m.employee_id=NEW.employee_id AND m.enabled=1
 LEFT JOIN workflow_nodes wn ON n.task_kind='workflow_node' AND wn.node_definition_id=n.node_definition_id
 LEFT JOIN development_task_revisions dr ON n.task_kind='development_task' AND dr.development_task_revision_id=n.development_task_revision_id
 WHERE n.node_task_id=NEW.node_task_id
 AND (COALESCE(wn.required_role_version_id,dr.required_role_version_id) IS NULL OR EXISTS (
   SELECT 1 FROM team_member_role_qualifications q WHERE q.team_member_id=m.team_member_id AND q.role_version_id=COALESCE(wn.required_role_version_id,dr.required_role_version_id)
 ))
)
BEGIN SELECT RAISE(ABORT,'task assignment employee must be an enabled qualified member of the work item team snapshot'); END;

CREATE TRIGGER IF NOT EXISTS trg_attempt_context_scope_insert
BEFORE INSERT ON attempts
WHEN (NEW.employee_session_id IS NOT NULL AND NOT EXISTS (
 SELECT 1 FROM task_assignments a JOIN node_tasks n ON n.node_task_id=a.node_task_id
 JOIN workflow_runs r ON r.workflow_run_id=n.workflow_run_id JOIN work_items w ON w.work_item_id=r.work_item_id
 JOIN employee_sessions s ON s.employee_session_id=NEW.employee_session_id
 WHERE a.assignment_id=NEW.assignment_id AND a.employee_id=s.employee_id AND s.project_id=w.project_id
 AND s.scope_type='work_item' AND s.work_item_id=w.work_item_id
)) OR (NEW.binding_id IS NOT NULL AND NOT EXISTS (
 SELECT 1 FROM task_assignments a JOIN host_session_bindings b ON b.binding_id=NEW.binding_id
 WHERE a.assignment_id=NEW.assignment_id AND b.employee_session_id=NEW.employee_session_id
 AND b.cli_installation_id=a.cli_installation_id AND b.cli_fingerprint=a.cli_fingerprint
 AND b.adapter_id=a.adapter_id AND b.working_directory=a.working_directory
))
BEGIN SELECT RAISE(ABORT,'attempt session context and host binding must match its assignment, project and work item'); END;
CREATE TRIGGER IF NOT EXISTS trg_attempt_context_scope_update
BEFORE UPDATE OF assignment_id,employee_session_id,binding_id ON attempts
WHEN (NEW.employee_session_id IS NOT NULL AND NOT EXISTS (
 SELECT 1 FROM task_assignments a JOIN node_tasks n ON n.node_task_id=a.node_task_id
 JOIN workflow_runs r ON r.workflow_run_id=n.workflow_run_id JOIN work_items w ON w.work_item_id=r.work_item_id
 JOIN employee_sessions s ON s.employee_session_id=NEW.employee_session_id
 WHERE a.assignment_id=NEW.assignment_id AND a.employee_id=s.employee_id AND s.project_id=w.project_id
 AND s.scope_type='work_item' AND s.work_item_id=w.work_item_id
)) OR (NEW.binding_id IS NOT NULL AND NOT EXISTS (
 SELECT 1 FROM task_assignments a JOIN host_session_bindings b ON b.binding_id=NEW.binding_id
 WHERE a.assignment_id=NEW.assignment_id AND b.employee_session_id=NEW.employee_session_id
 AND b.cli_installation_id=a.cli_installation_id AND b.cli_fingerprint=a.cli_fingerprint
 AND b.adapter_id=a.adapter_id AND b.working_directory=a.working_directory
))
BEGIN SELECT RAISE(ABORT,'attempt session context and host binding must match its assignment, project and work item'); END;

CREATE TRIGGER IF NOT EXISTS trg_defect_scope_insert
BEFORE INSERT ON defects
WHEN NOT EXISTS (
 SELECT 1 FROM node_tasks q JOIN workflow_runs r ON r.workflow_run_id=q.workflow_run_id
 WHERE q.node_task_id=NEW.qa_node_task_id AND r.work_item_id=NEW.work_item_id AND q.task_kind='workflow_node'
) OR (NEW.qa_attempt_id IS NOT NULL AND NOT EXISTS (SELECT 1 FROM attempts a WHERE a.attempt_id=NEW.qa_attempt_id AND a.node_task_id=NEW.qa_node_task_id))
 OR (NEW.target_development_task_id IS NOT NULL AND NOT EXISTS (SELECT 1 FROM development_tasks d WHERE d.development_task_id=NEW.target_development_task_id AND d.work_item_id=NEW.work_item_id))
BEGIN SELECT RAISE(ABORT,'defect QA evidence and target development task must belong to the same work item'); END;
CREATE TRIGGER IF NOT EXISTS trg_defect_scope_update
BEFORE UPDATE OF work_item_id,qa_node_task_id,qa_attempt_id,target_development_task_id ON defects
WHEN NOT EXISTS (
 SELECT 1 FROM node_tasks q JOIN workflow_runs r ON r.workflow_run_id=q.workflow_run_id
 WHERE q.node_task_id=NEW.qa_node_task_id AND r.work_item_id=NEW.work_item_id AND q.task_kind='workflow_node'
) OR (NEW.qa_attempt_id IS NOT NULL AND NOT EXISTS (SELECT 1 FROM attempts a WHERE a.attempt_id=NEW.qa_attempt_id AND a.node_task_id=NEW.qa_node_task_id))
 OR (NEW.target_development_task_id IS NOT NULL AND NOT EXISTS (SELECT 1 FROM development_tasks d WHERE d.development_task_id=NEW.target_development_task_id AND d.work_item_id=NEW.work_item_id))
BEGIN SELECT RAISE(ABORT,'defect QA evidence and target development task must belong to the same work item'); END;

CREATE TRIGGER IF NOT EXISTS trg_rework_cycle_attempt_scope_insert
BEFORE INSERT ON rework_cycles
WHEN (NEW.fix_attempt_id IS NOT NULL AND NOT EXISTS (SELECT 1 FROM attempts a WHERE a.attempt_id=NEW.fix_attempt_id AND a.node_task_id=NEW.execution_node_task_id))
 OR (NEW.qa_retest_attempt_id IS NOT NULL AND NOT EXISTS (SELECT 1 FROM attempts a WHERE a.attempt_id=NEW.qa_retest_attempt_id AND a.node_task_id=NEW.qa_retest_node_task_id))
BEGIN SELECT RAISE(ABORT,'rework attempts must belong to their corresponding execution and QA retest node tasks'); END;
CREATE TRIGGER IF NOT EXISTS trg_rework_cycle_attempt_scope_update
BEFORE UPDATE OF execution_node_task_id,fix_attempt_id,qa_retest_node_task_id,qa_retest_attempt_id ON rework_cycles
WHEN (NEW.fix_attempt_id IS NOT NULL AND NOT EXISTS (SELECT 1 FROM attempts a WHERE a.attempt_id=NEW.fix_attempt_id AND a.node_task_id=NEW.execution_node_task_id))
 OR (NEW.qa_retest_attempt_id IS NOT NULL AND NOT EXISTS (SELECT 1 FROM attempts a WHERE a.attempt_id=NEW.qa_retest_attempt_id AND a.node_task_id=NEW.qa_retest_node_task_id))
BEGIN SELECT RAISE(ABORT,'rework attempts must belong to their corresponding execution and QA retest node tasks'); END;

CREATE TRIGGER IF NOT EXISTS trg_handoff_scope_insert
BEFORE INSERT ON handoffs
WHEN NEW.source_node_task_id=NEW.target_node_task_id OR NOT EXISTS (
 SELECT 1 FROM node_tasks s JOIN node_tasks t ON t.node_task_id=NEW.target_node_task_id
 WHERE s.node_task_id=NEW.source_node_task_id AND s.workflow_run_id=t.workflow_run_id
)
BEGIN SELECT RAISE(ABORT,'handoff source and target must be distinct tasks in the same workflow run'); END;
CREATE TRIGGER IF NOT EXISTS trg_handoff_scope_update
BEFORE UPDATE OF source_node_task_id,target_node_task_id ON handoffs
WHEN NEW.source_node_task_id=NEW.target_node_task_id OR NOT EXISTS (
 SELECT 1 FROM node_tasks s JOIN node_tasks t ON t.node_task_id=NEW.target_node_task_id
 WHERE s.node_task_id=NEW.source_node_task_id AND s.workflow_run_id=t.workflow_run_id
)
BEGIN SELECT RAISE(ABORT,'handoff source and target must be distinct tasks in the same workflow run'); END;

CREATE TRIGGER IF NOT EXISTS trg_task_artifact_project_scope_insert
BEFORE INSERT ON task_artifacts
WHEN NOT EXISTS (
 SELECT 1 FROM node_tasks n JOIN workflow_runs r ON r.workflow_run_id=n.workflow_run_id
 JOIN work_items w ON w.work_item_id=r.work_item_id JOIN artifacts a ON a.artifact_id=NEW.artifact_id
 WHERE n.node_task_id=NEW.node_task_id AND a.project_id=w.project_id
)
BEGIN SELECT RAISE(ABORT,'task artifact must belong to the same project as its node task'); END;
CREATE TRIGGER IF NOT EXISTS trg_task_artifact_project_scope_update
BEFORE UPDATE OF node_task_id,artifact_id ON task_artifacts
WHEN NOT EXISTS (
 SELECT 1 FROM node_tasks n JOIN workflow_runs r ON r.workflow_run_id=n.workflow_run_id
 JOIN work_items w ON w.work_item_id=r.work_item_id JOIN artifacts a ON a.artifact_id=NEW.artifact_id
 WHERE n.node_task_id=NEW.node_task_id AND a.project_id=w.project_id
)
BEGIN SELECT RAISE(ABORT,'task artifact must belong to the same project as its node task'); END;


CREATE TRIGGER IF NOT EXISTS trg_team_member_role_subset_insert
BEFORE INSERT ON team_member_role_qualifications
WHEN NOT EXISTS (
 SELECT 1 FROM team_version_members tm JOIN role_versions rv ON rv.role_version_id=NEW.role_version_id
 JOIN employee_role_qualifications eq ON eq.employee_id=tm.employee_id AND eq.role_id=rv.role_id
 WHERE tm.team_member_id=NEW.team_member_id
)
BEGIN SELECT RAISE(ABORT,'team member role qualification must be included in employee global role qualification'); END;
CREATE TRIGGER IF NOT EXISTS trg_team_member_role_subset_update
BEFORE UPDATE OF team_member_id,role_version_id ON team_member_role_qualifications
WHEN NOT EXISTS (
 SELECT 1 FROM team_version_members tm JOIN role_versions rv ON rv.role_version_id=NEW.role_version_id
 JOIN employee_role_qualifications eq ON eq.employee_id=tm.employee_id AND eq.role_id=rv.role_id
 WHERE tm.team_member_id=NEW.team_member_id
)
BEGIN SELECT RAISE(ABORT,'team member role qualification must be included in employee global role qualification'); END;

CREATE TRIGGER IF NOT EXISTS trg_development_task_claim_scope_insert
BEFORE INSERT ON development_task_claims
WHEN NEW.team_member_id IS NULL OR NOT EXISTS (
 SELECT 1 FROM development_tasks d JOIN development_task_revisions dr ON dr.development_task_revision_id=NEW.development_task_revision_id
 JOIN development_iteration_revisions ir ON ir.iteration_revision_id=dr.iteration_revision_id
 JOIN work_item_revisions wr ON wr.work_item_revision_id=dr.work_item_revision_id
 JOIN team_version_members tm ON tm.team_member_id=NEW.team_member_id AND tm.team_version_id=wr.team_version_id
 WHERE d.development_task_id=NEW.development_task_id AND dr.development_task_id=d.development_task_id
 AND d.work_item_id=wr.work_item_id AND d.work_item_revision_id=wr.work_item_revision_id
 AND tm.employee_id=NEW.employee_id AND tm.enabled=1
 AND ir.iteration_id=dr.iteration_id AND ir.work_item_revision_id=dr.work_item_revision_id
 AND (dr.required_role_version_id IS NULL OR EXISTS (
   SELECT 1 FROM team_member_role_qualifications q WHERE q.team_member_id=tm.team_member_id AND q.role_version_id=dr.required_role_version_id
 ))
)
BEGIN SELECT RAISE(ABORT,'development task claim must use a qualified enabled member from the task team snapshot'); END;
CREATE TRIGGER IF NOT EXISTS trg_development_task_claim_scope_update
BEFORE UPDATE OF development_task_id,development_task_revision_id,employee_id,team_member_id ON development_task_claims
WHEN NEW.team_member_id IS NULL OR NOT EXISTS (
 SELECT 1 FROM development_tasks d JOIN development_task_revisions dr ON dr.development_task_revision_id=NEW.development_task_revision_id
 JOIN development_iteration_revisions ir ON ir.iteration_revision_id=dr.iteration_revision_id
 JOIN work_item_revisions wr ON wr.work_item_revision_id=dr.work_item_revision_id
 JOIN team_version_members tm ON tm.team_member_id=NEW.team_member_id AND tm.team_version_id=wr.team_version_id
 WHERE d.development_task_id=NEW.development_task_id AND dr.development_task_id=d.development_task_id
 AND d.work_item_id=wr.work_item_id AND d.work_item_revision_id=wr.work_item_revision_id
 AND tm.employee_id=NEW.employee_id AND tm.enabled=1
 AND ir.iteration_id=dr.iteration_id AND ir.work_item_revision_id=dr.work_item_revision_id
 AND (dr.required_role_version_id IS NULL OR EXISTS (
   SELECT 1 FROM team_member_role_qualifications q WHERE q.team_member_id=tm.team_member_id AND q.role_version_id=dr.required_role_version_id
 ))
)
BEGIN SELECT RAISE(ABORT,'development task claim must use a qualified enabled member from the task team snapshot'); END;

CREATE TRIGGER IF NOT EXISTS trg_node_task_current_refs_insert
BEFORE INSERT ON node_tasks
WHEN (NEW.current_assignment_id IS NOT NULL AND NOT EXISTS (SELECT 1 FROM task_assignments a WHERE a.assignment_id=NEW.current_assignment_id AND a.node_task_id=NEW.node_task_id))
 OR (NEW.current_attempt_id IS NOT NULL AND NOT EXISTS (SELECT 1 FROM attempts a WHERE a.attempt_id=NEW.current_attempt_id AND a.node_task_id=NEW.node_task_id))
BEGIN SELECT RAISE(ABORT,'node task current assignment/attempt references must belong to the same node task'); END;
CREATE TRIGGER IF NOT EXISTS trg_node_task_current_refs_update
BEFORE UPDATE OF current_assignment_id,current_attempt_id ON node_tasks
WHEN (NEW.current_assignment_id IS NOT NULL AND NOT EXISTS (SELECT 1 FROM task_assignments a WHERE a.assignment_id=NEW.current_assignment_id AND a.node_task_id=NEW.node_task_id))
 OR (NEW.current_attempt_id IS NOT NULL AND NOT EXISTS (SELECT 1 FROM attempts a WHERE a.attempt_id=NEW.current_attempt_id AND a.node_task_id=NEW.node_task_id))
BEGIN SELECT RAISE(ABORT,'node task current assignment/attempt references must belong to the same node task'); END;

CREATE TRIGGER IF NOT EXISTS trg_rework_close_commit_match
BEFORE UPDATE OF state,qa_retest_commit_hash,fix_commit_hash,fix_attempt_id,qa_retest_attempt_id ON rework_cycles
WHEN NEW.state='closed' AND NOT (NEW.fix_attempt_id IS NOT NULL AND NEW.qa_retest_attempt_id IS NOT NULL AND NEW.fix_commit_hash IS NOT NULL AND NEW.qa_retest_commit_hash=NEW.fix_commit_hash)
BEGIN SELECT RAISE(ABORT,'rework cycle can close only after QA retest on the fix commit'); END;


