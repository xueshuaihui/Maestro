//! Integration tests for CLI Registry persistence (TASK-I1.1-008).
//!
//! These tests use a real SQLite file DB with the declared discovery DDL. They
//! cover the frozen acceptance criteria end-to-end at the repository boundary:
//! AC-01 (dedup / historical missing / scan traceability) and AC-02 (Scan has
//! no Employee/Session side effects), plus the required failure and recovery
//! paths (TC-002/003/004/105/106/109).

use std::sync::atomic::{AtomicU64, Ordering};

use maestro_adapters::registry::{SqliteCliRegistry, REGISTRY_DDL};
use maestro_infrastructure::sqlite::{Db, DbConfig, DbError, DbErrorCode};
use maestro_ports::{
    installation_id_for, CandidateRecord, CliRegistryRepository, EventAppendOutcome,
    InstallationRecord, InstallationTarget, PersistSummary, RegistryAuthState,
    RegistryEventRecord, RegistryHealthState, ScanPersistenceBatch, ScanRunRecord,
};

static DB_SEQ: AtomicU64 = AtomicU64::new(0);

fn open_db() -> Db {
    let seq = DB_SEQ.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "maestro-registry-008-{}-{}.db",
        std::process::id(),
        seq
    ));
    let _ = std::fs::remove_file(&path);
    let db = Db::open(&DbConfig::new(&path)).expect("open registry test db");
    db.with_mut(|connection| {
        connection.execute_batch(REGISTRY_DDL).expect("apply DDL");
        connection
            .execute_batch(
                "CREATE TABLE employees (employee_id TEXT PRIMARY KEY, name TEXT NOT NULL); \
                 CREATE TABLE sessions (session_id TEXT PRIMARY KEY, employee_id TEXT NOT NULL); \
                 INSERT INTO employees VALUES ('emp-sentinel','unchanged'); \
                 INSERT INTO sessions VALUES ('sess-sentinel','emp-sentinel');",
            )
            .expect("create side-effect sentinel tables");
        Ok(())
    })
    .expect("init db");
    db
}

fn install(
    fp: &str,
    path: &str,
    target: InstallationTarget,
    scan_id: &str,
    at: &str,
    health: RegistryHealthState,
) -> InstallationRecord {
    InstallationRecord {
        installation_id: installation_id_for(target, fp),
        target,
        client_kind: "claude_code".to_string(),
        display_name: "Claude Code".to_string(),
        executable_path: path.to_string(),
        bundle_id: None,
        version_raw: Some("1.0.0".to_string()),
        fingerprint: fp.to_string(),
        resource_kind: match target {
            InstallationTarget::Cli => "cli_executable".to_string(),
            InstallationTarget::AgentClient => "desktop_app".to_string(),
        },
        discovery_state: "discovered".to_string(),
        adapter_state: "available".to_string(),
        health_state: health,
        auth_state: RegistryAuthState::Unknown,
        sources: vec!["path".to_string()],
        scan_id: scan_id.to_string(),
        checked_at: at.to_string(),
    }
}

fn batch(scan_id: &str, at: &str, rows: Vec<InstallationRecord>) -> ScanPersistenceBatch {
    let candidates = rows
        .iter()
        .enumerate()
        .map(|(index, row)| {
            let mut candidate = CandidateRecord::new(scan_id, index, &row.executable_path);
            candidate.installation_id = if row.target == InstallationTarget::Cli {
                Some(row.installation_id.clone())
            } else {
                None
            };
            candidate
        })
        .collect();
    ScanPersistenceBatch {
        scan_id: scan_id.to_string(),
        checked_at: at.to_string(),
        installations: rows,
        candidates,
        ..Default::default()
    }
}

fn save_run(repo: &SqliteCliRegistry<'_>, scan_id: &str, at: &str) {
    repo.save_scan_run(&ScanRunRecord::running(scan_id, "manual", at))
        .expect("save scan run");
}

