import { useCallback, useEffect, useState } from "react";
import type { ReactElement } from "react";

import {
  dispatchScenario,
  getAdapter,
  OUTCOME_LEGEND,
  registeredTaskIds,
  type DispatchResult,
  type DispatchStatus,
} from "../lib/adapters";
import {
  describeSpikeRoot,
  discoverSpikeAdapters,
  SPIKE_ROOT_ORDER,
  type DiscoveryOutcome,
} from "../lib/discovery";
import type { BuildInfo } from "../lib/buildInfo";
import type { DaemonStatus, ExportReport, HostBridge } from "../lib/host";
import {
  acceptanceRefs,
  describeManifest,
  loadManifest,
  type ManifestError,
  type ManifestScenario,
  type ScenarioManifest,
} from "../lib/manifest";
import { buildExportRequest, buildRunRecord, type RunRecord } from "../lib/runRecord";
import { resolveAcceptanceSet } from "../lib/taskRegistry";
import { findRedactionViolation, formatLogLines } from "../lib/sanitize";

const FIXTURE_002 = "fixtures/manifests/TASK-I0.1-002.client-scenario.yaml";
const FIXTURE_INVALID = "fixtures/manifests/invalid-missing-ui-steps.yaml";

const RESOLUTION_LABEL: Record<DispatchStatus, string> = {
  HARNESS_OBSERVED: "HARNESS_OBSERVED",
  NEEDS_HUMAN: "NEEDS_HUMAN",
  FAIL: "FAIL",
  BLOCKED: "BLOCKED",
  NOT_TESTED: "NOT_TESTED",
  ADAPTER_UNAVAILABLE: "ADAPTER_UNAVAILABLE",
};

/**
 * Visual separation matters here (DOC-044 §7-8): the harness outcomes are
 * deliberately NOT green, because green would read as a client PASS.
 */
function statusClass(status: DispatchStatus | "IDLE"): string {
  switch (status) {
    case "HARNESS_OBSERVED":
      return "tag tag-observed";
    case "NEEDS_HUMAN":
      return "tag tag-needs-human";
    case "FAIL":
      return "tag tag-fail";
    case "BLOCKED":
    case "ADAPTER_UNAVAILABLE":
      return "tag tag-blocked";
    case "NOT_TESTED":
      return "tag tag-not-tested";
    default:
      return "tag tag-idle";
  }
}

function errorText(cause: unknown): string {
  return cause instanceof Error ? cause.message : String(cause);
}

