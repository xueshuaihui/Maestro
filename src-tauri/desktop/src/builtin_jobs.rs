//! S3-I built-in job adoption (`builtinJob.adopt`, contract 1.9.0) and the
//! S4-I read-only catalog (`builtinJob.list`, contract 1.10.0, additive).
//!
//! One additive mutating command adopts a seeded built-in job
//! (`role_definitions.role_id = "builtin:<job_key>"`,
//! `role_versions.builtin_key = "<job_key>"`) into a draft team version. In a
//! single SQLite transaction it writes the four already-existing tables:
//!
//! 1. `employee_profiles` — the built-in job's employee (display name is the
//!    job name, description is the job definition, skill tags are the job's
//!    core skills JSON verbatim);
//! 2. `employee_role_qualifications` — binds that employee to the job's role
//!    (`qualification_source = 'profile'`);
//! 3. `team_version_members` — joins the employee to the draft team version;
//! 4. `team_member_role_qualifications` — binds the member to the exact
//!    built-in `role_version_id`, which is the qualification
//!    `developmentTask.claim` checks against `required_role_version_id`.
//!
//! No new migration, no DDL change and no new event is introduced. Rows are
//! the fact, exactly like `employee.create`. Every validation (argument shape,
//! built-in role resolution and status, team existence and draft state,
//! duplicate adoption) runs before `begin_persistent`, so a refused call never
//! squats the caller's idempotency key and never leaves partial rows. A
//! completed `(key, request)` replay returns the stored result before the
//! duplicate check, so an idempotent replay of an already-adopted job still
//! succeeds.
//!
//! S4-I adds `builtinJob.list`: a pure read that returns one `BuiltinJobView`
//! per `builtin_key` (its newest `version_no` joined with `role_definitions`),
//! ordered by `builtin_key`, carrying the verbatim `prompt`, `execution_rules`
//! and `skill_catalog` sections plus the parsed skills / capability arrays. It
//! writes nothing and changes no existing table or event.

use std::path::PathBuf;

use maestro_infrastructure::sqlite::{Db, DbConfig, DbError, DbErrorCode};
use rusqlite::OptionalExtension;
use serde_json::{json, Value};

use crate::db::{
    begin_persistent, finish_persistent, read_idempotency_row, request_hash,
    scoped_idempotency_key, target_scope_for_path, DbCommandError, STATE_COMPLETED,
};
use crate::runtime::{now_ms, rfc3339_from_ms};

const METHOD: &str = "builtinJob.adopt";

/// Built-in job adoption access for one daemon instance.
pub struct BuiltinJobsRuntime {
    db_path: PathBuf,
    instance_id: String,
}

impl BuiltinJobsRuntime {
    pub fn new(db_path: PathBuf, instance_id: String) -> Self {
        Self {
            db_path,
            instance_id,
        }
    }

    fn open(&self) -> Option<Db> {
        if !self.db_path.exists() {
            return None;
        }
        let db = Db::open(&DbConfig::new(self.db_path.clone())).ok()?;
        db.schema_version().ok().flatten()?;
        Some(db)
    }

    fn unavailable(&self, correlation_id: &str) -> DbCommandError {
        DbCommandError::new(
            "DAEMON_UNAVAILABLE",
            "database is not available or not migrated",
            true,
            correlation_id,
        )
    }

    /// `builtinJob.adopt`: adopt one built-in job into a draft team version.
    pub fn adopt(&self, correlation_id: &str, params: &Value) -> Result<Value, DbCommandError> {
        const ALLOWED: [&str; 4] = [
            "job_key",
            "role_version_id",
            "team_version_id",
            "idempotency_key",
        ];
        let object = params
            .as_object()
            .ok_or_else(|| invalid(correlation_id, "builtinJob.adopt requires an object"))?;
        if let Some(extra) = object.keys().find(|key| !ALLOWED.contains(&key.as_str())) {
            return Err(invalid(
                correlation_id,
                &format!("BuiltinJobAdoptRequest has an undeclared field: {extra}"),
            ));
        }
        let job_key = optional_nonempty_str(object, "job_key", correlation_id)?;
        let role_version_id = optional_nonempty_str(object, "role_version_id", correlation_id)?;
        if job_key.is_none() && role_version_id.is_none() {
            return Err(invalid(
                correlation_id,
                "builtinJob.adopt requires job_key or role_version_id",
            ));
        }
        let team_version_id = required_str(object, "team_version_id", correlation_id)?;
        if team_version_id.trim().is_empty() {
            return Err(invalid(correlation_id, "team_version_id must not be empty"));
        }
        let key = required_str(object, "idempotency_key", correlation_id)?;
        if key.trim().is_empty() {
            return Err(invalid(correlation_id, "idempotency_key must not be empty"));
        }

        let Some(db) = self.open() else {
            return Err(self.unavailable(correlation_id));
        };

        // --- Business preconditions, all before read_idempotency_row /
        // begin_persistent: a refusal never occupies the idempotency key. ---
        let role = resolve_builtin_role(&db, job_key, role_version_id, correlation_id)?;
        let builtin_key = role
            .builtin_key
            .clone()
            .ok_or_else(|| invalid(correlation_id, "role is not a built-in job"))?;
        let team_status = read_team_status(&db, team_version_id, correlation_id)?;
        if team_status != "draft" {
            return Err(invalid(
                correlation_id,
                &format!("team version is not in draft state (status={team_status})"),
            ));
        }

        let scope = target_scope_for_path(&self.db_path);
        let scoped = scoped_idempotency_key(METHOD, &scope, key);
        let business = json!({
            "job_key": job_key,
            "role_version_id": role_version_id,
            "team_version_id": team_version_id,
        });
        let hash = request_hash(business);
        match read_idempotency_row(&db, &scoped) {
            Ok(Some(row)) => {
                if row.request_hash != hash {
                    return Err(DbCommandError::conflict(
                        "same idempotency_key was used with a different builtinJob.adopt request",
                        false,
                        correlation_id,
                    ));
                }
                if row.state == STATE_COMPLETED {
                    let Some(response) = row.response_json else {
                        return Err(DbCommandError::new(
                            "IPC_ERROR",
                            "completed builtinJob.adopt has no stored result",
                            true,
                            correlation_id,
                        ));
                    };
                    let stored: Value =
                        serde_json::from_str(response.as_str()).map_err(|error| {
                            DbCommandError::new(
                                "IPC_ERROR",
                                format!("stored builtinJob.adopt result is unreadable: {error}"),
                                true,
                                correlation_id,
                            )
                        })?;
                    return Ok(stored);
                }
            }
            Ok(None) => {}
            Err(error) => return Err(DbCommandError::from_db(error, correlation_id)),
        }

        // Duplicate adoption is checked after the completed-replay branch so an
        // idempotent replay of the very request that adopted the job returns
        // its stored result instead of tripping over its own member row.
        if already_adopted(
            &db,
            team_version_id,
            &role.role_version_id,
            &builtin_key,
            correlation_id,
        )? {
            return Err(invalid(
                correlation_id,
                "built-in job is already adopted into this team version",
            ));
        }

        if let Err(error) = begin_persistent(&db, &scoped, METHOD, &hash) {
            return Err(DbCommandError::from_db(error, correlation_id));
        }

        let now = rfc3339_from_ms(now_ms());
        let salt = salt_for(&self.instance_id, &hash);
        let employee_id = format!("employee-{salt}");
        let team_member_id = format!("tm-{team_version_id}-adopt-{salt}");

        let written = db.with_mut(|connection| {
            let tx = connection
                .transaction()
                .map_err(|error| DbError::sqlite(DbErrorCode::EventAppendFailed, "begin tx", error))?;
            tx.execute(
                "INSERT INTO employee_profiles (employee_id, display_name, description, skill_tags_json, enabled, created_at, updated_at) \
                 VALUES (?1, ?2, ?3, ?4, 1, ?5, ?5)",
                rusqlite::params![
                    employee_id,
                    role.name,
                    role.description,
                    role.skills_json,
                    now
                ],
            )
            .map_err(|e| {
                DbError::sqlite(
                    DbErrorCode::EventAppendFailed,
                    "insert built-in employee profile",
                    e,
                )
            })?;
            tx.execute(
                "INSERT INTO employee_role_qualifications (employee_id, role_id, qualification_source, granted_at) \
                 VALUES (?1, ?2, 'profile', ?3)",
                rusqlite::params![employee_id, role.role_id, now],
            )
            .map_err(|e| {
                DbError::sqlite(
                    DbErrorCode::EventAppendFailed,
                    "insert built-in employee role qualification",
                    e,
                )
            })?;
            tx.execute(
                "INSERT INTO team_version_members (team_member_id, team_version_id, employee_id, priority, is_backup, enabled) \
                 VALUES (?1, ?2, ?3, 100, 0, 1)",
                rusqlite::params![team_member_id, team_version_id, employee_id],
            )
            .map_err(|e| {
                DbError::sqlite(
                    DbErrorCode::EventAppendFailed,
                    "insert built-in team member",
                    e,
                )
            })?;
            tx.execute(
                "INSERT INTO team_member_role_qualifications (team_member_id, role_version_id) \
                 VALUES (?1, ?2)",
                rusqlite::params![team_member_id, role.role_version_id],
            )
            .map_err(|e| {
                DbError::sqlite(
                    DbErrorCode::EventAppendFailed,
                    "insert built-in team member role qualification",
                    e,
                )
            })?;
            tx.commit().map_err(|error| {
                DbError::sqlite(DbErrorCode::EventAppendFailed, "commit tx", error)
            })?;
            Ok::<(), DbError>(())
        });
        if let Err(error) = written {
            let failure = json!({
                "code": error.code().as_str(),
                "message": error.to_string(),
                "retryable": true,
            })
            .to_string();
            let _ = finish_persistent(&db, &scoped, METHOD, &hash, &failure, "failed");
            return Err(DbCommandError::from_db(error, correlation_id));
        }

        let response = json!({
            "employee_id": employee_id,
            "team_member_id": team_member_id,
            "role_id": role.role_id,
            "role_version_id": role.role_version_id,
            "job_key": builtin_key,
            "team_version_id": team_version_id,
        });
        let response_text = response.to_string();
        if let Err(error) =
            finish_persistent(&db, &scoped, METHOD, &hash, &response_text, STATE_COMPLETED)
        {
            return Err(DbCommandError::from_db(error, correlation_id));
        }
        Ok(response)
    }

