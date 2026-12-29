import { useCallback, useEffect, useRef, useState } from "react";

import { RUNTIME_PATH, resolveLegacyHashTarget } from "./navigation.js";
import {
  createRouteState,
  parseRouteHash,
  pathToHash,
  pushRoute,
  backRoute,
  forwardRoute,
  routeKey,
  syncRouteFromHash,
  type RouteQuery,
  type RouteState,
} from "./router.js";

export interface RouteController {
  readonly state: RouteState;
  readonly navigate: (path: string, query?: RouteQuery) => void;
  readonly replace: (path: string, query?: RouteQuery) => void;
  readonly back: () => void;
  readonly forward: () => void;
}

/** One-time bookmark/history redirect for a retired first-level route. */
export function resolveHashTarget(hash: string): string {
  const { path, query } = parseRouteHash(hash);
  const entries = Object.entries(query).filter(([, value]) => value !== undefined);
  const redirected = resolveLegacyHashTarget(path, Object.fromEntries(entries));
  return redirected ?? routeKey(path, query);
}

function replaceBrowserHash(key: string): void {
  const hash = `#${key}`;
  if (window.location.hash === hash) return;
  if (typeof window.history?.replaceState === "function") {
    window.history.replaceState(null, "", hash);
  } else {
    window.location.hash = hash;
  }
}

export function useRoute(): RouteController {
  const [state, setState] = useState<RouteState>(() => {
    const rawHash = window.location.hash;
    const isEmpty = rawHash === "" || rawHash === "#/" || rawHash === "#";
    const key = isEmpty ? routeKey(RUNTIME_PATH) : resolveHashTarget(rawHash);
    if (key !== rawHash.slice(1)) replaceBrowserHash(key);
    const parsed = parseRouteHash(`#${key}`);
    return createRouteState(parsed.path, parsed.query);
  });
  const stateRef = useRef(state);

  const apply = useCallback((next: RouteState, replaceHistory = false) => {
    stateRef.current = next;
    setState(next);
    const hash = pathToHash(next.path, next.query);
    if (replaceHistory) replaceBrowserHash(hash.slice(1));
    else if (window.location.hash !== hash) window.location.hash = hash;
  }, []);

  useEffect(() => {
    const onHashChange = () => {
      const key = resolveHashTarget(window.location.hash);
      if (window.location.hash !== `#${key}`) replaceBrowserHash(key);
      const next = syncRouteFromHash(stateRef.current, `#${key}`);
      stateRef.current = next;
      setState(next);
    };
    window.addEventListener("hashchange", onHashChange);
    return () => window.removeEventListener("hashchange", onHashChange);
  }, []);

  const navigate = useCallback(
    (path: string, query?: RouteQuery) => apply(pushRoute(stateRef.current, path, query)),
    [apply],
  );
  const replace = useCallback(
    (path: string, query?: RouteQuery) => {
      const current = stateRef.current;
      const key = routeKey(path, query);
      const parsed = parseRouteHash(`#${key}`);
      const entries = current.entries.map((entry, index) => (index === current.index ? key : entry));
      apply({ path: parsed.path, query: parsed.query, entries, index: current.index }, true);
    },
    [apply],
  );
  const back = useCallback(() => apply(backRoute(stateRef.current)), [apply]);
  const forward = useCallback(() => apply(forwardRoute(stateRef.current)), [apply]);

  return { state, navigate, replace, back, forward };
}
