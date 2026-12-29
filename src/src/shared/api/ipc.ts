/**
 * Typed IPC facade for the seventeen implemented commands declared in
 * contracts/commands.yaml: the three TASK-I1.1-015 system commands, the four
 * additive DB diagnostics commands from contract 1.5.0 (TASK-I1.1-016), the
 * read-only `event.replay` implemented by TASK-I1.1-006, the three discovery
 * commands (`agentClient.list`, `cli.list`, `cli.scan`) implemented by
 * TASK-I1.1-013, the two M0 D5 work item commands (`workItem.create`,
 * `workItem.list`) of contract 1.7.0, the M0 D8 additive `workItem.setStatus`
 * board-state command, and the three M0 D6 dispatch commands
 * (`execution.dispatchPrompt` additive, plus the already-declared
 * `workflowRun.list` / `executionLog.list`). `event.subscribe` is declared but
 * unimplemented, so it is deliberately absent.
 *
 * No other command name can be sent through this facade. Build identity and
 * runtime status are supplied by the Rust process, never by this module.
 */

export const ALLOWED_COMMANDS = [
  "system.getStatus",
  "system.getVersion",
  "system.shutdown",
  "db.getStatus",
  "db.migrate",
  "db.backup",
  "db.restore",
  "event.replay",
  "agentClient.list",
  "cli.list",
  "cli.scan",
  "cli.register",
  "workItem.create",
  "workItem.bindRevisions",
  "workItem.list",
  "workItem.setStatus",
  "role.create",
  "role.list",
  "role.get",
  "role.publish",
  "role.updateDraft",
  "team.create",
  "team.list",
  "team.get",
  "team.publish",
  "employee.create",
  "employee.list",
  "employee.get",
  "employee.disable",
  "workflow.create",
  "workflow.list",
  "workflow.get",
  "workflow.publish",
  "workflow.setNodeRole",
  "workflow.validate",
  "iteration.create",
  "iteration.list",
  "iteration.get",
  "iteration.transition",
  "developmentTask.createBatch",
  "developmentTask.list",
  "developmentTask.get",
  "developmentTask.claim",
  "developmentTask.transition",
  "developmentTask.releaseClaim",
  "repository.add",
  "repository.list",
  "repository.get",
  "workspace.create",
  "workspace.list",
  "workspace.get",
  "workspace.capture",
  "workspace.remove",
  "artifact.register",
  "artifact.list",
  "artifact.get",
  "artifact.open",
  "handoff.list",
  "handoff.get",
  "handoff.accept",
  "handoff.consume",
  "defect.create",
  "defect.get",
  "defect.list",
  "defect.triage",
  "rework.createCycle",
  "rework.get",
  "rework.list",
  "rework.transition",
  "execution.createPlan",
  "execution.validatePlan",
  "execution.createRun",
  "execution.dispatchPrompt",
  "workflowRun.list",
  "workflowRun.cancel",
  "executionLog.list",
  "builtinJob.adopt",
  "builtinJob.list",
  "team.removeMember",
  "workflow.updateDraft",
  "workflow.deprecate",
  "builtinWorkflow.list",
  "builtinWorkflow.adopt",
] as const;

/** `$defs/EventReplay` bounds: `after_cursor >= 0`, `1 <= limit <= 1000`. */
export const EVENT_REPLAY_MIN_CURSOR = 0;
export const EVENT_REPLAY_MIN_LIMIT = 1;
export const EVENT_REPLAY_MAX_LIMIT = 1_000;
/**
 * The implementation clamps every page to 50 rows (contract max is 1000). The
 * UI never asks for more: a huge `limit` would only make the bound invisible.
 */
export const EVENT_PAGE_SERVER_LIMIT = 50;
/** The `outbox` projection on `SystemStatus` is bounded to ten rows. */
export const OUTBOX_PROJECTION_LIMIT = 10;

/** `AppendOutcome` values an `event_cursor` append can report. */
export const APPEND_OUTCOMES = ["inserted", "duplicate", "skipped"] as const;
export type AppendOutcome = (typeof APPEND_OUTCOMES)[number];

/** The seven states of the outbox state machine in `contracts/schema.sql`. */
export const OUTBOX_STATES = [
  "pending",
  "processing",
  "delivered",
  "dispatch_unknown",
  "retry_wait",
  "dead_letter",
  "cancelled",
] as const;
export type OutboxState = (typeof OUTBOX_STATES)[number];

/**
 * The two `mode` values of `contracts/ipc.schema.json#/$defs/ShutdownRequest`.
 * `graceful` stops a live daemon and leaves its STOPPED publication in place;
 * `force_after_confirmation` additionally clears that publication once nothing
 * runs any more, which is what makes a later start possible without inventing
 * a fourth command.
 */
export const SHUTDOWN_MODES = ["graceful", "force_after_confirmation"] as const;

export type ShutdownMode = (typeof SHUTDOWN_MODES)[number];

/** Out-of-contract argument used only by the diagnostics boundary probe. */
export const CONTRACT_PROBE_ARGUMENT = "diagnostic_probe";

/** Additive, frozen log identity (contract version stays 1.6.0). */
export const DIAGNOSTIC_LOG_SCHEMA = "maestro.log/1.6.0";

/** The only stages allowed to produce a causation token. */
export const CAUSATION_STAGES = ["command", "event", "attempt", "host"] as const;
export type CausationStage = (typeof CAUSATION_STAGES)[number];

/** Absolute end-of-string: JS `$` would still accept a trailing line terminator. */
const CAUSATION_ID_PATTERN =
  /^cause-(?:command|event|attempt|host)-(?:[0-9a-f]{16}|unavailable)(?![\s\S])/;

export type AllowedCommand = (typeof ALLOWED_COMMANDS)[number];

export interface BuildIdentityView {
  readonly app: string;
  readonly version: string;
  readonly build_channel: string;
  readonly commit: string;
  readonly build_id: string;
  readonly contract_version: string;
  readonly data_source: string;
  readonly mock_mode: string;
}

export interface VersionInfoView {
  readonly product_version: string;
  readonly contract_version: string;
  readonly db_schema_version?: string;
}

/**
 * `SystemStatus` from contract 1.6.0, where the daemon health fields are now
 * formally declared (they were `additionalProperties: true` extras in 1.5.0).
 * Every health field is still optional because a daemon that never answered
 * cannot report one; `asSystemStatus` fails closed on a wrong type.
 */
export interface SystemStatusView {
  readonly daemon_state: string;
  readonly db_state: string;
  readonly active_runs: number;
  readonly correlation_id: string;
  /** Additive 1.6.0 diagnostics: derived from the same cid, never a substitute. */
  readonly causation_id?: string;
  readonly log_schema?: string;
  readonly scan_state?: string;
  readonly reason?: string;
  readonly instance_id?: string;
  readonly pid?: number;
  readonly parent_pid?: number;
  readonly heartbeat_seq?: number;
  readonly heartbeat_at?: string;
  readonly started_at?: string;
  readonly uptime_ms?: number;
  readonly build?: BuildIdentityView;
  /**
   * TASK-I1.1-006 read-only diagnostics. These three are still undeclared
   * `additionalProperties` extras of `SystemStatus` (their formalisation is
   * 1.7.1 debt), so every one of them is optional and fails closed on a
   * wrong type rather than being defaulted.
   */
  readonly event_cursor?: number;
  readonly last_append?: LastAppendView;
  readonly outbox?: readonly OutboxEntryView[];
}

/** The outcome of the append that `system.getStatus` itself performed. */
export interface LastAppendView {
  readonly event_id: string;
  readonly outcome: AppendOutcome;
  readonly cursor: number;
}

/**
 * One bounded row of the outbox projection. `lease_owner_present` never carries
 * the owner string itself: the UI only needs to know that a lease is held.
 */
export interface OutboxEntryView {
  readonly outbox_id: string;
  readonly action: string;
  readonly state: OutboxState;
  readonly attempts: number;
  readonly lease_owner_present: boolean;
  readonly delivered_at: string | null;
}

/** `$defs/EventEnvelope` (all declared fields, `additionalProperties: false`). */
export interface EventEnvelopeView {
  readonly event_id: string;
  readonly cursor: number;
  readonly event_type: string;
  readonly aggregate_type: string;
  readonly aggregate_id: string;
  readonly correlation_id?: string | null;
  readonly causation_id?: string | null;
  readonly source: string;
  readonly occurred_at: string;
  readonly payload: Record<string, unknown>;
  readonly contract_version?: string;
  readonly schema_version?: number;
}

/** `$defs/EventPage`: exactly `events` and `next_cursor`. */
export interface EventPageView {
  readonly events: readonly EventEnvelopeView[];
  readonly next_cursor: number;
}

/** Wire arguments of `event.replay` (`$defs/EventReplay`). */
export interface ReplayEventsParams {
  readonly afterCursor: number;
  readonly limit: number;
}

/** `$defs/OperationResult`: `state` is required, the rest are contract-allowed extras. */
export interface OperationResultView {
  readonly state: string;
  readonly message?: string;
  /** The id the Desktop wrote to stdout and sent to the Daemon as JSON-RPC `id`. */
  readonly correlation_id?: string;
  /** V2.0 REQ-V2-08 additive optional: workflowRun.cancel inside the 10 s window. */
  readonly within_window?: boolean;
  /** V2.0 REQ-V2-08 additive optional: effective withdraw elapsed milliseconds. */
  readonly elapsed_ms?: number;
  /** V2.0 REQ-V2-08 additive optional: the Run the operation applied to. */
  readonly workflow_run_id?: string;
}

/** The `db_state` values from `contracts/ipc.schema.json#/$defs/DbGetStatusResult`. */
export const DB_STATES = [
  "NOT_INITIALIZED",
  "READY",
  "MIGRATION_REQUIRED",
  "UNSTARTABLE",
  "ERROR",
] as const;

export type DbState = (typeof DB_STATES)[number];

/** The only two `failure_injection` values of `DbMigrateRequest`. */
export const DB_FAILURE_INJECTIONS = ["none", "broken_initial"] as const;
export type DbFailureInjection = (typeof DB_FAILURE_INJECTIONS)[number];

export interface DbMigrationInfoView {
  readonly version: number;
  readonly file_name: string;
  readonly checksum: string;
}

export interface DbWaivedInfoView {
  readonly version: number;
  readonly file_name: string;
  readonly reason: string;
}

export interface DbBackupInfoView {
  readonly backup_id: string;
  readonly schema_version: string | null;
  readonly created_at: string;
  readonly bytes: number;
  readonly sha256: string;
}

export interface DbInjectionStatusView {
  readonly target_database: string;
  readonly migration_file: string;
  readonly failure_kind: "syntax_error";
  readonly db_state: DbState;
  readonly last_error_code: string | null;
  readonly unstartable: boolean;
  readonly unstartable_marker: string | null;
}

export interface DbStatusView {
  readonly db_state: DbState;
  readonly schema_version: string | null;
  readonly latest_schema_version: string;
  readonly database_file: string;
  readonly unstartable: boolean;
  readonly backup_dir: string;
  readonly backup_count: number;
  readonly applied_migrations: readonly DbMigrationInfoView[];
  readonly waived_migrations: readonly DbWaivedInfoView[];
  readonly backups: readonly DbBackupInfoView[];
  readonly idempotency_scope: "persistent" | "session_only";
  readonly injection: DbInjectionStatusView;
  readonly correlation_id: string;
}

export interface DbMigrateResultView {
  readonly state: "MIGRATED" | "NOOP" | "IDEMPOTENT_REPLAY";
  readonly target: "MAIN" | "INJECTION_SCRATCH";
  readonly schema_version: string | null;
  readonly applied_count: number;
  readonly waived_count: number;
  readonly applied_migrations: readonly DbMigrationInfoView[];
  readonly waived_migrations: readonly DbWaivedInfoView[];
  readonly pre_migration_backup_id: string | null;
  readonly replayed: boolean;
  readonly correlation_id: string;
}

export interface DbBackupResultView {
  readonly state: "BACKED_UP" | "IDEMPOTENT_REPLAY";
  readonly backup_id: string;
  readonly snapshot_path: string;
  readonly metadata_path: string;
  readonly snapshot_bytes: number;
  readonly snapshot_sha256: string;
  readonly schema_version: string | null;
  readonly created_at: string;
  readonly replayed: boolean;
  readonly correlation_id: string;
}

export interface DbRestoreResultView {
  readonly state: "RESTORED" | "IDEMPOTENT_REPLAY";
  readonly restored_backup_id: string;
  readonly pre_restore_backup_id: string;
  readonly schema_version: string | null;
  readonly restored_snapshot_sha256: string;
  readonly restored_snapshot_bytes: number;
  readonly replayed: boolean;
  readonly correlation_id: string;
}

export interface RestoreDbParams {
  readonly backupId: string;
  readonly expectedVersion: string;
  readonly idempotencyKey: string;
  /** Must be the literal `true`; the daemon rejects anything else. */
  readonly confirm: true;
}

/**
 * Display-only projection of the last `db.*` mutation result.
 *
 * Every field is copied from the real IPC response by `App.tsx`; the page uses
 * this only to render. It is deliberately kept away from the status snapshot so
 * the automatic `db.getStatus` refresh cannot overwrite the mutation result.
 */
export interface DbMutationView {
  readonly kind: "migrate" | "backup" | "restore";
  readonly state: string;
  readonly backup_id: string | null;
  readonly snapshot_path: string | null;
  readonly metadata_path: string | null;
  readonly schema_version: string | null;
  readonly pre_restore_backup_id: string | null;
  readonly correlation_id: string;
}

/**
 * `$defs/WorkItem` from contract 1.7.0. `current_revision_id` is optional;
 * M0 omits it rather than fabricating one. Parsing fails closed on any
 * undeclared field, matching the schema's `additionalProperties: false`.
 */
export interface WorkItemView {
  readonly work_item_id: string;
  readonly project_id: string;
  readonly title: string;
  readonly status: string;
  readonly current_revision_id?: string;
  readonly version?: number;
}

/** `$defs/WorkItemList`: exactly `items` and a nullable `next_cursor`. */
export interface WorkItemListView {
  readonly items: readonly WorkItemView[];
  readonly next_cursor: string | null;
}

/** Wire args of the frozen `WorkItemCreate` request. */
export interface CreateWorkItemParams {
  readonly projectId: string;
  readonly title: string;
  readonly description: string;
  readonly priority: "low" | "normal" | "high" | "urgent";
  readonly idempotencyKey: string;
  readonly repositoryId?: string;
}

export const WORK_ITEM_PRIORITIES = ["low", "normal", "high", "urgent"] as const;
export type WorkItemPriority = (typeof WORK_ITEM_PRIORITIES)[number];

/** Wire args of `workItem.list` (`$defs/ListRequest`). */
export interface ListWorkItemsParams {
  readonly pageSize?: number;
  readonly cursor?: string | null;
}

/** The three target statuses `workItem.setStatus` may write (M0 D8 additive). */
export const WORK_ITEM_BOARD_TARGETS = ["draft", "running", "accepted"] as const;
export type WorkItemBoardTargetStatus = (typeof WORK_ITEM_BOARD_TARGETS)[number];

/**
 * Contract 1.10.0 (S4-I additive): one member row carried by `team.get`'s
 * `members` array. `role_*` / `job_key` / `role_name` are null when the member
 * has no role qualification yet.
 */
export interface TeamMemberView {
  readonly team_member_id: string;
  readonly employee_id: string;
  readonly display_name: string;
  readonly priority: number;
  readonly is_backup: boolean;
  readonly enabled: boolean;
  readonly role_version_id: string | null;
  readonly role_id: string | null;
  readonly job_key: string | null;
  readonly role_name: string | null;
}

/**
 * `$defs/Asset` from contract 1.7.0 (additionalProperties:true). M2 exposes
 * the frozen declared keys plus the real display fields the runtime returns.
 */
export interface AssetView {
  /** Contract 1.10.0 additive: display name returned by list/get for tables. */
  readonly name?: string;
  readonly asset_id: string;
  readonly version_id: string;
  readonly status: string;
  readonly deprecated_at: string | null;
  readonly deprecated_by: string | null;
  readonly superseded_by_version_id: string | null;
  readonly asset_type?: string;
  readonly version?: number;
  /**
   * Additive (`$defs/Asset` is additionalProperties:true): latest unpublished
   * version id projected by `role.list` / `role.get` while a `role.updateDraft`
   * draft is pending on a published role. Null/absent means no pending draft.
   */
  readonly draft_version_id?: string | null;
  /** Contract 1.10.0 additive: real member rows appended by `team.get` only. */
  members?: readonly TeamMemberView[];
  /**
   * S4-I additive (`Asset` is additionalProperties:true): `workflow.get` only
   * carries the workflow's real nodes, edges, gates and gate_options plus a
   * read-side role availability projection (`role_state` / `role_block_reason`).
   */
  nodes?: readonly WorkflowNodeView[];
  edges?: readonly WorkflowEdgeView[];
  gates?: readonly string[];
  gate_options?: Readonly<Record<string, unknown>>;
  builtin_key?: string | null;
}

/** One `workflow_nodes` row projected by `workflow.get` / `builtinWorkflow.list`. */
export interface WorkflowNodeView {
  readonly node_key: string;
  readonly title: string;
  readonly node_type: string;
  readonly required_role_version_id: string | null;
  readonly instruction_template?: string;
  readonly node_config?: Readonly<Record<string, unknown>>;
  /** S4-I projection: ready | blocked | unassigned (absent on builtinWorkflow.list). */
  readonly role_state?: string;
  /** S4-I projection: names the exact missing/unavailable role version when blocked. */
  readonly role_block_reason?: string | null;
}

/** One `workflow_edges` row projected by `workflow.get` / `builtinWorkflow.list`. */
export interface WorkflowEdgeView {
  readonly from_node_key: string;
  readonly to_node_key: string;
  readonly dependency_mode?: string;
}

/** `$defs/AssetList`: exactly `items`. */
export interface AssetListView {
  readonly items: readonly AssetView[];
}

/** Wire args of `role.create` (`$defs/RoleCreate`). */
export interface CreateRoleParams {
  readonly name: string;
  readonly responsibility: string;
  readonly description?: string;
  readonly skills?: readonly string[];
  readonly inputSchema?: Record<string, unknown>;
  readonly outputSchema?: Record<string, unknown>;
  readonly acceptanceRules?: readonly unknown[];
  readonly idempotencyKey: string;
}

/** Wire args of `role.publish` (`$defs/PublishAsset`). */
export interface PublishAssetParams {
  readonly assetId: string;
  readonly draftVersionId: string;
  readonly idempotencyKey: string;
}

/** Wire args of `role.updateDraft` (`$defs/RoleUpdate`). */
export interface UpdateRoleDraftParams {
  readonly roleId: string;
  readonly expectedVersion: number;
  readonly draft?: {
    readonly name?: string;
    readonly responsibility?: string;
    readonly description?: string;
    readonly skills?: readonly string[];
    readonly inputSchema?: Record<string, unknown>;
    readonly outputSchema?: Record<string, unknown>;
    readonly acceptanceRules?: readonly unknown[];
  };
  readonly idempotencyKey: string;
}

/** Wire args of `role.list` (`$defs/ListRequest`). */
export interface ListAssetsParams {
  readonly pageSize?: number;
  readonly cursor?: string | null;
}

/** M2 D2: one team member as accepted by `team.create` (`members` array). */
export interface TeamMemberInput {
  readonly employeeId: string;
  readonly priority?: number;
  readonly isBackup?: boolean;
}

/** Wire args of `team.create` (`$defs/TeamCreate`). */
export interface CreateTeamParams {
  readonly name: string;
  readonly description?: string;
  readonly members: readonly TeamMemberInput[];
  readonly idempotencyKey: string;
}

/** `$defs/Employee` from contract 1.7.0. */
export interface EmployeeView {
  readonly employee_id: string;
  readonly display_name: string;
  readonly status: string;
  readonly role_ids?: readonly string[];
  readonly version?: number;
}

/** `$defs/EmployeeList`. */
export interface EmployeeListView {
  readonly items: readonly EmployeeView[];
  readonly next_cursor: string | null;
}

/** Wire args of `employee.create` (`$defs/EmployeeCreate`). */
export interface CreateEmployeeParams {
  readonly displayName: string;
  readonly description?: string;
  readonly skillTags?: readonly string[];
  readonly roleIds?: readonly string[];
  readonly idempotencyKey: string;
}

/** Wire args of `employee.disable` (`$defs/IdempotentIdRequest`). */
export interface DisableEmployeeParams {
  readonly id: string;
  readonly idempotencyKey: string;
}

/** Wire args of `builtinJob.adopt` (`$defs/BuiltinJobAdoptRequest`, contract 1.9.0). */
export interface AdoptBuiltinJobParams {
  /** Built-in job key; at least one of jobKey / roleVersionId is required. */
  readonly jobKey?: string;
  /** Built-in role version id; at least one of jobKey / roleVersionId is required. */
  readonly roleVersionId?: string;
  /** Target draft team version that receives the new employee. */
  readonly teamVersionId: string;
  readonly idempotencyKey: string;
}

/** `$defs/BuiltinJobAdoptResult` (contract 1.9.0, additionalProperties: false). */
export interface BuiltinJobAdoptResultView {
  readonly employee_id: string;
  readonly team_member_id: string;
  readonly role_id: string;
  readonly role_version_id: string;
  readonly job_key: string;
  readonly team_version_id: string;
}

const BUILTIN_JOB_ADOPT_RESULT_FIELDS = [
  "employee_id",
  "team_member_id",
  "role_id",
  "role_version_id",
  "job_key",
  "team_version_id",
] as const;

/** Strict parser for `$defs/BuiltinJobAdoptResult` (no undeclared fields). */
export function asBuiltinJobAdoptResult(value: unknown): BuiltinJobAdoptResultView {
  if (!isRecord(value)) {
    throw new IpcContractError("BuiltinJobAdoptResult must be an object");
  }
  for (const key of Object.keys(value)) {
    if (!(BUILTIN_JOB_ADOPT_RESULT_FIELDS as readonly string[]).includes(key)) {
      throw new IpcContractError(`BuiltinJobAdoptResult has an undeclared field: ${key}`);
    }
  }
  return {
    employee_id: readString(value, "employee_id"),
    team_member_id: readString(value, "team_member_id"),
    role_id: readString(value, "role_id"),
    role_version_id: readString(value, "role_version_id"),
    job_key: readString(value, "job_key"),
    team_version_id: readString(value, "team_version_id"),
  };
}

/**
 * `$defs/BuiltinJobView` (contract 1.10.0, additionalProperties: false): one
 * seeded built-in job with all three verbatim job sections.
 */
export interface BuiltinJobView {
  readonly job_key: string;
  readonly name: string;
  readonly role_id: string;
  readonly role_version_id: string;
  readonly role_status: string;
  readonly version_status: string;
  readonly definition: string;
  readonly responsibility: string;
  readonly capability_requirements: readonly string[];
  readonly skills: readonly string[];
  readonly prompt: string;
  readonly execution_rules: string;
  readonly skill_catalog: string;
}

/** `$defs/BuiltinJobList` (contract 1.10.0): exactly `items`. */
export interface BuiltinJobListView {
  readonly items: readonly BuiltinJobView[];
}

