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
  onRetry,
}: WorkbenchPageProps): JSX.Element {
  const label = labelForPath(path);

  return (
    <section aria-label={label}>
      <Typography.Title level={4}>{label}</Typography.Title>
      <StatusPanel snapshot={snapshot} onRetry={onRetry} />
    </section>
  );
}
