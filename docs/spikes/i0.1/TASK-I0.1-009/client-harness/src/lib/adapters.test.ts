import { beforeEach, describe, expect, it } from "vitest";

import {
  OUTCOME_LEGEND,
  registerAdapter,
  registeredTaskIds,
  resetAdapterRegistry,
  dispatchScenario,
  type DispatchResult,
  type ScenarioAdapter,
} from "./adapters";
import { registerBuiltinAdapters } from "./defaultAdapters";
import { RecordingHost } from "./host";
import type { ManifestScenario } from "./manifest";
import { createTask001Adapter, HARNESS_BUNDLE_ID, TASK_001_BUNDLE_ID } from "./task001Adapter";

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

/** Sleep hook that advances the fake daemon heartbeat, so "advancing" is real. */
function tickingSleep(host: RecordingHost): (ms: number) => Promise<void> {
  return async (ms: number): Promise<void> => {
    host.statusValue = {
      ...host.statusValue,
      last_heartbeat_utc: `${host.statusValue.last_heartbeat_utc}+${ms}`,
      heartbeat_age_ms: 100,
    };
  };
}

const HARNESS_STATUSES = ["HARNESS_OBSERVED", "NEEDS_HUMAN", "FAIL", "BLOCKED"];
const HARNESS_ADDRESSABLE = HARNESS_STATUSES.concat(["ADAPTER_UNAVAILABLE", "NOT_TESTED"]);

function expectNoPass(result: DispatchResult): void {
  expect(HARNESS_ADDRESSABLE).toContain(result.status);
  expect(result.actual).not.toContain("status=PASS");
}

