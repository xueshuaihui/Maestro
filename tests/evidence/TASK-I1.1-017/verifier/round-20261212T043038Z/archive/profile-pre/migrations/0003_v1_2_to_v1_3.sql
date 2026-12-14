-- V1.2.0 -> V1.3.0: Agent Client Discovery inventory extension
PRAGMA foreign_keys = ON;
BEGIN IMMEDIATE;
ALTER TABLE cli_scan_candidates ADD COLUMN resource_kind TEXT NOT NULL DEFAULT 'cli_executable' CHECK(resource_kind IN ('cli_executable','desktop_app','ide_extension','local_endpoint','unknown'));
CREATE TABLE IF NOT EXISTS agent_client_apps (
  app_installation_id TEXT PRIMARY KEY,
  client_kind TEXT NOT NULL,
  display_name TEXT NOT NULL,
  resource_kind TEXT NOT NULL CHECK(resource_kind IN ('desktop_app','ide_extension','local_endpoint','developer_tool')),
  bundle_or_package_id TEXT, install_path TEXT, executable_path TEXT, version_raw TEXT, normalized_version TEXT,
  fingerprint TEXT NOT NULL,
  discovery_state TEXT NOT NULL DEFAULT 'discovered' CHECK(discovery_state IN ('discovered','missing','duplicate','unclassified')),
  adapter_state TEXT NOT NULL DEFAULT 'unsupported' CHECK(adapter_state IN ('unsupported','pending_validation','available','error')),
  capability_snapshot_json TEXT NOT NULL DEFAULT '{}', discovery_sources_json TEXT NOT NULL DEFAULT '[]',
  last_scan_id TEXT REFERENCES cli_scan_runs(scan_id), last_checked_at TEXT, last_error TEXT,
  created_at TEXT NOT NULL, updated_at TEXT NOT NULL, UNIQUE(client_kind, fingerprint)
);
CREATE INDEX IF NOT EXISTS idx_agent_client_kind_state ON agent_client_apps(client_kind, discovery_state, adapter_state);
CREATE INDEX IF NOT EXISTS idx_agent_client_fingerprint ON agent_client_apps(fingerprint);
UPDATE schema_meta SET value='1.3.0' WHERE key='schema_version';
COMMIT;
