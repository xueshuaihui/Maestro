import type { ReactElement } from "react";

import { formatBuildBadge, type BuildInfo } from "../lib/buildInfo";
import type { DaemonStatus } from "../lib/host";

export function BuildBadge({ info }: { info: BuildInfo | null }): ReactElement {
  if (info === null) return <span className="badge badge-muted">Build: resolving…</span>;
  return (
    <span className="badge" title={info.git_sha}>
      {formatBuildBadge(info)}
    </span>
  );
}

export function DaemonPill({ status }: { status: DaemonStatus | null }): ReactElement {
  if (status === null) return <span className="pill pill-unknown">Daemon: UNKNOWN</span>;
  const cls =
    status.state === "RUNNING" ? "pill pill-ok" : status.state === "STOPPED" ? "pill pill-bad" : "pill pill-unknown";
  const pid = status.pid === null ? "pid=—" : `pid=${status.pid}`;
  return (
    <span className={cls} title={status.reason}>
      Daemon: {status.state} · {pid}
    </span>
  );
}

export function StatusBar({
  build,
  daemon,
  bundleId,
}: {
  build: BuildInfo | null;
  daemon: DaemonStatus | null;
  bundleId: string | null;
}): ReactElement {
  return (
    <header className="statusbar">
      <div className="statusbar-left">
        <strong className="statusbar-title">Maestro Spike Harness — TASK-I0.1-001</strong>
        <BuildBadge info={build} />
      </div>
      <div className="statusbar-right">
        <span className="badge badge-muted" title="CFBundleIdentifier">
          {bundleId ?? "bundle id resolving…"}
        </span>
        <DaemonPill status={daemon} />
      </div>
    </header>
  );
}