describe("scenario adapter dispatch", () => {
  beforeEach(() => {
    resetAdapterRegistry();
    registerBuiltinAdapters();
  });

  it("registers exactly the harness foundation adapter", () => {
    expect(registeredTaskIds()).toEqual(["TASK-I0.1-001"]);
  });

  it("keeps PASS out of the harness vocabulary on purpose", () => {
    expect(HARNESS_STATUSES).not.toContain("PASS");
    expect(OUTCOME_LEGEND).toContain("Only the client report may say PASS");
  });

  it("returns ADAPTER_UNAVAILABLE for a task whose adapter does not exist", async () => {
    const host = new RecordingHost();
    const foreign = scenario("AC-01", "CLIENT-TASK-I0.1-002-01");
    const result = await dispatchScenario(host, "TASK-I0.1-002", foreign);
    expect(result.status).toBe("ADAPTER_UNAVAILABLE");
    expect(result.error).toBe("ADAPTER_UNAVAILABLE: TASK-I0.1-002");
    expect(result.actual).toContain("was not executed");
    expect(result.human_checks).toEqual([]);
    expect(host.calls).toEqual([]);
  });

  it("observes a real bundle path for AC-01 and still reports NEEDS_HUMAN", async () => {
    const host = new RecordingHost();
    const result = await dispatchScenario(host, "TASK-I0.1-001", scenario("AC-01"));
    expect(result.status).toBe("HARNESS_OBSERVED");
    expectNoPass(result);
    expect(result.actual).toContain("Build: 0.1.0 (0123456)");
    expect(result.actual).toContain("bundle_id=com.maestro.spike.i0.1-001");
    expect(result.actual).toContain("installation path resolvable=true");
    expect(result.actual).toContain("bundle_stat(/tmp/fake.app): exists=true is_dir=true");
    expect(result.actual).toContain("sha256=feb2bc1a0fc81d52a0da70caaa0440b82927af18f08d927ba538c68769f5df6e");
    expect(result.human_checks.length).toBeGreaterThan(0);
    // N-4: AC-01 now really stats the bundle directory and the executable.
    expect(host.calls).toEqual([
      "buildInfo",
      "statPath:/tmp/fake.app",
      "statPath:/tmp/fake.app/Contents/MacOS/maestro-spike-harness",
    ]);
  });

  it("fails AC-01 when the app is not installed (no resolvable .app bundle)", async () => {
    const host = new RecordingHost();
    host.buildInfoValue = { ...host.buildInfoValue, app_path: null };
    const result = await dispatchScenario(host, "TASK-I0.1-001", scenario("AC-01"));
    expect(result.status).toBe("FAIL");
    expect(result.error).toContain("not an installed app");
    expect(result.actual).toContain("installation path resolvable=false");
  });

  it("fails AC-01 when the resolved .app is no longer on disk", async () => {
    const host = new RecordingHost();
    host.missingPaths.add("/tmp/fake.app");
    const result = await dispatchScenario(host, "TASK-I0.1-001", scenario("AC-01"));
    expect(result.status).toBe("FAIL");
    expect(result.error).toContain("not a directory on disk");
    expect(result.actual).toContain("bundle_stat(/tmp/fake.app): exists=false");
  });

  it("fails AC-01 when the executable inside the bundle is missing", async () => {
    const host = new RecordingHost();
    host.missingPaths.add("/tmp/fake.app/Contents/MacOS/maestro-spike-harness");
    const result = await dispatchScenario(host, "TASK-I0.1-001", scenario("AC-01"));
    expect(result.status).toBe("FAIL");
    expect(result.error).toContain("executable inside the bundle is not a file");
  });

  it("fails AC-01 when the bundle identifier belongs to another app", async () => {
    const host = new RecordingHost();
    host.buildInfoValue = { ...host.buildInfoValue, bundle_id: "com.maestro.desktop" };
    const result = await dispatchScenario(host, "TASK-I0.1-001", scenario("AC-01"));
    expect(result.status).toBe("FAIL");
    expect(result.error).toContain("com.maestro.desktop");
  });

  it("refuses AC-01 with ADAPTER_UNAVAILABLE when running inside the 009 harness build", async () => {
    const host = new RecordingHost();
    host.buildInfoValue = { ...host.buildInfoValue, bundle_id: HARNESS_BUNDLE_ID };
    const result = await dispatchScenario(host, "TASK-I0.1-001", scenario("AC-01"));
    // Not a misleading FAIL: the 001 adapter cannot prove 001 claims on this build.
    expect(result.status).toBe("BLOCKED");
    expect(result.error).toContain(`ADAPTER_UNAVAILABLE: TASK-I0.1-001`);
    expect(result.error).toContain(HARNESS_BUNDLE_ID);
    expect(result.error).toContain(TASK_001_BUNDLE_ID);
    expect(host.calls).toEqual(["buildInfo"]);
    expectNoPass(result);
  });

  it("proves the daemon heartbeat advances for AC-02 instead of trusting one read", async () => {
    const host = new RecordingHost();
    host.statusValue = { ...host.statusValue, state: "STOPPED", pid: null, reason: "daemon exited" };
    const result = await dispatchScenario(host, "TASK-I0.1-001", scenario("AC-02"), {
      sleep: tickingSleep(host),
    });
    expect(result.status).toBe("HARNESS_OBSERVED");
    expectNoPass(result);
    expect(host.calls).toEqual(["daemonStatus", "startDaemon", "daemonStatus", "showWindow"]);
    expect(result.actual).toContain("state=RUNNING");
    expect(result.actual).toContain("pid=5001");
    expect(result.human_checks.length).toBeGreaterThan(0);
  });

  it("fails AC-02 when the heartbeat is frozen although the pid answers", async () => {
    const host = new RecordingHost();
    const result = await dispatchScenario(host, "TASK-I0.1-001", scenario("AC-02"), {
      sleep: async () => undefined,
    });
    expect(result.status).toBe("FAIL");
    expect(result.error).toContain("heartbeat did not advance");
  });

  it("reports a daemon that refuses to start as FAIL, never as an observation", async () => {
    const host = new RecordingHost();
    host.statusValue = { ...host.statusValue, state: "STOPPED", pid: null };
    host.startDaemon = async (): Promise<typeof host.statusValue> => ({
      ...host.statusValue,
      state: "STOPPED",
      reason: "spawn failed",
    });
    const result = await dispatchScenario(host, "TASK-I0.1-001", scenario("AC-02"), {
      sleep: tickingSleep(host),
    });
    expect(result.status).toBe("FAIL");
    expect(result.actual).toContain('reason="spawn failed"');
  });

  it("validates the bundled manifest for AC-03", async () => {
    const host = new RecordingHost();
    host.manifestText.set("/bundled/client-scenario.yaml", SELF_MANIFEST);
    const result = await dispatchScenario(host, "TASK-I0.1-001", scenario("AC-03"), {
      spikeRoot: "/fake/spikes/i0.1",
    });
    expect(result.status).toBe("HARNESS_OBSERVED");
    expectNoPass(result);
    expect(result.actual).toContain("rows=4");
    expect(result.actual).toContain("CLIENT-TASK-I0.1-001-04");
    expect(result.human_checks.length).toBeGreaterThan(0);
  });

  it("fails AC-03 when the task registry cannot verify the acceptance set", async () => {
    const host = new RecordingHost();
    host.manifestText.set("/bundled/client-scenario.yaml", SELF_MANIFEST);
    host.registryFailure = "TASK_REGISTRY_UNVERIFIED: /nope/../../tasks/tasks.yaml (No such file)";
    const result = await dispatchScenario(host, "TASK-I0.1-001", scenario("AC-03"), {
      spikeRoot: "/nope",
    });
    expect(result.status).toBe("FAIL");
    expect(result.error).toContain("AC_SET_UNVERIFIED");
  });

  it("fails AC-03 when the manifest claims an AC the task does not own", async () => {
    const host = new RecordingHost();
    host.manifestText.set(
      "/bundled/client-scenario.yaml",
      SELF_MANIFEST.replace("acceptance_ref: AC-03", "acceptance_ref: AC-99"),
    );
    const result = await dispatchScenario(host, "TASK-I0.1-001", scenario("AC-03"), {
      spikeRoot: "/fake/spikes/i0.1",
    });
    expect(result.status).toBe("FAIL");
    expect(result.error).toContain("AC_REF_NOT_IN_TASK");
  });

  it("compares the ADR against the platform matrix for AC-04", async () => {
    const host = new RecordingHost();
    host.platforms =
      "os_name: macOS\nos_version: 26.6.2\narch: x86_64\nsigning: ad-hoc\nnotarized: false\n";
    host.adr = "status: Draft\nsigning: ad-hoc\nApple Silicon: NOT_TESTED\n";
    const result = await dispatchScenario(host, "TASK-I0.1-001", scenario("AC-04"));
    expect(result.status).toBe("HARNESS_OBSERVED");
    expectNoPass(result);
    expect(result.human_checks.length).toBeGreaterThan(0);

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
