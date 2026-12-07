import { useCallback, useEffect, useRef, useState } from "react";

import {
  backRoute,
  createRouteState,
  forwardRoute,
  hashToPath,
  pathToHash,
  pushRoute,
  syncRouteFromHash,
  type RouteState,
} from "./router.js";

export interface RouteController {
  readonly state: RouteState;
  readonly navigate: (path: string) => void;
  readonly back: () => void;
  readonly forward: () => void;
}

export function useRoute(): RouteController {
  const [state, setState] = useState<RouteState>(() =>
    syncRouteFromHash(createRouteState(hashToPath(window.location.hash)), window.location.hash),
  );
  const stateRef = useRef(state);

  const apply = useCallback((next: RouteState) => {
    stateRef.current = next;
    setState(next);
    window.location.hash = pathToHash(next.path);
  }, []);

  useEffect(() => {
    const onHashChange = () => {
      const next = syncRouteFromHash(stateRef.current, window.location.hash);
      stateRef.current = next;
      setState(next);
    };
    window.addEventListener("hashchange", onHashChange);
    return () => window.removeEventListener("hashchange", onHashChange);
  }, []);

  const navigate = useCallback((path: string) => apply(pushRoute(stateRef.current, path)), [apply]);
  const back = useCallback(() => apply(backRoute(stateRef.current)), [apply]);
  const forward = useCallback(() => apply(forwardRoute(stateRef.current)), [apply]);

  return { state, navigate, back, forward };
}
