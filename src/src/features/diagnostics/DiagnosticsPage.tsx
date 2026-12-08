import type { JSX } from "react";
import { Button, Typography } from "@maestro/ui";

import type { PageSnapshot } from "./state-machine.js";
import { daemonIsRunning } from "./state-machine.js";
import type {
  BuildIdentityView,
  OperationResultView,
  SystemStatusView,
  VersionInfoView,
} from "../../shared/api/ipc.js";
import { StatusPanel } from "../workbench/StatusPanel.js";

export interface DiagnosticsPageProps {
  readonly snapshot: PageSnapshot;
  readonly lastStatus: SystemStatusView | null;
  readonly versionInfo: VersionInfoView | null;
  readonly rawResponse: string;
  readonly shutdownResult: OperationResultView | null;
  readonly onShowLoading: () => void;
  readonly onShowEmpty: () => void;
  readonly onShowError: () => void;
  readonly onShowOffline: () => void;
  readonly onRetry: () => void;
  readonly onInvokeVersion: () => void;
  readonly onInvokeStatus: () => void;
  readonly onOpenDesignSystem: () => void;
  readonly onRefreshHealth: () => void;
  readonly onRestartDaemon: () => void;
  readonly onShutdownDaemon: () => void;
}

function BuildField({ label, value }: { readonly label: string; readonly value: string }): JSX.Element {
  return (
    <>
      <dt>{label}</dt>
      <dd>{value}</dd>
    </>
  );
}

function buildIdentity(status: SystemStatusView | null): BuildIdentityView | null {
  return status?.build ?? null;
}

function text(value: string | number | undefined): string {
  return value === undefined ? "—" : String(value);
}

/**
 * Daemon health is stated three ways — word, icon and colour — so it never
 * depends on colour alone. The word is the accessible name of the icon.
 */
function HealthState({ status }: { readonly status: SystemStatusView | null }): JSX.Element {
  if (status === null) {
    return <p role="status">Health pending</p>;
  }
  const running = daemonIsRunning(status);
  const stopped = status.daemon_state === "STOPPED";
  const icon = running ? "●" : stopped ? "■" : "▲";
  const word = running ? "running" : stopped ? "stopped" : "disconnected";
  return (
    <p className="maestro-health" role="status" aria-live="polite">
      <span aria-hidden="true">{icon}</span>{" "}
      <strong>{status.daemon_state}</strong>{" "}
      <span>({word})</span>
      {status.reason === undefined ? null : <span> — reason: {status.reason}</span>}
    </p>
  );
}

export function DiagnosticsPage({
  snapshot,
  lastStatus,
  versionInfo,
  rawResponse,
  shutdownResult,
  onShowLoading,
  onShowEmpty,
  onShowError,
  onShowOffline,
  onRetry,
  onInvokeVersion,
  onInvokeStatus,
  onOpenDesignSystem,
  onRefreshHealth,
  onRestartDaemon,
  onShutdownDaemon,
}: DiagnosticsPageProps): JSX.Element {
  const build = buildIdentity(lastStatus);

  return (
    <section>
      <Typography.Title level={4}>Dev / Diagnostics</Typography.Title>

      <section aria-label="State Matrix">
        <Typography.Title level={5}>State Matrix</Typography.Title>
        <div className="maestro-actions">
          <Button onClick={onShowLoading}>Show Loading</Button>
          <Button onClick={onShowEmpty}>Show Empty</Button>
          <Button onClick={onShowError}>Show Error</Button>
          <Button onClick={onShowOffline}>Show Offline</Button>
          <Button type="primary" onClick={onOpenDesignSystem}>
            Open Design System
          </Button>
        </div>
        <StatusPanel snapshot={snapshot} onRetry={onRetry} />
      </section>

      <section aria-label="Daemon Health" style={{ marginTop: 32 }}>
        <Typography.Title level={5}>Daemon Health</Typography.Title>
        <HealthState status={lastStatus} />
        <dl className="maestro-kv">
          <BuildField label="Instance ID" value={text(lastStatus?.instance_id)} />
          <BuildField label="PID" value={text(lastStatus?.pid)} />
          <BuildField label="Parent PID" value={text(lastStatus?.parent_pid)} />
          <BuildField label="State" value={text(lastStatus?.daemon_state)} />
          <BuildField label="Reason" value={text(lastStatus?.reason)} />
          <BuildField label="Heartbeat Seq" value={text(lastStatus?.heartbeat_seq)} />
          <BuildField label="Heartbeat At" value={text(lastStatus?.heartbeat_at)} />
          <BuildField label="Started At" value={text(lastStatus?.started_at)} />
          <BuildField label="Uptime (ms)" value={text(lastStatus?.uptime_ms)} />
          <BuildField label="Correlation ID" value={text(lastStatus?.correlation_id)} />
          <BuildField label="Shutdown Result" value={text(shutdownResult?.state)} />
          <BuildField label="Shutdown Message" value={text(shutdownResult?.message)} />
          <BuildField
            label="Shutdown Correlation ID"
            value={text(shutdownResult?.correlation_id)}
          />
        </dl>
        <div className="maestro-actions">
          <Button onClick={onRefreshHealth}>Refresh Health</Button>
          <Button onClick={onRestartDaemon}>Start / Reconnect Daemon</Button>
          <Button danger onClick={onShutdownDaemon}>
            Shutdown Daemon
          </Button>
        </div>
      </section>

      <section aria-label="Build & Runtime" style={{ marginTop: 32 }}>
        <Typography.Title level={5}>Build &amp; Runtime</Typography.Title>
        {build === null ? (
          <p role="status">Loading…</p>
        ) : (
          <dl className="maestro-kv">
            <BuildField label="App" value={build.app} />
            <BuildField label="Version" value={build.version} />
            <BuildField label="Build Channel" value={build.build_channel} />
            <BuildField label="Commit" value={build.commit} />
            <BuildField label="Build ID" value={build.build_id} />
            <BuildField label="Contract Version" value={build.contract_version} />
            <BuildField label="Data Source" value={build.data_source} />
            <BuildField label="Mock Mode" value={build.mock_mode} />
            <BuildField label="Product Version" value={versionInfo?.product_version ?? "pending"} />
            <BuildField label="Version Contract" value={versionInfo?.contract_version ?? "pending"} />
          </dl>
        )}
        <div className="maestro-actions">
          <Button onClick={onInvokeVersion}>Invoke system.getVersion</Button>
          <Button onClick={onInvokeStatus}>Invoke system.getStatus</Button>
        </div>
        <pre className="maestro-raw" aria-label="Last IPC response">
          {rawResponse}
        </pre>
      </section>
    </section>
  );
}
