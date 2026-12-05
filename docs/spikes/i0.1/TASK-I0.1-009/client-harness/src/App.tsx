import { useCallback, useEffect, useRef, useState } from "react";

import { AboutModal } from "./components/AboutModal";
import { QuitGuardModal } from "./components/QuitGuardModal";
import { StatusBar } from "./components/StatusBar";
import type { BuildInfo } from "./lib/buildInfo";
import type { DaemonStatus, HostBridge, QuitMode } from "./lib/host";
import { tauriHost } from "./lib/tauriHost";
import { DiagnosticsPage } from "./pages/DiagnosticsPage";
import { PlatformPage } from "./pages/PlatformPage";
import { ScenarioLoaderPage } from "./pages/ScenarioLoaderPage";

export type Page = "diagnostics" | "loader" | "platform";

const NAV: Array<{ id: Page; label: string }> = [
  { id: "diagnostics", label: "Diagnostics" },
  { id: "loader", label: "Scenario Loader" },
  { id: "platform", label: "Platform & Limitations" },
];

function errorText(cause: unknown): string {
  return cause instanceof Error ? cause.message : String(cause);
}

export default function App({ host = tauriHost }: { host?: HostBridge }) {
  const [page, setPage] = useState<Page>("diagnostics");
  const [build, setBuild] = useState<BuildInfo | null>(null);
  const [daemon, setDaemon] = useState<DaemonStatus | null>(null);
  const [aboutOpen, setAboutOpen] = useState(false);
  const [quitPrompt, setQuitPrompt] = useState(false);
  const [activeTask, setActiveTask] = useState(false);
  const [error, setError] = useState<string | null>(null);

  // The quit listener is registered once; a ref keeps it reading fresh state.
  const activeTaskRef = useRef(activeTask);
  activeTaskRef.current = activeTask;

  useEffect(() => {
    let alive = true;
    void host
      .buildInfo()
      .then((info) => {
        if (alive) setBuild(info);
      })
      .catch((cause: unknown) => {
        if (alive) setError(`build_info failed: ${errorText(cause)}`);
      });
    return () => {
      alive = false;
    };
  }, [host]);

  useEffect(() => {
    let dispose: (() => void) | null = null;
    void host
      .onNavigate((target) => {
        if (target === "about") {
          setAboutOpen(true);
          return;
        }
        if (target === "diagnostics" || target === "loader" || target === "platform") {
          setPage(target);
        }
      })
      .then((unlisten) => {
        dispose = unlisten;
      })
      .catch((cause: unknown) => setError(`navigate listener failed: ${errorText(cause)}`));
    return () => dispose?.();
  }, [host]);

  useEffect(() => {
    let dispose: (() => void) | null = null;
    void host
      .onQuitRequested(() => {
        // Active-task protection: never exit silently while a task is marked
        // as running. The decision is the user's, in the three-button modal.
        if (activeTaskRef.current) {
          setQuitPrompt(true);
          return;
        }
        void host.quitApp("plain").catch((cause: unknown) => setError(`quit failed: ${errorText(cause)}`));
      })
      .then((unlisten) => {
        dispose = unlisten;
      })
      .catch((cause: unknown) => setError(`quit listener failed: ${errorText(cause)}`));
    return () => dispose?.();
  }, [host]);

  const onNavigate = useCallback((next: Page) => setPage(next), []);

  const quit = useCallback(
    (mode: QuitMode) => {
      void host.quitApp(mode).catch((cause: unknown) => setError(`quit failed: ${errorText(cause)}`));
    },
    [host],
  );

  return (
    <div className="app">
      <StatusBar build={build} daemon={daemon} bundleId={build?.bundle_id ?? null} />
      {error !== null ? <div className="error-bar">{error}</div> : null}
      <div className="app-body">
        <nav className="nav-rail" aria-label="Pages">
          {NAV.map((item) => (
            <button
              key={item.id}
              type="button"
              className={item.id === page ? "nav-item nav-item-active" : "nav-item"}
              onClick={() => onNavigate(item.id)}
            >
              {item.label}
            </button>
          ))}
          <div className="nav-rail-footer">
            <button type="button" className="nav-item" onClick={() => setAboutOpen(true)}>
              About
            </button>
          </div>
        </nav>
        <main className="content">
          {page === "diagnostics" ? (
            <DiagnosticsPage
              host={host}
              status={daemon}
              onStatus={setDaemon}
              onError={setError}
              activeTask={activeTask}
              onActiveTask={setActiveTask}
            />
          ) : null}
          {page === "loader" ? <ScenarioLoaderPage host={host} /> : null}
          {page === "platform" ? <PlatformPage host={host} buildSha={build?.git_sha} /> : null}
        </main>
      </div>
      {aboutOpen ? <AboutModal info={build} onClose={() => setAboutOpen(false)} /> : null}
      {quitPrompt ? (
        <QuitGuardModal
          onCancel={() => setQuitPrompt(false)}
          onKeepBackground={() => {
            setQuitPrompt(false);
            void host.hideWindow().catch((cause: unknown) => setError(`hide failed: ${errorText(cause)}`));
          }}
          onStopAndQuit={() => {
            setQuitPrompt(false);
            setActiveTask(false);
            quit("stop_task");
          }}
        />
      ) : null}
    </div>
  );
}
