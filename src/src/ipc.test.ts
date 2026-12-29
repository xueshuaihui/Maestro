import test from "node:test";
import assert from "node:assert/strict";

import {
  ADAPTER_STATES,
  AGENT_CLIENT_LIST_MAX_LIMIT,
  ALLOWED_COMMANDS,
  APPEND_OUTCOMES,
  CAUSATION_STAGES,
  CLI_HEALTH_STATES,
  CONTRACT_PROBE_ARGUMENT,
  DB_FAILURE_INJECTIONS,
  DB_STATES,
  DIAGNOSTIC_LOG_SCHEMA,
  EVENT_PAGE_SERVER_LIMIT,
  EVENT_REPLAY_MAX_LIMIT,
  IpcContractError,
  OUTBOX_PROJECTION_LIMIT,
  OUTBOX_STATES,
  RESOURCE_KINDS,
  SCAN_MAX_EXTRA_ROOTS,
  SCAN_MODES,
  SHUTDOWN_MODES,
  asAgentClientListResult,
  asAsset,
  asAssetList,
  asBuiltinJob,
  asBuiltinJobList,
  asBuiltinWorkflow,
  asBuiltinWorkflowList,
  asWorkflowEdge,
  asWorkflowNode,
  asEmployee,
  asEmployeeList,
  asCliListResult,
  asCliScanResult,
  asDbBackupResult,
  asDbMigrateResult,
  asDbRestoreResult,
  asDbStatus,
  asEventPage,
  asOperationResult,
  asValidationResult,
  asIteration,
  asIterationList,
  asDevelopmentTask,
  asDevelopmentTaskList,
  asDevelopmentTaskBatchResult,
  asClaim,
  asDevelopmentTaskDetail,
  asSystemStatus,
  asVersionInfo,
  asExecutionLogList,
  asWorkflowRun,
  asWorkflowRunList,
  asWorkItem,
  asWorkItemList,
  boardColumnForStatus,
  createIpcClient,
  executionLogError,
  filterExecutionLogs,
  filterWorkflowRuns,
  formatRunDuration,
  formatRunRound,
  formatRunState,
  isCausationId,
  isCorrelationId,
  latestAssistantOutput,
  latestExecutionFailure,
  newCorrelationId,
  newIdempotencyKey,
  redactDiagnosticText,
  runDurationMs,
  type InvokeFn,
} from "./shared/api/ipc.js";

const REAL_SHAPE = {
  daemon_state: "DISCONNECTED",
  db_state: "ERROR",
  active_runs: 0,
  correlation_id: "cid-20261207-0101",
  build: {
    app: "maestro-desktop",
    version: "0.0.1",
    build_channel: "stable",
    commit: "4f69b91f0a1b2c3d4e5f60718293a4b5c6d7e8f9",
    build_id: "20261207T000000-4f69b91",
    contract_version: "1.2.0",
    data_source: "TAURI_IPC_REAL",
    mock_mode: "DISABLED",
  },
};

test("IPC allowlist contains exactly the eighty-three implemented commands", () => {
  assert.deepEqual(
    [...ALLOWED_COMMANDS],
    [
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
    ],
  );
});

test("WP-04 negative: an extra command and event.subscribe stay unreachable", () => {
  const widened = [...ALLOWED_COMMANDS, "db.extra"];
  assert.notDeepEqual(widened, [...ALLOWED_COMMANDS]);
  assert.equal((ALLOWED_COMMANDS as readonly string[]).includes("event.subscribe"), false);
  assert.equal((ALLOWED_COMMANDS as readonly string[]).includes("db.extra"), false);
  assert.equal(
    [...ALLOWED_COMMANDS].filter((command) => command.includes("subscribe")).length,
    0,
  );
});

test("TC-001 IPC success: real status and version shapes pass validation", async () => {
  const transport: InvokeFn = async (command) =>
    command === "system.getStatus" ? REAL_SHAPE : { product_version: "0.0.1", contract_version: "1.2.0" };
  const client = createIpcClient(transport);
  assert.equal((await client.getStatus()).active_runs, 0);
  assert.equal((await client.getVersion()).contract_version, "1.2.0");
});

test("TC-043 failure: malformed status and empty version fail closed", () => {
  assert.throws(() => asSystemStatus({ daemon_state: "X" }), IpcContractError);
  assert.throws(() => asVersionInfo({ product_version: "", contract_version: "1.2.0" }), IpcContractError);
});

