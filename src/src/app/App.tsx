import { useCallback, useEffect, useReducer, useRef, useState } from "react";
import type { JSX } from "react";
import { Breadcrumb, Button, Input, MaestroProvider, Menu } from "@maestro/ui";

import {
  DESIGN_SYSTEM_PATH,
  DIAGNOSTICS_PATH,
  NAV_GROUPS,
  NAV_ITEMS,
  OVERVIEW_PATH,
  RUNTIME_PATH,
  labelForPath,
} from "../features/navigation/navigation.js";
import { useRoute } from "../features/navigation/useRoute.js";
import {
  clampInspectorWidth,
  clampSiderWidth,
  contextToQuery,
  loadLayout,
  saveLayout,
  validateRouteContext,
  type ContextIds,
  type DaemonProjectRef,
  type DaemonWorkItemRef,
  type LayoutState,
} from "../features/navigation/layout.js";
import { MultiPanelShell } from "./MultiPanelShell.js";
import {
  daemonIsRunning,
  initialPageSnapshot,
  pageReducer,
  waitForLoadingWindow,
  type SystemStatusView,
} from "../features/diagnostics/state-machine.js";
import { DiagnosticsPage } from "../features/diagnostics/DiagnosticsPage.js";
import { DesignSystemPage } from "../features/design-system/DesignSystemPage.js";
import { WorkbenchPage } from "../features/workbench/WorkbenchPage.js";
import { LaunchWorkspacePage } from "../features/launch/LaunchWorkspacePage.js";
import { WorkflowLibraryPage } from "../features/workflows/WorkflowLibraryPage.js";
import { RoleLibraryPage } from "../features/roles/RoleLibraryPage.js";
import { IterationPlanPage } from "../features/iterations/IterationPlanPage.js";
import { ArtifactsEventsPage } from "../features/artifacts/ArtifactsEventsPage.js";
import { DefectsReworkPage } from "../features/defects/DefectsReworkPage.js";
import { StartupCliPage } from "../features/startup-cli/StartupCliPage.js";
import {
  initialStartupScanSnapshot,
  runStartupScan,
  startupScanCounters,
  startupScanReducer,
  visibleStartupScanData,
} from "../features/startup-cli/state-machine.js";
import {
  EVENT_PAGE_SERVER_LIMIT,
  newCorrelationId,
  newIdempotencyKey,
  toAppError,
  type AgentClientListResultView,
  type AppError,
  type CliListResultView,
  type CliScanResultView,
  type DbBackupInfoView,
  type DbBackupResultView,
  type DbMigrateResultView,
  type DbMutationView,
  type DbRestoreResultView,
  type DbStatusView,
  type EventPageView,
  type IpcClient,
  type OperationResultView,
  type ScanMode,
  type VersionInfoView,
} from "../shared/api/ipc.js";

export interface AppProps {
  readonly client: IpcClient;
}

type StatusMode = "success" | "empty" | "offline" | "none";

/**
 * Silent health poll cadence while Diagnostics is on screen
 * (PCR-I1.1-015-003 §2). It never mounts a loading state.
 */
export const HEALTH_POLL_INTERVAL_MS = 1500;

/** Human-readable one-line projection of the last DB response (never invented). */
function migrateOutcome(result: {
  readonly state: string;
  readonly target: string;
  readonly schema_version: string | null;
  readonly applied_count: number;
  readonly waived_count: number;
  readonly correlation_id: string;
}): string {
  return [
    `state=${result.state}`,
    `target=${result.target}`,
    `schema_version=${result.schema_version ?? "—"}`,
    `applied_count=${result.applied_count}`,
    `waived_count=${result.waived_count}`,
    `correlation_id=${result.correlation_id}`,
  ].join(" ");
}

function backupOutcome(result: {
  readonly state: string;
  readonly backup_id: string;
  readonly snapshot_path: string;
  readonly metadata_path: string;
  readonly snapshot_bytes: number;
  readonly snapshot_sha256: string;
  readonly correlation_id: string;
}): string {
  return [
    `state=${result.state}`,
    `backup_id=${result.backup_id}`,
    `snapshot_path=${result.snapshot_path}`,
    `metadata_path=${result.metadata_path}`,
    `snapshot_bytes=${result.snapshot_bytes}`,
    `snapshot_sha256=${result.snapshot_sha256}`,
    `correlation_id=${result.correlation_id}`,
  ].join(" ");
}

function restoreOutcome(result: {
  readonly state: string;
  readonly restored_backup_id: string;
  readonly pre_restore_backup_id: string;
  readonly schema_version: string | null;
  readonly restored_snapshot_sha256: string;
  readonly correlation_id: string;
}): string {
  return [
    `state=${result.state}`,
    `restored_backup=${result.restored_backup_id}`,
    `pre_restore_backup=${result.pre_restore_backup_id}`,
    `schema_version=${result.schema_version ?? "—"}`,
    `restored_snapshot_sha256=${result.restored_snapshot_sha256}`,
    `correlation_id=${result.correlation_id}`,
  ].join(" ");
}

