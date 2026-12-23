-- V1.5.0 -> V1.6.0: built-in workflow identity and deprecation metadata.
-- Additive-only: five new nullable columns on workflow_versions plus one index;
-- no existing column or row is altered or removed. Idempotency is guaranteed by
-- the migration runner ledger (schema_meta keys migration.0006.sha256 /
-- migration.0006.applied_at), so the ALTER statements execute exactly once.
PRAGMA foreign_keys = ON;
BEGIN IMMEDIATE;
ALTER TABLE workflow_versions ADD COLUMN builtin_key TEXT;
ALTER TABLE workflow_versions ADD COLUMN deprecated_at TEXT;
ALTER TABLE workflow_versions ADD COLUMN deprecated_by TEXT;
ALTER TABLE workflow_versions ADD COLUMN superseded_by_version_id TEXT;
CREATE INDEX IF NOT EXISTS idx_workflow_versions_builtin_key ON workflow_versions(builtin_key);
INSERT OR REPLACE INTO schema_meta(key,value) VALUES ('schema_version','1.6.0');
COMMIT;
