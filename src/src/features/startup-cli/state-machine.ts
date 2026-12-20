/**
 * P00 startup CLI scan state machine (RQO920).
 *
 * Every value rendered by the startup page comes from a real IPC response:
 * `cli.scan` counts, `cli.list` / `agentClient.list` rows and `AppError` from a
 * rejection. The machine only classifies that evidence; it never invents a
 * discovered CLI, a healthy adapter or a success state.
 */

import type {
  AgentClientInstallationView,
  AppError,
  CliInstallationView,
  CliScanResultView,
  DbFailureInjection,
  DbMigrateResultView,
  DbState,
  ScanMode,
  SystemStatusView,
} from "../../shared/api/ipc.js";
import { newCorrelationId, newIdempotencyKey, toAppError } from "../../shared/api/ipc.js";

export interface StartupScanData {
  readonly scan: CliScanResultView;
  readonly cliInstallations: readonly CliInstallationView[];
  readonly agentClients: readonly AgentClientInstallationView[];
}

export interface StartupScanCounters {
  /** All candidates the scan reported, including unclassified ones. */
  readonly discovered: number;
  /** Rows with a supported adapter, enabled and healthy (never assumed). */
  readonly available: number;
  /** Provider failures plus rows that reported an error/degraded health. */
  readonly abnormal: number;
}

/**
 * docs/03 §12.2 nine page states plus `ready` (the ordinary success state).
 * `loading` carries `previous` so it covers both Initial Loading and
 * Refreshing without mounting a fabricated data set.
 */
export const STARTUP_SCAN_NINE_STATES = [
  "initial",
  "loading",
  "empty",
  "error",
  "permission-denied",
  "conflict",
  "offline",
  "partial",
  "disabled",
] as const;

export type StartupScanState = StartupScanNineState | "ready";
export type StartupScanNineState = (typeof STARTUP_SCAN_NINE_STATES)[number];

export type StartupScanSnapshot =
  | { readonly state: "initial"; readonly label: "Initializing…" }
  | {
      readonly state: "loading";
      readonly label: "Scanning…";
      readonly previous: StartupScanData | null;
    }
  | {
      readonly state: "ready";
      readonly label: "Ready";
      readonly data: StartupScanData;
      readonly counters: StartupScanCounters;
    }
  | {
      readonly state: "empty";
      readonly label: "No agents discovered";
      readonly data: StartupScanData;
      readonly counters: StartupScanCounters;
    }
  | { readonly state: "error"; readonly label: "Error"; readonly error: AppError }
  | {
      readonly state: "permission-denied";
      readonly label: "Permission Denied";
      readonly error: AppError;
    }
  | {
      readonly state: "conflict";
      readonly label: "Conflict / Version Mismatch";
      readonly error: AppError;
    }
  | { readonly state: "offline"; readonly label: "Offline / Daemon Disconnected"; readonly reason: string }
  | {
      readonly state: "partial";
      readonly label: "Partial Data";
      readonly data: StartupScanData;
      readonly counters: StartupScanCounters;
    }
  | {
      readonly state: "disabled";
      readonly label: "Disabled / Unsupported Capability";
      readonly data: StartupScanData;
      readonly counters: StartupScanCounters;
    };

export type StartupScanEvent =
  | { readonly type: "SCAN_STARTED" }
  | { readonly type: "SCAN_SUCCEEDED"; readonly data: StartupScanData }
  | { readonly type: "SCAN_FAILED"; readonly error: AppError }
  | { readonly type: "DAEMON_OFFLINE"; readonly reason: string }
  | { readonly type: "RETRY" };

export const initialStartupScanSnapshot: StartupScanSnapshot = {
  state: "initial",
  label: "Initializing…",
};

/** Minimal projection of `DbStatusView` needed before discovery can open the DB. */
export interface StartupScanDbStatus {
  readonly db_state: DbState;
  readonly schema_version: string | null;
}

/** The one client surface the startup scan needs (additive reuse of IPC). */
export interface StartupScanClient {
  readonly getStatus: () => Promise<SystemStatusView>;
  /** Additive in contract 1.7.0: `IpcClient.getDbStatus` already provides this. */
  readonly getDbStatus: () => Promise<StartupScanDbStatus>;
  /** Additive in contract 1.7.0: `IpcClient.migrateDb` already provides this. */
  readonly migrateDb: (
    failureInjection: DbFailureInjection,
    idempotencyKey: string,
  ) => Promise<DbMigrateResultView>;
  readonly scanCli: (params: {
    readonly mode: ScanMode;
    readonly idempotencyKey: string;
  }) => Promise<CliScanResultView>;
  readonly listCli: () => Promise<{ readonly items: readonly CliInstallationView[] }>;
  readonly listAgentClients: (params?: {
    readonly includeMissing?: boolean;
  }) => Promise<{
    readonly items: readonly AgentClientInstallationView[];
    readonly total: number;
  }>;
}

/** Read-only projection of the counters, available to every state with data. */
export function startupScanCounters(data: StartupScanData): StartupScanCounters {
  const cliAvailable = data.cliInstallations.filter(
    (row) => row.enabled && row.health_state === "healthy" && row.adapter_state === "available",
  ).length;
  const agentAvailable = data.agentClients.filter(
    (row) => row.adapter_state === "available",
  ).length;
  const cliAbnormal = data.cliInstallations.filter(
    (row) =>
      row.health_state === "unhealthy" ||
      row.health_state === "degraded" ||
      row.adapter_state === "error",
  ).length;
  const agentAbnormal = data.agentClients.filter((row) => row.adapter_state === "error").length;
  return {
    discovered:
      data.scan.cli_discovered_count +
      data.scan.agent_client_discovered_count +
      data.scan.unclassified_candidate_count,
    available: cliAvailable + agentAvailable,
    abnormal: data.scan.provider_failures.length + cliAbnormal + agentAbnormal,
  };
}

