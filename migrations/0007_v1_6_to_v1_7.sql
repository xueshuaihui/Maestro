-- V1.6.0 -> V2.0: V2.0 one-line launch execution plans and draft confidence.
-- Additive-only: one new table (execution_plans) and one index; no existing
-- table, column, row, index or trigger is altered or removed. The migration
-- runner ledger guarantees the DDL executes exactly once.
PRAGMA foreign_keys = ON;
BEGIN IMMEDIATE;
CREATE TABLE IF NOT EXISTS execution_plans (
  execution_plan_id TEXT PRIMARY KEY,
  work_item_id TEXT NOT NULL REFERENCES work_items(work_item_id),
  work_item_revision_id TEXT NOT NULL REFERENCES work_item_revisions(work_item_revision_id),
  workflow_version_id TEXT NOT NULL REFERENCES workflow_versions(workflow_version_id),
  team_version_id TEXT NOT NULL REFERENCES team_versions(team_version_id),
  state TEXT NOT NULL,
  snapshot_hash TEXT,
  confidence TEXT,
  flow_key TEXT,
  title TEXT,
  acceptance_json TEXT,
  crew_mapping_json TEXT,
  tool_reasons_json TEXT,
  draft_json TEXT,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_execution_plans_work_item ON execution_plans(work_item_id);
INSERT OR REPLACE INTO schema_meta(key,value) VALUES ('schema_version','1.7.0');
COMMIT;
