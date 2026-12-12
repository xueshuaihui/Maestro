-- Upgrade existing Maestro V1.1.0 database to V1.2.0 schema semantics.
-- Run with foreign_keys=ON; backup the database before applying. This migration is intentionally one-shot.
PRAGMA foreign_keys = ON;
BEGIN IMMEDIATE;

-- Add revision snapshot references and complete mutable fields. Existing revisions are backfilled from current projections.
ALTER TABLE development_iteration_revisions ADD COLUMN work_item_revision_id TEXT REFERENCES work_item_revisions(work_item_revision_id);
UPDATE development_iteration_revisions
SET work_item_revision_id = (SELECT i.work_item_revision_id FROM development_iterations i WHERE i.iteration_id = development_iteration_revisions.iteration_id)
WHERE work_item_revision_id IS NULL;
INSERT INTO development_iteration_revisions(iteration_revision_id,iteration_id,work_item_revision_id,revision_no,name,goal,scope_json,exit_criteria_json,start_at,end_at,status,created_at)
SELECT lower(hex(randomblob(16))),i.iteration_id,i.work_item_revision_id,i.current_revision_no,i.name,i.goal,i.scope_json,i.exit_criteria_json,i.start_at,i.end_at,i.status,i.updated_at
FROM development_iterations i
WHERE NOT EXISTS (SELECT 1 FROM development_iteration_revisions r WHERE r.iteration_id=i.iteration_id AND r.revision_no=i.current_revision_no);
-- SQLite composite foreign keys require an explicit UNIQUE parent key on the exact column tuple.
CREATE UNIQUE INDEX IF NOT EXISTS uq_iteration_revision_id_workitem ON development_iteration_revisions(iteration_revision_id,work_item_revision_id);
CREATE UNIQUE INDEX IF NOT EXISTS uq_iteration_revision_id_iteration_workitem ON development_iteration_revisions(iteration_revision_id,iteration_id,work_item_revision_id);

ALTER TABLE development_task_revisions ADD COLUMN work_item_revision_id TEXT REFERENCES work_item_revisions(work_item_revision_id);
ALTER TABLE development_task_revisions ADD COLUMN iteration_revision_id TEXT REFERENCES development_iteration_revisions(iteration_revision_id);
ALTER TABLE development_task_revisions ADD COLUMN title TEXT NOT NULL DEFAULT '';
ALTER TABLE development_task_revisions ADD COLUMN task_type TEXT NOT NULL DEFAULT 'implementation';
ALTER TABLE development_task_revisions ADD COLUMN priority TEXT NOT NULL DEFAULT 'normal';
ALTER TABLE development_task_revisions ADD COLUMN input_artifacts_json TEXT NOT NULL DEFAULT '[]';
UPDATE development_task_revisions
SET work_item_revision_id = (SELECT d.work_item_revision_id FROM development_tasks d WHERE d.development_task_id = development_task_revisions.development_task_id),
    iteration_revision_id = (SELECT r.iteration_revision_id FROM development_iteration_revisions r WHERE r.iteration_id = development_task_revisions.iteration_id ORDER BY r.revision_no DESC LIMIT 1),
    title = (SELECT d.title FROM development_tasks d WHERE d.development_task_id = development_task_revisions.development_task_id),
    task_type = (SELECT d.task_type FROM development_tasks d WHERE d.development_task_id = development_task_revisions.development_task_id),
    priority = (SELECT d.priority FROM development_tasks d WHERE d.development_task_id = development_task_revisions.development_task_id),
    input_artifacts_json = '[]'
WHERE work_item_revision_id IS NULL OR iteration_revision_id IS NULL OR title = '';
INSERT INTO development_task_revisions(development_task_revision_id,development_task_id,revision_no,iteration_id,description,scope_json,non_goals_json,acceptance_criteria_json,required_role_version_id,estimate_points,created_at,work_item_revision_id,iteration_revision_id,title,task_type,priority,input_artifacts_json)
SELECT lower(hex(randomblob(16))),d.development_task_id,d.current_revision_no,d.iteration_id,d.description,d.scope_json,d.non_goals_json,d.acceptance_criteria_json,d.required_role_version_id,d.estimate_points,d.updated_at,d.work_item_revision_id,
       (SELECT r.iteration_revision_id FROM development_iteration_revisions r WHERE r.iteration_id=d.iteration_id ORDER BY r.revision_no DESC LIMIT 1),d.title,d.task_type,d.priority,'[]'
