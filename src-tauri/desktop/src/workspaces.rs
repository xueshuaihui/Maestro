//! M3 D1 repository + Git worktree isolation runtime.
//!
//! Connects declared-and-frozen `repository.*` and `workspace.*` commands
//! (contracts/commands.yaml 1.7.0) to existing tables (`projects`,
//! `project_repositories`, `task_workspaces`, `workspace_operations`,
//! `workflow_runs`, `node_tasks`) — no migration, DDL or contract change.
//! Worktrees are real `git worktree add/remove` operations under
//! `<db parent>/worktrees/<workspace_id>`.

use std::path::{Path, PathBuf};
use std::process::Command;

use maestro_application::events as rule;
use maestro_infrastructure::sqlite::{
    Db, DbConfig, DbError, DbErrorCode, EventRepository, NewEvent,
};
use rusqlite::OptionalExtension;
use serde_json::{json, Value};

use crate::db::{
    begin_persistent, finish_persistent, read_idempotency_row, request_hash,
    scoped_idempotency_key, target_scope_for_path, DbCommandError, STATE_COMPLETED, STATE_FAILED,
};
use crate::runtime::{now_ms, rfc3339_from_ms};

const EVENT_SOURCE: &str = "maestro-daemon";
const LIST_LIMIT: i64 = 100;

/// Repository + workspace command access for one daemon instance.
pub struct WorkspaceRuntime {
    db_path: PathBuf,
    instance_id: String,
}

struct ProvisionRun {
    workflow_run_id: String,
    work_item_id: String,
    work_item_revision_id: String,
    workflow_version_id: String,
    team_version_id: String,
    run_no: i64,
}

struct ProvisionNode {
    node_task_id: String,
    workflow_run_id: String,
    development_task_id: String,
    development_task_revision_id: String,
    title: String,
}

impl WorkspaceRuntime {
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

