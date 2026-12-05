import { useCallback, useEffect, useState } from "react";
import type { ReactElement } from "react";

import type { HostBridge } from "../lib/host";
import { parsePlatformMatrix, type PlatformView } from "../lib/platformMatrix";

function errorText(cause: unknown): string {
  return cause instanceof Error ? cause.message : String(cause);
}

export function PlatformPage({ host }: { host: HostBridge }): ReactElement {
  const [view, setView] = useState<PlatformView | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [opened, setOpened] = useState<string | null>(null);

  const refresh = useCallback(async () => {
    try {
      const raw = await host.readPlatformMatrix();
      setView(parsePlatformMatrix(raw));
      setError(null);
    } catch (cause) {
      setError(`MANIFEST_NOT_FOUND: ${errorText(cause)}`);
    }
  }, [host]);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  const openAdr = useCallback(async () => {
    try {
      const path = await host.openAdr();
      setOpened(path);
      setError(null);
    } catch (cause) {
      setError(`open_adr failed: ${errorText(cause)}`);
    }
  }, [host]);

  return (
    <section className="page">
      <h1>Platform &amp; Limitations</h1>

      <div className="card">
        <div className="row" style={{ justifyContent: "space-between" }}>
          <p className="muted small" style={{ margin: 0 }}>
            Source: adr/platform-behavior-matrix.yaml · matrix date {view?.raw ?? "—"} · ADR status Draft
          </p>
          <div className="row">
            <button type="button" className="btn btn-primary" onClick={() => void refresh()}>
              Refresh from ADR
            </button>
            <button type="button" className="btn" onClick={() => void openAdr()}>
              Open ADR
            </button>
          </div>
        </div>
        {opened !== null ? <p className="muted small">opened: {opened}</p> : null}
      </div>

      {error !== null ? <div className="error-bar">{error}</div> : null}

      {view !== null ? (
        <div className="columns">
          <div className="card">
            <h2>Environment</h2>
            <dl className="kv">
              {view.rows.map((row) => (
                <div key={row.label} style={{ display: "contents" }}>
                  <dt>{row.label}</dt>
                  <dd>{row.value}</dd>
                </div>
              ))}
            </dl>
          </div>
          <div className="card">
            <h2>Verification status</h2>
            <dl className="kv">
              {view.verification.map((row) => (
                <div key={row.label} style={{ display: "contents" }}>
                  <dt>{row.label}</dt>
                  <dd>{row.value}</dd>
                </div>
              ))}
            </dl>
          </div>
        </div>
      ) : null}

      {view !== null ? (
        <div className="card">
          <h2>Known Limitations</h2>
          <ol className="steps">
            {view.limitations.map((item) => (
              <li key={item}>{item}</li>
            ))}
          </ol>
          <p className="muted small">
            ADR: adr/ADR-SPIKE-001-desktop-shell-platform.md (Draft). The formal ADR is written by TASK-I0.1-008.
          </p>
        </div>
      ) : null}
    </section>
  );
}
