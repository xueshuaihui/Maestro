-- V1.4.0: ACP execution journal, governed project artifacts, issues, decisions, knowledge and context packs.
PRAGMA foreign_keys = ON;
BEGIN IMMEDIATE;

CREATE TABLE IF NOT EXISTS execution_streams (
  stream_id TEXT PRIMARY KEY,
  project_id TEXT NOT NULL REFERENCES projects(project_id),
  stream_type TEXT NOT NULL CHECK(stream_type IN ('attempt','workflow_run','project_activity','employee_session')),
  stream_key TEXT NOT NULL UNIQUE,
  work_item_id TEXT REFERENCES work_items(work_item_id),
  workflow_run_id TEXT REFERENCES workflow_runs(workflow_run_id),
  node_task_id TEXT REFERENCES node_tasks(node_task_id),
  role_version_id TEXT REFERENCES role_versions(role_version_id),
  employee_id TEXT REFERENCES employee_profiles(employee_id),
  employee_session_id TEXT REFERENCES employee_sessions(employee_session_id),
  assignment_id TEXT REFERENCES task_assignments(assignment_id),
  attempt_id TEXT REFERENCES attempts(attempt_id),
  role_snapshot_json TEXT NOT NULL DEFAULT '{}',
  employee_snapshot_json TEXT NOT NULL DEFAULT '{}',
  runtime_snapshot_json TEXT NOT NULL DEFAULT '{}',
  next_seq INTEGER NOT NULL DEFAULT 1 CHECK(next_seq >= 1),
  integrity_state TEXT NOT NULL DEFAULT 'valid' CHECK(integrity_state IN ('valid','warning','invalid')),
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_execution_stream_project ON execution_streams(project_id,created_at DESC);
CREATE INDEX IF NOT EXISTS idx_execution_stream_attempt ON execution_streams(attempt_id);

CREATE TABLE IF NOT EXISTS execution_log_records (
  record_id TEXT PRIMARY KEY,
  stream_id TEXT NOT NULL REFERENCES execution_streams(stream_id),
  seq INTEGER NOT NULL CHECK(seq >= 1),
  schema_version INTEGER NOT NULL DEFAULT 1,
  event_type TEXT NOT NULL,
  project_id TEXT NOT NULL REFERENCES projects(project_id),
  work_item_id TEXT REFERENCES work_items(work_item_id),
  workflow_run_id TEXT REFERENCES workflow_runs(workflow_run_id),
  node_task_id TEXT REFERENCES node_tasks(node_task_id),
  role_version_id TEXT REFERENCES role_versions(role_version_id),
  employee_id TEXT REFERENCES employee_profiles(employee_id),
  employee_session_id TEXT REFERENCES employee_sessions(employee_session_id),
  assignment_id TEXT REFERENCES task_assignments(assignment_id),
  attempt_id TEXT REFERENCES attempts(attempt_id),
  binding_id TEXT REFERENCES host_session_bindings(binding_id),
  source TEXT NOT NULL,
  source_event_id TEXT,
  correlation_id TEXT,
  causation_id TEXT,
  visibility TEXT NOT NULL CHECK(visibility IN ('private_employee','assignment','work_item','project','system_admin')),
  occurred_at TEXT,
  recorded_at TEXT NOT NULL,
  summary TEXT NOT NULL DEFAULT '',
  payload_json TEXT NOT NULL DEFAULT '{}',
  artifact_refs_json TEXT NOT NULL DEFAULT '[]',
  redaction_state TEXT NOT NULL DEFAULT 'not_required' CHECK(redaction_state IN ('not_required','clean','redacted','quarantined')),
  content_hash TEXT NOT NULL,
  previous_hash TEXT CHECK(previous_hash IS NULL OR (length(previous_hash)=71 AND substr(previous_hash,1,7)='sha256:')),
  CHECK(length(content_hash)=71 AND substr(content_hash,1,7)='sha256:'),
  UNIQUE(stream_id,seq),
  UNIQUE(stream_id,source_event_id)
);
CREATE INDEX IF NOT EXISTS idx_execution_log_work_item ON execution_log_records(work_item_id,recorded_at DESC);
CREATE INDEX IF NOT EXISTS idx_execution_log_employee ON execution_log_records(employee_id,recorded_at DESC);
CREATE INDEX IF NOT EXISTS idx_execution_log_attempt ON execution_log_records(attempt_id,seq);
CREATE INDEX IF NOT EXISTS idx_execution_log_type ON execution_log_records(event_type,recorded_at DESC);

CREATE TABLE IF NOT EXISTS project_artifact_governance (
  artifact_id TEXT PRIMARY KEY REFERENCES artifacts(artifact_id),
  lifecycle_state TEXT NOT NULL DEFAULT 'draft' CHECK(lifecycle_state IN ('draft','submitted','in_review','approved','rejected','superseded','archived')),
  source_work_item_id TEXT REFERENCES work_items(work_item_id),
  source_workflow_run_id TEXT REFERENCES workflow_runs(workflow_run_id),
  source_node_task_id TEXT REFERENCES node_tasks(node_task_id),
  source_attempt_id TEXT REFERENCES attempts(attempt_id),
  created_by_employee_id TEXT REFERENCES employee_profiles(employee_id),
  reviewer_employee_id TEXT REFERENCES employee_profiles(employee_id),
  reviewed_at TEXT,
  review_note TEXT,
  supersedes_artifact_id TEXT REFERENCES artifacts(artifact_id),
  retention_class TEXT NOT NULL DEFAULT 'project_asset' CHECK(retention_class IN ('execution_temp','diagnostic','project_asset','audit')),
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  CHECK(lifecycle_state NOT IN ('approved','rejected') OR (reviewer_employee_id IS NOT NULL AND reviewed_at IS NOT NULL))
);
CREATE TABLE IF NOT EXISTS project_artifact_links (
  link_id TEXT PRIMARY KEY,
  project_id TEXT NOT NULL REFERENCES projects(project_id),
  source_artifact_id TEXT NOT NULL REFERENCES artifacts(artifact_id),
  target_artifact_id TEXT NOT NULL REFERENCES artifacts(artifact_id),
  relation_type TEXT NOT NULL CHECK(relation_type IN ('derived_from','supports','supersedes','implements','tests','documents','references')),
  created_at TEXT NOT NULL,
  UNIQUE(source_artifact_id,target_artifact_id,relation_type),
  CHECK(source_artifact_id <> target_artifact_id)
);
CREATE INDEX IF NOT EXISTS idx_project_artifact_links_source ON project_artifact_links(source_artifact_id);
CREATE INDEX IF NOT EXISTS idx_project_artifact_links_target ON project_artifact_links(target_artifact_id);

CREATE TABLE IF NOT EXISTS project_issues (
  issue_id TEXT PRIMARY KEY,
  project_id TEXT NOT NULL REFERENCES projects(project_id),
  work_item_id TEXT REFERENCES work_items(work_item_id),
  node_task_id TEXT REFERENCES node_tasks(node_task_id),
  attempt_id TEXT REFERENCES attempts(attempt_id),
  issue_type TEXT NOT NULL CHECK(issue_type IN ('requirement_question','architecture_risk','implementation_blocker','dependency','technical_debt','security','operational')),
  title TEXT NOT NULL,
  description TEXT NOT NULL,
  severity TEXT NOT NULL CHECK(severity IN ('critical','high','medium','low','info')),
  state TEXT NOT NULL DEFAULT 'open' CHECK(state IN ('open','triaged','in_progress','blocked','resolved','verified','closed','accepted_risk','wont_fix','duplicate')),
  assignee_employee_id TEXT REFERENCES employee_profiles(employee_id),
  resolution TEXT,
  resolution_artifact_id TEXT REFERENCES artifacts(artifact_id),
  approval_employee_id TEXT REFERENCES employee_profiles(employee_id),
  approval_reason TEXT,
  review_due_at TEXT,
  duplicate_of_issue_id TEXT REFERENCES project_issues(issue_id),
  created_by TEXT NOT NULL,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  closed_at TEXT,
  CHECK(state NOT IN ('accepted_risk','wont_fix') OR (approval_employee_id IS NOT NULL AND approval_reason IS NOT NULL AND length(trim(approval_reason)) > 0)),
  CHECK(state <> 'duplicate' OR duplicate_of_issue_id IS NOT NULL)
);
CREATE INDEX IF NOT EXISTS idx_project_issues_project_state ON project_issues(project_id,state,severity);
CREATE INDEX IF NOT EXISTS idx_project_issues_work_item ON project_issues(work_item_id,state);

CREATE TABLE IF NOT EXISTS project_decisions (
  decision_id TEXT PRIMARY KEY,
  project_id TEXT NOT NULL REFERENCES projects(project_id),
  work_item_id TEXT REFERENCES work_items(work_item_id),
  decision_key TEXT NOT NULL,
  title TEXT NOT NULL,
  context TEXT NOT NULL,
  decision TEXT NOT NULL,
  alternatives_json TEXT NOT NULL DEFAULT '[]',
  consequences TEXT NOT NULL DEFAULT '',
  status TEXT NOT NULL DEFAULT 'proposed' CHECK(status IN ('proposed','accepted','rejected','superseded')),
  supersedes_decision_id TEXT REFERENCES project_decisions(decision_id),
  approved_by_employee_id TEXT REFERENCES employee_profiles(employee_id),
  approved_at TEXT,
  source_refs_json TEXT NOT NULL DEFAULT '[]',
  content_hash TEXT NOT NULL,
  created_by TEXT NOT NULL,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  UNIQUE(project_id,decision_key),
  CHECK(status <> 'accepted' OR (approved_by_employee_id IS NOT NULL AND approved_at IS NOT NULL))
);
CREATE INDEX IF NOT EXISTS idx_project_decisions_project_status ON project_decisions(project_id,status);

CREATE TABLE IF NOT EXISTS knowledge_entries (
  knowledge_entry_id TEXT PRIMARY KEY,
  project_id TEXT NOT NULL REFERENCES projects(project_id),
  knowledge_key TEXT NOT NULL,
  category TEXT NOT NULL CHECK(category IN ('architecture_pattern','implementation_pattern','tooling_guide','troubleshooting','domain_rule','testing_pattern','security_guidance','operational_runbook','retrospective_lesson')),
  title TEXT NOT NULL,
  applicability_json TEXT NOT NULL DEFAULT '{}',
  sensitivity TEXT NOT NULL DEFAULT 'project' CHECK(sensitivity IN ('public','project','restricted')),
  current_version_id TEXT,
  state TEXT NOT NULL DEFAULT 'active' CHECK(state IN ('active','deprecated','archived')),
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  UNIQUE(project_id,knowledge_key)
);
CREATE TABLE IF NOT EXISTS knowledge_versions (
  knowledge_version_id TEXT PRIMARY KEY,
  knowledge_entry_id TEXT NOT NULL REFERENCES knowledge_entries(knowledge_entry_id),
  version_no INTEGER NOT NULL CHECK(version_no >= 1),
  state TEXT NOT NULL DEFAULT 'candidate' CHECK(state IN ('candidate','in_review','approved','rejected','deprecated')),
  summary TEXT NOT NULL,
  body_artifact_id TEXT REFERENCES artifacts(artifact_id),
  evidence_refs_json TEXT NOT NULL DEFAULT '[]',
  limitations TEXT NOT NULL DEFAULT '',
  invalidation_conditions_json TEXT NOT NULL DEFAULT '[]',
  confidence REAL NOT NULL DEFAULT 0.5 CHECK(confidence >= 0 AND confidence <= 1),
  content_hash TEXT NOT NULL,
  created_by TEXT NOT NULL,
  reviewer_employee_id TEXT REFERENCES employee_profiles(employee_id),
  reviewed_at TEXT,
  created_at TEXT NOT NULL,
  UNIQUE(knowledge_entry_id,version_no),
  CHECK(state <> 'approved' OR (reviewer_employee_id IS NOT NULL AND reviewed_at IS NOT NULL))
);
CREATE INDEX IF NOT EXISTS idx_knowledge_versions_entry_state ON knowledge_versions(knowledge_entry_id,state,version_no DESC);

CREATE TABLE IF NOT EXISTS context_packs (
  context_pack_id TEXT PRIMARY KEY,
  project_id TEXT NOT NULL REFERENCES projects(project_id),
  work_item_id TEXT REFERENCES work_items(work_item_id),
  node_task_id TEXT REFERENCES node_tasks(node_task_id),
  assignment_id TEXT REFERENCES task_assignments(assignment_id),
  builder_version TEXT NOT NULL,
  token_budget INTEGER NOT NULL CHECK(token_budget > 0),
  estimated_tokens INTEGER NOT NULL DEFAULT 0 CHECK(estimated_tokens >= 0),
  items_json TEXT NOT NULL,
  truncation_report_json TEXT NOT NULL DEFAULT '[]',
  content_hash TEXT NOT NULL,
  created_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_context_packs_assignment ON context_packs(assignment_id,created_at DESC);

CREATE TABLE IF NOT EXISTS context_pack_items (
  context_pack_item_id TEXT PRIMARY KEY,
  context_pack_id TEXT NOT NULL REFERENCES context_packs(context_pack_id) ON DELETE CASCADE,
  ordinal INTEGER NOT NULL CHECK(ordinal >= 0),
  source_type TEXT NOT NULL CHECK(source_type IN ('artifact','decision','issue','knowledge','handoff','code_reference','policy')),
  source_id TEXT NOT NULL,
  source_version TEXT,
  source_hash TEXT NOT NULL,
  priority INTEGER NOT NULL,
  included INTEGER NOT NULL CHECK(included IN (0,1)),
  omission_reason TEXT,
  UNIQUE(context_pack_id,ordinal),
  UNIQUE(context_pack_id,source_type,source_id,source_version)
);


-- Append-only protection for the evidence and approved knowledge layers.
CREATE TRIGGER IF NOT EXISTS trg_execution_log_no_update BEFORE UPDATE ON execution_log_records
BEGIN SELECT RAISE(ABORT,'execution journal is append-only'); END;
CREATE TRIGGER IF NOT EXISTS trg_execution_log_no_delete BEFORE DELETE ON execution_log_records
BEGIN SELECT RAISE(ABORT,'execution journal is append-only'); END;
CREATE TRIGGER IF NOT EXISTS trg_decision_accepted_immutable BEFORE UPDATE ON project_decisions
WHEN OLD.status IN ('accepted','superseded') AND NOT (OLD.status='accepted' AND NEW.status='superseded' AND NEW.decision_id=OLD.decision_id AND NEW.project_id=OLD.project_id AND NEW.work_item_id IS OLD.work_item_id AND NEW.decision_key=OLD.decision_key AND NEW.title=OLD.title AND NEW.context=OLD.context AND NEW.decision=OLD.decision AND NEW.alternatives_json=OLD.alternatives_json AND NEW.consequences=OLD.consequences AND NEW.supersedes_decision_id IS OLD.supersedes_decision_id AND NEW.approved_by_employee_id=OLD.approved_by_employee_id AND NEW.approved_at=OLD.approved_at AND NEW.source_refs_json=OLD.source_refs_json AND NEW.content_hash=OLD.content_hash AND NEW.created_by=OLD.created_by AND NEW.created_at=OLD.created_at)
BEGIN SELECT RAISE(ABORT,'accepted decision content is immutable; only supersede status may change'); END;
CREATE TRIGGER IF NOT EXISTS trg_knowledge_approved_immutable BEFORE UPDATE ON knowledge_versions
WHEN OLD.state IN ('approved','deprecated') AND NOT (OLD.state='approved' AND NEW.state='deprecated' AND NEW.knowledge_version_id=OLD.knowledge_version_id AND NEW.knowledge_entry_id=OLD.knowledge_entry_id AND NEW.version_no=OLD.version_no AND NEW.summary=OLD.summary AND NEW.body_artifact_id IS OLD.body_artifact_id AND NEW.evidence_refs_json=OLD.evidence_refs_json AND NEW.limitations=OLD.limitations AND NEW.invalidation_conditions_json=OLD.invalidation_conditions_json AND NEW.confidence=OLD.confidence AND NEW.content_hash=OLD.content_hash AND NEW.created_by=OLD.created_by AND NEW.reviewer_employee_id=OLD.reviewer_employee_id AND NEW.reviewed_at=OLD.reviewed_at AND NEW.created_at=OLD.created_at)
BEGIN SELECT RAISE(ABORT,'approved knowledge content is immutable; only deprecate status may change'); END;
CREATE TRIGGER IF NOT EXISTS trg_knowledge_current_approved_insert BEFORE INSERT ON knowledge_entries
WHEN NEW.current_version_id IS NOT NULL AND NOT EXISTS (
 SELECT 1 FROM knowledge_versions v WHERE v.knowledge_version_id=NEW.current_version_id AND v.knowledge_entry_id=NEW.knowledge_entry_id AND v.state='approved'
)
BEGIN SELECT RAISE(ABORT,'current knowledge version must be approved and belong to entry'); END;
CREATE TRIGGER IF NOT EXISTS trg_knowledge_current_approved_update BEFORE UPDATE OF current_version_id ON knowledge_entries
WHEN NEW.current_version_id IS NOT NULL AND NOT EXISTS (
 SELECT 1 FROM knowledge_versions v WHERE v.knowledge_version_id=NEW.current_version_id AND v.knowledge_entry_id=NEW.knowledge_entry_id AND v.state='approved'
)
BEGIN SELECT RAISE(ABORT,'current knowledge version must be approved and belong to entry'); END;
CREATE TRIGGER IF NOT EXISTS trg_knowledge_current_pointer_update AFTER UPDATE OF state ON knowledge_versions
WHEN NEW.state <> 'approved' AND EXISTS (SELECT 1 FROM knowledge_entries e WHERE e.current_version_id=NEW.knowledge_version_id)
BEGIN SELECT RAISE(ABORT,'cannot unapprove current knowledge version; publish a replacement first'); END;
CREATE TRIGGER IF NOT EXISTS trg_knowledge_version_no_delete BEFORE DELETE ON knowledge_versions
BEGIN SELECT RAISE(ABORT,'knowledge version history cannot be deleted'); END;
CREATE TRIGGER IF NOT EXISTS trg_artifact_approved_immutable BEFORE UPDATE ON project_artifact_governance
WHEN OLD.lifecycle_state IN ('approved','superseded','archived') AND NOT (OLD.lifecycle_state='approved' AND NEW.lifecycle_state IN ('superseded','archived') AND NEW.artifact_id=OLD.artifact_id AND NEW.source_work_item_id IS OLD.source_work_item_id AND NEW.source_workflow_run_id IS OLD.source_workflow_run_id AND NEW.source_node_task_id IS OLD.source_node_task_id AND NEW.source_attempt_id IS OLD.source_attempt_id AND NEW.created_by_employee_id IS OLD.created_by_employee_id AND NEW.reviewer_employee_id=OLD.reviewer_employee_id AND NEW.reviewed_at=OLD.reviewed_at AND NEW.review_note IS OLD.review_note AND NEW.supersedes_artifact_id IS OLD.supersedes_artifact_id AND NEW.retention_class=OLD.retention_class AND NEW.created_at=OLD.created_at)
BEGIN SELECT RAISE(ABORT,'approved artifact content is immutable; only supersede/archive state may change'); END;
CREATE TRIGGER IF NOT EXISTS trg_artifact_governance_no_delete BEFORE DELETE ON project_artifact_governance
BEGIN SELECT RAISE(ABORT,'artifact governance history cannot be deleted'); END;
CREATE TRIGGER IF NOT EXISTS trg_issue_close_requires_resolution BEFORE UPDATE OF state ON project_issues
WHEN NEW.state IN ('resolved','verified','closed') AND (NEW.resolution IS NULL OR length(trim(NEW.resolution))=0)
BEGIN SELECT RAISE(ABORT,'issue resolution text is required'); END;


CREATE TRIGGER IF NOT EXISTS trg_execution_log_scope_insert
BEFORE INSERT ON execution_log_records
WHEN NOT EXISTS (
 SELECT 1 FROM execution_streams s WHERE s.stream_id=NEW.stream_id AND s.project_id=NEW.project_id
 AND (s.work_item_id IS NULL OR NEW.work_item_id=s.work_item_id)
 AND (s.workflow_run_id IS NULL OR NEW.workflow_run_id=s.workflow_run_id)
 AND (s.node_task_id IS NULL OR NEW.node_task_id=s.node_task_id)
 AND (s.employee_id IS NULL OR NEW.employee_id=s.employee_id)
 AND (s.employee_session_id IS NULL OR NEW.employee_session_id=s.employee_session_id)
 AND (s.assignment_id IS NULL OR NEW.assignment_id=s.assignment_id)
 AND (s.attempt_id IS NULL OR NEW.attempt_id=s.attempt_id)
)
BEGIN SELECT RAISE(ABORT,'execution log context must match its stream scope'); END;
CREATE TRIGGER IF NOT EXISTS trg_project_artifact_link_scope_insert
BEFORE INSERT ON project_artifact_links
WHEN NOT EXISTS (
 SELECT 1 FROM artifacts a JOIN artifacts b ON b.artifact_id=NEW.target_artifact_id
 WHERE a.artifact_id=NEW.source_artifact_id AND a.project_id=NEW.project_id AND b.project_id=NEW.project_id
)
BEGIN SELECT RAISE(ABORT,'artifact links cannot cross project boundary'); END;
CREATE TRIGGER IF NOT EXISTS trg_project_issue_work_item_scope_insert
BEFORE INSERT ON project_issues
WHEN NEW.work_item_id IS NOT NULL AND NOT EXISTS (
 SELECT 1 FROM work_items w WHERE w.work_item_id=NEW.work_item_id AND w.project_id=NEW.project_id
)
BEGIN SELECT RAISE(ABORT,'project issue work item must belong to same project'); END;
CREATE TRIGGER IF NOT EXISTS trg_project_decision_work_item_scope_insert
BEFORE INSERT ON project_decisions
WHEN NEW.work_item_id IS NOT NULL AND NOT EXISTS (
 SELECT 1 FROM work_items w WHERE w.work_item_id=NEW.work_item_id AND w.project_id=NEW.project_id
)
BEGIN SELECT RAISE(ABORT,'project decision work item must belong to same project'); END;
CREATE TRIGGER IF NOT EXISTS trg_context_pack_approved_sources_insert
BEFORE INSERT ON context_pack_items
WHEN NEW.included=1 AND (
 (NEW.source_type='knowledge' AND NOT EXISTS (SELECT 1 FROM knowledge_versions v JOIN knowledge_entries e ON e.knowledge_entry_id=v.knowledge_entry_id WHERE v.knowledge_version_id=NEW.source_version AND e.knowledge_entry_id=NEW.source_id AND v.state='approved' AND v.content_hash=NEW.source_hash))
 OR (NEW.source_type='decision' AND NOT EXISTS (SELECT 1 FROM project_decisions d WHERE d.decision_id=NEW.source_id AND d.status='accepted' AND d.content_hash=NEW.source_hash))
 OR (NEW.source_type='artifact' AND NOT EXISTS (SELECT 1 FROM artifacts a JOIN project_artifact_governance g ON g.artifact_id=a.artifact_id WHERE a.artifact_id=NEW.source_id AND g.lifecycle_state='approved' AND a.content_hash=NEW.source_hash))
)
BEGIN SELECT RAISE(ABORT,'context pack may include only approved sources with matching hash'); END;


CREATE TRIGGER IF NOT EXISTS trg_approved_artifact_content_immutable
BEFORE UPDATE OF artifact_type,name,uri,version_no,content_hash,size_bytes,media_type,metadata_json ON artifacts
WHEN EXISTS (SELECT 1 FROM project_artifact_governance g WHERE g.artifact_id=OLD.artifact_id AND g.lifecycle_state IN ('approved','superseded','archived'))
BEGIN SELECT RAISE(ABORT,'approved artifact content is immutable; create a new artifact revision'); END;
CREATE TRIGGER IF NOT EXISTS trg_approved_artifact_no_delete
BEFORE DELETE ON artifacts
WHEN EXISTS (SELECT 1 FROM project_artifact_governance g WHERE g.artifact_id=OLD.artifact_id AND g.lifecycle_state IN ('approved','superseded','archived'))
BEGIN SELECT RAISE(ABORT,'approved artifact history cannot be deleted'); END;
CREATE TRIGGER IF NOT EXISTS trg_artifact_governance_project_scope_insert
BEFORE INSERT ON project_artifact_governance
WHEN NOT EXISTS (
 SELECT 1 FROM artifacts a WHERE a.artifact_id=NEW.artifact_id AND
 (NEW.source_work_item_id IS NULL OR EXISTS (SELECT 1 FROM work_items w WHERE w.work_item_id=NEW.source_work_item_id AND w.project_id=a.project_id))
)
BEGIN SELECT RAISE(ABORT,'artifact source work item must belong to artifact project'); END;
CREATE TRIGGER IF NOT EXISTS trg_project_issue_duplicate_scope_insert
BEFORE INSERT ON project_issues
WHEN NEW.duplicate_of_issue_id IS NOT NULL AND NOT EXISTS (
 SELECT 1 FROM project_issues i WHERE i.issue_id=NEW.duplicate_of_issue_id AND i.project_id=NEW.project_id
)
BEGIN SELECT RAISE(ABORT,'duplicate issue must belong to same project'); END;
CREATE TRIGGER IF NOT EXISTS trg_project_issue_close_requires_resolution_insert
BEFORE INSERT ON project_issues
WHEN NEW.state IN ('resolved','verified','closed') AND (NEW.resolution IS NULL OR length(trim(NEW.resolution))=0)
BEGIN SELECT RAISE(ABORT,'issue resolution text is required'); END;


CREATE TRIGGER IF NOT EXISTS trg_project_decision_no_delete
BEFORE DELETE ON project_decisions
WHEN OLD.status IN ('accepted','superseded')
BEGIN SELECT RAISE(ABORT,'accepted decision history cannot be deleted'); END;
CREATE TRIGGER IF NOT EXISTS trg_project_issue_no_delete
BEFORE DELETE ON project_issues
BEGIN SELECT RAISE(ABORT,'project issue history cannot be deleted'); END;

INSERT OR REPLACE INTO schema_meta(key,value) VALUES ('schema_version','1.4.0');
COMMIT;