    // ------------------------------------------------------------------
    // repository.add / list / get
    // ------------------------------------------------------------------
    pub fn repository_add(
        &self,
        correlation_id: &str,
        params: &Value,
    ) -> Result<Value, DbCommandError> {
        const ALLOWED: [&str; 6] = [
            "project_id",
            "name",
            "canonical_root",
            "remote_url",
            "default_branch",
            "idempotency_key",
        ];
        let object = params
            .as_object()
            .ok_or_else(|| invalid(correlation_id, "repository.add requires an object"))?;
        if let Some(extra) = object.keys().find(|key| !ALLOWED.contains(&key.as_str())) {
            return Err(invalid(
                correlation_id,
                &format!("RepositoryAdd has an undeclared field: {extra}"),
            ));
        }
        let project_id = required_str(object, "project_id", correlation_id)?;
        let canonical_root_input = required_str(object, "canonical_root", correlation_id)?;
        let key = required_str(object, "idempotency_key", correlation_id)?;
        if project_id.trim().is_empty()
            || canonical_root_input.trim().is_empty()
            || key.trim().is_empty()
        {
            return Err(invalid(
                correlation_id,
                "project_id, canonical_root and idempotency_key must be non-empty",
            ));
        }
        let name_input = optional_str(object, "name", correlation_id)?;
        let remote_url = optional_str(object, "remote_url", correlation_id)?;
        let branch_input = optional_str(object, "default_branch", correlation_id)?;

        let Some(db) = self.open() else {
            return Err(self.unavailable(correlation_id));
        };
        let scope = target_scope_for_path(&self.db_path);
        let scoped = scoped_idempotency_key("repository.add", &scope, key);
        let hash = request_hash(json!({
            "project_id": project_id,
            "canonical_root": canonical_root_input,
            "name": name_input,
            "remote_url": remote_url,
            "default_branch": branch_input,
        }));
        if let Some(stored) = check_replay(&db, &scoped, &hash, "repository.add", correlation_id)? {
            return Ok(stored);
        }

        let canonical = std::fs::canonicalize(canonical_root_input).map_err(|error| {
            invalid(
                correlation_id,
                &format!("canonical_root is not an accessible directory: {error}"),
            )
        })?;
        if !canonical.is_dir() {
            return Err(invalid(
                correlation_id,
                "canonical_root must be a directory",
            ));
        }
        let toplevel = git(&canonical, &["rev-parse", "--show-toplevel"]).map_err(|message| {
            invalid(
                correlation_id,
                &format!("canonical_root is not a git repository: {message}"),
            )
        })?;
        let toplevel_path = std::fs::canonicalize(toplevel.trim()).unwrap_or(canonical);
        let head = git(&toplevel_path, &["rev-parse", "HEAD"]).map_err(|message| {
            invalid(
                correlation_id,
                &format!("git repository has no commit HEAD: {message}"),
            )
        })?;
        let head = head.trim().to_string();
        let canonical_text = toplevel_path.to_string_lossy().to_string();
        let name = name_input
            .map(str::to_string)
            .or_else(|| {
                toplevel_path
                    .file_name()
                    .map(|value| value.to_string_lossy().to_string())
            })
            .unwrap_or_else(|| "repository".to_string());
        let default_branch = match branch_input {
            Some(branch) if !branch.trim().is_empty() => branch.to_string(),
            _ => git(&toplevel_path, &["symbolic-ref", "--short", "HEAD"])
                .map(|text| text.trim().to_string())
                .unwrap_or_else(|_| "main".to_string()),
        };

        let duplicate = db
            .with(|connection| {
                connection
                    .query_row(
                        "SELECT repository_id FROM project_repositories \
                         WHERE project_id = ?1 AND canonical_root = ?2",
                        rusqlite::params![project_id, canonical_text],
                        |row| row.get::<_, String>(0),
                    )
                    .optional()
                    .map_err(read_db_error)
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        if duplicate.is_some() {
            return Err(DbCommandError::conflict(
                "repository canonical_root is already registered for this project",
                false,
                correlation_id,
            ));
        }

        if let Err(error) = begin_persistent(&db, &scoped, "repository.add", &hash) {
            return Err(DbCommandError::from_db(error, correlation_id));
        }
        let now = rfc3339_from_ms(now_ms());
        let repository_id = format!("repo-{}", salt_for(&self.instance_id, &scoped));
        let written = db.with_mut(|connection| {
            let tx = connection
                .transaction()
                .map_err(|error| DbError::sqlite(DbErrorCode::EventAppendFailed, "begin repo tx", error))?;
            tx.execute(
                "INSERT INTO projects (project_id, name, workspace_root, default_branch, created_at, updated_at) \
                 VALUES (?1, ?1, '/', 'main', ?2, ?2) ON CONFLICT(project_id) DO NOTHING",
                rusqlite::params![project_id, now.as_str()],
            )
            .map_err(|error| DbError::sqlite(DbErrorCode::EventAppendFailed, "insert project", error))?;
            tx.execute(
                "INSERT INTO project_repositories \
                 (repository_id, project_id, name, canonical_root, remote_url, default_branch, \
                  git_available, last_head_commit, last_scanned_at, status, created_at, updated_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1, ?7, ?8, 'active', ?9, ?9)",
                rusqlite::params![
                    repository_id,
                    project_id,
                    name,
                    canonical_text,
                    remote_url,
                    default_branch,
                    head,
                    now.as_str(),
                    now.as_str()
                ],
            )
            .map_err(|error| DbError::sqlite(DbErrorCode::EventAppendFailed, "insert repository", error))?;
            tx.commit()
                .map_err(|error| DbError::sqlite(DbErrorCode::EventAppendFailed, "commit repo tx", error))?;
            Ok::<(), DbError>(())
        });
        if let Err(error) = written {
            let failure = json!({"code": error.code().as_str(), "message": error.to_string(), "retryable": true}).to_string();
            let _ = finish_persistent(
                &db,
                &scoped,
                "repository.add",
                &hash,
                &failure,
                STATE_FAILED,
            );
            return Err(DbCommandError::from_db(error, correlation_id));
        }
        let response = repository_view(
            &repository_id,
            project_id,
            &name,
            &canonical_text,
            &default_branch,
            true,
        );
        finish_persistent(
            &db,
            &scoped,
            "repository.add",
            &hash,
            &response.to_string(),
            STATE_COMPLETED,
        )
        .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        Ok(response)
    }

    pub fn repository_list(
        &self,
        correlation_id: &str,
        params: &Value,
    ) -> Result<Value, DbCommandError> {
        let object = params
            .as_object()
            .ok_or_else(|| invalid(correlation_id, "repository.list requires an object"))?;
        let project_id = optional_scoped_filter(object, "project_id", correlation_id)?;
        let page_size = scoped_page_size(object, correlation_id)?;
        let Some(db) = self.open() else {
            return Err(self.unavailable(correlation_id));
        };
        let items = db
            .with(|connection| {
                let mut statement = connection.prepare(
                    "SELECT repository_id, project_id, name, canonical_root, default_branch, git_available \
                     FROM project_repositories \
                     WHERE (?1 IS NULL OR project_id = ?1) \
                     ORDER BY created_at DESC, repository_id DESC LIMIT ?2",
                )
                .map_err(read_db_error)?;
                let rows = statement
                    .query_map(rusqlite::params![project_id, page_size], |row| {
                        Ok(repository_view(
                            &row.get::<_, String>(0)?,
                            &row.get::<_, String>(1)?,
                            &row.get::<_, String>(2)?,
                            &row.get::<_, String>(3)?,
                            &row.get::<_, String>(4)?,
                            row.get::<_, i64>(5)? != 0,
                        ))
                    })
                    .map_err(read_db_error)?;
                rows.collect::<Result<Vec<_>, _>>().map_err(read_db_error)
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        Ok(json!({"items": items, "next_cursor": null}))
    }

    pub fn repository_get(
        &self,
        correlation_id: &str,
        params: &Value,
    ) -> Result<Value, DbCommandError> {
        let id = id_param(correlation_id, params, "repository.get")?;
        let Some(db) = self.open() else {
            return Err(self.unavailable(correlation_id));
        };
        let view = db
            .with(|connection| {
                connection
                    .query_row(
                        "SELECT repository_id, project_id, name, canonical_root, default_branch, git_available \
                         FROM project_repositories WHERE repository_id = ?1",
                        [id.as_str()],
                        |row| {
                            Ok(repository_view(
                                &row.get::<_, String>(0)?,
                                &row.get::<_, String>(1)?,
                                &row.get::<_, String>(2)?,
                                &row.get::<_, String>(3)?,
                                &row.get::<_, String>(4)?,
                                row.get::<_, i64>(5)? != 0,
                            ))
                        },
                    )
                    .optional().map_err(read_db_error)
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        view.ok_or_else(|| invalid(correlation_id, "repository id does not exist"))
    }

    // ------------------------------------------------------------------
    // workspace.create / list / get / capture / remove
    // ------------------------------------------------------------------
    pub fn workspace_create(
        &self,
        correlation_id: &str,
        params: &Value,
    ) -> Result<Value, DbCommandError> {
        const ALLOWED: [&str; 5] = [
            "node_task_id",
            "repository_id",
            "base_commit",
            "workspace_type",
            "idempotency_key",
        ];
        let object = params
            .as_object()
            .ok_or_else(|| invalid(correlation_id, "workspace.create requires an object"))?;
        if let Some(extra) = object.keys().find(|key| !ALLOWED.contains(&key.as_str())) {
            return Err(invalid(
                correlation_id,
                &format!("WorkspaceCreate has an undeclared field: {extra}"),
            ));
        }
        let node_task_input = required_str(object, "node_task_id", correlation_id)?;
        let repository_id = required_str(object, "repository_id", correlation_id)?;
        let base_commit = required_str(object, "base_commit", correlation_id)?;
        let key = required_str(object, "idempotency_key", correlation_id)?;
        let workspace_type =
            optional_str(object, "workspace_type", correlation_id)?.unwrap_or("git_worktree");
        if node_task_input.trim().is_empty()
            || repository_id.trim().is_empty()
            || base_commit.trim().is_empty()
            || key.trim().is_empty()
        {
            return Err(invalid(
                correlation_id,
                "node_task_id, repository_id, base_commit and idempotency_key must be non-empty",
            ));
        }
        if workspace_type != "git_worktree" {
            return Err(invalid(
                correlation_id,
                "workspace_type must be git_worktree in M3",
            ));
        }
        let Some(db) = self.open() else {
            return Err(self.unavailable(correlation_id));
        };
        let scope = target_scope_for_path(&self.db_path);
        let scoped = scoped_idempotency_key("workspace.create", &scope, key);
        let hash = request_hash(json!({
            "node_task_id": node_task_input,
            "repository_id": repository_id,
            "base_commit": base_commit,
            "workspace_type": workspace_type,
        }));
        if let Some(stored) = check_replay(&db, &scoped, &hash, "workspace.create", correlation_id)?
        {
            return Ok(stored);
        }

        let repository = db
            .with(|connection| {
                connection
                    .query_row(
                        "SELECT canonical_root FROM project_repositories \
                         WHERE repository_id = ?1 AND status = 'active'",
                        [repository_id],
                        |row| row.get::<_, String>(0),
                    )
                    .optional()
                    .map_err(read_db_error)
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        let Some(repository_root) = repository else {
            return Err(invalid(correlation_id, "repository_id does not exist"));
        };
        let repository_root = PathBuf::from(repository_root);

        // Resolve an existing node task, or materialize one from a development
        // task id (minimal M3 execution-node provisioning; real persisted rows).
        let existing_node_run = db
            .with(|connection| {
                connection
                    .query_row(
                        "SELECT workflow_run_id FROM node_tasks WHERE node_task_id = ?1",
                        [node_task_input],
                        |row| row.get::<_, String>(0),
                    )
                    .optional()
                    .map_err(read_db_error)
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        let mut provision_run: Option<ProvisionRun> = None;
        let mut provision_node: Option<ProvisionNode> = None;
        let real_node_task_id: String;
        if let Some(run_id) = existing_node_run {
            let _ = run_id;
            real_node_task_id = node_task_input.to_string();
        } else {
            let dev_task = db
                .with(|connection| {
                    connection
                        .query_row(
                            "SELECT dr.development_task_revision_id, dr.work_item_revision_id, dr.title \
                             FROM development_task_revisions dr \
                             WHERE dr.development_task_id = ?1 \
                             ORDER BY dr.revision_no DESC LIMIT 1",
                            [node_task_input],
                            |row| {
                                Ok((
                                    row.get::<_, String>(0)?,
                                    row.get::<_, String>(1)?,
                                    row.get::<_, String>(2)?,
                                ))
                            },
                        )
                        .optional().map_err(read_db_error)
                })
                .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
            let Some((dev_revision_id, work_item_revision_id, title)) = dev_task else {
                return Err(invalid(
                    correlation_id,
                    "node_task_id does not exist and is not a development task id",
                ));
            };
            let snapshot = db
                .with(|connection| {
                    connection
                        .query_row(
                            "SELECT work_item_id, workflow_version_id, team_version_id, repository_id \
                             FROM work_item_revisions WHERE work_item_revision_id = ?1",
                            [work_item_revision_id.as_str()],
                            |row| {
                                Ok((
                                    row.get::<_, String>(0)?,
                                    row.get::<_, String>(1)?,
                                    row.get::<_, String>(2)?,
                                    row.get::<_, Option<String>>(3)?,
                                ))
                            },
                        )
                        .optional().map_err(read_db_error)
                })
                .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
            let Some((work_item_id, workflow_version_id, team_version_id, revision_repo)) =
                snapshot
            else {
                return Err(invalid(
                    correlation_id,
                    "development task has no work item revision snapshot",
                ));
            };
            if revision_repo.as_deref() != Some(repository_id) {
                return Err(invalid(
                    correlation_id,
                    "repository_id does not match the work item revision repository",
                ));
            }
            let existing_run = db
                .with(|connection| {
                    connection
                        .query_row(
                            "SELECT workflow_run_id FROM workflow_runs \
                             WHERE work_item_revision_id = ?1 ORDER BY run_no DESC LIMIT 1",
                            [work_item_revision_id.as_str()],
                            |row| row.get::<_, String>(0),
                        )
                        .optional()
                        .map_err(read_db_error)
                })
                .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
            let resolved_run_id = match existing_run {
                Some(run_id) => run_id,
                None => {
                    let run_no = db
                        .with(|connection| {
                            connection
                                .query_row(
                                    "SELECT COALESCE(MAX(run_no), 0) + 1 FROM workflow_runs WHERE work_item_id = ?1",
                                    [work_item_id.as_str()],
                                    |row| row.get::<_, i64>(0),
                                )
                                .map_err(read_db_error)
                        })
                        .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
                    let run_id =
                        format!("run-m3-{}-{run_no}", salt_for(&self.instance_id, &scoped));
                    provision_run = Some(ProvisionRun {
                        workflow_run_id: run_id.clone(),
                        work_item_id: work_item_id.clone(),
                        work_item_revision_id: work_item_revision_id.clone(),
                        workflow_version_id,
                        team_version_id,
                        run_no,
                    });
                    run_id
                }
            };
            let deterministic_node_id = format!("nt-{node_task_input}");
            let existing_deterministic = db
                .with(|connection| {
                    connection
                        .query_row(
                            "SELECT workflow_run_id FROM node_tasks WHERE node_task_id = ?1",
                            [deterministic_node_id.as_str()],
                            |row| row.get::<_, String>(0),
                        )
                        .optional()
                        .map_err(read_db_error)
                })
                .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
            if let Some(existing_run_id) = existing_deterministic {
                if existing_run_id != resolved_run_id {
                    return Err(DbCommandError::conflict(
                        "development task node task belongs to a different workflow run",
                        false,
                        correlation_id,
                    ));
                }
                let _ = existing_run_id;
                real_node_task_id = deterministic_node_id;
            } else {
                real_node_task_id = deterministic_node_id.clone();
                provision_node = Some(ProvisionNode {
                    node_task_id: deterministic_node_id,
                    workflow_run_id: resolved_run_id,
                    development_task_id: node_task_input.to_string(),
                    development_task_revision_id: dev_revision_id,
                    title,
                });
            }
        }

        if provision_node.is_none() {
            let node_repo = db
                .with(|connection| {
                    connection
                        .query_row(
                            "SELECT wr.repository_id FROM node_tasks n \
                             JOIN workflow_runs r ON r.workflow_run_id = n.workflow_run_id \
                             JOIN work_item_revisions wr ON wr.work_item_revision_id = r.work_item_revision_id \
                             WHERE n.node_task_id = ?1",
                            [real_node_task_id.as_str()],
                            |row| row.get::<_, Option<String>>(0),
                        )
                        .optional()
                        .map_err(read_db_error)
                })
                .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
            match node_repo {
                Some(Some(repo)) if repo == repository_id => {}
                Some(_) => {
                    return Err(invalid(
                        correlation_id,
                        "repository_id does not match the node task work item revision",
                    ))
                }
                None => {
                    return Err(invalid(
                        correlation_id,
                        "node task has no workflow run snapshot",
                    ))
                }
            }
        }
        let existing_workspace = db
            .with(|connection| {
                connection
                    .query_row(
                        "SELECT workspace_id FROM task_workspaces WHERE node_task_id = ?1",
                        [real_node_task_id.as_str()],
                        |row| row.get::<_, String>(0),
                    )
                    .optional()
                    .map_err(read_db_error)
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        if existing_workspace.is_some() {
            return Err(DbCommandError::conflict(
                "node task already has a workspace",
                false,
                correlation_id,
            ));
        }

        let resolved_commit = git(
            &repository_root,
            &[
                "rev-parse",
                "--verify",
                &format!("{base_commit}^{{commit}}"),
            ],
        )
        .map_err(|message| {
            invalid(
                correlation_id,
                &format!("base_commit is not a commit in the repository: {message}"),
            )
        })?;
        let resolved_commit = resolved_commit.trim().to_string();
        let now = rfc3339_from_ms(now_ms());
        let salt = salt_for(&self.instance_id, &scoped);
        let workspace_id = format!("ws-{salt}");
        let branch_name = format!("maestro/{workspace_id}");
        let worktrees_root = self
            .db_path
            .parent()
            .map(|parent| parent.join("worktrees"))
            .unwrap_or_else(|| PathBuf::from("worktrees"));
        let workspace_path = worktrees_root.join(&workspace_id);
        std::fs::create_dir_all(&worktrees_root).map_err(|error| {
            DbCommandError::new(
                "IPC_ERROR",
                format!("create worktrees directory failed: {error}"),
                true,
                correlation_id,
            )
        })?;

        if let Err(error) = begin_persistent(&db, &scoped, "workspace.create", &hash) {
            return Err(DbCommandError::from_db(error, correlation_id));
        }
        let path_text = workspace_path.to_string_lossy().to_string();
        if let Err(message) = git(
            &repository_root,
            &[
                "worktree",
                "add",
                "-b",
                &branch_name,
                &path_text,
                &resolved_commit,
            ],
        ) {
            let failure =
                json!({"code": "GIT_WORKTREE_FAILED", "message": message, "retryable": false})
                    .to_string();
            let _ = finish_persistent(
                &db,
                &scoped,
                "workspace.create",
                &hash,
                &failure,
                STATE_FAILED,
            );
            return Err(DbCommandError::new(
                "GIT_WORKTREE_FAILED",
                format!("git worktree add failed: {message}"),
                false,
                correlation_id,
            ));
        }
        let operation_id = format!("op-{salt}-create");
        let written = db.with_mut(|connection| {
            let tx = connection
                .transaction()
                .map_err(|error| DbError::sqlite(DbErrorCode::EventAppendFailed, "begin workspace tx", error))?;
            if let Some(run) = &provision_run {
                tx.execute(
                    "INSERT INTO workflow_runs (workflow_run_id, work_item_id, work_item_revision_id, \
                     workflow_version_id, team_version_id, state, run_no, created_at) \
                     VALUES (?1, ?2, ?3, ?4, ?5, 'created', ?6, ?7)",
                    rusqlite::params![
                        run.workflow_run_id,
                        run.work_item_id,
                        run.work_item_revision_id,
                        run.workflow_version_id,
                        run.team_version_id,
                        run.run_no,
                        now.as_str()
                    ],
                )
                .map_err(|error| DbError::sqlite(DbErrorCode::EventAppendFailed, "insert workflow run", error))?;
            }
            if let Some(node) = &provision_node {
                tx.execute(
                    "INSERT INTO node_tasks (node_task_id, workflow_run_id, task_kind, development_task_id, \
                     development_task_revision_id, generation_no, title, node_type, state, created_at, updated_at) \
                     VALUES (?1, ?2, 'development_task', ?3, ?4, 1, ?5, 'agent_task', 'ready', ?6, ?6)",
                    rusqlite::params![
                        node.node_task_id,
                        node.workflow_run_id,
                        node.development_task_id,
                        node.development_task_revision_id,
                        node.title,
                        now.as_str()
                    ],
                )
                .map_err(|error| DbError::sqlite(DbErrorCode::EventAppendFailed, "insert node task", error))?;
            }
            tx.execute(
                "INSERT INTO task_workspaces (workspace_id, node_task_id, repository_id, workspace_type, \
                 canonical_path, branch_name, base_commit, head_commit, dirty_state, lease_state, \
                 created_by_maestro, created_at, updated_at) \
                 VALUES (?1, ?2, ?3, 'git_worktree', ?4, ?5, ?6, ?7, 'clean', 'held', 1, ?8, ?8)",
                rusqlite::params![
                    workspace_id,
                    real_node_task_id,
                    repository_id,
                    path_text,
                    branch_name,
                    resolved_commit,
                    resolved_commit,
                    now.as_str()
                ],
            )
            .map_err(|error| DbError::sqlite(DbErrorCode::EventAppendFailed, "insert workspace", error))?;
            tx.execute(
                "INSERT INTO workspace_operations (operation_id, workspace_id, operation_type, state, \
                 command_summary, result_json, started_at, finished_at, created_at) \
                 VALUES (?1, ?2, 'create', 'succeeded', ?3, ?4, ?5, ?5, ?5)",
                rusqlite::params![
                    operation_id,
                    workspace_id,
                    format!("git worktree add -b {branch_name} <worktree> {resolved_commit}"),
                    json!({"branch_name": branch_name, "base_commit": resolved_commit}).to_string(),
                    now.as_str()
                ],
            )
            .map_err(|error| DbError::sqlite(DbErrorCode::EventAppendFailed, "insert workspace operation", error))?;
            tx.commit()
                .map_err(|error| DbError::sqlite(DbErrorCode::EventAppendFailed, "commit workspace tx", error))?;
            Ok::<(), DbError>(())
        });
        if let Err(error) = written {
            let _ = git(
                &repository_root,
                &["worktree", "remove", "--force", &path_text],
            );
            let _ = git(&repository_root, &["branch", "-D", &branch_name]);
            let failure = json!({"code": error.code().as_str(), "message": error.to_string(), "retryable": true}).to_string();
            let _ = finish_persistent(
                &db,
                &scoped,
                "workspace.create",
                &hash,
                &failure,
                STATE_FAILED,
            );
            return Err(DbCommandError::from_db(error, correlation_id));
        }
        append_event(
            &db,
            "workspace.created",
            "workspace",
            &workspace_id,
            json!({
                "workspace_id": workspace_id,
                "node_task_id": real_node_task_id,
                "branch_name": branch_name,
                "base_commit": resolved_commit,
            }),
            None,
            "created",
            &now,
            correlation_id,
        )?;
        append_event(
            &db,
            "workspace.operation.changed",
            "workspace_operation",
            &operation_id,
            json!({
                "operation_id": operation_id,
                "workspace_id": workspace_id,
                "operation_type": "create",
                "state": "succeeded",
                "error_code": null,
            }),
            None,
            "succeeded",
            &now,
            correlation_id,
        )?;
        let response = workspace_view(&workspace_id, &path_text, &branch_name, "clean", "held");
        finish_persistent(
            &db,
            &scoped,
            "workspace.create",
            &hash,
            &response.to_string(),
            STATE_COMPLETED,
        )
        .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        Ok(response)
    }

    pub fn workspace_list(
        &self,
        correlation_id: &str,
        params: &Value,
    ) -> Result<Value, DbCommandError> {
        const ALLOWED: [&str; 12] = [
            "page_size",
            "cursor",
            "project_id",
            "work_item_id",
            "workflow_run_id",
            "node_task_id",
            "employee_id",
            "state",
            "scope_type",
            "from_utc",
            "to_utc",
            "idempotency_key",
        ];
        let object = params
            .as_object()
            .ok_or_else(|| invalid(correlation_id, "workspace.list requires an object"))?;
        if let Some(extra) = object.keys().find(|key| !ALLOWED.contains(&key.as_str())) {
            return Err(invalid(
                correlation_id,
                &format!("ScopedListRequest has an undeclared field: {extra}"),
            ));
        }
        let page_size = scoped_page_size(object, correlation_id)?;
        let project_id = optional_scoped_filter(object, "project_id", correlation_id)?;
        let work_item_id = optional_scoped_filter(object, "work_item_id", correlation_id)?;
        let workflow_run_id = optional_scoped_filter(object, "workflow_run_id", correlation_id)?;
        let node_task_id = optional_scoped_filter(object, "node_task_id", correlation_id)?;
        let state = optional_scoped_filter(object, "state", correlation_id)?;
        let Some(db) = self.open() else {
            return Err(self.unavailable(correlation_id));
        };
        let items = db
            .with(|connection| {
                let mut statement = connection.prepare(
                    "SELECT w.workspace_id, w.canonical_path, w.branch_name, w.dirty_state, w.lease_state \
                     FROM task_workspaces w \
                     JOIN node_tasks n ON n.node_task_id = w.node_task_id \
                     JOIN workflow_runs r ON r.workflow_run_id = n.workflow_run_id \
                     JOIN work_items wi ON wi.work_item_id = r.work_item_id \
                     WHERE (?1 IS NULL OR wi.project_id = ?1) \
                       AND (?2 IS NULL OR r.work_item_id = ?2) \
                       AND (?3 IS NULL OR n.workflow_run_id = ?3) \
                       AND (?4 IS NULL OR w.node_task_id = ?4) \
                       AND (?5 IS NULL OR w.lease_state = ?5) \
                     ORDER BY w.created_at DESC, w.workspace_id DESC LIMIT ?6",
                )
                .map_err(read_db_error)?;
                let rows = statement
                    .query_map(
                        rusqlite::params![
                            project_id,
                            work_item_id,
                            workflow_run_id,
                            node_task_id,
                            state,
                            page_size
                        ],
                        |row| {
                            Ok(workspace_view(
                                &row.get::<_, String>(0)?,
                                &row.get::<_, String>(1)?,
                                &row.get::<_, String>(2)?,
                                &row.get::<_, String>(3)?,
                                &row.get::<_, String>(4)?,
                            ))
                        },
                    )
                    .map_err(read_db_error)?;
                rows.collect::<Result<Vec<_>, _>>().map_err(read_db_error)
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        Ok(json!({"items": items, "next_cursor": null}))
    }

    pub fn workspace_get(
        &self,
        correlation_id: &str,
        params: &Value,
    ) -> Result<Value, DbCommandError> {
        let id = id_param(correlation_id, params, "workspace.get")?;
        let Some(db) = self.open() else {
            return Err(self.unavailable(correlation_id));
        };
        let view = db
            .with(|connection| {
                connection
                    .query_row(
                        "SELECT workspace_id, canonical_path, branch_name, dirty_state, lease_state \
                         FROM task_workspaces WHERE workspace_id = ?1",
                        [id.as_str()],
                        |row| {
                            Ok(workspace_view(
                                &row.get::<_, String>(0)?,
                                &row.get::<_, String>(1)?,
                                &row.get::<_, String>(2)?,
                                &row.get::<_, String>(3)?,
                                &row.get::<_, String>(4)?,
                            ))
                        },
                    )
                    .optional().map_err(read_db_error)
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        view.ok_or_else(|| invalid(correlation_id, "workspace id does not exist"))
    }

    pub fn workspace_capture(
        &self,
        correlation_id: &str,
        params: &Value,
    ) -> Result<Value, DbCommandError> {
        const ALLOWED: [&str; 2] = ["workspace_id", "idempotency_key"];
        let object = params
            .as_object()
            .ok_or_else(|| invalid(correlation_id, "workspace.capture requires an object"))?;
        if let Some(extra) = object.keys().find(|key| !ALLOWED.contains(&key.as_str())) {
            return Err(invalid(
                correlation_id,
                &format!("WorkspaceCaptureRequest has an undeclared field: {extra}"),
            ));
        }
        let workspace_id = required_str(object, "workspace_id", correlation_id)?;
        let key = required_str(object, "idempotency_key", correlation_id)?;
        if workspace_id.trim().is_empty() || key.trim().is_empty() {
            return Err(invalid(
                correlation_id,
                "workspace_id and idempotency_key must be non-empty",
            ));
        }
        let Some(db) = self.open() else {
            return Err(self.unavailable(correlation_id));
        };
        let scope = target_scope_for_path(&self.db_path);
        let scoped = scoped_idempotency_key("workspace.capture", &scope, key);
        let hash = request_hash(json!({"workspace_id": workspace_id}));
        if let Some(stored) =
            check_replay(&db, &scoped, &hash, "workspace.capture", correlation_id)?
        {
            return Ok(stored);
        }
        let workspace = db
            .with(|connection| {
                connection
                    .query_row(
                        "SELECT canonical_path, head_commit, lease_state FROM task_workspaces WHERE workspace_id = ?1",
                        [workspace_id],
                        |row| {
                            Ok((
                                row.get::<_, String>(0)?,
                                row.get::<_, Option<String>>(1)?,
                                row.get::<_, String>(2)?,
                            ))
                        },
                    )
                    .optional().map_err(read_db_error)
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        let Some((canonical_path, head_before, lease_state)) = workspace else {
            return Err(invalid(correlation_id, "workspace id does not exist"));
        };
        let now = rfc3339_from_ms(now_ms());
        let path = Path::new(&canonical_path);
        let (dirty_state, head_commit) = if !path.exists() || lease_state == "orphaned" {
            ("missing".to_string(), head_before.unwrap_or_default())
        } else {
            let status = git(path, &["status", "--porcelain"]).map_err(|message| {
                DbCommandError::new(
                    "GIT_CAPTURE_FAILED",
                    format!("git status failed: {message}"),
                    false,
                    correlation_id,
                )
            })?;
            let head = git(path, &["rev-parse", "HEAD"]).map_err(|message| {
                DbCommandError::new(
                    "GIT_CAPTURE_FAILED",
                    format!("git rev-parse failed: {message}"),
                    false,
                    correlation_id,
                )
            })?;
            let dirty = if status.trim().is_empty() {
                "clean"
            } else {
                "dirty"
            };
            (dirty.to_string(), head.trim().to_string())
        };
        if let Err(error) = begin_persistent(&db, &scoped, "workspace.capture", &hash) {
            return Err(DbCommandError::from_db(error, correlation_id));
        }
        let salt = salt_for(&self.instance_id, &scoped);
        let operation_id = format!("op-{salt}-capture");
        let written = db.with_mut(|connection| {
            let tx = connection
                .transaction()
                .map_err(|error| DbError::sqlite(DbErrorCode::EventAppendFailed, "begin capture tx", error))?;
            tx.execute(
                "UPDATE task_workspaces SET head_commit = ?2, dirty_state = ?3, updated_at = ?4 \
                 WHERE workspace_id = ?1",
                rusqlite::params![workspace_id, head_commit, dirty_state, now.as_str()],
            )
            .map_err(|error| DbError::sqlite(DbErrorCode::EventAppendFailed, "update workspace capture", error))?;
            tx.execute(
                "INSERT INTO workspace_operations (operation_id, workspace_id, operation_type, state, \
                 command_summary, result_json, started_at, finished_at, created_at) \
                 VALUES (?1, ?2, 'capture', 'succeeded', 'git status --porcelain', ?3, ?4, ?4, ?4)",
                rusqlite::params![
                    operation_id,
                    workspace_id,
                    json!({"dirty_state": dirty_state, "head_commit": head_commit}).to_string(),
                    now.as_str()
                ],
            )
            .map_err(|error| DbError::sqlite(DbErrorCode::EventAppendFailed, "insert capture operation", error))?;
            tx.commit()
                .map_err(|error| DbError::sqlite(DbErrorCode::EventAppendFailed, "commit capture tx", error))?;
            Ok::<(), DbError>(())
        });
        if let Err(error) = written {
            let failure = json!({"code": error.code().as_str(), "message": error.to_string(), "retryable": true}).to_string();
            let _ = finish_persistent(
                &db,
                &scoped,
                "workspace.capture",
                &hash,
                &failure,
                STATE_FAILED,
            );
            return Err(DbCommandError::from_db(error, correlation_id));
        }
        append_event(
            &db,
            "workspace.state.changed",
            "workspace",
            workspace_id,
            json!({
                "workspace_id": workspace_id,
                "dirty_state": dirty_state,
                "lease_state": lease_state,
            }),
            None,
            &dirty_state,
            &now,
            correlation_id,
        )?;
        append_event(
            &db,
            "workspace.operation.changed",
            "workspace_operation",
            &operation_id,
            json!({
                "operation_id": operation_id,
                "workspace_id": workspace_id,
                "operation_type": "capture",
                "state": "succeeded",
                "error_code": null,
            }),
            None,
            "succeeded",
            &now,
            correlation_id,
        )?;
        let response = json!({
            "dirty_state": dirty_state,
            "head_commit": head_commit,
            "lease_state": lease_state,
        });
        finish_persistent(
            &db,
            &scoped,
            "workspace.capture",
            &hash,
            &response.to_string(),
            STATE_COMPLETED,
        )
        .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        Ok(response)
    }

    pub fn workspace_remove(
        &self,
        correlation_id: &str,
        params: &Value,
    ) -> Result<Value, DbCommandError> {
        const ALLOWED: [&str; 3] = [
            "workspace_id",
            "confirm_no_active_attempt",
            "idempotency_key",
        ];
        let object = params
            .as_object()
            .ok_or_else(|| invalid(correlation_id, "workspace.remove requires an object"))?;
        if let Some(extra) = object.keys().find(|key| !ALLOWED.contains(&key.as_str())) {
            return Err(invalid(
                correlation_id,
                &format!("WorkspaceRemove has an undeclared field: {extra}"),
            ));
        }
        let workspace_id = required_str(object, "workspace_id", correlation_id)?;
        let key = required_str(object, "idempotency_key", correlation_id)?;
        if workspace_id.trim().is_empty() || key.trim().is_empty() {
            return Err(invalid(
                correlation_id,
                "workspace_id and idempotency_key must be non-empty",
            ));
        }
        match object.get("confirm_no_active_attempt") {
            Some(Value::Bool(true)) => {}
            _ => {
                return Err(invalid(
                    correlation_id,
                    "confirm_no_active_attempt must be true",
                ))
            }
        }
        let Some(db) = self.open() else {
            return Err(self.unavailable(correlation_id));
        };
        let scope = target_scope_for_path(&self.db_path);
        let scoped = scoped_idempotency_key("workspace.remove", &scope, key);
        let hash = request_hash(json!({
            "workspace_id": workspace_id,
            "confirm_no_active_attempt": true,
        }));
        if let Some(stored) = check_replay(&db, &scoped, &hash, "workspace.remove", correlation_id)?
        {
            return Ok(stored);
        }
        let workspace = db
            .with(|connection| {
                connection
                    .query_row(
                        "SELECT w.canonical_path, w.branch_name, w.lease_state, r.canonical_root \
                         FROM task_workspaces w \
                         JOIN project_repositories r ON r.repository_id = w.repository_id \
                         WHERE w.workspace_id = ?1",
                        [workspace_id],
                        |row| {
                            Ok((
                                row.get::<_, String>(0)?,
                                row.get::<_, Option<String>>(1)?,
                                row.get::<_, String>(2)?,
                                row.get::<_, String>(3)?,
                            ))
                        },
                    )
                    .optional()
                    .map_err(read_db_error)
            })
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        let Some((canonical_path, branch_name, lease_state, repo_root)) = workspace else {
            return Err(invalid(correlation_id, "workspace id does not exist"));
        };
        let now = rfc3339_from_ms(now_ms());
        if lease_state == "orphaned" {
            let response = json!({"state": "removed", "message": "workspace already removed"});
            finish_persistent(
                &db,
                &scoped,
                "workspace.remove",
                &hash,
                &response.to_string(),
                STATE_COMPLETED,
            )
            .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
            return Ok(response);
        }
        let repo_root = PathBuf::from(repo_root);
        if Path::new(&canonical_path).exists() {
            let _ = git(
                &repo_root,
                &["worktree", "remove", "--force", &canonical_path],
            );
        }
        let _ = git(&repo_root, &["worktree", "prune"]);
        if let Some(branch) = branch_name {
            if !branch.trim().is_empty() {
                let _ = git(&repo_root, &["branch", "-D", &branch]);
            }
        }
        if let Err(error) = begin_persistent(&db, &scoped, "workspace.remove", &hash) {
            return Err(DbCommandError::from_db(error, correlation_id));
        }
        let salt = salt_for(&self.instance_id, &scoped);
        let operation_id = format!("op-{salt}-remove");
        let written = db.with_mut(|connection| {
            let tx = connection
                .transaction()
                .map_err(|error| DbError::sqlite(DbErrorCode::EventAppendFailed, "begin remove tx", error))?;
            tx.execute(
                "UPDATE task_workspaces SET dirty_state = 'missing', lease_state = 'orphaned', updated_at = ?2 \
                 WHERE workspace_id = ?1",
                rusqlite::params![workspace_id, now.as_str()],
            )
            .map_err(|error| DbError::sqlite(DbErrorCode::EventAppendFailed, "mark workspace removed", error))?;
            tx.execute(
                "INSERT INTO workspace_operations (operation_id, workspace_id, operation_type, state, \
                 command_summary, result_json, started_at, finished_at, created_at) \
                 VALUES (?1, ?2, 'remove', 'succeeded', 'git worktree remove --force', ?3, ?4, ?4, ?4)",
                rusqlite::params![
                    operation_id,
                    workspace_id,
                    json!({"removed": true}).to_string(),
                    now.as_str()
                ],
            )
            .map_err(|error| DbError::sqlite(DbErrorCode::EventAppendFailed, "insert remove operation", error))?;
            tx.commit()
                .map_err(|error| DbError::sqlite(DbErrorCode::EventAppendFailed, "commit remove tx", error))?;
            Ok::<(), DbError>(())
        });
        if let Err(error) = written {
            let failure = json!({"code": error.code().as_str(), "message": error.to_string(), "retryable": true}).to_string();
            let _ = finish_persistent(
                &db,
                &scoped,
                "workspace.remove",
                &hash,
                &failure,
                STATE_FAILED,
            );
            return Err(DbCommandError::from_db(error, correlation_id));
        }
        append_event(
            &db,
            "workspace.state.changed",
            "workspace",
            workspace_id,
            json!({
                "workspace_id": workspace_id,
                "dirty_state": "missing",
                "lease_state": "orphaned",
            }),
            None,
            "orphaned",
            &now,
            correlation_id,
        )?;
        append_event(
            &db,
            "workspace.operation.changed",
            "workspace_operation",
            &operation_id,
            json!({
                "operation_id": operation_id,
                "workspace_id": workspace_id,
                "operation_type": "remove",
                "state": "succeeded",
                "error_code": null,
            }),
            None,
            "succeeded",
            &now,
            correlation_id,
        )?;
        let response = json!({"state": "removed", "message": "worktree removed"});
        finish_persistent(
            &db,
            &scoped,
            "workspace.remove",
            &hash,
            &response.to_string(),
            STATE_COMPLETED,
        )
        .map_err(|error| DbCommandError::from_db(error, correlation_id))?;
        Ok(response)
    }
}

fn repository_view(
    repository_id: &str,
    project_id: &str,
    name: &str,
    canonical_root: &str,
    default_branch: &str,
    git_available: bool,
) -> Value {
    json!({
        "repository_id": repository_id,
        "project_id": project_id,
        "name": name,
        "canonical_root": canonical_root,
        "default_branch": default_branch,
        "git_available": git_available,
    })
}

fn workspace_view(
    workspace_id: &str,
    canonical_path: &str,
    branch_name: &str,
    dirty_state: &str,
    lease_state: &str,
) -> Value {
    json!({
        "workspace_id": workspace_id,
        "canonical_path": canonical_path,
        "branch_name": branch_name,
        "dirty_state": dirty_state,
        "lease_state": lease_state,
    })
}

fn git(root: &Path, args: &[&str]) -> Result<String, String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .output()
        .map_err(|error| format!("git could not be executed: {error}"))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        Err(if stderr.is_empty() {
            format!("git exited with {}", output.status)
        } else {
            stderr
        })
    }
}

#[allow(clippy::too_many_arguments)]
fn append_event(
    db: &Db,
    event_type: &str,
    aggregate_type: &str,
    aggregate_id: &str,
    payload: Value,
    previous: Option<&str>,
    state: &str,
    now: &str,
    correlation_id: &str,
) -> Result<(), DbCommandError> {
    let event = NewEvent {
        event_type: event_type.to_string(),
        aggregate_type: aggregate_type.to_string(),
        aggregate_id: aggregate_id.to_string(),
        source: EVENT_SOURCE.to_string(),
        correlation_id: Some(correlation_id.to_string()),
        causation_id: None,
        payload_json: payload.to_string(),
        occurred_at: now.to_string(),
        recorded_at: now.to_string(),
        canonical_preimage: rule::canonical_preimage(
            event_type,
            aggregate_type,
            aggregate_id,
            previous,
            state,
        ),
    };
    EventRepository::new(db)
        .append(&event)
        .map(|_| ())
        .map_err(|error| DbCommandError::from_db(error, correlation_id))
}

fn check_replay(
    db: &Db,
    scoped: &str,
    hash: &str,
    method: &str,
    correlation_id: &str,
) -> Result<Option<Value>, DbCommandError> {
    match read_idempotency_row(db, scoped) {
        Ok(Some(row)) => {
            if row.request_hash != hash {
                return Err(DbCommandError::conflict(
                    format!("same idempotency_key was used with a different {method} request"),
                    false,
                    correlation_id,
                ));
            }
            if row.state == STATE_COMPLETED {
                let Some(response) = row.response_json else {
                    return Err(DbCommandError::new(
                        "IPC_ERROR",
                        format!("completed {method} has no stored result"),
                        true,
                        correlation_id,
                    ));
                };
                let stored: Value = serde_json::from_str(response.as_str()).map_err(|error| {
                    DbCommandError::new(
                        "IPC_ERROR",
                        format!("stored {method} result is unreadable: {error}"),
                        true,
                        correlation_id,
                    )
                })?;
                return Ok(Some(stored));
            }
            Ok(None)
        }
        Ok(None) => Ok(None),
        Err(error) => Err(DbCommandError::from_db(error, correlation_id)),
    }
}

fn id_param(correlation_id: &str, params: &Value, method: &str) -> Result<String, DbCommandError> {
    let object = params
        .as_object()
        .ok_or_else(|| invalid(correlation_id, &format!("{method} requires an object")))?;
    for key in object.keys() {
        if key != "id" {
            return Err(invalid(
                correlation_id,
                &format!("IdRequest has an undeclared field: {key}"),
            ));
        }
    }
    if object.get("id").is_none() {
        return Err(invalid(correlation_id, "IdRequest must include id"));
    }
    let id = required_str(object, "id", correlation_id)?;
    if !(8..=128).contains(&id.len()) {
        return Err(invalid(correlation_id, "id must be 8..=128 characters"));
    }
    Ok(id.to_string())
}

fn scoped_page_size(
    object: &serde_json::Map<String, Value>,
    correlation_id: &str,
) -> Result<i64, DbCommandError> {
    let mut page_size = 50;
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
    Ok(page_size)
}

fn optional_scoped_filter(
    object: &serde_json::Map<String, Value>,
    key: &str,
    correlation_id: &str,
) -> Result<Option<String>, DbCommandError> {
    match object.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => value
            .as_str()
            .map(|text| Some(text.to_string()))
            .ok_or_else(|| invalid(correlation_id, &format!("{key} must be a string"))),
    }
}

fn optional_str<'a>(
    object: &'a serde_json::Map<String, Value>,
    key: &str,
    correlation_id: &str,
) -> Result<Option<&'a str>, DbCommandError> {
    match object.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(value) => value
            .as_str()
            .map(Some)
            .ok_or_else(|| invalid(correlation_id, &format!("{key} must be a string"))),
    }
}

fn read_db_error(error: rusqlite::Error) -> DbError {
    DbError::sqlite(DbErrorCode::EventReadFailed, "read row", error)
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

fn salt_for(instance_id: &str, hash: &str) -> String {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    instance_id.hash(&mut hasher);
    hash.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::DbRuntime;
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

    fn migrated_runtime(tag: &str) -> (TestRoot, WorkspaceRuntime, PathBuf) {
        let seq = SEQ.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "maestro-m3-workspaces-{tag}-{}-{seq}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).expect("create temp dir");
        let db_path = path.join("maestro.db");
        let runtime = DbRuntime::new(path.clone());
        runtime
            .migrate(
                "cid-migrate-workspaces",
                &format!("migrate-{tag}-{seq}"),
                "none",
            )
            .expect("real migration");
        let workspaces = WorkspaceRuntime::new(db_path.clone(), format!("inst-{tag}"));
        (TestRoot { path }, workspaces, db_path)
    }

    fn key(prefix: &str) -> String {
        format!("{prefix}-{}", SEQ.fetch_add(1, Ordering::Relaxed))
    }

    fn init_git_repo(root: &Path) -> (PathBuf, String) {
        let repo = root.join("sample-repo");
        std::fs::create_dir_all(&repo).expect("create repo dir");
        let run = |args: &[&str]| {
            let output = Command::new("git")
                .arg("-C")
                .arg(&repo)
                .args(args)
                .output()
                .expect("run git");
            assert!(
                output.status.success(),
                "git {:?} failed: {}",
                args,
                String::from_utf8_lossy(&output.stderr)
            );
            String::from_utf8_lossy(&output.stdout).trim().to_string()
        };
        run(&["init", "-b", "main"]);
        run(&["config", "user.email", "m3-d1@example.test"]);
        run(&["config", "user.name", "M3 D1 Test"]);
        std::fs::write(repo.join("README.md"), "m3 d1 worktree test\n").expect("write file");
        run(&["add", "README.md"]);
        run(&["commit", "-m", "initial commit"]);
        let head = run(&["rev-parse", "HEAD"]);
        (repo, head)
    }

    #[test]
    fn m3_d1_repository_workspace_lifecycle_is_real_and_idempotent() {
        let (root, workspaces, db_path) = migrated_runtime("lifecycle");
        let (repo, head) = init_git_repo(&root.path);

        // repository.add with replay + list/get
        let add_params = json!({
            "project_id": "project-m0",
            "canonical_root": repo.to_string_lossy(),
            "name": "Sample repo",
            "idempotency_key": key("repo-add"),
        });
        let repo_created = workspaces
            .repository_add("cid-repo-add", &add_params)
            .expect("repository.add");
        assert_eq!(
            repo_created,
            workspaces
                .repository_add("cid-repo-replay", &add_params)
                .expect("repository.add replay")
        );
        assert_eq!(repo_created["git_available"], true);
        assert_eq!(repo_created["default_branch"], "main");
        let repository_id = repo_created["repository_id"].as_str().unwrap().to_string();
        assert_eq!(repository_id.len(), 21);
        let listed = workspaces
            .repository_list("cid-repo-list", &json!({"project_id": "project-m0"}))
            .expect("repository.list");
        assert_eq!(listed["items"].as_array().unwrap().len(), 1);
        let got = workspaces
            .repository_get("cid-repo-get", &json!({"id": repository_id}))
            .expect("repository.get");
        assert_eq!(got["canonical_root"], repo_created["canonical_root"]);

        // workItem.create persists repository_id on the revision, then M2
        // iteration/task commands produce a real development task.
        let work_items = WorkItemRuntime::new(db_path.clone(), "inst-m3".to_string());
        let created = work_items
            .create(
                "cid-wi",
                &json!({
                    "project_id": "project-m0",
                    "title": "M3 D1 workspace",
                    "description": "real worktree",
                    "priority": "normal",
                    "repository_id": repository_id,
                    "idempotency_key": key("wi"),
                }),
            )
            .expect("workItem.create");
        let work_item_id = created["work_item_id"].as_str().unwrap().to_string();
        let revision_id = created["current_revision_id"].as_str().unwrap().to_string();
        let revision_repo: Option<String> = {
            let connection = rusqlite::Connection::open(&db_path).unwrap();
            connection
                .query_row(
                    "SELECT repository_id FROM work_item_revisions WHERE work_item_revision_id = ?1",
                    [revision_id.as_str()],
                    |row| row.get(0),
                )
                .unwrap()
        };
        assert_eq!(revision_repo.as_deref(), Some(repository_id.as_str()));

        let tasks = TaskRuntime::new(db_path.clone(), "inst-m3".to_string());
        let iteration = tasks
            .iteration_create(
                "cid-it",
                &json!({
                    "work_item_id": work_item_id,
                    "work_item_revision_id": revision_id,
                    "name": "Iteration 1",
                    "goal": "workspace isolation",
                    "exit_criteria": ["worktree created"],
                    "idempotency_key": key("it"),
                }),
            )
            .expect("iteration.create");
        let iteration_id = iteration["iteration_id"].as_str().unwrap().to_string();
        let batch = tasks
            .task_create_batch(
                "cid-batch",
                &json!({
                    "work_item_id": work_item_id,
                    "iteration_id": iteration_id,
                    "tasks": [{
                        "task_key": "T-1",
                        "title": "Isolate worktree",
                        "iteration_id": iteration_id,
                        "acceptance_criteria": ["worktree exists"],
                    }],
                    "idempotency_key": key("batch"),
                }),
            )
            .expect("developmentTask.createBatch");
        let development_task_id = batch["created_task_ids"][0].as_str().unwrap().to_string();

        // workspace.create via development task id provisions a real node task
        // and runs a real `git worktree add`.
        let create_params = json!({
            "node_task_id": development_task_id,
            "repository_id": repository_id,
            "base_commit": head,
            "workspace_type": "git_worktree",
            "idempotency_key": key("ws-create"),
        });
        let workspace = workspaces
            .workspace_create("cid-ws-create", &create_params)
            .expect("workspace.create");
        assert_eq!(
            workspace,
            workspaces
                .workspace_create("cid-ws-replay", &create_params)
                .expect("workspace.create replay")
        );
        assert_eq!(workspace["dirty_state"], "clean");
        assert_eq!(workspace["lease_state"], "held");
        let workspace_id = workspace["workspace_id"].as_str().unwrap().to_string();
        let path = PathBuf::from(workspace["canonical_path"].as_str().unwrap());
        assert!(path.exists(), "worktree directory must exist");
        assert!(path.join("README.md").exists());
        let branch = workspace["branch_name"].as_str().unwrap().to_string();
        assert_eq!(branch, format!("maestro/{workspace_id}"));
        let real_head = git(&path, &["rev-parse", "HEAD"]).expect("worktree head");
        assert_eq!(real_head, head);
        let real_branch = git(&path, &["symbolic-ref", "--short", "HEAD"]).expect("branch");
        assert_eq!(real_branch, branch);

        // Real rows + events.
        {
            let connection = rusqlite::Connection::open(&db_path).unwrap();
            let workspace_rows: i64 = connection
                .query_row("SELECT COUNT(*) FROM task_workspaces", [], |row| row.get(0))
                .unwrap();
            assert_eq!(workspace_rows, 1);
            let node_rows: i64 = connection
                .query_row(
                    "SELECT COUNT(*) FROM node_tasks WHERE task_kind = 'development_task'",
                    [],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(node_rows, 1);
            let run_rows: i64 = connection
                .query_row("SELECT COUNT(*) FROM workflow_runs", [], |row| row.get(0))
                .unwrap();
            assert_eq!(run_rows, 1);
        }

        // workspace.get / list
        let got_ws = workspaces
            .workspace_get("cid-ws-get", &json!({"id": workspace_id}))
            .expect("workspace.get");
        assert_eq!(got_ws["workspace_id"], workspace_id);
        let listed_ws = workspaces
            .workspace_list(
                "cid-ws-list",
                &json!({"node_task_id": format!("nt-{development_task_id}")}),
            )
            .expect("workspace.list");
        assert_eq!(listed_ws["items"].as_array().unwrap().len(), 1);

        // Modify the worktree to make it dirty, then real capture.
        std::fs::write(path.join("README.md"), "dirty change\n").unwrap();
        let capture_params = json!({
            "workspace_id": workspace_id,
            "idempotency_key": key("ws-capture"),
        });
        let captured = workspaces
            .workspace_capture("cid-ws-capture", &capture_params)
            .expect("workspace.capture");
        assert_eq!(captured["dirty_state"], "dirty");
        assert_eq!(
            captured,
            workspaces
                .workspace_capture("cid-ws-capture-replay", &capture_params)
                .expect("capture replay")
        );

        // workspace.remove removes the real worktree and branch.
        let remove_params = json!({
            "workspace_id": workspace_id,
            "confirm_no_active_attempt": true,
            "idempotency_key": key("ws-remove"),
        });
        let removed = workspaces
            .workspace_remove("cid-ws-remove", &remove_params)
            .expect("workspace.remove");
        assert_eq!(removed["state"], "removed");
        assert!(!path.exists(), "worktree directory must be removed");
        let gone = git(&repo, &["branch", "--list", &branch]).expect("branch list");
        assert!(gone.trim().is_empty());

        // Events: workspace.created / state.changed / operation.changed persisted.
        {
            let connection = rusqlite::Connection::open(&db_path).unwrap();
            let count = |event_type: &str| -> i64 {
                connection
                    .query_row(
                        "SELECT COUNT(*) FROM events WHERE event_type = ?1",
                        [event_type],
                        |row| row.get(0),
                    )
                    .unwrap()
            };
            assert_eq!(count("workspace.created"), 1);
            assert_eq!(count("workspace.state.changed"), 2);
            assert_eq!(count("workspace.operation.changed"), 3);
        }

        // Guards: invalid repo / workspace type / node task.
        assert!(workspaces
            .workspace_create(
                "cid-ws-bad-type",
                &json!({
                    "node_task_id": development_task_id,
                    "repository_id": repository_id,
                    "base_commit": head,
                    "workspace_type": "isolated_copy",
                    "idempotency_key": key("bad-type"),
                }),
            )
            .is_err());
        assert!(workspaces
            .workspace_create(
                "cid-ws-bad-node",
                &json!({
                    "node_task_id": "missing-node-task",
                    "repository_id": repository_id,
                    "base_commit": head,
                    "idempotency_key": key("bad-node"),
                }),
            )
            .is_err());
        assert!(workspaces
            .repository_add(
                "cid-repo-bad",
                &json!({
                    "project_id": "project-m0",
                    "canonical_root": root.path.join("does-not-exist").to_string_lossy(),
                    "idempotency_key": key("bad-repo"),
                }),
            )
            .is_err());
    }
}
