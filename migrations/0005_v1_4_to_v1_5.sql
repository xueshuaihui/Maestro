-- V1.4.0 -> V1.5.0: built-in job contract fields on role_versions.
-- Additive-only: four new columns; no existing column is altered or removed.
-- Idempotency is guaranteed by the migration runner ledger (schema_meta
-- keys `migration.0005.sha256` / `migration.0005.applied_at`): the runner
-- records this file's checksum after a successful apply and skips it on every
-- subsequent run, so the ADD COLUMN statements below execute exactly once.
PRAGMA foreign_keys = ON;
BEGIN IMMEDIATE;
ALTER TABLE role_versions ADD COLUMN prompt TEXT NOT NULL DEFAULT '';
ALTER TABLE role_versions ADD COLUMN execution_rules TEXT NOT NULL DEFAULT '';
ALTER TABLE role_versions ADD COLUMN skill_catalog TEXT NOT NULL DEFAULT '';
ALTER TABLE role_versions ADD COLUMN builtin_key TEXT;
INSERT OR REPLACE INTO schema_meta(key,value) VALUES ('schema_version','1.5.0');
COMMIT;
