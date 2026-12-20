import test from "node:test";
import assert from "node:assert/strict";

import {
  STARTUP_SCAN_NINE_STATES,
  initialStartupScanSnapshot,
  runStartupScan,
  startupScanCounters,
  startupScanReducer,
  type StartupScanClient,
  type StartupScanData,
  type StartupScanDbStatus,
  type StartupScanEvent,
  type StartupScanState,
} from "./features/startup-cli/state-machine.js";
import type {
  AgentClientInstallationView,
  AppError,
  CliInstallationView,
  CliScanResultView,
  DbMigrateResultView,
  SystemStatusView,
} from "./shared/api/ipc.js";

function scan(patch: Partial<CliScanResultView> = {}): CliScanResultView {
  return {
    scan_id: "scan-1",
    state: "completed",
    cli_discovered_count: 2,
    agent_client_discovered_count: 1,
    unclassified_candidate_count: 1,
    provider_failures: [],
    ...patch,
  };
}

function cli(patch: Partial<CliInstallationView> = {}): CliInstallationView {
  return {
    installation_id: "inst-1",
    cli_kind: "codex",
    display_name: "Codex CLI",
    executable_path: "C:\\tools\\codex.exe",
    fingerprint: "fp-1",
    health_state: "healthy",
    auth_state: "authenticated",
    adapter_state: "available",
    protocol_versions: ["acp/1"],
    capabilities: { code: true },
    enabled: true,
    ...patch,
  };
}

function agent(patch: Partial<AgentClientInstallationView> = {}): AgentClientInstallationView {
  return {
    app_installation_id: "app-1",
    client_kind: "desktop_app",
    display_name: "Doubao desktop",
    resource_kind: "desktop_app",
    bundle_or_package_id: null,
    install_path: "C:\\apps\\doubao",
    executable_path: "C:\\apps\\doubao\\doubao.exe",
    version_raw: "1.2.3",
    normalized_version: "1.2.3",
    fingerprint: "fp-2",
    discovery_state: "discovered",
    adapter_state: "available",
    capability_snapshot: { chat: true },
    discovery_sources: ["registry"],
    ...patch,
  };
}

function data(patch: Partial<StartupScanData> = {}): StartupScanData {
  return {
    scan: scan(),
    cliInstallations: [cli()],
    agentClients: [agent()],
    ...patch,
  };
}

function status(daemonState = "RUNNING"): SystemStatusView {
  return {
    daemon_state: daemonState,
    db_state: "READY",
    active_runs: 0,
    correlation_id: "cid-status-1",
  };
}

function dbStatus(patch: Partial<StartupScanDbStatus> = {}): StartupScanDbStatus {
  return { db_state: "READY", schema_version: "1.0.0", ...patch };
}

function migrateResult(): DbMigrateResultView {
  return {
    state: "MIGRATED",
    target: "MAIN",
    schema_version: "1.0.0",
    applied_count: 1,
    waived_count: 0,
    applied_migrations: [],
    waived_migrations: [],
    pre_migration_backup_id: null,
    replayed: false,
    correlation_id: "cid-migrate-1",
  };
}

function error(code: string): AppError {
  return {
    code,
    message: "diagnostic message",
    retryable: true,
    correlation_id: "cid-error-1",
  };
}

function reduceAll(events: readonly StartupScanEvent[]): StartupScanState[] {
  let state = initialStartupScanSnapshot;
  const seen: StartupScanState[] = [state.state];
  for (const event of events) {
    state = startupScanReducer(state, event);
    seen.push(state.state);
  }
  return seen;
}

test("RQO920 success: boot paints loading then Ready from real scan/list responses", () => {
  const seen = reduceAll([
    { type: "SCAN_STARTED" },
    { type: "SCAN_SUCCEEDED", data: data() },
  ]);
  assert.deepEqual(seen, ["initial", "loading", "ready"]);
  const ready = startupScanReducer(
    startupScanReducer(initialStartupScanSnapshot, { type: "SCAN_STARTED" }),
    { type: "SCAN_SUCCEEDED", data: data() },
  );
  assert.deepEqual(
    ready.state === "ready" && ready.counters,
    { discovered: 4, available: 2, abnormal: 0 },
  );
});

test("RQO920 counters: provider failures and unhealthy rows raise abnormal only once each", () => {
  const counters = startupScanCounters(
    data({
      scan: scan({
        provider_failures: [
          { provider_id: "registry", error_code: "ACCESS_DENIED", message: "blocked" },
        ],
      }),
      cliInstallations: [cli({ health_state: "unhealthy" })],
      agentClients: [agent({ adapter_state: "available" })],
    }),
  );
  assert.deepEqual(counters, { discovered: 4, available: 1, abnormal: 2 });
});

