/**
 * Hash-based route history for the desktop shell.
 *
 * Pure functions only, so back/forward and stable-route invariants are
 * testable without a WebView. The browser hash is the single source of truth
 * for the visible route; this reducer mirrors it for rendering. Context and
 * view parameters ride on the hash query (`?projectId=&workItemId=&tab=`).
 */

export interface RouteQuery {
  readonly projectId?: string;
  readonly workItemId?: string;
  readonly tab?: string;
}

export interface RouteState {
  readonly path: string;
  readonly query: RouteQuery;
  readonly entries: readonly string[];
  readonly index: number;
}

const QUERY_KEYS = ["projectId", "workItemId", "tab"] as const;
const MAX_ID_LENGTH = 128;

function readQueryValue(raw: string | null): string | undefined {
  if (raw === null) return undefined;
  const value = raw.trim();
  if (value.length === 0 || value.length > MAX_ID_LENGTH) return undefined;
  return value;
}

export function parseQuery(raw: string): RouteQuery {
  const params = new URLSearchParams(raw);
  const query: Record<string, string> = {};
  for (const key of QUERY_KEYS) {
    const value = readQueryValue(params.get(key));
    if (value !== undefined) query[key] = value;
  }
  return query;
}

export function serializeQuery(query: RouteQuery = {}): string {
  const parts: string[] = [];
  for (const key of QUERY_KEYS) {
    const value = readQueryValue(query[key] ?? null);
    if (value !== undefined) parts.push(`${key}=${encodeURIComponent(value)}`);
  }
  return parts.join("&");
}

export function routeKey(path: string, query: RouteQuery = {}): string {
  const cleanPath = path.length === 0 ? "/" : path.startsWith("/") ? path : `/${path}`;
  const [pathname, embeddedQuery] = cleanPath.split("?");
  const resolved = serializeQuery({ ...parseQuery(embeddedQuery ?? ""), ...query });
  return resolved.length === 0 ? (pathname ?? "/") : `${pathname ?? "/"}?${resolved}`;
}

function parseRouteKey(key: string): { path: string; query: RouteQuery } {
  const [pathname, rawQuery] = key.split("?");
  const path = pathname === undefined || pathname.length === 0 ? "/" : pathname;
  return { path, query: parseQuery(rawQuery ?? "") };
}

export function parseRouteHash(hash: string): { path: string; query: RouteQuery } {
  if (!hash.startsWith("#")) return { path: "/", query: {} };
  return parseRouteKey(hash.slice(1));
}

export function createRouteState(path: string, query: RouteQuery = {}): RouteState {
  const key = routeKey(path, query);
  const parsed = parseRouteKey(key);
  return { path: parsed.path, query: parsed.query, entries: [key], index: 0 };
}

export function pathToHash(path: string, query: RouteQuery = {}): string {
  return `#${routeKey(path, query)}`;
}

export function hashToPath(hash: string): string {
  return parseRouteHash(hash).path;
}

export function hashToQuery(hash: string): RouteQuery {
  return parseRouteHash(hash).query;
}

export function pushRoute(state: RouteState, path: string, query: RouteQuery = {}): RouteState {
  const key = routeKey(path, query);
  if (state.entries[state.index] === key) return state;
  const entries = [...state.entries.slice(0, state.index + 1), key];
  const parsed = parseRouteKey(key);
  return { path: parsed.path, query: parsed.query, entries, index: entries.length - 1 };
}

export function backRoute(state: RouteState): RouteState {
  if (state.index <= 0) return state;
  const index = state.index - 1;
  const key = state.entries[index];
  if (key === undefined) return state;
  const parsed = parseRouteKey(key);
  return { path: parsed.path, query: parsed.query, entries: state.entries, index };
}

export function forwardRoute(state: RouteState): RouteState {
  if (state.index >= state.entries.length - 1) return state;
  const index = state.index + 1;
  const key = state.entries[index];
  if (key === undefined) return state;
  const parsed = parseRouteKey(key);
  return { path: parsed.path, query: parsed.query, entries: state.entries, index };
}

export function syncRouteFromHash(state: RouteState, hash: string): RouteState {
  const key = routeKey(hashToPath(hash), hashToQuery(hash));
  if (state.entries[state.index] === key) return state;
  const existing = state.entries.indexOf(key);
  if (existing >= 0) {
    const parsed = parseRouteKey(key);
    return { path: parsed.path, query: parsed.query, entries: state.entries, index: existing };
  }
  return pushRoute(state, hashToPath(hash), hashToQuery(hash));
}
