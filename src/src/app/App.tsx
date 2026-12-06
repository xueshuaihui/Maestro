import { useCallback, useEffect, useReducer, useState } from "react";
import type { JSX } from "react";
import { Button, ConfigProvider, Layout, Menu, Typography } from "antd";

import { maestroThemeToken } from "../theme/maestro-tokens.js";
import { DIAGNOSTICS_PATH, NAV_ITEMS } from "../features/navigation/navigation.js";
import { useRoute } from "../features/navigation/useRoute.js";
import {
  initialPageSnapshot,
  pageReducer,
  type SystemStatusView,
} from "../features/diagnostics/state-machine.js";
import { DiagnosticsPage } from "../features/diagnostics/DiagnosticsPage.js";
import { WorkbenchPage } from "../features/workbench/WorkbenchPage.js";
import {
  toAppError,
  type AppError,
  type IpcClient,
  type VersionInfoView,
} from "../shared/api/ipc.js";

export interface AppProps {
  readonly client: IpcClient;
}

type StatusMode = "success" | "empty" | "offline" | "none";

export function App({ client }: AppProps): JSX.Element {
  const route = useRoute();
  const [snapshot, dispatch] = useReducer(pageReducer, initialPageSnapshot);
  const [lastStatus, setLastStatus] = useState<SystemStatusView | null>(null);
  const [versionInfo, setVersionInfo] = useState<VersionInfoView | null>(null);
  const [rawResponse, setRawResponse] = useState("");

  const refreshStatus = useCallback(
    async (mode: StatusMode) => {
      dispatch({ type: "STATUS_PENDING" });
      try {
        const status = await client.getStatus();
        setLastStatus(status);
        setRawResponse(JSON.stringify(status, null, 2));
        if (mode === "empty") dispatch({ type: "SHOW_EMPTY", status });
        else if (mode === "offline") dispatch({ type: "SHOW_OFFLINE", status });
        else dispatch({ type: "STATUS_SUCCESS", status });
      } catch (reason: unknown) {
        dispatch({ type: "SHOW_ERROR", error: toAppError(reason, "BOOT-PENDING") });
      }
    },
    [client],
  );

  useEffect(() => {
    void refreshStatus("success");
  }, [refreshStatus]);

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
      const error: AppError = toAppError(reason, "VERSION-PENDING");
      dispatch({ type: "SHOW_ERROR", error });
    }
  }, [client]);

  const handleErrorProbe = useCallback(async () => {
    dispatch({ type: "STATUS_PENDING" });
    try {
      const status = await client.getStatus();
      setLastStatus(status);
      setRawResponse(JSON.stringify(status, null, 2));
      const error = await client.checkContractBoundary(status.correlation_id);
      dispatch({ type: "SHOW_ERROR", error });
    } catch (reason: unknown) {
      dispatch({ type: "SHOW_ERROR", error: toAppError(reason, "PROBE-PENDING") });
    }
  }, [client]);

  const handleRetry = useCallback(async () => {
    await refreshStatus("success");
    await fetchVersion();
  }, [fetchVersion, refreshStatus]);

  const isDiagnostics = route.state.path === DIAGNOSTICS_PATH;

  return (
    <ConfigProvider theme={{ token: maestroThemeToken }}>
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
            {isDiagnostics ? (
              <DiagnosticsPage
                snapshot={snapshot}
                lastStatus={lastStatus}
                versionInfo={versionInfo}
                rawResponse={rawResponse}
                onShowLoading={() => void refreshStatus("none")}
                onShowEmpty={() => void refreshStatus("empty")}
                onShowError={() => void handleErrorProbe()}
                onShowOffline={() => void refreshStatus("offline")}
                onRetry={() => void handleRetry()}
                onInvokeVersion={() => void fetchVersion()}
                onInvokeStatus={() => void refreshStatus("none")}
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
    </ConfigProvider>
  );
}
