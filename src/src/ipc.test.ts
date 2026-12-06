import test from "node:test";
import assert from "node:assert/strict";

import {
  ALLOWED_COMMANDS,
  IpcContractError,
  asSystemStatus,
  asVersionInfo,
  createIpcClient,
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

test("IPC allowlist contains only the two declared system commands", () => {
  assert.deepEqual([...ALLOWED_COMMANDS], ["system.getStatus", "system.getVersion"]);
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

test("TC-043 boundary: contract-extra argument produces a real rejection with correlation id", async () => {
  const transport: InvokeFn = async (command, args) => {
    if (command !== "system.getVersion") throw new Error("unexpected command");
    if (Object.keys(args).length > 0) {
      throw Object.assign(new Error("unexpected argument"), {
        code: "IPC_INVALID_ARGUMENT",
        retryable: true,
      });
    }
    return { product_version: "0.1.0", contract_version: "1.2.0" };
  };
  const client = createIpcClient(transport);
  const error = await client.checkContractBoundary("cid-20261207-0202");
  assert.equal(error.code, "IPC_INVALID_ARGUMENT");
  assert.equal(error.correlation_id, "cid-20261207-0202");
  assert.equal(error.retryable, true);
  assert.equal((await client.getVersion()).product_version, "0.1.0");
});

test("TC-043 recovery: a probe that unexpectedly succeeds fails closed", async () => {
  const transport: InvokeFn = async () => ({ product_version: "0.1.0", contract_version: "1.2.0" });
  const client = createIpcClient(transport);
  await assert.rejects(client.checkContractBoundary("cid-20261207-0303"), IpcContractError);
});
