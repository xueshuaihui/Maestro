-- V1.7.0 -> V1.8.0: V2.0 schema backfill (sessions, knowledge provenance,
-- node facts, executor scores, revision raw text, CLI error codes, ContextPack preset).
-- Additive-only: new columns and two new tables (session_turns, peer_sessions);
-- no existing table, column, row, index or trigger is altered or removed.
-- 0007_v1_6_to_v1_7.sql stays frozen (published migrations are never edited);
-- this file is the single 0008 decided by the 2026-12-28 ruling (option A).
PRAGMA foreign_keys = ON;
BEGIN IMMEDIATE;

-- REQ-V2-01/02: launch draft acceptance criteria stored on the Work Item.
ALTER TABLE work_items ADD COLUMN acceptance_json TEXT NOT NULL DEFAULT '[]';

-- REQ-V2-06: raw sentence that produced a revision (one-line revise trace).
ALTER TABLE work_item_revisions ADD COLUMN raw_text TEXT NOT NULL DEFAULT '';

-- REQ-V2-10: executor resolution score and per-node reason.
ALTER TABLE node_executor_mappings ADD COLUMN score REAL NOT NULL DEFAULT 0;
ALTER TABLE node_executor_mappings ADD COLUMN reason TEXT NOT NULL DEFAULT '';

-- REQ-V2-12: stable failure code for CLI onboarding (CLI_AUTH_EXPIRED / ADAPTER_UNSUPPORTED).
-- docs/05 §6 names the registry `agent_client_installations`; the shipped table is `cli_installations`.
ALTER TABLE cli_installations ADD COLUMN last_error_code TEXT;

-- REQ-V2-13: node elapsed time is derived from two timestamps (docs/08 §6.4), no elapsed_ms column.
ALTER TABLE node_tasks ADD COLUMN started_at TEXT;
ALTER TABLE node_tasks ADD COLUMN finished_at TEXT;

-- REQ-V2-14: how a reassignment carries work forward (restart / carry / resume).
ALTER TABLE task_assignments ADD COLUMN reassign_mode TEXT CHECK(reassign_mode IS NULL OR reassign_mode IN ('restart','carry','resume'));

-- REQ-V2-15: old host binding points at its replacement (old -> new lookup).
ALTER TABLE host_session_bindings ADD COLUMN superseded_by TEXT REFERENCES host_session_bindings(binding_id);

-- REQ-V2-16/17: seal timestamp and per-session token budget on Employee Session.
ALTER TABLE employee_sessions ADD COLUMN sealed_at TEXT;
ALTER TABLE employee_sessions ADD COLUMN token_budget INTEGER NOT NULL DEFAULT 24000 CHECK(token_budget > 0);

-- REQ-V2-16: structured per-turn transcript (docs/06 §6, docs/08 §6.3).
CREATE TABLE IF NOT EXISTS session_turns (
  session_turn_id TEXT PRIMARY KEY,
  employee_session_id TEXT NOT NULL REFERENCES employee_sessions(employee_session_id) ON DELETE CASCADE,
  seq INTEGER NOT NULL CHECK(seq >= 1),
  role TEXT NOT NULL CHECK(role IN ('agent','user','cli','system')),
  content_hash TEXT NOT NULL,
  content_ref TEXT,
  tokens INTEGER NOT NULL DEFAULT 0,
  created_at TEXT NOT NULL,
  UNIQUE(employee_session_id, seq)
);

-- REQ-V2-18: peer sessions between two employees.
CREATE TABLE IF NOT EXISTS peer_sessions (
  peer_session_id TEXT PRIMARY KEY,
  project_id TEXT NOT NULL REFERENCES projects(project_id),
  work_item_id TEXT REFERENCES work_items(work_item_id),
  workflow_run_id TEXT REFERENCES workflow_runs(workflow_run_id),
  node_task_id TEXT REFERENCES node_tasks(node_task_id),
  initiator_employee_id TEXT NOT NULL REFERENCES employee_profiles(employee_id),
  peer_employee_id TEXT NOT NULL REFERENCES employee_profiles(employee_id),
  title TEXT NOT NULL,
  state TEXT NOT NULL DEFAULT 'open' CHECK(state IN ('open','escalated','closed')),
  outcome TEXT,
  escalated_to TEXT,
  turn_count INTEGER NOT NULL DEFAULT 0 CHECK(turn_count >= 0),
  token_budget INTEGER NOT NULL DEFAULT 8000 CHECK(token_budget > 0),
  used_tokens INTEGER NOT NULL DEFAULT 0 CHECK(used_tokens >= 0),
  deposited INTEGER NOT NULL DEFAULT 0 CHECK(deposited IN (0,1)),
  created_at TEXT NOT NULL,
  closed_at TEXT,
  CHECK(state <> 'closed' OR (outcome IS NOT NULL AND length(trim(outcome)) > 0))
);
CREATE INDEX IF NOT EXISTS idx_peer_sessions_project_state ON peer_sessions(project_id, state);
CREATE INDEX IF NOT EXISTS idx_peer_sessions_work_item ON peer_sessions(work_item_id);

-- REQ-V2-20/22: knowledge provenance + derived stale columns (docs/08 §6.1, §6.2).
ALTER TABLE knowledge_versions ADD COLUMN source_type TEXT NOT NULL DEFAULT 'manual' CHECK(source_type IN ('peer','handoff','defect','manual'));
ALTER TABLE knowledge_versions ADD COLUMN source_ref TEXT;
ALTER TABLE knowledge_versions ADD COLUMN stale_reason TEXT;
ALTER TABLE knowledge_versions ADD COLUMN stale_at TEXT;
CREATE UNIQUE INDEX IF NOT EXISTS ux_knowledge_versions_source
  ON knowledge_versions(source_type, source_ref) WHERE source_ref IS NOT NULL;

-- REQ-V2-23: ContextPack budget preset (default buttons 8000 / 2000 / 1000).
ALTER TABLE context_packs ADD COLUMN preset TEXT CHECK(preset IS NULL OR preset IN ('8000','2000','1000','custom'));

INSERT OR REPLACE INTO schema_meta(key,value) VALUES ('schema_version','1.8.0');
COMMIT;