/** Wire args of `team.removeMember` (`$defs/TeamRemoveMember`, contract 1.10.0). */
export interface RemoveTeamMemberParams {
  readonly teamVersionId: string;
  readonly teamMemberId: string;
  readonly idempotencyKey: string;
}

/** `$defs/TeamRemoveMemberResult` (contract 1.10.0, additionalProperties: false). */
export interface TeamMemberRemovedView {
  readonly team_version_id: string;
  readonly team_member_id: string;
  readonly employee_id: string;
  readonly removed: boolean;
}

const BUILTIN_JOB_VIEW_FIELDS = [
  "job_key",
  "name",
  "role_id",
  "role_version_id",
  "role_status",
  "version_status",
  "definition",
  "responsibility",
  "capability_requirements",
  "skills",
  "prompt",
  "execution_rules",
  "skill_catalog",
] as const;

function readStringArray(value: Record<string, unknown>, key: string): readonly string[] {
  const field = value[key];
  if (!Array.isArray(field) || field.some((entry) => typeof entry !== "string")) {
    throw new IpcContractError(`${key} must be an array of strings`);
  }
  return [...(field as string[])];
}

/** Strict parser for `$defs/BuiltinJobView` (no undeclared fields). */
export function asBuiltinJob(value: unknown): BuiltinJobView {
  if (!isRecord(value)) throw new IpcContractError("BuiltinJobView must be an object");
  for (const key of Object.keys(value)) {
    if (!(BUILTIN_JOB_VIEW_FIELDS as readonly string[]).includes(key)) {
      throw new IpcContractError(`BuiltinJobView has an undeclared field: ${key}`);
    }
  }
  return {
    job_key: readString(value, "job_key"),
    name: readString(value, "name"),
    role_id: readString(value, "role_id"),
    role_version_id: readString(value, "role_version_id"),
    role_status: readString(value, "role_status"),
    version_status: readString(value, "version_status"),
    definition: readString(value, "definition"),
    responsibility: readString(value, "responsibility"),
    capability_requirements: readStringArray(value, "capability_requirements"),
    skills: readStringArray(value, "skills"),
    prompt: readString(value, "prompt"),
    execution_rules: readString(value, "execution_rules"),
    skill_catalog: readString(value, "skill_catalog"),
  };
}

/** Strict parser for `$defs/BuiltinJobList`: exactly `items`. */
export function asBuiltinJobList(value: unknown): BuiltinJobListView {
  if (!isRecord(value)) throw new IpcContractError("BuiltinJobList must be an object");
  for (const key of Object.keys(value)) {
    if (key !== "items") throw new IpcContractError(`BuiltinJobList has an undeclared field: ${key}`);
  }
  return { items: readArray(value, "items", asBuiltinJob) };
}

/** `$defs/BuiltinWorkflowView` (contract 1.12.0, additionalProperties: false). */
export interface BuiltinWorkflowView {
  readonly builtin_key: string;
  readonly name: string;
  readonly workflow_id: string;
  readonly workflow_version_id: string;
  readonly workflow_status: string;
  readonly version_status: string;
  readonly version_no: number;
  readonly description: string;
  readonly gates: readonly string[];
  readonly gate_options: Readonly<Record<string, unknown>>;
  readonly nodes: readonly WorkflowNodeView[];
  readonly edges: readonly WorkflowEdgeView[];
}

/** `$defs/BuiltinWorkflowList` (contract 1.12.0): exactly `items`. */
export interface BuiltinWorkflowListView {
  readonly items: readonly BuiltinWorkflowView[];
}

/** Wire args of `builtinWorkflow.adopt` (`$defs/BuiltinWorkflowAdoptRequest`, contract 1.12.0). */
export interface AdoptBuiltinWorkflowParams {
  readonly builtinKey: string;
  readonly name: string;
  readonly idempotencyKey: string;
}

/** `$defs/BuiltinWorkflowAdoptResult` (contract 1.12.0, additionalProperties: false). */
export interface BuiltinWorkflowAdoptResultView {
  readonly workflow_id: string;
  readonly workflow_version_id: string;
  readonly builtin_key: string;
  readonly name: string;
  readonly status: string;
  readonly version_no: number;
}

const BUILTIN_WORKFLOW_VIEW_FIELDS = [
  "builtin_key",
  "name",
  "workflow_id",
  "workflow_version_id",
  "workflow_status",
  "version_status",
  "version_no",
  "description",
  "gates",
  "gate_options",
  "nodes",
  "edges",
] as const;

/** Strict parser for `$defs/BuiltinWorkflowView` (no undeclared fields). */
export function asBuiltinWorkflow(value: unknown): BuiltinWorkflowView {
  if (!isRecord(value)) throw new IpcContractError("BuiltinWorkflowView must be an object");
  for (const key of Object.keys(value)) {
    if (!(BUILTIN_WORKFLOW_VIEW_FIELDS as readonly string[]).includes(key)) {
      throw new IpcContractError(`BuiltinWorkflowView has an undeclared field: ${key}`);
    }
  }
  const versionNo = value["version_no"];
  if (typeof versionNo !== "number" || !Number.isInteger(versionNo) || versionNo < 1) {
    throw new IpcContractError("BuiltinWorkflowView.version_no must be a positive integer");
  }
  const gateOptions = value["gate_options"];
  if (!isRecord(gateOptions) || Array.isArray(gateOptions)) {
    throw new IpcContractError("BuiltinWorkflowView.gate_options must be an object");
  }
  const nodes = value["nodes"];
  if (!Array.isArray(nodes)) {
    throw new IpcContractError("BuiltinWorkflowView.nodes must be an array");
  }
  const edges = value["edges"];
  if (!Array.isArray(edges)) {
    throw new IpcContractError("BuiltinWorkflowView.edges must be an array");
  }
  return {
    builtin_key: readString(value, "builtin_key"),
    name: readString(value, "name"),
    workflow_id: readString(value, "workflow_id"),
    workflow_version_id: readString(value, "workflow_version_id"),
    workflow_status: readString(value, "workflow_status"),
    version_status: readString(value, "version_status"),
    version_no: versionNo,
    description: readString(value, "description"),
    gates: readStringArray(value, "gates"),
    gate_options: gateOptions,
    nodes: nodes.map(asWorkflowNode),
    edges: edges.map(asWorkflowEdge),
  };
}

/** Strict parser for `$defs/BuiltinWorkflowList`: exactly `items`. */
export function asBuiltinWorkflowList(value: unknown): BuiltinWorkflowListView {
  if (!isRecord(value)) throw new IpcContractError("BuiltinWorkflowList must be an object");
  for (const key of Object.keys(value)) {
    if (key !== "items") {
      throw new IpcContractError(`BuiltinWorkflowList has an undeclared field: ${key}`);
    }
  }
  return { items: readArray(value, "items", asBuiltinWorkflow) };
}

const BUILTIN_WORKFLOW_ADOPT_RESULT_FIELDS = [
  "workflow_id",
  "workflow_version_id",
  "builtin_key",
  "name",
  "status",
  "version_no",
] as const;

/** Strict parser for `$defs/BuiltinWorkflowAdoptResult` (no undeclared fields). */
export function asBuiltinWorkflowAdoptResult(value: unknown): BuiltinWorkflowAdoptResultView {
  if (!isRecord(value)) {
    throw new IpcContractError("BuiltinWorkflowAdoptResult must be an object");
  }
  for (const key of Object.keys(value)) {
    if (!(BUILTIN_WORKFLOW_ADOPT_RESULT_FIELDS as readonly string[]).includes(key)) {
      throw new IpcContractError(`BuiltinWorkflowAdoptResult has an undeclared field: ${key}`);
    }
  }
  const versionNo = value["version_no"];
  if (typeof versionNo !== "number" || !Number.isInteger(versionNo) || versionNo < 1) {
    throw new IpcContractError("BuiltinWorkflowAdoptResult.version_no must be a positive integer");
  }
  return {
    workflow_id: readString(value, "workflow_id"),
    workflow_version_id: readString(value, "workflow_version_id"),
    builtin_key: readString(value, "builtin_key"),
    name: readString(value, "name"),
    status: readString(value, "status"),
    version_no: versionNo,
  };
}

/** Strict parser for one `team.get` member row (`TeamMemberView`). */
export function asTeamMember(value: unknown): TeamMemberView {
  if (!isRecord(value)) throw new IpcContractError("TeamMemberView must be an object");
  const priority = value["priority"];
  if (typeof priority !== "number" || !Number.isInteger(priority)) {
    throw new IpcContractError("TeamMemberView.priority must be an integer");
  }
  return {
    team_member_id: readString(value, "team_member_id"),
    employee_id: readString(value, "employee_id"),
    display_name: readString(value, "display_name"),
    priority,
    is_backup: readBoolean(value, "is_backup"),
    enabled: readBoolean(value, "enabled"),
    role_version_id: readNullableString(value, "role_version_id"),
    role_id: readNullableString(value, "role_id"),
    job_key: readNullableString(value, "job_key"),
    role_name: readNullableString(value, "role_name"),
  };
}

const TEAM_MEMBER_REMOVED_FIELDS = [
  "team_version_id",
  "team_member_id",
  "employee_id",
  "removed",
] as const;

/** Strict parser for `$defs/TeamRemoveMemberResult` (no undeclared fields). */
export function asTeamMemberRemoved(value: unknown): TeamMemberRemovedView {
  if (!isRecord(value)) throw new IpcContractError("TeamRemoveMemberResult must be an object");
  for (const key of Object.keys(value)) {
    if (!(TEAM_MEMBER_REMOVED_FIELDS as readonly string[]).includes(key)) {
      throw new IpcContractError(`TeamRemoveMemberResult has an undeclared field: ${key}`);
    }
  }
  return {
    team_version_id: readString(value, "team_version_id"),
    team_member_id: readString(value, "team_member_id"),
    employee_id: readString(value, "employee_id"),
    removed: readBoolean(value, "removed"),
  };
}
/** `$defs/OperationResult` (additionalProperties: true). */
/** M2 D3: one workflow node as accepted by `workflow.create`. */
export interface WorkflowNodeInput {
  readonly nodeKey: string;
  readonly title: string;
  readonly nodeType: string;
  readonly instructionTemplate?: string;
}

/** M2 D3: one workflow edge as accepted by `workflow.create`. */
export interface WorkflowEdgeInput {
  readonly fromNodeKey: string;
  readonly toNodeKey: string;
}

/** Wire args of `workflow.create` (`$defs/WorkflowCreate`). */
export interface CreateWorkflowParams {
  readonly name: string;
  readonly description?: string;
  readonly nodes: readonly WorkflowNodeInput[];
  readonly edges: readonly WorkflowEdgeInput[];
  readonly idempotencyKey: string;
}

/** `$defs/ValidationResult` from contract 1.7.0 (V2.0 additive checks/ready). */
export interface ValidationResultView {
  readonly valid: boolean;
  readonly errors: readonly Record<string, unknown>[];
  readonly warnings: readonly Record<string, unknown>[];
  readonly ready?: boolean;
  readonly checks?: readonly LaunchCheckView[];
}

/** `$defs/Iteration` from contract 1.7.0 (M2 D4). */
export interface IterationView {
  readonly iteration_id: string;
  readonly work_item_id: string;
  readonly iteration_no: number;
  readonly name: string;
  readonly status: string;
  readonly exit_criteria: readonly string[];
}

/** `$defs/IterationList`. */
export interface IterationListView {
  readonly items: readonly IterationView[];
}

/** Wire args of `iteration.create` (`$defs/IterationCreate`). */
export interface CreateIterationParams {
  readonly workItemId: string;
  readonly workItemRevisionId: string;
  readonly name: string;
  readonly goal: string;
  readonly exitCriteria: readonly string[];
  readonly scope?: readonly string[];
  readonly idempotencyKey: string;
}

/** Wire args of `iteration.transition` / `developmentTask.transition` (`$defs/TransitionRequest`). */
export interface TransitionParams {
  readonly id: string;
  readonly targetState: string;
  readonly expectedVersion: number;
  readonly reason?: string;
  readonly idempotencyKey: string;
}

/** `$defs/DevelopmentTask`. */
export interface DevelopmentTaskView {
  readonly development_task_id: string;
  readonly iteration_id: string;
  readonly task_key: string;
  readonly title: string;
  readonly status: string;
  readonly revision_no?: number;
}

/** `$defs/DevelopmentTaskList`. */
export interface DevelopmentTaskListView {
  readonly items: readonly DevelopmentTaskView[];
}

/** M2 D4: one task as accepted by `developmentTask.createBatch` (`$defs/DevelopmentTaskInput`). */
export interface DevelopmentTaskInput {
  readonly taskKey: string;
  readonly title: string;
  readonly iterationId: string;
  readonly acceptanceCriteria: readonly string[];
  readonly description?: string;
  readonly scope?: readonly string[];
  readonly nonGoals?: readonly string[];
  readonly dependencyTaskKeys?: readonly string[];
  readonly requiredRoleVersionId?: string | null;
  readonly estimatePoints?: number | null;
}

/** Wire args of `developmentTask.createBatch` (`$defs/DevelopmentTaskBatchCreate`). */
export interface CreateTaskBatchParams {
  readonly workItemId: string;
  readonly iterationId: string;
  readonly tasks: readonly DevelopmentTaskInput[];
  readonly idempotencyKey: string;
}

/** `$defs/DevelopmentTaskBatchResult`. */
export interface DevelopmentTaskBatchResultView {
  readonly created_task_ids: readonly string[];
  readonly validation: ValidationResultView;
}

/** Wire args of `developmentTask.claim` (`$defs/ClaimRequest`). */
export interface ClaimTaskParams {
  readonly developmentTaskId: string;
  readonly employeeId: string;
  readonly teamMemberId?: string | null;
  readonly ttlSeconds?: number;
  readonly idempotencyKey: string;
}

/** `$defs/Claim` (additionalProperties: true) from contract 1.7.0. */
export interface TaskClaimView {
  readonly claim_id: string;
  readonly state: string;
  readonly expires_at?: string;
  readonly development_task_id?: string;
  readonly employee_id?: string;
  readonly task_status?: string;
}

/** One persisted claim row inside `$defs/DevelopmentTaskDetail.claims`. */
export interface DevelopmentTaskClaimRecordView {
  readonly claim_id: string;
  readonly state: string;
  readonly employee_id: string;
  readonly claimed_at?: string;
  readonly expires_at?: string;
  readonly released_at?: string;
}

/** `$defs/DevelopmentTaskDetail`: task + dependencies + claims + executions. */
export interface DevelopmentTaskDetailView {
  readonly task: DevelopmentTaskView;
  readonly dependencies: readonly { readonly development_task_id: string; readonly task_key: string }[];
  readonly claims: readonly DevelopmentTaskClaimRecordView[];
  readonly executions: readonly Record<string, unknown>[];
}

/** Wire args of `developmentTask.releaseClaim` (`$defs/IdempotentIdRequest`). */
export interface ReleaseClaimParams {
  readonly id: string;
  readonly idempotencyKey: string;
}

/** Optional filters of `developmentTask.list` (`$defs/DevelopmentTaskListRequest`). */
export interface ListDevelopmentTasksParams {
  readonly workItemId?: string;
  readonly iterationId?: string;
  readonly state?: string;
  readonly assigneeId?: string;
}

/** Wire args of `role.list` / `iterations` pagination. */
export interface ListIterationsParams {
  readonly pageSize?: number;
}


/** M3 D1: `$defs/Repository` from contract 1.7.0. */
export interface RepositoryView {
  readonly repository_id: string;
  readonly project_id: string;
  readonly name: string;
  readonly canonical_root: string;
  readonly default_branch: string;
  readonly git_available: boolean;
}

/** `$defs/RepositoryList`. */
export interface RepositoryListView {
  readonly items: readonly RepositoryView[];
  readonly next_cursor: string | null;
}

/** Wire args of `repository.add` (`$defs/RepositoryAdd`). */
export interface CreateRepositoryParams {
  readonly projectId: string;
  readonly canonicalRoot: string;
  readonly name?: string;
  readonly remoteUrl?: string;
  readonly defaultBranch?: string;
  readonly idempotencyKey: string;
}

/** `$defs/Workspace`. */
export interface WorkspaceView {
  readonly workspace_id: string;
  readonly canonical_path: string;
  readonly branch_name: string;
  readonly dirty_state: string;
  readonly lease_state: string;
}

/** `$defs/WorkspaceList`. */
export interface WorkspaceListView {
  readonly items: readonly WorkspaceView[];
  readonly next_cursor: string | null;
}

/** `$defs/WorkspaceStatus`. */
export interface WorkspaceStatusView {
  readonly dirty_state: string;
  readonly head_commit?: string;
  readonly lease_state: string;
}

/** Wire args of `workspace.create` (`$defs/WorkspaceCreate`). */
export interface CreateWorkspaceParams {
  readonly nodeTaskId: string;
  readonly repositoryId: string;
  readonly baseCommit: string;
  readonly workspaceType?: "git_worktree" | "isolated_copy" | "shared_locked" | "readonly";
  readonly idempotencyKey: string;
}

/** Wire args of `workspace.capture` (`$defs/WorkspaceCaptureRequest`). */
export interface CaptureWorkspaceParams {
  readonly workspaceId: string;
  readonly idempotencyKey: string;
}

/** Wire args of `workspace.remove` (`$defs/WorkspaceRemove`). */
export interface RemoveWorkspaceParams {
  readonly workspaceId: string;
  readonly confirmNoActiveAttempt: true;
  readonly idempotencyKey: string;
}

/** Optional filters of `repository.list` / `workspace.list` (`$defs/ScopedListRequest`). */
export interface ListRepositoriesParams {
  readonly projectId?: string;
  readonly pageSize?: number;
}

export interface ListWorkspacesParams {
  readonly projectId?: string;
  readonly nodeTaskId?: string;
  readonly state?: string;
  readonly pageSize?: number;
}

/** M3 D3: declared defect severities/statuses from contract 1.7.0. */
export const DEFECT_SEVERITIES = ["blocker", "critical", "major", "minor", "trivial"] as const;
export const DEFECT_STATUSES = [
  "open",
  "triaged",
  "in_rework",
  "retesting",
  "closed",
  "accepted_risk",
  "rejected",
  "escalated",
] as const;
export type DefectSeverity = (typeof DEFECT_SEVERITIES)[number];
export type DefectStatus = (typeof DEFECT_STATUSES)[number];

/** M3 D3: declared rework cycle states from contract 1.7.0. */
export const REWORK_STATES = [
  "opened",
  "assigned",
  "fixing",
  "fix_review",
  "qa_pending",
  "retesting",
  "reopened",
  "closed",
  "escalated",
  "accepted_risk",
  "cancelled",
] as const;
export type ReworkState = (typeof REWORK_STATES)[number];

/** M3 D3: `$defs/Defect` from contract 1.7.0 (additionalProperties: true). */
export interface DefectView {
  readonly defect_id: string;
  readonly status: string;
  readonly target_development_task_id?: string | null;
  readonly work_item_id?: string;
  readonly qa_node_task_id?: string;
  readonly qa_attempt_id?: string | null;
  readonly title?: string;
  readonly description?: string;
  readonly severity?: string;
  readonly reproduction_steps?: readonly unknown[];
  readonly expected_result?: string | null;
  readonly actual_result?: string | null;
  readonly test_commit_hash?: string;
  readonly evidence_artifact_ids?: readonly unknown[];
  readonly created_at?: string;
  readonly updated_at?: string;
  readonly closed_at?: string | null;
}

/** `$defs/DefectList`. */
export interface DefectListView {
  readonly items: readonly DefectView[];
}

/** Wire args of `defect.create` (`$defs/DefectCreate`). */
export interface CreateDefectParams {
  readonly qaNodeTaskId: string;
  readonly title: string;
  readonly description: string;
  readonly severity: DefectSeverity;
  readonly testCommitHash: string;
  readonly qaAttemptId?: string;
  readonly targetDevelopmentTaskId?: string;
  readonly reproductionSteps?: readonly string[];
  readonly evidenceArtifactIds?: readonly string[];
  readonly idempotencyKey: string;
}

/** Wire args of `defect.list` (`$defs/DefectListRequest`). */
export interface ListDefectsParams {
  readonly workItemId?: string;
  readonly status?: DefectStatus;
  readonly severity?: DefectSeverity;
}

/** Wire args of `defect.triage` (`$defs/DefectTriage`). */
export interface TriageDefectParams {
  readonly defectId: string;
  readonly targetDevelopmentTaskId: string;
  readonly idempotencyKey: string;
}

/** `$defs/ReworkCycle` from contract 1.7.0 (additionalProperties: true). */
export interface ReworkCycleView {
  readonly rework_cycle_id: string;
  readonly state: string;
  readonly defect_id?: string;
  readonly workflow_run_id?: string;
  readonly development_task_id?: string;
  readonly round_no?: number;
  readonly execution_node_task_id?: string | null;
  readonly fix_attempt_id?: string | null;
  readonly fix_commit_hash?: string | null;
  readonly qa_retest_node_task_id?: string | null;
  readonly qa_retest_attempt_id?: string | null;
  readonly qa_retest_commit_hash?: string | null;
  readonly resolution_note?: string | null;
  readonly created_at?: string;
  readonly updated_at?: string;
  readonly closed_at?: string | null;
  readonly version?: number;
}

/** `$defs/ReworkCycleList`. */
export interface ReworkCycleListView {
  readonly items: readonly ReworkCycleView[];
  readonly next_cursor: string | null;
}

/** Wire args of `rework.createCycle` (`$defs/ReworkCreate`). */
export interface CreateReworkCycleParams {
  readonly defectId: string;
  readonly developmentTaskId: string;
  readonly idempotencyKey: string;
}

/** Optional filters of `rework.list` (`$defs/ScopedListRequest`). */
export interface ListReworkCyclesParams {
  readonly pageSize?: number;
  readonly cursor?: string;
  readonly projectId?: string;
  readonly workItemId?: string;
  readonly workflowRunId?: string;
  readonly nodeTaskId?: string;
  readonly employeeId?: string;
  readonly state?: ReworkState;
  readonly scopeType?: "work_item" | "project_ops" | "controlled_shared";
  readonly fromUtc?: string;
  readonly toUtc?: string;
}

/** Wire args of `rework.transition` (`$defs/ReworkTransition`). */
export interface TransitionReworkParams {
  readonly reworkCycleId: string;
  readonly targetState: ReworkState;
  readonly expectedVersion: number;
  readonly resolutionNote?: string;
  readonly idempotencyKey: string;
}

/** M3 D2: `$defs/Artifact` from contract 1.7.0 (additionalProperties: true). */
export interface ArtifactView {
  readonly artifact_id: string;
  readonly uri: string;
  readonly content_hash: string;
  readonly project_id?: string;
  readonly artifact_type?: string;
  readonly name?: string;
  readonly relative_path?: string | null;
  readonly version_no?: number;
  readonly size_bytes?: number | null;
  readonly media_type?: string | null;
  readonly metadata?: Readonly<Record<string, unknown>>;
  readonly created_at?: string;
}

/** `$defs/ArtifactList`. */
export interface ArtifactListView {
  readonly items: readonly ArtifactView[];
}

