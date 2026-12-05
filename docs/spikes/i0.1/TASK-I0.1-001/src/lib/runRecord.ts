/**
 * Persisted run metadata (DOC-044 §9 item 6).
 *
 * Until F-4 the harness kept results only in React state: nothing survived a
 * reload and nothing could be handed to TASK-I0.1-008. This module builds the
 * JSON record that is written under the app data dir (`runs/run-*.json`) and
 * the bundle metadata that is exported next to verifier-supplied screenshots.
 *
 * It deliberately contains nothing that could claim a capture: there is no
 * screenshot field, only `artifact_refs` paths the verifier selected.
 */

import type { DispatchStatus } from "./adapters";
import type { BuildInfo } from "./buildInfo";
import type { DaemonStatus, ExportEvidenceRequest } from "./host";
import type { ManifestScenario } from "./manifest";

export const RUN_METADATA_SCHEMA = "maestro.spike.harness.run-metadata/1";

export interface RunRecordSteps {
  preconditions: string[];
  ui_steps: string[];
  cleanup_steps: string[];
}

export interface RunRecord {
  schema: string;
  recorded_at_utc: string;
  task_id: string;
  scenario_id: string;
  acceptance_ref: string;
  scenario_mode: string;
  operation: string;
  steps: RunRecordSteps;
  expected: string;
  actual: string;
  error: string | null;
  outcome: DispatchStatus;
  adapter: string | null;
  human_checks: string[];
  /** Where the values came from; keeps the record honest at a glance. */
  provenance: string;
  started_at_utc: string;
  finished_at_utc: string;
  duration_ms: number;
  build: BuildInfo | null;
  daemon: {
    state: string;
    pid: number | null;
    last_heartbeat_utc: string | null;
    heartbeat_age_ms: number | null;
    heartbeat_path: string;
    log_path: string;
  } | null;
}

export interface BuildRunRecordInput {
  manifestTaskId: string;
  scenario: ManifestScenario;
  actual: string;
  error: string | null;
  status: DispatchStatus;
  adapter: string | null;
  human_checks: string[];
  build: BuildInfo | null;
  daemon: DaemonStatus | null;
  startedAt: Date;
  finishedAt: Date;
}

const PROVENANCE =
  "harness observation only — the independent client report is the only source of PASS (DOC-044 §7-8)";

export function buildRunRecord(input: BuildRunRecordInput): RunRecord {
  const { scenario } = input;
  return {
    schema: RUN_METADATA_SCHEMA,
    recorded_at_utc: input.finishedAt.toISOString(),
    task_id: input.manifestTaskId,
    scenario_id: scenario.scenario_id,
    acceptance_ref: scenario.acceptance_ref,
    scenario_mode: scenario.scenario_mode,
    operation: scenario.operation,
    steps: {
      preconditions: scenario.preconditions,
      ui_steps: scenario.ui_steps,
      cleanup_steps: scenario.cleanup_steps,
    },
    expected: scenario.expected_result,
    actual: input.actual,
    error: input.error,
    outcome: input.status,
    adapter: input.adapter,
    human_checks: input.human_checks,
    provenance: PROVENANCE,
    started_at_utc: input.startedAt.toISOString(),
    finished_at_utc: input.finishedAt.toISOString(),
    duration_ms: Math.max(0, input.finishedAt.getTime() - input.startedAt.getTime()),
    build: input.build,
    daemon: input.daemon === null ? null : {
      state: input.daemon.state,
      pid: input.daemon.pid,
      last_heartbeat_utc: input.daemon.last_heartbeat_utc,
      heartbeat_age_ms: input.daemon.heartbeat_age_ms,
      heartbeat_path: input.daemon.heartbeat_path,
      log_path: input.daemon.log_path,
    },
  };
}

export interface BundleMetadata {
  schema: string;
  exported_at_utc: string;
  run_count: number;
  runs: RunRecord[];
  artifact_policy: string;
}

export function buildBundleMetadata(records: RunRecord[], exportedAt: Date): BundleMetadata {
  return {
    schema: RUN_METADATA_SCHEMA,
    exported_at_utc: exportedAt.toISOString(),
    run_count: records.length,
    runs: records,
    artifact_policy:
      "screenshots and recordings are supplied by the verifier through the native file picker; the harness copies them verbatim and never captures them",
  };
}

export function buildExportRequest(
  records: RunRecord[],
  destination: string,
  artifacts: string[],
  exportedAt: Date,
): ExportEvidenceRequest {
  return {
    metadata_json: JSON.stringify(buildBundleMetadata(records, exportedAt), null, 2),
    artifacts: [...artifacts],
    destination,
  };
}
