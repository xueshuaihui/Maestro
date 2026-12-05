import { useCallback, useEffect, useState } from "react";
import type { ReactElement } from "react";

import type { DaemonStatus, HostBridge } from "../lib/host";

export interface DiagnosticsPageProps {
  host: HostBridge;
  status: DaemonStatus | null;
  onStatus: (status: DaemonStatus) => void;
  onError: (message: string | null) => void;
  activeTask: boolean;
  onActiveTask: (value: boolean) => void;
}

function errorText(cause: unknown): string {
  return cause instanceof Error ? cause.message : String(cause);
}

export function DiagnosticsPage({
  host,
  status,
  onStatus,
  onError,
  activeTask,
  onActiveTask,
}: DiagnosticsPageProps): ReactElement {
  const [busy, setBusy] = useState<"start" | "stop" | "refresh" | null>(null);

  const refresh = useCallback(async () => {
    try {
      const next = await host.daemonStatus();
      onStatus(next);
      onError(null);
    } catch (cause) {
      onError(`daemon_status failed: ${errorText(cause)}`);
    }
  }, [host, onStatus, onError]);

  useEffect(() => {
    void refresh();
    const timer = window.setInterval(() => {
      void refresh();
    }, 2_000);
    return () => window.clearInterval(timer);
  }, [refresh]);

  const start = useCallback(async () => {
    setBusy("start");
    try {
      const next = await host.startDaemon();
      onStatus(next);
      onError(null);
    } catch (cause) {
      onError(`start_daemon failed: ${errorText(cause)}`);
    } finally {
      setBusy(null);
    }
  }, [host, onStatus, onError]);

  const stop = useCallback(async () => {
    setBusy("stop");
    try {
      const next = await host.stopDaemon();
      onStatus(next);
      onError(null);
    } catch (cause) {
      onError(`stop_daemon failed: ${errorText(cause)}`);
    } finally {
      setBusy(null);
    }
  }, [host, onStatus, onError]);

  const pill =
    status === null
      ? "pill pill-unknown"
      : status.state === "RUNNING"
        ? "pill pill-ok"
        : status.state === "STOPPED"
          ? "pill pill-bad"
          : "pill pill-unknown";

  return (
    <section className="page">
      <h1>Diagnostics</h1>

      <div className="card">
        <h2>Daemon</h2>
        <div className="row" style={{ marginBottom: 12 }}>
          <span className={pill}>{status === null ? "UNKNOWN" : status.state}</span>
          <button type="button" className="btn btn-primary" onClick={() => void start()} disabled={busy !== null}>
            Start Daemon
          </button>
          <button type="button" className="btn btn-danger" onClick={() => void stop()} disabled={busy !== null}>
            Kill Daemon
          </button>
          <button
            type="button"
            className="btn"
            onClick={() => {
              setBusy("refresh");
              void refresh().finally(() => setBusy(null));
            }}
            disabled={busy !== null}
          >
            Refresh
          </button>
        </div>
        <dl className="kv">
          <dt>state</dt>
          <dd>{status?.state ?? "—"}</dd>
          <dt>pid</dt>
          <dd>{status?.pid ?? "—"}</dd>
          <dt>started_at_utc</dt>
          <dd>{status?.started_at_utc ?? "—"}</dd>
          <dt>last heartbeat</dt>
          <dd>{status?.last_heartbeat_utc ?? "—"}</dd>
          <dt>heartbeat age</dt>
          <dd>{status?.heartbeat_age_ms === null || status === null ? "—" : `${status.heartbeat_age_ms} ms`}</dd>
          <dt>reason</dt>
          <dd>{status?.reason ?? "—"}</dd>
          <dt>heartbeat.json</dt>
          <dd>{status?.heartbeat_path ?? "—"}</dd>
          <dt>harness.log</dt>
          <dd>{status?.log_path ?? "—"}</dd>
        </dl>
      </div>

      <div className="card">
        <h2>Active task protection</h2>
        <label className="toggle">
          <input type="checkbox" checked={activeTask} onChange={(event) => onActiveTask(event.target.checked)} />
          <span>Active task (simulate)</span>
        </label>
        <p className="muted small" style={{ marginTop: 8 }}>
          When this is ON, Quit from the tray or Cmd+Q opens the three-button confirmation instead of exiting
          directly. The switch only exercises the protection path; it does not start real work.
        </p>
      </div>
    </section>
  );
}
