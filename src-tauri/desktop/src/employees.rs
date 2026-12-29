//! M2 D2 employee runtime (`employee.create/list/get/disable`).
//!
//! Writes the already-existing `employee_profiles` and
//! `employee_role_qualifications` tables (migrations/0001_initial.sql) —
//! **no new migration, no DDL change and no contract change**. Mutations ride
//! the same frozen idempotency primitives as work items and assets; no
//! employee event is declared in contracts/events.yaml, so rows are the fact.

use std::path::PathBuf;

use maestro_infrastructure::sqlite::{Db, DbConfig, DbError, DbErrorCode};
use serde_json::{json, Value};

use crate::db::{
    begin_persistent, finish_persistent, read_idempotency_row, request_hash,
    scoped_idempotency_key, target_scope_for_path, DbCommandError, STATE_COMPLETED,
};
use crate::runtime::{now_ms, rfc3339_from_ms};

const LIST_LIMIT: i64 = 100;

/// Employee command access for one daemon instance.
pub struct EmployeeRuntime {
    db_path: PathBuf,
    instance_id: String,
}

impl EmployeeRuntime {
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

    pub fn create(&self, correlation_id: &str, params: &Value) -> Result<Value, DbCommandError> {
        const ALLOWED: [&str; 5] = [
            "display_name",
            "description",
            "skill_tags",
            "role_ids",
            "idempotency_key",
        ];
        let object = params
            .as_object()
            .ok_or_else(|| invalid(correlation_id, "employee.create requires an object"))?;
        if let Some(extra) = object.keys().find(|key| !ALLOWED.contains(&key.as_str())) {
            return Err(invalid(
                correlation_id,
                &format!("EmployeeCreate has an undeclared field: {extra}"),
            ));
        }
        let display_name = required_str(object, "display_name", correlation_id)?;
        if display_name.trim().is_empty() {
            return Err(invalid(correlation_id, "display_name must not be empty"));
        }
        if display_name.len() > 200 {
            return Err(invalid(
                correlation_id,
                "display_name exceeds 200 characters",
            ));
        }
        let key = required_str(object, "idempotency_key", correlation_id)?;
        if key.trim().is_empty() {
            return Err(invalid(correlation_id, "idempotency_key must not be empty"));
        }
        let skill_tags = string_array(object, "skill_tags", correlation_id)?;
        let role_ids = string_array(object, "role_ids", correlation_id)?;
        let description = object
            .get("description")
            .and_then(Value::as_str)
            .unwrap_or("");

        let Some(db) = self.open() else {
            return Err(self.unavailable(correlation_id));
        };
        // I2-T01: declared roles must exist (real FK target for
        // employee_role_qualifications), otherwise the team-member subset chain
        // would inherit a phantom global qualification.
        for role_id in &role_ids {
            if role_id.trim().is_empty() {
                return Err(invalid(
                    correlation_id,
                    "role_ids must not contain an empty role_id",
                ));
            }
            let exists = db
                .with(|connection| {
                    connection
                        .query_row(
                            "SELECT 1 FROM role_definitions WHERE role_id = ?1",
                            [role_id],
                            |_| Ok(()),
                        )
                        .map(|_| true)
                        .or_else(|error| match error {
                            rusqlite::Error::QueryReturnedNoRows => Ok(false),
                            other => Err(DbError::sqlite(
                                DbErrorCode::EventReadFailed,
                                "role lookup",
                                other,
                            )),
                        })
                })
                .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
            if !exists {
                return Err(invalid(
                    correlation_id,
                    "role_ids references a role that does not exist",
                ));
            }
        }

        let scope = target_scope_for_path(&self.db_path);
        let scoped = scoped_idempotency_key("employee.create", &scope, key);
        let business = json!({
            "display_name": display_name,
            "description": description,
            "skill_tags": skill_tags,
            "role_ids": role_ids,
        });
        let hash = request_hash(business);
        match read_idempotency_row(&db, &scoped) {
            Ok(Some(row)) => {
                if row.request_hash != hash {
                    return Err(DbCommandError::conflict(
                        "same idempotency_key was used with a different employee.create request",
                        false,
                        correlation_id,
                    ));
                }
                if row.state == STATE_COMPLETED {
                    let Some(response) = row.response_json else {
                        return Err(DbCommandError::new(
                            "IPC_ERROR",
                            "completed employee.create has no stored result",
                            true,
                            correlation_id,
                        ));
                    };
                    let stored: Value =
                        serde_json::from_str(response.as_str()).map_err(|error| {
                            DbCommandError::new(
                                "IPC_ERROR",
                                format!("stored employee.create result is unreadable: {error}"),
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
        if let Err(error) = begin_persistent(&db, &scoped, "employee.create", &hash) {
            return Err(DbCommandError::from_db(error, correlation_id));
        }

        let now = rfc3339_from_ms(now_ms());
        let salt = format!("{:016x}", now_ms() ^ hash_salt(&self.instance_id));
        let employee_id = format!("employee-{salt}");
        let written = db.with_mut(|connection| {
            let tx = connection
                .transaction()
                .map_err(|error| DbError::sqlite(DbErrorCode::EventAppendFailed, "begin tx", error))?;
            tx.execute(
                "INSERT INTO employee_profiles (employee_id, display_name, description, skill_tags_json, enabled, created_at, updated_at) \
                 VALUES (?1, ?2, ?3, ?4, 1, ?5, ?5) ON CONFLICT(employee_id) DO NOTHING",
                rusqlite::params![
                    employee_id,
                    display_name,
                    description,
                    Value::Array(skill_tags.iter().map(|v| json!(v)).collect()).to_string(),
                    now
                ],
            )
            .map_err(|e| DbError::sqlite(DbErrorCode::EventAppendFailed, "insert employee", e))?;
            for role_id in &role_ids {
                tx.execute(
                    "INSERT INTO employee_role_qualifications (employee_id, role_id, qualification_source, granted_at) \
                     VALUES (?1, ?2, 'profile', ?3) ON CONFLICT(employee_id, role_id) DO NOTHING",
                    rusqlite::params![employee_id, role_id, now],
                )
                .map_err(|e| {
                    DbError::sqlite(
                        DbErrorCode::EventAppendFailed,
                        "insert employee role qualification",
                        e,
                    )
                })?;
            }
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
            let _ = finish_persistent(&db, &scoped, "employee.create", &hash, &failure, "failed");
            return Err(DbCommandError::from_db(error, correlation_id));
        }

        let response = json!({
            "employee_id": employee_id,
            "display_name": display_name,
            "status": "active",
            "role_ids": role_ids,
            "version": 1,
        });
        let response_text = response.to_string();
        if let Err(error) = finish_persistent(
            &db,
            &scoped,
            "employee.create",
            &hash,
            &response_text,
            STATE_COMPLETED,
        ) {
            return Err(DbCommandError::from_db(error, correlation_id));
        }
        Ok(response)
    }

    pub fn list(&self, correlation_id: &str, params: &Value) -> Result<Value, DbCommandError> {
        let object = params
            .as_object()
            .ok_or_else(|| invalid(correlation_id, "list requires an object"))?;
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
            page_size = size.min(LIST_LIMIT);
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
                        "SELECT employee_id, display_name, enabled FROM employee_profiles \
                         ORDER BY created_at ASC, employee_id ASC LIMIT ?1",
                    )
                    .map_err(|e| {
                        DbError::sqlite(DbErrorCode::EventReadFailed, "prepare list", e)
                    })?;
                let mapped = statement
                    .query_map([page_size], |row| {
                        Ok((
                            row.get::<_, String>(0)?,
                            row.get::<_, String>(1)?,
                            row.get::<_, i64>(2)?,
                        ))
                    })
                    .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "query list", e))?;
                let mut out = Vec::new();
                for row in mapped {
                    out.push(row.map_err(|e| {
                        DbError::sqlite(DbErrorCode::EventReadFailed, "read list row", e)
                    })?);
                }
                Ok::<Vec<(String, String, i64)>, DbError>(out)
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        let items: Vec<Value> = rows
            .iter()
            .map(|(id, name, enabled)| employee_view(&db, id, name, *enabled != 0))
            .collect();
        Ok(json!({ "items": items, "next_cursor": Value::Null }))
    }

    pub fn get(&self, correlation_id: &str, params: &Value) -> Result<Value, DbCommandError> {
        let object = params
            .as_object()
            .ok_or_else(|| invalid(correlation_id, "get requires an object"))?;
        for key in object.keys() {
            if key != "id" {
                return Err(invalid(
                    correlation_id,
                    &format!("IdRequest has an undeclared field: {key}"),
                ));
            }
        }
        let id = required_str(object, "id", correlation_id)?;
        if !(8..=128).contains(&id.len()) {
            return Err(invalid(correlation_id, "id must be 8..=128 characters"));
        }
        let Some(db) = self.open() else {
            return Err(self.unavailable(correlation_id));
        };
        let row = db
            .with(|connection| {
                connection
                    .query_row(
                        "SELECT display_name, enabled FROM employee_profiles WHERE employee_id = ?1",
                        [id],
                        |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)),
                    )
                    .map(Some)
                    .or_else(|error| match error {
                        rusqlite::Error::QueryReturnedNoRows => Ok(None),
                        other => Err(DbError::sqlite(
                            DbErrorCode::EventReadFailed,
                            "read employee",
                            other,
                        )),
                    })
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        let Some((name, enabled)) = row else {
            return Err(invalid(correlation_id, "employee id does not exist"));
        };
        Ok(employee_view(&db, id, &name, enabled != 0))
    }

    pub fn disable(&self, correlation_id: &str, params: &Value) -> Result<Value, DbCommandError> {
        const ALLOWED: [&str; 2] = ["id", "idempotency_key"];
        let object = params
            .as_object()
            .ok_or_else(|| invalid(correlation_id, "employee.disable requires an object"))?;
        if let Some(extra) = object.keys().find(|key| !ALLOWED.contains(&key.as_str())) {
            return Err(invalid(
                correlation_id,
                &format!("IdempotentIdRequest has an undeclared field: {extra}"),
            ));
        }
        let id = required_str(object, "id", correlation_id)?;
        if !(8..=128).contains(&id.len()) {
            return Err(invalid(correlation_id, "id must be 8..=128 characters"));
        }
        let key = required_str(object, "idempotency_key", correlation_id)?;
        if key.trim().is_empty() {
            return Err(invalid(correlation_id, "idempotency_key must not be empty"));
        }
        let Some(db) = self.open() else {
            return Err(self.unavailable(correlation_id));
        };
        let exists = db
            .with(|connection| {
                connection
                    .query_row(
                        "SELECT 1 FROM employee_profiles WHERE employee_id = ?1",
                        [id],
                        |_| Ok(()),
                    )
                    .map(|_| true)
                    .or_else(|error| match error {
                        rusqlite::Error::QueryReturnedNoRows => Ok(false),
                        other => Err(DbError::sqlite(
                            DbErrorCode::EventReadFailed,
                            "employee lookup",
                            other,
                        )),
                    })
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        if !exists {
            return Err(invalid(correlation_id, "employee id does not exist"));
        }
        let scope = target_scope_for_path(&self.db_path);
        let scoped = scoped_idempotency_key("employee.disable", &scope, key);
        let business = json!({ "id": id });
        let hash = request_hash(business);
        match read_idempotency_row(&db, &scoped) {
            Ok(Some(row)) => {
                if row.request_hash != hash {
                    return Err(DbCommandError::conflict(
                        "same idempotency_key was used with a different employee.disable request",
                        false,
                        correlation_id,
                    ));
                }
                if row.state == STATE_COMPLETED {
                    let Some(response) = row.response_json else {
                        return Err(DbCommandError::new(
                            "IPC_ERROR",
                            "completed employee.disable has no stored result",
                            true,
                            correlation_id,
                        ));
                    };
                    let stored: Value =
                        serde_json::from_str(response.as_str()).map_err(|error| {
                            DbCommandError::new(
                                "IPC_ERROR",
                                format!("stored employee.disable result is unreadable: {error}"),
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
        if let Err(error) = begin_persistent(&db, &scoped, "employee.disable", &hash) {
            return Err(DbCommandError::from_db(error, correlation_id));
        }
        let now = rfc3339_from_ms(now_ms());
        let updated = db.with_mut(|connection| {
            connection
                .execute(
                    "UPDATE employee_profiles SET enabled = 0, updated_at = ?1 WHERE employee_id = ?2",
                    rusqlite::params![now, id],
                )
                .map_err(|e| DbError::sqlite(DbErrorCode::EventAppendFailed, "disable employee", e))
        });
        if let Err(error) = updated {
            let failure = json!({
                "code": error.code().as_str(),
                "message": error.to_string(),
                "retryable": true,
            })
            .to_string();
            let _ = finish_persistent(&db, &scoped, "employee.disable", &hash, &failure, "failed");
            return Err(DbCommandError::from_db(error, correlation_id));
        }
        let response = json!({ "state": "disabled", "message": id });
        let response_text = response.to_string();
        if let Err(error) = finish_persistent(
            &db,
            &scoped,
            "employee.disable",
            &hash,
            &response_text,
            STATE_COMPLETED,
        ) {
            return Err(DbCommandError::from_db(error, correlation_id));
        }
        Ok(response)
    }
}

fn employee_view(db: &Db, id: &str, display_name: &str, enabled: bool) -> Value {
    let role_ids: Vec<String> = db
        .with(|connection| {
            let mut statement = connection
                .prepare(
                    "SELECT role_id FROM employee_role_qualifications WHERE employee_id = ?1 \
                     ORDER BY role_id ASC",
                )
                .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "prepare roles", e))?;
            let mapped = statement
                .query_map([id], |row| row.get::<_, String>(0))
                .map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "query roles", e))?;
            let mut out = Vec::new();
            for row in mapped {
                out.push(
                    row.map_err(|e| DbError::sqlite(DbErrorCode::EventReadFailed, "read role", e))?,
                );
            }
            Ok::<Vec<String>, DbError>(out)
        })
        .unwrap_or_default();
    json!({
        "employee_id": id,
        "display_name": display_name,
        "status": if enabled { "active" } else { "disabled" },
        "role_ids": role_ids,
        "version": 1,
    })
}

fn string_array(
    object: &serde_json::Map<String, Value>,
    key: &str,
    correlation_id: &str,
) -> Result<Vec<String>, DbCommandError> {
    let Some(value) = object.get(key) else {
        return Ok(Vec::new());
    };
    let Some(array) = value.as_array() else {
        return Err(invalid(
            correlation_id,
            &format!("{key} must be an array of strings"),
        ));
    };
    let mut out = Vec::with_capacity(array.len());
    for entry in array {
        let Some(text) = entry.as_str() else {
            return Err(invalid(
                correlation_id,
                &format!("{key} must be an array of strings"),
            ));
        };
        if text.trim().is_empty() {
            return Err(invalid(
                correlation_id,
                &format!("{key} entries must be non-empty"),
            ));
        }
        out.push(text.to_string());
    }
    Ok(out)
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

fn hash_salt(instance_id: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    instance_id.hash(&mut hasher);
    hasher.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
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

    fn migrated_runtime(tag: &str) -> (TestRoot, EmployeeRuntime, PathBuf) {
        let seq = SEQ.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "maestro-m2-employees-{tag}-{}-{seq}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("create temp dir");
        let db_path = path.join("maestro.db");
        let runtime = crate::db::DbRuntime::new(path.clone());
        let key = format!("migrate-{tag}-{seq}");
        runtime
            .migrate("cid-migrate-employees", &key, "none")
            .expect("real migration");
        let employees = EmployeeRuntime::new(db_path.clone(), format!("inst-{tag}"));
        (TestRoot { path }, employees, db_path)
    }

    #[test]
    fn m2_d2_employee_create_list_get_disable_and_idempotency() {
        let (_root, employees, db_path) = migrated_runtime("d2");
        // A declared role must exist before an employee can reference it.
        let role_id = "role-d2-fixture-1";
        {
            let connection = rusqlite::Connection::open(&db_path).expect("open fixture db");
            connection
                .execute(
                    "INSERT INTO role_definitions (role_id, name, status, created_at, updated_at) \
                     VALUES (?1, 'Fixture Role', 'published', '2026-12-18T00:00:00Z', '2026-12-18T00:00:00Z')",
                    [role_id],
                )
                .expect("insert role fixture");
        }
        let key = format!("d2-emp-{}", SEQ.fetch_add(1, Ordering::Relaxed));
        let params = json!({
            "display_name": "Ada",
            "description": "delivery engineer",
            "skill_tags": ["rust", "sql"],
            "role_ids": [role_id],
            "idempotency_key": key,
        });
        let created = employees
            .create("cid-emp-create", &params)
            .expect("employee.create");
        assert_eq!(created["display_name"], "Ada");
        assert_eq!(created["status"], "active");
        assert_eq!(created["role_ids"][0], role_id);
        let employee_id = created["employee_id"].as_str().unwrap().to_string();
        assert!(employee_id.starts_with("employee-"));
        assert_eq!(
            employees.create("cid-emp-replay", &params).unwrap(),
            created
        );

        let list = employees
            .list("cid-emp-list", &json!({}))
            .expect("employee.list");
        assert_eq!(list["items"].as_array().unwrap().len(), 1);
        assert_eq!(list["items"][0]["employee_id"], employee_id);
        assert!(list["next_cursor"].is_null());
        let got = employees
            .get("cid-emp-get", &json!({"id": employee_id}))
            .expect("employee.get");
        assert_eq!(got["status"], "active");

        let disable_key = format!("d2-emp-dis-{}", SEQ.fetch_add(1, Ordering::Relaxed));
        let disable_params = json!({"id": employee_id, "idempotency_key": disable_key});
        let disabled = employees
            .disable("cid-emp-disable", &disable_params)
            .expect("employee.disable");
        assert_eq!(disabled["state"], "disabled");
        assert_eq!(
            employees
                .disable("cid-emp-disable-2", &disable_params)
                .unwrap(),
            disabled
        );
        let after = employees
            .get("cid-emp-get-2", &json!({"id": employee_id}))
            .expect("employee.get after disable");
        assert_eq!(after["status"], "disabled");
    }

    #[test]
    fn m2_d2_invalid_employee_params_are_rejected() {
        let (_root, employees, _db) = migrated_runtime("d2-invalid");
        assert!(employees
            .create(
                "cid-invalid",
                &json!({"display_name": "", "idempotency_key": "k-inv-1"}),
            )
            .is_err());
        assert!(employees
            .create(
                "cid-invalid",
                &json!({"display_name": "X", "idempotency_key": "k-inv-2", "extra": 1}),
            )
            .is_err());
        assert!(employees
            .create(
                "cid-invalid",
                &json!({
                    "display_name": "X",
                    "role_ids": ["role-does-not-exist"],
                    "idempotency_key": "k-inv-3",
                }),
            )
            .is_err());
        assert!(employees
            .disable(
                "cid-invalid",
                &json!({"id": "employee-missing-1", "idempotency_key": "k-inv-4"}),
            )
            .is_err());
    }

    #[test]
    fn i2_t01_employee_role_qualifications_fail_closed_on_unknown_and_empty_roles() {
        let (_root, employees, db_path) = migrated_runtime("i2t01-emp-roles");
        let published_role = "role-i2t01-published";
        {
            let connection = rusqlite::Connection::open(&db_path).expect("open fixture db");
            connection
                .execute(
                    "INSERT INTO role_definitions (role_id, name, status, created_at, updated_at) \
                     VALUES (?1, 'Published Role', 'published', '2026-12-29T00:00:00Z', '2026-12-29T00:00:00Z')",
                    [published_role],
                )
                .expect("insert published role def");
            connection
                .execute(
                    "INSERT INTO role_versions (role_version_id, role_id, version_no, status, created_at) \
                     VALUES ('role-v1-role-i2t01-published', ?1, 1, 'published', '2026-12-29T00:00:00Z')",
                    [published_role],
                )
                .expect("insert published role version");
        }
        // Unknown or empty role_ids are rejected with a diagnostic error before
        // the idempotency key is occupied.
        let blank_err = employees
            .create(
                "cid-i2t01-blank-role",
                &json!({
                    "display_name": "Blank Reject",
                    "role_ids": ["  "],
                    "idempotency_key": "k-i2t01-blank",
                }),
            )
            .unwrap_err();
        assert_eq!(blank_err.code, "IPC_INVALID_ARGUMENT");
        let unknown_err = employees
            .create(
                "cid-i2t01-unknown-role",
                &json!({
                    "display_name": "Unknown Reject",
                    "role_ids": ["role-unknown"],
                    "idempotency_key": "k-i2t01-unknown",
                }),
            )
            .unwrap_err();
        assert_eq!(unknown_err.code, "IPC_INVALID_ARGUMENT");
        // Duplicate role_ids collapse into one qualification row (idempotent).
        let created = employees
            .create(
                "cid-i2t01-ok",
                &json!({
                    "display_name": "Qualified",
                    "role_ids": [published_role, published_role],
                    "idempotency_key": "k-i2t01-ok",
                }),
            )
            .expect("published role accepted");
        {
            let connection = rusqlite::Connection::open(&db_path).expect("open db");
            let count: i64 = connection
                .query_row(
                    "SELECT COUNT(*) FROM employee_role_qualifications WHERE employee_id = ?1",
                    [created["employee_id"].as_str().unwrap()],
                    |row| row.get(0),
                )
                .expect("count qualifications");
            assert_eq!(
                count, 1,
                "duplicate role_ids collapse into one qualification row"
            );
        }
        // Empty qualification is allowed on the employee profile, but writes no
        // qualification rows and therefore cannot satisfy any role-gated node.
        let unqualified = employees
            .create(
                "cid-i2t01-empty",
                &json!({"display_name": "Unqualified", "role_ids": [], "idempotency_key": "k-i2t01-empty"}),
            )
            .expect("empty qualification profile");
        assert_eq!(unqualified["role_ids"].as_array().unwrap().len(), 0);
        {
            let connection = rusqlite::Connection::open(&db_path).expect("open db");
            let count: i64 = connection
                .query_row(
                    "SELECT COUNT(*) FROM employee_role_qualifications WHERE employee_id = ?1",
                    [unqualified["employee_id"].as_str().unwrap()],
                    |row| row.get(0),
                )
                .expect("count qualifications");
            assert_eq!(count, 0);
        }
    }
}
