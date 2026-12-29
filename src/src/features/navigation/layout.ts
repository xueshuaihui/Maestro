/**
 * WebView layout + route context persistence (`maestro.ui.layout.v1`).
 *
 * Pure functions here make the refresh-restore and hierarchy downgrade rules
 * unit-testable without a WebView or a Daemon. No SQLite table, migration or
 * fabricated identifier is involved: IDs are validated against real Daemon
 * reads before they are kept or persisted.
 */

import { hashToQuery, type RouteQuery } from "./router.js";

export const LAYOUT_STORAGE_KEY = "maestro.ui.layout.v1";

export const MIN_SIDER_WIDTH = 180;
export const MAX_SIDER_WIDTH = 420;
export const MIN_INSPECTOR_WIDTH = 240;
export const MAX_INSPECTOR_WIDTH = 560;
export const COLLAPSED_SIDER_WIDTH = 64;
const MAX_ID_LENGTH = 128;

export interface LayoutState {
  readonly siderCollapsed: boolean;
  readonly siderWidth: number;
  readonly inspectorOpen: boolean;
  readonly inspectorWidth: number;
  readonly lastProjectId: string | null;
  readonly lastWorkItemId: string | null;
}

export interface LayoutStorage {
  readonly getItem: (key: string) => string | null;
  readonly setItem: (key: string, value: string) => void;
}

export interface DaemonProjectRef {
  readonly id: string;
}

export interface DaemonWorkItemRef {
  readonly id: string;
  readonly project_id: string;
}

export interface ContextIds {
  readonly projectId: string | null;
  readonly workItemId: string | null;
}

export interface ValidatedContext extends ContextIds {
  readonly downgraded: boolean;
  /** S-OFFLINE: Daemon reads failed, so persisted IDs are kept untouched. */
  readonly offline: boolean;
}

export const DEFAULT_LAYOUT: LayoutState = {
  siderCollapsed: false,
  siderWidth: 236,
  inspectorOpen: false,
  inspectorWidth: 320,
  lastProjectId: null,
  lastWorkItemId: null,
};

export function clampSiderWidth(width: number): number {
  if (!Number.isFinite(width)) return DEFAULT_LAYOUT.siderWidth;
  return Math.min(MAX_SIDER_WIDTH, Math.max(MIN_SIDER_WIDTH, Math.round(width)));
}

export function clampInspectorWidth(width: number): number {
  if (!Number.isFinite(width)) return DEFAULT_LAYOUT.inspectorWidth;
  return Math.min(MAX_INSPECTOR_WIDTH, Math.max(MIN_INSPECTOR_WIDTH, Math.round(width)));
}

function readId(value: unknown): string | null {
  if (typeof value !== "string") return null;
  const trimmed = value.trim();
  if (trimmed.length === 0 || trimmed.length > MAX_ID_LENGTH) return null;
  return trimmed;
}

export function parseLayout(raw: unknown): LayoutState {
  if (typeof raw !== "object" || raw === null || Array.isArray(raw)) return { ...DEFAULT_LAYOUT };
  const record = raw as Record<string, unknown>;
  return {
    siderCollapsed:
      typeof record.siderCollapsed === "boolean" ? record.siderCollapsed : DEFAULT_LAYOUT.siderCollapsed,
    siderWidth:
      typeof record.siderWidth === "number" ? clampSiderWidth(record.siderWidth) : DEFAULT_LAYOUT.siderWidth,
    inspectorOpen:
      typeof record.inspectorOpen === "boolean" ? record.inspectorOpen : DEFAULT_LAYOUT.inspectorOpen,
    inspectorWidth:
      typeof record.inspectorWidth === "number"
        ? clampInspectorWidth(record.inspectorWidth)
        : DEFAULT_LAYOUT.inspectorWidth,
    lastProjectId: readId(record.lastProjectId),
    lastWorkItemId: readId(record.lastWorkItemId),
  };
}

function activeStorage(storage?: LayoutStorage): LayoutStorage | null {
  if (storage !== undefined) return storage;
  try {
    const candidate = globalThis.localStorage;
    return candidate !== undefined && candidate !== null ? candidate : null;
  } catch {
    return null;
  }
}

export function loadLayout(storage?: LayoutStorage): LayoutState {
  const target = activeStorage(storage);
  if (target === null) return { ...DEFAULT_LAYOUT };
  try {
    const raw = target.getItem(LAYOUT_STORAGE_KEY);
    return raw === null ? { ...DEFAULT_LAYOUT } : parseLayout(JSON.parse(raw));
  } catch {
    return { ...DEFAULT_LAYOUT };
  }
}

export function saveLayout(layout: LayoutState, storage?: LayoutStorage): void {
  const target = activeStorage(storage);
  if (target === null) return;
  try {
    target.setItem(LAYOUT_STORAGE_KEY, JSON.stringify(layout));
  } catch {
    // Storage unavailable / quota exceeded: layout stays in memory for this session.
  }
}

/**
 * Enforce ORG <= PROJECT <= WORK_ITEM against real Daemon data.
 * `null` project/work-item collections represent S-OFFLINE: keep the last
 * valid identifiers without overwriting persisted state.
 */
export function validateContext(
  ids: ContextIds,
  projects: readonly DaemonProjectRef[] | null,
  workItems: readonly DaemonWorkItemRef[] | null,
): ValidatedContext {
  if (projects === null || workItems === null) {
    return { projectId: ids.projectId, workItemId: ids.workItemId, downgraded: false, offline: true };
  }
  const projectId =
    ids.projectId !== null && projects.some((project) => project.id === ids.projectId)
      ? ids.projectId
      : null;
  const workItemId =
    projectId !== null &&
    ids.workItemId !== null &&
    workItems.some((item) => item.id === ids.workItemId && item.project_id === projectId)
      ? ids.workItemId
      : null;
  const downgraded =
    (ids.projectId !== null && projectId === null) ||
    (ids.workItemId !== null && workItemId === null);
  return { projectId, workItemId, downgraded, offline: false };
}

/**
 * Hash query wins over persisted IDs; hierarchy and Daemon consistency are
 * then checked before either source is trusted.
 */
export function validateRouteContext(
  query: RouteQuery | string,
  layout: LayoutState,
  projects: readonly DaemonProjectRef[] | null,
  workItems: readonly DaemonWorkItemRef[] | null,
): ValidatedContext {
  const resolved: RouteQuery = typeof query === "string" ? hashToQuery(query) : query;
  return validateContext(
    {
      projectId: resolved.projectId ?? layout.lastProjectId,
      workItemId: resolved.workItemId ?? layout.lastWorkItemId,
    },
    projects,
    workItems,
  );
}

export function contextToQuery(context: ContextIds, tab?: string): RouteQuery {
  return {
    ...(context.projectId !== null ? { projectId: context.projectId } : {}),
    ...(context.workItemId !== null ? { workItemId: context.workItemId } : {}),
    ...(tab !== undefined && tab.length > 0 ? { tab } : {}),
  };
}
