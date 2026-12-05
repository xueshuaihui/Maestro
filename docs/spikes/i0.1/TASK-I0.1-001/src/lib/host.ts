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

  constructor() {
    this.buildInfoValue = {
      version: "0.1.0",
      git_sha: "0123456789abcdef0123456789abcdef01234567",
      git_sha_short: "0123456",
      bundle_id: "com.maestro.spike.i0.1-001",
      built_at_utc: "2026-12-05T00:00:00Z",
      app_path: "/tmp/fake.app",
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
}