/** Wire args of `artifact.register` (`$defs/ArtifactRegisterRequest`). */
export interface RegisterArtifactParams {
  readonly projectId: string;
  readonly artifactType: string;
  readonly name: string;
  readonly uri: string;
  readonly contentHash: string;
  readonly relativePath?: string;
  readonly sizeBytes?: number;
  readonly mediaType?: string;
  readonly metadata?: Readonly<Record<string, unknown>>;
  readonly idempotencyKey: string;
}

/** Wire args of `artifact.list` (`$defs/ArtifactListRequest`). */
export interface ListArtifactsParams {
  readonly workItemId?: string;
  readonly nodeTaskId?: string;
  readonly artifactType?: string;
}

/** Wire args of `artifact.open` (`$defs/ArtifactOpenRequest`). */
export interface OpenArtifactParams {
  readonly artifactId: string;
  readonly idempotencyKey?: string;
}

/** `$defs/Handoff` from contract 1.7.0 (additionalProperties: true). */
export interface HandoffView {
  readonly handoff_id: string;
  readonly state: string;
  readonly payload: Readonly<Record<string, unknown>>;
  readonly source_node_task_id?: string;
  readonly target_node_task_id?: string;
  readonly expires_at?: string | null;
  readonly created_at?: string;
  readonly accepted_at?: string | null;
  readonly consumed_at?: string | null;
}

/** `$defs/HandoffList`. */
export interface HandoffListView {
  readonly items: readonly HandoffView[];
  readonly next_cursor: string | null;
}

/** Optional filters of `handoff.list` (`$defs/ScopedListRequest`). */
export interface ListHandoffsParams {
  readonly pageSize?: number;
  readonly cursor?: string;
  readonly projectId?: string;
  readonly workItemId?: string;
  readonly workflowRunId?: string;
  readonly nodeTaskId?: string;
  readonly employeeId?: string;
  readonly state?: string;
  readonly scopeType?: "work_item" | "project_ops" | "controlled_shared";
  readonly fromUtc?: string;
  readonly toUtc?: string;
}

/** Wire args of `handoff.accept` / `handoff.consume` (`$defs/HandoffAction`). */
export interface HandoffActionParams {
  readonly handoffId: string;
  readonly idempotencyKey: string;
}

/**
 * M0 D8: the minimal three-column board. Existing `work_items.status` values
 * from the frozen schema are grouped into the three columns; switching a
 * column writes the canonical target status through `workItem.setStatus`.
 */
export const WORK_ITEM_BOARD_COLUMNS = [
  {
    key: "todo",
    label: "待开始",
    targetStatus: "draft",
    statuses: ["draft", "configured", "ready_to_run", "blocked"],
  },
  {
    key: "doing",
    label: "进行中",
    targetStatus: "running",
    statuses: ["running", "waiting_human", "ready_for_acceptance"],
  },
  {
    key: "done",
    label: "完成",
    targetStatus: "accepted",
    statuses: ["accepted", "delivered", "cancelled", "archived"],
  },
] as const satisfies readonly {
  readonly key: string;
  readonly label: string;
  readonly targetStatus: WorkItemBoardTargetStatus;
  readonly statuses: readonly string[];
}[];
export type WorkItemBoardColumnKey = (typeof WORK_ITEM_BOARD_COLUMNS)[number]["key"];

/** Map a persisted `work_items.status` onto the three board columns. */
export function boardColumnForStatus(status: string): WorkItemBoardColumnKey {
  for (const column of WORK_ITEM_BOARD_COLUMNS) {
    if ((column.statuses as readonly string[]).includes(status)) return column.key;
  }
  // An unknown future status is shown in 待开始 rather than hidden entirely.
  return "todo";
}

/** Wire args of `workItem.setStatus` (additive M0 D8 request). */
export interface SetWorkItemStatusParams {
  readonly workItemId: string;
  readonly status: WorkItemBoardTargetStatus;
  readonly idempotencyKey: string;
}

/** `$defs/WorkflowRun` — frozen result of a dispatch. */
export interface WorkflowRunView {
  readonly workflow_run_id: string;
  readonly work_item_id: string;
  readonly state: string;
  readonly run_no: number;
  /** M1 D4 additive optional RFC3339 UTC start time (null/absent if unknown). */
  readonly started_at?: string | null;
  /** M1 D4 additive optional RFC3339 UTC terminal time (null/absent in flight). */
  readonly ended_at?: string | null;
  /** V2.0 REQ-V2-07 additive optional: active agent node count snapshotted at submit. */
  readonly sessions_est?: number;
  /** V2.0 REQ-V2-07 additive optional: knowledge candidate forecast (peer + handoff). */
  readonly candidates_est?: number;
  /** V2.0 REQ-V2-07 additive optional: approved knowledge entry ids brought in. */
  readonly knowledge_brought?: readonly string[];
}

/** `$defs/WorkflowRunList`. */
export interface WorkflowRunListView {
  readonly items: readonly WorkflowRunView[];
  readonly next_cursor: string | null;
}

/**
 * M0 D7: the assistant output recovered from a persisted ACP completion log.
 * Every field is read from a real `acp.prompt.completed` record's payload —
 * never synthesized. A missing/non-string field stays absent so the UI shows
 * nothing rather than a fabricated value.
 */
export interface RecoveredOutput {
  readonly record_id: string;
  readonly workflow_run_id: string | null;
  readonly work_item_id: string | null;
  readonly assistant_text: string | null;
  readonly session_id: string | null;
  readonly stop_reason: string | null;
  /** Additive F2: agent-reported refusal/error detail, never an answer. */
  readonly error_message: string | null;
  readonly occurred_at: string | null;
}

/**
 * Recover the most recent real assistant output from execution-log records.
 * Only `acp.prompt.completed` records are considered, and only string-valued
 * payload fields are surfaced. Returns `null` when no completion log exists.
 */
export function latestAssistantOutput(
  logs: readonly ExecutionLogRecordView[],
): RecoveredOutput | null {
  const completions = logs.filter((entry) => entry.event_type === "acp.prompt.completed");
  if (completions.length === 0) return null;
  const latest = completions.reduce((a, b) => (b.seq > a.seq ? b : a));
  const payload = latest.payload_json;
  const stringField = (key: string): string | null => {
    const value = payload[key];
    return typeof value === "string" ? value : null;
  };
  return {
    record_id: latest.record_id,
    workflow_run_id: latest.workflow_run_id,
    work_item_id: latest.work_item_id,
    assistant_text: stringField("assistant_text"),
    session_id: stringField("session_id"),
    stop_reason: stringField("stop_reason"),
    error_message: stringField("error_message"),
    occurred_at: latest.occurred_at,
  };
}

/**
 * M1 D1: human label for one persisted dispatch round. `run_no` is allocated
 * per Work Item by the daemon (1, 2, ...), so the same item can run multiple
 * rounds while every round keeps its own run id, stream and output.
 */
export function formatRunRound(run: Pick<WorkflowRunView, "run_no">): string {
  return `第 ${run.run_no} 轮`;
}

/** M1 D4: human label for a persisted WorkflowRun state. */
export function formatRunState(state: string): string {
  switch (state) {
    case "created":
      return "已创建";
    case "running":
      return "运行中";
    case "completed":
      return "完成";
    case "failed":
      return "失败";
    default:
      return state;
  }
}

/**
 * M1 D4: elapsed milliseconds derived from persisted `started_at` /
 * `ended_at`. Returns null unless both timestamps parse and `ended_at` is not
 * earlier than `started_at` — never invents a duration.
 */
export function runDurationMs(
  run: Pick<WorkflowRunView, "started_at" | "ended_at">,
): number | null {
  const startedRaw = run.started_at ?? null;
  const endedRaw = run.ended_at ?? null;
  if (typeof startedRaw !== "string" || typeof endedRaw !== "string") return null;
  const started = Date.parse(startedRaw);
  const ended = Date.parse(endedRaw);
  if (!Number.isFinite(started) || !Number.isFinite(ended) || ended < started) return null;
  return ended - started;
}

/** M1 D4: compact human duration (e.g. `820ms`, `1.5s`, `1m 05s`). */
export function formatRunDuration(
  run: Pick<WorkflowRunView, "started_at" | "ended_at">,
): string | null {
  const ms = runDurationMs(run);
  if (ms === null) return null;
  if (ms < 1000) return `${ms}ms`;
  if (ms < 60_000) return `${(ms / 1000).toFixed(1)}s`;
  const totalSeconds = Math.round(ms / 1000);
  const minutes = Math.floor(totalSeconds / 60);
  const seconds = totalSeconds % 60;
  return `${minutes}m ${String(seconds).padStart(2, "0")}s`;
}

/** M1 D4: run-list state filter options. */
export const RUN_STATE_FILTERS = ["all", "running", "completed", "failed"] as const;
export type RunStateFilter = (typeof RUN_STATE_FILTERS)[number];

/** Filter persisted runs by terminal/in-flight state (pure). */
export function filterWorkflowRuns(
  runs: readonly WorkflowRunView[],
  filter: RunStateFilter,
): readonly WorkflowRunView[] {
  if (filter === "all") return runs;
  if (filter === "running") {
    return runs.filter((run) => run.state === "running" || run.state === "created");
  }
  return runs.filter((run) => run.state === filter);
}

/** M1 D4: execution-log filter options. */
export const LOG_EVENT_FILTERS = ["all", "completed", "failed"] as const;
export type LogEventFilter = (typeof LOG_EVENT_FILTERS)[number];

/** Filter invocation logs by event kind (pure); `failed` surfaces errors. */
export function filterExecutionLogs(
  logs: readonly ExecutionLogRecordView[],
  filter: LogEventFilter,
): readonly ExecutionLogRecordView[] {
  if (filter === "all") return logs;
  const eventType = filter === "completed" ? "acp.prompt.completed" : "acp.prompt.failed";
  return logs.filter((entry) => entry.event_type === eventType);
}

/** M1 D4: readable error text carried by one log record, if any. */
export function executionLogError(entry: ExecutionLogRecordView): string | null {
  const raw = entry.payload_json["error"];
  return typeof raw === "string" && raw.trim().length > 0 ? raw : null;
}

/**
 * M1 D2: the readable failure persisted in an `acp.prompt.failed` record.
 * Only a real failed-record payload is surfaced; a missing error text falls
 * back to an explicit generic label instead of inventing a cause.
 */
export interface ExecutionFailure {
  readonly record_id: string;
  readonly error: string;
  readonly occurred_at: string | null;
}

/** Recover the newest real failure message from execution-log records. */
export function latestExecutionFailure(
  logs: readonly ExecutionLogRecordView[],
): ExecutionFailure | null {
  const failures = logs.filter((entry) => entry.event_type === "acp.prompt.failed");
  if (failures.length === 0) return null;
  const latest = failures.reduce((a, b) => (b.seq > a.seq ? b : a));
  const raw = latest.payload_json["error"];
  const error = typeof raw === "string" && raw.trim().length > 0
    ? raw
    : "执行失败（无错误详情）";
  return { record_id: latest.record_id, error, occurred_at: latest.occurred_at };
}

/** M1 D3 additive execution modes of `execution.dispatchPrompt`. */
export const DISPATCH_MODES = ["sync", "async"] as const;
export type DispatchMode = (typeof DISPATCH_MODES)[number];

/** Wire args of `execution.dispatchPrompt` (additive D6 request). */
export interface DispatchPromptParams {
  readonly workItemId: string;
  readonly cliId: string;
  readonly cliPath: string;
  readonly prompt: string;
  readonly idempotencyKey: string;
  readonly cwd?: string;
  readonly timeoutMs?: number;
  readonly mode?: DispatchMode;
}

/** Wire args of `workflowRun.list` (`$defs/ScopedListRequest`). */
export interface ListWorkflowRunsParams {
  readonly pageSize?: number;
  readonly cursor?: string | null;
  readonly workItemId?: string;
  readonly workflowRunId?: string;
}

/** One `$defs/ExecutionLogRecord` (frozen schema, all required fields). */
export interface ExecutionLogRecordView {
  readonly record_id: string;
  readonly stream_id: string;
  readonly seq: number;
  readonly schema_version: number;
  readonly event_type: string;
  readonly project_id: string;
  readonly work_item_id: string | null;
  readonly workflow_run_id: string | null;
  readonly source: string;
  readonly correlation_id: string | null;
  readonly visibility: string;
  readonly occurred_at: string | null;
  readonly recorded_at: string;
  readonly summary: string;
  readonly payload_json: Record<string, unknown>;
  readonly artifact_refs: readonly string[];
  readonly redaction_state: string;
  readonly content_hash: string;
  readonly previous_hash: string | null;
}

/** `$defs/ExecutionLogList`. */
export interface ExecutionLogListView {
  readonly items: readonly ExecutionLogRecordView[];
  readonly next_after_seq: number | null;
}

/** Wire args of `executionLog.list` (`$defs/ExecutionLogListRequest`). */
export interface ListExecutionLogParams {
  readonly streamId: string;
  readonly afterSeq?: number;
  readonly limit?: number;
}

export interface AppError {
  readonly code: string;
  readonly message: string;
  readonly retryable: boolean;
  readonly correlation_id: string;
}

export type InvokeFn = (command: string, args: Record<string, unknown>) => Promise<unknown>;

export class IpcContractError extends Error {
  constructor(message: string) {
    super(message);
    this.name = "IpcContractError";
  }
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null;
}

/**
 * The contract's `#Id` bounds, reused by both generation-adjacent validation
 * and the additive diagnostics metadata parser. No second length rule exists.
 */
export function isCorrelationId(value: unknown): value is string {
  return typeof value === "string" && value.length >= 8 && value.length <= 128;
}

/** Additive causation token shape: `cause-<stage>-<hash|unavailable>`. */
export function isCausationId(value: unknown): value is string {
  return isCorrelationId(value) && CAUSATION_ID_PATTERN.test(value);
}

/**
 * Last-line defence for any diagnostic text rendered by the Diagnostics page.
 * Credential-looking `key=value` / `"key": "value"` pairs and bearer tokens
 * become `[REDACTED]`; stable tokens such as `reason=token_rejected` stay.
 */
export function redactDiagnosticText(value: string): string {
  const keys = [
    "token",
    "secret",
    "password",
    "api_key",
    "credential",
    "private_reasoning",
    "authorization",
  ];
  let redacted = value.replace(/[\r\n]/g, " ").replace(/bearer\s+\S+/gi, "bearer [REDACTED]");
  for (const key of keys) {
    redacted = redacted.replace(
      new RegExp(`("?${key}"?\\s*[:=]\\s*)("[^"]*"|[^\\s,}\\]]*)`, "gi"),
      (_match: string, prefix: string) => `${prefix}[REDACTED]`,
    );
  }
  return redacted;
}

function readString(value: Record<string, unknown>, key: string): string {
  const field = value[key];
  if (typeof field !== "string") throw new IpcContractError(`${key} must be a string`);
  return field;
}

function asBuildIdentity(value: unknown): BuildIdentityView {
  if (!isRecord(value)) throw new IpcContractError("build must be an object");
  return {
    app: readString(value, "app"),
    version: readString(value, "version"),
    build_channel: readString(value, "build_channel"),
    commit: readString(value, "commit"),
    build_id: readString(value, "build_id"),
    contract_version: readString(value, "contract_version"),
    data_source: readString(value, "data_source"),
    mock_mode: readString(value, "mock_mode"),
  };
}

function readOptionalString(value: Record<string, unknown>, key: string): string | undefined {
  const field = value[key];
  if (field === undefined) return undefined;
  if (typeof field !== "string") throw new IpcContractError(`${key} must be a string`);
  return field;
}

function readOptionalCount(value: Record<string, unknown>, key: string): number | undefined {
  const field = value[key];
  if (field === undefined) return undefined;
  if (typeof field !== "number" || !Number.isInteger(field) || field < 0) {
    throw new IpcContractError(`${key} must be a non-negative integer`);
  }
  return field;
}

function asLastAppend(value: unknown): LastAppendView {
  if (!isRecord(value)) throw new IpcContractError("last_append must be an object");
  const eventId = readString(value, "event_id");
  if (!isCorrelationId(eventId)) {
    throw new IpcContractError("last_append.event_id violates contracts/ipc.schema.json#Id");
  }
  const outcome = readEnum(value, "outcome", APPEND_OUTCOMES);
  const cursor = readCount(value, "cursor");
  return { event_id: eventId, outcome, cursor };
}

function asOutboxEntry(value: unknown): OutboxEntryView {
  if (!isRecord(value)) throw new IpcContractError("outbox entry must be an object");
  return {
    outbox_id: readString(value, "outbox_id"),
    action: readString(value, "action"),
    state: readEnum(value, "state", OUTBOX_STATES),
    attempts: readCount(value, "attempts"),
    lease_owner_present: readBoolean(value, "lease_owner_present"),
    delivered_at: readNullableString(value, "delivered_at"),
  };
}

function asOutboxProjection(value: unknown): readonly OutboxEntryView[] {
  if (!Array.isArray(value)) throw new IpcContractError("outbox must be an array");
  if (value.length > OUTBOX_PROJECTION_LIMIT) {
    throw new IpcContractError(`outbox must hold at most ${OUTBOX_PROJECTION_LIMIT} rows`);
  }
  return value.map(asOutboxEntry);
}

/**
 * Strict parser for `$defs/EventEnvelope`. `additionalProperties: false` means
 * an undeclared field is a contract violation, not a forward-compatible extra.
 */
function asEventEnvelope(value: unknown): EventEnvelopeView {
  if (!isRecord(value)) throw new IpcContractError("event envelope must be an object");
  const declared = new Set([
    "event_id",
    "cursor",
    "event_type",
    "aggregate_type",
    "aggregate_id",
    "correlation_id",
    "causation_id",
    "source",
    "occurred_at",
    "payload",
    "contract_version",
    "schema_version",
  ]);
  for (const key of Object.keys(value)) {
    if (!declared.has(key)) {
      throw new IpcContractError(`event envelope carries an undeclared field: ${key}`);
    }
  }
  const eventId = readString(value, "event_id");
  if (!isCorrelationId(eventId)) {
    throw new IpcContractError("event_id violates contracts/ipc.schema.json#Id");
  }
  const cursor = value["cursor"];
  if (typeof cursor !== "number" || !Number.isInteger(cursor) || cursor < 1) {
    throw new IpcContractError("cursor must be an integer >= 1");
  }
  const aggregateId = readString(value, "aggregate_id");
  if (!isCorrelationId(aggregateId)) {
    throw new IpcContractError("aggregate_id violates contracts/ipc.schema.json#Id");
  }
  const payload = value["payload"];
  // `typeof [] === "object"`, so an array would otherwise slip through as a
  // payload; `EventEnvelope.payload` is `type: object` in the JSON Schema sense.
  if (!isRecord(payload) || Array.isArray(payload)) {
    throw new IpcContractError("payload must be an object");
  }
  const schemaVersion = value["schema_version"];
  if (schemaVersion !== undefined) {
    if (typeof schemaVersion !== "number" || !Number.isInteger(schemaVersion) || schemaVersion < 1) {
      throw new IpcContractError("schema_version must be an integer >= 1");
    }
  }
  const view: { -readonly [K in keyof EventEnvelopeView]: EventEnvelopeView[K] } = {
    event_id: eventId,
    cursor,
    event_type: readString(value, "event_type"),
    aggregate_type: readString(value, "aggregate_type"),
    aggregate_id: aggregateId,
    source: readString(value, "source"),
    occurred_at: readString(value, "occurred_at"),
    payload,
  };
  const correlationId = value["correlation_id"];
  if (correlationId !== undefined) {
    if (correlationId !== null && typeof correlationId !== "string") {
      throw new IpcContractError("correlation_id must be a string or null");
    }
    view.correlation_id = correlationId as string | null;
  }
  const causationId = value["causation_id"];
  if (causationId !== undefined) {
    if (causationId !== null && typeof causationId !== "string") {
      throw new IpcContractError("causation_id must be a string or null");
    }
    view.causation_id = causationId as string | null;
  }
  const contractVersion = readOptionalString(value, "contract_version");
  if (contractVersion !== undefined) view.contract_version = contractVersion;
  if (schemaVersion !== undefined) view.schema_version = schemaVersion as number;
  return view;
}

/**
 * Strict parser for `$defs/EventPage`: exactly `events` and `next_cursor`,
 * strictly increasing positive cursors, and a backend that never exceeded the
 * contract page bound.
 */
export function asEventPage(value: unknown): EventPageView {
  if (!isRecord(value)) throw new IpcContractError("EventPage must be an object");
  for (const key of Object.keys(value)) {
    if (key !== "events" && key !== "next_cursor") {
      throw new IpcContractError(`EventPage carries an undeclared field: ${key}`);
    }
  }
  const events = readArray(value, "events", asEventEnvelope);
  if (events.length > EVENT_REPLAY_MAX_LIMIT) {
    throw new IpcContractError(`EventPage must hold at most ${EVENT_REPLAY_MAX_LIMIT} events`);
  }
  let previous = 0;
  for (const event of events) {
    if (event.cursor <= previous) {
      throw new IpcContractError("EventPage cursors must be strictly increasing");
    }
    previous = event.cursor;
  }
  const nextCursor = readCount(value, "next_cursor");
  if (events.length > 0 && nextCursor < previous) {
    throw new IpcContractError("EventPage.next_cursor must not fall behind the last cursor");
  }
  return { events, next_cursor: nextCursor };
}

export function asSystemStatus(value: unknown): SystemStatusView {
  if (!isRecord(value)) throw new IpcContractError("SystemStatus must be an object");
  const daemonState = readString(value, "daemon_state");
  const dbState = readString(value, "db_state");
  const activeRuns = value["active_runs"];
  if (typeof activeRuns !== "number" || !Number.isInteger(activeRuns) || activeRuns < 0) {
    throw new IpcContractError("active_runs must be a non-negative integer");
  }
  const correlationId = readString(value, "correlation_id");
  if (correlationId.length < 8 || correlationId.length > 128) {
    throw new IpcContractError("correlation_id violates contracts/ipc.schema.json#Id");
  }
  const view: {
    -readonly [K in keyof SystemStatusView]: SystemStatusView[K];
  } = { daemon_state: daemonState, db_state: dbState, active_runs: activeRuns, correlation_id: correlationId };

  const scanState = readOptionalString(value, "scan_state");
  if (scanState !== undefined) view.scan_state = scanState;
  const reason = readOptionalString(value, "reason");
  if (reason !== undefined) view.reason = reason;
  const instanceId = readOptionalString(value, "instance_id");
  if (instanceId !== undefined) view.instance_id = instanceId;
  const pid = readOptionalCount(value, "pid");
  if (pid !== undefined) view.pid = pid;
  const parentPid = readOptionalCount(value, "parent_pid");
  if (parentPid !== undefined) view.parent_pid = parentPid;
  const heartbeatSeq = readOptionalCount(value, "heartbeat_seq");
  if (heartbeatSeq !== undefined) view.heartbeat_seq = heartbeatSeq;
  const causationId = readOptionalString(value, "causation_id");
  if (causationId !== undefined) {
    if (!isCausationId(causationId)) {
      throw new IpcContractError("causation_id violates the additive diagnostic token format");
    }
    view.causation_id = causationId;
  }
  const logSchema = readOptionalString(value, "log_schema");
  if (logSchema !== undefined) {
    if (logSchema !== DIAGNOSTIC_LOG_SCHEMA) {
      throw new IpcContractError("log_schema violates the frozen 1.6.0 diagnostic schema");
    }
    view.log_schema = logSchema;
  }
  const heartbeatAt = readOptionalString(value, "heartbeat_at");
  if (heartbeatAt !== undefined) view.heartbeat_at = heartbeatAt;
  const startedAt = readOptionalString(value, "started_at");
  if (startedAt !== undefined) view.started_at = startedAt;
  const uptimeMs = readOptionalCount(value, "uptime_ms");
  if (uptimeMs !== undefined) view.uptime_ms = uptimeMs;

  const build = value["build"];
  if (build !== undefined) view.build = asBuildIdentity(build);

  const eventCursor = readOptionalCount(value, "event_cursor");
  if (eventCursor !== undefined) view.event_cursor = eventCursor;
  const lastAppend = value["last_append"];
  if (lastAppend !== undefined) view.last_append = asLastAppend(lastAppend);
  const outbox = value["outbox"];
  if (outbox !== undefined) view.outbox = asOutboxProjection(outbox);
  return view;
}

