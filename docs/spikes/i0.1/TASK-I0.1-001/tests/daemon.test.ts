import { describe, expect, it } from "vitest";

import { DaemonLifecycle, HEARTBEAT_TIMEOUT_MS } from "../harness/daemon.js";

const now = 1_700_000_000_000;

describe("daemon lifecycle model", () => {
  it("is not healthy before the first heartbeat", () => {
    const d = new DaemonLifecycle();
    d.start(1000);
    expect(d.phase).toBe("starting");
    expect(d.isHealthy(now)).toBe(false);
  });

  it("becomes healthy once a fresh heartbeat arrives", () => {
    const d = new DaemonLifecycle();
    d.start(1000);
    d.observeHeartbeat({ pid: 1000, seq: 1, tsUtcMs: now });
    expect(d.phase).toBe("running");
    expect(d.isHealthy(now)).toBe(true);
  });

  it("goes stale when the heartbeat ages out", () => {
    const d = new DaemonLifecycle();
    d.start(1000);
    d.observeHeartbeat({ pid: 1000, seq: 1, tsUtcMs: now });
    expect(d.isHealthy(now + HEARTBEAT_TIMEOUT_MS + 1)).toBe(false);
  });

  it("rejects heartbeats from a foreign pid", () => {
    const d = new DaemonLifecycle();
    d.start(1000);
    expect(() => d.observeHeartbeat({ pid: 2000, seq: 1, tsUtcMs: now })).toThrow(/unexpected pid/);
  });

  it("only restarts from the crashed state and counts restarts", () => {
    const d = new DaemonLifecycle();
    d.start(1000);
    expect(d.requiresRestart()).toBe(false);
    expect(() => d.restart(1001)).toThrow(/crashed/);

    d.crash();
    expect(d.requiresRestart()).toBe(true);
    d.restart(1001);
    expect(d.pid).toBe(1001);
    expect(d.restarts).toBe(1);
    expect(d.phase).toBe("starting");
  });

  it("clears heartbeat state on stop", () => {
    const d = new DaemonLifecycle();
    d.start(1000);
    d.observeHeartbeat({ pid: 1000, seq: 3, tsUtcMs: now });
    d.stop();
    expect(d.phase).toBe("stopped");
    expect(d.lastHeartbeat).toBeNull();
    expect(d.isHealthy(now)).toBe(false);
  });

  it("refuses invalid pids", () => {
    const d = new DaemonLifecycle();
    expect(() => d.start(0)).toThrow(/pid/);
  });
});
