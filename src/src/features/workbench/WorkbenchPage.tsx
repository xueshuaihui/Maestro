import type { JSX } from "react";
import { Typography } from "@maestro/ui";

import { labelForPath } from "../navigation/navigation.js";
import type { PageSnapshot } from "../diagnostics/state-machine.js";
import type { SystemStatusView } from "../../shared/api/ipc.js";
import { StatusPanel } from "./StatusPanel.js";

export interface WorkbenchPageProps {
  readonly path: string;
  readonly snapshot: PageSnapshot;
  readonly lastStatus: SystemStatusView | null;
  readonly onRetry: () => void;
}

export function WorkbenchPage({
  path,
  snapshot,
  lastStatus,
  onRetry,
}: WorkbenchPageProps): JSX.Element {
  const label = labelForPath(path);

  if (path === "/run-queue") {
    return (
      <section aria-label="运行队列">
        <Typography.Title level={4}>{label}</Typography.Title>
        <p>NO_RUN_DATA</p>
        <p>{lastStatus === null ? "active_runs=pending" : `active_runs=${lastStatus.active_runs}`}</p>
      </section>
    );
  }

  return (
    <section aria-label={label}>
      <Typography.Title level={4}>{label}</Typography.Title>
      <StatusPanel snapshot={snapshot} onRetry={onRetry} />
    </section>
  );
}