FROM development_tasks d
WHERE NOT EXISTS (SELECT 1 FROM development_task_revisions r WHERE r.development_task_id=d.development_task_id AND r.revision_no=d.current_revision_no);
CREATE UNIQUE INDEX IF NOT EXISTS uq_dev_task_revision_id_task ON development_task_revisions(development_task_revision_id,development_task_id);
CREATE UNIQUE INDEX IF NOT EXISTS uq_dev_task_revision_id_workitem ON development_task_revisions(development_task_revision_id,work_item_revision_id);

-- Convert mutable dependency edges to immutable revision-to-revision edges.
CREATE TABLE development_iteration_revision_dependencies (
  iteration_revision_id TEXT NOT NULL,
  depends_on_iteration_revision_id TEXT NOT NULL,
  work_item_revision_id TEXT NOT NULL REFERENCES work_item_revisions(work_item_revision_id),
  created_at TEXT NOT NULL,
  PRIMARY KEY(iteration_revision_id,depends_on_iteration_revision_id),
  FOREIGN KEY(iteration_revision_id,work_item_revision_id) REFERENCES development_iteration_revisions(iteration_revision_id,work_item_revision_id),
  FOREIGN KEY(depends_on_iteration_revision_id,work_item_revision_id) REFERENCES development_iteration_revisions(iteration_revision_id,work_item_revision_id),
  CHECK(iteration_revision_id <> depends_on_iteration_revision_id)
);
INSERT INTO development_iteration_revision_dependencies(iteration_revision_id,depends_on_iteration_revision_id,work_item_revision_id,created_at)
SELECT a.iteration_revision_id,b.iteration_revision_id,a.work_item_revision_id,d.created_at
FROM development_iteration_dependencies d
JOIN development_iteration_revisions a ON a.iteration_id=d.iteration_id AND a.revision_no=(SELECT MAX(x.revision_no) FROM development_iteration_revisions x WHERE x.iteration_id=d.iteration_id)
JOIN development_iteration_revisions b ON b.iteration_id=d.depends_on_iteration_id AND b.revision_no=(SELECT MAX(y.revision_no) FROM development_iteration_revisions y WHERE y.iteration_id=d.depends_on_iteration_id);
CREATE INDEX idx_iteration_revision_dependencies_reverse ON development_iteration_revision_dependencies(depends_on_iteration_revision_id);
DROP TABLE development_iteration_dependencies;

CREATE TABLE development_task_revision_dependencies (
  development_task_revision_id TEXT NOT NULL,
  depends_on_task_revision_id TEXT NOT NULL,
  work_item_revision_id TEXT NOT NULL REFERENCES work_item_revisions(work_item_revision_id),
  dependency_type TEXT NOT NULL DEFAULT 'finish_to_start' CHECK(dependency_type IN ('finish_to_start','artifact_required')) ,
  created_at TEXT NOT NULL,
  PRIMARY KEY(development_task_revision_id,depends_on_task_revision_id),
  FOREIGN KEY(development_task_revision_id,work_item_revision_id) REFERENCES development_task_revisions(development_task_revision_id,work_item_revision_id),
  FOREIGN KEY(depends_on_task_revision_id,work_item_revision_id) REFERENCES development_task_revisions(development_task_revision_id,work_item_revision_id),
  CHECK(development_task_revision_id <> depends_on_task_revision_id)
);
INSERT INTO development_task_revision_dependencies(development_task_revision_id,depends_on_task_revision_id,work_item_revision_id,dependency_type,created_at)
SELECT a.development_task_revision_id,b.development_task_revision_id,a.work_item_revision_id,d.dependency_type,d.created_at
FROM development_task_dependencies d
JOIN development_task_revisions a ON a.development_task_id=d.development_task_id AND a.revision_no=(SELECT MAX(x.revision_no) FROM development_task_revisions x WHERE x.development_task_id=d.development_task_id)
JOIN development_task_revisions b ON b.development_task_id=d.depends_on_task_id AND b.revision_no=(SELECT MAX(y.revision_no) FROM development_task_revisions y WHERE y.development_task_id=d.depends_on_task_id);
CREATE INDEX idx_dev_task_revision_dependencies_reverse ON development_task_revision_dependencies(depends_on_task_revision_id);
DROP TABLE development_task_dependencies;