export function asOperationResult(value: unknown): OperationResultView {
  if (!isRecord(value)) throw new IpcContractError("OperationResult must be an object");
  const state = readString(value, "state");
  if (state.trim().length === 0) throw new IpcContractError("OperationResult.state must be non-empty");
  const message = readOptionalString(value, "message");
  const correlationId = readOptionalString(value, "correlation_id");
  if (correlationId !== undefined && (correlationId.length < 8 || correlationId.length > 128)) {
    throw new IpcContractError("correlation_id violates contracts/ipc.schema.json#Id");
  }
  const withinWindow = value["within_window"];
  if (withinWindow !== undefined && typeof withinWindow !== "boolean") {
    throw new IpcContractError("within_window must be a boolean");
  }
  const elapsedMs = value["elapsed_ms"] === undefined ? undefined : readCount(value, "elapsed_ms");
  const workflowRunId = readOptionalString(value, "workflow_run_id");
  const view: {
    -readonly [K in keyof OperationResultView]: OperationResultView[K];
  } = { state };
  if (message !== undefined) view.message = message;
  if (correlationId !== undefined) view.correlation_id = correlationId;
  if (withinWindow !== undefined) view.within_window = withinWindow;
  if (elapsedMs !== undefined) view.elapsed_ms = elapsedMs;
  if (workflowRunId !== undefined) view.workflow_run_id = workflowRunId;
  return view;
}

export function asVersionInfo(value: unknown): VersionInfoView {
  if (!isRecord(value)) throw new IpcContractError("VersionInfo must be an object");
  const productVersion = readString(value, "product_version");
  const contractVersion = readString(value, "contract_version");
  if (productVersion.trim().length === 0 || contractVersion.trim().length === 0) {
    throw new IpcContractError("product_version/contract_version must be non-empty");
  }
  const dbSchema = value["db_schema_version"];
  if (dbSchema === undefined) return { product_version: productVersion, contract_version: contractVersion };
  if (typeof dbSchema !== "string") throw new IpcContractError("db_schema_version must be a string");
  return {
    product_version: productVersion,
    contract_version: contractVersion,
    db_schema_version: dbSchema,
  };
}

/**
 * Fresh correlation id for the current UI operation. WebView2 and Node 22 both
 * expose `crypto.randomUUID`; there is deliberately no fallback constant.
 */
export function newCorrelationId(): string {
  const source = globalThis.crypto;
  if (source === undefined || typeof source.randomUUID !== "function") {
    throw new IpcContractError("secure random source is unavailable for correlation_id");
  }
  return `cid-${source.randomUUID()}`;
}

/**
 * Fresh `idempotency_key` for one logical DB operation. Prefixing `op-` keeps it
 * recognisable in `command_idempotency` and in the stdout audit line.
 */
export function newIdempotencyKey(): string {
  const source = globalThis.crypto;
  if (source === undefined || typeof source.randomUUID !== "function") {
    throw new IpcContractError("secure random source is unavailable for idempotency_key");
  }
  return `op-${source.randomUUID()}`;
}

function readBoolean(value: Record<string, unknown>, key: string): boolean {
  const field = value[key];
  if (typeof field !== "boolean") throw new IpcContractError(`${key} must be a boolean`);
  return field;
}

function readCount(value: Record<string, unknown>, key: string): number {
  const field = value[key];
  if (typeof field !== "number" || !Number.isInteger(field) || field < 0) {
    throw new IpcContractError(`${key} must be a non-negative integer`);
  }
  return field;
}

function readPositiveInteger(value: Record<string, unknown>, key: string): number {
  const field = value[key];
  if (typeof field !== "number" || !Number.isInteger(field) || field < 1) {
    throw new IpcContractError(`${key} must be a positive integer`);
  }
  return field;
}

function readNullableString(value: Record<string, unknown>, key: string): string | null {
  const field = value[key];
  if (field === null) return null;
  if (typeof field !== "string") throw new IpcContractError(`${key} must be a string or null`);
  return field;
}

function readEnum<T extends string>(
  value: Record<string, unknown>,
  key: string,
  allowed: readonly T[],
): T {
  const field = value[key];
  if (typeof field !== "string" || !(allowed as readonly string[]).includes(field)) {
    throw new IpcContractError(`${key} is not one of ${allowed.join(" | ")}`);
  }
  return field as T;
}

function readCorrelationId(value: Record<string, unknown>): string {
  const correlationId = readString(value, "correlation_id");
  if (!isCorrelationId(correlationId)) {
    throw new IpcContractError("correlation_id violates contracts/ipc.schema.json#Id");
  }
  return correlationId;
}

function readArray<T>(
  value: Record<string, unknown>,
  key: string,
  item: (entry: unknown) => T,
): readonly T[] {
  const field = value[key];
  if (!Array.isArray(field)) throw new IpcContractError(`${key} must be an array`);
  return field.map(item);
}

function asDbMigrationInfo(value: unknown): DbMigrationInfoView {
  if (!isRecord(value)) throw new IpcContractError("applied migration must be an object");
  return {
    version: readPositiveInteger(value, "version"),
    file_name: readString(value, "file_name"),
    checksum: readString(value, "checksum"),
  };
}

function asDbWaivedInfo(value: unknown): DbWaivedInfoView {
  if (!isRecord(value)) throw new IpcContractError("waived migration must be an object");
  return {
    version: readPositiveInteger(value, "version"),
    file_name: readString(value, "file_name"),
    reason: readString(value, "reason"),
  };
}

function asDbBackupInfo(value: unknown): DbBackupInfoView {
  if (!isRecord(value)) throw new IpcContractError("backup must be an object");
  return {
    backup_id: readString(value, "backup_id"),
    schema_version: readNullableString(value, "schema_version"),
    created_at: readString(value, "created_at"),
    // `$defs/DbGetStatusResult.backups[].bytes` has `minimum: 0`; only the
    // mutation results require a positive byte count.
    bytes: readCount(value, "bytes"),
    sha256: readString(value, "sha256"),
  };
}

function asDbInjectionStatus(value: unknown): DbInjectionStatusView {
  if (!isRecord(value)) throw new IpcContractError("injection must be an object");
  return {
    target_database: readString(value, "target_database"),
    migration_file: readString(value, "migration_file"),
    failure_kind: readEnum(value, "failure_kind", ["syntax_error"] as const),
    db_state: readEnum(value, "db_state", DB_STATES),
    last_error_code: readNullableString(value, "last_error_code"),
    unstartable: readBoolean(value, "unstartable"),
    unstartable_marker: readNullableString(value, "unstartable_marker"),
  };
}

/** Strict parser for `$defs/DbGetStatusResult`; no field is defaulted. */
export function asDbStatus(value: unknown): DbStatusView {
  if (!isRecord(value)) throw new IpcContractError("DbGetStatusResult must be an object");
  const applied = readArray(value, "applied_migrations", asDbMigrationInfo);
  const waived = readArray(value, "waived_migrations", asDbWaivedInfo);
  const backups = readArray(value, "backups", asDbBackupInfo);
  const backupCount = readCount(value, "backup_count");
  if (backupCount !== backups.length) {
    throw new IpcContractError("backup_count must equal backups.length");
  }
  return {
    db_state: readEnum(value, "db_state", DB_STATES),
    schema_version: readNullableString(value, "schema_version"),
    latest_schema_version: readString(value, "latest_schema_version"),
    database_file: readString(value, "database_file"),
    unstartable: readBoolean(value, "unstartable"),
    backup_dir: readString(value, "backup_dir"),
    backup_count: backupCount,
    applied_migrations: applied,
    waived_migrations: waived,
    backups,
    idempotency_scope: readEnum(value, "idempotency_scope", [
      "persistent",
      "session_only",
    ] as const),
    injection: asDbInjectionStatus(value["injection"]),
    correlation_id: readCorrelationId(value),
  };
}

/** Strict parser for `$defs/DbMigrateResult`. */
export function asDbMigrateResult(value: unknown): DbMigrateResultView {
  if (!isRecord(value)) throw new IpcContractError("DbMigrateResult must be an object");
  return {
    state: readEnum(value, "state", ["MIGRATED", "NOOP", "IDEMPOTENT_REPLAY"] as const),
    target: readEnum(value, "target", ["MAIN", "INJECTION_SCRATCH"] as const),
    schema_version: readNullableString(value, "schema_version"),
    applied_count: readCount(value, "applied_count"),
    waived_count: readCount(value, "waived_count"),
    applied_migrations: readArray(value, "applied_migrations", asDbMigrationInfo),
    waived_migrations: readArray(value, "waived_migrations", asDbWaivedInfo),
    pre_migration_backup_id: readNullableString(value, "pre_migration_backup_id"),
    replayed: readBoolean(value, "replayed"),
    correlation_id: readCorrelationId(value),
  };
}

/** Strict parser for `$defs/DbBackupResult`. */
export function asDbBackupResult(value: unknown): DbBackupResultView {
  if (!isRecord(value)) throw new IpcContractError("DbBackupResult must be an object");
  return {
    state: readEnum(value, "state", ["BACKED_UP", "IDEMPOTENT_REPLAY"] as const),
    backup_id: readString(value, "backup_id"),
    snapshot_path: readString(value, "snapshot_path"),
    metadata_path: readString(value, "metadata_path"),
    snapshot_bytes: readPositiveInteger(value, "snapshot_bytes"),
    snapshot_sha256: readString(value, "snapshot_sha256"),
    schema_version: readNullableString(value, "schema_version"),
    created_at: readString(value, "created_at"),
    replayed: readBoolean(value, "replayed"),
    correlation_id: readCorrelationId(value),
  };
}

/** Strict parser for `$defs/DbRestoreResult`. */
export function asDbRestoreResult(value: unknown): DbRestoreResultView {
  if (!isRecord(value)) throw new IpcContractError("DbRestoreResult must be an object");
  return {
    state: readEnum(value, "state", ["RESTORED", "IDEMPOTENT_REPLAY"] as const),
    restored_backup_id: readString(value, "restored_backup_id"),
    pre_restore_backup_id: readString(value, "pre_restore_backup_id"),
    schema_version: readNullableString(value, "schema_version"),
    restored_snapshot_sha256: readString(value, "restored_snapshot_sha256"),
    restored_snapshot_bytes: readPositiveInteger(value, "restored_snapshot_bytes"),
    replayed: readBoolean(value, "replayed"),
    correlation_id: readCorrelationId(value),
  };
}

/**
 * TASK-I1.1-013 discovery bounds, mirroring the strict validation in the
 * daemon's `daemon.rs` dispatch arms. No second bound exists anywhere.
 */
export const SCAN_MODES = ["incremental", "full"] as const;
export type ScanMode = (typeof SCAN_MODES)[number];
/** `cli.scan` accepts at most 8 extra roots (`include_paths`). */
export const SCAN_MAX_EXTRA_ROOTS = 8;
/** The `health_state` filter values of `CliListRequest`. */
export const CLI_HEALTH_STATES = ["unknown", "healthy", "degraded", "unhealthy"] as const;
export type CliHealthState = (typeof CLI_HEALTH_STATES)[number];
/** The `resource_kind` filter values of `AgentClientListRequest`. */
export const RESOURCE_KINDS = [
  "desktop_app",
  "ide_extension",
  "local_endpoint",
  "developer_tool",
] as const;
export type ResourceKind = (typeof RESOURCE_KINDS)[number];
/** The `adapter_state` filter values of `AgentClientListRequest`. */
export const ADAPTER_STATES = [
  "unsupported",
  "pending_validation",
  "available",
  "error",
] as const;
export type AdapterState = (typeof ADAPTER_STATES)[number];
/** Contract maximum of `AgentClientListRequest.limit` (1..=500). */
export const AGENT_CLIENT_LIST_MAX_LIMIT = 500;

export interface ScanCliParams {
  readonly mode: ScanMode;
  readonly includePaths?: readonly string[];
  readonly idempotencyKey: string;
}

export interface ListCliParams {
  readonly healthState?: CliHealthState;
  readonly enabledOnly?: boolean;
}

export interface ListAgentClientsParams {
  readonly resourceKind?: ResourceKind;
  readonly adapterState?: AdapterState;
  readonly includeMissing?: boolean;
  readonly limit?: number;
}

/** One row of `CliScanResult.provider_failures`. */
export interface ProviderFailureView {
  readonly provider_id: string;
  readonly error_code: string;
  readonly message: string;
}

/** `$defs/CliScanResult` (`additionalProperties: false`). */
export interface CliScanResultView {
  readonly scan_id: string;
  readonly state: string;
  readonly cli_discovered_count: number;
  readonly agent_client_discovered_count: number;
  readonly unclassified_candidate_count: number;
  readonly provider_failures: readonly ProviderFailureView[];
}

/** One row of `CliListResult.items` (`$defs/CliInstallation`). */
export interface CliInstallationView {
  readonly installation_id: string;
  readonly cli_kind: string;
  readonly display_name: string;
  readonly executable_path: string;
  readonly fingerprint: string;
  readonly health_state: string;
  readonly auth_state: string;
  readonly adapter_state: string;
  readonly protocol_versions: readonly string[];
  readonly capabilities: Record<string, unknown>;
  readonly enabled: boolean;
}

export interface CliListResultView {
  readonly items: readonly CliInstallationView[];
}

/** One row of `AgentClientListResult.items` (`$defs/AgentClientInstallation`). */
export interface AgentClientInstallationView {
  readonly app_installation_id: string;
  readonly client_kind: string;
  readonly display_name: string;
  readonly resource_kind: string;
  readonly bundle_or_package_id: string | null;
  readonly install_path: string | null;
  readonly executable_path: string | null;
  readonly version_raw: string | null;
  readonly normalized_version: string | null;
  readonly fingerprint: string;
  readonly discovery_state: string;
  readonly adapter_state: string;
  readonly capability_snapshot: Record<string, unknown>;
  readonly discovery_sources: readonly string[];
}

export interface AgentClientListResultView {
  readonly items: readonly AgentClientInstallationView[];
  readonly total: number;
}

/** Strict parser for `$defs/CliScanResult`. */
export function asCliScanResult(value: unknown): CliScanResultView {
  if (!isRecord(value)) throw new IpcContractError("CliScanResult must be an object");
  return {
    scan_id: readString(value, "scan_id"),
    state: readString(value, "state"),
    cli_discovered_count: readCount(value, "cli_discovered_count"),
    agent_client_discovered_count: readCount(value, "agent_client_discovered_count"),
    unclassified_candidate_count: readCount(value, "unclassified_candidate_count"),
    provider_failures: readArray(value, "provider_failures", (entry) => {
      if (!isRecord(entry)) throw new IpcContractError("provider failure must be an object");
      return {
        provider_id: readString(entry, "provider_id"),
        error_code: readString(entry, "error_code"),
        message: readString(entry, "message"),
      };
    }),
  };
}

function asStringArray(value: Record<string, unknown>, key: string): readonly string[] {
  const field = value[key];
  if (!Array.isArray(field)) throw new IpcContractError(`${key} must be an array of strings`);
  return field.map((item) => {
    if (typeof item !== "string") throw new IpcContractError(`${key} must be an array of strings`);
    return item;
  });
}

function asCapabilities(value: Record<string, unknown>, key: string): Record<string, unknown> {
  const field = value[key];
  if (!isRecord(field) || Array.isArray(field)) {
    throw new IpcContractError(`${key} must be an object`);
  }
  return field;
}

function readNullableStringField(value: Record<string, unknown>, key: string): string | null {
  const field = value[key];
  if (field === null) return null;
  if (typeof field !== "string") throw new IpcContractError(`${key} must be a string or null`);
  return field;
}

/** Strict parser for `$defs/CliListResult`. */
export function asCliListResult(value: unknown): CliListResultView {
  if (!isRecord(value)) throw new IpcContractError("CliListResult must be an object");
  return {
    items: readArray(value, "items", (entry) => {
      if (!isRecord(entry)) throw new IpcContractError("cli installation must be an object");
      return {
        installation_id: readString(entry, "installation_id"),
        cli_kind: readString(entry, "cli_kind"),
        display_name: readString(entry, "display_name"),
        executable_path: readString(entry, "executable_path"),
        fingerprint: readString(entry, "fingerprint"),
        health_state: readString(entry, "health_state"),
        auth_state: readString(entry, "auth_state"),
        adapter_state: readString(entry, "adapter_state"),
        protocol_versions: asStringArray(entry, "protocol_versions"),
        capabilities: asCapabilities(entry, "capabilities"),
        enabled: readBoolean(entry, "enabled"),
      };
    }),
  };
}

/** Strict parser for `$defs/AgentClientListResult`. */
export function asAgentClientListResult(value: unknown): AgentClientListResultView {
  if (!isRecord(value)) throw new IpcContractError("AgentClientListResult must be an object");
  return {
    items: readArray(value, "items", (entry) => {
      if (!isRecord(entry)) throw new IpcContractError("agent client installation must be an object");
      return {
        app_installation_id: readString(entry, "app_installation_id"),
        client_kind: readString(entry, "client_kind"),
        display_name: readString(entry, "display_name"),
        resource_kind: readString(entry, "resource_kind"),
        bundle_or_package_id: readNullableStringField(entry, "bundle_or_package_id"),
        install_path: readNullableStringField(entry, "install_path"),
        executable_path: readNullableStringField(entry, "executable_path"),
        version_raw: readNullableStringField(entry, "version_raw"),
        normalized_version: readNullableStringField(entry, "normalized_version"),
        fingerprint: readString(entry, "fingerprint"),
        discovery_state: readString(entry, "discovery_state"),
        adapter_state: readString(entry, "adapter_state"),
        capability_snapshot: asCapabilities(entry, "capability_snapshot"),
        discovery_sources: asStringArray(entry, "discovery_sources"),
      };
    }),
    total: readCount(value, "total"),
  };
}

/** Strict parser for `$defs/WorkItem` (no field defaulted or invented). */
export function asWorkItem(value: unknown): WorkItemView {
  if (!isRecord(value)) throw new IpcContractError("WorkItem must be an object");
  const declared = new Set([
    "work_item_id",
    "project_id",
    "title",
    "status",
    "current_revision_id",
    "version",
  ]);
  for (const key of Object.keys(value)) {
    if (!declared.has(key)) {
      throw new IpcContractError(`WorkItem carries an undeclared field: ${key}`);
    }
  }
  const view: { -readonly [K in keyof WorkItemView]: WorkItemView[K] } = {
    work_item_id: readString(value, "work_item_id"),
    project_id: readString(value, "project_id"),
    title: readString(value, "title"),
    status: readString(value, "status"),
  };
  const revisionId = readOptionalString(value, "current_revision_id");
  if (revisionId !== undefined) view.current_revision_id = revisionId;
  const version = value["version"];
  if (version !== undefined) {
    if (typeof version !== "number" || !Number.isInteger(version) || version < 1) {
      throw new IpcContractError("version must be a positive integer");
    }
    view.version = version;
  }
  return view;
}

/** Strict parser for `$defs/WorkItemList`. */
export function asWorkItemList(value: unknown): WorkItemListView {
  if (!isRecord(value)) throw new IpcContractError("WorkItemList must be an object");
  for (const key of Object.keys(value)) {
    if (key !== "items" && key !== "next_cursor") {
      throw new IpcContractError(`WorkItemList carries an undeclared field: ${key}`);
    }
  }
  const items = readArray(value, "items", asWorkItem);
  const cursor = readNullableString(value, "next_cursor");
  return { items, next_cursor: cursor };
}

/** Strict parser for `$defs/Asset` (declared keys + real display fields). */
export function asAsset(value: unknown): AssetView {
  if (!isRecord(value)) throw new IpcContractError("Asset must be an object");
  const assetId = readString(value, "asset_id");
  const versionId = readString(value, "version_id");
  const status = readString(value, "status");
  const view: { -readonly [K in keyof AssetView]: AssetView[K] } = {
    asset_id: assetId,
    version_id: versionId,
    status,
    deprecated_at: readNullableString(value, "deprecated_at"),
    deprecated_by: readNullableString(value, "deprecated_by"),
    superseded_by_version_id: readNullableString(value, "superseded_by_version_id"),
  };
  const assetType = value["asset_type"];
  if (assetType !== undefined) {
    if (typeof assetType !== "string") throw new IpcContractError("asset_type must be a string");
    view.asset_type = assetType;
  }
  // Additive display name (Asset is additionalProperties:true).
  const name = value["name"];
  if (name !== undefined) {
    if (typeof name !== "string") throw new IpcContractError("name must be a string");
    view.name = name;
  }
  const version = value["version"];
  if (version !== undefined) {
    if (typeof version !== "number" || !Number.isInteger(version) || version < 1) {
      throw new IpcContractError("version must be a positive integer");
    }
    view.version = version;
  }
  // Additive draft projection (`Asset` is additionalProperties:true).
  const draftVersionId = value["draft_version_id"];
  if (draftVersionId !== undefined && draftVersionId !== null) {
    if (typeof draftVersionId !== "string") {
      throw new IpcContractError("Asset.draft_version_id must be a string or null");
    }
    view.draft_version_id = draftVersionId;
  } else if (draftVersionId === null) {
    view.draft_version_id = null;
  }
  const members = value["members"];
  if (members !== undefined) {
    if (!Array.isArray(members)) throw new IpcContractError("Asset.members must be an array");
    view.members = members.map(asTeamMember);
  }
  const nodes = value["nodes"];
  if (nodes !== undefined) {
    if (!Array.isArray(nodes)) throw new IpcContractError("Asset.nodes must be an array");
    view.nodes = nodes.map(asWorkflowNode);
  }
  const edges = value["edges"];
  if (edges !== undefined) {
    if (!Array.isArray(edges)) throw new IpcContractError("Asset.edges must be an array");
    view.edges = edges.map(asWorkflowEdge);
  }
  const gates = value["gates"];
  if (gates !== undefined) {
    if (!Array.isArray(gates) || gates.some((entry) => typeof entry !== "string")) {
      throw new IpcContractError("Asset.gates must be an array of strings");
    }
    view.gates = [...(gates as string[])];
  }
  const gateOptions = value["gate_options"];
  if (gateOptions !== undefined) {
    if (!isRecord(gateOptions) || Array.isArray(gateOptions)) {
      throw new IpcContractError("Asset.gate_options must be an object");
    }
    view.gate_options = gateOptions;
  }
  const builtinKey = value["builtin_key"];
  if (builtinKey !== undefined && builtinKey !== null) {
    if (typeof builtinKey !== "string") {
      throw new IpcContractError("Asset.builtin_key must be a string or null");
    }
    view.builtin_key = builtinKey;
  } else if (builtinKey === null) {
    view.builtin_key = null;
  }
  return view;
}

