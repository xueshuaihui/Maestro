import test from "node:test";
import assert from "node:assert/strict";

import {
  MIN_LOADING_VISIBLE_MS,
  daemonIsDown,
  daemonIsRunning,
  initialPageSnapshot,
  isVersionInfoComplete,
  pageReducer,
  remainingLoadingDelay,
  waitForLoadingWindow,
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

test("TC-043 loading visibility: a fast real IPC still leaves a minimum pending window", () => {
  assert.ok(MIN_LOADING_VISIBLE_MS >= 300 && MIN_LOADING_VISIBLE_MS <= 500);
  const startedAtMs = 1_000;
  const loading = pageReducer(initialPageSnapshot, { type: "STATUS_PENDING" });
  assert.equal(loading.label, "Loading…");
  const delay = remainingLoadingDelay(startedAtMs, startedAtMs + 5);
  assert.equal(delay, MIN_LOADING_VISIBLE_MS - 5);
  assert.ok(delay >= 300, "loading must stay observable for at least 300 ms");
  assert.equal(remainingLoadingDelay(startedAtMs, startedAtMs + 2_000), 0);
});

test("TC-043 loading visibility: pending state really lasts the minimum window", async () => {
  const startedAtMs = 1_000;
  const before = performance.now();
  await waitForLoadingWindow(startedAtMs, () => startedAtMs);
  const elapsed = performance.now() - before;
  assert.ok(elapsed >= 300, `loading window too short: ${elapsed} ms`);
  assert.ok(elapsed < 2_000, `loading window too long: ${elapsed} ms`);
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


function health(daemonState: string, heartbeatSeq: number): SystemStatusView {
  return {
    daemon_state: daemonState,
    db_state: "NOT_CONFIGURED",
    active_runs: 0,
    correlation_id: "cid-20261207-0010",
    reason: daemonState === "RUNNING" ? "ok" : "connect_refused",
    instance_id: "inst-1",
    pid: 4242,
    parent_pid: 1111,
    heartbeat_seq: heartbeatSeq,
  };
}

test("TC-043 health poll: a silent poll flips Ready to Offline without a loading state", () => {
  let snapshot = pageReducer(initialPageSnapshot, { type: "BOOT" });
  snapshot = pageReducer(snapshot, { type: "STATUS_SUCCESS", status: health("RUNNING", 5) });
  assert.equal(snapshot.state, "ready");

  const polled = pageReducer(snapshot, {
    type: "HEALTH_UPDATED",
    status: health("DISCONNECTED", 5),
  });
  // It must never pass through "loading": the operator sees the real flip.
  assert.equal(polled.state, "offline");
  assert.equal(polled.label, "Offline / Daemon Disconnected");
  // The frozen heartbeat is preserved evidence, not an invented value.
  assert.equal(polled.state === "offline" && polled.status.heartbeat_seq, 5);
});

test("TC-043 health poll: a disconnected daemon never renders as Ready (no stale healthy)", () => {
  let snapshot = pageReducer(initialPageSnapshot, {
    type: "STATUS_SUCCESS",
    status: health("DISCONNECTED", 9),
  });
  for (let attempt = 0; attempt < 3; attempt += 1) {
    snapshot = pageReducer(snapshot, {
      type: "HEALTH_UPDATED",
      status: health("DISCONNECTED", 9),
    });
    assert.notEqual(snapshot.state, "ready");
    assert.notEqual(snapshot.label, "Ready");
  }
  assert.equal(daemonIsRunning(health("DISCONNECTED", 9)), false);
  assert.equal(daemonIsDown(health("STOPPED", 9)), true);
});

test("TC-043 health poll: a stopped daemon is Offline, never Ready", () => {
  const snapshot = pageReducer(
    pageReducer(initialPageSnapshot, { type: "STATUS_SUCCESS", status: health("RUNNING", 12) }),
    { type: "HEALTH_UPDATED", status: health("STOPPED", 12) },
  );
  assert.equal(snapshot.state, "offline");
  assert.equal(snapshot.state === "offline" && snapshot.status.daemon_state, "STOPPED");
});

test("TC-043 health poll: a recovery poll returns to Ready with the new daemon", () => {
  const offline = pageReducer(
    pageReducer(initialPageSnapshot, { type: "STATUS_SUCCESS", status: health("RUNNING", 2) }),
    { type: "HEALTH_UPDATED", status: health("DISCONNECTED", 2) },
  );
  assert.equal(offline.state, "offline");
  const recovered = pageReducer(offline, {
    type: "HEALTH_UPDATED",
    status: { ...health("RUNNING", 1), instance_id: "inst-2" },
  });
  assert.equal(recovered.state, "ready");
  assert.equal(recovered.state === "ready" && recovered.status.instance_id, "inst-2");
});

test("TC-043 health poll: a poll never yanks the page out of a chosen Loading/Empty/Error state", () => {
  const empty = pageReducer(initialPageSnapshot, {
    type: "SHOW_EMPTY",
    status: health("RUNNING", 3),
  });
  assert.equal(empty.state, "empty");
  assert.equal(
    pageReducer(empty, { type: "HEALTH_UPDATED", status: health("DISCONNECTED", 3) }),
    empty,
  );

  const error = pageReducer(initialPageSnapshot, { type: "SHOW_ERROR", error: boundaryError });
  assert.equal(
    pageReducer(error, { type: "HEALTH_UPDATED", status: health("DISCONNECTED", 3) }),
    error,
  );

  const loading = pageReducer(initialPageSnapshot, { type: "STATUS_PENDING" });
  assert.equal(
    pageReducer(loading, { type: "HEALTH_UPDATED", status: health("RUNNING", 3) }),
    loading,
  );
});