test("RQO920 empty: no counts, no rows and no provider failures show No data", () => {
  const snapshot = startupScanReducer(initialStartupScanSnapshot, {
    type: "SCAN_SUCCEEDED",
    data: data({
      scan: scan({
        cli_discovered_count: 0,
        agent_client_discovered_count: 0,
        unclassified_candidate_count: 0,
      }),
      cliInstallations: [],
      agentClients: [],
    }),
  });
  assert.equal(snapshot.state, "empty");
  assert.equal(snapshot.label, "No agents discovered");
});

test("RQO920 partial: one failed provider keeps the other rows visible", () => {
  const snapshot = startupScanReducer(initialStartupScanSnapshot, {
    type: "SCAN_SUCCEEDED",
    data: data({
      scan: scan({
        provider_failures: [
          { provider_id: "path", error_code: "SCAN_FAILED", message: "no access" },
        ],
      }),
    }),
  });
  assert.equal(snapshot.state, "partial");
  assert.equal(snapshot.state === "partial" && snapshot.counters.abnormal, 1);
  assert.equal(snapshot.state === "partial" && snapshot.data.cliInstallations.length, 1);
});

test("RQO920 disabled: discovered installations without a supported adapter are not assignable", () => {
  const snapshot = startupScanReducer(initialStartupScanSnapshot, {
    type: "SCAN_SUCCEEDED",
    data: data({
      cliInstallations: [cli({ enabled: false, adapter_state: "unsupported" })],
      agentClients: [agent({ adapter_state: "unsupported" })],
    }),
  });
  assert.equal(snapshot.state, "disabled");
  assert.equal(snapshot.state === "disabled" && snapshot.counters.available, 0);
});

test("RQO920 error mapping: real error codes map to Error, Permission, Conflict and Offline", () => {
  assert.equal(
    startupScanReducer(initialStartupScanSnapshot, {
      type: "SCAN_FAILED",
      error: error("IPC_INVALID_ARGUMENT"),
    }).state,
    "error",
  );
  assert.equal(
    startupScanReducer(initialStartupScanSnapshot, {
      type: "SCAN_FAILED",
      error: error("IPC_PERMISSION_DENIED"),
    }).state,
    "permission-denied",
  );
  assert.equal(
    startupScanReducer(initialStartupScanSnapshot, {
      type: "SCAN_FAILED",
      error: error("VERSION_MISMATCH"),
    }).state,
    "conflict",
  );
  const offline = startupScanReducer(initialStartupScanSnapshot, {
    type: "SCAN_FAILED",
    error: error("DAEMON_UNAVAILABLE"),
  });
  assert.equal(offline.state, "offline");
  assert.equal(
    startupScanReducer(initialStartupScanSnapshot, {
      type: "DAEMON_OFFLINE",
      reason: "daemon_state=STOPPED",
    }).state,
    "offline",
  );
});

test("RQO920 retry: Refreshing keeps the previous real data on screen", () => {
  const ready = startupScanReducer(initialStartupScanSnapshot, {
    type: "SCAN_SUCCEEDED",
    data: data(),
  });
  const refreshing = startupScanReducer(ready, { type: "RETRY" });
  assert.equal(refreshing.state, "loading");
  assert.equal(refreshing.state === "loading" && refreshing.previous?.cliInstallations.length, 1);
});

test("RQO920 nine states: docs/03 §12.2 coverage is reachable from the reducer", () => {
  const seen = reduceAll([
    { type: "SCAN_STARTED" },
    { type: "SCAN_SUCCEEDED", data: data() },
    { type: "RETRY" },
    {
      type: "SCAN_SUCCEEDED",
      data: data({
        scan: scan({
          cli_discovered_count: 0,
          agent_client_discovered_count: 0,
          unclassified_candidate_count: 0,
        }),
        cliInstallations: [],
        agentClients: [],
      }),
    },
    { type: "SCAN_FAILED", error: error("IPC_INVALID_ARGUMENT") },
    { type: "SCAN_FAILED", error: error("IPC_PERMISSION_DENIED") },
    { type: "SCAN_FAILED", error: error("VERSION_MISMATCH") },
    { type: "DAEMON_OFFLINE", reason: "daemon_state=DISCONNECTED" },
    {
      type: "SCAN_SUCCEEDED",
      data: data({
        scan: scan({
          provider_failures: [
            { provider_id: "path", error_code: "SCAN_FAILED", message: "no access" },
          ],
        }),
      }),
    },
    {
      type: "SCAN_SUCCEEDED",
      data: data({
        cliInstallations: [cli({ enabled: false, adapter_state: "unsupported" })],
        agentClients: [agent({ adapter_state: "unsupported" })],
      }),
    },
  ]);
  for (const state of STARTUP_SCAN_NINE_STATES) {
    assert.ok(seen.includes(state), `nine-state coverage missing ${state}`);
  }
});