ALTER TABLE development_task_claims ADD COLUMN development_task_revision_id TEXT REFERENCES development_task_revisions(development_task_revision_id);
UPDATE development_task_claims SET development_task_revision_id=(SELECT r.development_task_revision_id FROM development_task_revisions r WHERE r.development_task_id=development_task_claims.development_task_id ORDER BY r.revision_no DESC LIMIT 1) WHERE development_task_revision_id IS NULL;
ALTER TABLE node_tasks ADD COLUMN development_task_revision_id TEXT REFERENCES development_task_revisions(development_task_revision_id);
UPDATE node_tasks SET development_task_revision_id=(SELECT r.development_task_revision_id FROM development_task_revisions r WHERE r.development_task_id=node_tasks.development_task_id ORDER BY r.revision_no DESC LIMIT 1) WHERE task_kind='development_task' AND development_task_revision_id IS NULL;
CREATE TRIGGER trg_dev_claim_revision_required BEFORE INSERT ON development_task_claims WHEN NEW.development_task_revision_id IS NULL BEGIN SELECT RAISE(ABORT,'claim must bind an immutable development task revision'); END;
CREATE TRIGGER trg_dev_node_revision_required BEFORE INSERT ON node_tasks WHEN NEW.task_kind='development_task' AND NEW.development_task_revision_id IS NULL BEGIN SELECT RAISE(ABORT,'development task node must bind an immutable revision'); END;
-- The altered V1.1 tables cannot gain composite foreign keys without a table rebuild; enforce the same identity match with triggers.
CREATE TRIGGER trg_dev_claim_revision_matches_insert BEFORE INSERT ON development_task_claims
WHEN NOT EXISTS (SELECT 1 FROM development_task_revisions r WHERE r.development_task_revision_id=NEW.development_task_revision_id AND r.development_task_id=NEW.development_task_id)
BEGIN SELECT RAISE(ABORT,'claim task revision does not belong to development_task_id'); END;
CREATE TRIGGER trg_dev_claim_revision_matches_update BEFORE UPDATE OF development_task_revision_id,development_task_id ON development_task_claims
WHEN NOT EXISTS (SELECT 1 FROM development_task_revisions r WHERE r.development_task_revision_id=NEW.development_task_revision_id AND r.development_task_id=NEW.development_task_id)
BEGIN SELECT RAISE(ABORT,'claim task revision does not belong to development_task_id'); END;
CREATE TRIGGER trg_dev_node_revision_matches_insert BEFORE INSERT ON node_tasks
WHEN NEW.task_kind='development_task' AND NOT EXISTS (SELECT 1 FROM development_task_revisions r WHERE r.development_task_revision_id=NEW.development_task_revision_id AND r.development_task_id=NEW.development_task_id)
BEGIN SELECT RAISE(ABORT,'node task revision does not belong to development_task_id'); END;
CREATE TRIGGER trg_dev_node_revision_matches_update BEFORE UPDATE OF development_task_revision_id,development_task_id,task_kind ON node_tasks
WHEN NEW.task_kind='development_task' AND NOT EXISTS (SELECT 1 FROM development_task_revisions r WHERE r.development_task_revision_id=NEW.development_task_revision_id AND r.development_task_id=NEW.development_task_id)
BEGIN SELECT RAISE(ABORT,'node task revision does not belong to development_task_id'); END;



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