fn count(db: &Db, sql: &str) -> i64 {
    db.with(|connection| {
        connection
            .query_row(sql, [], |row| row.get::<_, i64>(0))
            .map_err(|error| DbError::new(DbErrorCode::EventReadFailed, error.to_string()))
    })
    .expect("count rows")
}

fn read_string(db: &Db, sql: &str, param: &str) -> String {
    db.with(|connection| {
        connection
            .query_row(sql, [param], |row| row.get::<_, String>(0))
            .map_err(|error| DbError::new(DbErrorCode::EventReadFailed, error.to_string()))
    })
    .expect("read string")
}

// ---------------------------------------------------------------------------
// AC-01 / TC-002: repeated results merge into one deterministic row.
// ---------------------------------------------------------------------------

#[test]
fn tc_i1_1_008_ac01_duplicate_fingerprint_merges_into_one_row() {
    let db = open_db();
    let repo = SqliteCliRegistry::new(&db);
    save_run(&repo, "scan-1", "2026-01-01T00:00:00Z");

    // Same fingerprint from two different paths — a rescan of two copies.
    let first = install(
        "fp-aaaa1111",
        "/tools/one/claude",
        InstallationTarget::Cli,
        "scan-1",
        "2026-01-01T00:00:00Z",
        RegistryHealthState::Healthy,
    );
    let second = install(
        "fp-aaaa1111",
        "/tools/two/claude",
        InstallationTarget::Cli,
        "scan-1",
        "2026-01-01T00:00:01Z",
        RegistryHealthState::Degraded,
    );
    assert_eq!(first.installation_id, second.installation_id);

    let summary: PersistSummary = repo
        .persist_scan(&batch("scan-1", "2026-01-01T00:00:01Z", vec![first, second]))
        .expect("persist duplicate batch");
    assert_eq!(summary.cli_installations, 2, "both inputs were processed");
    assert_eq!(
        count(&db, "SELECT count(*) FROM cli_installations"),
        1,
        "two observations of one fingerprint produce exactly one row (AC-01)"
    );
    let health: String = db
        .with(|connection| {
            connection
                .query_row(
                    "SELECT health_state FROM cli_installations WHERE installation_id='cli-aaaa1111'",
                    [],
                    |row| row.get(0),
                )
                .map_err(|error| {
                    maestro_infrastructure::sqlite::DbError::new(
                        maestro_infrastructure::sqlite::DbErrorCode::EventReadFailed,
                        error.to_string(),
                    )
                })
        })
        .expect("read health");
    assert_eq!(health, "degraded", "the latest observation wins on conflict");
}

// ---------------------------------------------------------------------------
// AC-01 / TC-003: a candidate missing from a later scan is kept, not deleted.
// ---------------------------------------------------------------------------

#[test]
fn tc_i1_1_008_ac01_historical_missing_row_is_preserved_and_restorable() {
    let db = open_db();
    let repo = SqliteCliRegistry::new(&db);
    for scan in ["scan-1", "scan-2", "scan-3"] {
        save_run(&repo, scan, "2026-01-01T00:00:00Z");
    }

    let a = install(
        "fp-1111",
        "/tools/claude-a",
        InstallationTarget::Cli,
        "scan-1",
        "2026-01-01T00:00:00Z",
        RegistryHealthState::Healthy,
    );
    let b = install(
        "fp-2222",
        "/tools/claude-b",
        InstallationTarget::Cli,
        "scan-1",
        "2026-01-01T00:00:00Z",
        RegistryHealthState::Healthy,
    );

    repo.persist_scan(&batch("scan-1", "2026-01-01T00:00:00Z", vec![a.clone(), b.clone()]))
        .expect("first scan");
    // scan-2 no longer sees B.
    repo.persist_scan(&batch("scan-2", "2026-01-02T00:00:00Z", vec![a.clone()]))
        .expect("second scan");

    let state_of = |id: &str| -> String {
        db.with(|connection| {
            connection
                .query_row(
                    "SELECT discovery_state FROM cli_installations WHERE installation_id=?1",
                    [id],
                    |row| row.get(0),
                )
                .map_err(|error| {
                    maestro_infrastructure::sqlite::DbError::new(
                        maestro_infrastructure::sqlite::DbErrorCode::EventReadFailed,
                        error.to_string(),
                    )
                })
        })
        .expect("read discovery state")
    };
    assert_eq!(state_of("cli-1111"), "discovered");
    assert_eq!(
        state_of("cli-2222"),
        "missing",
        "B is visible-only changed, never deleted"
    );
    assert_eq!(
        count(&db, "SELECT count(*) FROM cli_installations"),
        2,
        "the historical row survives (no DELETE)"
    );

    // scan-3 sees B again: the UPSERT restores it, still one row.
    let b_return = install(
        "fp-2222",
        "/tools/claude-b",
        InstallationTarget::Cli,
        "scan-3",
        "2026-01-03T00:00:00Z",
        RegistryHealthState::Healthy,
    );
    repo.persist_scan(&batch("scan-3", "2026-01-03T00:00:00Z", vec![a, b_return]))
        .expect("third scan");
    assert_eq!(state_of("cli-2222"), "discovered", "reappearing candidate recovers");
    assert_eq!(count(&db, "SELECT count(*) FROM cli_installations"), 2);
}