test("RQO920 orchestration: one scan calls status, cli.scan, cli.list and agentClient.list", async () => {
  const calls: string[] = [];
  const events: StartupScanEvent[] = [];
  const client: StartupScanClient = {
    getStatus: async () => {
      calls.push("getStatus");
      return status();
    },
    getDbStatus: async () => {
      calls.push("getDbStatus");
      return dbStatus();
    },
    migrateDb: async () => {
      throw new Error("must not migrate an already migrated database");
    },
    scanCli: async (params) => {
      calls.push(`scanCli:${params.mode}:${params.idempotencyKey}`);
      return scan();
    },
    listCli: async () => {
      calls.push("listCli");
      return { items: [cli()] };
    },
    listAgentClients: async (params) => {
      calls.push(`listAgentClients:${String(params?.includeMissing ?? false)}`);
      return { items: [agent()], total: 1 };
    },
  };
  await runStartupScan(client, (event) => events.push(event), "incremental", () => "cid-key-1");
  assert.deepEqual(calls, [
    "getStatus",
    "getDbStatus",
    "scanCli:incremental:cid-key-1",
    "listCli",
    "listAgentClients:true",
  ]);
  assert.deepEqual(events.map((event) => event.type), ["SCAN_STARTED", "SCAN_SUCCEEDED"]);
});

test("RQO920 orchestration: a stopped daemon is reported offline without a scan", async () => {
  const calls: string[] = [];
  const events: StartupScanEvent[] = [];
  const client: StartupScanClient = {
    getStatus: async () => {
      calls.push("getStatus");
      return status("STOPPED");
    },
    getDbStatus: async () => {
      throw new Error("must not probe the DB when the daemon is offline");
    },
    migrateDb: async () => {
      throw new Error("must not migrate when the daemon is offline");
    },
    scanCli: async () => {
      calls.push("scanCli");
      return scan();
    },
    listCli: async () => {
      calls.push("listCli");
      return { items: [] };
    },
    listAgentClients: async () => {
      calls.push("listAgentClients");
      return { items: [], total: 0 };
    },
  };
  await runStartupScan(client, (event) => events.push(event));
  assert.deepEqual(calls, ["getStatus"]);
  assert.deepEqual(events.map((event) => event.type), ["SCAN_STARTED", "DAEMON_OFFLINE"]);
});

test("RQO920 orchestration: a rejected cli.scan is mapped, not swallowed", async () => {
  const events: StartupScanEvent[] = [];
  const client: StartupScanClient = {
    getStatus: async () => status(),
    getDbStatus: async () => dbStatus(),
    migrateDb: async () => {
      throw new Error("must not migrate an already migrated database");
    },
    scanCli: async () => Promise.reject(error("DAEMON_UNAVAILABLE")),
    listCli: async () => {
      throw new Error("must not be called after a failed scan");
    },
    listAgentClients: async () => {
      throw new Error("must not be called after a failed scan");
    },
  };
  await runStartupScan(client, (event) => events.push(event));
  assert.deepEqual(events.map((event) => event.type), ["SCAN_STARTED", "SCAN_FAILED"]);
  const failed = events[1];
  assert.equal(failed?.type === "SCAN_FAILED" && failed.error.code, "DAEMON_UNAVAILABLE");
});

function failedEvent(events: readonly StartupScanEvent[]): Extract<StartupScanEvent, { type: "SCAN_FAILED" }> {
  const event = events[1];
  assert.equal(event?.type, "SCAN_FAILED");
  if (event?.type !== "SCAN_FAILED") throw new Error("missing SCAN_FAILED event");
  return event;
}

