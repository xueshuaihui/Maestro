import type { JSX } from "react";
import { Alert, Button, Empty, Skeleton, StatusTag } from "@maestro/ui";

import type { PageSnapshot } from "../diagnostics/state-machine.js";

export interface StatusPanelProps {
  readonly snapshot: PageSnapshot;
  readonly onRetry: () => void;
  /**
   * Label for the `ready` badge. The shell's diagnostics view keeps the literal
   * "Ready" that TASK-I1.1-002 froze; the design-system gallery passes a shorter
   * word so the badge stays legible next to a skeleton.
   */
  readonly readyLabel?: string;
}

export function StatusPanel({ snapshot, onRetry, readyLabel }: StatusPanelProps): JSX.Element {
  switch (snapshot.state) {
    case "initial":
    case "loading":
      return (
        <div className="maestro-status" role="status" aria-live="polite">
          <Skeleton active paragraph={{ rows: 2 }} />
          <span>Loading…</span>
        </div>
      );
    case "ready":
      return (
        <div className="maestro-status" role="status">
          <StatusTag tone="success" label={readyLabel ?? "Ready"} />
          <span>active_runs={snapshot.activeRuns}</span>
        </div>
      );
    case "empty":
      return (
        <div className="maestro-status" role="status">
          <Empty description="No data" />
          <span>No data · count 0</span>
        </div>
      );
    case "error":
      return (
        <div className="maestro-status">
          <Alert
            type="error"
            showIcon
            title="Error"
            description={
              <dl>
                <dt>code</dt>
                <dd>{snapshot.error.code}</dd>
                <dt>message</dt>
                <dd>{snapshot.error.message}</dd>
                <dt>retryable</dt>
                <dd>{String(snapshot.error.retryable)}</dd>
                <dt>correlation_id</dt>
                <dd>{snapshot.error.correlation_id}</dd>
              </dl>
            }
          />
          <Button onClick={onRetry}>Retry</Button>
        </div>
      );
    case "offline":
      return (
        <div className="maestro-status">
          <Alert
            type="warning"
            showIcon
            title="Offline / Daemon Disconnected"
            description={`daemon_state=${snapshot.status.daemon_state}`}
          />
          <Button onClick={onRetry}>Retry</Button>
        </div>
      );
  }
}