test("TC-043 correlation id: every operation gets a fresh uuid-v4-backed id", () => {
  const first = newCorrelationId();
  const second = newCorrelationId();
  assert.match(first, /^cid-[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/);
  assert.notEqual(first, second);
  assert.ok(first.length >= 8 && first.length <= 128);
});

test("TC-043 boundary: the probe rides on the snake_case wire key the Rust command declares", () => {
  // Tauri v2 camel-cases Rust parameter names by default; the command opts into
  // rename_all="snake_case", so this literal is the one both sides must share.
  assert.equal(CONTRACT_PROBE_ARGUMENT, "diagnostic_probe");
});

test("TC-043 boundary: generated correlation id matches the Rust-rejected IPC argument", async () => {
  const seen: string[] = [];
  const transport: InvokeFn = async (command, args) => {
    if (command === "system.getVersion") {
      return { product_version: "0.0.1", contract_version: "1.2.0" };
    }
    assert.equal(command, "system.getStatus");
    const probe = args[CONTRACT_PROBE_ARGUMENT];
    assert.equal(typeof probe, "string");
    seen.push(probe as string);
    throw Object.assign(
      new Error("unexpected argument diagnostic_probe for system.getStatus"),
      {
        code: "IPC_INVALID_ARGUMENT",
        retryable: true,
        correlation_id: probe,
      },
    );
  };
  const client = createIpcClient(transport);
  const error = await client.checkContractBoundary();
  assert.equal(seen.length, 1);
  assert.match(seen[0] ?? "", /^cid-[0-9a-f-]{36}$/);
  assert.equal(error.code, "IPC_INVALID_ARGUMENT");
  assert.equal(error.correlation_id, seen[0]);
  assert.equal(error.retryable, true);
  assert.notEqual(error.correlation_id, "PROBE-PENDING");
  assert.equal((await client.getVersion()).product_version, "0.0.1");
});

test("TC-043 recovery: a probe that unexpectedly succeeds fails closed with its own id", async () => {  const transport: InvokeFn = async () => ({
    daemon_state: "DISCONNECTED",
    db_state: "ERROR",
    active_runs: 0,
    correlation_id: "cid-20261207-0303",
  });
  const client = createIpcClient(transport);
  await assert.rejects(client.checkContractBoundary(), (reason: unknown) => {
    assert.ok(reason instanceof IpcContractError);
    assert.match(reason.message, /^contract boundary probe unexpectedly succeeded: cid-/);
    assert.match(
      (reason as unknown as { correlation_id: string }).correlation_id,
      /^cid-[0-9a-f-]{36}$/,
    );
    return true;
  });
});

test("TC-043 boundary: the Rust-reported correlation id wins over the locally generated one", async () => {
  const transport: InvokeFn = async () => {
    throw Object.assign(new Error("unexpected argument diagnostic_probe for system.getStatus"), {
      code: "IPC_INVALID_ARGUMENT",
      retryable: true,
      correlation_id: "cid-00000000-0000-4000-8000-000000000000",
    });
  };
  const client = createIpcClient(transport);
  const error = await client.checkContractBoundary();
  // The desensitised Rust stdout log only ever carries the id Rust reported.
  assert.equal(error.correlation_id, "cid-00000000-0000-4000-8000-000000000000");
});


const HEALTHY_STATUS = {
  daemon_state: "RUNNING",
  db_state: "ERROR",
  active_runs: 0,
  scan_state: "NOT_RUN",
  reason: "ok",
  correlation_id: "cid-20261208-0001",
  instance_id: "inst-2f3a-91bc",
  pid: 4242,
  parent_pid: 1111,
  heartbeat_seq: 17,
  heartbeat_at: "2026-12-08T00:00:17Z",
  started_at: "2026-12-08T00:00:00Z",
  uptime_ms: 17000,
};

test("TC-105 health: the daemon's own fields survive validation unchanged", () => {
  const view = asSystemStatus(HEALTHY_STATUS);
  assert.equal(view.daemon_state, "RUNNING");
  assert.equal(view.instance_id, "inst-2f3a-91bc");
  assert.equal(view.pid, 4242);
  assert.equal(view.parent_pid, 1111);
  assert.equal(view.heartbeat_seq, 17);
  assert.equal(view.heartbeat_at, "2026-12-08T00:00:17Z");
  assert.equal(view.uptime_ms, 17000);
  assert.equal(view.reason, "ok");
});

test("TC-105 health: a field with the wrong type fails closed instead of being coerced", () => {
  assert.throws(() => asSystemStatus({ ...HEALTHY_STATUS, pid: "4242" }), IpcContractError);
  assert.throws(() => asSystemStatus({ ...HEALTHY_STATUS, heartbeat_seq: -1 }), IpcContractError);
  assert.throws(
    () => asSystemStatus({ ...HEALTHY_STATUS, instance_id: 7 }),
    IpcContractError,
  );
});

test("TC-106 shutdown: the wire payload is snake_case and the mode is contract-bound", async () => {
  const seen: Array<{ command: string; args: Record<string, unknown> }> = [];
  const transport: InvokeFn = async (command, args) => {
    seen.push({ command, args });
    return { state: "STOPPED", message: "daemon stopped by system.shutdown" };
  };
  const client = createIpcClient(transport);
  const result = await client.shutdown("graceful", "key-0001");
  assert.equal(result.state, "STOPPED");
  assert.equal(seen.length, 1);
  assert.equal(seen[0]?.command, "system.shutdown");
  assert.deepEqual(seen[0]?.args, { mode: "graceful", idempotency_key: "key-0001" });
  assert.deepEqual([...SHUTDOWN_MODES], ["graceful", "force_after_confirmation"]);
});

test("TC-106 shutdown: an out-of-contract mode or empty key never reaches the transport", async () => {
  let calls = 0;
  const transport: InvokeFn = async () => {
    calls += 1;
    return { state: "STOPPED" };
  };
  const client = createIpcClient(transport);
  await assert.rejects(
    client.shutdown("immediately" as never, "key-0002"),
    IpcContractError,
  );
  await assert.rejects(client.shutdown("graceful", "   "), IpcContractError);
  assert.equal(calls, 0);
});

test("TC-109 shutdown: OperationResult without a state is a contract violation", () => {
  assert.throws(() => asOperationResult({ message: "no state" }), IpcContractError);
  assert.throws(() => asOperationResult({ state: "" }), IpcContractError);
  assert.deepEqual(asOperationResult({ state: "ALREADY_STOPPED" }), {
    state: "ALREADY_STOPPED",
  });
});

test("TC-109 shutdown: the OperationResult correlation id survives to the UI contract", () => {
  assert.deepEqual(
    asOperationResult({ state: "STOPPED", correlation_id: "cid-shutdown-0001" }),
    { state: "STOPPED", correlation_id: "cid-shutdown-0001" },
  );
  assert.throws(
    () => asOperationResult({ state: "STOPPED", correlation_id: 42 }),
    IpcContractError,
  );
  assert.throws(
    () => asOperationResult({ state: "STOPPED", correlation_id: "short" }),
    IpcContractError,
  );
});

const DB_STATUS = {
  db_state: "READY",
  schema_version: "1.4.0",
  latest_schema_version: "1.4.0",
  database_file: "C:\\Users\\tester\\AppData\\Local\\local.maestro.desktop\\maestro.db",
  unstartable: false,
  backup_dir: "C:\\Users\\tester\\AppData\\Local\\local.maestro.desktop\\backups",
  backup_count: 1,
  applied_migrations: [
    { version: 1, file_name: "0001_initial.sql", checksum: "a".repeat(64) },
    { version: 3, file_name: "0003_v1_2_to_v1_3.sql", checksum: "b".repeat(64) },
    { version: 4, file_name: "0004_v1_3_to_v1_4.sql", checksum: "c".repeat(64) },
  ],
  waived_migrations: [
    { version: 2, file_name: "0002_v1_1_to_v1_2.sql", reason: "upgrades from 1.1.0 but the database is at 1.2.0" },
  ],
  backups: [
    {
      backup_id: "backup-v1_4_0-1700000000000000000",
      schema_version: "1.4.0",
      created_at: "2026-12-09T00:00:00Z",
      bytes: 4096,
      sha256: "d".repeat(64),
    },
  ],
  idempotency_scope: "persistent",
  injection: {
    target_database:
      "C:\\Users\\tester\\AppData\\Local\\local.maestro.desktop\\diagnostics\\failure-injection.db",
    migration_file: "0001_initial.sql",
    failure_kind: "syntax_error",
    db_state: "NOT_INITIALIZED",
    last_error_code: null,
    unstartable: false,
    unstartable_marker: null,
  },
  correlation_id: "cid-20261209-0001",
};

const DB_MIGRATE_RESULT = {
  state: "IDEMPOTENT_REPLAY",
  target: "MAIN",
  schema_version: "1.4.0",
  applied_count: 0,
  waived_count: 1,
  applied_migrations: [],
  waived_migrations: DB_STATUS.waived_migrations,
  pre_migration_backup_id: null,
  replayed: true,
  correlation_id: "cid-20261209-0002",
};

const DB_BACKUP_RESULT = {
  state: "BACKED_UP",
  backup_id: "backup-v1_4_0-1700000000000000001",
  snapshot_path:
    "C:\\Users\\tester\\AppData\\Local\\local.maestro.desktop\\backups\\backup-v1_4_0-1700000000000000001.db",
  metadata_path:
    "C:\\Users\\tester\\AppData\\Local\\local.maestro.desktop\\backups\\backup-v1_4_0-1700000000000000001.meta",
  snapshot_bytes: 4096,
  snapshot_sha256: "e".repeat(64),
  schema_version: "1.4.0",
  created_at: "2026-12-09T00:00:01Z",
  replayed: false,
  correlation_id: "cid-20261209-0003",
};

const DB_RESTORE_RESULT = {
  state: "RESTORED",
  restored_backup_id: "backup-v1_4_0-1700000000000000001",
  pre_restore_backup_id: "backup-v1_4_0-1700000000000000002",
  schema_version: "1.4.0",
  restored_snapshot_sha256: "e".repeat(64),
  restored_snapshot_bytes: 4096,
  replayed: false,
  correlation_id: "cid-20261209-0004",
};

test("TC-043 db.getStatus: the real status shape passes strict validation", () => {
  const view = asDbStatus(DB_STATUS);
  assert.equal(view.db_state, "READY");
  assert.equal(view.schema_version, "1.4.0");
  assert.equal(view.backup_count, 1);
  assert.equal(view.backups.length, 1);
  assert.equal(view.applied_migrations.length, 3);
  assert.equal(view.waived_migrations.length, 1);
  assert.equal(view.injection.target_database.endsWith("failure-injection.db"), true);
  assert.deepEqual([...DB_STATES], [
    "NOT_INITIALIZED",
    "READY",
    "MIGRATION_REQUIRED",
    "UNSTARTABLE",
    "ERROR",
  ]);
});

test("TC-043 db.getStatus: wrong types and inconsistent counts fail closed", () => {
  assert.throws(() => asDbStatus({ ...DB_STATUS, db_state: "NOT_CONFIGURED" }), IpcContractError);
  assert.throws(() => asDbStatus({ ...DB_STATUS, schema_version: 7 }), IpcContractError);
  assert.throws(() => asDbStatus({ ...DB_STATUS, backup_count: 2 }), IpcContractError);
  assert.throws(() => asDbStatus({ ...DB_STATUS, injection: {} }), IpcContractError);
  assert.throws(
    () => asDbStatus({ ...DB_STATUS, applied_migrations: [{ version: 0 }] }),
    IpcContractError,
  );
  assert.throws(
    () => asDbStatus({ ...DB_STATUS, correlation_id: "short" }),
    IpcContractError,
  );
});

test("TC-105 db facade: getDbStatus sends db.getStatus with empty params", async () => {
  const seen: Array<{ command: string; args: Record<string, unknown> }> = [];
  const transport: InvokeFn = async (command, args) => {
    seen.push({ command, args });
    return DB_STATUS;
  };
  const client = createIpcClient(transport);
  const status = await client.getDbStatus();
  assert.equal(status.db_state, "READY");
  assert.equal(seen.length, 1);
  assert.equal(seen[0]?.command, "db.getStatus");
  assert.deepEqual(seen[0]?.args, {});
});

test("TC-106 db.migrate: the wire payload is snake_case and replay parses", async () => {
  const seen: Array<{ command: string; args: Record<string, unknown> }> = [];
  const transport: InvokeFn = async (command, args) => {
    seen.push({ command, args });
    return DB_MIGRATE_RESULT;
  };
  const client = createIpcClient(transport);
  const result = await client.migrateDb("none", "op-key-0001");
  assert.equal(result.state, "IDEMPOTENT_REPLAY");
  assert.equal(result.applied_count, 0);
  assert.equal(result.replayed, true);
  assert.deepEqual(seen[0]?.args, {
    idempotency_key: "op-key-0001",
    failure_injection: "none",
  });
  assert.deepEqual([...DB_FAILURE_INJECTIONS], ["none", "broken_initial"]);

  await assert.rejects(
    client.migrateDb("broken_twice" as never, "op-key-0002"),
    IpcContractError,
  );
  assert.equal(seen.length, 1, "an out-of-contract injection never reaches the transport");
});

test("TC-106 db.migrate/backup: an empty idempotency key never reaches the transport", async () => {
  let calls = 0;
  const transport: InvokeFn = async () => {
    calls += 1;
    return DB_MIGRATE_RESULT;
  };
  const client = createIpcClient(transport);
  await assert.rejects(client.migrateDb("none", "   "), IpcContractError);
  await assert.rejects(client.backupDb(""), IpcContractError);
  assert.equal(calls, 0);
});

test("TC-106 db.backup: the wire payload is exactly the idempotency key", async () => {
  const seen: Array<{ command: string; args: Record<string, unknown> }> = [];
  const transport: InvokeFn = async (command, args) => {
    seen.push({ command, args });
    return DB_BACKUP_RESULT;
  };
  const client = createIpcClient(transport);
  const result = await client.backupDb("op-key-0003");
  assert.equal(result.backup_id, DB_BACKUP_RESULT.backup_id);
  assert.equal(result.snapshot_sha256, DB_BACKUP_RESULT.snapshot_sha256);
  assert.equal(seen[0]?.command, "db.backup");
  assert.deepEqual(seen[0]?.args, { idempotency_key: "op-key-0003" });
});

test("TC-043 db.restore: confirmation and bindings are required before transport", async () => {
  let calls = 0;
  const transport: InvokeFn = async () => {
    calls += 1;
    return DB_RESTORE_RESULT;
  };
  const client = createIpcClient(transport);
  await assert.rejects(
    client.restoreDb({
      backupId: "backup-1",
      expectedVersion: "1.4.0",
      idempotencyKey: "op-key-0004",
      confirm: false as unknown as true,
    }),
    IpcContractError,
  );
  await assert.rejects(
    client.restoreDb({
      backupId: "   ",
      expectedVersion: "1.4.0",
      idempotencyKey: "op-key-0005",
      confirm: true,
    }),
    IpcContractError,
  );
  await assert.rejects(
    client.restoreDb({
      backupId: "backup-1",
      expectedVersion: "",
      idempotencyKey: "op-key-0006",
      confirm: true,
    }),
    IpcContractError,
  );
  await assert.rejects(
    client.restoreDb({
      backupId: "backup-1",
      expectedVersion: "1.4.0",
      idempotencyKey: "  ",
      confirm: true,
    }),
    IpcContractError,
  );
  assert.equal(calls, 0, "no rejected restore may reach the transport");
});

test("TC-043 db.restore: the confirmed payload binds every field and parses", async () => {
  const seen: Array<{ command: string; args: Record<string, unknown> }> = [];
  const transport: InvokeFn = async (command, args) => {
    seen.push({ command, args });
    return DB_RESTORE_RESULT;
  };
  const client = createIpcClient(transport);
  const result = await client.restoreDb({
    backupId: DB_RESTORE_RESULT.restored_backup_id,
    expectedVersion: "1.4.0",
    idempotencyKey: "op-key-0007",
    confirm: true,
  });
  assert.equal(result.pre_restore_backup_id, DB_RESTORE_RESULT.pre_restore_backup_id);
  assert.equal(result.restored_snapshot_sha256, DB_RESTORE_RESULT.restored_snapshot_sha256);
  assert.deepEqual(seen[0]?.args, {
    idempotency_key: "op-key-0007",
    backup_id: DB_RESTORE_RESULT.restored_backup_id,
    expected_version: "1.4.0",
    confirm: true,
  });
});

test("TC-109 db: idempotency keys are op-prefixed uuid values", () => {
  const first = newIdempotencyKey();
  const second = newIdempotencyKey();
  assert.match(first, /^op-[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/);
  assert.notEqual(first, second);
});

test("TC-109 db: every result parser rejects a contract-breaking payload", () => {
  assert.throws(
    () => asDbMigrateResult({ ...DB_MIGRATE_RESULT, state: "DONE" }),
    IpcContractError,
  );
  assert.throws(
    () => asDbMigrateResult({ ...DB_MIGRATE_RESULT, applied_count: -1 }),
    IpcContractError,
  );
  assert.throws(
    () => asDbBackupResult({ ...DB_BACKUP_RESULT, snapshot_bytes: 0 }),
    IpcContractError,
  );
  assert.throws(
    () => asDbRestoreResult({ ...DB_RESTORE_RESULT, restored_snapshot_bytes: 0 }),
    IpcContractError,
  );
  assert.throws(
    () => asDbRestoreResult({ ...DB_RESTORE_RESULT, correlation_id: 42 }),
    IpcContractError,
  );
});

// TASK-I1.1-010 / TC-038: additive diagnostics survive the real client parser
// and are renderable from the same status object the Diagnostics page receives.
test("TC-038 success: correlated status exposes cid, causation and log schema", async () => {
  const payload = {
    ...HEALTHY_STATUS,
    causation_id: "cause-command-0123456789abcdef",
    log_schema: DIAGNOSTIC_LOG_SCHEMA,
  };
  const client = createIpcClient(async (command) => {
    assert.equal(command, "system.getStatus");
    return payload;
  });
  const status = await client.getStatus();
  assert.equal(status.causation_id, payload.causation_id);
  assert.equal(status.log_schema, DIAGNOSTIC_LOG_SCHEMA);
  const raw = JSON.stringify(status);
  assert.match(raw, /"correlation_id":"cid-/);
  assert.match(raw, /"causation_id":"cause-command-/);
  assert.match(raw, /"log_schema":"maestro\.log\/1\.6\.0"/);
});

test("TC-038 failure: malformed diagnostic metadata fails closed", () => {
  assert.throws(
    () => asSystemStatus({ ...HEALTHY_STATUS, causation_id: "freeform-id" }),
    IpcContractError,
  );
  assert.throws(
    () => asSystemStatus({ ...HEALTHY_STATUS, log_schema: "maestro.log/2.0.0" }),
    IpcContractError,
  );
  assert.equal(isCausationId("cause-private_reasoning-0123456789abcdef"), false);
});

test("TC-038 failure: causation suffix must be the frozen bounded token", () => {
  const rejected = [
    "cause-command-any-free-text",
    "cause-command-0123456789abcdef-extra",
    "cause-command-0123456789ABCDEF",
    "cause-command-0123456789abcde",
    "cause-event-unavailable\n",
    "cause-private_reasoning-0123456789abcdef",
  ];
  for (const value of rejected) {
    assert.equal(isCausationId(value), false, value);
    assert.throws(
      () => asSystemStatus({ ...HEALTHY_STATUS, causation_id: value }),
      IpcContractError,
      value,
    );
  }
  for (const stage of CAUSATION_STAGES) {
    assert.equal(isCausationId(`cause-${stage}-0123456789abcdef`), true);
    assert.equal(isCausationId(`cause-${stage}-unavailable`), true);
  }
});

test("TC-038 boundary: #Id bounds are shared by cid and causation validation", () => {
  const min = "cid-0000";
  const max = `cid-${"0".repeat(124)}`;
  assert.equal(min.length, 8);
  assert.equal(max.length, 128);
  assert.equal(isCorrelationId(min), true);
  assert.equal(isCorrelationId(max), true);
  assert.equal(isCorrelationId("cid-1"), false);
  assert.equal(isCorrelationId(`cid-${"0".repeat(126)}`), false);
  assert.equal(isCausationId("cause-host-unavailable"), true);
});

test("TC-038 recovery: a rejected payload does not poison the next real status", async () => {
  const seen: string[] = [];
  const client = createIpcClient(async () => {
    seen.push("called");
    return { ...HEALTHY_STATUS, causation_id: "cause-command-0123456789abcdef" };
  });
  assert.throws(() => asSystemStatus({ ...HEALTHY_STATUS, causation_id: "bad" }));
  const recovered = await client.getStatus();
  assert.equal(seen.length, 1);
  assert.equal(recovered.causation_id, "cause-command-0123456789abcdef");
  assert.equal(isCausationId(recovered.causation_id), true);
});

test("TC-038 AC-02: redaction has zero credential hits and keeps stable tokens", () => {
  const secret = "UI-TOKEN-VALUE-010";
  const text = [
    `token=${secret}`,
    `secret="${secret}"`,
    `password: ${secret}`,
    `api_key=${secret}`,
    `private_reasoning=${secret}`,
    `authorization: bearer ${secret}`,
    "reason=token_rejected",
  ].join(" ");
  const redacted = redactDiagnosticText(text);
  assert.equal(redacted.includes(secret), false, "secret scan must find zero hits");
  assert.equal(redacted.includes("private reasoning"), false);
  assert.match(redacted, /reason=token_rejected/);
  assert.ok(redacted.includes("[REDACTED]"));
});

test("TC-105/106/109 mapping: frozen result parsers still carry real cids", () => {
  assert.equal(asSystemStatus(HEALTHY_STATUS).correlation_id, HEALTHY_STATUS.correlation_id);
  assert.deepEqual(asOperationResult({ state: "STOPPED", correlation_id: "cid-shutdown-map-01" }), {
    state: "STOPPED",
    correlation_id: "cid-shutdown-map-01",
  });
  assert.equal(asDbStatus(DB_STATUS).correlation_id, DB_STATUS.correlation_id);
  assert.equal(newIdempotencyKey().startsWith("op-"), true);
});

// TASK-I1.1-006: `event.replay` + the bounded Event/Outbox diagnostics extras.
const EVENT_ENVELOPE = {
  event_id: "evt-61967267dd9eba63caf491a23188fdf3be34851153fd0d7a6eec861410961168",
  cursor: 1,
  event_type: "daemon.health.changed",
  aggregate_type: "daemon",
  aggregate_id: "inst-2f3a-91bc",
  correlation_id: "cid-20261212-0001",
  causation_id: "cause-command-0123456789abcdef",
  source: "daemon",
  occurred_at: "2026-12-12T00:00:00Z",
  payload: { previous_state: "RUNNING", state: "RUNNING" },
};

const EVENT_PAGE = {
  events: [
    EVENT_ENVELOPE,
    { ...EVENT_ENVELOPE, cursor: 4, event_id: "evt-" + "a".repeat(64) },
  ],
  next_cursor: 4,
};

test("TC-041 success: a real EventPage passes strict validation in cursor order", () => {
  const page = asEventPage(EVENT_PAGE);
  assert.equal(page.events.length, 2);
  assert.equal(page.events[0]?.cursor, 1);
  assert.equal(page.events[1]?.cursor, 4);
  assert.equal(page.next_cursor, 4);
  assert.deepEqual(page.events[0]?.payload, { previous_state: "RUNNING", state: "RUNNING" });
  assert.equal(EVENT_PAGE_SERVER_LIMIT, 50);
  assert.equal(EVENT_REPLAY_MAX_LIMIT, 1_000);
});

test("TC-041 failure: duplicate/descending cursors and undeclared fields fail closed", () => {
  assert.throws(
    () =>
      asEventPage({
        events: [EVENT_ENVELOPE, { ...EVENT_ENVELOPE, event_id: "evt-" + "b".repeat(64) }],
        next_cursor: 1,
      }),
    IpcContractError,
  );
  assert.throws(
    () => asEventPage({ ...EVENT_PAGE, events: [{ ...EVENT_ENVELOPE, cursor: 0 }] }),
    IpcContractError,
  );
  // additionalProperties: false on both EventPage and EventEnvelope.
  assert.throws(() => asEventPage({ ...EVENT_PAGE, total: 2 }), IpcContractError);
  assert.throws(
    () => asEventPage({ ...EVENT_PAGE, events: [{ ...EVENT_ENVELOPE, idempotency_key: "x" }] }),
    IpcContractError,
  );
  assert.throws(
    () => asEventPage({ ...EVENT_PAGE, events: [{ ...EVENT_ENVELOPE, payload: [] }] }),
    IpcContractError,
  );
  // next_cursor may never fall behind the last row it just returned.
  assert.throws(() => asEventPage({ ...EVENT_PAGE, next_cursor: 2 }), IpcContractError);
});

// G-CLIENT round 20261212T root cause: the desktop used to serialise the
// optional envelope keys as `null` even when the daemon omitted them, so every
// replay failed with `schema_version must be an integer >= 1`. `EventEnvelope`
// does not `require` those keys, so ABSENT must be accepted while a
// present-but-null `schema_version` / `contract_version` must stay rejected —
// exactly the pair the Rust view now pins with `skip_serializing_if`.
test("TC-041 boundary: an absent optional version is accepted, an explicit null is not", () => {
  const absentPage = {
    events: [
      { ...EVENT_ENVELOPE },
      { ...EVENT_ENVELOPE, cursor: 4, event_id: "evt-" + "c".repeat(64) },
    ],
    next_cursor: 4,
  };
  const accepted = asEventPage(absentPage);
  const first = accepted.events[0];
  assert.equal(first?.schema_version, undefined);
  assert.equal(first?.contract_version, undefined);
  assert.equal(first !== undefined && "schema_version" in first, false);
  assert.equal(first !== undefined && "contract_version" in first, false);

  for (const key of ["schema_version", "contract_version"] as const) {
    assert.throws(
      () =>
        asEventPage({
          events: [{ ...EVENT_ENVELOPE, [key]: null }],
          next_cursor: 1,
        }),
      IpcContractError,
      `${key}: null is a contract violation, not an absent field`,
    );
  }
  // A present and legal value is still accepted, and a bad integer still is not.
  const withVersions = asEventPage({
    events: [{ ...EVENT_ENVELOPE, schema_version: 1, contract_version: "1.6.0" }],
    next_cursor: 1,
  });
  assert.equal(withVersions.events[0]?.schema_version, 1);
  assert.equal(withVersions.events[0]?.contract_version, "1.6.0");
  for (const bad of [0, 1.5, -1]) {
    assert.throws(
      () => asEventPage({ events: [{ ...EVENT_ENVELOPE, schema_version: bad }], next_cursor: 1 }),
      IpcContractError,
    );
  }
});

test("TC-041 success: replayEvents sends only after_cursor/limit on the wire", async () => {
  const seen: Array<{ command: string; args: Record<string, unknown> }> = [];
  const client = createIpcClient(async (command, args) => {
    seen.push({ command, args });
    return EVENT_PAGE;
  });
  const page = await client.replayEvents({ afterCursor: 0, limit: EVENT_PAGE_SERVER_LIMIT });
  assert.equal(page.next_cursor, 4);
  assert.equal(seen.length, 1);
  assert.equal(seen[0]?.command, "event.replay");
  assert.deepEqual(seen[0]?.args, { after_cursor: 0, limit: 50 });
});

test("TC-041 boundary: an out-of-contract cursor or limit never reaches the transport", async () => {
  let calls = 0;
  const client = createIpcClient(async () => {
    calls += 1;
    return EVENT_PAGE;
  });
  await assert.rejects(client.replayEvents({ afterCursor: -1, limit: 10 }), IpcContractError);
  await assert.rejects(client.replayEvents({ afterCursor: 0, limit: 0 }), IpcContractError);
  await assert.rejects(client.replayEvents({ afterCursor: 0, limit: 1_001 }), IpcContractError);
  await assert.rejects(
    client.replayEvents({ afterCursor: 1.5, limit: 10 }),
    IpcContractError,
  );
  assert.equal(calls, 0, "no rejected replay may reach the transport");
});

test("TC-024/TC-026 diagnostics: the bounded event_cursor/last_append/outbox extras parse", () => {
  const payload = {
    ...HEALTHY_STATUS,
    event_cursor: 42,
    last_append: {
      event_id: EVENT_ENVELOPE.event_id,
      outcome: "duplicate",
      cursor: 42,
    },
    outbox: [
      {
        outbox_id: "obx-" + EVENT_ENVELOPE.event_id,
        action: "daemon.health.changed",
        state: "processing",
        attempts: 0,
        lease_owner_present: true,
        delivered_at: null,
      },
      {
        outbox_id: "obx-evt-" + "c".repeat(64),
        action: "outbox.dispatch.unknown",
        state: "dispatch_unknown",
        attempts: 1,
        lease_owner_present: false,
        delivered_at: "2026-12-12T00:00:02Z",
      },
    ],
  };
  const view = asSystemStatus(payload);
  assert.equal(view.event_cursor, 42);
  assert.deepEqual(view.last_append, {
    event_id: EVENT_ENVELOPE.event_id,
    outcome: "duplicate",
    cursor: 42,
  });
  assert.equal(view.outbox?.length, 2);
  assert.equal(view.outbox?.[0]?.lease_owner_present, true);
  assert.equal(view.outbox?.[1]?.state, "dispatch_unknown");
  assert.deepEqual([...APPEND_OUTCOMES], ["inserted", "duplicate", "skipped"]);
  assert.deepEqual(
    [...OUTBOX_STATES],
    [
      "pending",
      "processing",
      "delivered",
      "dispatch_unknown",
      "retry_wait",
      "dead_letter",
      "cancelled",
    ],
  );
  assert.equal(OUTBOX_PROJECTION_LIMIT, 10);
});

test("TC-024 diagnostics: a status without the extras still parses (none defaulted)", () => {
  const view = asSystemStatus(HEALTHY_STATUS);
  assert.equal(view.event_cursor, undefined);
  assert.equal(view.last_append, undefined);
  assert.equal(view.outbox, undefined);
});

test("TC-026 failure: a widened or malformed outbox projection fails closed", () => {
  const row = {
    outbox_id: "obx-evt-" + "d".repeat(64),
    action: "daemon.health.changed",
    state: "pending",
    attempts: 0,
    lease_owner_present: false,
    delivered_at: null,
  };
  const overflow = Array.from({ length: OUTBOX_PROJECTION_LIMIT + 1 }, () => row);
  assert.throws(
    () => asSystemStatus({ ...HEALTHY_STATUS, outbox: overflow }),
    IpcContractError,
  );
  assert.throws(
    () => asSystemStatus({ ...HEALTHY_STATUS, outbox: [{ ...row, state: "running" }] }),
    IpcContractError,
  );
  assert.throws(
    () => asSystemStatus({ ...HEALTHY_STATUS, outbox: [{ ...row, attempts: -1 }] }),
    IpcContractError,
  );
  assert.throws(
    () => asSystemStatus({ ...HEALTHY_STATUS, outbox: [{ ...row, lease_owner_present: "yes" }] }),
    IpcContractError,
  );
  assert.throws(
    () => asSystemStatus({ ...HEALTHY_STATUS, event_cursor: -1 }),
    IpcContractError,
  );
  assert.throws(
    () =>
      asSystemStatus({
        ...HEALTHY_STATUS,
        last_append: { event_id: EVENT_ENVELOPE.event_id, outcome: "merged", cursor: 1 },
      }),
    IpcContractError,
  );
  assert.throws(
    () => asSystemStatus({ ...HEALTHY_STATUS, last_append: { outcome: "inserted", cursor: 1 } }),
    IpcContractError,
  );
});

test("TC-041 recovery: a replay error keeps the daemon's code and correlation id", async () => {
  const client = createIpcClient(async () => {
    throw Object.assign(new Error("after_cursor is outside the retained event window"), {
      code: "EVENT_CURSOR_OUT_OF_RANGE",
      retryable: false,
      correlation_id: "cid-20261212-0009",
    });
  });
  await assert.rejects(
    client.replayEvents({ afterCursor: 0, limit: 50 }),
    (reason: unknown) => {
      assert.equal((reason as { code: string }).code, "EVENT_CURSOR_OUT_OF_RANGE");
      assert.equal((reason as { correlation_id: string }).correlation_id, "cid-20261212-0009");
      return true;
    },
  );
});

// TASK-I1.1-013: the three discovery commands (`agentClient.list`, `cli.list`,
// `cli.scan`). The wire shapes mirror the strict validation in the daemon's
// `daemon.rs` dispatch arms and the `$defs` result shapes it emits.
const CLI_SCAN_RESULT = {
  scan_id: "scan-0f1e2d3c4b5a6978",
  state: "completed",
  cli_discovered_count: 3,
  agent_client_discovered_count: 2,
  unclassified_candidate_count: 1,
  provider_failures: [
    {
      provider_id: "provider.apps.linux",
      error_code: "PROVIDER_NOT_APPLICABLE_ON_HOST",
      message: "the provider does not apply to this host",
    },
  ],
};

const CLI_LIST_RESULT = {
  items: [
    {
      installation_id: "cli-0123456789abcdef",
      cli_kind: "developer_tool",
      display_name: "maestro",
      executable_path: "/usr/local/bin/maestro",
      fingerprint: "fp-0123456789abcdef",
      health_state: "unknown",
      auth_state: "unknown",
      adapter_state: "available",
      protocol_versions: ["1.6.0"],
      capabilities: { scan: true },
      enabled: true,
    },
  ],
};

const AGENT_CLIENT_LIST_RESULT = {
  items: [
    {
      app_installation_id: "app-fedcba9876543210",
      client_kind: "desktop_app",
      display_name: "Example Agent",
      resource_kind: "desktop_app",
      bundle_or_package_id: "com.example.agent",
      install_path: "/Applications/Example Agent.app",
      executable_path: null,
      version_raw: "1.2.3",
      normalized_version: null,
      fingerprint: "fp-fedcba9876543210",
      discovery_state: "discovered",
      adapter_state: "pending_validation",
      capability_snapshot: {},
      discovery_sources: ["provider.apps.macos"],
    },
  ],
  total: 1,
};

test("TC-049 cli.scan: the wire payload is snake_case and the result parses", async () => {
  const seen: Array<{ command: string; args: Record<string, unknown> }> = [];
  const client = createIpcClient(async (command, args) => {
    seen.push({ command, args });
    return CLI_SCAN_RESULT;
  });
  const result = await client.scanCli({ mode: "incremental", idempotencyKey: "op-key-0010" });
  assert.equal(result.scan_id, CLI_SCAN_RESULT.scan_id);
  assert.equal(result.state, "completed");
  assert.equal(result.cli_discovered_count, 3);
  assert.equal(result.provider_failures.length, 1);
  assert.equal(seen[0]?.command, "cli.scan");
  assert.deepEqual(seen[0]?.args, { mode: "incremental", idempotency_key: "op-key-0010" });
  assert.deepEqual([...SCAN_MODES], ["incremental", "full"]);
  assert.equal(SCAN_MAX_EXTRA_ROOTS, 8);
});

test("TC-049 cli.scan: include_paths ride on the wire and bounds fail closed", async () => {
  const seen: Array<{ command: string; args: Record<string, unknown> }> = [];
  const client = createIpcClient(async (command, args) => {
    seen.push({ command, args });
    return CLI_SCAN_RESULT;
  });
  await client.scanCli({
    mode: "full",
    idempotencyKey: "op-key-0011",
    includePaths: ["/tmp/roots-a", "/tmp/roots-b"],
  });
  assert.deepEqual(seen[0]?.args, {
    mode: "full",
    idempotency_key: "op-key-0011",
    include_paths: ["/tmp/roots-a", "/tmp/roots-b"],
  });
  let calls = 0;
  const blocked = createIpcClient(async () => {
    calls += 1;
    return CLI_SCAN_RESULT;
  });
  await assert.rejects(
    blocked.scanCli({ mode: "deep" as never, idempotencyKey: "op-key-0012" }),
    IpcContractError,
  );
  await assert.rejects(blocked.scanCli({ mode: "full", idempotencyKey: "   " }), IpcContractError);
  await assert.rejects(
    blocked.scanCli({
      mode: "full",
      idempotencyKey: "op-key-0013",
      includePaths: Array.from({ length: SCAN_MAX_EXTRA_ROOTS + 1 }, () => "/tmp/extra"),
    }),
    IpcContractError,
  );
  assert.equal(calls, 0, "no rejected scan may reach the transport");
});

test("TC-049 discovery: malformed scan/list payloads fail closed", () => {
  assert.throws(() => asCliScanResult({ ...CLI_SCAN_RESULT, cli_discovered_count: -1 }), IpcContractError);
  assert.throws(
    () => asCliScanResult({ ...CLI_SCAN_RESULT, provider_failures: [{ provider_id: "p" }] }),
    IpcContractError,
  );
  assert.throws(() => asCliListResult({ ...CLI_LIST_RESULT, items: [{ ...CLI_LIST_RESULT.items[0], enabled: "yes" }] }), IpcContractError);
  assert.throws(
    () =>
      asCliListResult({
        ...CLI_LIST_RESULT,
        items: [{ ...CLI_LIST_RESULT.items[0], protocol_versions: [7] }],
      }),
    IpcContractError,
  );
  assert.throws(
    () =>
      asAgentClientListResult({
        ...AGENT_CLIENT_LIST_RESULT,
        // `total` is the unbounded match count and may exceed items.length, but
        // a non-number (or negative) total is a contract violation.
        total: -1,
      }),
    IpcContractError,
  );
  assert.throws(
    () =>
      asAgentClientListResult({
        ...AGENT_CLIENT_LIST_RESULT,
        items: [{ ...AGENT_CLIENT_LIST_RESULT.items[0], capability_snapshot: [] }],
      }),
    IpcContractError,
  );
});

test("TC-050 cli.list: the optional filters ride on the wire and enums fail closed", async () => {
  const seen: Array<{ command: string; args: Record<string, unknown> }> = [];
  const client = createIpcClient(async (command, args) => {
    seen.push({ command, args });
    return CLI_LIST_RESULT;
  });
  const result = await client.listCli();
  assert.equal(result.items.length, 1);
  assert.equal(seen[0]?.command, "cli.list");
  assert.deepEqual(seen[0]?.args, {});
  await client.listCli({ healthState: "healthy", enabledOnly: true });
  assert.deepEqual(seen[1]?.args, { health_state: "healthy", enabled_only: true });
  assert.deepEqual([...CLI_HEALTH_STATES], ["unknown", "healthy", "degraded", "unhealthy"]);
  let calls = 1;
  const blocked = createIpcClient(async () => {
    calls += 1;
    return CLI_LIST_RESULT;
  });
  await assert.rejects(
    blocked.listCli({ healthState: "excellent" as never }),
    IpcContractError,
  );
  await assert.rejects(
    blocked.listCli({ enabledOnly: "yes" as never }),
    IpcContractError,
  );
  assert.equal(calls, 1, "no rejected filter may reach the transport");
});

test("TC-050 agentClient.list: the optional filters ride on the wire and bounds fail closed", async () => {
  const seen: Array<{ command: string; args: Record<string, unknown> }> = [];
  const client = createIpcClient(async (command, args) => {
    seen.push({ command, args });
    return AGENT_CLIENT_LIST_RESULT;
  });
  const result = await client.listAgentClients();
  assert.equal(result.items.length, 1);
  assert.equal(result.total, 1);
  assert.equal(seen[0]?.command, "agentClient.list");
  assert.deepEqual(seen[0]?.args, {});
  await client.listAgentClients({
    resourceKind: "desktop_app",
    adapterState: "available",
    includeMissing: true,
    limit: 10,
  });
  assert.deepEqual(seen[1]?.args, {
    resource_kind: "desktop_app",
    adapter_state: "available",
    include_missing: true,
    limit: 10,
  });
  assert.deepEqual([...RESOURCE_KINDS], [
    "desktop_app",
    "ide_extension",
    "local_endpoint",
    "developer_tool",
  ]);
  assert.deepEqual([...ADAPTER_STATES], [
    "unsupported",
    "pending_validation",
    "available",
    "error",
  ]);
  assert.equal(AGENT_CLIENT_LIST_MAX_LIMIT, 500);
  let calls = 1;
  const blocked = createIpcClient(async () => {
    calls += 1;
    return AGENT_CLIENT_LIST_RESULT;
  });
  await assert.rejects(
    blocked.listAgentClients({ resourceKind: "saas_service" as never }),
    IpcContractError,
  );
  await assert.rejects(
    blocked.listAgentClients({ adapterState: "perfect" as never }),
    IpcContractError,
  );
  await assert.rejects(
    blocked.listAgentClients({ limit: AGENT_CLIENT_LIST_MAX_LIMIT + 1 }),
    IpcContractError,
  );
  await assert.rejects(
    blocked.listAgentClients({ limit: 0 }),
    IpcContractError,
  );
  await assert.rejects(
    blocked.listAgentClients({ includeMissing: "yes" as never }),
    IpcContractError,
  );
  assert.equal(calls, 1, "no rejected filter may reach the transport");
});

// TASK-I1.1-013 client-validation fix: the three discovery methods must invoke
// exactly the commands registered in ALLOWED_COMMANDS (and hence granted by the
// Tauri ACL `capabilities/system-ipc.json`), never an unregistered alias.
test("TC-049/050 discovery: the three facade methods ride on the ACL-registered commands", async () => {
  for (const command of ["agentClient.list", "cli.list", "cli.scan"] as const) {
    assert.equal(
      (ALLOWED_COMMANDS as readonly string[]).includes(command),
      true,
      `${command} must be registered in ALLOWED_COMMANDS`,
    );
  }
  const seen: string[] = [];
  const client = createIpcClient(async (command) => {
    seen.push(command);
    if (command === "cli.scan") return CLI_SCAN_RESULT;
    if (command === "cli.list") return CLI_LIST_RESULT;
    return AGENT_CLIENT_LIST_RESULT;
  });
  const results = await Promise.all([
    client.scanCli({ mode: "incremental", idempotencyKey: "op-key-0020" }),
    client.listCli(),
    client.listAgentClients(),
  ]);
  assert.equal(results[0]?.scan_id, CLI_SCAN_RESULT.scan_id);
  assert.equal(results[1]?.items.length, 1);
  assert.equal(results[2]?.total, 1);
  assert.deepEqual(seen.sort(), ["agentClient.list", "cli.list", "cli.scan"]);
});

test("TC-049 boundary: more than 8 include_paths fail closed before the transport", async () => {
  let calls = 0;
  const client = createIpcClient(async () => {
    calls += 1;
    return CLI_SCAN_RESULT;
  });
  await assert.rejects(
    client.scanCli({
      mode: "full",
      idempotencyKey: "op-key-0021",
      includePaths: Array.from({ length: SCAN_MAX_EXTRA_ROOTS + 1 }, () => "/tmp/root"),
    }),
    (reason: unknown) => {
      assert.ok(reason instanceof IpcContractError);
      assert.match(reason.message, /at most 8 roots/);
      return true;
    },
  );
  assert.equal(calls, 0, "an over-bound include_paths never reaches the transport");
  // Exactly 8 roots are accepted.
  await client.scanCli({
    mode: "full",
    idempotencyKey: "op-key-0022",
    includePaths: Array.from({ length: SCAN_MAX_EXTRA_ROOTS }, () => "/tmp/root"),
  });
  assert.equal(calls, 1);
});

// M0 D5: the two work item commands ride on the registered command surface and
// their responses are parsed against the frozen contract $defs (no invented
// fields, no defaulted values).
test("M0-D5 workItem commands are registered in ALLOWED_COMMANDS", () => {
  assert.equal((ALLOWED_COMMANDS as readonly string[]).includes("workItem.create"), true);
  assert.equal((ALLOWED_COMMANDS as readonly string[]).includes("workItem.list"), true);
});

const WORK_ITEM = {
  work_item_id: "wi-0e616c1938f89356",
  project_id: "project-m0",
  title: "D5 real client item",
  status: "draft",
  version: 1,
};

test("M0-D5 asWorkItem rejects undeclared fields and accepts the real shape", () => {
  assert.deepEqual(asWorkItem(WORK_ITEM), WORK_ITEM);
  assert.throws(
    () => asWorkItem({ ...WORK_ITEM, invented: "no" }),
    (reason: unknown) => reason instanceof IpcContractError && /undeclared field/.test(reason.message),
  );
  assert.throws(() => asWorkItem({ ...WORK_ITEM, version: 0 }), IpcContractError);
});

test("M0-D5 asWorkItemList requires items + next_cursor only", () => {
  assert.deepEqual(asWorkItemList({ items: [WORK_ITEM], next_cursor: null }), {
    items: [WORK_ITEM],
    next_cursor: null,
  });
  assert.throws(
    () => asWorkItemList({ items: [WORK_ITEM], extra: 1 }),
    IpcContractError,
  );
});

test("M0-D5 createWorkItem/listWorkItems validate locally and send snake_case wire args", async () => {
  const seen: { command: string; args: Record<string, unknown> }[] = [];
  const client = createIpcClient(async (command, args) => {
    seen.push({ command, args });
    if (command === "workItem.create") return WORK_ITEM;
    return { items: [WORK_ITEM], next_cursor: null };
  });
  const created = await client.createWorkItem({
    projectId: "project-m0",
    title: "D5 real client item",
    description: "created through the facade",
    priority: "normal",
    idempotencyKey: "op-d5-create-1",
  });
  assert.equal(created.work_item_id, WORK_ITEM.work_item_id);
  const createCall = seen[0]!;
  assert.equal(createCall.command, "workItem.create");
  assert.equal(createCall.args["idempotency_key"], "op-d5-create-1");
  assert.equal(createCall.args["project_id"], "project-m0");

  const page = await client.listWorkItems({ pageSize: 10 });
  assert.equal(page.items.length, 1);
  const listCall = seen[1]!;
  assert.equal(listCall.command, "workItem.list");
  assert.equal(listCall.args["page_size"], 10);

  const calls = seen.length;
  await assert.rejects(
    () =>
      client.createWorkItem({
        projectId: "project-m0",
        title: "",
        description: "x",
        priority: "normal",
        idempotencyKey: "k",
      }),
    IpcContractError,
  );
  await assert.rejects(() => client.listWorkItems({ pageSize: 999 }), IpcContractError);
  assert.equal(seen.length, calls, "invalid inputs never reach the transport");
});

const D6_RUN = {
  workflow_run_id: "run-m0-0000000000000001",
  work_item_id: "wi-0000000000000001",
  state: "completed",
  run_no: 1,
};

const D6_LOG = {
  record_id: "log-0000000000000001",
  stream_id: "stream-0000000000000001",
  seq: 1,
  schema_version: 1,
  event_type: "acp.prompt.completed",
  project_id: "project-m0",
  work_item_id: "wi-0000000000000001",
  workflow_run_id: "run-m0-0000000000000001",
  source: "maestro-daemon",
  correlation_id: "cid-d6",
  visibility: "work_item",
  occurred_at: "2026-12-23T00:00:00Z",
  recorded_at: "2026-12-23T00:00:00Z",
  summary: "ACP prompt completed",
  payload_json: { session_id: "sess-d6" },
  artifact_refs: [],
  redaction_state: "not_required",
  content_hash: `sha256:${"a".repeat(64)}`,
  previous_hash: null,
};

test("M0-D6 strict parsers reject undeclared fields and bad hashes", () => {
  assert.deepEqual(asWorkflowRun(D6_RUN), D6_RUN);
  assert.deepEqual(asWorkflowRunList({ items: [D6_RUN], next_cursor: null }), {
    items: [D6_RUN],
    next_cursor: null,
  });
  assert.deepEqual(asExecutionLogList({ items: [D6_LOG], next_after_seq: null }), {
    items: [D6_LOG],
    next_after_seq: null,
  });
  assert.throws(() => asWorkflowRun({ ...D6_RUN, extra: 1 }), IpcContractError);
  assert.throws(() => asExecutionLogList({ items: [{ ...D6_LOG, content_hash: "x" }], next_after_seq: null }), IpcContractError);
});

test("M1-D1 formatRunRound labels rounds and run parser requires a positive run_no", () => {
  assert.equal(formatRunRound({ run_no: 1 }), "第 1 轮");
  assert.equal(formatRunRound({ run_no: 2 }), "第 2 轮");
  const round2 = { ...D6_RUN, workflow_run_id: "run-m0-0000000000000002-2", run_no: 2 };
  assert.deepEqual(asWorkflowRun(round2), round2);
  assert.throws(() => asWorkflowRun({ ...D6_RUN, run_no: 0 }), IpcContractError);
  assert.throws(() => asWorkflowRun({ ...D6_RUN, run_no: "2" }), IpcContractError);
});

test("M1-D4 run timing fields, duration and run/log filters come from persisted values", () => {
  const completed = {
    ...D6_RUN,
    workflow_run_id: "run-m0-0000000000000001-1",
    state: "completed",
    started_at: "2026-12-18T10:00:00Z",
    ended_at: "2026-12-18T10:00:01Z",
  };
  assert.deepEqual(asWorkflowRun(completed), completed);
  assert.deepEqual(asWorkflowRun({ ...D6_RUN, started_at: null, ended_at: null }), {
    ...D6_RUN,
    started_at: null,
    ended_at: null,
  });
  assert.throws(() => asWorkflowRun({ ...D6_RUN, started_at: 123 }), IpcContractError);
  assert.throws(() => asWorkflowRun({ ...D6_RUN, ended_at: false }), IpcContractError);
  assert.equal(runDurationMs(completed), 1000);
  assert.equal(formatRunDuration(completed), "1.0s");
  assert.equal(
    formatRunDuration({
      started_at: "2026-12-18T10:00:00Z",
      ended_at: "2026-12-18T10:00:00.820Z",
    }),
    "820ms",
  );
  assert.equal(
    formatRunDuration({
      started_at: "2026-12-18T10:00:00Z",
      ended_at: "2026-12-18T10:01:05Z",
    }),
    "1m 05s",
  );
  assert.equal(
    formatRunDuration({
      started_at: "2026-12-18T10:00:02Z",
      ended_at: "2026-12-18T10:00:01Z",
    }),
    null,
  );
  assert.equal(
    formatRunDuration({ started_at: "not-a-time", ended_at: "2026-12-18T10:00:01Z" }),
    null,
  );
  assert.equal(formatRunDuration({ started_at: "2026-12-18T10:00:00Z", ended_at: null }), null);
  assert.equal(formatRunDuration({}), null);
  assert.equal(formatRunState("failed"), "失败");
  assert.equal(formatRunState("running"), "运行中");
  assert.equal(formatRunState("completed"), "完成");

  const failed = { ...D6_RUN, workflow_run_id: "run-2", state: "failed" };
  const running = { ...D6_RUN, workflow_run_id: "run-3", state: "running" };
  const created = { ...D6_RUN, workflow_run_id: "run-4", state: "created" };
  const runs = [completed, failed, running, created];
  assert.deepEqual(
    filterWorkflowRuns(runs, "completed").map((run) => run.workflow_run_id),
    ["run-m0-0000000000000001-1"],
  );
  assert.deepEqual(
    filterWorkflowRuns(runs, "failed").map((run) => run.workflow_run_id),
    ["run-2"],
  );
  assert.deepEqual(
    filterWorkflowRuns(runs, "running").map((run) => run.workflow_run_id),
    ["run-3", "run-4"],
  );
  assert.deepEqual(filterWorkflowRuns(runs, "all"), runs);

  const completedLog = {
    ...D6_LOG,
    event_type: "acp.prompt.completed",
    payload_json: { assistant_text: "ok" },
  };
  const failedLog = {
    ...D6_LOG,
    record_id: "log-0000000000000002",
    seq: 2,
    event_type: "acp.prompt.failed",
    payload_json: { error: "ACP server error -32000: boom" },
  };
  const logs = [completedLog, failedLog];
  assert.deepEqual(filterExecutionLogs(logs, "failed"), [failedLog]);
  assert.deepEqual(filterExecutionLogs(logs, "completed"), [completedLog]);
  assert.deepEqual(filterExecutionLogs(logs, "all"), logs);
  assert.equal(executionLogError(failedLog), "ACP server error -32000: boom");
  assert.equal(executionLogError(completedLog), null);
});

const M2_ASSET = {
  asset_id: "role-0000000000000001",
  version_id: "role-v1-0000000000000001",
  status: "draft",
  deprecated_at: null,
  deprecated_by: null,
  superseded_by_version_id: null,
  asset_type: "role",
  version: 1,
};

const M2_EMPLOYEE = {
  employee_id: "employee-0000000000000001",
  display_name: "Ada",
  status: "active",
  role_ids: ["role-0000000000000001"],
  version: 1,
};

test("M2-D3 workflow commands validate and send snake_case args", async () => {
  const validation = { valid: true, errors: [], warnings: [] };
  assert.deepEqual(asValidationResult(validation), validation);
  assert.throws(() => asValidationResult({ valid: true, errors: [], warnings: [], extra: 1 }), IpcContractError);
  assert.throws(() => asValidationResult({ valid: "yes", errors: [], warnings: [] }), IpcContractError);
  assert.throws(() => asValidationResult({ valid: true, errors: [1], warnings: [] }), IpcContractError);
  assert.ok(ALLOWED_COMMANDS.includes("workflow.create"));
  assert.ok(ALLOWED_COMMANDS.includes("workflow.validate"));

  const seen: { command: string; args: Record<string, unknown> }[] = [];
  const client = createIpcClient(async (command, args) => {
    seen.push({ command, args });
    if (command === "workflow.validate") return validation;
    if (command === "workflow.list") return { items: [M2_ASSET] };
    return M2_ASSET;
  });

  await client.createWorkflow({
    name: "Minimal Delivery Flow",
    description: "plan then review",
    nodes: [
      { nodeKey: "plan", title: "Plan work", nodeType: "agent_task" },
      { nodeKey: "review", title: "Review work", nodeType: "human_task" },
    ],
    edges: [{ fromNodeKey: "plan", toNodeKey: "review" }],
    idempotencyKey: "m2-wf-1",
  });
  const createCall = seen[0]!;
  assert.equal(createCall.command, "workflow.create");
  assert.equal(createCall.args["name"], "Minimal Delivery Flow");
  assert.deepEqual(createCall.args["nodes"], [
    { node_key: "plan", title: "Plan work", node_type: "agent_task" },
    { node_key: "review", title: "Review work", node_type: "human_task" },
  ]);
  assert.deepEqual(createCall.args["edges"], [{ from_node_key: "plan", to_node_key: "review" }]);
  assert.equal(createCall.args["idempotency_key"], "m2-wf-1");

  await client.listWorkflows({ pageSize: 10 });
  assert.equal(seen[1]!.command, "workflow.list");
  await client.getWorkflow(M2_ASSET.asset_id);
  assert.equal(seen[2]!.command, "workflow.get");
  const result = await client.validateWorkflow(M2_ASSET.asset_id);
  assert.equal(result.valid, true);
  assert.equal(seen[3]!.command, "workflow.validate");
  assert.equal(seen[3]!.args["id"], M2_ASSET.asset_id);
  await client.publishWorkflow({
    assetId: M2_ASSET.asset_id,
    draftVersionId: M2_ASSET.version_id,
    idempotencyKey: "m2-wf-pub",
  });
  assert.equal(seen[4]!.command, "workflow.publish");

  const calls = seen.length;
  await assert.rejects(
    () => client.createWorkflow({ name: "X", nodes: [], edges: [], idempotencyKey: "k" }),
    IpcContractError,
  );
  await assert.rejects(
    () => client.createWorkflow({ name: "", nodes: [{ nodeKey: "a", title: "a", nodeType: "agent_task" }], edges: [], idempotencyKey: "k" }),
    IpcContractError,
  );
  await assert.rejects(() => client.validateWorkflow(""), IpcContractError);
  assert.equal(seen.length, calls, "invalid inputs never reach the transport");
});

test("M2-D2 team and employee commands validate and send snake_case args", async () => {
  assert.deepEqual(asEmployee(M2_EMPLOYEE), M2_EMPLOYEE);
  assert.deepEqual(asEmployeeList({ items: [M2_EMPLOYEE], next_cursor: null }), {
    items: [M2_EMPLOYEE],
    next_cursor: null,
  });
  assert.throws(() => asEmployee({ ...M2_EMPLOYEE, role_ids: "role-1" }), IpcContractError);
  assert.throws(() => asEmployeeList({ items: [M2_EMPLOYEE], extra: 1 }), IpcContractError);
  assert.deepEqual(asOperationResult({ state: "disabled", message: "employee-1" }), {
    state: "disabled",
    message: "employee-1",
  });
  assert.throws(() => asOperationResult({ state: 1 }), IpcContractError);
  assert.ok(ALLOWED_COMMANDS.includes("team.create"));
  assert.ok(ALLOWED_COMMANDS.includes("employee.disable"));

  const seen: { command: string; args: Record<string, unknown> }[] = [];
  const client = createIpcClient(async (command, args) => {
    seen.push({ command, args });
    if (command === "employee.list") return { items: [M2_EMPLOYEE], next_cursor: null };
    if (command === "employee.create" || command === "employee.get") return M2_EMPLOYEE;
    if (command === "employee.disable") return { state: "disabled", message: M2_EMPLOYEE.employee_id };
    if (command === "team.list") return { items: [M2_ASSET] };
    return M2_ASSET;
  });

  await client.createTeam({
    name: "Core Team",
    description: "minimal team",
    members: [{ employeeId: M2_EMPLOYEE.employee_id, priority: 10, isBackup: false }],
    idempotencyKey: "m2-team-1",
  });
  assert.equal(seen[0]!.command, "team.create");
  assert.equal(seen[0]!.args["name"], "Core Team");
  assert.deepEqual(seen[0]!.args["members"], [
    { employee_id: M2_EMPLOYEE.employee_id, priority: 10, is_backup: false },
  ]);
  assert.equal(seen[0]!.args["idempotency_key"], "m2-team-1");

  const teams = await client.listTeams({ pageSize: 10 });
  assert.equal(teams.items.length, 1);
  assert.equal(seen[1]!.command, "team.list");
  await client.getTeam(M2_ASSET.asset_id);
  assert.equal(seen[2]!.command, "team.get");
  await client.publishTeam({
    assetId: M2_ASSET.asset_id,
    draftVersionId: M2_ASSET.version_id,
    idempotencyKey: "m2-team-pub",
  });
  assert.equal(seen[3]!.command, "team.publish");
  assert.equal(seen[3]!.args["draft_version_id"], M2_ASSET.version_id);

  const created = await client.createEmployee({
    displayName: "Ada",
    skillTags: ["rust"],
    roleIds: ["role-0000000000000001"],
    idempotencyKey: "m2-emp-1",
  });
  assert.equal(created.employee_id, M2_EMPLOYEE.employee_id);
  assert.equal(seen[4]!.command, "employee.create");
  assert.equal(seen[4]!.args["display_name"], "Ada");
  assert.deepEqual(seen[4]!.args["role_ids"], ["role-0000000000000001"]);
  const employees = await client.listEmployees({ pageSize: 5 });
  assert.equal(employees.items.length, 1);
  assert.equal(seen[5]!.command, "employee.list");
  await client.getEmployee(M2_EMPLOYEE.employee_id);
  assert.equal(seen[6]!.command, "employee.get");
  const disabled = await client.disableEmployee({
    id: M2_EMPLOYEE.employee_id,
    idempotencyKey: "m2-emp-dis",
  });
  assert.equal(disabled.state, "disabled");
  assert.equal(seen[7]!.command, "employee.disable");
  assert.equal(seen[7]!.args["idempotency_key"], "m2-emp-dis");

  const calls = seen.length;
  const emptyTeam = await client.createTeam({
    name: "Empty Team",
    members: [],
    idempotencyKey: "m2-team-empty",
  });
  assert.equal(emptyTeam.asset_id, M2_ASSET.asset_id);
  assert.equal(seen.length, calls + 1, "an empty member list is allowed on the wire");
  assert.equal(seen[calls]!.command, "team.create");
  assert.equal(seen[calls]!.args["name"], "Empty Team");
  assert.deepEqual(seen[calls]!.args["members"], []);
  assert.equal(seen[calls]!.args["idempotency_key"], "m2-team-empty");

  const callsAfterEmpty = seen.length;
  await assert.rejects(
    () => client.createTeam({ name: "X", members: [{ employeeId: " " }], idempotencyKey: "k" }),
    IpcContractError,
  );
  await assert.rejects(
    () => client.createEmployee({ displayName: "", idempotencyKey: "k" }),
    IpcContractError,
  );
  await assert.rejects(
    () => client.disableEmployee({ id: "employee-1", idempotencyKey: "" }),
    IpcContractError,
  );
  assert.equal(seen.length, callsAfterEmpty, "invalid inputs never reach the transport");
});

test("M2-D1 role create/list/get/publish validate and send snake_case args", async () => {
  assert.deepEqual(asAsset(M2_ASSET), M2_ASSET);
  assert.deepEqual(asAssetList({ items: [M2_ASSET] }), { items: [M2_ASSET] });
  assert.throws(() => asAsset({ ...M2_ASSET, version: 0 }), IpcContractError);
  assert.throws(() => asAsset({ ...M2_ASSET, deprecated_at: 1 }), IpcContractError);
  assert.throws(() => asAssetList({ items: [M2_ASSET], extra: 1 }), IpcContractError);
  assert.ok(ALLOWED_COMMANDS.includes("role.create"));
  assert.ok(ALLOWED_COMMANDS.includes("role.publish"));

  const seen: { command: string; args: Record<string, unknown> }[] = [];
  const client = createIpcClient(async (command, args) => {
    seen.push({ command, args });
    if (command === "role.list") return { items: [M2_ASSET] };
    return M2_ASSET;
  });
  const created = await client.createRole({
    name: "Reviewer",
    responsibility: "review code",
    skills: ["rust"],
    idempotencyKey: "m2-role-1",
  });
  assert.equal(created.asset_id, M2_ASSET.asset_id);
  const createCall = seen[0]!;
  assert.equal(createCall.command, "role.create");
  assert.equal(createCall.args["name"], "Reviewer");
  assert.equal(createCall.args["responsibility"], "review code");
  assert.deepEqual(createCall.args["skills"], ["rust"]);
  assert.equal(createCall.args["idempotency_key"], "m2-role-1");

  const list = await client.listRoles({ pageSize: 10 });
  assert.equal(list.items.length, 1);
  assert.equal(seen[1]!.command, "role.list");
  assert.equal(seen[1]!.args["page_size"], 10);

  await client.getRole(M2_ASSET.asset_id);
  assert.equal(seen[2]!.command, "role.get");
  assert.equal(seen[2]!.args["id"], M2_ASSET.asset_id);

  await client.publishRole({
    assetId: M2_ASSET.asset_id,
    draftVersionId: M2_ASSET.version_id,
    idempotencyKey: "m2-pub-1",
  });
  assert.equal(seen[3]!.command, "role.publish");
  assert.equal(seen[3]!.args["asset_id"], M2_ASSET.asset_id);
  assert.equal(seen[3]!.args["draft_version_id"], M2_ASSET.version_id);

  const calls = seen.length;
  await assert.rejects(
    () => client.createRole({ name: "", responsibility: "x", idempotencyKey: "k" }),
    IpcContractError,
  );
  await assert.rejects(
    () => client.createRole({ name: "x", responsibility: "y", idempotencyKey: "" }),
    IpcContractError,
  );
  await assert.rejects(() => client.listRoles({ pageSize: 999 }), IpcContractError);
  await assert.rejects(
    () => client.publishRole({ assetId: "", draftVersionId: "v", idempotencyKey: "k" }),
    IpcContractError,
  );
  assert.equal(seen.length, calls, "invalid inputs never reach the transport");
});

test("I2-T01 role.updateDraft validates and sends snake_case args", async () => {
  assert.ok(ALLOWED_COMMANDS.includes("role.updateDraft"));
  const seen: { command: string; args: Record<string, unknown> }[] = [];
  const client = createIpcClient(async (command, args) => {
    seen.push({ command, args });
    return M2_ASSET;
  });
  const updated = await client.updateRoleDraft({
    roleId: M2_ASSET.asset_id,
    expectedVersion: 1,
    draft: { name: "Reviewer v2", skills: ["rust"] },
    idempotencyKey: "m2-role-update-1",
  });
  assert.equal(updated.asset_id, M2_ASSET.asset_id);
  assert.equal(seen[0]!.command, "role.updateDraft");
  assert.equal(seen[0]!.args["role_id"], M2_ASSET.asset_id);
  assert.equal(seen[0]!.args["expected_version"], 1);
  assert.equal(seen[0]!.args["idempotency_key"], "m2-role-update-1");
  assert.deepEqual(seen[0]!.args["draft"], { name: "Reviewer v2", skills: ["rust"] });

  const calls = seen.length;
  await assert.rejects(
    () => client.updateRoleDraft({ roleId: "", expectedVersion: 1, idempotencyKey: "k" }),
    IpcContractError,
  );
  await assert.rejects(
    () => client.updateRoleDraft({ roleId: "r", expectedVersion: 0, idempotencyKey: "k" }),
    IpcContractError,
  );
  await assert.rejects(
    () => client.updateRoleDraft({ roleId: "r", expectedVersion: 1, idempotencyKey: "" }),
    IpcContractError,
  );
  await assert.rejects(
    () =>
      client.updateRoleDraft({
        roleId: "r",
        expectedVersion: 1,
        draft: { responsibility: "  " },
        idempotencyKey: "k",
      }),
    IpcContractError,
  );
  assert.equal(seen.length, calls, "invalid inputs never reach the transport");
});

test("M0-D6 dispatchPrompt/listWorkflowRuns/listExecutionLog validate and send snake_case args", async () => {
  const seen: { command: string; args: Record<string, unknown> }[] = [];
  const client = createIpcClient(async (command, args) => {
    seen.push({ command, args });
    if (command === "execution.dispatchPrompt") return D6_RUN;
    if (command === "workflowRun.list") return { items: [D6_RUN], next_cursor: null };
    return { items: [D6_LOG], next_after_seq: null };
  });
  const run = await client.dispatchPrompt({
    workItemId: "wi-0000000000000001",
    cliId: "cli-buddycn",
    cliPath: "buddycn.cmd",
    prompt: "say hello",
    idempotencyKey: "op-d6-1",
    cwd: "D:/www/Maestro",
    timeoutMs: 30000,
    mode: "async",
  });
  assert.equal(run.workflow_run_id, D6_RUN.workflow_run_id);
  const dispatchCall = seen[0]!;
  assert.equal(dispatchCall.command, "execution.dispatchPrompt");
  assert.equal(dispatchCall.args["work_item_id"], "wi-0000000000000001");
  assert.equal(dispatchCall.args["cli_id"], "cli-buddycn");
  assert.equal(dispatchCall.args["prompt"], "say hello");
  assert.equal(dispatchCall.args["idempotency_key"], "op-d6-1");
  assert.equal(dispatchCall.args["timeout_ms"], 30000);
  assert.equal(dispatchCall.args["mode"], "async");

  const runs = await client.listWorkflowRuns({ workItemId: "wi-0000000000000001", pageSize: 10 });
  assert.equal(runs.items.length, 1);
  assert.equal(seen[1]!.command, "workflowRun.list");
  assert.equal(seen[1]!.args["work_item_id"], "wi-0000000000000001");

  const logs = await client.listExecutionLog({ streamId: "stream-0000000000000001", limit: 10 });
  assert.equal(logs.items.length, 1);
  assert.equal(seen[2]!.command, "executionLog.list");
  assert.equal(seen[2]!.args["stream_id"], "stream-0000000000000001");

  const calls = seen.length;
  await assert.rejects(
    () => client.dispatchPrompt({ workItemId: "wi-1", cliId: "c", cliPath: "p", prompt: "", idempotencyKey: "k" }),
    IpcContractError,
  );
  await assert.rejects(
    () =>
      client.dispatchPrompt({
        workItemId: "wi-1",
        cliId: "c",
        cliPath: "p",
        prompt: "hi",
        idempotencyKey: "k",
        mode: "background" as unknown as "async",
      }),
    IpcContractError,
  );
  await assert.rejects(() => client.listExecutionLog({ streamId: "" }), IpcContractError);
  assert.equal(seen.length, calls, "invalid D6 inputs never reach the transport");
});

// M1 D2: a failed dispatch surfaces the persisted readable error text only.
test("M1-D2 latestExecutionFailure reads the newest acp.prompt.failed payload", () => {
  assert.equal(latestExecutionFailure([]), null);
  const completedOnly = [D6_LOG];
  assert.equal(latestExecutionFailure(completedOnly), null);

  const olderFail = {
    ...D6_LOG,
    record_id: "log-0000000000000002",
    event_type: "acp.prompt.failed",
    seq: 1,
    payload_json: { error: "older failure" },
  };
  const newestFail = {
    ...D6_LOG,
    record_id: "log-0000000000000003",
    event_type: "acp.prompt.failed",
    seq: 2,
    payload_json: { error: "ACP session timed out after 3000ms" },
  };
  const failure = latestExecutionFailure([D6_LOG, olderFail, newestFail]);
  assert.deepEqual(failure, {
    record_id: "log-0000000000000003",
    error: "ACP session timed out after 3000ms",
    occurred_at: D6_LOG.occurred_at,
  });
  const blank = latestExecutionFailure([{ ...newestFail, payload_json: {} }]);
  assert.equal(blank?.error, "执行失败（无错误详情）");
});

// M0 D7: recovery reads only real acp.prompt.completed payload fields; nothing
// is synthesized, and the newest completion (highest seq) wins.
test("M0-D7 latestAssistantOutput recovers a real completion and picks the newest seq", () => {
  const empty = asExecutionLogList({ items: [], next_after_seq: null });
  assert.equal(latestAssistantOutput(empty.items), null);

  const older = {
    ...D6_LOG,
    seq: 1,
    payload_json: { assistant_text: "first answer", session_id: "s1", stop_reason: "end_turn" },
  };
  const newest = {
    ...D6_LOG,
    seq: 4,
    record_id: "log-0000000000000004",
    payload_json: {
      assistant_text: "second answer",
      session_id: "s2",
      stop_reason: "end_turn",
      prompt: "hello",
    },
  };
  const parsed = asExecutionLogList({ items: [older, newest], next_after_seq: null });
  const recovered = latestAssistantOutput(parsed.items);
  assert.notEqual(recovered, null);
  assert.equal(recovered?.assistant_text, "second answer");
  assert.equal(recovered?.session_id, "s2");
  assert.equal(recovered?.stop_reason, "end_turn");
  assert.equal(recovered?.work_item_id, D6_LOG.work_item_id);
  assert.equal(recovered?.workflow_run_id, D6_LOG.workflow_run_id);
});

test("F2 latestAssistantOutput surfaces refusal detail separately from answer text", () => {
  const refusal = {
    ...D6_LOG,
    payload_json: {
      assistant_text: "",
      stop_reason: "refusal",
      error_message: "agent-harness session/prompt error: Internal error (code=-32603)",
    },
  };
  const recovered = latestAssistantOutput([refusal]);
  assert.equal(
    recovered?.error_message,
    "agent-harness session/prompt error: Internal error (code=-32603)",
  );
  assert.equal(recovered?.assistant_text, "");
  const malformed = { ...D6_LOG, payload_json: { error_message: 42 } };
  assert.equal(latestAssistantOutput([malformed])?.error_message, null);
});

test("M0-D7 latestAssistantOutput ignores non-completion events and non-string fields", () => {
  const notCompletion = {
    ...D6_LOG,
    event_type: "workflow.run.state.changed",
    payload_json: { assistant_text: "should not surface" },
  };
  assert.equal(latestAssistantOutput([notCompletion]), null);

  const malformed = {
    ...D6_LOG,
    payload_json: { assistant_text: 42, session_id: null },
  };
  const recovered = latestAssistantOutput([malformed]);
  assert.equal(recovered?.assistant_text, null);
  assert.equal(recovered?.session_id, null);
});

// M0 D8: the board state switch rides on the registered command surface and
// maps persisted statuses onto the three columns.
test("M0-D8 workItem.setStatus is registered in ALLOWED_COMMANDS", () => {
  assert.equal((ALLOWED_COMMANDS as readonly string[]).includes("workItem.setStatus"), true);
});

test("M0-D8 boardColumnForStatus maps real statuses to three columns", () => {
  assert.equal(boardColumnForStatus("draft"), "todo");
  assert.equal(boardColumnForStatus("ready_to_run"), "todo");
  assert.equal(boardColumnForStatus("running"), "doing");
  assert.equal(boardColumnForStatus("waiting_human"), "doing");
  assert.equal(boardColumnForStatus("accepted"), "done");
  assert.equal(boardColumnForStatus("delivered"), "done");
  assert.equal(boardColumnForStatus("cancelled"), "done");
  assert.equal(boardColumnForStatus("future_status"), "todo");
});

test("M0-D8 setWorkItemStatus validates locally and sends snake_case wire args", async () => {
  const seen: { command: string; args: Record<string, unknown> }[] = [];
  const client = createIpcClient(async (command, args) => {
    seen.push({ command, args });
    return { ...WORK_ITEM, status: "running" };
  });
  const updated = await client.setWorkItemStatus({
    workItemId: WORK_ITEM.work_item_id,
    status: "running",
    idempotencyKey: "op-d8-status-1",
  });
  assert.equal(updated.status, "running");
  assert.equal(seen.length, 1);
  assert.equal(seen[0]!.command, "workItem.setStatus");
  assert.equal(seen[0]!.args["work_item_id"], WORK_ITEM.work_item_id);
  assert.equal(seen[0]!.args["status"], "running");
  assert.equal(seen[0]!.args["idempotency_key"], "op-d8-status-1");

  const calls = seen.length;
  await assert.rejects(
    () =>
      client.setWorkItemStatus({
        workItemId: WORK_ITEM.work_item_id,
        status: "delivered" as never,
        idempotencyKey: "k",
      }),
    IpcContractError,
  );
  await assert.rejects(
    () =>
      client.setWorkItemStatus({
        workItemId: WORK_ITEM.work_item_id,
        status: "running",
        idempotencyKey: "   ",
      }),
    IpcContractError,
  );
  await assert.rejects(
    () =>
      client.setWorkItemStatus({
        workItemId: " ",
        status: "running",
        idempotencyKey: "k",
      }),
    IpcContractError,
  );
  assert.equal(seen.length, calls, "invalid inputs never reach the transport");
});

// M2 D4: iteration.* and developmentTask.* ride on the registered command
// surface and parse strictly against the contract 1.7.0 $defs.
test("M2-D4 iteration and development task commands validate and send snake_case args", async () => {
  const iteration = {
    iteration_id: "it-fixture",
    work_item_id: "wi-fixture",
    iteration_no: 1,
    name: "Iteration 1",
    status: "draft",
    exit_criteria: ["tasks claimable"],
  };
  const task = {
    development_task_id: "dt-fixture",
    iteration_id: "it-fixture",
    task_key: "T-1",
    title: "Define flow",
    status: "ready",
    revision_no: 1,
  };
  const batch = {
    created_task_ids: ["dt-fixture"],
    validation: { valid: true, errors: [], warnings: [] },
  };
  const claim = {
    claim_id: "cl-fixture",
    state: "active",
    expires_at: "2027-01-06T00:10:00Z",
    development_task_id: "dt-fixture",
    employee_id: "employee-fixture",
    task_status: "claimed",
  };
  const detail = {
    task,
    dependencies: [{ development_task_id: "dt-a", task_key: "T-0" }],
    claims: [{ claim_id: "cl-fixture", state: "active", employee_id: "employee-fixture" }],
    executions: [],
  };

  assert.deepEqual(asIteration(iteration), iteration);
  assert.deepEqual(asIterationList({ items: [iteration] }), { items: [iteration] });
  assert.throws(() => asIteration({ ...iteration, exit_criteria: "x" }), IpcContractError);
  assert.throws(() => asIteration({ ...iteration, iteration_no: 0 }), IpcContractError);
  assert.deepEqual(asDevelopmentTask(task), task);
  assert.deepEqual(asDevelopmentTaskList({ items: [task] }), { items: [task] });
  assert.throws(() => asDevelopmentTask({ ...task, revision_no: 0 }), IpcContractError);
  assert.deepEqual(asDevelopmentTaskBatchResult(batch), batch);
  assert.throws(() => asDevelopmentTaskBatchResult({ ...batch, extra: 1 }), IpcContractError);
  assert.deepEqual(asClaim(claim), claim);
  assert.throws(() => asClaim({ claim_id: "cl", state: 1 }), IpcContractError);
  assert.deepEqual(asDevelopmentTaskDetail(detail), detail);
  assert.throws(() => asDevelopmentTaskDetail({ ...detail, extra: 1 }), IpcContractError);

  for (const command of [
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
  ] as const) {
    assert.equal((ALLOWED_COMMANDS as readonly string[]).includes(command), true);
  }

  const seen: { command: string; args: Record<string, unknown> }[] = [];
  const client = createIpcClient(async (command, args) => {
    seen.push({ command, args });
    if (command === "iteration.list") return { items: [iteration] };
    if (command === "iteration.create" || command === "iteration.get" || command === "iteration.transition") {
      return { ...iteration, status: command === "iteration.create" ? "draft" : "planned" };
    }
    if (command === "developmentTask.createBatch") return batch;
    if (command === "developmentTask.list") return { items: [task] };
    if (command === "developmentTask.get") return detail;
    if (command === "developmentTask.claim") return claim;
    if (command === "developmentTask.transition") return { ...task, status: "in_progress" };
    if (command === "developmentTask.releaseClaim") return { state: "released", message: "cl-fixture" };
    throw new Error(`unexpected command ${command}`);
  });

  await client.createIteration({
    workItemId: "wi-fixture",
    workItemRevisionId: "wir-fixture",
    name: "Iteration 1",
    goal: "Deliver the minimal flow",
    exitCriteria: ["tasks claimable"],
    idempotencyKey: "m2-d4-it",
  });
  assert.equal(seen[0]!.command, "iteration.create");
  assert.equal(seen[0]!.args["work_item_id"], "wi-fixture");
  assert.equal(seen[0]!.args["work_item_revision_id"], "wir-fixture");
  assert.deepEqual(seen[0]!.args["exit_criteria"], ["tasks claimable"]);
  assert.equal(seen[0]!.args["idempotency_key"], "m2-d4-it");

  await client.listIterations({ pageSize: 5 });
  assert.equal(seen[1]!.command, "iteration.list");
  assert.equal(seen[1]!.args["page_size"], 5);
  await client.getIteration("it-fixture");
  assert.equal(seen[2]!.command, "iteration.get");
  assert.equal(seen[2]!.args["id"], "it-fixture");
  await client.transitionIteration({
    id: "it-fixture",
    targetState: "planned",
    expectedVersion: 1,
    idempotencyKey: "m2-d4-it-t1",
  });
  assert.equal(seen[3]!.command, "iteration.transition");
  assert.equal(seen[3]!.args["target_state"], "planned");
  assert.equal(seen[3]!.args["expected_version"], 1);

  const batchResult = await client.createTaskBatch({
    workItemId: "wi-fixture",
    iterationId: "it-fixture",
    tasks: [
      {
        taskKey: "T-1",
        title: "Define flow",
        iterationId: "it-fixture",
        acceptanceCriteria: ["flow defined"],
        estimatePoints: 3,
        dependencyTaskKeys: [],
      },
    ],
    idempotencyKey: "m2-d4-batch",
  });
  assert.deepEqual(batchResult.created_task_ids, ["dt-fixture"]);
  assert.equal(seen[4]!.command, "developmentTask.createBatch");
  assert.equal(seen[4]!.args["work_item_id"], "wi-fixture");
  assert.equal(seen[4]!.args["iteration_id"], "it-fixture");
  assert.deepEqual(seen[4]!.args["tasks"], [
    {
      task_key: "T-1",
      title: "Define flow",
      iteration_id: "it-fixture",
      acceptance_criteria: ["flow defined"],
      dependency_task_keys: [],
      estimate_points: 3,
    },
  ]);

  await client.listDevelopmentTasks({ iterationId: "it-fixture", state: "ready" });
  assert.equal(seen[5]!.command, "developmentTask.list");
  assert.equal(seen[5]!.args["iteration_id"], "it-fixture");
  assert.equal(seen[5]!.args["state"], "ready");
  await client.getDevelopmentTask("dt-fixture");
  assert.equal(seen[6]!.command, "developmentTask.get");
  const claimed = await client.claimTask({
    developmentTaskId: "dt-fixture",
    employeeId: "employee-fixture",
    ttlSeconds: 600,
    idempotencyKey: "m2-d4-claim",
  });
  assert.equal(claimed.claim_id, "cl-fixture");
  assert.equal(seen[7]!.command, "developmentTask.claim");
  assert.equal(seen[7]!.args["development_task_id"], "dt-fixture");
  assert.equal(seen[7]!.args["employee_id"], "employee-fixture");
  assert.equal(seen[7]!.args["ttl_seconds"], 600);
  await client.transitionTask({
    id: "dt-fixture",
    targetState: "in_progress",
    expectedVersion: 1,
    idempotencyKey: "m2-d4-task-t1",
  });
  assert.equal(seen[8]!.command, "developmentTask.transition");
  assert.equal(seen[8]!.args["target_state"], "in_progress");
  await client.releaseClaim({ id: "cl-fixture", idempotencyKey: "m2-d4-release" });
  assert.equal(seen[9]!.command, "developmentTask.releaseClaim");
  assert.equal(seen[9]!.args["id"], "cl-fixture");
  assert.equal(seen[9]!.args["idempotency_key"], "m2-d4-release");

  const calls = seen.length;
  await assert.rejects(
    () =>
      client.createIteration({
        workItemId: "wi-fixture",
        workItemRevisionId: "wir-fixture",
        name: "Iteration 1",
        goal: "G",
        exitCriteria: [],
        idempotencyKey: "k",
      }),
    IpcContractError,
  );
  await assert.rejects(
    () =>
      client.createTaskBatch({
        workItemId: "wi-fixture",
        iterationId: "it-fixture",
        tasks: [],
        idempotencyKey: "k",
      }),
    IpcContractError,
  );
  await assert.rejects(
    () =>
      client.createTaskBatch({
        workItemId: "wi-fixture",
        iterationId: "it-fixture",
        tasks: [
          {
            taskKey: "T-1",
            title: "Define flow",
            iterationId: "other-it",
            acceptanceCriteria: ["x"],
          },
        ],
        idempotencyKey: "k",
      }),
    IpcContractError,
  );
  await assert.rejects(
    () =>
      client.createTaskBatch({
        workItemId: "wi-fixture",
        iterationId: "it-fixture",
        tasks: [
          {
            taskKey: "T-1",
            title: "Define flow",
            iterationId: "it-fixture",
            acceptanceCriteria: ["x"],
            estimatePoints: 22,
          },
        ],
        idempotencyKey: "k",
      }),
    IpcContractError,
  );
  await assert.rejects(
    () => client.claimTask({ developmentTaskId: "dt-fixture", employeeId: "", idempotencyKey: "k" }),
    IpcContractError,
  );
  await assert.rejects(
    () =>
      client.claimTask({
        developmentTaskId: "dt-fixture",
        employeeId: "employee-fixture",
        ttlSeconds: 0,
        idempotencyKey: "k",
      }),
    IpcContractError,
  );
  await assert.rejects(
    () =>
      client.transitionTask({
        id: "dt-fixture",
        targetState: "in_progress",
        expectedVersion: 0,
        idempotencyKey: "k",
      }),
    IpcContractError,
  );
  await assert.rejects(() => client.releaseClaim({ id: "", idempotencyKey: "k" }), IpcContractError);
  assert.equal(seen.length, calls, "invalid inputs never reach the transport");
});

test("M3-D1 repository and workspace commands validate and send snake_case args", async () => {
  const seen: { command: string; args: Record<string, unknown> }[] = [];
  const repository = {
    repository_id: "repo-fixture-1",
    project_id: "project-m0",
    name: "Sample repo",
    canonical_root: "/tmp/sample-repo",
    default_branch: "main",
    git_available: true,
  };
  const workspace = {
    workspace_id: "ws-fixture-1",
    canonical_path: "/tmp/worktrees/ws-fixture-1",
    branch_name: "maestro/ws-fixture-1",
    dirty_state: "clean",
    lease_state: "held",
  };
  const client = createIpcClient(async (command, args) => {
    seen.push({ command, args });
    if (command === "repository.add" || command === "repository.get") return repository;
    if (command === "repository.list") {
      return { items: [repository], next_cursor: null };
    }
    if (command === "workspace.create" || command === "workspace.get") return workspace;
    if (command === "workspace.list") {
      return { items: [workspace], next_cursor: null };
    }
    if (command === "workspace.capture") {
      return { dirty_state: "dirty", head_commit: "abc123", lease_state: "held" };
    }
    if (command === "workspace.remove") {
      return { state: "removed", message: "worktree removed" };
    }
    throw new Error(`unexpected command ${command}`);
  });

  const added = await client.createRepository({
    projectId: "project-m0",
    canonicalRoot: "/tmp/sample-repo",
    name: "Sample repo",
    idempotencyKey: "m3-d1-repo",
  });
  assert.equal(added.repository_id, "repo-fixture-1");
  assert.equal(seen[0]!.command, "repository.add");
  assert.equal(seen[0]!.args["project_id"], "project-m0");
  assert.equal(seen[0]!.args["canonical_root"], "/tmp/sample-repo");
  assert.equal(seen[0]!.args["idempotency_key"], "m3-d1-repo");

  await client.listRepositories({ projectId: "project-m0" });
  assert.equal(seen[1]!.command, "repository.list");
  await client.getRepository("repo-fixture-1");
  assert.equal(seen[2]!.command, "repository.get");

  const created = await client.createWorkspace({
    nodeTaskId: "dt-fixture-1",
    repositoryId: "repo-fixture-1",
    baseCommit: "abc123",
    workspaceType: "git_worktree",
    idempotencyKey: "m3-d1-ws",
  });
  assert.equal(created.workspace_id, "ws-fixture-1");
  assert.equal(seen[3]!.command, "workspace.create");
  assert.equal(seen[3]!.args["node_task_id"], "dt-fixture-1");
  assert.equal(seen[3]!.args["workspace_type"], "git_worktree");
  await client.listWorkspaces({ nodeTaskId: "nt-dt-fixture-1" });
  assert.equal(seen[4]!.command, "workspace.list");
  assert.equal(seen[4]!.args["node_task_id"], "nt-dt-fixture-1");
  await client.getWorkspace("ws-fixture-1");
  assert.equal(seen[5]!.command, "workspace.get");
  const captured = await client.captureWorkspace({
    workspaceId: "ws-fixture-1",
    idempotencyKey: "m3-d1-capture",
  });
  assert.equal(captured.dirty_state, "dirty");
  assert.equal(seen[6]!.command, "workspace.capture");
  const removed = await client.removeWorkspace({
    workspaceId: "ws-fixture-1",
    confirmNoActiveAttempt: true,
    idempotencyKey: "m3-d1-remove",
  });
  assert.equal(removed.state, "removed");
  assert.equal(seen[7]!.command, "workspace.remove");
  assert.equal(seen[7]!.args["confirm_no_active_attempt"], true);

  const calls = seen.length;
  await assert.rejects(
    () => client.createRepository({ projectId: "", canonicalRoot: "/x", idempotencyKey: "k" }),
    IpcContractError,
  );
  await assert.rejects(
    () =>
      client.createWorkspace({
        nodeTaskId: "dt-fixture-1",
        repositoryId: "repo-fixture-1",
        baseCommit: "",
        idempotencyKey: "k",
      }),
    IpcContractError,
  );
  await assert.rejects(
    () =>
      client.removeWorkspace({
        workspaceId: "ws-fixture-1",
        confirmNoActiveAttempt: false as unknown as true,
        idempotencyKey: "k",
      }),
    IpcContractError,
  );
  assert.equal(seen.length, calls, "invalid inputs never reach the transport");
});

test("M3-D2 artifact and handoff commands validate and send snake_case args", async () => {
  const seen: { command: string; args: Record<string, unknown> }[] = [];
  const hash = "a".repeat(64);
  const artifact = {
    artifact_id: "art-fixture-1",
    project_id: "project-m0",
    artifact_type: "doc",
    name: "Report",
    uri: "/tmp/report.md",
    relative_path: null,
    version_no: 1,
    content_hash: hash,
    size_bytes: 12,
    media_type: null,
    metadata: { origin: "test" },
    created_at: "2026-12-18T00:00:00.000Z",
  };
  const handoff = {
    handoff_id: "ho-fixture-1",
    source_node_task_id: "nt-a",
    target_node_task_id: "nt-b",
    state: "created",
    payload: { summary: "handoff" },
    expires_at: null,
    created_at: "2026-12-18T00:00:00.000Z",
    accepted_at: null,
    consumed_at: null,
  };
  const client = createIpcClient(async (command, args) => {
    seen.push({ command, args });
    switch (command) {
      case "artifact.register":
      case "artifact.get":
        return artifact;
      case "artifact.list":
        return { items: [artifact] };
      case "artifact.open":
        return { state: "opened", message: "/tmp/report.md" };
      case "handoff.list":
        return { items: [handoff], next_cursor: null };
      case "handoff.get":
        return handoff;
      case "handoff.accept":
        return { ...handoff, state: "accepted", accepted_at: "2026-12-18T00:00:01.000Z" };
      case "handoff.consume":
        return { ...handoff, state: "consumed", consumed_at: "2026-12-18T00:00:02.000Z" };
      default:
        throw new Error(`unexpected command ${command}`);
    }
  });

  const registered = await client.registerArtifact({
    projectId: "project-m0",
    artifactType: "doc",
    name: "Report",
    uri: "/tmp/report.md",
    contentHash: hash,
    relativePath: "report.md",
    mediaType: "text/markdown",
    metadata: { origin: "test" },
    idempotencyKey: "m3-d2-art",
  });
  assert.equal(registered.artifact_id, "art-fixture-1");
  assert.equal(seen[0]!.command, "artifact.register");
  assert.equal(seen[0]!.args["artifact_type"], "doc");
  assert.equal(seen[0]!.args["content_hash"], hash);
  assert.equal(seen[0]!.args["idempotency_key"], "m3-d2-art");
  assert.deepEqual(seen[0]!.args["metadata"], { origin: "test" });

  await client.listArtifacts({ artifactType: "doc" });
  assert.equal(seen[1]!.command, "artifact.list");
  assert.equal(seen[1]!.args["artifact_type"], "doc");
  await client.getArtifact("art-fixture-1");
  assert.equal(seen[2]!.command, "artifact.get");
  assert.equal(seen[2]!.args["id"], "art-fixture-1");
  const opened = await client.openArtifact({ artifactId: "art-fixture-1" });
  assert.equal(opened.state, "opened");
  assert.equal(seen[3]!.command, "artifact.open");
  assert.equal(seen[3]!.args["artifact_id"], "art-fixture-1");
  assert.equal("idempotency_key" in seen[3]!.args, false);

  const listed = await client.listHandoffs({ state: "created", nodeTaskId: "nt-b" });
  assert.equal(listed.items.length, 1);
  assert.equal(seen[4]!.command, "handoff.list");
  assert.equal(seen[4]!.args["state"], "created");
  assert.equal(seen[4]!.args["node_task_id"], "nt-b");
  await client.getHandoff("ho-fixture-1");
  assert.equal(seen[5]!.command, "handoff.get");
  const accepted = await client.acceptHandoff({
    handoffId: "ho-fixture-1",
    idempotencyKey: "m3-d2-acc",
  });
  assert.equal(accepted.state, "accepted");
  assert.equal(seen[6]!.command, "handoff.accept");
  assert.equal(seen[6]!.args["handoff_id"], "ho-fixture-1");
  const consumed = await client.consumeHandoff({
    handoffId: "ho-fixture-1",
    idempotencyKey: "m3-d2-con",
  });
  assert.equal(consumed.state, "consumed");
  assert.equal(seen[7]!.command, "handoff.consume");

  const calls = seen.length;
  await assert.rejects(
    () =>
      client.registerArtifact({
        projectId: "project-m0",
        artifactType: "doc",
        name: "x",
        uri: "/tmp/x",
        contentHash: "short",
        idempotencyKey: "k",
      }),
    IpcContractError,
  );
  await assert.rejects(
    () => client.acceptHandoff({ handoffId: "", idempotencyKey: "k" }),
    IpcContractError,
  );
  assert.equal(seen.length, calls, "invalid inputs never reach the transport");
});

test("M3-D3 defect and rework commands validate and send snake_case args", async () => {
  const seen: { command: string; args: Record<string, unknown> }[] = [];
  const hash = "b".repeat(64);
  const defect = {
    defect_id: "df-fixture-1",
    status: "open",
    work_item_id: "wi-1",
    qa_node_task_id: "nt-qa",
    title: "Broken retry",
    description: "retry loop hangs",
    severity: "major",
    test_commit_hash: hash,
    reproduction_steps: ["run retry", "observe hang"],
    evidence_artifact_ids: ["art-1"],
    created_at: "2026-12-18T00:00:00.000Z",
    updated_at: "2026-12-18T00:00:00.000Z",
  };
  const cycle = {
    rework_cycle_id: "rw-fixture-1",
    defect_id: "df-fixture-1",
    workflow_run_id: "run-1",
    development_task_id: "dt-1",
    state: "opened",
    round_no: 1,
    execution_node_task_id: "nt-dev",
    qa_retest_node_task_id: "nt-qa",
    resolution_note: null,
    closed_at: null,
    version: 1,
    created_at: "2026-12-18T00:00:00.000Z",
    updated_at: "2026-12-18T00:00:00.000Z",
  };
  const client = createIpcClient(async (command, args) => {
    seen.push({ command, args });
    switch (command) {
      case "defect.create":
        return defect;
      case "defect.list":
        return { items: [defect] };
      case "defect.get":
      case "defect.triage":
        return defect;
      case "rework.createCycle":
        return cycle;
      case "rework.list":
        return { items: [cycle], next_cursor: null };
      case "rework.get":
        return cycle;
      case "rework.transition":
        return { ...cycle, state: "assigned", version: 2 };
      default:
        throw new Error(`unexpected command ${command}`);
    }
  });

  const created = await client.createDefect({
    qaNodeTaskId: "nt-qa",
    title: "Broken retry",
    description: "retry loop hangs",
    severity: "major",
    testCommitHash: hash,
    reproductionSteps: ["run retry", "observe hang"],
    evidenceArtifactIds: ["art-1"],
    idempotencyKey: "m3-d3-defect",
  });
  assert.equal(created.defect_id, "df-fixture-1");
  assert.equal(seen[0]!.command, "defect.create");
  assert.equal(seen[0]!.args["qa_node_task_id"], "nt-qa");
  assert.equal(seen[0]!.args["test_commit_hash"], hash);
  assert.equal(seen[0]!.args["idempotency_key"], "m3-d3-defect");
  assert.deepEqual(seen[0]!.args["reproduction_steps"], ["run retry", "observe hang"]);
  assert.deepEqual(seen[0]!.args["evidence_artifact_ids"], ["art-1"]);

  const defects = await client.listDefects({ status: "open", severity: "major" });
  assert.equal(defects.items.length, 1);
  assert.equal(seen[1]!.command, "defect.list");
  assert.equal(seen[1]!.args["status"], "open");
  assert.equal(seen[1]!.args["severity"], "major");
  await client.getDefect("df-fixture-1");
  assert.equal(seen[2]!.command, "defect.get");
  assert.equal(seen[2]!.args["id"], "df-fixture-1");
  const triaged = await client.triageDefect({
    defectId: "df-fixture-1",
    targetDevelopmentTaskId: "dt-1",
    idempotencyKey: "m3-d3-triage",
  });
  assert.equal(triaged.defect_id, "df-fixture-1");
  assert.equal(seen[3]!.command, "defect.triage");
  assert.equal(seen[3]!.args["target_development_task_id"], "dt-1");

  await client.createReworkCycle({
    defectId: "df-fixture-1",
    developmentTaskId: "dt-1",
    idempotencyKey: "m3-d3-rework",
  });
  assert.equal(seen[4]!.command, "rework.createCycle");
  assert.equal(seen[4]!.args["development_task_id"], "dt-1");
  assert.equal(seen[4]!.args["idempotency_key"], "m3-d3-rework");
  const cycles = await client.listReworkCycles({ pageSize: 50, state: "opened" });
  assert.equal(cycles.items.length, 1);
  assert.equal(seen[5]!.command, "rework.list");
  assert.equal(seen[5]!.args["page_size"], 50);
  assert.equal(seen[5]!.args["state"], "opened");
  await client.getReworkCycle("rw-fixture-1");
  assert.equal(seen[6]!.command, "rework.get");
  assert.equal(seen[6]!.args["id"], "rw-fixture-1");
  const moved = await client.transitionReworkCycle({
    reworkCycleId: "rw-fixture-1",
    targetState: "assigned",
    expectedVersion: 1,
    resolutionNote: "fix",
    idempotencyKey: "m3-d3-move",
  });
  assert.equal(moved.state, "assigned");
  assert.equal(seen[7]!.command, "rework.transition");
  assert.equal(seen[7]!.args["rework_cycle_id"], "rw-fixture-1");
  assert.equal(seen[7]!.args["target_state"], "assigned");
  assert.equal(seen[7]!.args["expected_version"], 1);
  assert.equal(seen[7]!.args["resolution_note"], "fix");

  const calls = seen.length;
  await assert.rejects(
    () =>
      client.createDefect({
        qaNodeTaskId: "nt-qa",
        title: "",
        description: "d",
        severity: "major",
        testCommitHash: hash,
        idempotencyKey: "k",
      }),
    IpcContractError,
  );
  await assert.rejects(
    () => client.listDefects({ status: "bogus" as never }),
    IpcContractError,
  );
  await assert.rejects(() => client.getDefect(""), IpcContractError);
  await assert.rejects(
    () =>
      client.triageDefect({
        defectId: "df-fixture-1",
        targetDevelopmentTaskId: "",
        idempotencyKey: "k",
      }),
    IpcContractError,
  );
  await assert.rejects(
    () =>
      client.createReworkCycle({
        defectId: "",
        developmentTaskId: "dt-1",
        idempotencyKey: "k",
      }),
    IpcContractError,
  );
  await assert.rejects(() => client.listReworkCycles({ pageSize: 0 }), IpcContractError);
  await assert.rejects(
    () => client.listReworkCycles({ state: "bogus" as never }),
    IpcContractError,
  );
  await assert.rejects(() => client.getReworkCycle(""), IpcContractError);
  await assert.rejects(
    () =>
      client.transitionReworkCycle({
        reworkCycleId: "rw-fixture-1",
        targetState: "assigned",
        expectedVersion: 0,
        idempotencyKey: "k",
      }),
    IpcContractError,
  );
  assert.equal(seen.length, calls, "invalid inputs never reach the transport");
});

test("S3-I builtinJob.adopt facade rides on an allowed command and validates wires", async () => {
  assert.ok(ALLOWED_COMMANDS.includes("builtinJob.adopt"));
  const result = {
    employee_id: "employee-0123456789abcdef",
    team_member_id: "tm-team-v1-0123456789abcdef-adopt-0123456789abcdef",
    role_id: "builtin:product_manager",
    role_version_id: "builtin:product_manager:v1",
    job_key: "product_manager",
    team_version_id: "team-v1-0123456789abcdef",
  };
  const seen: { command: string; args: Record<string, unknown> }[] = [];
  const client = createIpcClient(async (command, args) => {
    seen.push({ command, args });
    if (command !== "builtinJob.adopt") throw new Error(`unexpected command ${command}`);
    return result;
  });
  const adopted = await client.adoptBuiltinJob({
    jobKey: "product_manager",
    teamVersionId: result.team_version_id,
    idempotencyKey: "idem-s3i-0001",
  });
  assert.deepEqual(adopted, result);
  assert.deepEqual(seen, [
    {
      command: "builtinJob.adopt",
      args: {
        job_key: "product_manager",
        team_version_id: result.team_version_id,
        idempotency_key: "idem-s3i-0001",
      },
    },
  ]);
  await assert.rejects(
    () =>
      client.adoptBuiltinJob({
        teamVersionId: result.team_version_id,
        idempotencyKey: "idem-s3i-0002",
      }),
    IpcContractError,
  );
  await assert.rejects(
    () =>
      client.adoptBuiltinJob({
        jobKey: "product_manager",
        teamVersionId: "",
        idempotencyKey: "idem-s3i-0003",
      }),
    IpcContractError,
  );
  await assert.rejects(
    () =>
      client.adoptBuiltinJob({
        jobKey: "product_manager",
        teamVersionId: result.team_version_id,
        idempotencyKey: "",
      }),
    IpcContractError,
  );
  assert.equal(seen.length, 1, "rejected calls must not reach the transport");
});

const S4_I_BUILTIN_JOB = {
  job_key: "product_manager",
  name: "产品经理",
  role_id: "builtin:product_manager",
  role_version_id: "builtin:product_manager:v1",
  role_status: "published",
  version_status: "published",
  definition: "负责需求分析与产品规划",
  responsibility: "需求调研与 PRD 撰写",
  capability_requirements: ["用户同理心", "逻辑思维"],
  skills: ["需求拆解与优先级排序", "PRD/BRD/MRD文档撰写"],
  prompt: "你是产品经理",
  execution_rules: "先澄清目标再给方案",
  skill_catalog: "产品规划、用户研究",
};

const S4_I_TEAM_MEMBER = {
  team_member_id: "tm-team-v1-0123456789abcdef-adopt-0123456789abcdef",
  employee_id: "employee-0123456789abcdef",
  display_name: "产品经理",
  priority: 100,
  is_backup: false,
  enabled: true,
  role_version_id: "builtin:product_manager:v1",
  role_id: "builtin:product_manager",
  job_key: "product_manager",
  role_name: "产品经理",
};

test("S4-I builtinJob.list and team.removeMember are registered in ALLOWED_COMMANDS", () => {
  assert.ok(ALLOWED_COMMANDS.includes("builtinJob.list"));
  assert.ok(ALLOWED_COMMANDS.includes("team.removeMember"));
});

test("S4-I asBuiltinJob/asBuiltinJobList parse strictly and reject drift", () => {
  assert.deepEqual(asBuiltinJob(S4_I_BUILTIN_JOB), S4_I_BUILTIN_JOB);
  assert.deepEqual(asBuiltinJobList({ items: [S4_I_BUILTIN_JOB] }), { items: [S4_I_BUILTIN_JOB] });
  assert.throws(() => asBuiltinJob({ ...S4_I_BUILTIN_JOB, invented: "no" }), IpcContractError);
  assert.throws(() => asBuiltinJob({ ...S4_I_BUILTIN_JOB, prompt: 1 }), IpcContractError);
  assert.throws(() => asBuiltinJob({ ...S4_I_BUILTIN_JOB, definition: undefined }), IpcContractError);
  assert.throws(() => asBuiltinJob({ ...S4_I_BUILTIN_JOB, skills: "rust" }), IpcContractError);
  assert.throws(() => asBuiltinJob({ ...S4_I_BUILTIN_JOB, capability_requirements: [1] }), IpcContractError);
  assert.throws(() => asBuiltinJob("not an object"), IpcContractError);
  assert.throws(() => asBuiltinJobList("not an object"), IpcContractError);
  assert.throws(() => asBuiltinJobList({ items: [S4_I_BUILTIN_JOB], extra: 1 }), IpcContractError);
  assert.throws(() => asBuiltinJobList({ items: "none" }), IpcContractError);
});

test("S4-I listBuiltinJobs rides on builtinJob.list and parses strictly", async () => {
  const seen: { command: string; args: Record<string, unknown> }[] = [];
  const client = createIpcClient(async (command, args) => {
    seen.push({ command, args });
    if (command !== "builtinJob.list") throw new Error(`unexpected command ${command}`);
    return { items: [S4_I_BUILTIN_JOB] };
  });
  const listed = await client.listBuiltinJobs();
  assert.deepEqual(listed, { items: [S4_I_BUILTIN_JOB] });
  assert.deepEqual(seen, [{ command: "builtinJob.list", args: {} }]);

  const malformed = createIpcClient(async () => ({ items: [{ ...S4_I_BUILTIN_JOB, prompt: 1 }] }));
  await assert.rejects(() => malformed.listBuiltinJobs(), IpcContractError);
  const notObject = createIpcClient(async () => "nope");
  await assert.rejects(() => notObject.listBuiltinJobs(), IpcContractError);
  const missingItems = createIpcClient(async () => ({}));
  await assert.rejects(() => missingItems.listBuiltinJobs(), IpcContractError);
});

test("F1 asAsset accepts the additive display name and rejects bad shapes", () => {
  const named = asAsset({ ...M2_ASSET, name: "产品经理" });
  assert.equal(named.name, "产品经理");
  assert.equal(asAsset(M2_ASSET).name, undefined);
  assert.throws(() => asAsset({ ...M2_ASSET, name: 1 }), IpcContractError);
});

test("S4-I asAsset accepts the additive team.get members array and rejects bad shapes", () => {
  const team = asAsset({ ...M2_ASSET, members: [S4_I_TEAM_MEMBER] });
  assert.deepEqual(team.members, [S4_I_TEAM_MEMBER]);
  assert.equal(asAsset(M2_ASSET).members, undefined);
  assert.throws(() => asAsset({ ...M2_ASSET, members: "x" }), IpcContractError);
  assert.throws(
    () => asAsset({ ...M2_ASSET, members: [{ ...S4_I_TEAM_MEMBER, priority: "100" }] }),
    IpcContractError,
  );
  assert.throws(
    () => asAsset({ ...M2_ASSET, members: [{ ...S4_I_TEAM_MEMBER, enabled: 1 }] }),
    IpcContractError,
  );
  assert.throws(
    () => asAsset({ ...M2_ASSET, members: [{ ...S4_I_TEAM_MEMBER, role_id: undefined }] }),
    IpcContractError,
  );
  const unqualified = asAsset({
    ...M2_ASSET,
    members: [
      {
        ...S4_I_TEAM_MEMBER,
        role_version_id: null,
        role_id: null,
        job_key: null,
        role_name: null,
      },
    ],
  });
  assert.equal(unqualified.members?.[0]?.job_key, null);
});

test("S4-I removeTeamMember sends snake_case args and validates wires", async () => {
  const result = {
    team_version_id: "team-v1-0123456789abcdef",
    team_member_id: S4_I_TEAM_MEMBER.team_member_id,
    employee_id: S4_I_TEAM_MEMBER.employee_id,
    removed: true,
  };
  const seen: { command: string; args: Record<string, unknown> }[] = [];
  const client = createIpcClient(async (command, args) => {
    seen.push({ command, args });
    if (command !== "team.removeMember") throw new Error(`unexpected command ${command}`);
    return result;
  });
  const removed = await client.removeTeamMember({
    teamVersionId: result.team_version_id,
    teamMemberId: result.team_member_id,
    idempotencyKey: "idem-s4i-remove-0001",
  });
  assert.deepEqual(removed, result);
  assert.deepEqual(seen, [
    {
      command: "team.removeMember",
      args: {
        team_version_id: result.team_version_id,
        team_member_id: result.team_member_id,
        idempotency_key: "idem-s4i-remove-0001",
      },
    },
  ]);
  await assert.rejects(
    () =>
      client.removeTeamMember({
        teamVersionId: "",
        teamMemberId: result.team_member_id,
        idempotencyKey: "idem-s4i-remove-0002",
      }),
    IpcContractError,
  );
  await assert.rejects(
    () =>
      client.removeTeamMember({
        teamVersionId: result.team_version_id,
        teamMemberId: " ",
        idempotencyKey: "idem-s4i-remove-0003",
      }),
    IpcContractError,
  );
  await assert.rejects(
    () =>
      client.removeTeamMember({
        teamVersionId: result.team_version_id,
        teamMemberId: result.team_member_id,
        idempotencyKey: "",
      }),
    IpcContractError,
  );
  assert.equal(seen.length, 1, "rejected calls must not reach the transport");

  const extraField = createIpcClient(async () => ({ ...result, extra: 1 }));
  await assert.rejects(
    () =>
      extraField.removeTeamMember({
        teamVersionId: result.team_version_id,
        teamMemberId: result.team_member_id,
        idempotencyKey: "idem-s4i-remove-0004",
      }),
    IpcContractError,
  );
  const badRemoved = createIpcClient(async () => ({ ...result, removed: "yes" }));
  await assert.rejects(
    () =>
      badRemoved.removeTeamMember({
        teamVersionId: result.team_version_id,
        teamMemberId: result.team_member_id,
        idempotencyKey: "idem-s4i-remove-0005",
      }),
    IpcContractError,
  );
});

test("F3 additive facade methods validate and send snake_case wire args", async () => {
  const seen: { command: string; args: unknown }[] = [];
  const binding = {
    work_item_id: "wi-f3",
    work_item_revision_id: "wir-f3",
    workflow_version_id: "wfver-f3",
    team_version_id: "tv-f3",
  };
  const nodeRole = {
    workflow_version_id: "wfver-f3",
    node_key: "plan",
    required_role_version_id: "builtin:product_manager:v1",
  };
  const cliRow = {
    installation_id: "cli-manual-f3",
    cli_kind: "codebuddy",
    display_name: "Local CodeBuddy",
    executable_path: "C://Tools//codebuddy.cmd",
    source: "manual",
    enabled: true,
  };
  const client = createIpcClient(async (command, args) => {
    seen.push({ command, args });
    if (command === "workItem.bindRevisions") return binding;
    if (command === "workflow.setNodeRole") return nodeRole;
    return cliRow;
  });

  assert.deepEqual(
    await client.bindWorkItemRevisions({
      workItemId: binding.work_item_id,
      workflowVersionId: binding.workflow_version_id,
      teamVersionId: binding.team_version_id,
      idempotencyKey: "idem-f3-bind-0001",
    }),
    binding,
  );
  assert.deepEqual(
    await client.setWorkflowNodeRole({
      workflowVersionId: nodeRole.workflow_version_id,
      nodeKey: nodeRole.node_key,
      requiredRoleVersionId: nodeRole.required_role_version_id,
      idempotencyKey: "idem-f3-node-0001",
    }),
    nodeRole,
  );
  assert.deepEqual(
    await client.registerCli({
      cliKind: cliRow.cli_kind,
      displayName: cliRow.display_name,
      executablePath: cliRow.executable_path,
      idempotencyKey: "idem-f3-cli-0001",
    }),
    cliRow,
  );
  assert.deepEqual(seen, [
    {
      command: "workItem.bindRevisions",
      args: {
        work_item_id: "wi-f3",
        workflow_version_id: "wfver-f3",
        team_version_id: "tv-f3",
        idempotency_key: "idem-f3-bind-0001",
      },
    },
    {
      command: "workflow.setNodeRole",
      args: {
        workflow_version_id: "wfver-f3",
        node_key: "plan",
        required_role_version_id: "builtin:product_manager:v1",
        idempotency_key: "idem-f3-node-0001",
      },
    },
    {
      command: "cli.register",
      args: {
        cli_kind: "codebuddy",
        display_name: "Local CodeBuddy",
        executable_path: "C://Tools//codebuddy.cmd",
        idempotency_key: "idem-f3-cli-0001",
      },
    },
  ]);
  await assert.rejects(
    () =>
      client.bindWorkItemRevisions({
        workItemId: "",
        workflowVersionId: "wfver-f3",
        teamVersionId: "tv-f3",
        idempotencyKey: "idem-f3-bind-0002",
      }),
    IpcContractError,
  );
  await assert.rejects(
    () =>
      client.setWorkflowNodeRole({
        workflowVersionId: "wfver-f3",
        nodeKey: "plan",
        requiredRoleVersionId: "builtin:product_manager:v1",
        idempotencyKey: "",
      }),
    IpcContractError,
  );
  assert.equal(seen.length, 3, "rejected calls must not reach the transport");
});


const S4_I_WORKFLOW_NODE = {
  node_key: "S1",
  title: "S1 需求准入",
  node_type: "agent_task",
  required_role_version_id: "builtin:product_manager:v1",
  instruction_template: "按岗位模板执行",
};

const S4_I_WORKFLOW_EDGE = {
  from_node_key: "S1",
  to_node_key: "S2",
};

const S4_I_BUILTIN_WORKFLOW = {
  builtin_key: "a_requirement_driven",
  name: "A 需求驱动流程",
  workflow_id: "builtin:a_requirement_driven",
  workflow_version_id: "builtin:a_requirement_driven:v1",
  workflow_status: "published",
  version_status: "published",
  version_no: 1,
  description: "G1→G8",
  gates: ["G1", "G2"],
  gate_options: {},
  nodes: [S4_I_WORKFLOW_NODE],
  edges: [S4_I_WORKFLOW_EDGE],
};

const S4_I_BUILTIN_WORKFLOW_ADOPT = {
  workflow_id: "workflow-0123456789abcdef",
  workflow_version_id: "workflow-v1-0123456789abcdef",
  builtin_key: "a_requirement_driven",
  name: "我的 A 流程",
  status: "draft",
  version_no: 1,
};

test("S4-I asBuiltinWorkflow/asBuiltinWorkflowList parse strictly and reject drift", () => {
  assert.deepEqual(asBuiltinWorkflow(S4_I_BUILTIN_WORKFLOW), S4_I_BUILTIN_WORKFLOW);
  assert.deepEqual(asBuiltinWorkflowList({ items: [S4_I_BUILTIN_WORKFLOW] }), {
    items: [S4_I_BUILTIN_WORKFLOW],
  });
  assert.throws(
    () => asBuiltinWorkflow({ ...S4_I_BUILTIN_WORKFLOW, invented: "no" }),
    IpcContractError,
  );
  assert.throws(
    () => asBuiltinWorkflow({ ...S4_I_BUILTIN_WORKFLOW, version_no: 0 }),
    IpcContractError,
  );
  assert.throws(
    () => asBuiltinWorkflow({ ...S4_I_BUILTIN_WORKFLOW, gates: [1] }),
    IpcContractError,
  );
  assert.throws(
    () => asBuiltinWorkflow({ ...S4_I_BUILTIN_WORKFLOW, gate_options: [] }),
    IpcContractError,
  );
  assert.throws(
    () => asBuiltinWorkflow({ ...S4_I_BUILTIN_WORKFLOW, nodes: "none" }),
    IpcContractError,
  );
  assert.throws(
    () => asBuiltinWorkflow({ ...S4_I_BUILTIN_WORKFLOW, nodes: [{ node_key: "S1" }] }),
    IpcContractError,
  );
  assert.throws(() => asBuiltinWorkflowList({ items: [S4_I_BUILTIN_WORKFLOW], extra: 1 }), IpcContractError);
  assert.throws(() => asBuiltinWorkflowList("not an object"), IpcContractError);
});

test("S4-I listBuiltinWorkflows rides on builtinWorkflow.list and parses strictly", async () => {
  const seen: { command: string; args: Record<string, unknown> }[] = [];
  const client = createIpcClient(async (command, args) => {
    seen.push({ command, args });
    if (command !== "builtinWorkflow.list") throw new Error(`unexpected command ${command}`);
    return { items: [S4_I_BUILTIN_WORKFLOW] };
  });
  const listed = await client.listBuiltinWorkflows();
  assert.deepEqual(listed, { items: [S4_I_BUILTIN_WORKFLOW] });
  assert.deepEqual(seen, [{ command: "builtinWorkflow.list", args: {} }]);

  const malformed = createIpcClient(async () => ({ items: [{ ...S4_I_BUILTIN_WORKFLOW, version_no: 1.5 }] }));
  await assert.rejects(() => malformed.listBuiltinWorkflows(), IpcContractError);
  const missingItems = createIpcClient(async () => ({}));
  await assert.rejects(() => missingItems.listBuiltinWorkflows(), IpcContractError);
});

test("S4-I adoptBuiltinWorkflow validates, sends snake_case and parses the stored result", async () => {
  const seen: { command: string; args: Record<string, unknown> }[] = [];
  const client = createIpcClient(async (command, args) => {
    seen.push({ command, args });
    if (command !== "builtinWorkflow.adopt") throw new Error(`unexpected command ${command}`);
    return S4_I_BUILTIN_WORKFLOW_ADOPT;
  });
  const adopted = await client.adoptBuiltinWorkflow({
    builtinKey: "a_requirement_driven",
    name: "我的 A 流程",
    idempotencyKey: "idem-s4i-adopt-0001",
  });
  assert.deepEqual(adopted, S4_I_BUILTIN_WORKFLOW_ADOPT);
  assert.deepEqual(seen, [
    {
      command: "builtinWorkflow.adopt",
      args: {
        builtin_key: "a_requirement_driven",
        name: "我的 A 流程",
        idempotency_key: "idem-s4i-adopt-0001",
      },
    },
  ]);
  await assert.rejects(
    () => client.adoptBuiltinWorkflow({ builtinKey: "", name: "x", idempotencyKey: "k" }),
    IpcContractError,
  );
  await assert.rejects(
    () => client.adoptBuiltinWorkflow({ builtinKey: "a_requirement_driven", name: "  ", idempotencyKey: "k" }),
    IpcContractError,
  );
  await assert.rejects(
    () => client.adoptBuiltinWorkflow({ builtinKey: "a_requirement_driven", name: "x", idempotencyKey: "" }),
    IpcContractError,
  );
  assert.equal(seen.length, 1, "rejected calls must not reach the transport");
  const malformed = createIpcClient(async () => ({ ...S4_I_BUILTIN_WORKFLOW_ADOPT, extra: true }));
  await assert.rejects(
    () =>
      malformed.adoptBuiltinWorkflow({
        builtinKey: "a_requirement_driven",
        name: "x",
        idempotencyKey: "idem-s4i-adopt-0002",
      }),
    IpcContractError,
  );
});

test("S4-I workflow.get extra fields parse nodes/edges/gates and blocked role projection", () => {
  const blockedNode = {
    ...S4_I_WORKFLOW_NODE,
    role_state: "blocked",
    role_block_reason: "角色版本不可用：builtin:product_manager:v1（version_status=published, role_status=archived）",
  };
  const asset = asAsset({
    ...M2_ASSET,
    builtin_key: null,
    gates: ["G1", "G2"],
    gate_options: { G5: { optional: true } },
    nodes: [blockedNode],
    edges: [S4_I_WORKFLOW_EDGE],
  });
  assert.deepEqual(asset.nodes, [blockedNode]);
  assert.deepEqual(asset.edges, [S4_I_WORKFLOW_EDGE]);
  assert.deepEqual(asset.gates, ["G1", "G2"]);
  assert.deepEqual(asset.gate_options, { G5: { optional: true } });
  assert.equal(asset.builtin_key, null);
  assert.equal(asAsset(M2_ASSET).nodes, undefined);
  assert.deepEqual(asWorkflowNode(S4_I_WORKFLOW_NODE), {
    node_key: "S1",
    title: "S1 需求准入",
    node_type: "agent_task",
    required_role_version_id: "builtin:product_manager:v1",
    instruction_template: "按岗位模板执行",
  });
  assert.deepEqual(asWorkflowEdge(S4_I_WORKFLOW_EDGE), S4_I_WORKFLOW_EDGE);
  assert.throws(() => asWorkflowNode({ ...S4_I_WORKFLOW_NODE, node_type: 1 }), IpcContractError);
  assert.throws(
    () => asWorkflowNode({ ...S4_I_WORKFLOW_NODE, role_block_reason: 1 }),
    IpcContractError,
  );
  assert.throws(() => asWorkflowEdge({ ...S4_I_WORKFLOW_EDGE, dependency_mode: 1 }), IpcContractError);
  assert.throws(() => asAsset({ ...M2_ASSET, nodes: "x" }), IpcContractError);
  assert.throws(() => asAsset({ ...M2_ASSET, edges: [1] }), IpcContractError);
  assert.throws(() => asAsset({ ...M2_ASSET, gates: [1] }), IpcContractError);
  assert.throws(() => asAsset({ ...M2_ASSET, gate_options: [] }), IpcContractError);
  assert.throws(() => asAsset({ ...M2_ASSET, builtin_key: 1 }), IpcContractError);
});

test("S4-I getWorkflow parses the additive workflow.get projection through the real command", async () => {
  const seen: { command: string; args: Record<string, unknown> }[] = [];
  const client = createIpcClient(async (command, args) => {
    seen.push({ command, args });
    if (command !== "workflow.get") throw new Error(`unexpected command ${command}`);
    return {
      ...M2_ASSET,
      nodes: [{ ...S4_I_WORKFLOW_NODE, role_state: "ready", role_block_reason: null }],
      edges: [S4_I_WORKFLOW_EDGE],
      gates: ["G1", "G2"],
      gate_options: {},
      builtin_key: null,
    };
  });
  const workflow = await client.getWorkflow("workflow-12345678");
  assert.equal(workflow.nodes?.[0]?.role_state, "ready");
  assert.deepEqual(seen, [{ command: "workflow.get", args: { id: "workflow-12345678" } }]);
});