export function ScenarioLoaderPage({ host }: { host: HostBridge }): ReactElement {
  const [manifest, setManifest] = useState<ScenarioManifest | null>(null);
  const [manifestError, setManifestError] = useState<ManifestError | null>(null);
  const [selected, setSelected] = useState<string | null>(null);
  const [results, setResults] = useState<Record<string, DispatchResult>>({});
  const [busy, setBusy] = useState(false);
  const [logPath, setLogPath] = useState<string | null>(null);
  const [logLines, setLogLines] = useState<string[] | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const [adapters, setAdapters] = useState<string[]>(() => registeredTaskIds());
  const [discovery, setDiscovery] = useState<DiscoveryOutcome | null>(null);
  // The live spike root is what makes <spike-root>/../../tasks/tasks.yaml
  // resolvable, i.e. what lets the loader check acceptance_ref against the
  // task's real AC set instead of only its shape.
  const [spikeRoot, setSpikeRoot] = useState<string | null>(null);
  const [build, setBuild] = useState<BuildInfo | null>(null);
  const [daemon, setDaemon] = useState<DaemonStatus | null>(null);
  const [records, setRecords] = useState<RunRecord[]>([]);
  const [savedPaths, setSavedPaths] = useState<string[]>([]);
  const [artifactPaths, setArtifactPaths] = useState<string[]>([]);
  const [exportReport, setExportReport] = useState<ExportReport | null>(null);

  // DOC-044 §9: adapters of 002..007 are found in their own spike directories,
  // so no source edit is needed here to add a task.
  const rescan = useCallback(
    async (root: string | null) => {
      setBusy(true);
      try {
        const outcome = await discoverSpikeAdapters(host, root);
        setDiscovery(outcome);
        // "not set" is a real state, not an empty string that later code would
        // pass off as a directory (QA N-5).
        setSpikeRoot(outcome.root === "" ? null : outcome.root);
        setAdapters(registeredTaskIds());
        void host
          .logEvent(
            `adapter discovery root=${outcome.root} registered=${outcome.registered.join(",") || "none"} rejected=${outcome.rejected.length} skipped=${outcome.skipped.length}`,
          )
          .catch(() => undefined);
      } catch (cause) {
        setDiscovery(null);
        setNotice(`adapter discovery failed: ${errorText(cause)}`);
      } finally {
        setBusy(false);
      }
    },
    [host],
  );

  const chooseSpikeRoot = useCallback(async () => {
    try {
      const root = await host.pickSpikeRoot();
      if (root !== null) await rescan(root);
    } catch (cause) {
      setNotice(`spike root picker failed: ${errorText(cause)}`);
    }
  }, [host, rescan]);

  useEffect(() => {
    void rescan(null);
  }, [rescan]);

  const spikeStatus = describeSpikeRoot(discovery);

  // The record has to carry the real build fingerprint and daemon evidence.
  useEffect(() => {
    let alive = true;
    void host
      .buildInfo()
      .then((info) => {
        if (alive) setBuild(info);
      })
      .catch(() => undefined);
    void host
      .daemonStatus()
      .then((status) => {
        if (alive) setDaemon(status);
      })
      .catch(() => undefined);
    return () => {
      alive = false;
    };
  }, [host]);

  const persistRun = useCallback(
    async (scenario: ManifestScenario, result: DispatchResult, startedAt: Date, finishedAt: Date) => {
      if (manifest === null) return;
      const record = buildRunRecord({
        manifestTaskId: manifest.task_id,
        scenario,
        actual: result.actual,
        error: result.error,
        status: result.status,
        adapter: result.adapter,
        human_checks: result.human_checks,
        build,
        daemon,
        startedAt,
        finishedAt,
      });
      setRecords((previous) => [...previous, record]);
      try {
        const path = await host.recordRunMetadata(JSON.stringify(record, null, 2));
        setSavedPaths((previous) => [...previous, path]);
        setNotice(`run metadata persisted: ${path}`);
      } catch (cause) {
        // A failed write must be visible, never swallowed.
        setNotice(`run metadata NOT persisted: ${errorText(cause)}`);
      }
    },
    [build, daemon, host, manifest],
  );

  const chooseArtifacts = useCallback(async () => {
    try {
      const selected = await host.pickEvidenceFiles();
      setArtifactPaths(selected);
      setExportReport(null);
      setNotice(
        selected.length === 0
          ? "no screenshots/recordings selected — the harness never captures them itself"
          : `verifier supplied ${selected.length} file(s); they will be copied, not captured`,
      );
    } catch (cause) {
      setNotice(`evidence file picker failed: ${errorText(cause)}`);
    }
  }, [host]);

  const exportEvidence = useCallback(async () => {
    try {
      const destination = await host.pickExportDirectory();
      if (destination === null) return;
      setBusy(true);
      const request = buildExportRequest(records, destination, artifactPaths, new Date());
      const report = await host.exportEvidenceBundle(request);
      setExportReport(report);
      setNotice(`evidence bundle written: ${report.metadata_path}`);
    } catch (cause) {
      setNotice(`evidence export failed: ${errorText(cause)}`);
    } finally {
      setBusy(false);
    }
  }, [artifactPaths, host, records]);

  const openPath = useCallback(
    async (path: string) => {
      setBusy(true);
      setNotice(null);
      try {
        const loaded = await loadManifest(host, path, {
          resolveAcceptanceSet: (taskId: string) => resolveAcceptanceSet(host, spikeRoot, taskId),
        });
        if (!loaded.ok) {
          setManifest(null);
          setSelected(null);
          setResults({});
          setManifestError(loaded.error);
          return;
        }
        setManifestError(null);
        setManifest(loaded.manifest);
        setResults({});
        setSelected(loaded.manifest.scenarios[0]?.scenario_id ?? null);
        setNotice(`loaded ${describeManifest(loaded.manifest)}`);
        void host.logEvent(`manifest loaded: ${path}`).catch(() => undefined);
      } catch (cause) {
        setManifestError({ code: "MANIFEST_READ_ERROR", field: null, message: errorText(cause) });
      } finally {
        setBusy(false);
      }
    },
    [host, spikeRoot],
  );

  const chooseManifest = useCallback(async () => {
    try {
      const path = await host.pickManifestPath();
      if (path !== null) await openPath(path);
    } catch (cause) {
      setManifestError({ code: "MANIFEST_READ_ERROR", field: null, message: errorText(cause) });
    }
  }, [host, openPath]);

  const openBundled = useCallback(
    async (rel: string) => {
      try {
        const path = await host.bundledManifestPath(rel);
        await openPath(path);
      } catch (cause) {
        setManifestError({ code: "MANIFEST_NOT_FOUND", field: null, message: errorText(cause) });
      }
    },
    [host, openPath],
  );

  const runScenario = useCallback(
    async (scenario: ManifestScenario) => {
      if (manifest === null) return;
      setBusy(true);
      try {
        const startedAt = new Date();
        const result = await dispatchScenario(host, manifest.task_id, scenario, { spikeRoot });
        const finishedAt = new Date();
        setResults((previous) => ({ ...previous, [scenario.scenario_id]: result }));
        setSelected(scenario.scenario_id);
        void host
          .logEvent(`scenario ${scenario.scenario_id} -> ${result.status} (${result.error ?? "no error"})`)
          .catch(() => undefined);
        void host.daemonStatus().then(setDaemon).catch(() => undefined);
        await persistRun(scenario, result, startedAt, finishedAt);
      } finally {
        setBusy(false);
      }
    },
    [host, manifest, persistRun, spikeRoot],
  );

  const runAll = useCallback(async () => {
    if (manifest === null) return;
    setBusy(true);
    try {
      for (const scenario of manifest.scenarios) {
        const startedAt = new Date();
        const result = await dispatchScenario(host, manifest.task_id, scenario, { spikeRoot });
        const finishedAt = new Date();
        setResults((previous) => ({ ...previous, [scenario.scenario_id]: result }));
        await persistRun(scenario, result, startedAt, finishedAt);
      }
      void host.daemonStatus().then(setDaemon).catch(() => undefined);
    } finally {
      setBusy(false);
    }
  }, [host, manifest, persistRun, spikeRoot]);

  const openLogs = useCallback(async () => {
    try {
      const bundle = await host.readLogs(200);
      setLogPath(bundle.path);
      setLogLines(formatLogLines(bundle.lines));
    } catch (cause) {
      setManifestError({ code: "MANIFEST_READ_ERROR", field: null, message: `read_logs failed: ${errorText(cause)}` });
    }
  }, [host]);

  useEffect(() => {
    void openLogs();
  }, [openLogs]);

  const selectedScenario = manifest?.scenarios.find((scenario) => scenario.scenario_id === selected) ?? null;
  const selectedResult = selectedScenario ? results[selectedScenario.scenario_id] : undefined;
  const violation = logLines === null ? null : findRedactionViolation(logLines);

  return (
    <section className="page">
      <h1>Scenario Loader</h1>

      {/*
        QA N-5: the resolved root (and *how* it was resolved) is the first thing
        on this page. The app no longer ships a compile-time path, so "not set"
        has to be a visible state with the fix right next to it.
      */}
      <div className="card" data-testid="spike-root-panel">
        <div className="row" style={{ justifyContent: "space-between", alignItems: "flex-start" }}>
          <div>
            <h2 style={{ margin: 0 }}>Spike root</h2>
            <p className="small" style={{ margin: "6px 0 0" }}>
              {spikeStatus.notSet ? (
                <strong data-testid="spike-root-status">not set</strong>
              ) : (
                <code data-testid="spike-root-status">{spikeStatus.text}</code>
              )}
            </p>
            <p className="muted small" data-testid="spike-root-source" style={{ margin: "4px 0 0" }}>
              resolution source: {spikeStatus.sourceLabel} · order: {SPIKE_ROOT_ORDER}
            </p>
            {spikeStatus.hint !== "" ? (
              <p className="muted small" data-testid="spike-root-hint" style={{ margin: "4px 0 0" }}>
                {spikeStatus.hint}
              </p>
            ) : null}
          </div>
          <button type="button" className="btn btn-primary" onClick={() => void chooseSpikeRoot()} disabled={busy}>
            Choose spike root…
          </button>
        </div>
      </div>

      <div className="card">
        <div className="row">
          <button type="button" className="btn btn-primary" onClick={() => void chooseManifest()} disabled={busy}>
            Choose manifest…
          </button>
          <button type="button" className="btn" onClick={() => void openBundled("client-scenario.yaml")} disabled={busy}>
            Load bundled TASK-I0.1-001 manifest
          </button>
          <button type="button" className="btn" onClick={() => void openBundled(FIXTURE_002)} disabled={busy}>
            Load bundled TASK-I0.1-002 fixture
          </button>
          <button type="button" className="btn" onClick={() => void openBundled(FIXTURE_INVALID)} disabled={busy}>
            Load invalid fixture
          </button>
          <button type="button" className="btn" onClick={() => void rescan(null)} disabled={busy}>
            Rescan adapters
          </button>
          <button
            type="button"
            className="btn"
            onClick={() => {
              setManifest(null);
              setManifestError(null);
              setResults({});
              setSelected(null);
              setNotice(null);
            }}
            disabled={busy}
          >
            Clear loaded manifest
          </button>
        </div>
        <p className="muted small" style={{ marginBottom: 0 }}>
          Registered adapters: {adapters.length === 0 ? "none" : adapters.join(", ")}. Any other task resolves to
          ADAPTER_UNAVAILABLE — the Harness never prints a PASS it did not execute.
        </p>
        <p className="muted small" data-testid="outcome-legend" style={{ marginBottom: 0 }}>
          {OUTCOME_LEGEND}
        </p>
        <p className="muted small" data-testid="discovery-status" style={{ marginBottom: 0 }}>
          {discovery === null
            ? "Discovery: not scanned yet"
            : `Discovery: ${discovery.registered.join(", ") || "none"} registered · rejected: ${discovery.rejected.length} · skipped dirs: ${discovery.skipped.length}`}
        </p>
        {discovery !== null && discovery.rejected.length > 0 ? (
          <div className="error-bar" data-testid="discovery-rejected">
            {discovery.rejected.map((item) => `${item.path}: ${item.error}`).join(" · ")}
          </div>
        ) : null}
      </div>

      {manifestError !== null ? (
        <div className="error-bar">
          {manifestError.code}
          {manifestError.field !== null ? ` at ${manifestError.field}` : ""}: {manifestError.message}
        </div>
      ) : null}

      {notice !== null ? <div className="card small muted">{notice}</div> : null}

      {manifest !== null ? (
        <>
          <div className="card">
            <div className="row" style={{ justifyContent: "space-between" }}>
              <div>
                <h2>{manifest.task_id}</h2>
                <p className="muted small" style={{ margin: 0 }}>
                  {manifest.source_path} · acceptance refs {acceptanceRefs(manifest).join(", ")} · adapter{" "}
                  {getAdapter(manifest.task_id)?.label ?? "none"}
                </p>
              </div>
              <button type="button" className="btn" onClick={() => void runAll()} disabled={busy}>
                Run all scenarios
              </button>
            </div>
          </div>

          <div className="card">
            <table className="grid-table">
              <thead>
                <tr>
                  <th>scenario_id</th>
                  <th>acceptance_ref</th>
                  <th>scenario_mode</th>
                  <th>status</th>
                  <th />
                </tr>
              </thead>
              <tbody>
                {manifest.scenarios.map((scenario) => {
                  const result = results[scenario.scenario_id];
                  return (
                    <tr
                      key={scenario.scenario_id}
                      className={scenario.scenario_id === selected ? "selected" : ""}
                      onClick={() => setSelected(scenario.scenario_id)}
                    >
                      <td>{scenario.scenario_id}</td>
                      <td>{scenario.acceptance_ref}</td>
                      <td>{scenario.scenario_mode}</td>
                      <td>
                        <span className={statusClass(result?.status ?? "IDLE")}>
                          {result ? RESOLUTION_LABEL[result.status] : "IDLE"}
                        </span>
                        {result !== undefined && result.human_checks.length > 0 ? (
                          <span className="tag tag-needs-human" style={{ marginLeft: 6 }}>
                            +HUMAN
                          </span>
                        ) : null}
                      </td>
                      <td>
                        <button
                          type="button"
                          className="btn"
                          onClick={(event) => {
                            event.stopPropagation();
                            void runScenario(scenario);
                          }}
                          disabled={busy}
                        >
                          Run
                        </button>
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>

          {selectedScenario !== null ? (
            <div className="columns">
              <div className="card">
                <h2>Checklist — {selectedScenario.scenario_id}</h2>
                <p className="muted small">{selectedScenario.operation}</p>
                <h3 className="section-title">Preconditions</h3>
                <ul className="steps">
                  {selectedScenario.preconditions.map((item) => (
                    <li key={item}>{item}</li>
                  ))}
                </ul>
                <h3 className="section-title">UI steps</h3>
                <ol className="steps">
                  {selectedScenario.ui_steps.map((item) => (
                    <li key={item}>{item}</li>
                  ))}
                </ol>
                <h3 className="section-title">Expected result</h3>
                <p className="small">{selectedScenario.expected_result}</p>
                <h3 className="section-title">Failure / recovery</h3>
                <p className="small">{selectedScenario.failure_or_recovery}</p>
                <h3 className="section-title">Cleanup</h3>
                <ul className="steps">
                  {selectedScenario.cleanup_steps.map((item) => (
                    <li key={item}>{item}</li>
                  ))}
                </ul>
              </div>
              <div className="card">
                <h2>Result</h2>
                {selectedResult === undefined ? (
                  <p className="muted small">Not run in this session.</p>
                ) : (
                  <>
                    <div className="row" style={{ marginBottom: 10 }}>
                      <span className={statusClass(selectedResult.status)}>{RESOLUTION_LABEL[selectedResult.status]}</span>
                      <span className="tag">{selectedResult.adapter ?? "no adapter"}</span>
                      {selectedResult.human_checks.length > 0 ? (
                        <span className="tag tag-needs-human" data-testid="needs-human-chip">
                          NEEDS_HUMAN × {selectedResult.human_checks.length}
                        </span>
                      ) : null}
                    </div>
                    <dl className="kv">
                      <dt>expected</dt>
                      <dd>{selectedResult.expected}</dd>
                      <dt>actual</dt>
                      <dd data-testid="result-actual">{selectedResult.actual}</dd>
                      <dt>error</dt>
                      <dd>{selectedResult.error ?? "—"}</dd>
                      <dt>resolution</dt>
                      <dd>
                        {RESOLUTION_LABEL[selectedResult.status]} — not a client PASS; the client report owns PASS.
                      </dd>
                    </dl>
                    {selectedResult.human_checks.length > 0 ? (
                      <div data-testid="human-checks">
                        <h3 className="section-title">Still needs a human in the real window</h3>
                        <ul className="steps">
                          {selectedResult.human_checks.map((item) => (
                            <li key={item}>{item}</li>
                          ))}
                        </ul>
                      </div>
                    ) : null}
                  </>
                )}
                <div className="row" style={{ marginTop: 12 }}>
                  <button type="button" className="btn" onClick={() => void runScenario(selectedScenario)} disabled={busy}>
                    Run selected
                  </button>
                </div>
              </div>
            </div>
          ) : null}
        </>
      ) : null}

      <div className="card" data-testid="evidence-panel">
        <div className="row" style={{ justifyContent: "space-between", marginBottom: 8 }}>
          <h2 style={{ margin: 0 }}>Evidence bundle</h2>
          <div className="row">
            <button type="button" className="btn" onClick={() => void chooseArtifacts()} disabled={busy}>
              Choose screenshots / recordings…
            </button>
            <button type="button" className="btn btn-primary" onClick={() => void exportEvidence()} disabled={busy}>
              Export evidence bundle…
            </button>
          </div>
        </div>
        <p className="muted small" style={{ marginTop: 0 }}>
          Runs persisted this session: {records.length}. The Harness cannot capture screenshots or recordings itself —
          it copies the files you select verbatim into <code>&lt;folder&gt;/evidence/</code> next to{" "}
          <code>run-metadata.json</code>.
        </p>
        {savedPaths.length > 0 ? (
          <p className="muted small" data-testid="saved-paths">
            Run metadata on disk: {savedPaths.join(", ")}
          </p>
        ) : (
          <p className="muted small">No run metadata written yet — run a scenario first.</p>
        )}
        <p className="muted small" data-testid="artifact-paths">
          Verifier-supplied files: {artifactPaths.length === 0 ? "none selected" : artifactPaths.join(", ")}
        </p>
        {exportReport !== null ? (
          <div data-testid="export-report">
            <dl className="kv">
              <dt>folder</dt>
              <dd>{exportReport.destination}</dd>
              <dt>metadata</dt>
              <dd>{exportReport.metadata_path}</dd>
              <dt>copied</dt>
              <dd>
                {exportReport.copied.length === 0
                  ? "no files copied"
                  : exportReport.copied.map((item) => `${item.source} -> ${item.target}`).join(" · ")}
              </dd>
              <dt>skipped</dt>
              <dd>{exportReport.skipped.length === 0 ? "—" : exportReport.skipped.join(" · ")}</dd>
            </dl>
            <p className="muted small">{exportReport.note}</p>
          </div>
        ) : null}
      </div>

      <div className="card">
        <div className="row" style={{ justifyContent: "space-between", marginBottom: 8 }}>
          <h2 style={{ margin: 0 }}>Logs</h2>
          <div className="row">
            <button type="button" className="btn" onClick={() => void openLogs()}>
              Open logs
            </button>
            <button
              type="button"
              className="btn"
              onClick={() => {
                setLogLines(null);
                setLogPath(null);
              }}
            >
              Hide logs
            </button>
          </div>
        </div>
        <p className="muted small" style={{ marginTop: 0 }}>
          Source: {logPath ?? "—"} (redacted twice: Rust before IPC, UI before render)
        </p>
        {violation !== null ? <div className="error-bar">redaction violation: {violation}</div> : null}
        {logLines !== null ? (
          <pre className="pre" data-testid="log-panel">
            {logLines.length === 0 ? "<log file is empty>" : logLines.join("\n")}
          </pre>
        ) : (
          <p className="muted small">Log panel hidden.</p>
        )}
      </div>
    </section>
  );
}