test("RQO920 migration: an unmigrated DB is migrated once with a fresh key before cli.scan", async () => {
  for (const db of [
    { db_state: "NOT_INITIALIZED", schema_version: null },
    { db_state: "MIGRATION_REQUIRED", schema_version: "0.9.0" },
    { db_state: "READY", schema_version: null },
  ] as const) {
    const calls: string[] = [];
    const events: StartupScanEvent[] = [];
    let keyIndex = 0;
    const client: StartupScanClient = {
      getStatus: async () => {
        calls.push("getStatus");
        return status();
      },
      getDbStatus: async () => {
        calls.push("getDbStatus");
        return dbStatus(db);
      },
      migrateDb: async (failureInjection, idempotencyKey) => {
        calls.push(`migrateDb:${failureInjection}:${idempotencyKey}`);
        return migrateResult();
      },
      scanCli: async (params) => {
        calls.push(`scanCli:${params.mode}:${params.idempotencyKey}`);
        return scan();
      },
      listCli: async () => {
        calls.push("listCli");
        return { items: [cli()] };
      },
      listAgentClients: async () => {
        calls.push("listAgentClients");
        return { items: [agent()], total: 1 };
      },
    };
    await runStartupScan(client, (event) => events.push(event), "incremental", () => `key-${++keyIndex}`);
    assert.deepEqual(calls, [
      "getStatus",
      "getDbStatus",
      "migrateDb:none:key-1",
      "scanCli:incremental:key-2",
      "listCli",
      "listAgentClients",
    ], `unexpected call order for ${db.db_state}`);
    assert.deepEqual(events.map((event) => event.type), ["SCAN_STARTED", "SCAN_SUCCEEDED"]);
  }
});

test("RQO920 migration: an already migrated DB is scanned without a second migrate", async () => {
  const calls: string[] = [];
  const events: StartupScanEvent[] = [];
  const client: StartupScanClient = {
    getStatus: async () => {
      calls.push("getStatus");
      return status();
    },
    getDbStatus: async () => {
      calls.push("getDbStatus");
      return dbStatus();
    },
    migrateDb: async () => {
      calls.push("migrateDb");
      throw new Error("must not migrate an already migrated database");
    },
    scanCli: async () => {
      calls.push("scanCli");
      return scan();
    },
    listCli: async () => {
      calls.push("listCli");
      return { items: [] };
    },
    listAgentClients: async () => {
      calls.push("listAgentClients");
      return { items: [], total: 0 };
    },
  };
  await runStartupScan(client, (event) => events.push(event));
  assert.deepEqual(calls, ["getStatus", "getDbStatus", "scanCli", "listCli", "listAgentClients"]);
  assert.deepEqual(events.map((event) => event.type), ["SCAN_STARTED", "SCAN_SUCCEEDED"]);
});

test("RQO920 migration: a rejected db.migrate is mapped to SCAN_FAILED, not swallowed", async () => {
  const calls: string[] = [];
  const events: StartupScanEvent[] = [];
  const client: StartupScanClient = {
    getStatus: async () => status(),
    getDbStatus: async () => dbStatus({ db_state: "NOT_INITIALIZED", schema_version: null }),
    migrateDb: async () => {
      calls.push("migrateDb");
      throw error("DB_MIGRATION_FAILED");
    },
    scanCli: async () => {
      calls.push("scanCli");
      return scan();
    },
    listCli: async () => {
      calls.push("listCli");
      return { items: [] };
    },
    listAgentClients: async () => {
      calls.push("listAgentClients");
      return { items: [], total: 0 };
    },
  };
  await runStartupScan(client, (event) => events.push(event));
  assert.deepEqual(calls, ["migrateDb"]);
  const failed = failedEvent(events);
  assert.equal(failed.error.code, "DB_MIGRATION_FAILED");
  assert.equal(startupScanReducer(initialStartupScanSnapshot, failed).state, "error");
});

test("RQO920 migration: UNSTARTABLE and ERROR are reported, never force-migrated", async () => {
  for (const [dbState, expectedCode] of [
    ["UNSTARTABLE", "DB_UNSTARTABLE"],
    ["ERROR", "DB_OPEN_FAILED"],
  ] as const) {
    const calls: string[] = [];
    const events: StartupScanEvent[] = [];
    const client: StartupScanClient = {
      getStatus: async () => status(),
      getDbStatus: async () => dbStatus({ db_state: dbState, schema_version: null }),
      migrateDb: async () => {
        calls.push("migrateDb");
        return migrateResult();
      },
      scanCli: async () => {
        calls.push("scanCli");
        return scan();
      },
      listCli: async () => {
        calls.push("listCli");
        return { items: [] };
      },
      listAgentClients: async () => {
        calls.push("listAgentClients");
        return { items: [], total: 0 };
      },
    };
    await runStartupScan(client, (event) => events.push(event));
    assert.deepEqual(calls, [], `${dbState} must neither migrate nor scan`);
    const failed = failedEvent(events);
    assert.equal(failed.error.code, expectedCode, `${dbState} error code`);
    assert.equal(failed.error.retryable, false);
    assert.ok(failed.error.message.includes(dbState));
  }
});
