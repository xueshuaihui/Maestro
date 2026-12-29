/**
 * The eight first-level pages of the unified workspace, replacing the retired
 * fourteen navigation groups. Labels are verbatim from the prototype sidebar
 * and the routes are stable IDs that never carry business objects.
 */

/**
 * Sidebar groups are presentation-only metadata. The eight first-level items,
 * their labels and the retained development sub-routes are the frozen contract.
 */
export const NAV_GROUPS = ["WORKSPACE", "ORGANIZATION", "INFRASTRUCTURE"] as const;
export type NavGroup = (typeof NAV_GROUPS)[number];

export interface NavItem {
  readonly id: string;
  readonly label: string;
  readonly path: string;
  readonly group: NavGroup;
  /** CSS glyph only; aria-hidden in the shell so the AX title is the label. */
  readonly glyph: string;
}

function item(id: string, label: string, group: NavGroup, glyph: string): NavItem {
  return { id, label, path: `/${id}`, group, glyph };
}

export const NAV_ITEMS: readonly NavItem[] = [
  item("overview", "组织总览", "WORKSPACE", "▤"),
  item("work", "工作与项目", "WORKSPACE", "▣"),
  item("collab", "Agent 协作", "WORKSPACE", "◈"),
  item("org", "AI 组织", "ORGANIZATION", "♟"),
  item("workflow", "工作流中心", "ORGANIZATION", "⌘"),
  item("knowledge", "知识中心", "ORGANIZATION", "▤"),
  item("runtime", "执行环境", "INFRASTRUCTURE", "⌕"),
  item("quality", "质量与治理", "INFRASTRUCTURE", "⚙"),
];

/** P00 first-level route; an empty hash lands here before the startup scan settles. */
export const RUNTIME_PATH = "/runtime";
export const STARTUP_PATH = RUNTIME_PATH;
/** Workbench landing once the startup scan completes or is skipped. */
export const OVERVIEW_PATH = "/overview";

/** Development sub-routes are retained verbatim for the frozen smoke scenario. */
export const DIAGNOSTICS_PATH = "/diagnostics";
export const DESIGN_SYSTEM_PATH = "/diagnostics/design-system";

/**
 * One-time redirect map for the fourteen retired first-level routes. These
 * paths are bookmarks / back-history aliases only: they are never rendered as
 * navigation items and never receive their old labels.
 */
export const LEGACY_REDIRECTS: Readonly<Record<string, string>> = {
  "/startup-cli": "/runtime",
  "/work-items": "/work",
  "/execution-center": "/workflow?tab=runs",
  "/teams": "/org?tab=structure",
  "/workflows": "/workflow?tab=templates",
  "/employees": "/org?tab=employees",
  "/roles": "/org?tab=roles",
  "/artifacts-events": "/work?tab=artifacts",
  "/projects": "/work",
  "/iterations": "/work?tab=board",
  "/workspaces-integrations": "/work",
  "/defects-rework": "/quality",
  "/run-queue": "/workflow?tab=runs",
  "/settings": "/runtime",
};

export function isKnownPath(path: string): boolean {
  return (
    NAV_ITEMS.some((entry) => entry.path === path) ||
    path === DIAGNOSTICS_PATH ||
    path === DESIGN_SYSTEM_PATH
  );
}

export function isLegacyPath(path: string): boolean {
  return Object.prototype.hasOwnProperty.call(LEGACY_REDIRECTS, path);
}

export function legacyRedirectTarget(path: string): string | undefined {
  return LEGACY_REDIRECTS[path];
}

/** Pure one-time redirect for a retired first-level route; keeps context query. */
export function resolveLegacyHashTarget(path: string, query: Readonly<Record<string, string>> = {}): string | undefined {
  const target = legacyRedirectTarget(path);
  if (target === undefined) return undefined;
  const [targetPath, targetQuery = ""] = target.split("?");
  const params = new URLSearchParams(targetQuery);
  const merged = new URLSearchParams(query);
  for (const [key, value] of params) merged.set(key, value);
  const serialized = merged.toString();
  return serialized.length === 0 ? (targetPath ?? "/") : `${targetPath ?? "/"}?${serialized}`;
}

export function labelForPath(path: string): string {
  return NAV_ITEMS.find((entry) => entry.path === path)?.label ?? "Dev / Diagnostics";
}
