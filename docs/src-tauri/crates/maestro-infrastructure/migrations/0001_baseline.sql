-- 0001_baseline.sql — Maestro schema baseline (I1.1 scaffold)
-- TC-035 covers only the manifest gate here (D-K8). Executing this file against
-- SQLite, and the V1.1 -> V1.2 data upgrade, belong to TASK-I1.1-005.

CREATE TABLE IF NOT EXISTS schema_version (
    version     INTEGER PRIMARY KEY,
    applied_at  TEXT    NOT NULL,
    checksum    TEXT    NOT NULL
);

INSERT OR IGNORE INTO schema_version (version, applied_at, checksum)
VALUES (1, '1970-01-01T00:00:00Z', 'baseline');