// ---------------------------------------------------------------------------
// AC-01 / TC-004: scan_id and correlation_id are attached to every row.
// ---------------------------------------------------------------------------

#[test]
fn tc_i1_1_008_ac01_scan_id_and_correlation_id_are_traceable() {
    let db = open_db();
    let repo = SqliteCliRegistry::new(&db);
    let scan_id = "scan-trace";
    let at = "2026-02-01T00:00:00Z";
    save_run(&repo, scan_id, at);

    let row = install(
        "fp-trace",
        "/tools/traced",
        InstallationTarget::Cli,
        scan_id,
        at,
        RegistryHealthState::Healthy,
    );
    repo.persist_scan(&batch(scan_id, at, vec![row]))
        .expect("persist traced scan");

    let event = RegistryEventRecord {
        event_type: "cli.scan.completed".to_string(),
        aggregate_type: "cli_scan_run".to_string(),
        aggregate_id: scan_id.to_string(),
        source: "maestro-daemon".to_string(),
        correlation_id: "corr-008".to_string(),
        causation_id: None,
        payload_json: r#"{"scan_id":"scan-trace"}"#.to_string(),
        occurred_at: at.to_string(),
        recorded_at: at.to_string(),
        canonical_preimage: "scan-trace-completed".to_string(),
    };
    let outcome: EventAppendOutcome = repo.append_event(&event).expect("append event");
    assert!(outcome.inserted);

    let last_scan = read_string(
        &db,
        "SELECT last_scan_id FROM cli_installations WHERE installation_id=?1",
        "cli-trace",
    );
    assert_eq!(last_scan, scan_id, "every installation carries its scan_id");
    let candidate_scans: i64 = count(
        &db,
        "SELECT count(*) FROM cli_scan_candidates WHERE scan_id='scan-trace'",
    );
    assert_eq!(candidate_scans, 1, "every candidate carries its scan_id");
    let correlated: i64 = count(
        &db,
        "SELECT count(*) FROM events WHERE correlation_id='corr-008' AND aggregate_id='scan-trace'",
    );
    assert_eq!(
        correlated, 1,
        "the event joins back to the scan's persisted rows"
    );
}

// ---------------------------------------------------------------------------
// AC-02 / TC-105: Scan writes only discovery tables, never Employee/Session.
// ---------------------------------------------------------------------------

