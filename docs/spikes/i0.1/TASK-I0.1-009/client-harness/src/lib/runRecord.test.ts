import { describe, expect, it } from "vitest";

import { RecordingHost, type DaemonStatus } from "./host";
import type { ManifestScenario } from "./manifest";
import { buildBundleMetadata, buildExportRequest, buildRunRecord, RUN_METADATA_SCHEMA } from "./runRecord";

const SCENARIO: ManifestScenario = {
  scenario_id: "CLIENT-TASK-I0.1-001-02",
  operation: "window / tray / daemon",
  acceptance_ref: "AC-02",
  scenario_mode: "feature_path",
  preconditions: ["scenario 01 PASSED"],
  ui_steps: ["click the tray icon", "click Show Window"],
  expected_result: "window reappears",
  failure_or_recovery: "record the screenshot",
  cleanup_steps: ["quit via tray"],
};

const BUILD = new RecordingHost().buildInfoValue;
const DAEMON: DaemonStatus = new RecordingHost().statusValue;

const STARTED = new Date("2026-12-05T10:00:00.000Z");
const FINISHED = new Date("2026-12-05T10:00:02.500Z");

function record(): ReturnType<typeof buildRunRecord> {
  return buildRunRecord({
    manifestTaskId: "TASK-I0.1-001",
    scenario: SCENARIO,
    actual: "daemonStatus pid=40847 heartbeat advanced",
    error: null,
    status: "HARNESS_OBSERVED",
    adapter: "TASK-I0.1-001 (desktop shell)",
    human_checks: ["click the tray icon"],
    build: BUILD,
    daemon: DAEMON,
    startedAt: STARTED,
    finishedAt: FINISHED,
  });
}

describe("persisted run metadata", () => {
  it("carries scenario, steps, observed values, timestamps, build fingerprint and daemon evidence", () => {
    const item = record();
    expect(item.schema).toBe(RUN_METADATA_SCHEMA);
    expect(item.scenario_id).toBe("CLIENT-TASK-I0.1-001-02");
    expect(item.acceptance_ref).toBe("AC-02");
    expect(item.steps.ui_steps).toEqual(["click the tray icon", "click Show Window"]);
    expect(item.steps.preconditions).toEqual(["scenario 01 PASSED"]);
    expect(item.actual).toContain("pid=40847");
    expect(item.outcome).toBe("HARNESS_OBSERVED");
    expect(item.started_at_utc).toBe("2026-12-05T10:00:00.000Z");
    expect(item.finished_at_utc).toBe("2026-12-05T10:00:02.500Z");
    expect(item.duration_ms).toBe(2500);
    expect(item.build?.git_sha_short).toBe("0123456");
    expect(item.build?.bundle_id).toBe("com.maestro.spike.i0.1-001");
    expect(item.daemon?.pid).toBe(4242);
    expect(item.daemon?.last_heartbeat_utc).toBe("2026-12-05T00:00:01Z");
    expect(item.daemon?.heartbeat_path).toContain("heartbeat.json");
    expect(item.provenance).toContain("client report");
  });

  it("never invents a screenshot capture or a PASS", () => {
    const item = record();
    const json = JSON.stringify(item);
    expect(json).not.toContain("screenshot_path");
    expect(json).not.toContain("recorded_video");
    expect(item.outcome).not.toBe("PASS");
    // No artifact/capture field at all: only the export copies verifier files.
    expect(Object.keys(item)).not.toContain("artifacts");
    expect(Object.keys(item)).not.toContain("screenshot");
  });

  it("serialises as a bundle with the verifier-supplied file policy", () => {
    const metadata = buildBundleMetadata([record()], FINISHED);
    expect(metadata.run_count).toBe(1);
    expect(metadata.runs[0]?.scenario_id).toBe("CLIENT-TASK-I0.1-001-02");
    expect(metadata.artifact_policy).toContain("never captures");
    const parsed = JSON.parse(buildExportRequest([record()], "/tmp/out", [], FINISHED).metadata_json);
    expect(parsed.schema).toBe(RUN_METADATA_SCHEMA);
    expect(parsed.runs).toHaveLength(1);
  });

  it("passes the verifier-chosen files through untouched and adds none", () => {
    const request = buildExportRequest(
      [record()],
      "/Users/x/evidence-out",
      ["/Users/x/Desktop/01-window.png", "/Users/x/Desktop/02-tray.mov"],
      FINISHED,
    );
    expect(request.artifacts).toEqual(["/Users/x/Desktop/01-window.png", "/Users/x/Desktop/02-tray.mov"]);
    expect(request.destination).toBe("/Users/x/evidence-out");
    const empty = buildExportRequest([], "/Users/x/out", [], FINISHED);
    expect(empty.artifacts).toEqual([]);
    expect(JSON.parse(empty.metadata_json).runs).toEqual([]);
  });

  it("persists the exact JSON through the host bridge", async () => {
    const host = new RecordingHost();
    const item = record();
    const path = await host.recordRunMetadata(JSON.stringify(item, null, 2));
    expect(path).toContain("runs/");
    expect(host.recordedRuns).toHaveLength(1);
    expect(JSON.parse(host.recordedRuns[0] ?? "{}").scenario_id).toBe("CLIENT-TASK-I0.1-001-02");
    expect(host.calls).toContain("recordRunMetadata");

    host.recordFailure = "RUN_METADATA_DIR_FAILED: permission denied";
    await expect(host.recordRunMetadata("{}")).rejects.toThrow("RUN_METADATA_DIR_FAILED");
  });

  it("exports through the bridge and reports the folder plus copied files", async () => {
    const host = new RecordingHost();
    host.evidenceFiles = ["/tmp/shot.png"];
    const selected = await host.pickEvidenceFiles();
    expect(selected).toEqual(["/tmp/shot.png"]);
    const report = await host.exportEvidenceBundle(
      buildExportRequest([record()], "/tmp/out", selected, FINISHED),
    );
    expect(report.destination).toBe("/tmp/out");
    expect(report.metadata_path).toBe("/tmp/out/run-metadata.json");
    expect(report.copied[0]?.source).toBe("/tmp/shot.png");
    expect(report.copied[0]?.target).toBe("/tmp/out/evidence/shot.png");
    expect(report.note).toContain("did not capture");
    expect(host.exportedRequests[0]?.artifacts).toEqual(["/tmp/shot.png"]);
  });
});
