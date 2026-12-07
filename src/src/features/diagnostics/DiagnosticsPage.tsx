import type { JSX } from "react";
import { Button, Typography } from "@maestro/ui";

import type { PageSnapshot } from "./state-machine.js";
import type { BuildIdentityView, SystemStatusView, VersionInfoView } from "../../shared/api/ipc.js";
import { StatusPanel } from "../workbench/StatusPanel.js";

export interface DiagnosticsPageProps {
  readonly snapshot: PageSnapshot;
  readonly lastStatus: SystemStatusView | null;
  readonly versionInfo: VersionInfoView | null;
  readonly rawResponse: string;
  readonly onShowLoading: () => void;
  readonly onShowEmpty: () => void;
  readonly onShowError: () => void;
  readonly onShowOffline: () => void;
  readonly onRetry: () => void;
  readonly onInvokeVersion: () => void;
  readonly onInvokeStatus: () => void;
  readonly onOpenDesignSystem: () => void;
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

export function DiagnosticsPage({
  snapshot,
  lastStatus,
  versionInfo,
  rawResponse,
  onShowLoading,
  onShowEmpty,
  onShowError,
  onShowOffline,
  onRetry,
  onInvokeVersion,
  onInvokeStatus,
  onOpenDesignSystem,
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