    /// `builtinJob.list`: read-only listing of the seeded built-in jobs.
    ///
    /// Returns one row per `builtin_key` (its latest `version_no` row joined
    /// with the role definition), ordered by `builtin_key` ASC. Every row
    /// carries the full three job sections (`prompt`, `execution_rules`,
    /// `skill_catalog`) plus the definition, responsibility and the parsed
    /// capability / skill arrays. Nothing is written.
    pub fn list(&self, correlation_id: &str, params: &Value) -> Result<Value, DbCommandError> {
        let object = params
            .as_object()
            .ok_or_else(|| invalid(correlation_id, "builtinJob.list requires an object"))?;
        for key in object.keys() {
            if key != "page_size" && key != "cursor" {
                return Err(invalid(
                    correlation_id,
                    &format!("ListRequest has an undeclared field: {key}"),
                ));
            }
        }
        let mut page_size: i64 = 50;
        if let Some(value) = object.get("page_size") {
            let size = value
                .as_i64()
                .ok_or_else(|| invalid(correlation_id, "page_size must be an integer"))?;
            if !(1..=500).contains(&size) {
                return Err(invalid(correlation_id, "page_size must be in 1..=500"));
            }
            page_size = size.min(100);
        }
        if let Some(value) = object.get("cursor") {
            if !value.is_null() && !value.is_string() {
                return Err(invalid(correlation_id, "cursor must be a string or null"));
            }
        }
        let Some(db) = self.open() else {
            return Err(self.unavailable(correlation_id));
        };
        let rows = db
            .with(|connection| {
                let mut statement = connection
                    .prepare(
                        "SELECT rv.builtin_key, rd.name, rv.role_id, rv.role_version_id, \
                         rd.status, rv.status, rv.description, rv.responsibility, \
                         rv.capability_requirements_json, rv.skills_json, rv.prompt, \
                         rv.execution_rules, rv.skill_catalog \
                         FROM role_versions rv \
                         JOIN role_definitions rd ON rd.role_id = rv.role_id \
                         WHERE rv.builtin_key IS NOT NULL AND rv.role_version_id = ( \
                           SELECT latest.role_version_id FROM role_versions latest \
                           WHERE latest.builtin_key = rv.builtin_key \
                           ORDER BY latest.version_no DESC, latest.created_at DESC, \
                                    latest.role_version_id DESC LIMIT 1 \
                         ) \
                         ORDER BY rv.builtin_key ASC LIMIT ?1",
                    )
                    .map_err(|error| {
                        DbError::sqlite(
                            DbErrorCode::EventReadFailed,
                            "prepare built-in job list",
                            error,
                        )
                    })?;
                let mapped = statement
                    .query_map([page_size], |row| {
                        Ok(BuiltinJobListRow {
                            job_key: row.get(0)?,
                            name: row.get(1)?,
                            role_id: row.get(2)?,
                            role_version_id: row.get(3)?,
                            role_status: row.get(4)?,
                            version_status: row.get(5)?,
                            definition: row.get(6)?,
                            responsibility: row.get(7)?,
                            capability_requirements_json: row.get(8)?,
                            skills_json: row.get(9)?,
                            prompt: row.get(10)?,
                            execution_rules: row.get(11)?,
                            skill_catalog: row.get(12)?,
                        })
                    })
                    .map_err(|error| {
                        DbError::sqlite(
                            DbErrorCode::EventReadFailed,
                            "query built-in job list",
                            error,
                        )
                    })?;
                let mut out = Vec::new();
                for row in mapped {
                    out.push(row.map_err(|error| {
                        DbError::sqlite(
                            DbErrorCode::EventReadFailed,
                            "read built-in job list row",
                            error,
                        )
                    })?);
                }
                Ok::<Vec<BuiltinJobListRow>, DbError>(out)
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        let items: Vec<Value> = rows.iter().map(builtin_job_list_view).collect();
        Ok(json!({ "items": items }))
    }
}

/// One row of the `builtinJob.list` query: the latest version of one
/// `builtin_key` joined with its role definition.
struct BuiltinJobListRow {
    job_key: String,
    name: String,
    role_id: String,
    role_version_id: String,
    role_status: String,
    version_status: String,
    definition: String,
    responsibility: String,
    capability_requirements_json: String,
    skills_json: String,
    prompt: String,
    execution_rules: String,
    skill_catalog: String,
}

/// Wire shape of `$defs/BuiltinJobView` (13 declared fields, no extras).
fn builtin_job_list_view(row: &BuiltinJobListRow) -> Value {
    json!({
        "job_key": row.job_key,
        "name": row.name,
        "role_id": row.role_id,
        "role_version_id": row.role_version_id,
        "role_status": row.role_status,
        "version_status": row.version_status,
        "definition": row.definition,
        "responsibility": row.responsibility,
        "capability_requirements": parse_json_array(&row.capability_requirements_json),
        "skills": parse_json_array(&row.skills_json),
        "prompt": row.prompt,
        "execution_rules": row.execution_rules,
        "skill_catalog": row.skill_catalog,
    })
}

/// Parse a stored JSON array column; unreadable or non-array text falls back
/// to an empty array so one malformed row never breaks the whole catalog.
fn parse_json_array(text: &str) -> Value {
    match serde_json::from_str::<Value>(text) {
        Ok(value @ Value::Array(_)) => value,
        _ => json!([]),
    }
}

/// One resolved built-in role version joined with its role definition.
struct BuiltinRoleRow {
    role_id: String,
    role_version_id: String,
    description: String,
    skills_json: String,
    builtin_key: Option<String>,
    name: String,
    role_status: String,
    version_status: String,
}

const ROLE_SELECT: &str = "SELECT rv.role_version_id, rv.role_id, rv.description, rv.skills_json, \
     rv.builtin_key, rd.name, rd.status, rv.status \
     FROM role_versions rv JOIN role_definitions rd ON rd.role_id = rv.role_id ";

/// Resolve the built-in role version named by `job_key` (latest version_no)
/// and/or `role_version_id` (explicit version). User-created roles have
/// `builtin_key IS NULL` and are never accepted as built-in jobs.
fn resolve_builtin_role(
    db: &Db,
    job_key: Option<&str>,
    role_version_id: Option<&str>,
    correlation_id: &str,
) -> Result<BuiltinRoleRow, DbCommandError> {
    let by_key = match job_key {
        Some(key) => {
            let sql = format!(
                "{ROLE_SELECT}WHERE rv.builtin_key = ?1 ORDER BY rv.version_no DESC, rv.created_at DESC LIMIT 1"
            );
            let row = db
                .with(|connection| {
                    connection
                        .query_row(&sql, [key], map_builtin_row)
                        .optional()
                        .map_err(|error| {
                            DbError::sqlite(
                                DbErrorCode::EventReadFailed,
                                "read built-in job by key",
                                error,
                            )
                        })
                })
                .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
            match row {
                Some(row) => Some(row),
                None => {
                    return Err(invalid(
                        correlation_id,
                        &format!("unknown builtin job: {key}"),
                    ))
                }
            }
        }
        None => None,
    };
    let by_version = match role_version_id {
        Some(version_id) => {
            let sql = format!("{ROLE_SELECT}WHERE rv.role_version_id = ?1 LIMIT 1");
            let row = db
                .with(|connection| {
                    connection
                        .query_row(&sql, [version_id], map_builtin_row)
                        .optional()
                        .map_err(|error| {
                            DbError::sqlite(
                                DbErrorCode::EventReadFailed,
                                "read built-in role version",
                                error,
                            )
                        })
                })
                .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
            match row {
                Some(row) => Some(row),
                None => {
                    return Err(invalid(
                        correlation_id,
                        &format!("role version does not exist: {version_id}"),
                    ))
                }
            }
        }
        None => None,
    };
    let resolved = match (by_key, by_version) {
        (Some(from_key), Some(from_version)) => {
            validate_builtin_row(&from_key, correlation_id)?;
            validate_builtin_row(&from_version, correlation_id)?;
            if from_key.role_version_id != from_version.role_version_id {
                return Err(invalid(
                    correlation_id,
                    "job_key and role_version_id do not identify the same built-in job version",
                ));
            }
            from_key
        }
        (Some(from_key), None) => {
            validate_builtin_row(&from_key, correlation_id)?;
            from_key
        }
        (None, Some(from_version)) => {
            validate_builtin_row(&from_version, correlation_id)?;
            from_version
        }
        (None, None) => {
            return Err(invalid(
                correlation_id,
                "builtinJob.adopt requires job_key or role_version_id",
            ))
        }
    };
    Ok(resolved)
}

fn map_builtin_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<BuiltinRoleRow> {
    Ok(BuiltinRoleRow {
        role_version_id: row.get(0)?,
        role_id: row.get(1)?,
        description: row.get(2)?,
        skills_json: row.get(3)?,
        builtin_key: row.get(4)?,
        name: row.get(5)?,
        role_status: row.get(6)?,
        version_status: row.get(7)?,
    })
}

/// Enforce S3-I status rules: only a non-archived built-in role definition and
/// a published built-in role version can be adopted.
fn validate_builtin_row(row: &BuiltinRoleRow, correlation_id: &str) -> Result<(), DbCommandError> {
    if row.builtin_key.is_none() {
        return Err(invalid(correlation_id, "role is not a built-in job"));
    }
    match row.role_status.as_str() {
        "archived" => return Err(invalid(correlation_id, "built-in job role is archived")),
        "deprecated" => {
            return Err(invalid(
                correlation_id,
                "built-in job role is archived/deprecated",
            ))
        }
        _ => {}
    }
    match row.version_status.as_str() {
        "published" => Ok(()),
        "retired" => Err(invalid(
            correlation_id,
            "built-in job role version is retired",
        )),
        other => Err(invalid(
            correlation_id,
            &format!(
                "built-in job role version is not published (status={other}, treated as retired)"
            ),
        )),
    }
}

fn read_team_status(
    db: &Db,
    team_version_id: &str,
    correlation_id: &str,
) -> Result<String, DbCommandError> {
    let status = db
        .with(|connection| {
            connection
                .query_row(
                    "SELECT status FROM team_versions WHERE team_version_id = ?1",
                    [team_version_id],
                    |row| row.get::<_, String>(0),
                )
                .optional()
                .map_err(|error| {
                    DbError::sqlite(DbErrorCode::EventReadFailed, "read team version", error)
                })
        })
        .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
    match status {
        Some(status) => Ok(status),
        None => Err(invalid(correlation_id, "team version not found")),
    }
}

/// A job is already adopted when any member of this team version is qualified
/// for the same built-in role version, or for any version of the same built-in
/// `job_key`.
fn already_adopted(
    db: &Db,
    team_version_id: &str,
    role_version_id: &str,
    job_key: &str,
    correlation_id: &str,
) -> Result<bool, DbCommandError> {
    db.with(|connection| {
        let same_version: Option<i64> = connection
            .query_row(
                "SELECT 1 FROM team_version_members tm \
                 JOIN team_member_role_qualifications q ON q.team_member_id = tm.team_member_id \
                 WHERE tm.team_version_id = ?1 AND q.role_version_id = ?2 LIMIT 1",
                rusqlite::params![team_version_id, role_version_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(|error| {
                DbError::sqlite(
                    DbErrorCode::EventReadFailed,
                    "check adopted role version",
                    error,
                )
            })?;
        if same_version.is_some() {
            return Ok(true);
        }
        let same_job: Option<i64> = connection
            .query_row(
                "SELECT 1 FROM team_version_members tm \
                 JOIN team_member_role_qualifications q ON q.team_member_id = tm.team_member_id \
                 JOIN role_versions rv ON rv.role_version_id = q.role_version_id \
                 WHERE tm.team_version_id = ?1 AND rv.builtin_key = ?2 LIMIT 1",
                rusqlite::params![team_version_id, job_key],
                |row| row.get(0),
            )
            .optional()
            .map_err(|error| {
                DbError::sqlite(
                    DbErrorCode::EventReadFailed,
                    "check adopted built-in job",
                    error,
                )
            })?;
        Ok(same_job.is_some())
    })
    .map_err(|error| DbCommandError::from_db(error, correlation_id))
}

fn invalid(correlation_id: &str, message: &str) -> DbCommandError {
    DbCommandError::new("IPC_INVALID_ARGUMENT", message, false, correlation_id)
}

fn required_str<'a>(
    object: &'a serde_json::Map<String, Value>,
    key: &str,
    correlation_id: &str,
) -> Result<&'a str, DbCommandError> {
    object
        .get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| invalid(correlation_id, &format!("{key} must be a string")))
}

fn optional_nonempty_str<'a>(
    object: &'a serde_json::Map<String, Value>,
    key: &str,
    correlation_id: &str,
) -> Result<Option<&'a str>, DbCommandError> {
    match object.get(key) {
        None => Ok(None),
        Some(value) => {
            let Some(text) = value.as_str() else {
                return Err(invalid(correlation_id, &format!("{key} must be a string")));
            };
            if text.trim().is_empty() {
                return Err(invalid(correlation_id, &format!("{key} must not be empty")));
            }
            Ok(Some(text))
        }
    }
}