/** Parser for one workflow node object (`workflow.get` or `builtinWorkflow.list`). */
export function asWorkflowNode(value: unknown): WorkflowNodeView {
  if (!isRecord(value)) throw new IpcContractError("WorkflowNodeView must be an object");
  const nodeKey = readString(value, "node_key");
  const title = readString(value, "title");
  const nodeType = readString(value, "node_type");
  const required = value["required_role_version_id"];
  if (required !== null && required !== undefined && typeof required !== "string") {
    throw new IpcContractError("required_role_version_id must be a string or null");
  }
  const view: { -readonly [K in keyof WorkflowNodeView]: WorkflowNodeView[K] } = {
    node_key: nodeKey,
    title,
    node_type: nodeType,
    required_role_version_id: typeof required === "string" ? required : null,
  };
  const template = value["instruction_template"];
  if (template !== undefined) {
    if (typeof template !== "string") {
      throw new IpcContractError("instruction_template must be a string");
    }
    view.instruction_template = template;
  }
  const config = value["node_config"];
  if (config !== undefined) {
    if (!isRecord(config) || Array.isArray(config)) {
      throw new IpcContractError("node_config must be an object");
    }
    view.node_config = config;
  }
  const roleState = value["role_state"];
  if (roleState !== undefined) {
    if (typeof roleState !== "string") throw new IpcContractError("role_state must be a string");
    view.role_state = roleState;
  }
  const blockReason = value["role_block_reason"];
  if (blockReason !== undefined) {
    if (blockReason !== null && typeof blockReason !== "string") {
      throw new IpcContractError("role_block_reason must be a string or null");
    }
    view.role_block_reason = blockReason;
  }
  return view;
}

/** Parser for one workflow edge object (`workflow.get` or `builtinWorkflow.list`). */
export function asWorkflowEdge(value: unknown): WorkflowEdgeView {
  if (!isRecord(value)) throw new IpcContractError("WorkflowEdgeView must be an object");
  const from = readString(value, "from_node_key");
  const to = readString(value, "to_node_key");
  const view: { -readonly [K in keyof WorkflowEdgeView]: WorkflowEdgeView[K] } = {
    from_node_key: from,
    to_node_key: to,
  };
  const mode = value["dependency_mode"];
  if (mode !== undefined) {
    if (typeof mode !== "string") {
      throw new IpcContractError("dependency_mode must be a string");
    }
    view.dependency_mode = mode;
  }
  return view;
}

/** Strict parser for `$defs/AssetList`. */
export function asAssetList(value: unknown): AssetListView {
  if (!isRecord(value)) throw new IpcContractError("AssetList must be an object");
  for (const key of Object.keys(value)) {
    if (key !== "items") throw new IpcContractError(`AssetList carries an undeclared field: ${key}`);
  }
  return { items: readArray(value, "items", asAsset) };
}

/** Strict parser for `$defs/Employee`. */
export function asEmployee(value: unknown): EmployeeView {
  if (!isRecord(value)) throw new IpcContractError("Employee must be an object");
  const view: { -readonly [K in keyof EmployeeView]: EmployeeView[K] } = {
    employee_id: readString(value, "employee_id"),
    display_name: readString(value, "display_name"),
    status: readString(value, "status"),
  };
  const roleIds = value["role_ids"];
  if (roleIds !== undefined) {
    if (!Array.isArray(roleIds) || roleIds.some((entry) => typeof entry !== "string")) {
      throw new IpcContractError("role_ids must be an array of strings");
    }
    view.role_ids = [...(roleIds as string[])];
  }
  const version = value["version"];
  if (version !== undefined) {
    if (typeof version !== "number" || !Number.isInteger(version) || version < 1) {
      throw new IpcContractError("version must be a positive integer");
    }
    view.version = version;
  }
  return view;
}

/** Strict parser for `$defs/EmployeeList`. */
export function asEmployeeList(value: unknown): EmployeeListView {
  if (!isRecord(value)) throw new IpcContractError("EmployeeList must be an object");
  for (const key of Object.keys(value)) {
    if (key !== "items" && key !== "next_cursor") {
      throw new IpcContractError(`EmployeeList carries an undeclared field: ${key}`);
    }
  }
  return {
    items: readArray(value, "items", asEmployee),
    next_cursor: readNullableString(value, "next_cursor"),
  };
}

/** Strict parser for `$defs/ValidationResult`. */
export function asValidationResult(value: unknown): ValidationResultView {
  if (!isRecord(value)) throw new IpcContractError("ValidationResult must be an object");
  for (const key of Object.keys(value)) {
    if (key !== "valid" && key !== "errors" && key !== "warnings") {
      throw new IpcContractError(`ValidationResult carries an undeclared field: ${key}`);
    }
  }
  if (typeof value["valid"] !== "boolean") {
    throw new IpcContractError("ValidationResult.valid must be a boolean");
  }
  const objects = (field: "errors" | "warnings"): Record<string, unknown>[] => {
    const raw = value[field];
    if (!Array.isArray(raw)) throw new IpcContractError(`ValidationResult.${field} must be an array`);
    return raw.map((entry) => {
      if (!isRecord(entry)) {
        throw new IpcContractError(`ValidationResult.${field} entries must be objects`);
      }
      return entry;
    });
  };
  return {
    valid: value["valid"],
    errors: objects("errors"),
    warnings: objects("warnings"),
  };
}

/** Strict parser for `$defs/Iteration`. */
export function asIteration(value: unknown): IterationView {
  if (!isRecord(value)) throw new IpcContractError("Iteration must be an object");
  const iterationNo = value["iteration_no"];
  if (typeof iterationNo !== "number" || !Number.isInteger(iterationNo) || iterationNo < 1) {
    throw new IpcContractError("Iteration.iteration_no must be a positive integer");
  }
  const criteria = value["exit_criteria"];
  if (!Array.isArray(criteria) || criteria.some((entry) => typeof entry !== "string")) {
    throw new IpcContractError("Iteration.exit_criteria must be an array of strings");
  }
  return {
    iteration_id: readString(value, "iteration_id"),
    work_item_id: readString(value, "work_item_id"),
    iteration_no: iterationNo,
    name: readString(value, "name"),
    status: readString(value, "status"),
    exit_criteria: [...(criteria as string[])],
  };
}

/** Strict parser for `$defs/IterationList`. */
export function asIterationList(value: unknown): IterationListView {
  if (!isRecord(value)) throw new IpcContractError("IterationList must be an object");
  for (const key of Object.keys(value)) {
    if (key !== "items") throw new IpcContractError(`IterationList carries an undeclared field: ${key}`);
  }
  return { items: readArray(value, "items", asIteration) };
}


/** Strict parser for `$defs/Repository`. */
export function asRepository(value: unknown): RepositoryView {
  if (!isRecord(value)) throw new IpcContractError("Repository must be an object");
  for (const key of Object.keys(value)) {
    if (
      !["repository_id", "project_id", "name", "canonical_root", "default_branch", "git_available"].includes(
        key,
      )
    ) {
      throw new IpcContractError(`Repository carries an undeclared field: ${key}`);
    }
  }
  const available = value["git_available"];
  if (typeof available !== "boolean") {
    throw new IpcContractError("Repository.git_available must be a boolean");
  }
  return {
    repository_id: readString(value, "repository_id"),
    project_id: readString(value, "project_id"),
    name: readString(value, "name"),
    canonical_root: readString(value, "canonical_root"),
    default_branch: readString(value, "default_branch"),
    git_available: available,
  };
}

/** Strict parser for `$defs/RepositoryList`. */
export function asRepositoryList(value: unknown): RepositoryListView {
  if (!isRecord(value)) throw new IpcContractError("RepositoryList must be an object");
  for (const key of Object.keys(value)) {
    if (key !== "items" && key !== "next_cursor") {
      throw new IpcContractError(`RepositoryList carries an undeclared field: ${key}`);
    }
  }
  const next = value["next_cursor"];
  if (next !== null && typeof next !== "string") {
    throw new IpcContractError("RepositoryList.next_cursor must be a string or null");
  }
  return { items: readArray(value, "items", asRepository), next_cursor: next };
}

/** Strict parser for `$defs/Workspace`. */
export function asWorkspace(value: unknown): WorkspaceView {
  if (!isRecord(value)) throw new IpcContractError("Workspace must be an object");
  for (const key of Object.keys(value)) {
    if (
      !["workspace_id", "canonical_path", "branch_name", "dirty_state", "lease_state"].includes(key)
    ) {
      throw new IpcContractError(`Workspace carries an undeclared field: ${key}`);
    }
  }
  return {
    workspace_id: readString(value, "workspace_id"),
    canonical_path: readString(value, "canonical_path"),
    branch_name: readString(value, "branch_name"),
    dirty_state: readString(value, "dirty_state"),
    lease_state: readString(value, "lease_state"),
  };
}

/** Strict parser for `$defs/WorkspaceList`. */
export function asWorkspaceList(value: unknown): WorkspaceListView {
  if (!isRecord(value)) throw new IpcContractError("WorkspaceList must be an object");
  for (const key of Object.keys(value)) {
    if (key !== "items" && key !== "next_cursor") {
      throw new IpcContractError(`WorkspaceList carries an undeclared field: ${key}`);
    }
  }
  const next = value["next_cursor"];
  if (next !== null && typeof next !== "string") {
    throw new IpcContractError("WorkspaceList.next_cursor must be a string or null");
  }
  return { items: readArray(value, "items", asWorkspace), next_cursor: next };
}

/** Strict parser for `$defs/WorkspaceStatus`. */
export function asWorkspaceStatus(value: unknown): WorkspaceStatusView {
  if (!isRecord(value)) throw new IpcContractError("WorkspaceStatus must be an object");
  const view: { -readonly [K in keyof WorkspaceStatusView]: WorkspaceStatusView[K] } = {
    dirty_state: readString(value, "dirty_state"),
    lease_state: readString(value, "lease_state"),
  };
  const head = value["head_commit"];
  if (head !== undefined) {
    if (typeof head !== "string") {
      throw new IpcContractError("WorkspaceStatus.head_commit must be a string");
    }
    view.head_commit = head;
  }
  return view;
}

/** Strict parser for `$defs/Artifact`. */
export function asArtifact(value: unknown): ArtifactView {
  if (!isRecord(value)) throw new IpcContractError("Artifact must be an object");
  const view: { -readonly [K in keyof ArtifactView]: ArtifactView[K] } = {
    artifact_id: readString(value, "artifact_id"),
    uri: readString(value, "uri"),
    content_hash: readString(value, "content_hash"),
  };
  for (const field of ["project_id", "artifact_type", "name", "created_at"] as const) {
    const entry = value[field];
    if (entry !== undefined) {
      if (typeof entry !== "string") throw new IpcContractError(`${field} must be a string`);
      view[field] = entry;
    }
  }
  for (const field of ["relative_path", "media_type"] as const) {
    const entry = value[field];
    if (entry !== undefined && entry !== null) {
      if (typeof entry !== "string") {
        throw new IpcContractError(`${field} must be a string or null`);
      }
      view[field] = entry;
    } else if (entry === null) {
      view[field] = null;
    }
  }
  for (const field of ["version_no"] as const) {
    const entry = value[field];
    if (entry !== undefined) {
      if (typeof entry !== "number" || !Number.isInteger(entry) || entry < 1) {
        throw new IpcContractError(`${field} must be a positive integer`);
      }
      view[field] = entry;
    }
  }
  for (const field of ["size_bytes"] as const) {
    const entry = value[field];
    if (entry !== undefined && entry !== null) {
      if (typeof entry !== "number" || !Number.isInteger(entry) || entry < 0) {
        throw new IpcContractError(`${field} must be a non-negative integer or null`);
      }
      view[field] = entry;
    } else if (entry === null) {
      view[field] = null;
    }
  }
  const metadata = value["metadata"];
  if (metadata !== undefined) {
    if (!isRecord(metadata)) throw new IpcContractError("metadata must be an object");
    view.metadata = { ...metadata };
  }
  return view;
}

/** Strict parser for `$defs/ArtifactList`. */
export function asArtifactList(value: unknown): ArtifactListView {
  if (!isRecord(value)) throw new IpcContractError("ArtifactList must be an object");
  for (const key of Object.keys(value)) {
    if (key !== "items") {
      throw new IpcContractError(`ArtifactList carries an undeclared field: ${key}`);
    }
  }
  return { items: readArray(value, "items", asArtifact) };
}

/** Strict parser for `$defs/Handoff`. */
export function asHandoff(value: unknown): HandoffView {
  if (!isRecord(value)) throw new IpcContractError("Handoff must be an object");
  const payload = value["payload"];
  if (!isRecord(payload)) throw new IpcContractError("Handoff.payload must be an object");
  const view: { -readonly [K in keyof HandoffView]: HandoffView[K] } = {
    handoff_id: readString(value, "handoff_id"),
    state: readString(value, "state"),
    payload: { ...payload },
  };
  for (const field of [
    "source_node_task_id",
    "target_node_task_id",
    "created_at",
  ] as const) {
    const entry = value[field];
    if (entry !== undefined) {
      if (typeof entry !== "string") throw new IpcContractError(`${field} must be a string`);
      view[field] = entry;
    }
  }
  for (const field of ["expires_at", "accepted_at", "consumed_at"] as const) {
    const entry = value[field];
    if (entry !== undefined && entry !== null) {
      if (typeof entry !== "string") {
        throw new IpcContractError(`${field} must be a string or null`);
      }
      view[field] = entry;
    } else if (entry === null) {
      view[field] = null;
    }
  }
  return view;
}

/** Strict parser for `$defs/HandoffList`. */
export function asHandoffList(value: unknown): HandoffListView {
  if (!isRecord(value)) throw new IpcContractError("HandoffList must be an object");
  for (const key of Object.keys(value)) {
    if (key !== "items" && key !== "next_cursor") {
      throw new IpcContractError(`HandoffList carries an undeclared field: ${key}`);
    }
  }
  const next = value["next_cursor"];
  if (next !== null && typeof next !== "string") {
    throw new IpcContractError("HandoffList.next_cursor must be a string or null");
  }
  return { items: readArray(value, "items", asHandoff), next_cursor: next };
}

function readOptionalNullableString(
  value: Record<string, unknown>,
  field: string,
): string | null | undefined {
  const entry = value[field];
  if (entry === undefined) return undefined;
  if (entry === null) return null;
  if (typeof entry !== "string") {
    throw new IpcContractError(`${field} must be a string or null`);
  }
  return entry;
}

/** Strict parser for `$defs/Defect`. */
export function asDefect(value: unknown): DefectView {
  if (!isRecord(value)) throw new IpcContractError("Defect must be an object");
  const view: { -readonly [K in keyof DefectView]: DefectView[K] } = {
    defect_id: readString(value, "defect_id"),
    status: readString(value, "status"),
  };
  for (const field of [
    "work_item_id",
    "qa_node_task_id",
    "title",
    "description",
    "severity",
    "test_commit_hash",
    "created_at",
    "updated_at",
  ] as const) {
    const entry = value[field];
    if (entry !== undefined) {
      if (typeof entry !== "string") throw new IpcContractError(`${field} must be a string`);
      view[field] = entry;
    }
  }
  for (const field of [
    "target_development_task_id",
    "qa_attempt_id",
    "expected_result",
    "actual_result",
    "closed_at",
  ] as const) {
    const entry = readOptionalNullableString(value, field);
    if (entry !== undefined) view[field] = entry;
  }
  for (const field of ["reproduction_steps", "evidence_artifact_ids"] as const) {
    const entry = value[field];
    if (entry !== undefined) {
      if (!Array.isArray(entry)) throw new IpcContractError(`${field} must be an array`);
      view[field] = [...entry];
    }
  }
  return view;
}

/** Strict parser for `$defs/DefectList`. */
export function asDefectList(value: unknown): DefectListView {
  if (!isRecord(value)) throw new IpcContractError("DefectList must be an object");
  for (const key of Object.keys(value)) {
    if (key !== "items") throw new IpcContractError(`DefectList carries an undeclared field: ${key}`);
  }
  return { items: readArray(value, "items", asDefect) };
}

/** Strict parser for `$defs/ReworkCycle`. */
export function asReworkCycle(value: unknown): ReworkCycleView {
  if (!isRecord(value)) throw new IpcContractError("ReworkCycle must be an object");
  const view: { -readonly [K in keyof ReworkCycleView]: ReworkCycleView[K] } = {
    rework_cycle_id: readString(value, "rework_cycle_id"),
    state: readString(value, "state"),
  };
  for (const field of [
    "defect_id",
    "workflow_run_id",
    "development_task_id",
    "created_at",
    "updated_at",
  ] as const) {
    const entry = value[field];
    if (entry !== undefined) {
      if (typeof entry !== "string") throw new IpcContractError(`${field} must be a string`);
      view[field] = entry;
    }
  }
  for (const field of [
    "execution_node_task_id",
    "fix_attempt_id",
    "fix_commit_hash",
    "qa_retest_node_task_id",
    "qa_retest_attempt_id",
    "qa_retest_commit_hash",
    "resolution_note",
    "closed_at",
  ] as const) {
    const entry = readOptionalNullableString(value, field);
    if (entry !== undefined) view[field] = entry;
  }
  for (const field of ["round_no", "version"] as const) {
    const entry = value[field];
    if (entry !== undefined) {
      if (typeof entry !== "number" || !Number.isInteger(entry) || entry < 0) {
        throw new IpcContractError(`${field} must be a non-negative integer`);
      }
      view[field] = entry;
    }
  }
  return view;
}

/** Strict parser for `$defs/ReworkCycleList`. */
export function asReworkCycleList(value: unknown): ReworkCycleListView {
  if (!isRecord(value)) throw new IpcContractError("ReworkCycleList must be an object");
  for (const key of Object.keys(value)) {
    if (key !== "items" && key !== "next_cursor") {
      throw new IpcContractError(`ReworkCycleList carries an undeclared field: ${key}`);
    }
  }
  const next = value["next_cursor"];
  if (next !== null && typeof next !== "string") {
    throw new IpcContractError("ReworkCycleList.next_cursor must be a string or null");
  }
  return { items: readArray(value, "items", asReworkCycle), next_cursor: next };
}

/** Strict parser for `$defs/DevelopmentTask`. */
export function asDevelopmentTask(value: unknown): DevelopmentTaskView {
  if (!isRecord(value)) throw new IpcContractError("DevelopmentTask must be an object");
  const view: { -readonly [K in keyof DevelopmentTaskView]: DevelopmentTaskView[K] } = {
    development_task_id: readString(value, "development_task_id"),
    iteration_id: readString(value, "iteration_id"),
    task_key: readString(value, "task_key"),
    title: readString(value, "title"),
    status: readString(value, "status"),
  };
  const revision = value["revision_no"];
  if (revision !== undefined) {
    if (typeof revision !== "number" || !Number.isInteger(revision) || revision < 1) {
      throw new IpcContractError("DevelopmentTask.revision_no must be a positive integer");
    }
    view.revision_no = revision;
  }
  return view;
}

/** Strict parser for `$defs/DevelopmentTaskList`. */
export function asDevelopmentTaskList(value: unknown): DevelopmentTaskListView {
  if (!isRecord(value)) throw new IpcContractError("DevelopmentTaskList must be an object");
  for (const key of Object.keys(value)) {
    if (key !== "items") {
      throw new IpcContractError(`DevelopmentTaskList carries an undeclared field: ${key}`);
    }
  }
  return { items: readArray(value, "items", asDevelopmentTask) };
}

/** Strict parser for `$defs/DevelopmentTaskBatchResult`. */
export function asDevelopmentTaskBatchResult(value: unknown): DevelopmentTaskBatchResultView {
  if (!isRecord(value)) throw new IpcContractError("DevelopmentTaskBatchResult must be an object");
  for (const key of Object.keys(value)) {
    if (key !== "created_task_ids" && key !== "validation") {
      throw new IpcContractError(
        `DevelopmentTaskBatchResult carries an undeclared field: ${key}`,
      );
    }
  }
  const ids = value["created_task_ids"];
  if (!Array.isArray(ids) || ids.some((entry) => typeof entry !== "string")) {
    throw new IpcContractError("created_task_ids must be an array of strings");
  }
  return {
    created_task_ids: [...(ids as string[])],
    validation: asValidationResult(value["validation"]),
  };
}

/** Strict parser for `$defs/Claim` (declared fields are all optional extras). */
export function asClaim(value: unknown): TaskClaimView {
  if (!isRecord(value)) throw new IpcContractError("Claim must be an object");
  const view: { -readonly [K in keyof TaskClaimView]: TaskClaimView[K] } = {
    claim_id: readString(value, "claim_id"),
    state: readString(value, "state"),
  };
  for (const field of ["expires_at", "development_task_id", "employee_id", "task_status"] as const) {
    const entry = value[field];
    if (entry !== undefined && entry !== null) {
      if (typeof entry !== "string") throw new IpcContractError(`${field} must be a string`);
      view[field] = entry;
    }
  }
  return view;
}

/** Strict parser for `$defs/DevelopmentTaskDetail`. */
export function asDevelopmentTaskDetail(value: unknown): DevelopmentTaskDetailView {
  if (!isRecord(value)) throw new IpcContractError("DevelopmentTaskDetail must be an object");
  for (const key of Object.keys(value)) {
    if (key !== "task" && key !== "dependencies" && key !== "claims" && key !== "executions") {
      throw new IpcContractError(`DevelopmentTaskDetail carries an undeclared field: ${key}`);
    }
  }
  const dependencies = readArray(value, "dependencies", (entry) => {
    if (!isRecord(entry)) throw new IpcContractError("dependency must be an object");
    return {
      development_task_id: readString(entry, "development_task_id"),
      task_key: readString(entry, "task_key"),
    };
  });
  const claims = readArray(value, "claims", (entry) => {
    if (!isRecord(entry)) throw new IpcContractError("claim must be an object");
    const claim: { -readonly [K in keyof DevelopmentTaskClaimRecordView]: DevelopmentTaskClaimRecordView[K] } = {
      claim_id: readString(entry, "claim_id"),
      state: readString(entry, "state"),
      employee_id: readString(entry, "employee_id"),
    };
    for (const field of ["claimed_at", "expires_at", "released_at"] as const) {
      const extra = entry[field];
      if (extra !== undefined && extra !== null) {
        if (typeof extra !== "string") throw new IpcContractError(`${field} must be a string`);
        claim[field] = extra;
      }
    }
    return claim;
  });
  const executions = (value["executions"] as unknown[] | undefined) ?? [];
  if (!Array.isArray(executions) || executions.some((entry) => !isRecord(entry))) {
    throw new IpcContractError("DevelopmentTaskDetail.executions must be an array of objects");
  }
  return {
    task: asDevelopmentTask(value["task"]),
    dependencies,
    claims,
    executions: executions.map((entry) => ({ ...(entry as Record<string, unknown>) })),
  };
}