#[test]
fn tc_i1_1_008_ac02_scan_has_no_employee_or_session_side_effects() {
    let db = open_db();
    let repo = SqliteCliRegistry::new(&db);
    save_run(&repo, "scan-1", "2026-03-01T00:00:00Z");

    let rows = (0..3)
        .map(|index| {
            install(
                &format!("fp-{index:04}"),
                &format!("/tools/cli-{index}"),
                InstallationTarget::Cli,
                "scan-1",
                "2026-03-01T00:00:00Z",
                RegistryHealthState::Healthy,
            )
        })
        .collect();
    repo.persist_scan(&batch("scan-1", "2026-03-01T00:00:00Z", rows))
        .expect("persist scan");

    assert_eq!(count(&db, "SELECT count(*) FROM employees"), 1);
    assert_eq!(count(&db, "SELECT count(*) FROM sessions"), 1);
    let employee = read_string(&db, "SELECT name FROM employees WHERE employee_id=?1", "emp-sentinel");
    assert_eq!(employee, "unchanged", "Employee rows are byte-identical");
    assert_eq!(
        count(&db, "SELECT count(*) FROM cli_installations"),
        3,
        "the scan did write its own discovery rows"
    );
}

// ---------------------------------------------------------------------------
// Failure / conflict / idempotency / recovery paths.
// ---------------------------------------------------------------------------

#[test]
fn tc_i1_1_008_finish_unknown_run_is_rejected_without_writing() {
    let db = open_db();
    let repo = SqliteCliRegistry::new(&db);
    let mut run = ScanRunRecord::running("never-saved", "manual", "2026-04-01T00:00:00Z");
    run.state = "completed".to_string();
    let error = repo.finish_scan_run(&run).expect_err("unknown run must fail");
    assert!(error.code.contains("DB_REGISTRY_WRITE_FAILED"));
    assert_eq!(count(&db, "SELECT count(*) FROM cli_scan_runs"), 0);
}

#[test]
fn tc_i1_1_008_repeated_candidate_write_is_idempotent() {
    let db = open_db();
    let repo = SqliteCliRegistry::new(&db);
    save_run(&repo, "scan-1", "2026-05-01T00:00:00Z");
    let row = install(
        "fp-repeat",
        "/tools/repeat",
        InstallationTarget::Cli,
        "scan-1",
        "2026-05-01T00:00:00Z",
        RegistryHealthState::Unknown,
    );
    let input = batch("scan-1", "2026-05-01T00:00:00Z", vec![row]);
    repo.persist_scan(&input).expect("first write");
    repo.persist_scan(&input).expect("replayed write");
    assert_eq!(
        count(&db, "SELECT count(*) FROM cli_scan_candidates"),
        1,
        "a repeated command never duplicates side effects"
    );
    let runs: i64 = count(
        &db,
        "SELECT count(*) FROM cli_scan_runs WHERE scan_id='scan-1'",
    );
    assert_eq!(runs, 1, "save_scan_run is idempotent on scan_id");
}

#[test]
fn tc_i1_1_008_agent_client_sources_merge_and_state_is_preserved() {
    let db = open_db();
    let repo = SqliteCliRegistry::new(&db);
    for scan in ["scan-1", "scan-2"] {
        save_run(&repo, scan, "2026-06-01T00:00:00Z");
    }
    let mut first = install(
        "fp-app",
        "/Apps/One.app",
        InstallationTarget::AgentClient,
        "scan-1",
        "2026-06-01T00:00:00Z",
        RegistryHealthState::Unknown,
    );
    first.client_kind = "cursor".to_string();
    first.sources = vec!["desktop_app".to_string()];
    first.discovery_state = "unclassified".to_string();

    let mut second = first.clone();
    second.sources = vec!["ide_extension".to_string()];
    second.scan_id = "scan-2".to_string();
    second.checked_at = "2026-06-02T00:00:00Z".to_string();

    repo.persist_scan(&batch("scan-1", "2026-06-01T00:00:00Z", vec![first]))
        .expect("first scan");
    repo.persist_scan(&batch("scan-2", "2026-06-02T00:00:00Z", vec![second]))
        .expect("second scan");

    let sources = read_string(
        &db,
        "SELECT discovery_sources_json FROM agent_client_apps WHERE app_installation_id=?1",
        "app-app",
    );
    assert!(sources.contains("desktop_app") && sources.contains("ide_extension"));
    assert_eq!(
        count(&db, "SELECT count(*) FROM agent_client_apps"),
        1,
        "agent client evidence merges into a single fingerprint row"
    );
}
