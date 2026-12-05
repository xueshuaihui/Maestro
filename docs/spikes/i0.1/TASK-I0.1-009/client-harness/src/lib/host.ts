/**
 * The only seam between the React UI and the Tauri process.
 *
 * Everything is injected so that unit tests can dispatch scenarios and render
 * projections against a fake host without a GUI, while the real adapter used in
 * the app (`tauriHost.ts`) talks to the Rust commands.
 */

import type { BuildInfo } from "./buildInfo";

export type DaemonState = "RUNNING" | "STOPPED" | "UNKNOWN";

export interface DaemonStatus {
  state: DaemonState;
  pid: number | null;
  started_at_utc: string | null;
  last_heartbeat_utc: string | null;
  heartbeat_age_ms: number | null;
  heartbeat_path: string;
  log_path: string;
  /** Human readable explanation, always present (e.g. "no heartbeat file yet"). */
  reason: string;
}

export type QuitMode = "stop_task" | "keep_background" | "plain";

export interface LogBundle {
  path: string;
  lines: string[];
}

/** One `<spike-root>/<TASK-ID>/adapter.json` file, read verbatim. */
export interface DescriptorSource {
  task_id: string;
  path: string;
  text: string;
}

/** Result of scanning the spike root (Rust side; no validation happens there). */
export interface DiscoveryListing {
  /** Resolved root; empty only when `source` is `not_set`. */
  root: string;
  /**
   * How the root was resolved, in the documented order:
   * "explicit" | "env" | "saved" | "bundle-relative" | "not_set".
   */
  source: string;
  /** Why a candidate was skipped / why nothing is set. Never silent. */
  note: string | null;
  descriptors: DescriptorSource[];
  skipped: string[];
}

/**
 * Only the built-in operation kinds the Harness actually implements may be
 * requested; the Rust side re-validates every field (defence in depth).
 */
export type BuiltinOperationKind = "binary_fingerprint" | "read_text_file";

export interface BuiltinOperationRequest {
  task_id: string;
  operation: string;
  kind: BuiltinOperationKind;
  executable?: string | null;
  argv: string[];
  relative_path?: string | null;
}

/** Evidence bundle export request (DOC-044 §9 item 6). */
export interface ExportEvidenceRequest {
  metadata_json: string;
  artifacts: string[];
  destination: string;
}

export interface CopiedArtifact {
  source: string;
  target: string;
  bytes: number;
}

export interface ExportReport {
  destination: string;
  metadata_path: string;
  metadata_bytes: number;
  copied: CopiedArtifact[];
  /** Files that were not copied, with the reason. Never silent. */
  skipped: string[];
  note: string;
}

/** What a real `stat`/hash of one path observed (Rust `stat_path`). */
export interface PathStat {
  path: string;
  /** canonical path when it exists, otherwise the path as given */
  resolved: string;
  exists: boolean;
  is_file: boolean;
  is_dir: boolean;
  size_bytes: number | null;
  modified_unix_ms: number | null;
  /** SHA-256 of the file bytes (files only, capped server-side) */
  sha256: string | null;
  hash_note: string | null;
}

export interface BuiltinOperationResult {
  kind: string;
  command_display: string;
  exit_code: number | null;
  stdout: string;
  stderr: string;
  bytes: number;
  truncated: boolean;
}

export interface ProbeResult {
  name: string;
  ok: boolean;
  value: string;
  detail: string;
}

export interface PlatformSelfTest {
  os: string;
  process_liveness: ProbeResult;
  parent_watchdog: ProbeResult;
  data_dir: ProbeResult;
  atomic_replace: ProbeResult;
}

export interface MacosRegressionStatus {
  status: string;
  run_id: string;
  tested_commit_sha: string;
  reason: string;
  dispatcher: string;
}

export interface PortingProvenance {
  baseline: string;
  diff_exit_code: number;
  diff_stdout: string;
  diff_file_count: number;
  source_tree_sha: string;
  attestation_path: string;
  attestation_found: boolean;
  macos_regression: MacosRegressionStatus;
}