/** Strict parser for `$defs/WorkflowRun`. */
export function asWorkflowRun(value: unknown): WorkflowRunView {
  if (!isRecord(value)) throw new IpcContractError("WorkflowRun must be an object");
  const declared = new Set([
    "workflow_run_id",
    "work_item_id",
    "state",
    "run_no",
    "started_at",
    "ended_at",
    "sessions_est",
    "candidates_est",
    "knowledge_brought",
  ]);
  for (const key of Object.keys(value)) {
    if (!declared.has(key)) {
      throw new IpcContractError(`WorkflowRun carries an undeclared field: ${key}`);
    }
  }
  const optionalTime = (key: "started_at" | "ended_at"): string | null | undefined => {
    const field = value[key];
    if (field === undefined || field === null) return field;
    if (typeof field !== "string") {
      throw new IpcContractError(`${key} must be a string or null`);
    }
    return field;
  };
  const startedAt = optionalTime("started_at");
  const endedAt = optionalTime("ended_at");
  const sessionsEst =
    value["sessions_est"] === undefined ? undefined : readCount(value, "sessions_est");
  const candidatesEst =
    value["candidates_est"] === undefined ? undefined : readCount(value, "candidates_est");
  const knowledgeBrought =
    value["knowledge_brought"] === undefined
      ? undefined
      : readStringArray(value, "knowledge_brought");
  return {
    workflow_run_id: readString(value, "workflow_run_id"),
    work_item_id: readString(value, "work_item_id"),
    state: readString(value, "state"),
    run_no: readPositiveInteger(value, "run_no"),
    ...(startedAt !== undefined ? { started_at: startedAt } : {}),
    ...(endedAt !== undefined ? { ended_at: endedAt } : {}),
    ...(sessionsEst !== undefined ? { sessions_est: sessionsEst } : {}),
    ...(candidatesEst !== undefined ? { candidates_est: candidatesEst } : {}),
    ...(knowledgeBrought !== undefined ? { knowledge_brought: knowledgeBrought } : {}),
  };
}

/** Strict parser for `$defs/WorkflowRunList`. */
export function asWorkflowRunList(value: unknown): WorkflowRunListView {
  if (!isRecord(value)) throw new IpcContractError("WorkflowRunList must be an object");
  for (const key of Object.keys(value)) {
    if (key !== "items" && key !== "next_cursor") {
      throw new IpcContractError(`WorkflowRunList carries an undeclared field: ${key}`);
    }
  }
  return {
    items: readArray(value, "items", asWorkflowRun),
    next_cursor: readNullableString(value, "next_cursor"),
  };
}

const EXECUTION_LOG_FIELDS = new Set([
  "record_id",
  "stream_id",
  "seq",
  "schema_version",
  "event_type",
  "project_id",
  "work_item_id",
  "workflow_run_id",
  "source",
  "source_event_id",
  "correlation_id",
  "causation_id",
  "visibility",
  "occurred_at",
  "recorded_at",
  "summary",
  "payload_json",
  "artifact_refs",
  "redaction_state",
  "content_hash",
  "previous_hash",
]);

/** Strict parser for an `$defs/ExecutionLogRecord`. */
export function asExecutionLogRecord(value: unknown): ExecutionLogRecordView {
  if (!isRecord(value)) throw new IpcContractError("ExecutionLogRecord must be an object");
  for (const key of Object.keys(value)) {
    if (!EXECUTION_LOG_FIELDS.has(key)) {
      throw new IpcContractError(`ExecutionLogRecord carries an undeclared field: ${key}`);
    }
  }
  const payload = value["payload_json"];
  if (!isRecord(payload)) throw new IpcContractError("payload_json must be an object");
  const refs = value["artifact_refs"];
  if (!Array.isArray(refs) || refs.some((entry) => typeof entry !== "string")) {
    throw new IpcContractError("artifact_refs must be an array of strings");
  }
  const schemaVersion = value["schema_version"];
  if (schemaVersion !== 1) throw new IpcContractError("schema_version must be 1");
  const contentHash = readString(value, "content_hash");
  if (!/^sha256:[a-f0-9]{64}$/.test(contentHash)) {
    throw new IpcContractError("content_hash violates the frozen pattern");
  }
  return {
    record_id: readString(value, "record_id"),
    stream_id: readString(value, "stream_id"),
    seq: readPositiveInteger(value, "seq"),
    schema_version: 1,
    event_type: readString(value, "event_type"),
    project_id: readString(value, "project_id"),
    work_item_id: readNullableString(value, "work_item_id"),
    workflow_run_id: readNullableString(value, "workflow_run_id"),
    source: readString(value, "source"),
    correlation_id: readNullableString(value, "correlation_id"),
    visibility: readString(value, "visibility"),
    occurred_at: readNullableString(value, "occurred_at"),
    recorded_at: readString(value, "recorded_at"),
    summary: readString(value, "summary"),
    payload_json: payload,
    artifact_refs: refs as readonly string[],
    redaction_state: readString(value, "redaction_state"),
    content_hash: contentHash,
    previous_hash: readNullableString(value, "previous_hash"),
  };
}

/** Strict parser for `$defs/ExecutionLogList`. */
export function asExecutionLogList(value: unknown): ExecutionLogListView {
  if (!isRecord(value)) throw new IpcContractError("ExecutionLogList must be an object");
  for (const key of Object.keys(value)) {
    if (key !== "items" && key !== "next_after_seq") {
      throw new IpcContractError(`ExecutionLogList carries an undeclared field: ${key}`);
    }
  }
  const after = value["next_after_seq"];
  if (after !== null && (typeof after !== "number" || !Number.isInteger(after) || after < 0)) {
    throw new IpcContractError("next_after_seq must be a non-negative integer or null");
  }
  return {
    items: readArray(value, "items", asExecutionLogRecord),
    next_after_seq: after,
  };
}

export function toAppError(reason: unknown, correlationId: string): AppError {
  let code = "IPC_ERROR";
  let message = "IPC call failed";
  let retryable = true;
  // The Rust side is the only writer of the desensitised log, so when it hands
  // back a correlation id that is the id the UI must show. The locally generated
  // one is only a fallback for transport failures that carry no payload.
  let effectiveCorrelationId = correlationId;
  if (isRecord(reason)) {
    if (typeof reason["code"] === "string") code = reason["code"];
    if (typeof reason["message"] === "string") message = reason["message"];
    if (typeof reason["retryable"] === "boolean") retryable = reason["retryable"];
    const reported = reason["correlation_id"];
    if (typeof reported === "string" && reported.trim().length > 0) effectiveCorrelationId = reported;
  } else if (typeof reason === "string" && reason.trim().length > 0) {
    message = reason;
  }
  return { code, message, retryable, correlation_id: effectiveCorrelationId };
}

/** F3 (contract 1.11.0, additive): work item revision binding. */
export interface BindWorkItemRevisionsParams {
  readonly workItemId: string;
  readonly workflowVersionId: string;
  readonly teamVersionId: string;
  readonly idempotencyKey: string;
}
export interface WorkItemBindingResult {
  readonly work_item_id: string;
  readonly work_item_revision_id: string;
  readonly workflow_version_id: string;
  readonly team_version_id: string;
}
/** F3: draft workflow node role assignment. */
export interface SetWorkflowNodeRoleParams {
  readonly workflowVersionId: string;
  readonly nodeKey: string;
  readonly requiredRoleVersionId: string;
  readonly idempotencyKey: string;
}
export interface WorkflowNodeRoleResult {
  readonly workflow_version_id: string;
  readonly node_key: string;
  readonly required_role_version_id: string;
}
/** F3: manual CLI registration. */
export interface RegisterCliParams {
  readonly cliKind: string;
  readonly displayName: string;
  readonly executablePath: string;
  readonly idempotencyKey: string;
}
export interface CliRegistrationResult {
  readonly installation_id: string;
  readonly cli_kind: string;
  readonly display_name: string;
  readonly executable_path: string;
  readonly source: string;
  readonly enabled: boolean;
}

export function asWorkItemBindingResult(value: unknown): WorkItemBindingResult {
  if (!isRecord(value)) throw new IpcContractError("WorkItemBindingResult must be an object");
  return {
    work_item_id: readString(value, "work_item_id"),
    work_item_revision_id: readString(value, "work_item_revision_id"),
    workflow_version_id: readString(value, "workflow_version_id"),
    team_version_id: readString(value, "team_version_id"),
  };
}

export function asWorkflowNodeRoleResult(value: unknown): WorkflowNodeRoleResult {
  if (!isRecord(value)) throw new IpcContractError("WorkflowNodeRoleResult must be an object");
  return {
    workflow_version_id: readString(value, "workflow_version_id"),
    node_key: readString(value, "node_key"),
    required_role_version_id: readString(value, "required_role_version_id"),
  };
}

export function asCliRegistrationResult(value: unknown): CliRegistrationResult {
  if (!isRecord(value)) throw new IpcContractError("CliRegistrationResult must be an object");
  return {
    installation_id: readString(value, "installation_id"),
    cli_kind: readString(value, "cli_kind"),
    display_name: readString(value, "display_name"),
    executable_path: readString(value, "executable_path"),
    source: readString(value, "source"),
    enabled: readBoolean(value, "enabled"),
  };
}

export interface IpcClient {
  readonly getStatus: () => Promise<SystemStatusView>;
  readonly getVersion: () => Promise<VersionInfoView>;
  readonly checkContractBoundary: () => Promise<AppError>;
  readonly shutdown: (mode: ShutdownMode, idempotencyKey: string) => Promise<OperationResultView>;
  readonly getDbStatus: () => Promise<DbStatusView>;
  readonly migrateDb: (
    failureInjection: DbFailureInjection,
    idempotencyKey: string,
  ) => Promise<DbMigrateResultView>;
  readonly backupDb: (idempotencyKey: string) => Promise<DbBackupResultView>;
  readonly restoreDb: (params: RestoreDbParams) => Promise<DbRestoreResultView>;
  readonly replayEvents: (params: ReplayEventsParams) => Promise<EventPageView>;
  readonly scanCli: (params: ScanCliParams) => Promise<CliScanResultView>;
  readonly listCli: (params?: ListCliParams) => Promise<CliListResultView>;
  readonly listAgentClients: (
    params?: ListAgentClientsParams,
  ) => Promise<AgentClientListResultView>;
  readonly createWorkItem: (params: CreateWorkItemParams) => Promise<WorkItemView>;
  readonly listWorkItems: (params?: ListWorkItemsParams) => Promise<WorkItemListView>;
  readonly setWorkItemStatus: (params: SetWorkItemStatusParams) => Promise<WorkItemView>;
  readonly bindWorkItemRevisions: (
    params: BindWorkItemRevisionsParams,
  ) => Promise<WorkItemBindingResult>;
  readonly setWorkflowNodeRole: (
    params: SetWorkflowNodeRoleParams,
  ) => Promise<WorkflowNodeRoleResult>;
  readonly registerCli: (params: RegisterCliParams) => Promise<CliRegistrationResult>;
  readonly createRole: (params: CreateRoleParams) => Promise<AssetView>;
  readonly listRoles: (params?: ListAssetsParams) => Promise<AssetListView>;
  readonly getRole: (id: string) => Promise<AssetView>;
  readonly publishRole: (params: PublishAssetParams) => Promise<AssetView>;
  readonly updateRoleDraft: (params: UpdateRoleDraftParams) => Promise<AssetView>;
  readonly createTeam: (params: CreateTeamParams) => Promise<AssetView>;
  readonly listTeams: (params?: ListAssetsParams) => Promise<AssetListView>;
  readonly getTeam: (id: string) => Promise<AssetView>;
  readonly publishTeam: (params: PublishAssetParams) => Promise<AssetView>;
  readonly createEmployee: (params: CreateEmployeeParams) => Promise<EmployeeView>;
  readonly listEmployees: (params?: ListAssetsParams) => Promise<EmployeeListView>;
  readonly getEmployee: (id: string) => Promise<EmployeeView>;
  readonly disableEmployee: (params: DisableEmployeeParams) => Promise<OperationResultView>;
  readonly createWorkflow: (params: CreateWorkflowParams) => Promise<AssetView>;
  readonly listWorkflows: (params?: ListAssetsParams) => Promise<AssetListView>;
  readonly getWorkflow: (id: string) => Promise<AssetView>;
  readonly publishWorkflow: (params: PublishAssetParams) => Promise<AssetView>;
  readonly validateWorkflow: (id: string) => Promise<ValidationResultView>;
  readonly createIteration: (params: CreateIterationParams) => Promise<IterationView>;
  readonly listIterations: (params?: ListIterationsParams) => Promise<IterationListView>;
  readonly getIteration: (id: string) => Promise<IterationView>;
  readonly transitionIteration: (params: TransitionParams) => Promise<IterationView>;
  readonly createTaskBatch: (params: CreateTaskBatchParams) => Promise<DevelopmentTaskBatchResultView>;
  readonly listDevelopmentTasks: (params?: ListDevelopmentTasksParams) => Promise<DevelopmentTaskListView>;
  readonly getDevelopmentTask: (id: string) => Promise<DevelopmentTaskDetailView>;
  readonly claimTask: (params: ClaimTaskParams) => Promise<TaskClaimView>;
  readonly transitionTask: (params: TransitionParams) => Promise<DevelopmentTaskView>;
  readonly releaseClaim: (params: ReleaseClaimParams) => Promise<OperationResultView>;
  readonly createRepository: (params: CreateRepositoryParams) => Promise<RepositoryView>;
  readonly listRepositories: (params?: ListRepositoriesParams) => Promise<RepositoryListView>;
  readonly getRepository: (id: string) => Promise<RepositoryView>;
  readonly createWorkspace: (params: CreateWorkspaceParams) => Promise<WorkspaceView>;
  readonly listWorkspaces: (params?: ListWorkspacesParams) => Promise<WorkspaceListView>;
  readonly getWorkspace: (id: string) => Promise<WorkspaceView>;
  readonly captureWorkspace: (params: CaptureWorkspaceParams) => Promise<WorkspaceStatusView>;
  readonly removeWorkspace: (params: RemoveWorkspaceParams) => Promise<OperationResultView>;
  readonly registerArtifact: (params: RegisterArtifactParams) => Promise<ArtifactView>;
  readonly listArtifacts: (params?: ListArtifactsParams) => Promise<ArtifactListView>;
  readonly getArtifact: (id: string) => Promise<ArtifactView>;
  readonly openArtifact: (params: OpenArtifactParams) => Promise<OperationResultView>;
  readonly listHandoffs: (params?: ListHandoffsParams) => Promise<HandoffListView>;
  readonly getHandoff: (id: string) => Promise<HandoffView>;
  readonly acceptHandoff: (params: HandoffActionParams) => Promise<HandoffView>;
  readonly consumeHandoff: (params: HandoffActionParams) => Promise<HandoffView>;
  readonly createDefect: (params: CreateDefectParams) => Promise<DefectView>;
  readonly listDefects: (params?: ListDefectsParams) => Promise<DefectListView>;
  readonly getDefect: (id: string) => Promise<DefectView>;
  readonly triageDefect: (params: TriageDefectParams) => Promise<DefectView>;
  readonly createReworkCycle: (params: CreateReworkCycleParams) => Promise<ReworkCycleView>;
  readonly listReworkCycles: (params?: ListReworkCyclesParams) => Promise<ReworkCycleListView>;
  readonly getReworkCycle: (id: string) => Promise<ReworkCycleView>;
  readonly transitionReworkCycle: (params: TransitionReworkParams) => Promise<ReworkCycleView>;
  readonly dispatchPrompt: (params: DispatchPromptParams) => Promise<WorkflowRunView>;
  readonly listWorkflowRuns: (params?: ListWorkflowRunsParams) => Promise<WorkflowRunListView>;
  readonly listExecutionLog: (params: ListExecutionLogParams) => Promise<ExecutionLogListView>;
  readonly adoptBuiltinJob: (params: AdoptBuiltinJobParams) => Promise<BuiltinJobAdoptResultView>;
  readonly listBuiltinJobs: () => Promise<BuiltinJobListView>;
  readonly listBuiltinWorkflows: () => Promise<BuiltinWorkflowListView>;
  readonly adoptBuiltinWorkflow: (
    params: AdoptBuiltinWorkflowParams,
  ) => Promise<BuiltinWorkflowAdoptResultView>;
  readonly removeTeamMember: (params: RemoveTeamMemberParams) => Promise<TeamMemberRemovedView>;
  readonly createExecutionPlan: (
    params: CreateExecutionPlanParams,
  ) => Promise<ExecutionPlanView>;
  readonly validatePlan: (id: string) => Promise<ValidationResultView>;
  readonly createExecutionRun: (params: CreateExecutionRunParams) => Promise<WorkflowRunView>;
  readonly cancelWorkflowRun: (params: CancelWorkflowRunParams) => Promise<OperationResultView>;
}

/** Wire args of `workflowRun.cancel` (`$defs/WorkflowRunCancelRequest` + V2.0 optional elapsed_ms). */
export interface CancelWorkflowRunParams {
  readonly workflowRunId: string;
  readonly reason: string;
  readonly idempotencyKey: string;
  readonly elapsedMs?: number;
}

/** Wire args of the frozen `ExecutionRunCreate` contract (V2.0 submit gate). */
export interface CreateExecutionRunParams {
  readonly planId: string;
  readonly expectedRevision: number;
  readonly idempotencyKey: string;
}

/** V2.0 additive fields on the declared `ExecutionPlanCreate` contract. */
export interface CreateExecutionPlanParams {
  readonly workItemId: string;
  readonly workItemRevisionId: string;
  readonly workflowVersionId: string;
  readonly teamVersionId: string;
  readonly executorMappings: readonly unknown[];
  readonly idempotencyKey: string;
  readonly rawInput?: string;
  readonly title?: string;
  readonly acceptance?: readonly string[];
  readonly flowKey?: string;
  readonly confidence?: string;
  readonly crewMapping?: Readonly<Record<string, string>>;
  readonly toolReasons?: Readonly<Record<string, string>>;
  readonly draftJson?: string;
}

export interface ExecutionPlanView {
  readonly executionPlanId: string;
  readonly workItemRevisionId: string;
  readonly workflowVersionId: string;
  readonly teamVersionId: string;
  readonly state: string;
  readonly snapshotHash?: string | undefined;
  readonly confidence?: string | undefined;
  readonly flowKey?: string | undefined;
  readonly title?: string | undefined;
  readonly acceptance?: readonly string[] | undefined;
  readonly draftJson?: string | undefined;
}

export interface LaunchCheckView {
  readonly k: string;
  readonly name: string;
  readonly ok: boolean;
  readonly detail: string;
}

function requireIdempotencyKey(idempotencyKey: string): string {
  if (idempotencyKey.trim().length === 0) {
    throw new IpcContractError("idempotency_key must not be empty");
  }
  return idempotencyKey;
}

