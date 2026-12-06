import test from "node:test";
import assert from "node:assert/strict";

import {
  initialPageSnapshot,
  isVersionInfoComplete,
  pageReducer,
  type AppError,
  type SystemStatusView,
} from "./features/diagnostics/state-machine.js";

function status(activeRuns: number, daemonState = "CONNECTED"): SystemStatusView {
  return {
    daemon_state: daemonState,
    db_state: "READY",
    active_runs: activeRuns,
    correlation_id: "cid-20261207-0001",
  };
}

const boundaryError: AppError = {
  code: "IPC_INVALID_ARGUMENT",
  message: "unexpected argument diagnostic_probe",
  retryable: true,
  correlation_id: "cid-20261207-0002",
};

test("TC-043 success: boot reaches loading then Ready from a real status", () => {
  const loading = pageReducer(initialPageSnapshot, { type: "BOOT" });
  assert.equal(loading.state, "loading");
  assert.equal(loading.label, "Loading…");
  const ready = pageReducer(loading, { type: "STATUS_SUCCESS", status: status(2) });
  assert.equal(ready.state, "ready");
  assert.equal(ready.label, "Ready");
  assert.equal(ready.state === "ready" && ready.activeRuns, 2);
});

test("TC-043 empty boundary: No data is only shown when active_runs is zero", () => {
  const empty = pageReducer(initialPageSnapshot, {
    type: "SHOW_EMPTY",
    status: status(0),
  });
  assert.equal(empty.state, "empty");
  assert.equal(empty.label, "No data");
  assert.equal(empty.state === "empty" && empty.count, 0);

  const blocked = pageReducer(initialPageSnapshot, {
    type: "SHOW_EMPTY",
    status: status(3),
  });
  assert.equal(blocked.state, "ready", "must not fabricate No data for active runs");
});

test("TC-043 error and recovery: Error fields survive and Retry returns to loading", () => {
  const error = pageReducer(initialPageSnapshot, {
    type: "SHOW_ERROR",
    error: boundaryError,
  });
  assert.equal(error.state, "error");
  assert.equal(error.label, "Error");
  assert.deepEqual(error.state === "error" && error.error, boundaryError);
  assert.equal(pageReducer(error, { type: "RETRY" }).label, "Loading…");
});

test("TC-043 offline boundary: Offline requires a real DISCONNECTED daemon state", () => {
  const offline = pageReducer(initialPageSnapshot, {
    type: "SHOW_OFFLINE",
    status: status(0, "DISCONNECTED"),
  });
  assert.equal(offline.label, "Offline / Daemon Disconnected");
  const connected = pageReducer(initialPageSnapshot, {
    type: "SHOW_OFFLINE",
    status: status(0, "CONNECTED"),
  });
  assert.equal(connected.label, "Ready");
});

test("TC-043 version contract: empty product/contract versions fail closed", () => {
  assert.equal(isVersionInfoComplete({ product_version: "0.1.0", contract_version: "1.2.0" }), true);
  assert.equal(isVersionInfoComplete({ product_version: "", contract_version: "1.2.0" }), false);
  assert.equal(isVersionInfoComplete(null), false);
});