export interface HostBridge {
  buildInfo(): Promise<BuildInfo>;
  daemonStatus(): Promise<DaemonStatus>;
  startDaemon(): Promise<DaemonStatus>;
  stopDaemon(): Promise<DaemonStatus>;
  readLogs(limit: number): Promise<LogBundle>;
  readManifestText(path: string): Promise<string>;
  pickManifestPath(): Promise<string | null>;
  bundledManifestPath(rel: string): Promise<string>;
  readPlatformMatrix(): Promise<string>;
  readAdr(): Promise<string>;
  openAdr(): Promise<string>;
  showWindow(): Promise<void>;
  hideWindow(): Promise<void>;
  quitApp(mode: QuitMode): Promise<void>;
  logEvent(message: string): Promise<void>;
  onQuitRequested(handler: () => void): Promise<() => void>;
  onNavigate(handler: (page: string) => void): Promise<() => void>;
  /** DOC-044 §9: scan `<spike-root>/<TASK-ID>/adapter.json`; root=null → resolve. */
  discoveryListing(root: string | null): Promise<DiscoveryListing>;
  /** Run one allow-listed built-in operation for a discovered descriptor. */
  runBuiltinOperation(
    root: string | null,
    request: BuiltinOperationRequest,
  ): Promise<BuiltinOperationResult>;
  /** Native directory picker; null when the user cancels. */
  pickSpikeRoot(): Promise<string | null>;
  /** `stat` + SHA-256 of one absolute path; never throws for a missing path. */
  statPath(path: string): Promise<PathStat>;
  /**
   * `docs/tasks/tasks.yaml` resolved from `<spike-root>/../../tasks/tasks.yaml`.
   * Throws `TASK_REGISTRY_UNVERIFIED: …` when it cannot be read.
   */
  readTaskRegistry(root: string | null): Promise<string>;
  /** Persist one run record as JSON under the app data dir; returns its path. */
  recordRunMetadata(payload: string): Promise<string>;
  /** Write run-metadata.json + copy the verifier-selected files into `destination`. */
  exportEvidenceBundle(request: ExportEvidenceRequest): Promise<ExportReport>;
  /** Multi-select picker for screenshots/recordings supplied by the verifier. */
  pickEvidenceFiles(): Promise<string[]>;
  /** Native directory picker for the evidence bundle destination. */
  pickExportDirectory(): Promise<string | null>;
  /** Real OS probes measured by Rust on every call. */
  platformSelfTest(): Promise<PlatformSelfTest>;
  /** Real git/disk provenance for the 001 baseline and macOS regression. */
  portingProvenance(): Promise<PortingProvenance>;
  /** Explicit UNSUPPORTED when no machine-A run has been archived. */
  macosRegressionStatus(): Promise<MacosRegressionStatus>;
}

/** Fake host used by unit tests; records calls instead of touching the OS. */
export class RecordingHost implements HostBridge {
  readonly calls: string[] = [];
  buildInfoValue: BuildInfo;
  statusValue: DaemonStatus;
  logsValue: LogBundle;
  manifestText = new Map<string, string>();
  platforms = "";
  adr = "";
  /**
   * Bundle-relative candidate the fake exposes as its default; `null` means the
   * fake bundle contains no `spikes/i0.1` tree (the shipped bundle's situation).
   */
  discoveryRoot: string | null = "/fake/spikes/i0.1";
  /** Simulated `MAESTRO_SPIKE_ROOT` (wins over a saved choice). */
  envSpikeRoot: string | null = null;
  /** Simulated persisted choice from the app config dir. */
  savedSpikeRoot: string | null = null;
  /** What a simulated "Choose spike root…" pick returns. */
  pickedSpikeRoot: string | null = null;
  descriptorSources: DescriptorSource[] = [];
  skippedEntries: string[] = [];
  operationHandler: ((request: BuiltinOperationRequest) => BuiltinOperationResult) | null = null;
  recordedRuns: string[] = [];
  exportedRequests: ExportEvidenceRequest[] = [];
  evidenceFiles: string[] = [];
  exportDirectory: string | null = "/fake-export";
  recordFailure: string | null = null;
  /** Paths the fake filesystem reports as absent (everything else exists). */
  missingPaths = new Set<string>();
  registryFailure: string | null = null;
  /** Minimal stand-in for docs/tasks/tasks.yaml; tests may override it. */
  registryText =
    "tasks:\n" +
    "- task_id: TASK-I0.1-001\n" +
    "  acceptance_criteria_items: [a, b, c, d]\n" +
    "- task_id: TASK-I0.1-002\n" +
    "  acceptance_criteria_items: [a, b, c]\n";

  constructor() {
    this.buildInfoValue = {
      version: "0.1.0",
      git_sha: "0123456789abcdef0123456789abcdef01234567",
      git_sha_short: "0123456",
      bundle_id: "com.maestro.spike.i0.1-001",
      built_at_utc: "2026-12-05T00:00:00Z",
      app_path: "/tmp/fake.app",
      executable_path: "/tmp/fake.app/Contents/MacOS/maestro-spike-harness",
      data_dir: "/tmp/fake-data",
    };
    this.statusValue = {
      state: "RUNNING",
      pid: 4242,
      started_at_utc: "2026-12-05T00:00:00Z",
      last_heartbeat_utc: "2026-12-05T00:00:01Z",
      heartbeat_age_ms: 400,
      heartbeat_path: "/tmp/fake-data/heartbeat.json",
      log_path: "/tmp/fake-data/daemon.log",
      reason: "heartbeat fresh",
    };
    this.logsValue = {
      path: "/tmp/fake-data/daemon.log",
      lines: ["2026-12-05T00:00:01Z daemon heartbeat seq=1 correlation_id=test-1"],
    };
  }