export function createIpcClient(invoke: InvokeFn): IpcClient {
  async function call(command: AllowedCommand, args: Record<string, unknown>): Promise<unknown> {
    if (!ALLOWED_COMMANDS.includes(command)) {
      throw new IpcContractError(`command is not declared in contracts/commands.yaml: ${command}`);
    }
    return await invoke(command, args);
  }

  return {
    getStatus: async () => asSystemStatus(await call("system.getStatus", {})),
    getVersion: async () => asVersionInfo(await call("system.getVersion", {})),
    shutdown: async (mode, idempotencyKey) => {
      if (!(SHUTDOWN_MODES as readonly string[]).includes(mode)) {
        throw new IpcContractError(`mode is not declared in ShutdownRequest: ${mode}`);
      }
      // Snake_case wire keys, matching the Rust command's rename_all="snake_case".
      return asOperationResult(
        await call("system.shutdown", {
          mode,
          idempotency_key: requireIdempotencyKey(idempotencyKey),
        }),
      );
    },
    checkContractBoundary: async () => {
      const correlationId = newCorrelationId();
      try {
        // The Rust system.getStatus error path rejects this out-of-contract
        // argument and logs the exact same correlation id to stdout.
        await call("system.getStatus", { [CONTRACT_PROBE_ARGUMENT]: correlationId });
      } catch (reason: unknown) {
        // Never re-stamp the id here: whatever Rust reported is the value the
        // desensitised stdout log carries, and that is what the UI must show.
        return toAppError(reason, correlationId);
      }
      throw Object.assign(
        new IpcContractError(`contract boundary probe unexpectedly succeeded: ${correlationId}`),
        { correlation_id: correlationId },
      );
    },
    getDbStatus: async () => asDbStatus(await call("db.getStatus", {})),
    migrateDb: async (failureInjection, idempotencyKey) => {
      if (!(DB_FAILURE_INJECTIONS as readonly string[]).includes(failureInjection)) {
        throw new IpcContractError(
          `failure_injection is not declared in DbMigrateRequest: ${failureInjection}`,
        );
      }
      return asDbMigrateResult(
        await call("db.migrate", {
          idempotency_key: requireIdempotencyKey(idempotencyKey),
          failure_injection: failureInjection,
        }),
      );
    },
    backupDb: async (idempotencyKey) =>
      asDbBackupResult(
        await call("db.backup", {
          idempotency_key: requireIdempotencyKey(idempotencyKey),
        }),
      ),
    restoreDb: async (params) => {
      if (params.confirm !== true) {
        throw new IpcContractError("db.restore requires confirm: true");
      }
      if (params.backupId.trim().length === 0) {
        throw new IpcContractError("db.restore requires backup_id");
      }
      if (params.expectedVersion.trim().length === 0) {
        throw new IpcContractError("db.restore requires expected_version");
      }
      return asDbRestoreResult(
        await call("db.restore", {
          idempotency_key: requireIdempotencyKey(params.idempotencyKey),
          backup_id: params.backupId,
          expected_version: params.expectedVersion,
          confirm: true,
        }),
      );
    },
    replayEvents: async (params) => {
      if (
        typeof params.afterCursor !== "number" ||
        !Number.isInteger(params.afterCursor) ||
        params.afterCursor < EVENT_REPLAY_MIN_CURSOR
      ) {
        throw new IpcContractError(
          `after_cursor must be an integer >= ${EVENT_REPLAY_MIN_CURSOR}`,
        );
      }
      if (
        typeof params.limit !== "number" ||
        !Number.isInteger(params.limit) ||
        params.limit < EVENT_REPLAY_MIN_LIMIT ||
        params.limit > EVENT_REPLAY_MAX_LIMIT
      ) {
        throw new IpcContractError(
          `limit must be an integer in ${EVENT_REPLAY_MIN_LIMIT}..=${EVENT_REPLAY_MAX_LIMIT}`,
        );
      }
      return asEventPage(
        await call("event.replay", {
          after_cursor: params.afterCursor,
          limit: params.limit,
        }),
      );
    },
    scanCli: async (params) => {
      if (!(SCAN_MODES as readonly string[]).includes(params.mode)) {
        throw new IpcContractError(`mode is not declared in CliScanRequest: ${params.mode}`);
      }
      if (params.idempotencyKey.trim().length === 0) {
        throw new IpcContractError("cli.scan requires a non-empty idempotency_key");
      }
      const includePaths = params.includePaths ?? [];
      if (includePaths.length > SCAN_MAX_EXTRA_ROOTS) {
        throw new IpcContractError(
          `include_paths accepts at most ${SCAN_MAX_EXTRA_ROOTS} roots`,
        );
      }
      if (includePaths.some((path) => typeof path !== "string" || path.trim().length === 0)) {
        throw new IpcContractError("include_paths must be an array of non-empty strings");
      }
      return asCliScanResult(
        await call("cli.scan", {
          mode: params.mode,
          idempotency_key: params.idempotencyKey,
          ...(includePaths.length > 0 ? { include_paths: [...includePaths] } : {}),
        }),
      );
    },
    listCli: async (params = {}) => {
      if (params.healthState !== undefined) {
        if (!(CLI_HEALTH_STATES as readonly string[]).includes(params.healthState)) {
          throw new IpcContractError(
            `health_state is not one of ${CLI_HEALTH_STATES.join(" | ")}`,
          );
        }
      }
      if (params.enabledOnly !== undefined && typeof params.enabledOnly !== "boolean") {
        throw new IpcContractError("enabled_only must be a boolean");
      }
      return asCliListResult(
        await call("cli.list", {
          ...(params.healthState !== undefined ? { health_state: params.healthState } : {}),
          ...(params.enabledOnly !== undefined ? { enabled_only: params.enabledOnly } : {}),
        }),
      );
    },
    listAgentClients: async (params = {}) => {
      if (params.resourceKind !== undefined) {
        if (!(RESOURCE_KINDS as readonly string[]).includes(params.resourceKind)) {
          throw new IpcContractError(
            `resource_kind is not one of ${RESOURCE_KINDS.join(" | ")}`,
          );
        }
      }
      if (params.adapterState !== undefined) {
        if (!(ADAPTER_STATES as readonly string[]).includes(params.adapterState)) {
          throw new IpcContractError(
            `adapter_state is not one of ${ADAPTER_STATES.join(" | ")}`,
          );
        }
      }
      if (params.includeMissing !== undefined && typeof params.includeMissing !== "boolean") {
        throw new IpcContractError("include_missing must be a boolean");
      }
      if (
        params.limit !== undefined &&
        (typeof params.limit !== "number" ||
          !Number.isInteger(params.limit) ||
          params.limit < 1 ||
          params.limit > AGENT_CLIENT_LIST_MAX_LIMIT)
      ) {
        throw new IpcContractError(
          `limit must be an integer in 1..=${AGENT_CLIENT_LIST_MAX_LIMIT}`,
        );
      }
      return asAgentClientListResult(
        await call("agentClient.list", {
          ...(params.resourceKind !== undefined ? { resource_kind: params.resourceKind } : {}),
          ...(params.adapterState !== undefined ? { adapter_state: params.adapterState } : {}),
          ...(params.includeMissing !== undefined
            ? { include_missing: params.includeMissing }
            : {}),
          ...(params.limit !== undefined ? { limit: params.limit } : {}),
        }),
      );
    },
    createWorkItem: async (params) => {
      if (!(WORK_ITEM_PRIORITIES as readonly string[]).includes(params.priority)) {
        throw new IpcContractError(
          `priority is not one of ${WORK_ITEM_PRIORITIES.join(" | ")}: ${params.priority}`,
        );
      }
      if (params.title.trim().length === 0) {
        throw new IpcContractError("workItem.create requires a non-empty title");
      }
      if (params.idempotencyKey.trim().length === 0) {
        throw new IpcContractError("workItem.create requires a non-empty idempotency_key");
      }
      return asWorkItem(
        await call("workItem.create", {
          project_id: params.projectId,
          title: params.title,
          description: params.description,
          priority: params.priority,
          idempotency_key: params.idempotencyKey,
          ...(params.repositoryId !== undefined ? { repository_id: params.repositoryId } : {}),
        }),
      );
    },
    listWorkItems: async (params = {}) => {
      if (
        params.pageSize !== undefined &&
        (!Number.isInteger(params.pageSize) || params.pageSize < 1 || params.pageSize > 500)
      ) {
        throw new IpcContractError("page_size must be an integer in 1..=500");
      }
      if (
        params.cursor !== undefined &&
        params.cursor !== null &&
        typeof params.cursor !== "string"
      ) {
        throw new IpcContractError("cursor must be a string or null");
      }
      return asWorkItemList(
        await call("workItem.list", {
          ...(params.pageSize !== undefined ? { page_size: params.pageSize } : {}),
          ...(params.cursor !== undefined ? { cursor: params.cursor } : {}),
        }),
      );
    },
    setWorkItemStatus: async (params) => {
      if (params.workItemId.trim().length === 0) {
        throw new IpcContractError("workItem.setStatus requires a work_item_id");
      }
      if (!(WORK_ITEM_BOARD_TARGETS as readonly string[]).includes(params.status)) {
        throw new IpcContractError(
          `status is not one of ${WORK_ITEM_BOARD_TARGETS.join(" | ")}: ${String(params.status)}`,
        );
      }
      if (params.idempotencyKey.trim().length === 0) {
        throw new IpcContractError("workItem.setStatus requires a non-empty idempotency_key");
      }
      return asWorkItem(
        await call("workItem.setStatus", {
          work_item_id: params.workItemId,
          status: params.status,
          idempotency_key: params.idempotencyKey,
        }),
      );
    },
    createRole: async (params) => {
      if (params.name.trim().length === 0) {
        throw new IpcContractError("role.create requires a non-empty name");
      }
      if (params.responsibility.trim().length === 0) {
        throw new IpcContractError("role.create requires a non-empty responsibility");
      }
      return asAsset(
        await call("role.create", {
          name: params.name,
          responsibility: params.responsibility,
          idempotency_key: requireIdempotencyKey(params.idempotencyKey),
          ...(params.description !== undefined ? { description: params.description } : {}),
          ...(params.skills !== undefined ? { skills: [...params.skills] } : {}),
          ...(params.inputSchema !== undefined ? { input_schema: params.inputSchema } : {}),
          ...(params.outputSchema !== undefined ? { output_schema: params.outputSchema } : {}),
          ...(params.acceptanceRules !== undefined
            ? { acceptance_rules: [...params.acceptanceRules] }
            : {}),
        }),
      );
    },
    listRoles: async (params = {}) => {
      if (
        params.pageSize !== undefined &&
        (!Number.isInteger(params.pageSize) || params.pageSize < 1 || params.pageSize > 500)
      ) {
        throw new IpcContractError("page_size must be an integer in 1..=500");
      }
      return asAssetList(
        await call("role.list", {
          ...(params.pageSize !== undefined ? { page_size: params.pageSize } : {}),
          ...(params.cursor !== undefined ? { cursor: params.cursor } : {}),
        }),
      );
    },
    getRole: async (id) => {
      if (id.trim().length === 0) throw new IpcContractError("role.get requires an id");
      return asAsset(await call("role.get", { id }));
    },
    publishRole: async (params) => {
      if (params.assetId.trim().length === 0 || params.draftVersionId.trim().length === 0) {
        throw new IpcContractError("role.publish requires asset_id and draft_version_id");
      }
      return asAsset(
        await call("role.publish", {
          asset_id: params.assetId,
          draft_version_id: params.draftVersionId,
          idempotency_key: requireIdempotencyKey(params.idempotencyKey),
        }),
      );
    },
    updateRoleDraft: async (params) => {
      if (params.roleId.trim().length === 0) {
        throw new IpcContractError("role.updateDraft requires a non-empty role_id");
      }
      if (!Number.isInteger(params.expectedVersion) || params.expectedVersion < 1) {
        throw new IpcContractError("role.updateDraft requires expected_version >= 1");
      }
      const draft = params.draft;
      if (draft !== undefined) {
        if (draft.name !== undefined && draft.name.trim().length === 0) {
          throw new IpcContractError("role.updateDraft draft.name must not be empty");
        }
        if (draft.responsibility !== undefined && draft.responsibility.trim().length === 0) {
          throw new IpcContractError("role.updateDraft draft.responsibility must not be empty");
        }
      }
      return asAsset(
        await call("role.updateDraft", {
          role_id: params.roleId,
          expected_version: params.expectedVersion,
          ...(draft !== undefined
            ? {
                draft: {
                  ...(draft.name !== undefined ? { name: draft.name } : {}),
                  ...(draft.responsibility !== undefined
                    ? { responsibility: draft.responsibility }
                    : {}),
                  ...(draft.description !== undefined ? { description: draft.description } : {}),
                  ...(draft.skills !== undefined ? { skills: [...draft.skills] } : {}),
                  ...(draft.inputSchema !== undefined ? { input_schema: draft.inputSchema } : {}),
                  ...(draft.outputSchema !== undefined ? { output_schema: draft.outputSchema } : {}),
                  ...(draft.acceptanceRules !== undefined
                    ? { acceptance_rules: [...draft.acceptanceRules] }
                    : {}),
                },
              }
            : {}),
          idempotency_key: requireIdempotencyKey(params.idempotencyKey),
        }),
      );
    },
    createTeam: async (params) => {
      if (params.name.trim().length === 0) {
        throw new IpcContractError("team.create requires a non-empty name");
      }
      if (params.members.some((member) => member.employeeId.trim().length === 0)) {
        throw new IpcContractError("team.create members require a non-empty employee_id");
      }
      return asAsset(
        await call("team.create", {
          name: params.name,
          members: params.members.map((member) => ({
            employee_id: member.employeeId,
            ...(member.priority !== undefined ? { priority: member.priority } : {}),
            ...(member.isBackup !== undefined ? { is_backup: member.isBackup } : {}),
          })),
          idempotency_key: requireIdempotencyKey(params.idempotencyKey),
          ...(params.description !== undefined ? { description: params.description } : {}),
        }),
      );
    },
    listTeams: async (params = {}) => {
      if (
        params.pageSize !== undefined &&
        (!Number.isInteger(params.pageSize) || params.pageSize < 1 || params.pageSize > 500)
      ) {
        throw new IpcContractError("page_size must be an integer in 1..=500");
      }
      return asAssetList(
        await call("team.list", {
          ...(params.pageSize !== undefined ? { page_size: params.pageSize } : {}),
          ...(params.cursor !== undefined ? { cursor: params.cursor } : {}),
        }),
      );
    },
    getTeam: async (id) => {
      if (id.trim().length === 0) throw new IpcContractError("team.get requires an id");
      return asAsset(await call("team.get", { id }));
    },
    publishTeam: async (params) => {
      if (params.assetId.trim().length === 0 || params.draftVersionId.trim().length === 0) {
        throw new IpcContractError("team.publish requires asset_id and draft_version_id");
      }
      return asAsset(
        await call("team.publish", {
          asset_id: params.assetId,
          draft_version_id: params.draftVersionId,
          idempotency_key: requireIdempotencyKey(params.idempotencyKey),
        }),
      );
    },
    createEmployee: async (params) => {
      if (params.displayName.trim().length === 0) {
        throw new IpcContractError("employee.create requires a non-empty display_name");
      }
      return asEmployee(
        await call("employee.create", {
          display_name: params.displayName,
          idempotency_key: requireIdempotencyKey(params.idempotencyKey),
          ...(params.description !== undefined ? { description: params.description } : {}),
          ...(params.skillTags !== undefined ? { skill_tags: [...params.skillTags] } : {}),
          ...(params.roleIds !== undefined ? { role_ids: [...params.roleIds] } : {}),
        }),
      );
    },
    listEmployees: async (params = {}) => {
      if (
        params.pageSize !== undefined &&
        (!Number.isInteger(params.pageSize) || params.pageSize < 1 || params.pageSize > 500)
      ) {
        throw new IpcContractError("page_size must be an integer in 1..=500");
      }
      return asEmployeeList(
        await call("employee.list", {
          ...(params.pageSize !== undefined ? { page_size: params.pageSize } : {}),
          ...(params.cursor !== undefined ? { cursor: params.cursor } : {}),
        }),
      );
    },
    getEmployee: async (id) => {
      if (id.trim().length === 0) throw new IpcContractError("employee.get requires an id");
      return asEmployee(await call("employee.get", { id }));
    },
    disableEmployee: async (params) => {
      if (params.id.trim().length === 0) {
        throw new IpcContractError("employee.disable requires an id");
      }
      return asOperationResult(
        await call("employee.disable", {
          id: params.id,
          idempotency_key: requireIdempotencyKey(params.idempotencyKey),
        }),
      );
    },
    createWorkflow: async (params) => {
      if (params.name.trim().length === 0) {
        throw new IpcContractError("workflow.create requires a non-empty name");
      }
      if (params.nodes.length === 0) {
        throw new IpcContractError("workflow.create requires at least one node");
      }
      return asAsset(
        await call("workflow.create", {
          name: params.name,
          nodes: params.nodes.map((node) => ({
            node_key: node.nodeKey,
            title: node.title,
            node_type: node.nodeType,
            ...(node.instructionTemplate !== undefined
              ? { instruction_template: node.instructionTemplate }
              : {}),
          })),
          edges: params.edges.map((edge) => ({
            from_node_key: edge.fromNodeKey,
            to_node_key: edge.toNodeKey,
          })),
          idempotency_key: requireIdempotencyKey(params.idempotencyKey),
          ...(params.description !== undefined ? { description: params.description } : {}),
        }),
      );
    },
    listWorkflows: async (params = {}) => {
      if (
        params.pageSize !== undefined &&
        (!Number.isInteger(params.pageSize) || params.pageSize < 1 || params.pageSize > 500)
      ) {
        throw new IpcContractError("page_size must be an integer in 1..=500");
      }
      return asAssetList(
        await call("workflow.list", {
          ...(params.pageSize !== undefined ? { page_size: params.pageSize } : {}),
          ...(params.cursor !== undefined ? { cursor: params.cursor } : {}),
        }),
      );
    },
    getWorkflow: async (id) => {
      if (id.trim().length === 0) throw new IpcContractError("workflow.get requires an id");
      return asAsset(await call("workflow.get", { id }));
    },
    publishWorkflow: async (params) => {
      if (params.assetId.trim().length === 0 || params.draftVersionId.trim().length === 0) {
        throw new IpcContractError("workflow.publish requires asset_id and draft_version_id");
      }
      return asAsset(
        await call("workflow.publish", {
          asset_id: params.assetId,
          draft_version_id: params.draftVersionId,
          idempotency_key: requireIdempotencyKey(params.idempotencyKey),
        }),
      );
    },
    validateWorkflow: async (id) => {
      if (id.trim().length === 0) throw new IpcContractError("workflow.validate requires an id");
      return asValidationResult(await call("workflow.validate", { id }));
    },
    createIteration: async (params) => {
      if (params.workItemId.trim().length === 0 || params.workItemRevisionId.trim().length === 0) {
        throw new IpcContractError("iteration.create requires work_item_id and work_item_revision_id");
      }
      if (params.name.trim().length === 0 || params.goal.trim().length === 0) {
        throw new IpcContractError("iteration.create requires a name and goal");
      }
      if (params.exitCriteria.length === 0 || params.exitCriteria.some((entry) => entry.trim().length === 0)) {
        throw new IpcContractError("iteration.create requires at least one exit criterion");
      }
      return asIteration(
        await call("iteration.create", {
          work_item_id: params.workItemId,
          work_item_revision_id: params.workItemRevisionId,
          name: params.name,
          goal: params.goal,
          exit_criteria: [...params.exitCriteria],
          ...(params.scope !== undefined ? { scope: [...params.scope] } : {}),
          idempotency_key: requireIdempotencyKey(params.idempotencyKey),
        }),
      );
    },
    listIterations: async (params = {}) => {
      if (
        params.pageSize !== undefined &&
        (!Number.isInteger(params.pageSize) || params.pageSize < 1 || params.pageSize > 500)
      ) {
        throw new IpcContractError("page_size must be an integer in 1..=500");
      }
      return asIterationList(
        await call("iteration.list", {
          ...(params.pageSize !== undefined ? { page_size: params.pageSize } : {}),
        }),
      );
    },
    getIteration: async (id) => {
      if (id.trim().length === 0) throw new IpcContractError("iteration.get requires an id");
      return asIteration(await call("iteration.get", { id }));
    },
    transitionIteration: async (params) => {
      if (params.id.trim().length === 0 || params.targetState.trim().length === 0) {
        throw new IpcContractError("iteration.transition requires id and target_state");
      }
      if (!Number.isInteger(params.expectedVersion) || params.expectedVersion < 1) {
        throw new IpcContractError("expected_version must be a positive integer");
      }
      return asIteration(
        await call("iteration.transition", {
          id: params.id,
          target_state: params.targetState,
          expected_version: params.expectedVersion,
          ...(params.reason !== undefined ? { reason: params.reason } : {}),
          idempotency_key: requireIdempotencyKey(params.idempotencyKey),
        }),
      );
    },
    createTaskBatch: async (params) => {
      if (params.workItemId.trim().length === 0 || params.iterationId.trim().length === 0) {
        throw new IpcContractError("developmentTask.createBatch requires work_item_id and iteration_id");
      }
      if (params.tasks.length === 0) {
        throw new IpcContractError("developmentTask.createBatch requires at least one task");
      }
      return asDevelopmentTaskBatchResult(
        await call("developmentTask.createBatch", {
          work_item_id: params.workItemId,
          iteration_id: params.iterationId,
          tasks: params.tasks.map((task) => {
            if (task.taskKey.trim().length === 0 || task.title.trim().length === 0) {
              throw new IpcContractError("each task requires task_key and title");
            }
            if (task.iterationId !== params.iterationId) {
              throw new IpcContractError("each task iteration_id must match the batch iteration_id");
            }
            if (task.acceptanceCriteria.length === 0) {
              throw new IpcContractError("each task requires at least one acceptance criterion");
            }
            if (
              task.estimatePoints !== undefined &&
              task.estimatePoints !== null &&
              (!Number.isInteger(task.estimatePoints) ||
                task.estimatePoints < 1 ||
                task.estimatePoints > 21)
            ) {
              throw new IpcContractError("estimate_points must be an integer in 1..=21");
            }
            return {
              task_key: task.taskKey,
              title: task.title,
              iteration_id: task.iterationId,
              acceptance_criteria: [...task.acceptanceCriteria],
              ...(task.description !== undefined ? { description: task.description } : {}),
              ...(task.scope !== undefined ? { scope: [...task.scope] } : {}),
              ...(task.nonGoals !== undefined ? { non_goals: [...task.nonGoals] } : {}),
              ...(task.dependencyTaskKeys !== undefined
                ? { dependency_task_keys: [...task.dependencyTaskKeys] }
                : {}),
              ...(task.requiredRoleVersionId !== undefined
                ? { required_role_version_id: task.requiredRoleVersionId }
                : {}),
              ...(task.estimatePoints !== undefined ? { estimate_points: task.estimatePoints } : {}),
            };
          }),
          idempotency_key: requireIdempotencyKey(params.idempotencyKey),
        }),
      );
    },
    listDevelopmentTasks: async (params = {}) => {
      return asDevelopmentTaskList(
        await call("developmentTask.list", {
          ...(params.workItemId !== undefined ? { work_item_id: params.workItemId } : {}),
          ...(params.iterationId !== undefined ? { iteration_id: params.iterationId } : {}),
          ...(params.state !== undefined ? { state: params.state } : {}),
          ...(params.assigneeId !== undefined ? { assignee_id: params.assigneeId } : {}),
        }),
      );
    },
    getDevelopmentTask: async (id) => {
      if (id.trim().length === 0) throw new IpcContractError("developmentTask.get requires an id");
      return asDevelopmentTaskDetail(await call("developmentTask.get", { id }));
    },
    claimTask: async (params) => {
      if (params.developmentTaskId.trim().length === 0 || params.employeeId.trim().length === 0) {
        throw new IpcContractError("developmentTask.claim requires development_task_id and employee_id");
      }
      if (
        params.ttlSeconds !== undefined &&
        (!Number.isInteger(params.ttlSeconds) || params.ttlSeconds < 1 || params.ttlSeconds > 86400)
      ) {
        throw new IpcContractError("ttl_seconds must be an integer in 1..=86400");
      }
      return asClaim(
        await call("developmentTask.claim", {
          development_task_id: params.developmentTaskId,
          employee_id: params.employeeId,
          ...(params.teamMemberId !== undefined ? { team_member_id: params.teamMemberId } : {}),
          ...(params.ttlSeconds !== undefined ? { ttl_seconds: params.ttlSeconds } : {}),
          idempotency_key: requireIdempotencyKey(params.idempotencyKey),
        }),
      );
    },
    transitionTask: async (params) => {
      if (params.id.trim().length === 0 || params.targetState.trim().length === 0) {
        throw new IpcContractError("developmentTask.transition requires id and target_state");
      }
      if (!Number.isInteger(params.expectedVersion) || params.expectedVersion < 1) {
        throw new IpcContractError("expected_version must be a positive integer");
      }
      return asDevelopmentTask(
        await call("developmentTask.transition", {
          id: params.id,
          target_state: params.targetState,
          expected_version: params.expectedVersion,
          ...(params.reason !== undefined ? { reason: params.reason } : {}),
          idempotency_key: requireIdempotencyKey(params.idempotencyKey),
        }),
      );
    },
    releaseClaim: async (params) => {
      if (params.id.trim().length === 0) {
        throw new IpcContractError("developmentTask.releaseClaim requires an id");
      }
      return asOperationResult(
        await call("developmentTask.releaseClaim", {
          id: params.id,
          idempotency_key: requireIdempotencyKey(params.idempotencyKey),
        }),
      );
    },
    createRepository: async (params) => {
      if (params.projectId.trim().length === 0 || params.canonicalRoot.trim().length === 0) {
        throw new IpcContractError("repository.add requires project_id and canonical_root");
      }
      return asRepository(
        await call("repository.add", {
          project_id: params.projectId,
          canonical_root: params.canonicalRoot,
          ...(params.name !== undefined ? { name: params.name } : {}),
          ...(params.remoteUrl !== undefined ? { remote_url: params.remoteUrl } : {}),
          ...(params.defaultBranch !== undefined ? { default_branch: params.defaultBranch } : {}),
          idempotency_key: requireIdempotencyKey(params.idempotencyKey),
        }),
      );
    },
    listRepositories: async (params = {}) => {
      if (
        params.pageSize !== undefined &&
        (!Number.isInteger(params.pageSize) || params.pageSize < 1 || params.pageSize > 500)
      ) {
        throw new IpcContractError("page_size must be an integer in 1..=500");
      }
      return asRepositoryList(
        await call("repository.list", {
          ...(params.projectId !== undefined ? { project_id: params.projectId } : {}),
          ...(params.pageSize !== undefined ? { page_size: params.pageSize } : {}),
        }),
      );
    },
    getRepository: async (id) => {
      if (id.trim().length === 0) throw new IpcContractError("repository.get requires an id");
      return asRepository(await call("repository.get", { id }));
    },
    createWorkspace: async (params) => {
      if (
        params.nodeTaskId.trim().length === 0 ||
        params.repositoryId.trim().length === 0 ||
        params.baseCommit.trim().length === 0
      ) {
        throw new IpcContractError("workspace.create requires node_task_id, repository_id and base_commit");
      }
      return asWorkspace(
        await call("workspace.create", {
          node_task_id: params.nodeTaskId,
          repository_id: params.repositoryId,
          base_commit: params.baseCommit,
          ...(params.workspaceType !== undefined ? { workspace_type: params.workspaceType } : {}),
          idempotency_key: requireIdempotencyKey(params.idempotencyKey),
        }),
      );
    },
    listWorkspaces: async (params = {}) => {
      if (
        params.pageSize !== undefined &&
        (!Number.isInteger(params.pageSize) || params.pageSize < 1 || params.pageSize > 500)
      ) {
        throw new IpcContractError("page_size must be an integer in 1..=500");
      }
      return asWorkspaceList(
        await call("workspace.list", {
          ...(params.projectId !== undefined ? { project_id: params.projectId } : {}),
          ...(params.nodeTaskId !== undefined ? { node_task_id: params.nodeTaskId } : {}),
          ...(params.state !== undefined ? { state: params.state } : {}),
          ...(params.pageSize !== undefined ? { page_size: params.pageSize } : {}),
        }),
      );
    },
    getWorkspace: async (id) => {
      if (id.trim().length === 0) throw new IpcContractError("workspace.get requires an id");
      return asWorkspace(await call("workspace.get", { id }));
    },
    captureWorkspace: async (params) => {
      if (params.workspaceId.trim().length === 0) {
        throw new IpcContractError("workspace.capture requires a workspace_id");
      }
      return asWorkspaceStatus(
        await call("workspace.capture", {
          workspace_id: params.workspaceId,
          idempotency_key: requireIdempotencyKey(params.idempotencyKey),
        }),
      );
    },
    removeWorkspace: async (params) => {
      if (params.workspaceId.trim().length === 0) {
        throw new IpcContractError("workspace.remove requires a workspace_id");
      }
      if (params.confirmNoActiveAttempt !== true) {
        throw new IpcContractError("workspace.remove requires confirm_no_active_attempt=true");
      }
      return asOperationResult(
        await call("workspace.remove", {
          workspace_id: params.workspaceId,
          confirm_no_active_attempt: true,
          idempotency_key: requireIdempotencyKey(params.idempotencyKey),
        }),
      );
    },
    registerArtifact: async (params) => {
      if (
        params.projectId.trim().length === 0 ||
        params.artifactType.trim().length === 0 ||
        params.name.trim().length === 0 ||
        params.uri.trim().length === 0
      ) {
        throw new IpcContractError(
          "artifact.register requires project_id, artifact_type, name and uri",
        );
      }
      if (!/^[a-fA-F0-9]{64}$/.test(params.contentHash)) {
        throw new IpcContractError("content_hash must be 64 hexadecimal characters");
      }
      if (
        params.sizeBytes !== undefined &&
        (!Number.isInteger(params.sizeBytes) || params.sizeBytes < 0)
      ) {
        throw new IpcContractError("size_bytes must be an integer >= 0");
      }
      return asArtifact(
        await call("artifact.register", {
          project_id: params.projectId,
          artifact_type: params.artifactType,
          name: params.name,
          uri: params.uri,
          content_hash: params.contentHash,
          ...(params.relativePath !== undefined ? { relative_path: params.relativePath } : {}),
          ...(params.sizeBytes !== undefined ? { size_bytes: params.sizeBytes } : {}),
          ...(params.mediaType !== undefined ? { media_type: params.mediaType } : {}),
          ...(params.metadata !== undefined ? { metadata: params.metadata } : {}),
          idempotency_key: requireIdempotencyKey(params.idempotencyKey),
        }),
      );
    },
    listArtifacts: async (params = {}) => {
      return asArtifactList(
        await call("artifact.list", {
          ...(params.workItemId !== undefined ? { work_item_id: params.workItemId } : {}),
          ...(params.nodeTaskId !== undefined ? { node_task_id: params.nodeTaskId } : {}),
          ...(params.artifactType !== undefined ? { artifact_type: params.artifactType } : {}),
        }),
      );
    },
    getArtifact: async (id) => {
      if (id.trim().length === 0) throw new IpcContractError("artifact.get requires an id");
      return asArtifact(await call("artifact.get", { id }));
    },
    openArtifact: async (params) => {
      if (params.artifactId.trim().length === 0) {
        throw new IpcContractError("artifact.open requires an artifact_id");
      }
      return asOperationResult(
        await call("artifact.open", {
          artifact_id: params.artifactId,
          ...(params.idempotencyKey !== undefined
            ? { idempotency_key: params.idempotencyKey }
            : {}),
        }),
      );
    },
    listHandoffs: async (params = {}) => {
      if (
        params.pageSize !== undefined &&
        (!Number.isInteger(params.pageSize) || params.pageSize < 1 || params.pageSize > 500)
      ) {
        throw new IpcContractError("page_size must be an integer in 1..=500");
      }
      return asHandoffList(
        await call("handoff.list", {
          ...(params.pageSize !== undefined ? { page_size: params.pageSize } : {}),
          ...(params.cursor !== undefined ? { cursor: params.cursor } : {}),
          ...(params.projectId !== undefined ? { project_id: params.projectId } : {}),
          ...(params.workItemId !== undefined ? { work_item_id: params.workItemId } : {}),
          ...(params.workflowRunId !== undefined
            ? { workflow_run_id: params.workflowRunId }
            : {}),
          ...(params.nodeTaskId !== undefined ? { node_task_id: params.nodeTaskId } : {}),
          ...(params.employeeId !== undefined ? { employee_id: params.employeeId } : {}),
          ...(params.state !== undefined ? { state: params.state } : {}),
          ...(params.scopeType !== undefined ? { scope_type: params.scopeType } : {}),
          ...(params.fromUtc !== undefined ? { from_utc: params.fromUtc } : {}),
          ...(params.toUtc !== undefined ? { to_utc: params.toUtc } : {}),
        }),
      );
    },
    getHandoff: async (id) => {
      if (id.trim().length === 0) throw new IpcContractError("handoff.get requires an id");
      return asHandoff(await call("handoff.get", { id }));
    },
    acceptHandoff: async (params) => {
      if (params.handoffId.trim().length === 0) {
        throw new IpcContractError("handoff.accept requires a handoff_id");
      }
      return asHandoff(
        await call("handoff.accept", {
          handoff_id: params.handoffId,
          idempotency_key: requireIdempotencyKey(params.idempotencyKey),
        }),
      );
    },
    consumeHandoff: async (params) => {
      if (params.handoffId.trim().length === 0) {
        throw new IpcContractError("handoff.consume requires a handoff_id");
      }
      return asHandoff(
        await call("handoff.consume", {
          handoff_id: params.handoffId,
          idempotency_key: requireIdempotencyKey(params.idempotencyKey),
        }),
      );
    },
    createDefect: async (params) => {
      if (
        params.qaNodeTaskId.trim().length === 0 ||
        params.title.trim().length === 0 ||
        params.description.trim().length === 0 ||
        params.testCommitHash.trim().length === 0
      ) {
        throw new IpcContractError(
          "defect.create requires qa_node_task_id, title, description and test_commit_hash",
        );
      }
      if (!(DEFECT_SEVERITIES as readonly string[]).includes(params.severity)) {
        throw new IpcContractError(`severity is not declared: ${String(params.severity)}`);
      }
      return asDefect(
        await call("defect.create", {
          qa_node_task_id: params.qaNodeTaskId,
          ...(params.qaAttemptId !== undefined ? { qa_attempt_id: params.qaAttemptId } : {}),
          ...(params.targetDevelopmentTaskId !== undefined
            ? { target_development_task_id: params.targetDevelopmentTaskId }
            : {}),
          title: params.title,
          description: params.description,
          severity: params.severity,
          test_commit_hash: params.testCommitHash,
          ...(params.reproductionSteps !== undefined
            ? { reproduction_steps: params.reproductionSteps }
            : {}),
          ...(params.evidenceArtifactIds !== undefined
            ? { evidence_artifact_ids: params.evidenceArtifactIds }
            : {}),
          idempotency_key: requireIdempotencyKey(params.idempotencyKey),
        }),
      );
    },
    listDefects: async (params = {}) => {
      if (
        params.status !== undefined &&
        !(DEFECT_STATUSES as readonly string[]).includes(params.status)
      ) {
        throw new IpcContractError(`status is not declared: ${String(params.status)}`);
      }
      if (
        params.severity !== undefined &&
        !(DEFECT_SEVERITIES as readonly string[]).includes(params.severity)
      ) {
        throw new IpcContractError(`severity is not declared: ${String(params.severity)}`);
      }
      return asDefectList(
        await call("defect.list", {
          ...(params.workItemId !== undefined ? { work_item_id: params.workItemId } : {}),
          ...(params.status !== undefined ? { status: params.status } : {}),
          ...(params.severity !== undefined ? { severity: params.severity } : {}),
        }),
      );
    },
    getDefect: async (id) => {
      if (id.trim().length === 0) throw new IpcContractError("defect.get requires an id");
      return asDefect(await call("defect.get", { id }));
    },
    triageDefect: async (params) => {
      if (
        params.defectId.trim().length === 0 ||
        params.targetDevelopmentTaskId.trim().length === 0
      ) {
        throw new IpcContractError(
          "defect.triage requires defect_id and target_development_task_id",
        );
      }
      return asDefect(
        await call("defect.triage", {
          defect_id: params.defectId,
          target_development_task_id: params.targetDevelopmentTaskId,
          idempotency_key: requireIdempotencyKey(params.idempotencyKey),
        }),
      );
    },
    createReworkCycle: async (params) => {
      if (
        params.defectId.trim().length === 0 ||
        params.developmentTaskId.trim().length === 0
      ) {
        throw new IpcContractError(
          "rework.createCycle requires defect_id and development_task_id",
        );
      }
      return asReworkCycle(
        await call("rework.createCycle", {
          defect_id: params.defectId,
          development_task_id: params.developmentTaskId,
          idempotency_key: requireIdempotencyKey(params.idempotencyKey),
        }),
      );
    },
    listReworkCycles: async (params = {}) => {
      if (
        params.pageSize !== undefined &&
        (!Number.isInteger(params.pageSize) || params.pageSize < 1 || params.pageSize > 500)
      ) {
        throw new IpcContractError("page_size must be an integer in 1..=500");
      }
      if (
        params.state !== undefined &&
        !(REWORK_STATES as readonly string[]).includes(params.state)
      ) {
        throw new IpcContractError(`state is not declared: ${String(params.state)}`);
      }
      return asReworkCycleList(
        await call("rework.list", {
          ...(params.pageSize !== undefined ? { page_size: params.pageSize } : {}),
          ...(params.cursor !== undefined ? { cursor: params.cursor } : {}),
          ...(params.projectId !== undefined ? { project_id: params.projectId } : {}),
          ...(params.workItemId !== undefined ? { work_item_id: params.workItemId } : {}),
          ...(params.workflowRunId !== undefined
            ? { workflow_run_id: params.workflowRunId }
            : {}),
          ...(params.nodeTaskId !== undefined ? { node_task_id: params.nodeTaskId } : {}),
          ...(params.employeeId !== undefined ? { employee_id: params.employeeId } : {}),
          ...(params.state !== undefined ? { state: params.state } : {}),
          ...(params.scopeType !== undefined ? { scope_type: params.scopeType } : {}),
          ...(params.fromUtc !== undefined ? { from_utc: params.fromUtc } : {}),
          ...(params.toUtc !== undefined ? { to_utc: params.toUtc } : {}),
        }),
      );
    },
    getReworkCycle: async (id) => {
      if (id.trim().length === 0) throw new IpcContractError("rework.get requires an id");
      return asReworkCycle(await call("rework.get", { id }));
    },
    transitionReworkCycle: async (params) => {
      if (params.reworkCycleId.trim().length === 0) {
        throw new IpcContractError("rework.transition requires a rework_cycle_id");
      }
      if (!(REWORK_STATES as readonly string[]).includes(params.targetState)) {
        throw new IpcContractError(`target_state is not declared: ${String(params.targetState)}`);
      }
      if (!Number.isInteger(params.expectedVersion) || params.expectedVersion < 1) {
        throw new IpcContractError("expected_version must be a positive integer");
      }
      return asReworkCycle(
        await call("rework.transition", {
          rework_cycle_id: params.reworkCycleId,
          target_state: params.targetState,
          expected_version: params.expectedVersion,
          ...(params.resolutionNote !== undefined
            ? { resolution_note: params.resolutionNote }
            : {}),
          idempotency_key: requireIdempotencyKey(params.idempotencyKey),
        }),
      );
    },
    dispatchPrompt: async (params) => {
      if (params.workItemId.trim().length === 0) {
        throw new IpcContractError("execution.dispatchPrompt requires a work_item_id");
      }
      if (params.cliId.trim().length === 0 || params.cliPath.trim().length === 0) {
        throw new IpcContractError("execution.dispatchPrompt requires a cli_id and cli_path");
      }
      if (params.prompt.trim().length === 0) {
        throw new IpcContractError("execution.dispatchPrompt requires a non-empty prompt");
      }
      if (params.timeoutMs !== undefined && (!Number.isInteger(params.timeoutMs) || params.timeoutMs < 1000 || params.timeoutMs > 600000)) {
        throw new IpcContractError("timeout_ms must be an integer in 1000..=600000");
      }
      if (
        params.mode !== undefined &&
        !(DISPATCH_MODES as readonly string[]).includes(params.mode)
      ) {
        throw new IpcContractError(`mode is not one of ${DISPATCH_MODES.join(" | ")}: ${String(params.mode)}`);
      }
      return asWorkflowRun(
        await call("execution.dispatchPrompt", {
          work_item_id: params.workItemId,
          cli_id: params.cliId,
          cli_path: params.cliPath,
          prompt: params.prompt,
          idempotency_key: requireIdempotencyKey(params.idempotencyKey),
          ...(params.cwd !== undefined ? { cwd: params.cwd } : {}),
          ...(params.timeoutMs !== undefined ? { timeout_ms: params.timeoutMs } : {}),
          ...(params.mode !== undefined ? { mode: params.mode } : {}),
        }),
      );
    },
    listWorkflowRuns: async (params = {}) => {
      if (
        params.pageSize !== undefined &&
        (!Number.isInteger(params.pageSize) || params.pageSize < 1 || params.pageSize > 500)
      ) {
        throw new IpcContractError("page_size must be an integer in 1..=500");
      }
      return asWorkflowRunList(
        await call("workflowRun.list", {
          ...(params.pageSize !== undefined ? { page_size: params.pageSize } : {}),
          ...(params.cursor !== undefined ? { cursor: params.cursor } : {}),
          ...(params.workItemId !== undefined ? { work_item_id: params.workItemId } : {}),
          ...(params.workflowRunId !== undefined ? { workflow_run_id: params.workflowRunId } : {}),
        }),
      );
    },
    listExecutionLog: async (params) => {
      if (params.streamId.trim().length === 0) {
        throw new IpcContractError("executionLog.list requires a stream_id");
      }
      if (
        params.afterSeq !== undefined &&
        (!Number.isInteger(params.afterSeq) || params.afterSeq < 0)
      ) {
        throw new IpcContractError("after_seq must be a non-negative integer");
      }
      if (
        params.limit !== undefined &&
        (!Number.isInteger(params.limit) || params.limit < 1 || params.limit > 500)
      ) {
        throw new IpcContractError("limit must be an integer in 1..=500");
      }
      return asExecutionLogList(
        await call("executionLog.list", {
          stream_id: params.streamId,
          ...(params.afterSeq !== undefined ? { after_seq: params.afterSeq } : {}),
          ...(params.limit !== undefined ? { limit: params.limit } : {}),
        }),
      );
    },
    adoptBuiltinJob: async (params) => {
      const jobKey = params.jobKey ?? "";
      const roleVersionId = params.roleVersionId ?? "";
      if (jobKey.trim().length === 0 && roleVersionId.trim().length === 0) {
        throw new IpcContractError("builtinJob.adopt requires job_key or role_version_id");
      }
      if (params.teamVersionId.trim().length === 0) {
        throw new IpcContractError("builtinJob.adopt requires a team_version_id");
      }
      return asBuiltinJobAdoptResult(
        await call("builtinJob.adopt", {
          ...(jobKey.trim().length > 0 ? { job_key: jobKey } : {}),
          ...(roleVersionId.trim().length > 0 ? { role_version_id: roleVersionId } : {}),
          team_version_id: params.teamVersionId,
          idempotency_key: requireIdempotencyKey(params.idempotencyKey),
        }),
      );
    },
    listBuiltinJobs: async () => {
      const raw = await call("builtinJob.list", {});
      return asBuiltinJobList(raw);
    },
    listBuiltinWorkflows: async () => {
      const raw = await call("builtinWorkflow.list", {});
      return asBuiltinWorkflowList(raw);
    },
    adoptBuiltinWorkflow: async (params) => {
      if (params.builtinKey.trim().length === 0) {
        throw new IpcContractError("builtinWorkflow.adopt requires builtin_key");
      }
      if (params.name.trim().length === 0) {
        throw new IpcContractError("builtinWorkflow.adopt requires a non-empty name");
      }
      return asBuiltinWorkflowAdoptResult(
        await call("builtinWorkflow.adopt", {
          builtin_key: params.builtinKey,
          name: params.name,
          idempotency_key: requireIdempotencyKey(params.idempotencyKey),
        }),
      );
    },
    bindWorkItemRevisions: async (params) => {
      if (
        params.workItemId.trim().length === 0 ||
        params.workflowVersionId.trim().length === 0 ||
        params.teamVersionId.trim().length === 0
      ) {
        throw new IpcContractError(
          "workItem.bindRevisions requires work_item_id, workflow_version_id and team_version_id",
        );
      }
      return asWorkItemBindingResult(
        await call("workItem.bindRevisions", {
          work_item_id: params.workItemId,
          workflow_version_id: params.workflowVersionId,
          team_version_id: params.teamVersionId,
          idempotency_key: requireIdempotencyKey(params.idempotencyKey),
        }),
      );
    },
    setWorkflowNodeRole: async (params) => {
      if (params.workflowVersionId.trim().length === 0 || params.nodeKey.trim().length === 0) {
        throw new IpcContractError("workflow.setNodeRole requires workflow_version_id and node_key");
      }
      return asWorkflowNodeRoleResult(
        await call("workflow.setNodeRole", {
          workflow_version_id: params.workflowVersionId,
          node_key: params.nodeKey,
          required_role_version_id: params.requiredRoleVersionId,
          idempotency_key: requireIdempotencyKey(params.idempotencyKey),
        }),
      );
    },
    registerCli: async (params) => {
      if (
        params.cliKind.trim().length === 0 ||
        params.displayName.trim().length === 0 ||
        params.executablePath.trim().length === 0
      ) {
        throw new IpcContractError(
          "cli.register requires cli_kind, display_name and executable_path",
        );
      }
      return asCliRegistrationResult(
        await call("cli.register", {
          cli_kind: params.cliKind,
          display_name: params.displayName,
          executable_path: params.executablePath,
          idempotency_key: requireIdempotencyKey(params.idempotencyKey),
        }),
      );
    },
    removeTeamMember: async (params) => {
      if (params.teamVersionId.trim().length === 0) {
        throw new IpcContractError("team.removeMember requires a team_version_id");
      }
      if (params.teamMemberId.trim().length === 0) {
        throw new IpcContractError("team.removeMember requires a team_member_id");
      }
      return asTeamMemberRemoved(
        await call("team.removeMember", {
          team_version_id: params.teamVersionId,
          team_member_id: params.teamMemberId,
          idempotency_key: requireIdempotencyKey(params.idempotencyKey),
        }),
      );
    },
    createExecutionPlan: async (params) => {
      const raw = await call("execution.createPlan", {
        work_item_id: params.workItemId,
        work_item_revision_id: params.workItemRevisionId,
        workflow_version_id: params.workflowVersionId,
        team_version_id: params.teamVersionId,
        executor_mappings: params.executorMappings,
        idempotency_key: requireIdempotencyKey(params.idempotencyKey),
        ...(params.rawInput !== undefined ? { raw_input: params.rawInput } : {}),
        ...(params.title !== undefined ? { title: params.title } : {}),
        ...(params.acceptance !== undefined ? { acceptance: params.acceptance } : {}),
        ...(params.flowKey !== undefined ? { flow_key: params.flowKey } : {}),
        ...(params.confidence !== undefined ? { confidence: params.confidence } : {}),
        ...(params.crewMapping !== undefined ? { crew_mapping: params.crewMapping } : {}),
        ...(params.toolReasons !== undefined ? { tool_reasons: params.toolReasons } : {}),
        ...(params.draftJson !== undefined ? { draft_json: params.draftJson } : {}),
      });
      if (!isRecord(raw)) throw new IpcContractError("execution.createPlan must return an object");
      const value = raw;
      return {
        executionPlanId: readString(value, "execution_plan_id"),
        workItemRevisionId: readString(value, "work_item_revision_id"),
        workflowVersionId: readString(value, "workflow_version_id"),
        teamVersionId: readString(value, "team_version_id"),
        state: readString(value, "state"),
        snapshotHash: readOptionalString(value, "snapshot_hash"),
        confidence: readOptionalString(value, "confidence"),
        flowKey: readOptionalString(value, "flow_key"),
        title: readOptionalString(value, "title"),
        acceptance: Array.isArray(value.acceptance)
          ? value.acceptance.filter((item): item is string => typeof item === "string")
          : undefined,
        draftJson: readOptionalString(value, "draft_json"),
      };
    },
    validatePlan: async (id) => {
      const raw = await call("execution.validatePlan", { id });
      if (!isRecord(raw)) throw new IpcContractError("execution.validatePlan must return an object");
      const value = raw;
      const checks = (Array.isArray(value.checks) ? value.checks : []).map((entry) => {
        if (!isRecord(entry)) throw new IpcContractError("execution.validatePlan.checks must contain objects");
        return {
          k: readString(entry, "k"),
          name: readString(entry, "name"),
          ok: readBoolean(entry, "ok"),
          detail: readString(entry, "detail"),
        };
      });
      return {
        valid: readBoolean(value, "valid"),
        ready: typeof value.ready === "boolean" ? value.ready : readBoolean(value, "valid"),
        errors: Array.isArray(value.errors) ? value.errors.filter(isRecord) : [],
        warnings: Array.isArray(value.warnings) ? value.warnings.filter(isRecord) : [],
        checks,
      };
    },
    createExecutionRun: async (params) => {
      if (params.planId.trim().length === 0) {
        throw new IpcContractError("execution.createRun requires a plan_id");
      }
      if (!Number.isInteger(params.expectedRevision) || params.expectedRevision < 1) {
        throw new IpcContractError("execution.createRun requires a positive integer expected_revision");
      }
      const raw = await call("execution.createRun", {
        plan_id: params.planId,
        expected_revision: params.expectedRevision,
        idempotency_key: requireIdempotencyKey(params.idempotencyKey),
      });
      return asWorkflowRun(raw);
    },
    cancelWorkflowRun: async (params) => {
      if (params.workflowRunId.trim().length === 0) {
        throw new IpcContractError("workflowRun.cancel requires a workflow_run_id");
      }
      if (params.reason.trim().length === 0) {
        throw new IpcContractError("workflowRun.cancel requires a non-empty reason");
      }
      if (
        params.elapsedMs !== undefined &&
        (!Number.isInteger(params.elapsedMs) || params.elapsedMs < 0)
      ) {
        throw new IpcContractError("workflowRun.cancel elapsed_ms must be a non-negative integer");
      }
      const raw = await call("workflowRun.cancel", {
        workflow_run_id: params.workflowRunId,
        reason: params.reason,
        idempotency_key: requireIdempotencyKey(params.idempotencyKey),
        ...(params.elapsedMs !== undefined ? { elapsed_ms: params.elapsedMs } : {}),
      });
      return asOperationResult(raw);
    },
  };
}
