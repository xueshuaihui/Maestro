//! CLI Registry persistence adapter (TASK-I1.1-008, PCR-001-008).
//!
//! The ports (`maestro-ports`) describe *what* a scan persists; this module
//! describes *how*: the four discovery tables plus the event table from
//! `contracts/schema.sql:10-85`. There is deliberately no new migration and no
//! DDL execution in the production path — the tables ship with the existing
//! schema, and the adapter only issues parameterised DML.
//!
//! Three invariants are enforced here, not trusted to callers:
//!
//! * deterministic `installation_id` + `ON CONFLICT(...) DO UPDATE SET` — a
//!   rescan merges into one row instead of inserting a duplicate (AC-01);
//! * `mark_missing` is an `UPDATE` only — there is no `DELETE` anywhere, so a
//!   historical `missing` row survives every later scan (AC-01);
//! * the only tables touched are discovery tables + events; employees and
//!   sessions are never mentioned in a statement (AC-02).

pub mod model;
pub mod repository;
pub mod schema;

pub use model::{merge_sources, table_for};
pub use repository::SqliteCliRegistry;
pub use schema::{require_tables, DISCOVERY_TABLES, REGISTRY_DDL};
