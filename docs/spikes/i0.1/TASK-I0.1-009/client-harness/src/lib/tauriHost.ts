/**
 * The real host bridge: every method maps to a Rust command or a Tauri event.
 * There is no fallback/mock here on purpose — if a command is missing, the UI
 * shows the error instead of pretending to work.
 */

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";

import type { BuildInfo } from "./buildInfo";
import type {
  BuiltinOperationRequest,
  BuiltinOperationResult,
  DaemonStatus,
  DiscoveryListing,
  ExportEvidenceRequest,
  ExportReport,
  HostBridge,
  LogBundle,
  PathStat,
  QuitMode,
  MacosRegressionStatus,
  PlatformSelfTest,
  PortingProvenance,
} from "./host";

export const tauriHost: HostBridge = {
  buildInfo: () => invoke<BuildInfo>("build_info"),
  daemonStatus: () => invoke<DaemonStatus>("daemon_status"),
  startDaemon: () => invoke<DaemonStatus>("start_daemon"),
  stopDaemon: () => invoke<DaemonStatus>("stop_daemon"),
  readLogs: (limit: number) => invoke<LogBundle>("read_logs", { limit }),
  readManifestText: (path: string) => invoke<string>("read_manifest_text", { path }),
  async pickManifestPath(): Promise<string | null> {
    const selected = await open({
      multiple: false,
      directory: false,
      title: "Choose a Scenario Manifest",
      filters: [{ name: "Scenario Manifest", extensions: ["yaml", "yml"] }],
    });
    return typeof selected === "string" ? selected : null;
  },
  bundledManifestPath: (rel: string) => invoke<string>("bundled_manifest_path", { rel }),
  readPlatformMatrix: () => invoke<string>("read_platform_matrix"),
  readAdr: () => invoke<string>("read_adr"),
  openAdr: () => invoke<string>("open_adr"),
  showWindow: () => invoke<void>("show_window"),
  hideWindow: () => invoke<void>("hide_window"),
  quitApp: (mode: QuitMode) => invoke<void>("quit_app", { mode }),
  logEvent: (message: string) => invoke<void>("log_ui_event", { message }),
  async onQuitRequested(handler: () => void): Promise<() => void> {
    const unlisten = await listen("quit-requested", () => handler());
    return unlisten;
  },
  async onNavigate(handler: (page: string) => void): Promise<() => void> {
    const unlisten = await listen<string>("navigate", (event) => handler(event.payload));
    return unlisten;
  },
  discoveryListing: (root: string | null) => invoke<DiscoveryListing>("spike_root", { root }),
  runBuiltinOperation: (root: string | null, request: BuiltinOperationRequest) =>
    invoke<BuiltinOperationResult>("run_builtin_operation", { root, request }),
  statPath: (path: string) => invoke<PathStat>("stat_path", { path }),
  readTaskRegistry: (root: string | null) => invoke<string>("read_task_registry", { root }),
  async pickSpikeRoot(): Promise<string | null> {
    const selected = await open({
      multiple: false,
      directory: true,
      title: "Choose a spike root (contains TASK-I0.1-*/adapter.json)",
    });
    return typeof selected === "string" ? selected : null;
  },
  recordRunMetadata: (payload: string) => invoke<string>("record_run_metadata", { payload }),
  exportEvidenceBundle: (request: ExportEvidenceRequest) =>
    invoke<ExportReport>("export_evidence_bundle", { request }),
  async pickEvidenceFiles(): Promise<string[]> {
    const selected = await open({
      multiple: true,
      directory: false,
      title: "Choose screenshots / recordings captured by the verifier",
      filters: [
        { name: "Evidence", extensions: ["png", "jpg", "jpeg", "gif", "heic", "mov", "mp4", "m4v", "txt", "log"] },
      ],
    });
    if (selected === null) return [];
    return Array.isArray(selected) ? selected : [selected];
  },
  async pickExportDirectory(): Promise<string | null> {
    const selected = await open({
      multiple: false,
      directory: true,
      title: "Choose a folder for the evidence bundle",
    });
    return typeof selected === "string" ? selected : null;
  },
  platformSelfTest: () => invoke<PlatformSelfTest>("platform_self_test"),
  portingProvenance: () => invoke<PortingProvenance>("porting_provenance"),
  macosRegressionStatus: () => invoke<MacosRegressionStatus>("macos_regression_status"),
};
