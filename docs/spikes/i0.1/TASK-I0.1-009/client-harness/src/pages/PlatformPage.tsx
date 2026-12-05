import { useCallback, useEffect, useState } from "react";
import type { ReactElement } from "react";

import { checkGateBinding, type BindingResult } from "../lib/gateBinding";
import type {
  HostBridge,
  MacosRegressionStatus,
  PlatformSelfTest,
  PortingProvenance,
} from "../lib/host";
import { parsePlatformMatrix, type PlatformView } from "../lib/platformMatrix";

function errorText(cause: unknown): string {
  return cause instanceof Error ? cause.message : String(cause);
}

export function PlatformPage({ host, buildSha }: { host: HostBridge; buildSha?: string }): ReactElement {
  const [view, setView] = useState<PlatformView | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [opened, setOpened] = useState<string | null>(null);
  const [selfTest, setSelfTest] = useState<PlatformSelfTest | null>(null);
  const [provenance, setProvenance] = useState<PortingProvenance | null>(null);
  const [regression, setRegression] = useState<MacosRegressionStatus | null>(null);
  const [expectedSha, setExpectedSha] = useState("");
  const [binding, setBinding] = useState<BindingResult | null>(null);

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
    void host
      .macosRegressionStatus()
      .then(setRegression)
      .catch((cause: unknown) => setError(`regression status failed: ${errorText(cause)}`));
  }, [refresh, host]);

  const openAdr = useCallback(async () => {
    try {
      const path = await host.openAdr();
      setOpened(path);
      setError(null);
    } catch (cause) {
      setError(`open_adr failed: ${errorText(cause)}`);
    }
  }, [host]);

  const runSelfTest = useCallback(async () => {
    try {
      setSelfTest(await host.platformSelfTest());
      setError(null);
    } catch (cause) {
      setError(`platform_self_test failed: ${errorText(cause)}`);
    }
  }, [host]);

  const refreshProvenance = useCallback(async () => {
    try {
      const result = await host.portingProvenance();
      setProvenance(result);
      setRegression(result.macos_regression);
      setError(null);
    } catch (cause) {
      setError(`PROVENANCE_NOT_FOUND: ${errorText(cause)}`);
    }
  }, [host]);

  const refreshRegression = useCallback(async () => {
    try {
      setRegression(await host.macosRegressionStatus());
      setError(null);
    } catch (cause) {
      setError(`REGRESSION_STATUS_NOT_FOUND: ${errorText(cause)}`);
    }
  }, [host]);

  const check = useCallback(() => {
    setBinding(checkGateBinding(buildSha ?? "", expectedSha));
  }, [buildSha, expectedSha]);

  const probes = selfTest
    ? [
        selfTest.process_liveness,
        selfTest.parent_watchdog,
        selfTest.data_dir,
        selfTest.atomic_replace,
      ]
    : [];

  return (
    <section className="page">
      <h1>Platform &amp; Limitations</h1>

      <div className="card">
        <div className="row" style={{ justifyContent: "space-between" }}>
          <p className="muted small" style={{ margin: 0 }}>
            Source: adr/platform-behavior-matrix.yaml · matrix date {view?.raw ?? "—"} · ADR-009 status Draft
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

      <div className="card">
        <h2>Porting &amp; Regression</h2>
        <div className="row">
          <button type="button" className="btn btn-primary" onClick={() => void runSelfTest()}>
            Run platform self-test
          </button>
          <button type="button" className="btn" onClick={() => void refreshProvenance()}>
            Refresh provenance
          </button>
          <button type="button" className="btn" onClick={() => void refreshRegression()}>
            Refresh regression status
          </button>
        </div>
        {provenance !== null ? (
          <dl className="kv">
            <dt>baseline</dt>
            <dd>{provenance.baseline}</dd>
            <dt>001 git diff exit</dt>
            <dd>{provenance.diff_exit_code} (files: {provenance.diff_file_count})</dd>
            <dt>001 tree sha</dt>
            <dd>{provenance.source_tree_sha}</dd>
            <dt>attestation</dt>
            <dd>{provenance.attestation_found ? provenance.attestation_path : "PROVENANCE_NOT_FOUND"}</dd>
          </dl>
        ) : null}
        {probes.length > 0 ? (
          <dl className="kv">
            {probes.map((probe) => (
              <div key={probe.name} style={{ display: "contents" }}>
                <dt>
                  {probe.name}: {probe.ok ? "PASS" : "FAIL"}
                </dt>
                <dd>
                  {probe.value} — {probe.detail}
                </dd>
              </div>
            ))}
          </dl>
        ) : null}
        <p className="muted small">
          macOS regression: {regression?.status ?? "UNSUPPORTED"} —{" "}
          {regression?.reason ?? "machine A has not dispatched an independent verifier on this PR head SHA"}
          {regression?.run_id ? ` (run: ${regression.run_id}, sha: ${regression.tested_commit_sha})` : ""}
          {regression ? ` Dispatcher: ${regression.dispatcher}` : ""}
        </p>
      </div>

      <div className="card">
        <h2>Client Gate binding</h2>
        <div className="row">
          <label htmlFor="expected-head-sha">Expected PR Head SHA</label>
          <input
            id="expected-head-sha"
            aria-label="Expected PR Head SHA"
            value={expectedSha}
            onChange={(event) => setExpectedSha(event.target.value)}
            placeholder="40 hex characters"
          />
          <button type="button" className="btn btn-primary" onClick={check}>
            Check binding
          </button>
        </div>
        {binding !== null ? (
          <div className={binding.match ? "kv" : "error-bar"}>
            {binding.reason} — build {binding.buildSha} vs expected {binding.expectedSha}
          </div>
        ) : null}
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
            ADR: adr/ADR-009-cross-platform-harness.md (Draft). The formal ADR is written by TASK-I0.1-008;
            Tech Lead signs; this task never self-signs.
          </p>
        </div>
      ) : null}
    </section>
  );
}
