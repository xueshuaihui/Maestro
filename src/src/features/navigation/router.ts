/**
 * Hash-based route history for the desktop shell.
 *
 * Pure functions only, so back/forward and stable-route invariants are
 * testable without a WebView. The browser hash is the single source of truth
 * for the visible route; this reducer mirrors it for rendering.
 */

export interface RouteState {
  readonly path: string;
  readonly entries: readonly string[];
  readonly index: number;
}

export function createRouteState(path: string): RouteState {
  return { path, entries: [path], index: 0 };
}

export function pathToHash(path: string): string {
  return `#${path}`;
}

export function hashToPath(hash: string): string {
  if (!hash.startsWith("#")) return "/";
  const path = hash.slice(1);
  return path.length === 0 ? "/" : path;
}

export function pushRoute(state: RouteState, path: string): RouteState {
  if (state.path === path) return state;
  const entries = [...state.entries.slice(0, state.index + 1), path];
  return { path, entries, index: entries.length - 1 };
}

export function backRoute(state: RouteState): RouteState {
  if (state.index <= 0) return state;
  const index = state.index - 1;
  const path = state.entries[index];
  if (path === undefined) return state;
  return { path, entries: state.entries, index };
}

export function forwardRoute(state: RouteState): RouteState {
  if (state.index >= state.entries.length - 1) return state;
  const index = state.index + 1;
  const path = state.entries[index];
  if (path === undefined) return state;
  return { path, entries: state.entries, index };
}

export function syncRouteFromHash(state: RouteState, hash: string): RouteState {
  const path = hashToPath(hash);
  if (path === state.path) return state;
  return pushRoute(state, path);
}
