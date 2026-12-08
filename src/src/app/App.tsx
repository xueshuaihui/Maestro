import { useCallback, useEffect, useReducer, useRef, useState } from "react";
import type { JSX } from "react";
import { Button, Layout, MaestroProvider, Menu, Typography } from "@maestro/ui";

import {
  DESIGN_SYSTEM_PATH,
  DIAGNOSTICS_PATH,
  NAV_ITEMS,
} from "../features/navigation/navigation.js";
import { useRoute } from "../features/navigation/useRoute.js";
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
import {
  newCorrelationId,
  toAppError,
  type AppError,
  type IpcClient,
  type OperationResultView,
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

export function App({ client }: AppProps): JSX.Element {
  const route = useRoute();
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

  const isDesignSystem = route.state.path === DESIGN_SYSTEM_PATH;
  const isDiagnostics = route.state.path === DIAGNOSTICS_PATH;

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

  useEffect(() => {
    void refreshStatus("success");
  }, [refreshStatus]);

  useEffect(() => {
    if (!isDiagnostics) return;
    const timer = setInterval(() => {
      void silentStatus();
    }, HEALTH_POLL_INTERVAL_MS);
    return () => clearInterval(timer);
  }, [isDiagnostics, silentStatus]);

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

  return (
    <MaestroProvider>
      <Layout className="maestro-shell" style={{ minHeight: "100vh" }}>
        <Layout.Sider width={240} theme="light">
          <div className="maestro-brand">Maestro</div>
          <Menu
            mode="inline"
            selectedKeys={[route.state.path]}
            items={NAV_ITEMS.map((entry) => ({ key: entry.path, label: entry.label }))}
            onClick={({ key }) => route.navigate(key)}
          />
          <Button type="text" block onClick={() => route.navigate(DIAGNOSTICS_PATH)}>
            Dev / Diagnostics
          </Button>
        </Layout.Sider>
        <Layout>
          <Layout.Header style={{ background: "#ffffff", borderBottom: "1px solid #e3e8ef" }}>
            <Typography.Text strong>Maestro Desktop Client</Typography.Text>
          </Layout.Header>
          <Layout.Content className="maestro-content">
            {isDesignSystem ? (
              <DesignSystemPage />
            ) : isDiagnostics ? (
              <DiagnosticsPage
                snapshot={snapshot}
                lastStatus={lastStatus}
                versionInfo={versionInfo}
                rawResponse={rawResponse}
                shutdownResult={shutdownResult}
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
            ) : (
              <WorkbenchPage
                path={route.state.path}
                snapshot={snapshot}
                lastStatus={lastStatus}
                onRetry={() => void handleRetry()}
              />
            )}
          </Layout.Content>
        </Layout>
      </Layout>
    </MaestroProvider>
  );
}