function failureOutcome(error: AppError, target?: string): string {
  return [
    "state=FAILED",
    ...(target === undefined ? [] : [`target=${target}`]),
    `error_code=${error.code}`,
    `message=${error.message}`,
    `retryable=${String(error.retryable)}`,
    `correlation_id=${error.correlation_id}`,
  ].join(" ");
}

/**
 * Display projections of the real IPC results. They are derived only from a
 * resolved response and exist so the DB block can render the fields the frozen
 * `ui_steps` require recording (including the backup snapshot/metadata paths)
 * without the automatic status refresh overwriting the mutation result.
 */
function migrateView(result: DbMigrateResultView): DbMutationView {
  return {
    kind: "migrate",
    state: result.state,
    backup_id: result.pre_migration_backup_id,
    snapshot_path: null,
    metadata_path: null,
    schema_version: result.schema_version,
    pre_restore_backup_id: null,
    correlation_id: result.correlation_id,
  };
}

function backupView(result: DbBackupResultView): DbMutationView {
  return {
    kind: "backup",
    state: result.state,
    backup_id: result.backup_id,
    snapshot_path: result.snapshot_path,
    metadata_path: result.metadata_path,
    schema_version: result.schema_version,
    pre_restore_backup_id: null,
    correlation_id: result.correlation_id,
  };
}

function restoreView(result: DbRestoreResultView): DbMutationView {
  return {
    kind: "restore",
    state: result.state,
    backup_id: result.restored_backup_id,
    snapshot_path: null,
    metadata_path: null,
    schema_version: result.schema_version,
    pre_restore_backup_id: result.pre_restore_backup_id,
    correlation_id: result.correlation_id,
  };
}

/**
 * One-line, redaction-safe projection of a real `event.replay` page. It states
 * the cursor window and the next cursor, never a fabricated count.
 */
function replayOutcome(page: EventPageView): string {
  const first = page.events.length === 0 ? "—" : String(page.events[0]?.cursor);
  const last = page.events.length === 0 ? "—" : String(page.events[page.events.length - 1]?.cursor);
  return [
    `events=${page.events.length}`,
    `first_cursor=${first}`,
    `last_cursor=${last}`,
    `next_cursor=${page.next_cursor}`,
  ].join(" ");
}

/** Parse the two EventReplay inputs without ever guessing a default. */
function parseReplayInput(afterCursor: string, limit: string): { after: number; limit: number } | null {
  const after = Number(afterCursor.trim());
  const pageSize = Number(limit.trim());
  if (!Number.isInteger(after) || after < 0) return null;
  if (!Number.isInteger(pageSize) || pageSize < 1 || pageSize > 1000) return null;
  return { after, limit: pageSize };
}

/**
 * Real Daemon reads used to validate persisted `lastProjectId` /
 * `lastWorkItemId` after a refresh. Bounded pagination prevents an unbounded
 * scan; `project.list` is not registered yet, so project IDs are derived from
 * the registered `workItem.list` and `repository.list` responses.
 */
async function readDaemonContextSources(client: IpcClient): Promise<{
  projects: readonly DaemonProjectRef[];
  workItems: readonly DaemonWorkItemRef[];
}> {
  const workItems: DaemonWorkItemRef[] = [];
  let cursor: string | null = null;
  for (let page = 0; page < 10; page += 1) {
    const result = await client.listWorkItems({
      pageSize: 500,
      ...(cursor === null ? {} : { cursor }),
    });
    for (const item of result.items) {
      workItems.push({ id: item.work_item_id, project_id: item.project_id });
    }
    cursor = result.next_cursor;
    if (cursor === null || result.items.length === 0) break;
  }
  const repositories = await client.listRepositories();
  const projectIds = new Set<string>([
    ...workItems.map((item) => item.project_id),
    ...repositories.items.map((repo) => repo.project_id),
  ]);
  return {
    projects: [...projectIds].map((id) => ({ id })),
    workItems,
  };
}

