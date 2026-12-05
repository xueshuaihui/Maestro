import { beforeEach, describe, expect, it } from "vitest";

import {
  registerAdapter,
  registeredTaskIds,
  resetAdapterRegistry,
  dispatchScenario,
  type ScenarioAdapter,
} from "./adapters";
import { registerDefaultAdapters } from "./defaultAdapters";
import { RecordingHost } from "./host";
import type { ManifestScenario } from "./manifest";
import { createTask001Adapter } from "./task001Adapter";

function scenario(acceptanceRef: string, id = `CLIENT-TASK-I0.1-001-${acceptanceRef.slice(3)}`): ManifestScenario {
  return {
    scenario_id: id,
    operation: "op",
    acceptance_ref: acceptanceRef,
    scenario_mode: "feature_path",
    preconditions: [],
    ui_steps: ["step"],
    expected_result: "expected",
    failure_or_recovery: "recovery",
    cleanup_steps: [],
  };
}

const SELF_MANIFEST = (() => {
  const rows = ["01", "02", "03", "04"].map(
    (n) => `  - scenario_id: CLIENT-TASK-I0.1-001-${n}
    operation: op ${n}
    acceptance_ref: AC-${n}
    scenario_mode: feature_path
    preconditions: []
    ui_steps:
      - step ${n}
    expected_result: expected ${n}
    failure_or_recovery: recovery ${n}
    cleanup_steps: []`,
  );
  return `task_id: TASK-I0.1-001\nmanifest_version: 1\nscenarios:\n${rows.join("\n")}\n`;
})();

describe("scenario adapter dispatch", () => {
  beforeEach(() => {
    resetAdapterRegistry();
    registerDefaultAdapters();
  });

  it("registers exactly the harness foundation adapter", () => {
    expect(registeredTaskIds()).toEqual(["TASK-I0.1-001"]);
  });

  it("returns ADAPTER_UNAVAILABLE for a task whose adapter does not exist", async () => {
    const host = new RecordingHost();
    const foreign = scenario("AC-01", "CLIENT-TASK-I0.1-002-01");
    const result = await dispatchScenario(host, "TASK-I0.1-002", foreign);
    expect(result.status).toBe("ADAPTER_UNAVAILABLE");
    expect(result.error).toBe("ADAPTER_UNAVAILABLE: TASK-I0.1-002");
    expect(result.actual).toContain("was not executed");
    expect(host.calls).toEqual([]);
  });

  it("runs the real build identity path for AC-01", async () => {
    const host = new RecordingHost();
    const result = await dispatchScenario(host, "TASK-I0.1-001", scenario("AC-01"));
    expect(result.status).toBe("PASS");
    expect(result.actual).toContain("Build: 0.1.0 (0123456)");
    expect(result.actual).toContain("bundle_id=com.maestro.spike.i0.1-001");
    expect(host.calls).toEqual(["buildInfo"]);
  });

  it("fails AC-01 when the bundle identifier belongs to another app", async () => {
    const host = new RecordingHost();
    host.buildInfoValue = { ...host.buildInfoValue, bundle_id: "com.maestro.desktop" };
    const result = await dispatchScenario(host, "TASK-I0.1-001", scenario("AC-01"));
    expect(result.status).toBe("FAIL");
    expect(result.error).toContain("com.maestro.desktop");
  });

  it("starts a stopped daemon and shows the window for AC-02", async () => {
    const host = new RecordingHost();
    host.statusValue = { ...host.statusValue, state: "STOPPED", pid: null, reason: "daemon exited" };
    const result = await dispatchScenario(host, "TASK-I0.1-001", scenario("AC-02"));
    expect(result.status).toBe("PASS");
    expect(host.calls).toEqual(["daemonStatus", "startDaemon", "showWindow"]);
    expect(result.actual).toContain("state=RUNNING");
    expect(result.actual).toContain("pid=5001");
  });

  it("reports a daemon that refuses to start as FAIL, never as PASS", async () => {
    const host = new RecordingHost();
    host.statusValue = { ...host.statusValue, state: "STOPPED", pid: null };
    host.startDaemon = async (): Promise<typeof host.statusValue> => ({
      ...host.statusValue,
      state: "STOPPED",
      reason: "spawn failed",
    });
    const result = await dispatchScenario(host, "TASK-I0.1-001", scenario("AC-02"));
    expect(result.status).toBe("FAIL");
    expect(result.actual).toContain('reason="spawn failed"');
  });

  it("validates the bundled manifest for AC-03", async () => {
    const host = new RecordingHost();
    host.manifestText.set("/bundled/client-scenario.yaml", SELF_MANIFEST);
    const result = await dispatchScenario(host, "TASK-I0.1-001", scenario("AC-03"));
    expect(result.status).toBe("PASS");
    expect(result.actual).toContain("rows=4");
    expect(result.actual).toContain("CLIENT-TASK-I0.1-001-04");
  });

  it("compares the ADR against the platform matrix for AC-04", async () => {
    const host = new RecordingHost();
    host.platforms =
      "os_name: macOS\nos_version: 26.6.2\narch: x86_64\nsigning: ad-hoc\nnotarized: false\n";
    host.adr = "status: Draft\nsigning: ad-hoc\nApple Silicon: NOT_TESTED\n";
    const result = await dispatchScenario(host, "TASK-I0.1-001", scenario("AC-04"));
    expect(result.status).toBe("PASS");

    host.platforms = "os_name: macOS\n";
    host.adr = "status: Draft\n";
    const failing = await dispatchScenario(host, "TASK-I0.1-001", scenario("AC-04"));
    expect(failing.status).toBe("FAIL");
    expect(failing.error).toContain("matrix:26.6.2");
  });

  it("blocks a scenario outside the adapter task scope", async () => {
    const host = new RecordingHost();
    const result = await dispatchScenario(host, "TASK-I0.1-001", scenario("AC-01", "CLIENT-TASK-I0.1-002-01"));
    expect(result.status).toBe("BLOCKED");
    expect(result.error).toContain("ADAPTER_SCOPE_VIOLATION");
  });

  it("turns an adapter exception into FAIL with the real message", async () => {
    const boom: ScenarioAdapter = {
      taskId: "TASK-I0.1-777",
      label: "boom",
      describe: () => "throws",
      run: (): Promise<never> => Promise.reject(new Error("disk gone")),
    };
    registerAdapter(boom);
    const result = await dispatchScenario(new RecordingHost(), "TASK-I0.1-777", scenario("AC-01", "CLIENT-TASK-I0.1-777-01"));
    expect(result.status).toBe("FAIL");
    expect(result.error).toBe("disk gone");
  });

  it("exposes the real operations of the 001 adapter in its description", () => {
    const adapter = createTask001Adapter();
    expect(adapter.describe()).toContain("daemon start/stop/status");
  });
});