-- Enforce V1.0 single foreground write lease per Employee. Older placeholder values are normalized because V1.0 has no parallel-session isolation model.
UPDATE employee_profiles SET concurrency_limit=1 WHERE concurrency_limit<>1;
CREATE TRIGGER trg_employee_concurrency_insert BEFORE INSERT ON employee_profiles WHEN NEW.concurrency_limit <> 1 BEGIN SELECT RAISE(ABORT,'V1.0 employee concurrency_limit must equal 1'); END;
CREATE TRIGGER trg_employee_concurrency_update BEFORE UPDATE OF concurrency_limit ON employee_profiles WHEN NEW.concurrency_limit <> 1 BEGIN SELECT RAISE(ABORT,'V1.0 employee concurrency_limit must equal 1'); END;

-- Add composite node-key references to workflow edges by rebuilding the table.
CREATE TABLE workflow_edges_v12 (
  edge_id TEXT PRIMARY KEY,
  workflow_version_id TEXT NOT NULL REFERENCES workflow_versions(workflow_version_id) ON DELETE CASCADE,
  from_node_key TEXT NOT NULL,
  to_node_key TEXT NOT NULL,
  condition_json TEXT NOT NULL DEFAULT '{}',
  dependency_mode TEXT NOT NULL DEFAULT 'all' CHECK(dependency_mode IN ('all','any')) ,
  UNIQUE(workflow_version_id,from_node_key,to_node_key),
  FOREIGN KEY(workflow_version_id,from_node_key) REFERENCES workflow_nodes(workflow_version_id,node_key),
  FOREIGN KEY(workflow_version_id,to_node_key) REFERENCES workflow_nodes(workflow_version_id,node_key),
  CHECK(from_node_key <> to_node_key)
);
INSERT INTO workflow_edges_v12 SELECT * FROM workflow_edges;
DROP TABLE workflow_edges;
ALTER TABLE workflow_edges_v12 RENAME TO workflow_edges;

-- Preserve Attempt-level artifact provenance with a surrogate mapping key.
CREATE TABLE task_artifacts_v12 (
  task_artifact_id TEXT PRIMARY KEY,
  node_task_id TEXT NOT NULL REFERENCES node_tasks(node_task_id),
  attempt_id TEXT REFERENCES attempts(attempt_id),
  artifact_id TEXT NOT NULL REFERENCES artifacts(artifact_id),
  direction TEXT NOT NULL CHECK(direction IN ('input','output','evidence')) ,
  created_at TEXT NOT NULL
);
INSERT INTO task_artifacts_v12(task_artifact_id,node_task_id,attempt_id,artifact_id,direction,created_at)
SELECT lower(hex(randomblob(16))),node_task_id,attempt_id,artifact_id,direction,created_at FROM task_artifacts;
DROP TABLE task_artifacts;
ALTER TABLE task_artifacts_v12 RENAME TO task_artifacts;
CREATE UNIQUE INDEX idx_task_artifact_attempt_unique ON task_artifacts(node_task_id,attempt_id,artifact_id,direction) WHERE attempt_id IS NOT NULL;
CREATE UNIQUE INDEX idx_task_artifact_unscoped_unique ON task_artifacts(node_task_id,artifact_id,direction) WHERE attempt_id IS NULL;
-- Recreate guards after rebuilding task_artifacts; triggers on the old table are dropped with it.
CREATE TRIGGER trg_task_artifact_attempt_scope_insert
BEFORE INSERT ON task_artifacts
WHEN NEW.attempt_id IS NOT NULL AND NOT EXISTS (SELECT 1 FROM attempts a WHERE a.attempt_id=NEW.attempt_id AND a.node_task_id=NEW.node_task_id)
BEGIN SELECT RAISE(ABORT,'task artifact attempt must belong to the same node task'); END;
CREATE TRIGGER trg_task_artifact_attempt_scope_update
BEFORE UPDATE OF attempt_id,node_task_id ON task_artifacts
WHEN NEW.attempt_id IS NOT NULL AND NOT EXISTS (SELECT 1 FROM attempts a WHERE a.attempt_id=NEW.attempt_id AND a.node_task_id=NEW.node_task_id)
BEGIN SELECT RAISE(ABORT,'task artifact attempt must belong to the same node task'); END;

