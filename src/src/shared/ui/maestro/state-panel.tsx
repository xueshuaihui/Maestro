import type { JSX, ReactNode } from "react";

import { Alert, Button, Empty, Skeleton, Space } from "../antd/index.js";
import { StatusTag } from "./status-tag.js";

/** The five states docs/24 §6 requires every list/detail surface to cover. */
export type PanelState = "loading" | "ready" | "empty" | "error" | "disabled" | "conflict";

export interface PanelErrorDetail {
  readonly code: string;
  readonly message: string;
  readonly retryable: boolean;
  readonly correlation_id: string;
}

export interface PanelConflictDetail {
  readonly entity: string;
  readonly expected_version: string;
  readonly actual_version: string;
}

export interface StatePanelProps {
  readonly state: PanelState;
  readonly error?: PanelErrorDetail;
  readonly conflict?: PanelConflictDetail;
  readonly disabledReason?: string;
  readonly emptyLabel?: string;
  /**
   * Items the caller is actually showing. Omitted means "the caller has no count
   * to report", which is different from a hard-coded zero, so the count line is
   * only rendered when a real number arrives.
   */
  readonly emptyCount?: number;
  readonly onRetry?: () => void;
  readonly onReload?: () => void;
  readonly children?: ReactNode;
}

/**
 * One container for every page state, so a feature cannot invent its own
 * "roughly empty" or "sort of broken" rendering.
 *
 * Error and conflict are fail-closed: when the state says `error` but no error
 * payload arrived, the panel still renders a failure with a synthetic
 * `PANEL_STATE_INCOMPLETE` code instead of quietly showing success.
 */
export function StatePanel({
  state,
  error,
  conflict,
  disabledReason,
  emptyLabel,
  emptyCount,
  onRetry,
  onReload,
  children,
}: StatePanelProps): JSX.Element {
  switch (state) {
    case "loading":
      return (
        <div className="maestro-status" role="status" aria-live="polite" data-panel-state="loading">
          <Skeleton active paragraph={{ rows: 2 }} />
          <span>Loading…</span>
        </div>
      );

    case "ready":
      return <div data-panel-state="ready">{children}</div>;

    case "empty":
      return (
        <div className="maestro-status" role="status" data-panel-state="empty">
          <Empty description={emptyLabel ?? "No data"} />
          {emptyCount === undefined ? null : (
            <span data-empty-count={emptyCount}>count {emptyCount}</span>
          )}
        </div>
      );

    case "error": {
      const detail: PanelErrorDetail = error ?? {
        code: "PANEL_STATE_INCOMPLETE",
        message: "error state rendered without an error payload",
        retryable: false,
        correlation_id: "n/a",
      };
      return (
        <div className="maestro-status" data-panel-state="error">
          <Alert
            type="error"
            showIcon
            title="Error"
            description={
              <dl>
                <dt>code</dt>
                <dd>{detail.code}</dd>
                <dt>message</dt>
                <dd>{detail.message}</dd>
                <dt>retryable</dt>
                <dd>{String(detail.retryable)}</dd>
                <dt>correlation_id</dt>
                <dd>{detail.correlation_id}</dd>
              </dl>
            }
          />
          {onRetry === undefined ? null : <Button onClick={onRetry}>Retry</Button>}
        </div>
      );
    }

    case "conflict": {
      const detail: PanelConflictDetail = conflict ?? {
        entity: "unknown",
        expected_version: "n/a",
        actual_version: "n/a",
      };
      return (
        <div className="maestro-status" data-panel-state="conflict">
          <Alert
            type="warning"
            showIcon
            title="Conflict"
            description={
              <dl>
                <dt>entity</dt>
                <dd>{detail.entity}</dd>
                <dt>expected_version</dt>
                <dd>{detail.expected_version}</dd>
                <dt>actual_version</dt>
                <dd>{detail.actual_version}</dd>
                <dt>error_code</dt>
                <dd>VERSION_CONFLICT</dd>
              </dl>
            }
          />
          {onReload === undefined ? null : (
            <Button onClick={onReload} type="primary">
              Reload
            </Button>
          )}
        </div>
      );
    }

    case "disabled":
      return (
        <div className="maestro-status" data-panel-state="disabled" aria-disabled="true">
          <Space orientation="vertical" size="small">
            <StatusTag tone="disabled" />
            <span>{disabledReason ?? "This capability is not available in this build."}</span>
          </Space>
          {onRetry === undefined ? null : (
            <Button onClick={onRetry} disabled>
              Retry
            </Button>
          )}
        </div>
      );
  }
}
