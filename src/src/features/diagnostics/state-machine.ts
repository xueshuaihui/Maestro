/**
 * View-state machine for the desktop shell.
 *
 * It never invents business state: `SystemStatusView` comes from the real
 * `system.getStatus` IPC response and `AppError` comes from a real rejection.
 */

import type { AppError, SystemStatusView, VersionInfoView } from "../../shared/api/ipc.js";

export type { AppError, SystemStatusView, VersionInfoView };

export type PageState = "initial" | "loading" | "ready" | "empty" | "error" | "offline";

export type PageSnapshot =
  | { readonly state: "initial"; readonly label: "Initializing" }
  | { readonly state: "loading"; readonly label: "Loading…" }
  | {
      readonly state: "ready";
      readonly label: "Ready";
      readonly activeRuns: number;
      readonly status: SystemStatusView;
    }
  | {
      readonly state: "empty";
      readonly label: "No data";
      readonly count: 0;
      readonly status: SystemStatusView;
    }
  | { readonly state: "error"; readonly label: "Error"; readonly error: AppError }
  | {
      readonly state: "offline";
      readonly label: "Offline / Daemon Disconnected";
      readonly status: SystemStatusView;
    };

export type PageEvent =
  | { readonly type: "BOOT" }
  | { readonly type: "STATUS_PENDING" }
  | { readonly type: "STATUS_SUCCESS"; readonly status: SystemStatusView }
  | { readonly type: "SHOW_EMPTY"; readonly status: SystemStatusView }
  | { readonly type: "SHOW_ERROR"; readonly error: AppError }
  | { readonly type: "SHOW_OFFLINE"; readonly status: SystemStatusView }
  | { readonly type: "RETRY" }
  /**
   * Silent poll result (1.5 s). Deliberately a separate event from
   * STATUS_SUCCESS: polling must never mount a loading state, and must never
   * overwrite a state the operator selected in the State Matrix on purpose.
   */
  | { readonly type: "HEALTH_UPDATED"; readonly status: SystemStatusView };

export const initialPageSnapshot: PageSnapshot = { state: "initial", label: "Initializing" };

/**
 * Minimum time the real pending state stays mounted after STATUS_PENDING.
 * The wait only holds the UI state; the value committed afterwards still comes
 * exclusively from the resolved IPC promise, never from a timer or fixture.
 */
export const MIN_LOADING_VISIBLE_MS = 400;

export function remainingLoadingDelay(startedAtMs: number, finishedAtMs: number): number {
  const elapsed = finishedAtMs - startedAtMs;
  if (!Number.isFinite(elapsed)) return 0;
  return Math.max(0, MIN_LOADING_VISIBLE_MS - elapsed);
}

export async function waitForLoadingWindow(
  startedAtMs: number,
  now: () => number = () => performance.now(),
): Promise<void> {
  const delay = remainingLoadingDelay(startedAtMs, now());
  if (delay > 0) {
    await new Promise<void>((resolve) => setTimeout(resolve, delay));
  }
}

/** `RUNNING` is the only value that may render as Ready (no stale healthy). */
export function daemonIsRunning(status: SystemStatusView): boolean {
  return status.daemon_state === "RUNNING";
}

/** States that represent "no daemon is serving right now". */
export function daemonIsDown(status: SystemStatusView): boolean {
  return status.daemon_state === "DISCONNECTED" || status.daemon_state === "STOPPED";
}

function readyOrEmpty(status: SystemStatusView): PageSnapshot {
  return {
    state: "ready",
    label: "Ready",
    activeRuns: status.active_runs,
    status,
  };
}

export function pageReducer(state: PageSnapshot, event: PageEvent): PageSnapshot {
  switch (event.type) {
    case "BOOT":
    case "STATUS_PENDING":
    case "RETRY":
      return { state: "loading", label: "Loading…" };
    case "STATUS_SUCCESS":
      return readyOrEmpty(event.status);
    case "SHOW_EMPTY":
      // No business data source exists in this task. Claiming "No data" when
      // the real status reports active runs would be a fabricated state.
      return event.status.active_runs === 0
        ? { state: "empty", label: "No data", count: 0, status: event.status }
        : readyOrEmpty(event.status);
    case "SHOW_ERROR":
      return { state: "error", label: "Error", error: event.error };
    case "SHOW_OFFLINE":
      return daemonIsDown(event.status)
        ? {
            state: "offline",
            label: "Offline / Daemon Disconnected",
            status: event.status,
          }
        : readyOrEmpty(event.status);
    case "HEALTH_UPDATED":
      // A poll is evidence, not a user intent: it may flip Ready <-> Offline,
      // but it must not pull the page out of a deliberately shown
      // Loading/Empty/Error state (that would break the 002 State Matrix).
      if (
        state.state !== "ready" &&
        state.state !== "offline" &&
        state.state !== "initial"
      ) {
        return state;
      }
      return daemonIsRunning(event.status)
        ? readyOrEmpty(event.status)
        : {
            state: "offline",
            label: "Offline / Daemon Disconnected",
            status: event.status,
          };
  }
}

export function isVersionInfoComplete(value: VersionInfoView | null): boolean {
  return (
    value !== null &&
    value.product_version.trim().length > 0 &&
    value.contract_version.trim().length > 0
  );
}