  async buildInfo(): Promise<BuildInfo> {
    this.calls.push("buildInfo");
    return this.buildInfoValue;
  }

  async daemonStatus(): Promise<DaemonStatus> {
    this.calls.push("daemonStatus");
    return this.statusValue;
  }

  async startDaemon(): Promise<DaemonStatus> {
    this.calls.push("startDaemon");
    this.statusValue = {
      ...this.statusValue,
      state: "RUNNING",
      pid: this.statusValue.pid === null ? 5001 : this.statusValue.pid + 1,
      reason: "started by fake host",
    };
    return this.statusValue;
  }

  async stopDaemon(): Promise<DaemonStatus> {
    this.calls.push("stopDaemon");
    this.statusValue = { ...this.statusValue, state: "STOPPED", pid: null, reason: "stopped by fake host" };
    return this.statusValue;
  }

  async readLogs(): Promise<LogBundle> {
    this.calls.push("readLogs");
    return this.logsValue;
  }

  async readManifestText(path: string): Promise<string> {
    this.calls.push(`readManifestText:${path}`);
    const text = this.manifestText.get(path);
    if (text === undefined) throw new Error(`MANIFEST_NOT_FOUND: ${path}`);
    return text;
  }

  async pickManifestPath(): Promise<string | null> {
    this.calls.push("pickManifestPath");
    return null;
  }

  async bundledManifestPath(rel: string): Promise<string> {
    this.calls.push(`bundledManifestPath:${rel}`);
    return `/bundled/${rel}`;
  }

  async readPlatformMatrix(): Promise<string> {
    this.calls.push("readPlatformMatrix");
    return this.platforms;
  }

  async readAdr(): Promise<string> {
    this.calls.push("readAdr");
    return this.adr;
  }

  async openAdr(): Promise<string> {
    this.calls.push("openAdr");
    return "/bundled/adr/ADR-SPIKE-001-desktop-shell-platform.md";
  }

  async showWindow(): Promise<void> {
    this.calls.push("showWindow");
  }

  async hideWindow(): Promise<void> {
    this.calls.push("hideWindow");
  }

  async quitApp(mode: QuitMode): Promise<void> {
    this.calls.push(`quitApp:${mode}`);
  }

  async logEvent(message: string): Promise<void> {
    this.calls.push(`logEvent:${message}`);
  }

  async onQuitRequested(): Promise<() => void> {
    this.calls.push("onQuitRequested");
    return () => undefined;
  }

  async onNavigate(): Promise<() => void> {
    this.calls.push("onNavigate");
    return () => undefined;
  }

  async discoveryListing(root: string | null): Promise<DiscoveryListing> {
    this.calls.push(`discoveryListing:${root ?? "auto"}`);
    if (root !== null && root !== "") {
      return {
        root,
        source: "explicit",
        note: null,
        descriptors: this.descriptorSources,
        skipped: this.skippedEntries,
      };
    }
    // Mirrors the Rust order (QA N-5): env → saved → bundle-relative → not set.
    if (this.envSpikeRoot !== null) {
      return {
        root: this.envSpikeRoot,
        source: "env",
        note: null,
        descriptors: this.descriptorSources,
        skipped: this.skippedEntries,
      };
    }
    if (this.savedSpikeRoot !== null) {
      return {
        root: this.savedSpikeRoot,
        source: "saved",
        note: null,
        descriptors: this.descriptorSources,
        skipped: this.skippedEntries,
      };
    }
    if (this.discoveryRoot !== null) {
      return {
        root: this.discoveryRoot,
        source: "bundle-relative",
        note: null,
        descriptors: this.descriptorSources,
        skipped: this.skippedEntries,
      };
    }
    return {
      root: "",
      source: "not_set",
      note:
        "SPIKE_ROOT_NOT_SET: no spike root is configured — set MAESTRO_SPIKE_ROOT, or use " +
        '"Choose spike root…" in the Scenario Loader (the choice is saved and reused next start)',
      descriptors: [],
      skipped: this.skippedEntries,
    };
  }

