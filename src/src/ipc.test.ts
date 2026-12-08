import test from "node:test";
import assert from "node:assert/strict";

import {
  ALLOWED_COMMANDS,
  CONTRACT_PROBE_ARGUMENT,
  IpcContractError,
  SHUTDOWN_MODES,
  asOperationResult,
  asSystemStatus,
  asVersionInfo,
  createIpcClient,
  newCorrelationId,
  type InvokeFn,
} from "./shared/api/ipc.js";

const REAL_SHAPE = {
  daemon_state: "DISCONNECTED",
  db_state: "NOT_CONFIGURED",
  active_runs: 0,
  correlation_id: "cid-20261207-0101",
  build: {
    app: "maestro-desktop",
    version: "0.1.0",
    build_channel: "stable",
    commit: "4f69b91f0a1b2c3d4e5f60718293a4b5c6d7e8f9",
    build_id: "20261207T000000-4f69b91",
    contract_version: "1.2.0",
    data_source: "TAURI_IPC_REAL",
    mock_mode: "DISABLED",
  },
};

test("IPC allowlist contains only the three declared system commands", () => {
  assert.deepEqual(
    [...ALLOWED_COMMANDS],
    ["system.getStatus", "system.getVersion", "system.shutdown"],
  );
});

test("TC-001 IPC success: real status and version shapes pass validation", async () => {
  const transport: InvokeFn = async (command) =>
    command === "system.getStatus" ? REAL_SHAPE : { product_version: "0.1.0", contract_version: "1.2.0" };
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
      return { product_version: "0.1.0", contract_version: "1.2.0" };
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
  assert.equal((await client.getVersion()).product_version, "0.1.0");
});

test("TC-043 recovery: a probe that unexpectedly succeeds fails closed with its own id", async () => {  const transport: InvokeFn = async () => ({
    daemon_state: "DISCONNECTED",
    db_state: "NOT_CONFIGURED",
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
  db_state: "NOT_CONFIGURED",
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