export function App({ client }: AppProps): JSX.Element {
  const emptyHashOnMount =
    window.location.hash === "" || window.location.hash === "#/" || window.location.hash === "#";
  const route = useRoute();
  const [layout, setLayout] = useState<LayoutState>(() => loadLayout());
  const [context, setContext] = useState<ContextIds>(() => ({
    projectId: layout.lastProjectId,
    workItemId: layout.lastWorkItemId,
  }));
  const [startupLanding, setStartupLanding] = useState(emptyHashOnMount);
  const updateLayout = useCallback((patch: Partial<LayoutState>) => {
    setLayout((previous) => {
      const next: LayoutState = {
        ...previous,
        ...patch,
        siderWidth: clampSiderWidth(patch.siderWidth ?? previous.siderWidth),
        inspectorWidth: clampInspectorWidth(patch.inspectorWidth ?? previous.inspectorWidth),
      };
      saveLayout(next);
      return next;
    });
  }, []);
  // V3.2 prototype shell: the top-bar search filters the sidebar only. It
  // never mutates NAV_ITEMS (TC-001 freezes labels/order/count).
  const [navQuery, setNavQuery] = useState("");
  const [snapshot, dispatch] = useReducer(pageReducer, initialPageSnapshot);
  const [lastStatus, setLastStatus] = useState<SystemStatusView | null>(null);
  const [versionInfo, setVersionInfo] = useState<VersionInfoView | null>(null);
  const [rawResponse, setRawResponse] = useState("");
  const [shutdownResult, setShutdownResult] = useState<OperationResultView | null>(null);
  // One idempotency key per shutdown episode: a second click must reuse it so
  // the repeat is provably idempotent (PCR-003 risk R-7).
  const shutdownKey = useRef<string | null>(null);
  const restartKey = useRef<string | null>(null);
  const polling = useRef(false);

  // ---- DB diagnostics state (TASK-I1.1-016). Every value below is written
  // only from a real IPC response; the component never computes DB state.
  const [dbStatus, setDbStatus] = useState<DbStatusView | null>(null);
  const [dbStatusJson, setDbStatusJson] = useState("");
  const [dbError, setDbError] = useState<AppError | null>(null);
  // The raw mutation result and its projection are kept in their own state so
  // the automatic `db.getStatus` refresh can never overwrite them.
  const [dbResult, setDbResult] = useState("");
  const [dbLast, setDbLast] = useState<DbMutationView | null>(null);
  const [dbOutcome, setDbOutcome] = useState("");
  const [dbBusy, setDbBusy] = useState(false);
  const [dbReplay, setDbReplay] = useState(false);
  const [lastDbKey, setLastDbKey] = useState("");
  const [injectionArmed, setInjectionArmed] = useState(false);
  const dbKey = useRef<string | null>(null);

  // ---- Event store / outbox diagnostics state (TASK-I1.1-006). The page only
  // renders what a real `event.replay` / `system.getStatus` response returned.
  const [eventAfterCursor, setEventAfterCursor] = useState("0");
  const [eventLimit, setEventLimit] = useState(String(EVENT_PAGE_SERVER_LIMIT));
  const [eventPage, setEventPage] = useState<EventPageView | null>(null);
  const [eventError, setEventError] = useState<AppError | null>(null);
  const [eventResult, setEventResult] = useState("");
  const [eventOutcome, setEventOutcome] = useState("");
  const [eventBusy, setEventBusy] = useState(false);

  // ---- Discovery diagnostics state (TASK-I1.1-013). The outcome line reads
  // Running / Done / Error and is written only from a real `cli.scan` response.
  // The parsed scan result and the two list projections are held separately so
  // the tables survive a re-render and the raw JSON stays for the panel.
  const [scanOutcome, setScanOutcome] = useState("");
  const [scanResult, setScanResult] = useState("");
  const [scanError, setScanError] = useState<AppError | null>(null);
  const [scanBusy, setScanBusy] = useState(false);
  const [scanView, setScanView] = useState<CliScanResultView | null>(null);
  const [cliList, setCliList] = useState<CliListResultView | null>(null);
  const [cliListError, setCliListError] = useState<AppError | null>(null);
  const [cliListBusy, setCliListBusy] = useState(false);
  const [agentClients, setAgentClients] = useState<AgentClientListResultView | null>(null);
  const [agentClientsError, setAgentClientsError] = useState<AppError | null>(null);
  const [agentClientsBusy, setAgentClientsBusy] = useState(false);

  const isDesignSystem = route.state.path === DESIGN_SYSTEM_PATH;
  const isDiagnostics = route.state.path === DIAGNOSTICS_PATH;
  const isRuntime = route.state.path === RUNTIME_PATH;
  const isWork = route.state.path === "/work";
  const isOrg = route.state.path === "/org";
  const isWorkflow = route.state.path === "/workflow";
  const isQuality = route.state.path === "/quality";

  // ---- Startup discovery state. Owned by the shell (not the page) so one
  // scan per app start survives navigation and the result is on screen as
  // soon as the operator returns to 启动与资源.
  const [startupScan, dispatchStartupScan] = useReducer(
    startupScanReducer,
    initialStartupScanSnapshot,
  );
  const startupScanBusy = useRef(false);
  const startStartupScan = useCallback(
    async (mode: ScanMode) => {
      if (startupScanBusy.current) return;
      startupScanBusy.current = true;
      try {
        await runStartupScan(client, dispatchStartupScan, mode);
      } finally {
        startupScanBusy.current = false;
      }
    },
    [client],
  );
  useEffect(() => {
    void startStartupScan("incremental");
  }, [startStartupScan]);

  /** P00 landing: an empty hash enters #/runtime, then #/overview once the scan settles. */
  useEffect(() => {
    if (!startupLanding) return;
    if (startupScan.state === "initial" || startupScan.state === "loading") return;
    setStartupLanding(false);
    route.replace(OVERVIEW_PATH);
  }, [startupLanding, startupScan.state, route.replace]);

  /** Refresh restore: validate persisted and hash IDs against real Daemon data. */
  useEffect(() => {
    let cancelled = false;
    void (async () => {
      try {
        const sources = await readDaemonContextSources(client);
        if (cancelled) return;
        const validated = validateRouteContext(window.location.hash, layout, sources.projects, sources.workItems);
        if (validated.offline) return;
        updateLayout({
          lastProjectId: validated.projectId,
          lastWorkItemId: validated.workItemId,
        });
        setContext({ projectId: validated.projectId, workItemId: validated.workItemId });
        const tab = route.state.query.tab;
        const desired = contextToQuery(validated, tab);
        if (
          (desired.projectId ?? null) !== (route.state.query.projectId ?? null) ||
          (desired.workItemId ?? null) !== (route.state.query.workItemId ?? null)
        ) {
          route.replace(route.state.path, desired);
        }
      } catch {
        // S-OFFLINE: retain the last valid context without overwriting persisted IDs.
      }
    })();
    return () => {
      cancelled = true;
    };
    // Run once per refresh / client identity; hash navigation is handled below.
  }, [client]);

  /** Hash query is the single source of truth for context during navigation. */
  useEffect(() => {
    const projectId = route.state.query.projectId ?? null;
    const workItemId = route.state.query.workItemId ?? null;
    if (projectId === null && workItemId === null) return;
    if (projectId === null && workItemId !== null) return; // hierarchy guard
    setContext({ projectId, workItemId });
    if (projectId !== layout.lastProjectId || workItemId !== layout.lastWorkItemId) {
      updateLayout({ lastProjectId: projectId, lastWorkItemId: workItemId });
    }
  }, [route.state.query.projectId, route.state.query.workItemId]);

  /**
   * One key per logical DB operation. When `Reuse last key (replay)` is
   * checked the previous key is reused deliberately (that is what makes the
   * second call a server-side replay); otherwise the click is a new operation.
   */
  const nextDbKey = useCallback((): string => {
    if (dbReplay && dbKey.current !== null) {
      setLastDbKey(dbKey.current);
      return dbKey.current;
    }
    const key = newIdempotencyKey();
    dbKey.current = key;
    setLastDbKey(key);
    return key;
  }, [dbReplay]);

  const refreshStatus = useCallback(
    async (mode: StatusMode) => {
      const startedAtMs = performance.now();
      dispatch({ type: "STATUS_PENDING" });
      try {
        const status = await client.getStatus();
        await waitForLoadingWindow(startedAtMs);
        setLastStatus(status);
        setRawResponse(JSON.stringify(status, null, 2));
        if (mode === "empty") dispatch({ type: "SHOW_EMPTY", status });
        else if (mode === "offline") dispatch({ type: "SHOW_OFFLINE", status });
        else dispatch({ type: "STATUS_SUCCESS", status });
      } catch (reason: unknown) {
        await waitForLoadingWindow(startedAtMs);
        dispatch({ type: "SHOW_ERROR", error: toAppError(reason, newCorrelationId()) });
      }
    },
    [client],
  );

  /**
   * One real `system.getStatus` round trip, painted without a loading state.
   * Overlapping polls are dropped rather than queued.
   */
  const silentStatus = useCallback(async (): Promise<SystemStatusView | null> => {
    if (polling.current) return null;
    polling.current = true;
    try {
      const status = await client.getStatus();
      setLastStatus(status);
      setRawResponse(JSON.stringify(status, null, 2));
      dispatch({ type: "HEALTH_UPDATED", status });
      return status;
    } catch {
      // A failed poll must not fabricate a screen state: what the last real
      // response said stays on screen until a real answer replaces it.
      return null;
    } finally {
      polling.current = false;
    }
  }, [client]);

  const refreshDbStatus = useCallback(async () => {
    try {
      const status = await client.getDbStatus();
      setDbStatus(status);
      // The status snapshot has its own panel. It must not overwrite the raw
      // mutation result the operator is reading (M-2).
      setDbStatusJson(JSON.stringify(status, null, 2));
    } catch (reason: unknown) {
      // Do not clear a mutation error here: this refresh runs automatically
      // after every mutation and the operator must keep seeing the failure.
      setDbError(toAppError(reason, newCorrelationId()));
    }
  }, [client]);

  /**
   * Record one DB mutation. The success/error projection is built from the
   * response only; the status block is refreshed with a second real call.
   */
  const runDbMutation = useCallback(
    async (
      operation: () => Promise<void>,
    ): Promise<void> => {
      setDbBusy(true);
      try {
        await operation();
      } finally {
        setDbBusy(false);
        await refreshDbStatus();
      }
    },
    [refreshDbStatus],
  );

  const handleMigrate = useCallback(async () => {
    const key = nextDbKey();
    await runDbMutation(async () => {
      try {
        const result = await client.migrateDb("none", key);
        setDbResult(JSON.stringify(result, null, 2));
        setDbLast(migrateView(result));
        setDbOutcome(migrateOutcome(result));
        setDbError(null);
      } catch (reason: unknown) {
        const error = toAppError(reason, newCorrelationId());
        setDbError(error);
        setDbLast(null);
        setDbResult(JSON.stringify(error, null, 2));
        setDbOutcome(failureOutcome(error, "MAIN"));
      }
    });
  }, [client, nextDbKey, runDbMutation]);

  const handleBackup = useCallback(async () => {
    const key = nextDbKey();
    await runDbMutation(async () => {
      try {
        const result = await client.backupDb(key);
        setDbResult(JSON.stringify(result, null, 2));
        setDbLast(backupView(result));
        setDbOutcome(backupOutcome(result));
        setDbError(null);
      } catch (reason: unknown) {
        const error = toAppError(reason, newCorrelationId());
        setDbError(error);
        setDbLast(null);
        setDbResult(JSON.stringify(error, null, 2));
        setDbOutcome(failureOutcome(error));
      }
    });
  }, [client, nextDbKey, runDbMutation]);

  const handleRunInjectedMigrate = useCallback(async () => {
    const key = nextDbKey();
    await runDbMutation(async () => {
      try {
        const result = await client.migrateDb("broken_initial", key);
        setDbResult(JSON.stringify(result, null, 2));
        setDbLast(migrateView(result));
        setDbOutcome(migrateOutcome(result));
        setDbError(null);
        setInjectionArmed(false);
      } catch (reason: unknown) {
        const error = toAppError(reason, newCorrelationId());
        setDbError(error);
        setDbLast(null);
        setDbResult(JSON.stringify(error, null, 2));
        setDbOutcome(failureOutcome(error, "INJECTION_SCRATCH"));
        // The run consumed the arm even when it failed: leaving "Injection
        // Armed" on screen after the attempt is stale state (m-5).
        setInjectionArmed(false);
      }
    });
  }, [client, nextDbKey, runDbMutation]);

  const handleRestoreBackup = useCallback(
    async (backup: DbBackupInfoView) => {
      if (backup.schema_version === null) {
        const error: AppError = {
          code: "IPC_INVALID_ARGUMENT",
          message: "the selected backup has no schema version to bind",
          retryable: false,
          correlation_id: newCorrelationId(),
        };
        setDbError(error);
        setDbLast(null);
        setDbResult(JSON.stringify(error, null, 2));
        setDbOutcome(failureOutcome(error));
        return;
      }
      const key = nextDbKey();
      await runDbMutation(async () => {
        try {
          const result = await client.restoreDb({
            backupId: backup.backup_id,
            expectedVersion: backup.schema_version ?? "",
            idempotencyKey: key,
            confirm: true,
          });
          setDbResult(JSON.stringify(result, null, 2));
          setDbLast(restoreView(result));
          setDbOutcome(restoreOutcome(result));
          setDbError(null);
        } catch (reason: unknown) {
          const error = toAppError(reason, newCorrelationId());
          setDbError(error);
          setDbLast(null);
          setDbResult(JSON.stringify(error, null, 2));
          setDbOutcome(failureOutcome(error));
        }
      });
    },
    [client, nextDbKey, runDbMutation],
  );

  /**
   * `event.replay` (TASK-I1.1-006). The cursor input is parsed locally so an
   * out-of-contract value never reaches the transport; a real error keeps the
   * daemon's own code and correlation id. After a successful page the health
   * poll is refreshed so `event_cursor` / `last_append` / `outbox` on screen
   * belong to the same daemon that answered the replay.
   */
  const handleReplayEvents = useCallback(async () => {
    const params = parseReplayInput(eventAfterCursor, eventLimit);
    if (params === null) {
      const error: AppError = {
        code: "IPC_INVALID_ARGUMENT",
        message: "after_cursor must be an integer >= 0 and limit an integer in 1..=1000",
        retryable: false,
        correlation_id: newCorrelationId(),
      };
      setEventError(error);
      setEventPage(null);
      setEventResult(JSON.stringify(error, null, 2));
      setEventOutcome(failureOutcome(error));
      return;
    }
    setEventBusy(true);
    try {
      const page = await client.replayEvents({ afterCursor: params.after, limit: params.limit });
      setEventPage(page);
      setEventError(null);
      setEventResult(JSON.stringify(page, null, 2));
      setEventOutcome(replayOutcome(page));
      await silentStatus();
    } catch (reason: unknown) {
      const error = toAppError(reason, newCorrelationId());
      setEventError(error);
      setEventPage(null);
      setEventResult(JSON.stringify(error, null, 2));
      setEventOutcome(failureOutcome(error));
    } finally {
      setEventBusy(false);
    }
  }, [client, eventAfterCursor, eventLimit, silentStatus]);

  const handleArmInjection = useCallback(() => {
    // Arming is a deliberate local operator action: it sends no IPC at all, so
    // the audit log must show no db.migrate until "Run Injected Migrate".
    setInjectionArmed(true);
  }, []);

  /**
   * `cli.scan` (TASK-I1.1-013). One click is one scan with the mode and extra
   * roots chosen on the page and a fresh idempotency key; the outcome is
   * Running / Done / Error, the parsed result feeds the counters and provider
   * table, and the raw JSON is kept for the diagnostics panel.
   */
  const handleScanCli = useCallback(
    async (mode: ScanMode, includePaths: readonly string[]) => {
      setScanBusy(true);
      setScanOutcome("Running");
      try {
        const result = await client.scanCli({
          mode,
          idempotencyKey: newIdempotencyKey(),
          includePaths,
        });
        setScanView(result);
        setScanResult(JSON.stringify(result, null, 2));
        setScanError(null);
        setScanOutcome("Done");
      } catch (reason: unknown) {
        const error = toAppError(reason, newCorrelationId());
        setScanError(error);
        setScanResult(JSON.stringify(error, null, 2));
        setScanOutcome("Error");
      } finally {
        setScanBusy(false);
      }
    },
    [client],
  );

  /** `cli.list` refresh (TASK-I1.1-013): read-only, no filters. */
  const handleRefreshCliList = useCallback(async () => {
    setCliListBusy(true);
    try {
      const result = await client.listCli();
      setCliList(result);
      setCliListError(null);
    } catch (reason: unknown) {
      setCliListError(toAppError(reason, newCorrelationId()));
    } finally {
      setCliListBusy(false);
    }
  }, [client]);

  /** `agentClient.list` refresh (TASK-I1.1-013): read-only, include_missing opt-in. */
  const handleRefreshAgentClients = useCallback(
    async (includeMissing: boolean) => {
      setAgentClientsBusy(true);
      try {
        const result = await client.listAgentClients({ includeMissing });
        setAgentClients(result);
        setAgentClientsError(null);
      } catch (reason: unknown) {
        setAgentClientsError(toAppError(reason, newCorrelationId()));
      } finally {
        setAgentClientsBusy(false);
      }
    },
    [client],
  );

  useEffect(() => {
    void refreshStatus("success");
  }, [refreshStatus]);

  useEffect(() => {
    if (!isDiagnostics) return;
    // Fetch the real DB status as soon as the Diagnostics screen is visible.
    void refreshDbStatus();
    const timer = setInterval(() => {
      void silentStatus();
    }, HEALTH_POLL_INTERVAL_MS);
    return () => clearInterval(timer);
  }, [isDiagnostics, refreshDbStatus, silentStatus]);

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.altKey && event.key === "ArrowLeft") {
        event.preventDefault();
        route.back();
      } else if (event.altKey && event.key === "ArrowRight") {
        event.preventDefault();
        route.forward();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [route]);

  const fetchVersion = useCallback(async () => {
    try {
      const version = await client.getVersion();
      setVersionInfo(version);
      setRawResponse(JSON.stringify(version, null, 2));
    } catch (reason: unknown) {
      const error: AppError = toAppError(reason, newCorrelationId());
      dispatch({ type: "SHOW_ERROR", error });
    }
  }, [client]);

  const handleErrorProbe = useCallback(async () => {
    const startedAtMs = performance.now();
    dispatch({ type: "STATUS_PENDING" });
    try {
      const status = await client.getStatus();
      const error = await client.checkContractBoundary();
      await waitForLoadingWindow(startedAtMs);
      setLastStatus(status);
      setRawResponse(JSON.stringify(status, null, 2));
      dispatch({ type: "SHOW_ERROR", error });
    } catch (reason: unknown) {
      await waitForLoadingWindow(startedAtMs);
      dispatch({ type: "SHOW_ERROR", error: toAppError(reason, newCorrelationId()) });
    }
  }, [client]);

  const handleRetry = useCallback(async () => {
    await refreshStatus("success");
    await fetchVersion();
  }, [fetchVersion, refreshStatus]);

  const handleRefreshHealth = useCallback(async () => {
    await silentStatus();
  }, [silentStatus]);

  /**
   * Restart path, built only from the two contract commands:
   * `force_after_confirmation` clears the publication once nothing runs, and
   * the next `system.getStatus` therefore starts a fresh daemon instead of
   * attaching to a dead one.
   */
  const handleRestartDaemon = useCallback(async () => {
    if (restartKey.current === null) restartKey.current = newCorrelationId();
    try {
      await client.shutdown("force_after_confirmation", restartKey.current);
      const status = await silentStatus();
      if (status !== null && daemonIsRunning(status)) {
        restartKey.current = null;
        shutdownKey.current = null;
      }
    } catch (reason: unknown) {
      const error = toAppError(reason, newCorrelationId());
      setShutdownResult({ state: "ERROR", message: `${error.code}: ${error.message}` });
    }
  }, [client, silentStatus]);

  const handleShutdownDaemon = useCallback(async () => {
    if (shutdownKey.current === null) shutdownKey.current = newCorrelationId();
    try {
      const result = await client.shutdown("graceful", shutdownKey.current);
      setShutdownResult(result);
      await silentStatus();
    } catch (reason: unknown) {
      const error = toAppError(reason, newCorrelationId());
      setShutdownResult({ state: "ERROR", message: `${error.code}: ${error.message}` });
    }
  }, [client, silentStatus]);

  // ---- Shell projections. Pure presentation over real IPC-derived state:
  // the eight labels/three groups stay frozen, and every number below comes
  // from a real IPC-derived snapshot rather than prototype mock data.
  const navQueryTrimmed = navQuery.trim().toLowerCase();
  const navScanData = visibleStartupScanData(startupScan);
  const navCliAvailable = navScanData === null ? null : startupScanCounters(navScanData).available;
  const groupedMenuItems = NAV_GROUPS.map((group) => ({
    key: `group-${group}`,
    type: "group" as const,
    label: group,
    children: NAV_ITEMS.filter(
      (entry) =>
        entry.group === group &&
        (navQueryTrimmed.length === 0 || entry.label.toLowerCase().includes(navQueryTrimmed)),
    ).map((entry) => ({
      key: entry.path,
      label: (
        <span className="maestro-nav-item">
          {/* aria-hidden keeps the AX title exactly the plain label so the
              real-GUI harness's exact press() matches. WebKit includes CSS
              generated content in the accessible name, hence real hidden spans. */}
          <span className="maestro-nav-glyph" aria-hidden="true">
            {entry.glyph}
          </span>
          {entry.label}
          {entry.path === RUNTIME_PATH && navCliAvailable !== null ? (
            <span className="maestro-nav-count" aria-hidden="true">
              {navCliAvailable}
            </span>
          ) : null}
        </span>
      ),
    })),
  })).filter((group) => group.children.length > 0);
  const breadcrumbLabel = labelForPath(route.state.path);
  const daemonConnected = lastStatus !== null && daemonIsRunning(lastStatus);
  const cliAvailable = navCliAvailable;

  const sidebar = (
    <>
      <div className="maestro-brand">
        <img className="maestro-brand-mark" src="/maestro-mark.png" alt="" aria-hidden="true" />
        <span>Maestro</span>
      </div>
      <Menu
        mode="inline"
        className="maestro-nav"
        selectedKeys={[route.state.path]}
        items={groupedMenuItems}
        onClick={({ key }) => route.navigate(key)}
      />
      <div className="maestro-sider-bottom">
        <Button type="text" block className="maestro-diagnostics-link" onClick={() => route.navigate(DIAGNOSTICS_PATH)}>
          Dev / Diagnostics
        </Button>
        <div className="maestro-daemon-status">
          <span className={daemonConnected ? "maestro-daemon-dot online" : "maestro-daemon-dot"} />
          {daemonConnected ? "Maestro Daemon · 已连接" : "Maestro Daemon · 未连接"}
          <br />
          <span className="maestro-daemon-sub">
            {cliAvailable === null ? "本机工作空间" : `本机资源池 · ${cliAvailable} 个可用 CLI`}
          </span>
        </div>
      </div>
    </>
  );

  const topbar = (
    <div className="maestro-topbar">
      <Breadcrumb
        items={[{ title: "Maestro" }, { title: breadcrumbLabel }]}
        className="maestro-crumb"
      />
      <div className="maestro-top-actions">
        <Button
          type="text"
          aria-label={layout.siderCollapsed ? "展开导航栏" : "折叠导航栏"}
          onClick={() => updateLayout({ siderCollapsed: !layout.siderCollapsed })}
        >
          {layout.siderCollapsed ? "▸" : "◂"}
        </Button>
        <Input
          className="maestro-search"
          aria-label="搜索导航"
          placeholder="搜索需求、团队、工作流、员工…"
          allowClear
          value={navQuery}
          onChange={(event) => setNavQuery(event.target.value)}
        />
        <Button className="maestro-refresh" onClick={() => void refreshStatus("none")}>
          ↻ 刷新
        </Button>
        {startupLanding ? (
          <Button
            onClick={() => {
              setStartupLanding(false);
              route.replace(OVERVIEW_PATH);
            }}
          >
            跳过扫描
          </Button>
        ) : null}
        <Button
          type={layout.inspectorOpen ? "primary" : "default"}
          aria-label="切换详情面板"
          onClick={() => updateLayout({ inspectorOpen: !layout.inspectorOpen })}
        >
          详情面板
        </Button>
      </div>
    </div>
  );

  const inspector = (
    <div className="maestro-inspector-panel">
      <div className="maestro-inspector-head">详情面板</div>
      <div className="maestro-inspector-body">
        <div>页面：{labelForPath(route.state.path)}</div>
        <div>项目：{context.projectId ?? "—"}</div>
        <div>工作项：{context.workItemId ?? "—"}</div>
        <div>视图：{route.state.query.tab ?? "—"}</div>
        <div>Daemon：{daemonConnected ? "已连接" : "未连接"}</div>
      </div>
    </div>
  );

  const workbenchPage = (
    <WorkbenchPage
      path={route.state.path}
      snapshot={snapshot}
      lastStatus={lastStatus}
      onRetry={() => void handleRetry()}
    />
  );

  const page = isDesignSystem ? (
    <DesignSystemPage />
  ) : isDiagnostics ? (
    <DiagnosticsPage
      snapshot={snapshot}
      lastStatus={lastStatus}
      versionInfo={versionInfo}
      rawResponse={rawResponse}
      shutdownResult={shutdownResult}
      dbStatus={dbStatus}
      dbStatusJson={dbStatusJson}
      dbError={dbError}
      dbResult={dbResult}
      dbLast={dbLast}
      dbOutcome={dbOutcome}
      dbBusy={dbBusy}
      dbReplay={dbReplay}
      lastDbKey={lastDbKey}
      injectionArmed={injectionArmed}
      onDbReplayChange={setDbReplay}
      onRefreshDb={() => void refreshDbStatus()}
      onMigrate={() => void handleMigrate()}
      onBackup={() => void handleBackup()}
      onRestoreBackup={(backup) => void handleRestoreBackup(backup)}
      eventAfterCursor={eventAfterCursor}
      eventLimit={eventLimit}
      eventPage={eventPage}
      eventError={eventError}
      eventResult={eventResult}
      eventOutcome={eventOutcome}
      eventBusy={eventBusy}
      onEventAfterCursorChange={setEventAfterCursor}
      onEventLimitChange={setEventLimit}
      onReplayEvents={() => void handleReplayEvents()}
      scanOutcome={scanOutcome}
      scanResult={scanResult}
      scanError={scanError}
      scanBusy={scanBusy}
      scanView={scanView}
      cliList={cliList}
      cliListError={cliListError}
      cliListBusy={cliListBusy}
      agentClients={agentClients}
      agentClientsError={agentClientsError}
      agentClientsBusy={agentClientsBusy}
      onScanCli={(mode, includePaths) => void handleScanCli(mode, includePaths)}
      onRefreshCliList={() => void handleRefreshCliList()}
      onRefreshAgentClients={(includeMissing) => void handleRefreshAgentClients(includeMissing)}
      onArmInjection={handleArmInjection}
      onRunInjectedMigrate={() => void handleRunInjectedMigrate()}
      onShowLoading={() => void refreshStatus("none")}
      onShowEmpty={() => void refreshStatus("empty")}
      onShowError={() => void handleErrorProbe()}
      onShowOffline={() => void refreshStatus("offline")}
      onRetry={() => void handleRetry()}
      onInvokeVersion={() => void fetchVersion()}
      onInvokeStatus={() => void refreshStatus("none")}
      onOpenDesignSystem={() => route.navigate(DESIGN_SYSTEM_PATH)}
      onRefreshHealth={() => void handleRefreshHealth()}
      onRestartDaemon={() => void handleRestartDaemon()}
      onShutdownDaemon={() => void handleShutdownDaemon()}
    />
  ) : isRuntime ? (
    <StartupCliPage
      snapshot={startupScan}
      onRescan={(mode) => void startStartupScan(mode)}
      client={client}
    />
  ) : isWork ? (
    route.state.query.tab === "board" ? (
      <IterationPlanPage client={client} />
    ) : route.state.query.tab === "artifacts" ? (
      <ArtifactsEventsPage client={client} />
    ) : (
      <LaunchWorkspacePage client={client} />
    )
  ) : isOrg ? (
    // The role library is the default view of AI 组织 as well as tab=roles;
    // other org sub-tabs stay on the container placeholder.
    route.state.query.tab === undefined || route.state.query.tab === "roles" ? (
      <RoleLibraryPage client={client} />
    ) : (
      workbenchPage
    )
  ) : isWorkflow ? (
    <WorkflowLibraryPage client={client} />
  ) : isQuality ? (
    <DefectsReworkPage client={client} />
  ) : (
    workbenchPage
  );

  return (
    <MaestroProvider>
      <MultiPanelShell
        layout={layout}
        onLayoutChange={updateLayout}
        sidebar={sidebar}
        topbar={topbar}
        inspector={inspector}
      >
        {page}
      </MultiPanelShell>
    </MaestroProvider>
  );
}
