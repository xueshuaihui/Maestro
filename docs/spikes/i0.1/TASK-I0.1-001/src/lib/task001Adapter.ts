/**
 * The only adapter this Harness build owns: TASK-I0.1-001.
 *
 * Every handler touches a real component through the host bridge — the build
 * identity of the running `.app`, the live daemon child process, the bundled
 * manifests, the ADR/platform matrix on disk. Nothing is stubbed.
 */

import type { AdapterContext, AdapterOutcome, ScenarioAdapter } from "./adapters";
import { formatBuildBadge } from "./buildInfo";
import type { DaemonStatus } from "./host";
import { loadManifest, type ManifestScenario } from "./manifest";

export const TASK_001_ID = "TASK-I0.1-001";
export const EXPECTED_BUNDLE_ID = "com.maestro.spike.i0.1-001";

function pass(actual: string, artifacts: string[] = []): AdapterOutcome {
  return { status: "PASS", actual, error: null, artifacts };
}

function fail(actual: string, error: string): AdapterOutcome {
  return { status: "FAIL", actual, error, artifacts: [] };
}

function block(actual: string, error: string): AdapterOutcome {
  return { status: "BLOCKED", actual, error, artifacts: [] };
}

function describeDaemon(status: DaemonStatus): string {
  const pid = status.pid === null ? "pid=null" : `pid=${status.pid}`;
  const age = status.heartbeat_age_ms === null ? "age=unknown" : `age=${status.heartbeat_age_ms}ms`;
  const beat = status.last_heartbeat_utc ?? "none";
  return `state=${status.state} ${pid} ${age} last_heartbeat=${beat} reason="${status.reason}"`;
}

async function runScenario01(context: AdapterContext): Promise<AdapterOutcome> {
  const info = await context.host.buildInfo();
  const badge = formatBuildBadge(info);
  const shaOk = info.git_sha.length >= 7 && info.git_sha !== "unknown";
  const idOk = info.bundle_id === EXPECTED_BUNDLE_ID;
  const actual = [
    badge,
    `bundle_id=${info.bundle_id}`,
    `app_path=${info.app_path ?? "<not a bundled .app>"}`,
    `built_at_utc=${info.built_at_utc}`,
    `data_dir=${info.data_dir}`,
  ].join(" | ");

  if (!shaOk) return fail(actual, `git_sha is not resolvable (${info.git_sha})`);
  if (!idOk) return fail(actual, `bundle_id ${info.bundle_id} != ${EXPECTED_BUNDLE_ID}`);
  const artifacts = info.app_path ? [`app=${info.app_path}`] : [];
  return pass(`${actual} | installation path resolvable=${info.app_path !== null}`, artifacts);
}

async function runScenario02(context: AdapterContext): Promise<AdapterOutcome> {
  let status = await context.host.daemonStatus();
  const actions: string[] = [`initial ${describeDaemon(status)}`];
  if (status.state !== "RUNNING") {
    status = await context.host.startDaemon();
    actions.push(`startDaemon -> ${describeDaemon(status)}`);
  }
  await context.host.showWindow();
  actions.push("showWindow dispatched");
  const actual = actions.join(" | ");
  if (status.state !== "RUNNING" || status.pid === null) {
    return fail(actual, `daemon is ${status.state} (${status.reason})`);
  }
  return pass(actual, [status.heartbeat_path, status.log_path]);
}

async function runScenario03(context: AdapterContext): Promise<AdapterOutcome> {
  const path = await context.host.bundledManifestPath("client-scenario.yaml");
  const loaded = await loadManifest(context.host, path);
  if (!loaded.ok) return fail(`load ${path} failed`, `${loaded.error.code}: ${loaded.error.message}`);
  const manifest = loaded.manifest;
  const ids = manifest.scenarios.map((scenario) => scenario.scenario_id).join(", ");
  const refs = manifest.scenarios.map((scenario) => scenario.acceptance_ref).join(", ");
  const actual = `loaded ${manifest.task_id} from ${manifest.source_path} | rows=${manifest.scenarios.length} | scenario_ids=[${ids}] | acceptance_refs=[${refs}]`;
  if (manifest.task_id !== TASK_001_ID) return fail(actual, `manifest task_id ${manifest.task_id} != ${TASK_001_ID}`);
  if (manifest.scenarios.length !== 4) return fail(actual, `expected 4 scenarios, got ${manifest.scenarios.length}`);
  return pass(actual, [manifest.source_path]);
}

async function runScenario04(context: AdapterContext): Promise<AdapterOutcome> {
  const [matrix, adr] = await Promise.all([
    context.host.readPlatformMatrix(),
    context.host.readAdr(),
  ]);
  const checks: Array<[string, boolean]> = [
    ["matrix:macos", /os_name:\s*macOS/i.test(matrix)],
    ["matrix:26.6.2", matrix.includes("26.6.2")],
    ["matrix:x86_64", matrix.includes("x86_64")],
    ["matrix:ad-hoc", /signing:\s*ad-hoc/.test(matrix)],
    ["matrix:notarized-false", /notarized:\s*(false|no)/i.test(matrix)],
    ["adr:status-draft", /status:\s*Draft/i.test(adr)],
    ["adr:signing", /ad-hoc/.test(adr)],
    ["adr:apple-silicon-not-tested", /apple silicon/i.test(adr)],
  ];
  const missing = checks.filter(([, ok]) => !ok).map(([name]) => name);
  const actual = `matrix_bytes=${matrix.length} adr_bytes=${adr.length} checks=${checks
    .map(([name, ok]) => `${name}:${ok ? "ok" : "missing"}`)
    .join(",")}`;
  if (missing.length > 0) return fail(actual, `ADR/platform matrix missing: ${missing.join(",")}`);
  return pass(actual, ["adr/ADR-SPIKE-001-desktop-shell-platform.md", "adr/platform-behavior-matrix.yaml"]);
}

const handlers: Record<string, (context: AdapterContext) => Promise<AdapterOutcome>> = {
  "AC-01": runScenario01,
  "AC-02": runScenario02,
  "AC-03": runScenario03,
  "AC-04": runScenario04,
};

export function createTask001Adapter(): ScenarioAdapter {
  return {
    taskId: TASK_001_ID,
    label: "desktop shell",
    describe: () =>
      "show window, read build identity, daemon start/stop/status, read bundled manifest, read ADR",
    async run(scenario: ManifestScenario, context: AdapterContext): Promise<AdapterOutcome> {
      if (!scenario.scenario_id.startsWith("CLIENT-TASK-I0.1-001-")) {
        return block(
          `scenario ${scenario.scenario_id} is not owned by ${TASK_001_ID}`,
          `ADAPTER_SCOPE_VIOLATION: ${scenario.scenario_id}`,
        );
      }
      const handler = handlers[scenario.acceptance_ref];
      if (!handler) {
        return block(
          `no handler for acceptance_ref=${scenario.acceptance_ref}`,
          `ADAPTER_SCENARIO_UNMAPPED: ${scenario.scenario_id}`,
        );
      }
      return handler(context);
    },
  };
}