  async runBuiltinOperation(
    root: string | null,
    request: BuiltinOperationRequest,
  ): Promise<BuiltinOperationResult> {
    this.calls.push(`runBuiltinOperation:${root ?? "default"}:${request.task_id}:${request.operation}`);
    if (this.operationHandler === null) {
      throw new Error(`OPERATION_NOT_ALLOWED: ${request.task_id}/${request.operation}`);
    }
    return this.operationHandler(request);
  }

  async pickSpikeRoot(): Promise<string | null> {
    this.calls.push("pickSpikeRoot");
    return this.pickedSpikeRoot;
  }

  async statPath(path: string): Promise<PathStat> {
    this.calls.push(`statPath:${path}`);
    if (this.missingPaths.has(path)) {
      return {
        path,
        resolved: path,
        exists: false,
        is_file: false,
        is_dir: false,
        size_bytes: null,
        modified_unix_ms: null,
        sha256: null,
        hash_note: "path does not exist",
      };
    }
    const isDir = path.endsWith(".app");
    return {
      path,
      resolved: path,
      exists: true,
      is_file: !isDir,
      is_dir: isDir,
      size_bytes: isDir ? null : 5_064_880,
      modified_unix_ms: 1_764_940_000_000,
      sha256: isDir
        ? null
        : "feb2bc1a0fc81d52a0da70caaa0440b82927af18f08d927ba538c68769f5df6e",
      hash_note: null,
    };
  }

  async readTaskRegistry(root: string | null): Promise<string> {
    this.calls.push(`readTaskRegistry:${root ?? "default"}`);
    if (this.registryFailure !== null) throw new Error(this.registryFailure);
    return this.registryText;
  }

  async recordRunMetadata(payload: string): Promise<string> {
    this.calls.push("recordRunMetadata");
    if (this.recordFailure !== null) throw new Error(this.recordFailure);
    this.recordedRuns.push(payload);
    return `/fake-data/runs/run-${this.recordedRuns.length}.json`;
  }

  async exportEvidenceBundle(request: ExportEvidenceRequest): Promise<ExportReport> {
    this.calls.push(`exportEvidenceBundle:${request.destination}`);
    this.exportedRequests.push(request);
    return {
      destination: request.destination,
      metadata_path: `${request.destination}/run-metadata.json`,
      metadata_bytes: request.metadata_json.length,
      copied: request.artifacts.map((source) => ({
        source,
        target: `${request.destination}/evidence/${source.split("/").pop() ?? "artifact"}`,
        bytes: 1,
      })),
      skipped: [],
      note: "the harness did not capture these files; they were supplied by the verifier",
    };
  }

  async pickEvidenceFiles(): Promise<string[]> {
    this.calls.push("pickEvidenceFiles");
    return [...this.evidenceFiles];
  }

  async pickExportDirectory(): Promise<string | null> {
    this.calls.push("pickExportDirectory");
    return this.exportDirectory;
  }

  platformSelfTestValue: PlatformSelfTest = {
    os: "fake",
    process_liveness: { name: "process_liveness", ok: true, value: "alive_pid=1 alive=true", detail: "fake" },
    parent_watchdog: { name: "parent_watchdog", ok: true, value: "parent_pid=0 alive=true", detail: "fake" },
    data_dir: { name: "data_dir", ok: true, value: "/fake/data", detail: "fake" },
    atomic_replace: { name: "atomic_replace", ok: true, value: "seqs=[1,2]", detail: "fake" },
  };
  provenanceValue: PortingProvenance = {
    baseline: "e48b655d0e1896ac1a230d44e3c332c6b0d24a1d",
    diff_exit_code: 0,
    diff_stdout: "<empty — zero diff>",
    diff_file_count: 0,
    source_tree_sha: "0123456",
    attestation_path: "docs/spikes/i0.1/TASK-I0.1-009/evidence/zero-diff-attestation.txt",
    attestation_found: true,
    macos_regression: {
      status: "UNSUPPORTED",
      run_id: "",
      tested_commit_sha: "",
      reason: "machine A has not dispatched",
      dispatcher: "machine A Orchestrator",
    },
  };
  regressionValue: MacosRegressionStatus = this.provenanceValue.macos_regression;

  async platformSelfTest(): Promise<PlatformSelfTest> {
    this.calls.push("platformSelfTest");
    return this.platformSelfTestValue;
  }
  async portingProvenance(): Promise<PortingProvenance> {
    this.calls.push("portingProvenance");
    return this.provenanceValue;
  }
  async macosRegressionStatus(): Promise<MacosRegressionStatus> {
    this.calls.push("macosRegressionStatus");
    return this.regressionValue;
  }
}