-- Persisted notification inbox and category preferences.
CREATE TABLE notifications (
  notification_id TEXT PRIMARY KEY, event_id TEXT NOT NULL REFERENCES events(event_id), dedupe_key TEXT NOT NULL UNIQUE,
  category TEXT NOT NULL CHECK(category IN ('approval','permission','execution_failure','dispatch_unknown','rework_escalated','human_waiting','acceptance','system')),
  severity TEXT NOT NULL CHECK(severity IN ('info','attention','warning','critical')), aggregate_type TEXT NOT NULL, aggregate_id TEXT NOT NULL,
  project_id TEXT REFERENCES projects(project_id), work_item_id TEXT REFERENCES work_items(work_item_id), title TEXT NOT NULL, body TEXT NOT NULL DEFAULT '',
  action_route TEXT, action_payload_json TEXT NOT NULL DEFAULT '{}', created_at TEXT NOT NULL, read_at TEXT, dismissed_at TEXT,
  os_delivery_state TEXT NOT NULL DEFAULT 'pending' CHECK(os_delivery_state IN ('pending','sent','permission_denied','unsupported','failed','not_requested')),
  os_delivery_attempts INTEGER NOT NULL DEFAULT 0 CHECK(os_delivery_attempts >= 0)
);
CREATE INDEX idx_notifications_inbox ON notifications(dismissed_at,read_at,created_at DESC);
CREATE INDEX idx_notifications_project ON notifications(project_id,created_at DESC);
CREATE TABLE notification_preferences (
  category TEXT PRIMARY KEY CHECK(category IN ('approval','permission','execution_failure','dispatch_unknown','rework_escalated','human_waiting','acceptance','system')),
  in_app_enabled INTEGER NOT NULL DEFAULT 1 CHECK(in_app_enabled IN (0,1)), os_enabled INTEGER NOT NULL DEFAULT 1 CHECK(os_enabled IN (0,1)),
  quiet_hours_json TEXT NOT NULL DEFAULT '{}', updated_at TEXT NOT NULL, version INTEGER NOT NULL DEFAULT 1
);
INSERT OR IGNORE INTO notification_preferences(category,in_app_enabled,os_enabled,quiet_hours_json,updated_at,version)
SELECT category,1,CASE WHEN category IN ('approval','permission','dispatch_unknown','rework_escalated') THEN 1 ELSE 0 END,'{}',strftime('%Y-%m-%dT%H:%M:%fZ','now'),1
FROM (SELECT 'approval' AS category UNION ALL SELECT 'permission' UNION ALL SELECT 'execution_failure' UNION ALL SELECT 'dispatch_unknown' UNION ALL SELECT 'rework_escalated' UNION ALL SELECT 'human_waiting' UNION ALL SELECT 'acceptance' UNION ALL SELECT 'system');
CREATE UNIQUE INDEX idx_assignment_one_live_per_node_task ON task_assignments(node_task_id) WHERE state IN ('prepared','preflight_passed','locked','dispatched','dispatch_unknown','interrupted');
CREATE UNIQUE INDEX idx_host_binding_one_active_per_cli ON host_session_bindings(employee_session_id,cli_fingerprint,adapter_id) WHERE state='active';
CREATE UNIQUE INDEX idx_rework_one_active_cycle_per_defect ON rework_cycles(defect_id) WHERE state IN ('opened','assigned','fixing','fix_review','qa_pending','retesting','reopened','escalated');
CREATE TRIGGER trg_rework_close_commit_match BEFORE UPDATE OF state,qa_retest_commit_hash,fix_commit_hash,fix_attempt_id,qa_retest_attempt_id ON rework_cycles
WHEN NEW.state='closed' AND NOT (NEW.fix_attempt_id IS NOT NULL AND NEW.qa_retest_attempt_id IS NOT NULL AND NEW.fix_commit_hash IS NOT NULL AND NEW.qa_retest_commit_hash=NEW.fix_commit_hash)
BEGIN SELECT RAISE(ABORT,'rework cycle can close only after QA retest on the fix commit'); END;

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

UPDATE schema_meta SET value='1.2.0' WHERE key='schema_version';
COMMIT;