fn salt_for(instance_id: &str, hash: &str) -> String {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    instance_id.hash(&mut hasher);
    hash.hash(&mut hasher);
    now_ms().hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::{AssetKind, AssetRuntime};
    use crate::db::DbRuntime;
    use crate::employees::EmployeeRuntime;
    use crate::tasks::TaskRuntime;
    use crate::work_items::WorkItemRuntime;
    use std::sync::atomic::{AtomicU64, Ordering};

    static SEQ: AtomicU64 = AtomicU64::new(1);

    struct TestRoot {
        path: PathBuf,
    }
    impl Drop for TestRoot {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.path);
        }
    }

    struct Fixture {
        _root: TestRoot,
        builtin: BuiltinJobsRuntime,
        assets: AssetRuntime,
        employees: EmployeeRuntime,
        tasks: TaskRuntime,
        work_items: WorkItemRuntime,
        db_path: PathBuf,
    }

    fn migrated(tag: &str) -> Fixture {
        let seq = SEQ.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "maestro-s3i-builtin-{tag}-{}-{seq}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("create temp dir");
        let db_path = path.join("maestro.db");
        let runtime = DbRuntime::new(path.clone());
        runtime
            .migrate(
                "cid-migrate-builtin",
                &format!("migrate-builtin-{tag}-{seq}"),
                "none",
            )
            .expect("real migration with built-in job seed");
        Fixture {
            _root: TestRoot { path },
            builtin: BuiltinJobsRuntime::new(db_path.clone(), format!("inst-{tag}")),
            assets: AssetRuntime::new(db_path.clone(), format!("inst-{tag}")),
            employees: EmployeeRuntime::new(db_path.clone(), format!("inst-{tag}")),
            tasks: TaskRuntime::new(db_path.clone(), format!("inst-{tag}")),
            work_items: WorkItemRuntime::new(db_path.clone(), format!("inst-{tag}")),
            db_path,
        }
    }

    fn key(prefix: &str) -> String {
        format!("{prefix}-{}", SEQ.fetch_add(1, Ordering::Relaxed))
    }

    fn create_team(fx: &Fixture, tag: &str, members: Vec<Value>) -> (String, String) {
        let created = fx
            .assets
            .create(
                AssetKind::Team,
                "cid-team-create",
                &json!({
                    "name": format!("Team {tag}"),
                    "description": "S3-I adopt test team",
                    "members": members,
                    "idempotency_key": key(&format!("team-{tag}")),
                }),
            )
            .expect("team.create");
        (
            created["asset_id"].as_str().unwrap().to_string(),
            created["version_id"].as_str().unwrap().to_string(),
        )
    }

    fn count(db_path: &std::path::Path, table: &str) -> i64 {
        let connection = rusqlite::Connection::open(db_path).expect("open db");
        connection
            .query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| {
                row.get(0)
            })
            .expect("count rows")
    }

    fn probe_idempotency_rows(db_path: &std::path::Path, key: &str) -> i64 {
        let scoped = scoped_idempotency_key(METHOD, &target_scope_for_path(db_path), key);
        let connection = rusqlite::Connection::open(db_path).expect("open db");
        connection
            .query_row(
                "SELECT COUNT(*) FROM command_idempotency WHERE idempotency_key = ?1",
                [scoped.as_str()],
                |row| row.get(0),
            )
            .expect("probe idempotency rows")
    }

    #[test]
    fn s3_i_adopt_creates_employee_member_and_qualifications_end_to_end() {
        let fx = migrated("e2e");
        let (_team_id, team_version_id) = create_team(&fx, "e2e", vec![]);
        let adopt_key = key("adopt");
        let params = json!({
            "job_key": "product_manager",
            "team_version_id": team_version_id,
            "idempotency_key": adopt_key,
        });
        let adopted = fx
            .builtin
            .adopt("cid-adopt", &params)
            .expect("builtinJob.adopt");
        let employee_id = adopted["employee_id"].as_str().unwrap().to_string();
        let team_member_id = adopted["team_member_id"].as_str().unwrap().to_string();
        assert!(employee_id.starts_with("employee-"));
        assert!(team_member_id.starts_with(&format!("tm-{team_version_id}-adopt-")));
        assert_eq!(adopted["role_id"], "builtin:product_manager");
        assert_eq!(adopted["role_version_id"], "builtin:product_manager:v1");
        assert_eq!(adopted["job_key"], "product_manager");
        assert_eq!(adopted["team_version_id"], team_version_id);
        // The wire result has exactly the six declared fields.
        assert_eq!(
            adopted.as_object().unwrap().len(),
            6,
            "BuiltinJobAdoptResult must expose only declared fields"
        );

        // Read back every persisted row through a fresh SQLite connection.
        let connection = rusqlite::Connection::open(&fx.db_path).expect("open db");
        let (display_name, description, skills, enabled): (String, String, String, i64) =
            connection
                .query_row(
                    "SELECT display_name, description, skill_tags_json, enabled \
                     FROM employee_profiles WHERE employee_id = ?1",
                    [employee_id.as_str()],
                    |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
                )
                .expect("employee profile row");
        let (role_name, role_description, role_skills): (String, String, String) = connection
            .query_row(
                "SELECT rd.name, rv.description, rv.skills_json \
                 FROM role_versions rv JOIN role_definitions rd ON rd.role_id = rv.role_id \
                 WHERE rv.role_version_id = ?1",
                ["builtin:product_manager:v1"],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .expect("built-in role row");
        assert_eq!(display_name, role_name);
        assert_eq!(display_name, "产品经理");
        assert_eq!(description, role_description);
        assert_eq!(skills, role_skills);
        assert_eq!(enabled, 1);

        let (qual_role, qual_source): (String, String) = connection
            .query_row(
                "SELECT role_id, qualification_source FROM employee_role_qualifications \
                 WHERE employee_id = ?1",
                [employee_id.as_str()],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .expect("employee role qualification row");
        assert_eq!(qual_role, "builtin:product_manager");
        assert_eq!(qual_source, "profile");

        let (member_employee, priority, is_backup, member_enabled): (String, i64, i64, i64) =
            connection
                .query_row(
                    "SELECT employee_id, priority, is_backup, enabled FROM team_version_members \
                     WHERE team_member_id = ?1 AND team_version_id = ?2",
                    rusqlite::params![team_member_id.as_str(), team_version_id.as_str()],
                    |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
                )
                .expect("team version member row");
        assert_eq!(member_employee, employee_id);
        assert_eq!(priority, 100);
        assert_eq!(is_backup, 0);
        assert_eq!(member_enabled, 1);

        let member_role_version: String = connection
            .query_row(
                "SELECT role_version_id FROM team_member_role_qualifications \
                 WHERE team_member_id = ?1",
                [team_member_id.as_str()],
                |row| row.get(0),
            )
            .expect("team member role qualification row");
        assert_eq!(member_role_version, "builtin:product_manager:v1");

        // Adopting by explicit role_version_id works on another draft team.
        let (_team2, team2_version) = create_team(&fx, "e2e-v2", vec![]);
        let by_version = fx
            .builtin
            .adopt(
                "cid-adopt-version",
                &json!({
                    "role_version_id": "builtin:product_manager:v1",
                    "team_version_id": team2_version,
                    "idempotency_key": key("adopt-version"),
                }),
            )
            .expect("builtinJob.adopt by role_version_id");
        assert_eq!(by_version["role_id"], "builtin:product_manager");
        assert_eq!(by_version["role_version_id"], "builtin:product_manager:v1");
        assert_eq!(by_version["job_key"], "product_manager");
        assert_ne!(by_version["employee_id"], adopted["employee_id"]);

        // Both selectors pointing at the same built-in version are accepted.
        let (_team3, team3_version) = create_team(&fx, "e2e-both", vec![]);
        let both = fx
            .builtin
            .adopt(
                "cid-adopt-both",
                &json!({
                    "job_key": "product_manager",
                    "role_version_id": "builtin:product_manager:v1",
                    "team_version_id": team3_version,
                    "idempotency_key": key("adopt-both"),
                }),
            )
            .expect("builtinJob.adopt with both selectors");
        assert_eq!(both["role_version_id"], "builtin:product_manager:v1");
    }

    #[test]
    fn s3_i_adopted_employee_wins_claim_for_required_role_version() {
        let fx = migrated("claim");
        // Unqualified employee: team member with no team_member_role_qualifications.
        let unqualified = fx
            .employees
            .create(
                "cid-emp-unqualified",
                &json!({
                    "display_name": "Unqualified Member",
                    "idempotency_key": key("emp-unqualified"),
                }),
            )
            .expect("employee.create");
        let unqualified_id = unqualified["employee_id"].as_str().unwrap().to_string();
        let (_team_id, team_version_id) = create_team(
            &fx,
            "claim",
            vec![json!({"employee_id": unqualified_id, "priority": 10})],
        );
        let adopted = fx
            .builtin
            .adopt(
                "cid-adopt-claim",
                &json!({
                    "job_key": "backend_engineer",
                    "team_version_id": team_version_id,
                    "idempotency_key": key("adopt-claim"),
                }),
            )
            .expect("builtinJob.adopt");
        let qualified_id = adopted["employee_id"].as_str().unwrap().to_string();
        let qualified_member_id = adopted["team_member_id"].as_str().unwrap().to_string();
        let role_version_id = adopted["role_version_id"].as_str().unwrap().to_string();

        // Work item + iteration + task whose node requires the adopted role version.
        let created_item = fx
            .work_items
            .create(
                "cid-wi-create",
                &json!({
                    "project_id": "project-m0",
                    "title": "S3-I workflow matching",
                    "description": "claim qualification fixture",
                    "priority": "normal",
                    "idempotency_key": key("wi"),
                }),
            )
            .expect("workItem.create");
        let work_item_id = created_item["work_item_id"].as_str().unwrap().to_string();
        let revision_id = created_item["current_revision_id"]
            .as_str()
            .unwrap()
            .to_string();
        // workItem.create pins the M0 skeleton team; bind the persisted work item
        // revision to the team that actually received the adopted employee, so
        // developmentTask.claim resolves the member from this team snapshot.
        {
            let connection = rusqlite::Connection::open(&fx.db_path).expect("open db");
            connection
                .execute(
                    "UPDATE work_item_revisions SET team_version_id = ?1 \
                     WHERE work_item_revision_id = ?2",
                    rusqlite::params![team_version_id.as_str(), revision_id.as_str()],
                )
                .expect("bind work item revision to adopted team");
        }
        let iteration = fx
            .tasks
            .iteration_create(
                "cid-it-create",
                &json!({
                    "work_item_id": work_item_id,
                    "work_item_revision_id": revision_id,
                    "name": "Iteration 1",
                    "goal": "exercise claim qualification",
                    "exit_criteria": ["adopted employee can claim"],
                    "idempotency_key": key("iter"),
                }),
            )
            .expect("iteration.create");
        let iteration_id = iteration["iteration_id"].as_str().unwrap().to_string();
        let batch = fx
            .tasks
            .task_create_batch(
                "cid-task-create",
                &json!({
                    "work_item_id": work_item_id,
                    "iteration_id": iteration_id,
                    "tasks": [{
                        "task_key": "BE-1",
                        "title": "Backend task requiring the built-in role version",
                        "iteration_id": iteration_id,
                        "acceptance_criteria": ["qualified employee claims it"],
                        "required_role_version_id": role_version_id,
                    }],
                    "idempotency_key": key("task-batch"),
                }),
            )
            .expect("developmentTask.createBatch");
        let task_id = batch["created_task_ids"][0].as_str().unwrap().to_string();

        // The team member without the qualification is refused by claim.
        let refused = fx
            .tasks
            .task_claim(
                "cid-claim-unqualified",
                &json!({
                    "development_task_id": task_id,
                    "employee_id": unqualified_id,
                    "idempotency_key": key("claim-unqualified"),
                }),
            )
            .expect_err("unqualified member must not claim the task");
        assert_eq!(refused.code, "IPC_INVALID_ARGUMENT");
        assert!(
            refused.message.contains("not qualified"),
            "unexpected refusal: {}",
            refused.message
        );

        // The adopted built-in employee claims the task through the real path.
        let claimed = fx
            .tasks
            .task_claim(
                "cid-claim-qualified",
                &json!({
                    "development_task_id": task_id,
                    "employee_id": qualified_id,
                    "idempotency_key": key("claim-qualified"),
                }),
            )
            .expect("adopted employee must claim the task");
        assert_eq!(claimed["state"], "active");
        assert_eq!(claimed["task_status"], "claimed");

        let connection = rusqlite::Connection::open(&fx.db_path).expect("open db");
        let (claim_employee, claim_member): (String, String) = connection
            .query_row(
                "SELECT employee_id, team_member_id FROM development_task_claims \
                 WHERE development_task_id = ?1 AND claim_state = 'active'",
                [task_id.as_str()],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .expect("active claim row");
        assert_eq!(claim_employee, qualified_id);
        assert_eq!(claim_member, qualified_member_id);
    }

    #[test]
    fn s3_i_adopt_rejections_leave_no_dirty_rows() {
        let fx = migrated("reject");
        let (_team_id, team_version_id) = create_team(&fx, "reject", vec![]);
        fx.builtin
            .adopt(
                "cid-adopt-ok",
                &json!({
                    "job_key": "product_manager",
                    "team_version_id": team_version_id,
                    "idempotency_key": key("adopt-ok"),
                }),
            )
            .expect("baseline adopt");
        let employees_before = count(&fx.db_path, "employee_profiles");
        let members_before = count(&fx.db_path, "team_version_members");
        let role_quals_before = count(&fx.db_path, "employee_role_qualifications");
        let member_quals_before = count(&fx.db_path, "team_member_role_qualifications");
        let idempotency_before: i64 = rusqlite::Connection::open(&fx.db_path)
            .expect("open db")
            .query_row(
                "SELECT COUNT(*) FROM command_idempotency WHERE command_name = 'builtinJob.adopt'",
                [],
                |row| row.get(0),
            )
            .expect("count idempotency");
        let assert_no_dirty_rows = |label: &str| {
            assert_eq!(
                count(&fx.db_path, "employee_profiles"),
                employees_before,
                "{label}: employee_profiles must not change"
            );
            assert_eq!(
                count(&fx.db_path, "team_version_members"),
                members_before,
                "{label}: team_version_members must not change"
            );
            assert_eq!(
                count(&fx.db_path, "employee_role_qualifications"),
                role_quals_before,
                "{label}: employee_role_qualifications must not change"
            );
            assert_eq!(
                count(&fx.db_path, "team_member_role_qualifications"),
                member_quals_before,
                "{label}: team_member_role_qualifications must not change"
            );
        };

        // 1. Duplicate adoption of the same built-in job into the same team.
        let duplicate = fx
            .builtin
            .adopt(
                "cid-dup",
                &json!({
                    "job_key": "product_manager",
                    "team_version_id": team_version_id,
                    "idempotency_key": key("dup"),
                }),
            )
            .expect_err("duplicate adoption must be refused");
        assert_eq!(duplicate.code, "IPC_INVALID_ARGUMENT");
        assert!(
            duplicate.message.contains("already adopted"),
            "unexpected duplicate message: {}",
            duplicate.message
        );
        assert_no_dirty_rows("duplicate");

        // 2. A user-created (non built-in) role version is refused.
        let custom_role = fx
            .assets
            .create(
                AssetKind::Role,
                "cid-custom-role",
                &json!({
                    "name": "Custom Role",
                    "responsibility": "not a built-in job",
                    "idempotency_key": key("custom-role"),
                }),
            )
            .expect("role.create");
        let custom_version_id = custom_role["version_id"].as_str().unwrap().to_string();
        let non_builtin = fx
            .builtin
            .adopt(
                "cid-non-builtin",
                &json!({
                    "role_version_id": custom_version_id,
                    "team_version_id": team_version_id,
                    "idempotency_key": key("non-builtin"),
                }),
            )
            .expect_err("non built-in role must be refused");
        assert_eq!(non_builtin.code, "IPC_INVALID_ARGUMENT");
        assert!(
            non_builtin.message.contains("not a built-in job"),
            "unexpected non built-in message: {}",
            non_builtin.message
        );
        assert_no_dirty_rows("non-builtin");

        // 3. Archived role definition.
        {
            let connection = rusqlite::Connection::open(&fx.db_path).expect("open db");
            connection
                .execute(
                    "UPDATE role_definitions SET status = 'archived' WHERE role_id = 'builtin:qa_engineer'",
                    [],
                )
                .expect("archive built-in role");
        }
        let archived = fx
            .builtin
            .adopt(
                "cid-archived",
                &json!({
                    "job_key": "qa_engineer",
                    "team_version_id": team_version_id,
                    "idempotency_key": key("archived"),
                }),
            )
            .expect_err("archived built-in role must be refused");
        assert_eq!(archived.code, "IPC_INVALID_ARGUMENT");
        assert!(
            archived.message.contains("archived"),
            "unexpected archived message: {}",
            archived.message
        );
        assert_no_dirty_rows("archived");

        // 4. Retired role version.
        {
            let connection = rusqlite::Connection::open(&fx.db_path).expect("open db");
            connection
                .execute(
                    "UPDATE role_versions SET status = 'retired' WHERE builtin_key = 'data_analyst'",
                    [],
                )
                .expect("retire built-in version");
        }
        let retired = fx
            .builtin
            .adopt(
                "cid-retired",
                &json!({
                    "job_key": "data_analyst",
                    "team_version_id": team_version_id,
                    "idempotency_key": key("retired"),
                }),
            )
            .expect_err("retired built-in version must be refused");
        assert_eq!(retired.code, "IPC_INVALID_ARGUMENT");
        assert!(
            retired.message.contains("retired"),
            "unexpected retired message: {}",
            retired.message
        );
        assert_no_dirty_rows("retired");

        // 5. Team version that is no longer a draft.
        {
            let connection = rusqlite::Connection::open(&fx.db_path).expect("open db");
            connection
                .execute(
                    "UPDATE team_versions SET status = 'published' WHERE team_version_id = ?1",
                    [team_version_id.as_str()],
                )
                .expect("publish team version");
        }
        let non_draft = fx
            .builtin
            .adopt(
                "cid-non-draft",
                &json!({
                    "job_key": "ui_ux_designer",
                    "team_version_id": team_version_id,
                    "idempotency_key": key("non-draft"),
                }),
            )
            .expect_err("non-draft team version must be refused");
        assert_eq!(non_draft.code, "IPC_INVALID_ARGUMENT");
        assert!(
            non_draft.message.contains("not in draft state"),
            "unexpected non-draft message: {}",
            non_draft.message
        );
        assert_no_dirty_rows("non-draft");

        // 6. Unknown team version.
        let missing_team = fx
            .builtin
            .adopt(
                "cid-missing-team",
                &json!({
                    "job_key": "ui_ux_designer",
                    "team_version_id": "tv-missing-team-0001",
                    "idempotency_key": key("missing-team"),
                }),
            )
            .expect_err("unknown team version must be refused");
        assert_eq!(missing_team.code, "IPC_INVALID_ARGUMENT");
        assert!(
            missing_team.message.contains("team version not found"),
            "unexpected missing-team message: {}",
            missing_team.message
        );
        assert_no_dirty_rows("missing-team");

        // None of the refused calls occupied an idempotency key.
        let idempotency_after: i64 = rusqlite::Connection::open(&fx.db_path)
            .expect("open db")
            .query_row(
                "SELECT COUNT(*) FROM command_idempotency WHERE command_name = 'builtinJob.adopt'",
                [],
                |row| row.get(0),
            )
            .expect("count idempotency");
        assert_eq!(
            idempotency_after, idempotency_before,
            "refused builtinJob.adopt calls must not write idempotency rows"
        );
    }

    #[test]
    fn s3_i_adopt_idempotency_replays_conflicts_and_never_squats_rejected_keys() {
        let fx = migrated("idem");
        let (_team_id, team_version_id) = create_team(&fx, "idem", vec![]);
        let original_key = key("idem-original");
        let params = json!({
            "job_key": "product_manager",
            "team_version_id": team_version_id,
            "idempotency_key": original_key,
        });
        let first = fx
            .builtin
            .adopt("cid-idem-first", &params)
            .expect("first builtinJob.adopt");
        let employees_after_first = count(&fx.db_path, "employee_profiles");
        let members_after_first = count(&fx.db_path, "team_version_members");

        // Same key + same body replays the stored result without new rows.
        let replay = fx
            .builtin
            .adopt("cid-idem-replay", &params)
            .expect("idempotent replay");
        assert_eq!(replay, first);
        assert_eq!(
            count(&fx.db_path, "employee_profiles"),
            employees_after_first
        );
        assert_eq!(
            count(&fx.db_path, "team_version_members"),
            members_after_first
        );

        // Same key + different body is an idempotency conflict.
        let conflict = fx
            .builtin
            .adopt(
                "cid-idem-conflict",
                &json!({
                    "job_key": "ui_ux_designer",
                    "team_version_id": team_version_id,
                    "idempotency_key": original_key,
                }),
            )
            .expect_err("same key with a different body must conflict");
        assert_eq!(conflict.code, "IDEMPOTENCY_CONFLICT");
        assert_eq!(
            count(&fx.db_path, "employee_profiles"),
            employees_after_first
        );

        // A refused call must not squat its key: refuse first (team not draft),
        // then the same key + same body succeeds once the team is draft again.
        let (_team_b_id, team_b_version) = create_team(&fx, "idem-b", vec![]);
        {
            let connection = rusqlite::Connection::open(&fx.db_path).expect("open db");
            connection
                .execute(
                    "UPDATE team_versions SET status = 'published' WHERE team_version_id = ?1",
                    [team_b_version.as_str()],
                )
                .expect("publish team B version");
        }
        let refused_key = key("idem-refused");
        let refused_body = json!({
            "job_key": "frontend_engineer",
            "team_version_id": team_b_version,
            "idempotency_key": refused_key,
        });
        let refusal = fx
            .builtin
            .adopt("cid-idem-refused", &refused_body)
            .expect_err("published team must be refused");
        assert_eq!(refusal.code, "IPC_INVALID_ARGUMENT");
        assert_eq!(
            probe_idempotency_rows(&fx.db_path, &refused_key),
            0,
            "a refused call must not occupy its idempotency key"
        );
        {
            let connection = rusqlite::Connection::open(&fx.db_path).expect("open db");
            connection
                .execute(
                    "UPDATE team_versions SET status = 'draft' WHERE team_version_id = ?1",
                    [team_b_version.as_str()],
                )
                .expect("restore team B draft");
        }
        let recovered = fx
            .builtin
            .adopt("cid-idem-recovered", &refused_body)
            .expect("same key must succeed once the precondition holds");
        assert_eq!(recovered["job_key"], "frontend_engineer");
        assert_eq!(
            probe_idempotency_rows(&fx.db_path, &refused_key),
            1,
            "the successful call owns its idempotency row"
        );
        let employees_after_recovered = count(&fx.db_path, "employee_profiles");
        assert_eq!(employees_after_recovered, employees_after_first + 1);

        // A duplicate-adoption refusal also leaves the key free: the same key
        // can then carry a different, valid adoption request.
        let duplicate_key = key("idem-duplicate");
        let duplicate = fx
            .builtin
            .adopt(
                "cid-idem-dup",
                &json!({
                    "job_key": "frontend_engineer",
                    "team_version_id": team_b_version,
                    "idempotency_key": duplicate_key,
                }),
            )
            .expect_err("duplicate adoption must be refused");
        assert_eq!(duplicate.code, "IPC_INVALID_ARGUMENT");
        assert!(duplicate.message.contains("already adopted"));
        assert_eq!(
            probe_idempotency_rows(&fx.db_path, &duplicate_key),
            0,
            "a duplicate-adoption refusal must not occupy the key"
        );
        let reused = fx
            .builtin
            .adopt(
                "cid-idem-reused",
                &json!({
                    "job_key": "data_analyst",
                    "team_version_id": team_b_version,
                    "idempotency_key": duplicate_key,
                }),
            )
            .expect("the free key must work for a different valid adoption");
        assert_eq!(reused["job_key"], "data_analyst");
        assert_eq!(
            count(&fx.db_path, "employee_profiles"),
            employees_after_recovered + 1
        );
    }

    #[test]
    fn s3_i_adopt_rejects_invalid_arguments_before_touching_the_database() {
        let fx = migrated("args");
        let (_team_id, team_version_id) = create_team(&fx, "args", vec![]);
        let employees_before = count(&fx.db_path, "employee_profiles");
        let check = |result: Result<Value, DbCommandError>, fragment: &str, label: &str| {
            let error = result.expect_err(label);
            assert_eq!(
                error.code, "IPC_INVALID_ARGUMENT",
                "{label}: {}",
                error.message
            );
            assert!(
                error.message.contains(fragment),
                "{label}: expected {fragment:?} in {:?}",
                error.message
            );
        };
        check(
            fx.builtin.adopt("cid-args-1", &json!("not an object")),
            "requires an object",
            "non-object",
        );
        check(
            fx.builtin.adopt(
                "cid-args-2",
                &json!({
                    "job_key": "product_manager",
                    "team_version_id": team_version_id,
                    "idempotency_key": key("args"),
                    "extra": true,
                }),
            ),
            "undeclared field",
            "extra field",
        );
        check(
            fx.builtin.adopt(
                "cid-args-3",
                &json!({
                    "job_key": "product_manager",
                    "team_version_id": team_version_id,
                }),
            ),
            "idempotency_key",
            "missing idempotency_key",
        );
        check(
            fx.builtin.adopt(
                "cid-args-4",
                &json!({
                    "job_key": "product_manager",
                    "idempotency_key": key("args"),
                }),
            ),
            "team_version_id",
            "missing team_version_id",
        );
        check(
            fx.builtin.adopt(
                "cid-args-5",
                &json!({
                    "team_version_id": team_version_id,
                    "idempotency_key": key("args"),
                }),
            ),
            "requires job_key or role_version_id",
            "missing selectors",
        );
        check(
            fx.builtin.adopt(
                "cid-args-6",
                &json!({
                    "job_key": "no_such_builtin_job",
                    "team_version_id": team_version_id,
                    "idempotency_key": key("args"),
                }),
            ),
            "unknown builtin job",
            "unknown job_key",
        );
        check(
            fx.builtin.adopt(
                "cid-args-7",
                &json!({
                    "job_key": "product_manager",
                    "role_version_id": "builtin:ui_ux_designer:v1",
                    "team_version_id": team_version_id,
                    "idempotency_key": key("args"),
                }),
            ),
            "do not identify the same built-in job version",
            "mismatched selectors",
        );
        assert_eq!(
            count(&fx.db_path, "employee_profiles"),
            employees_before,
            "argument refusals must not create employees"
        );
    }

    #[test]
    fn s3_i_adopt_transaction_rolls_back_on_mid_write_failure() {
        let fx = migrated("rollback");
        let (_team_id, team_version_id) = create_team(&fx, "rollback", vec![]);
        let tables = [
            "employee_profiles",
            "employee_role_qualifications",
            "team_version_members",
            "team_member_role_qualifications",
        ];
        let baseline: Vec<i64> = tables
            .iter()
            .map(|table| count(&fx.db_path, table))
            .collect();
        assert_eq!(
            baseline,
            vec![0, 0, 0, 0],
            "a fresh migrated database starts with no employee/team rows"
        );

        // Force the fourth and final INSERT (team_member_role_qualifications)
        // to abort, after the first three INSERTs have already executed inside
        // the same transaction.
        let connection = rusqlite::Connection::open(&fx.db_path).expect("open db");
        connection
            .execute(
                "CREATE TRIGGER s3i_fail_member_qual \
                 BEFORE INSERT ON team_member_role_qualifications \
                 BEGIN SELECT RAISE(ABORT, 'forced mid-transaction failure'); END",
                [],
            )
            .expect("create mid-write failure trigger");

        let failed_key = key("rollback-midwrite");
        let params = json!({
            "job_key": "product_manager",
            "team_version_id": team_version_id,
            "idempotency_key": failed_key,
        });
        let error = fx
            .builtin
            .adopt("cid-rollback-fail", &params)
            .expect_err("the trigger must fail the final INSERT and the whole transaction");
        assert_eq!(
            error.code, "DB_EVENT_APPEND_FAILED",
            "unexpected mapped code: {} ({})",
            error.code, error.message
        );
        assert!(
            error.message.contains("forced mid-transaction failure"),
            "unexpected failure message: {}",
            error.message
        );

        // Steps 1-3 inserted rows inside the transaction, but the rollback must
        // leave all four tables at the baseline (no half-written dirty rows).
        let after_failure: Vec<i64> = tables
            .iter()
            .map(|table| count(&fx.db_path, table))
            .collect();
        assert_eq!(
            after_failure, baseline,
            "a mid-transaction failure must roll back all four tables to baseline"
        );

        // The failed call records its idempotency row as failed (not completed)
        // with the mapped failure JSON.
        let scoped =
            scoped_idempotency_key(METHOD, &target_scope_for_path(&fx.db_path), &failed_key);
        let (state, response_json): (String, Option<String>) = connection
            .query_row(
                "SELECT state, response_json FROM command_idempotency WHERE idempotency_key = ?1",
                [scoped.as_str()],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .expect("failed adopt must keep its idempotency row");
        assert_eq!(state, "failed", "rollback must be recorded as failed");
        let stored_failure: Value =
            serde_json::from_str(response_json.as_deref().expect("failed response_json"))
                .expect("failed response_json must be JSON");
        assert_eq!(stored_failure["code"], "DB_EVENT_APPEND_FAILED");
        assert_eq!(stored_failure["retryable"], true);

        // Drop the trigger and retry with the very same idempotency_key + body:
        // a `failed` row is not a completed replay, so the retry re-begins the
        // idempotency row and succeeds, creating exactly one row per table.
        connection
            .execute("DROP TRIGGER s3i_fail_member_qual", [])
            .expect("drop failure trigger");
        let retried = fx
            .builtin
            .adopt("cid-rollback-retry", &params)
            .expect("retry with the same key must succeed after the trigger is gone");
        assert_eq!(retried["job_key"], "product_manager");
        assert_eq!(retried["role_id"], "builtin:product_manager");
        assert_eq!(retried["team_version_id"], team_version_id);
        let after_retry: Vec<i64> = tables
            .iter()
            .map(|table| count(&fx.db_path, table))
            .collect();
        assert_eq!(
            after_retry,
            vec![1, 1, 1, 1],
            "the successful retry must create exactly one row in each table"
        );
        let (retry_state, retry_response): (String, Option<String>) = connection
            .query_row(
                "SELECT state, response_json FROM command_idempotency WHERE idempotency_key = ?1",
                [scoped.as_str()],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .expect("retried adopt idempotency row");
        assert_eq!(retry_state, "completed");
        let stored_result: Value =
            serde_json::from_str(retry_response.as_deref().expect("completed response_json"))
                .expect("completed response_json must be JSON");
        assert_eq!(stored_result, retried);
    }

    fn count_where(db_path: &std::path::Path, sql: &str, param: &str) -> i64 {
        let connection = rusqlite::Connection::open(db_path).expect("open db");
        connection
            .query_row(sql, [param], |row| row.get(0))
            .expect("count with param")
    }

    fn probe_remove_member_idempotency_rows(db_path: &std::path::Path, key: &str) -> i64 {
        let scoped =
            scoped_idempotency_key("team.removeMember", &target_scope_for_path(db_path), key);
        count_where(
            db_path,
            "SELECT COUNT(*) FROM command_idempotency WHERE idempotency_key = ?1",
            &scoped,
        )
    }

    #[test]
    fn s4_i_builtin_job_list_returns_ten_jobs_with_three_sections() {
        let fx = migrated("s4i-list");
        let listed = fx
            .builtin
            .list("cid-s4i-list", &json!({}))
            .expect("builtinJob.list");
        let items = listed["items"].as_array().expect("items array");
        assert_eq!(items.len(), 10, "all ten built-in jobs must be listed");
        assert_eq!(
            listed.as_object().unwrap().len(),
            1,
            "BuiltinJobList has only items"
        );

        let manual: Value =
            serde_json::from_str(include_str!("../../../data/builtin-jobs/v1.0.0.json"))
                .expect("built-in job manual JSON");
        let mut manual_by_key = std::collections::BTreeMap::new();
        for job in manual.as_array().expect("manual array") {
            manual_by_key.insert(job["job_key"].as_str().unwrap().to_string(), job.clone());
        }
        assert_eq!(manual_by_key.len(), 10);

        let mut keys = Vec::new();
        for item in items {
            let object = item.as_object().expect("item object");
            assert_eq!(
                object.len(),
                13,
                "BuiltinJobView must expose exactly its 13 declared fields"
            );
            let job_key = item["job_key"].as_str().unwrap().to_string();
            keys.push(job_key.clone());
            let source = manual_by_key
                .get(&job_key)
                .unwrap_or_else(|| panic!("listed job {job_key} is not in the manual"));
            assert_eq!(item["name"], source["name"]);
            assert_eq!(item["role_id"], format!("builtin:{job_key}"));
            assert_eq!(item["role_version_id"], format!("builtin:{job_key}:v1"));
            assert_eq!(item["role_status"], "published");
            assert_eq!(item["version_status"], "published");
            assert_eq!(item["definition"], source["definition"]);
            assert_eq!(item["responsibility"], source["responsibility"]);
            assert_eq!(item["prompt"], source["prompt"]);
            assert_eq!(item["execution_rules"], source["execution_rules"]);
            assert_eq!(item["skill_catalog"], source["skill_catalog"]);
            assert!(!item["prompt"].as_str().unwrap().is_empty());
            assert!(!item["execution_rules"].as_str().unwrap().is_empty());
            assert!(!item["skill_catalog"].as_str().unwrap().is_empty());
            let skills = item["skills"].as_array().expect("skills array");
            let capabilities = item["capability_requirements"]
                .as_array()
                .expect("capability_requirements array");
            assert!(!skills.is_empty(), "{job_key}: skills must not be empty");
            assert!(
                !capabilities.is_empty(),
                "{job_key}: capability_requirements must not be empty"
            );
            assert!(skills.iter().all(|entry| entry.is_string()));
            assert!(capabilities.iter().all(|entry| entry.is_string()));

            // The wire row equals the persisted latest role_versions row.
            let connection = rusqlite::Connection::open(&fx.db_path).expect("open db");
            let (name, description, prompt, rules, catalog): (
                String,
                String,
                String,
                String,
                String,
            ) = connection
                .query_row(
                    "SELECT rd.name, rv.description, rv.prompt, rv.execution_rules, rv.skill_catalog \
                     FROM role_versions rv JOIN role_definitions rd ON rd.role_id = rv.role_id \
                     WHERE rv.builtin_key = ?1 ORDER BY rv.version_no DESC LIMIT 1",
                    [job_key.as_str()],
                    |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?)),
                )
                .expect("persisted built-in job row");
            assert_eq!(item["name"], name);
            assert_eq!(item["definition"], description);
            assert_eq!(item["prompt"], prompt);
            assert_eq!(item["execution_rules"], rules);
            assert_eq!(item["skill_catalog"], catalog);
        }
        let mut sorted = keys.clone();
        sorted.sort();
        assert_eq!(keys, sorted, "builtinJob.list must order by job_key ASC");
        assert_eq!(keys.first().map(String::as_str), Some("backend_engineer"));

        // page_size is honored (ListRequest: 1..=500) and defaults to all rows.
        let paged = fx
            .builtin
            .list(
                "cid-s4i-list-paged",
                &json!({"page_size": 3, "cursor": null}),
            )
            .expect("builtinJob.list with page_size");
        assert_eq!(paged["items"].as_array().unwrap().len(), 3);
        let full = fx
            .builtin
            .list("cid-s4i-list-500", &json!({"page_size": 500}))
            .expect("builtinJob.list with max page_size");
        assert_eq!(full["items"].as_array().unwrap().len(), 10);

        // A newer version_no row becomes the listed job (one row per key).
        {
            let connection = rusqlite::Connection::open(&fx.db_path).expect("open db");
            connection
                .execute(
                    "INSERT INTO role_versions \
                     (role_version_id, role_id, version_no, description, responsibility, skills_json, \
                      capability_requirements_json, input_schema_json, output_schema_json, \
                      acceptance_rules_json, status, created_at, prompt, execution_rules, \
                      skill_catalog, builtin_key) \
                     VALUES ('builtin:product_manager:v2', 'builtin:product_manager', 2, \
                      'v2 definition', 'v2 responsibility', '[\"skill-v2\"]', '[\"cap-v2\"]', \
                      '{}', '{}', '[]', 'published', '2026-12-22T00:00:00Z', 'v2 prompt', \
                      'v2 rules', 'v2 catalog', 'product_manager')",
                    [],
                )
                .expect("insert v2 built-in version");
        }
        let relisted = fx
            .builtin
            .list("cid-s4i-list-v2", &json!({}))
            .expect("builtinJob.list after v2");
        let relisted_items = relisted["items"].as_array().unwrap();
        assert_eq!(relisted_items.len(), 10, "still one row per builtin_key");
        let v2 = relisted_items
            .iter()
            .find(|item| item["job_key"] == "product_manager")
            .expect("product_manager still listed");
        assert_eq!(v2["role_version_id"], "builtin:product_manager:v2");
        assert_eq!(v2["prompt"], "v2 prompt");
        assert_eq!(v2["execution_rules"], "v2 rules");
        assert_eq!(v2["skill_catalog"], "v2 catalog");
        assert_eq!(v2["skills"], json!(["skill-v2"]));
        assert_eq!(v2["capability_requirements"], json!(["cap-v2"]));
        assert_eq!(v2["definition"], "v2 definition");

        // Unreadable JSON columns fall back to an empty array.
        {
            let connection = rusqlite::Connection::open(&fx.db_path).expect("open db");
            connection
                .execute(
                    "UPDATE role_versions SET skills_json = 'not json', \
                     capability_requirements_json = '{\"not\":\"array\"}' \
                     WHERE role_version_id = 'builtin:product_manager:v2'",
                    [],
                )
                .expect("corrupt array columns");
        }
        let corrupted = fx
            .builtin
            .list("cid-s4i-list-corrupt", &json!({}))
            .expect("builtinJob.list with corrupt arrays");
        let v2 = corrupted["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|item| item["job_key"] == "product_manager")
            .expect("product_manager listed");
        assert_eq!(v2["skills"], json!([]));
        assert_eq!(v2["capability_requirements"], json!([]));

        // Argument validation mirrors ListRequest.
        let check = |result: Result<Value, DbCommandError>, fragment: &str, label: &str| {
            let error = result.expect_err(label);
            assert_eq!(
                error.code, "IPC_INVALID_ARGUMENT",
                "{label}: unexpected code ({})",
                error.message
            );
            assert!(
                error.message.contains(fragment),
                "{label}: expected {fragment:?} in {:?}",
                error.message
            );
        };
        check(
            fx.builtin.list("cid-s4i-list-1", &json!("not an object")),
            "requires an object",
            "non-object",
        );
        check(
            fx.builtin.list("cid-s4i-list-2", &json!({"unknown": true})),
            "undeclared field",
            "unknown field",
        );
        check(
            fx.builtin.list("cid-s4i-list-3", &json!({"page_size": 0})),
            "page_size",
            "page_size 0",
        );
        check(
            fx.builtin
                .list("cid-s4i-list-4", &json!({"page_size": 501})),
            "page_size",
            "page_size 501",
        );
        check(
            fx.builtin
                .list("cid-s4i-list-5", &json!({"page_size": "5"})),
            "page_size",
            "page_size string",
        );
        check(
            fx.builtin.list("cid-s4i-list-6", &json!({"cursor": 7})),
            "cursor",
            "cursor number",
        );
        // The read-only catalog never writes idempotency rows.
        let idem_rows: i64 = rusqlite::Connection::open(&fx.db_path)
            .expect("open db")
            .query_row(
                "SELECT COUNT(*) FROM command_idempotency WHERE command_name = 'builtinJob.list'",
                [],
                |row| row.get(0),
            )
            .expect("count idempotency rows");
        assert_eq!(idem_rows, 0);
    }

    #[test]
    fn s4_i_team_get_members_and_remove_member_keep_employee_and_templates() {
        let fx = migrated("s4i-remove");
        let (team_id, team_version_id) = create_team(&fx, "s4i-remove", vec![]);
        // An empty draft team still reports an empty `members` array.
        let empty = fx
            .assets
            .get(
                AssetKind::Team,
                "cid-s4i-team-get-empty",
                &json!({"id": team_id}),
            )
            .expect("team.get empty");
        assert_eq!(empty["members"], json!([]));

        // A plain employee (no role qualification) and an adopted built-in job
        // live in the same draft team so nullable and non-null role fields are
        // both exercised.
        let plain = fx
            .employees
            .create(
                "cid-s4i-emp-plain",
                &json!({
                    "display_name": "Plain Member",
                    "idempotency_key": key("s4i-emp-plain"),
                }),
            )
            .expect("employee.create");
        let plain_employee_id = plain["employee_id"].as_str().unwrap().to_string();
        let (mixed_team_id, mixed_team_version) = create_team(
            &fx,
            "s4i-remove-mixed",
            vec![json!({"employee_id": plain_employee_id, "priority": 10})],
        );
        let adopted = fx
            .builtin
            .adopt(
                "cid-s4i-adopt",
                &json!({
                    "job_key": "backend_engineer",
                    "team_version_id": mixed_team_version,
                    "idempotency_key": key("s4i-adopt"),
                }),
            )
            .expect("builtinJob.adopt");
        let employee_id = adopted["employee_id"].as_str().unwrap().to_string();
        let team_member_id = adopted["team_member_id"].as_str().unwrap().to_string();

        // team.get carries `members` ordered by priority ASC, team_member_id ASC.
        let got = fx
            .assets
            .get(
                AssetKind::Team,
                "cid-s4i-team-get-members",
                &json!({"id": mixed_team_id}),
            )
            .expect("team.get with members");
        let members = got["members"].as_array().expect("members array");
        assert_eq!(members.len(), 2);
        assert_eq!(members[0].as_object().unwrap().len(), 10);
        assert_eq!(members[0]["employee_id"], plain_employee_id);
        assert_eq!(members[0]["display_name"], "Plain Member");
        assert_eq!(members[0]["priority"], 10);
        assert_eq!(members[0]["is_backup"], false);
        assert_eq!(members[0]["enabled"], true);
        assert!(members[0]["role_version_id"].is_null());
        assert!(members[0]["role_id"].is_null());
        assert!(members[0]["job_key"].is_null());
        assert!(members[0]["role_name"].is_null());
        assert_eq!(members[1].as_object().unwrap().len(), 10);
        assert_eq!(members[1]["team_member_id"], team_member_id);
        assert_eq!(members[1]["employee_id"], employee_id);
        assert_eq!(members[1]["display_name"], "后端开发工程师");
        assert_eq!(members[1]["priority"], 100);
        assert_eq!(members[1]["is_backup"], false);
        assert_eq!(members[1]["enabled"], true);
        assert_eq!(members[1]["role_version_id"], "builtin:backend_engineer:v1");
        assert_eq!(members[1]["role_id"], "builtin:backend_engineer");
        assert_eq!(members[1]["job_key"], "backend_engineer");
        assert_eq!(members[1]["role_name"], "后端开发工程师");

        // Only team.get is widened: team.list rows and non-team gets stay as-is.
        let listed = fx
            .assets
            .list(AssetKind::Team, "cid-s4i-team-list", &json!({}))
            .expect("team.list");
        for item in listed["items"].as_array().unwrap() {
            assert!(
                item.get("members").is_none(),
                "team.list must not be widened by S4-I"
            );
        }
        let role_got = fx
            .assets
            .get(
                AssetKind::Role,
                "cid-s4i-role-get",
                &json!({"id": "builtin:product_manager"}),
            )
            .expect("role.get");
        assert!(role_got.get("members").is_none());

        let tables = [
            "role_definitions",
            "role_versions",
            "employee_profiles",
            "employee_role_qualifications",
            "team_version_members",
            "team_member_role_qualifications",
        ];
        let baseline: Vec<i64> = tables.iter().map(|t| count(&fx.db_path, t)).collect();

        let remove_key = key("s4i-remove");
        let params = json!({
            "team_version_id": mixed_team_version,
            "team_member_id": team_member_id,
            "idempotency_key": remove_key,
        });
        let removed = fx
            .assets
            .remove_member("cid-s4i-remove", &params)
            .expect("team.removeMember");
        assert_eq!(
            removed,
            json!({
                "team_version_id": mixed_team_version,
                "team_member_id": team_member_id,
                "employee_id": employee_id,
                "removed": true,
            })
        );
        assert_eq!(removed.as_object().unwrap().len(), 4);

        // Only the member row and its cascaded role qualification are gone;
        // employee profiles, global role qualifications and built-in templates
        // keep their exact row counts.
        let after: Vec<i64> = tables.iter().map(|t| count(&fx.db_path, t)).collect();
        assert_eq!(
            after[0], baseline[0],
            "role_definitions templates untouched"
        );
        assert_eq!(after[1], baseline[1], "role_versions templates untouched");
        assert_eq!(after[2], baseline[2], "employee_profiles untouched");
        assert_eq!(
            after[3], baseline[3],
            "employee_role_qualifications untouched"
        );
        assert_eq!(
            after[4],
            baseline[4] - 1,
            "team_version_members loses exactly one row"
        );
        assert_eq!(
            after[5],
            baseline[5] - 1,
            "team_member_role_qualifications cascades with the member"
        );
        assert_eq!(
            count_where(
                &fx.db_path,
                "SELECT COUNT(*) FROM team_member_role_qualifications WHERE team_member_id = ?1",
                &team_member_id,
            ),
            0
        );
        assert_eq!(
            count_where(
                &fx.db_path,
                "SELECT COUNT(*) FROM employee_profiles WHERE employee_id = ?1",
                &employee_id,
            ),
            1,
            "the adopted employee profile must survive member removal"
        );

        // The built-in job template can still be adopted into another draft team.
        let (_team_c, team_c_version) = create_team(&fx, "s4i-remove-c", vec![]);
        let readopted = fx
            .builtin
            .adopt(
                "cid-s4i-readopt",
                &json!({
                    "job_key": "backend_engineer",
                    "team_version_id": team_c_version,
                    "idempotency_key": key("s4i-readopt"),
                }),
            )
            .expect("built-in template still adoptable after removal");
        assert_eq!(readopted["role_version_id"], "builtin:backend_engineer:v1");

        // team.get no longer lists the removed member.
        let got_after = fx
            .assets
            .get(
                AssetKind::Team,
                "cid-s4i-team-get-after",
                &json!({"id": mixed_team_id}),
            )
            .expect("team.get after removal");
        let members_after = got_after["members"].as_array().unwrap();
        assert_eq!(members_after.len(), 1);
        assert_eq!(members_after[0]["employee_id"], plain_employee_id);
        assert!(members_after
            .iter()
            .all(|member| member["team_member_id"] != team_member_id));

        // Same key + same body replays the stored result even though the row
        // is already gone, without touching any table again.
        let before_replay: Vec<i64> = tables.iter().map(|t| count(&fx.db_path, t)).collect();
        let replay = fx
            .assets
            .remove_member("cid-s4i-remove-replay", &params)
            .expect("idempotent replay");
        assert_eq!(replay, removed);
        let after_replay: Vec<i64> = tables.iter().map(|t| count(&fx.db_path, t)).collect();
        assert_eq!(after_replay, before_replay);

        // Same key + a different body is an idempotency conflict; the other
        // draft team still holds its (different) member row.
        let conflict = fx
            .assets
            .remove_member(
                "cid-s4i-remove-conflict",
                &json!({
                    "team_version_id": team_version_id,
                    "team_member_id": team_member_id,
                    "idempotency_key": remove_key,
                }),
            )
            .expect_err("same key with a different body must conflict");
        assert_eq!(conflict.code, "IDEMPOTENCY_CONFLICT");
        assert_eq!(
            probe_remove_member_idempotency_rows(&fx.db_path, &remove_key),
            1
        );
    }

    #[test]
    fn s4_i_remove_member_rejections_do_not_squat_the_idempotency_key() {
        let fx = migrated("s4i-remove-reject");
        let (_team_a_id, team_a_version) = create_team(&fx, "s4i-rr-a", vec![]);
        let (team_b_id, team_b_version) = create_team(&fx, "s4i-rr-b", vec![]);
        let adopted = fx
            .builtin
            .adopt(
                "cid-s4i-rr-adopt",
                &json!({
                    "job_key": "qa_engineer",
                    "team_version_id": team_b_version,
                    "idempotency_key": key("s4i-rr-adopt"),
                }),
            )
            .expect("builtinJob.adopt");
        let employee_id = adopted["employee_id"].as_str().unwrap().to_string();
        let team_member_id = adopted["team_member_id"].as_str().unwrap().to_string();

        let members_before = count(&fx.db_path, "team_version_members");
        let quals_before = count(&fx.db_path, "team_member_role_qualifications");
        let check = |result: Result<Value, DbCommandError>, fragment: &str, label: &str| {
            let error = result.expect_err(label);
            assert_eq!(
                error.code, "IPC_INVALID_ARGUMENT",
                "{label}: unexpected code ({})",
                error.message
            );
            assert!(
                error.message.contains(fragment),
                "{label}: expected {fragment:?} in {:?}",
                error.message
            );
        };

        // --- argument shape ---
        check(
            fx.assets
                .remove_member("cid-s4i-rr-1", &json!("not an object")),
            "requires an object",
            "non-object",
        );
        check(
            fx.assets.remove_member(
                "cid-s4i-rr-2",
                &json!({
                    "team_version_id": team_b_version,
                    "team_member_id": team_member_id,
                    "idempotency_key": key("s4i-rr-extra"),
                    "extra": true,
                }),
            ),
            "undeclared field",
            "extra field",
        );
        check(
            fx.assets.remove_member(
                "cid-s4i-rr-3",
                &json!({
                    "team_version_id": team_b_version,
                    "team_member_id": team_member_id,
                }),
            ),
            "idempotency_key",
            "missing idempotency_key",
        );
        check(
            fx.assets.remove_member(
                "cid-s4i-rr-4",
                &json!({
                    "team_version_id": team_b_version,
                    "team_member_id": team_member_id,
                    "idempotency_key": "",
                }),
            ),
            "idempotency_key",
            "empty idempotency_key",
        );
        check(
            fx.assets.remove_member(
                "cid-s4i-rr-5",
                &json!({
                    "team_member_id": team_member_id,
                    "idempotency_key": key("s4i-rr-no-team"),
                }),
            ),
            "team_version_id",
            "missing team_version_id",
        );
        check(
            fx.assets.remove_member(
                "cid-s4i-rr-6",
                &json!({
                    "team_version_id": team_b_version,
                    "idempotency_key": key("s4i-rr-no-member"),
                }),
            ),
            "team_member_id",
            "missing team_member_id",
        );
        check(
            fx.assets.remove_member(
                "cid-s4i-rr-7",
                &json!({
                    "team_version_id": " ",
                    "team_member_id": team_member_id,
                    "idempotency_key": key("s4i-rr-blank-team"),
                }),
            ),
            "team_version_id must not be empty",
            "blank team_version_id",
        );
        check(
            fx.assets.remove_member(
                "cid-s4i-rr-8",
                &json!({
                    "team_version_id": team_b_version,
                    "team_member_id": "",
                    "idempotency_key": key("s4i-rr-blank-member"),
                }),
            ),
            "team_member_id must not be empty",
            "blank team_member_id",
        );

        // --- unknown team version ---
        let missing_team_key = key("s4i-rr-missing-team");
        check(
            fx.assets.remove_member(
                "cid-s4i-rr-9",
                &json!({
                    "team_version_id": "tv-missing-team-0001",
                    "team_member_id": team_member_id,
                    "idempotency_key": missing_team_key,
                }),
            ),
            "team version not found",
            "unknown team version",
        );
        assert_eq!(
            probe_remove_member_idempotency_rows(&fx.db_path, &missing_team_key),
            0
        );

        // --- member does not belong to this (draft) team version ---
        let foreign_key = key("s4i-rr-foreign");
        check(
            fx.assets.remove_member(
                "cid-s4i-rr-10",
                &json!({
                    "team_version_id": team_a_version,
                    "team_member_id": team_member_id,
                    "idempotency_key": foreign_key,
                }),
            ),
            "team member not found in this team version",
            "member from another team version",
        );
        assert_eq!(
            probe_remove_member_idempotency_rows(&fx.db_path, &foreign_key),
            0
        );
        let missing_member_key = key("s4i-rr-missing-member");
        check(
            fx.assets.remove_member(
                "cid-s4i-rr-11",
                &json!({
                    "team_version_id": team_b_version,
                    "team_member_id": "tm-does-not-exist-0001",
                    "idempotency_key": missing_member_key,
                }),
            ),
            "team member not found in this team version",
            "unknown team member",
        );
        assert_eq!(
            probe_remove_member_idempotency_rows(&fx.db_path, &missing_member_key),
            0
        );

        // --- non-draft team version ---
        fx.assets
            .publish(
                AssetKind::Team,
                "cid-s4i-rr-publish",
                &json!({
                    "asset_id": team_b_id,
                    "draft_version_id": team_b_version,
                    "idempotency_key": key("s4i-rr-publish"),
                }),
            )
            .expect("team.publish");
        let non_draft_key = key("s4i-rr-non-draft");
        let non_draft_body = json!({
            "team_version_id": team_b_version,
            "team_member_id": team_member_id,
            "idempotency_key": non_draft_key,
        });
        check(
            fx.assets.remove_member("cid-s4i-rr-12", &non_draft_body),
            "not in draft state",
            "non-draft team version",
        );
        assert_eq!(
            probe_remove_member_idempotency_rows(&fx.db_path, &non_draft_key),
            0,
            "a non-draft refusal must not occupy the key"
        );

        // Every refusal left the rows untouched.
        assert_eq!(count(&fx.db_path, "team_version_members"), members_before);
        assert_eq!(
            count(&fx.db_path, "team_member_role_qualifications"),
            quals_before
        );

        // Restore draft and reuse the exact refused key + body: it must now
        // succeed, proving the refusal never occupied the key.
        {
            let connection = rusqlite::Connection::open(&fx.db_path).expect("open db");
            connection
                .execute(
                    "UPDATE team_versions SET status = 'draft' WHERE team_version_id = ?1",
                    [team_b_version.as_str()],
                )
                .expect("restore draft status");
        }
        let recovered = fx
            .assets
            .remove_member("cid-s4i-rr-recovered", &non_draft_body)
            .expect("same key must succeed once the team is draft again");
        assert_eq!(
            recovered,
            json!({
                "team_version_id": team_b_version,
                "team_member_id": team_member_id,
                "employee_id": employee_id,
                "removed": true,
            })
        );
        assert_eq!(
            probe_remove_member_idempotency_rows(&fx.db_path, &non_draft_key),
            1
        );
        assert_eq!(
            count(&fx.db_path, "team_version_members"),
            members_before - 1
        );
        assert_eq!(
            count(&fx.db_path, "team_member_role_qualifications"),
            quals_before - 1
        );
    }
}