function dataOf(snapshot: StartupScanSnapshot): StartupScanData | null {
  switch (snapshot.state) {
    case "ready":
    case "empty":
    case "partial":
    case "disabled":
      return snapshot.data;
    case "loading":
      return snapshot.previous;
    default:
      return null;
  }
}

function classifySuccess(data: StartupScanData): StartupScanSnapshot {
  const counters = startupScanCounters(data);
  const rows = data.cliInstallations.length + data.agentClients.length;
  if (counters.discovered === 0 && rows === 0 && data.scan.provider_failures.length === 0) {
    return { state: "empty", label: "No agents discovered", data, counters };
  }
  if (data.scan.provider_failures.length > 0) {
    return { state: "partial", label: "Partial Data", data, counters };
  }
  const anyAvailable =
    data.cliInstallations.some(
      (row) => row.enabled && row.adapter_state === "available",
    ) || data.agentClients.some((row) => row.adapter_state === "available");
  if (rows > 0 && !anyAvailable) {
    // docs/03 §3.4: an installation without a supported adapter is discovered
    // but not assignable. This is evidence, not an invented error.
    return { state: "disabled", label: "Disabled / Unsupported Capability", data, counters };
  }
  return { state: "ready", label: "Ready", data, counters };
}

function classifyError(error: AppError): StartupScanSnapshot {
  const code = error.code.toUpperCase();
  if (code.includes("PERMISSION") || code.includes("DENIED") || code.includes("FORBIDDEN")) {
    return { state: "permission-denied", label: "Permission Denied", error };
  }
  if (code.includes("CONFLICT") || code.includes("VERSION_MISMATCH")) {
    return { state: "conflict", label: "Conflict / Version Mismatch", error };
  }
  if (
    code.includes("DAEMON") ||
    code.includes("OFFLINE") ||
    code.includes("CONNECTION") ||
    code.includes("TIMEOUT")
  ) {
    return {
      state: "offline",
      label: "Offline / Daemon Disconnected",
      reason: `${error.code}: ${error.message}`,
    };
  }
  return { state: "error", label: "Error", error };
}

export function startupScanReducer(
  state: StartupScanSnapshot,
  event: StartupScanEvent,
): StartupScanSnapshot {
  switch (event.type) {
    case "SCAN_STARTED":
    case "RETRY":
      return { state: "loading", label: "Scanning…", previous: dataOf(state) };
    case "SCAN_SUCCEEDED":
      return classifySuccess(event.data);
    case "SCAN_FAILED":
      return classifyError(event.error);
    case "DAEMON_OFFLINE":
      return {
        state: "offline",
        label: "Offline / Daemon Disconnected",
        reason: event.reason,
      };
  }
}

/**
 * One real startup scan: observe the daemon, then scan and read the two
 * registries. All calls are async so the main window stays navigable; the
 * state machine paints the pending state while they run.
 */
export async function runStartupScan(
  client: StartupScanClient,
  dispatch: (event: StartupScanEvent) => void,
  mode: ScanMode = "incremental",
  newKey: () => string = newIdempotencyKey,
): Promise<void> {
  dispatch({ type: "SCAN_STARTED" });
  try {
    const status = await client.getStatus();
    if (status.daemon_state === "STOPPED" || status.daemon_state === "DISCONNECTED") {
      dispatch({ type: "DAEMON_OFFLINE", reason: `daemon_state=${status.daemon_state}` });
      return;
    }
    // Discovery refuses to open an unmigrated DB (`DB_OPEN_FAILED`), so the
    // first screen must migrate before it scans. Probe the real db.getStatus:
    // a healthy, migrated DB is never migrated twice.
    const dbStatus = await client.getDbStatus();
    if (dbStatus.db_state === "UNSTARTABLE" || dbStatus.db_state === "ERROR") {
      // A corrupt/unstartable DB is evidence to report, not a reason to force
      // a migration from the startup path.
      dispatch({
        type: "SCAN_FAILED",
        error: {
          code: dbStatus.db_state === "UNSTARTABLE" ? "DB_UNSTARTABLE" : "DB_OPEN_FAILED",
          message: `db_state=${dbStatus.db_state}; startup scan requires a migrated database`,
          retryable: false,
          correlation_id: newCorrelationId(),
        },
      });
      return;
    }
    if (
      dbStatus.schema_version === null ||
      dbStatus.db_state === "NOT_INITIALIZED" ||
      dbStatus.db_state === "MIGRATION_REQUIRED"
    ) {
      await client.migrateDb("none", newKey());
    }
    const scan = await client.scanCli({ mode, idempotencyKey: newKey() });
    const [cliList, agentClients] = await Promise.all([
      client.listCli(),
      client.listAgentClients({ includeMissing: true }),
    ]);
    dispatch({
      type: "SCAN_SUCCEEDED",
      data: {
        scan,
        cliInstallations: cliList.items,
        agentClients: agentClients.items,
      },
    });
  } catch (reason: unknown) {
    dispatch({ type: "SCAN_FAILED", error: toAppError(reason, newCorrelationId()) });
  }
}

/** Data available to the page in any non-failure state (never fabricated). */
export function visibleStartupScanData(snapshot: StartupScanSnapshot): StartupScanData | null {
  return dataOf(snapshot);
}
