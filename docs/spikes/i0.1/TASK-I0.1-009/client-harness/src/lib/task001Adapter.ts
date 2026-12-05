/**
 * The built-in adapter for TASK-I0.1-001 (the Harness Foundation itself).
 *
 * Every handler touches a real component through the host bridge — the build
 * identity of the running `.app`, the live daemon child process, the bundled
 * manifests, the ADR/platform matrix on disk. Nothing is stubbed.
 *
 * Provenance rules (DOC-044 §7-8, finding F-2):
 *  - a handler returns `HARNESS_OBSERVED` only for a side effect it actually
 *    read from the OS/filesystem (bundle present at a resolved path, daemon pid
 *    alive with an advancing heartbeat, manifest parsed, files compared);
 *  - every GUI-only claim of the same scenario is listed in `human_checks`, so
 *    no result can be mistaken for a client PASS;
 *  - `PASS` is not in the vocabulary at all.
 *
 * Scope (CR nit): this file is the **TASK-I0.1-001 adapter only**. It stays
 * registered in the 009 harness so the 001 fixtures remain runnable, but its
 * AC-01 handler compares against the *001* bundle id and refuses with an
 * explicit `ADAPTER_UNAVAILABLE: TASK-I0.1-001` when it detects that it is
 * running inside the 009 harness build — never a misleading FAIL.
 */

import type { AdapterContext, AdapterOutcome, ScenarioAdapter } from "./adapters";
import { formatBuildBadge, type BuildInfo } from "./buildInfo";
import type { DaemonStatus } from "./host";
import { loadManifest, type ManifestScenario } from "./manifest";
import { resolveAcceptanceSet } from "./taskRegistry";

export const TASK_001_ID = "TASK-I0.1-001";
/**
 * Bundle identifier of the *001 fixture* build this adapter understands.
 * It is a 001 constant, never a 009 value: pointing AC-01 at the 009 bundle id
 * would make the check tautological. See `HARNESS_BUNDLE_ID` below — when the
 * adapter runs inside the 009 harness it refuses with an explicit
 * `ADAPTER_UNAVAILABLE: TASK-I0.1-001` instead of a misleading FAIL.
 */
export const TASK_001_BUNDLE_ID = "com.maestro.spike.i0.1-001";
/** This build's own bundle id (`tauri.conf.json` identifier). */
export const HARNESS_BUNDLE_ID = "com.maestro.spike.i0.1-009";

/** How long the adapter waits to prove the heartbeat actually advances. */
export const HEARTBEAT_PROBE_MS = 1_200;

function observed(
  actual: string,
  artifacts: string[],
  humanChecks: string[],
): AdapterOutcome {
  return {
    status: "HARNESS_OBSERVED",
    actual,
    error: null,
    artifacts,
    human_checks: humanChecks,
  };
}

function fail(actual: string, error: string): AdapterOutcome {
  return { status: "FAIL", actual, error, artifacts: [], human_checks: [] };
}

function block(actual: string, error: string): AdapterOutcome {
  return { status: "BLOCKED", actual, error, artifacts: [], human_checks: [] };
}

function describeDaemon(status: DaemonStatus): string {
  const pid = status.pid === null ? "pid=null" : `pid=${status.pid}`;
  const age = status.heartbeat_age_ms === null ? "age=unknown" : `age=${status.heartbeat_age_ms}ms`;
  const beat = status.last_heartbeat_utc ?? "none";
  return `state=${status.state} ${pid} ${age} last_heartbeat=${beat} reason="${status.reason}"`;
}

const INSTALL_HUMAN_CHECKS = [
  "double-click the installed .app in Finder and pass the Gatekeeper first-launch prompt (see evidence/summary.md; the ad-hoc build is rejected by spctl)",
  "read the main window title and the Build badge in the real window",
  "open About from the app menu and compare version / git_sha / bundle_id / built_at_utc on screen",
  "confirm Finder 显示简介 shows version 0.1.0",
];

function describeStat(stat: {
  exists: boolean;
  is_dir: boolean;
  is_file: boolean;
  size_bytes: number | null;
  modified_unix_ms: number | null;
  sha256: string | null;
  hash_note: string | null;
}): string {
  return [
    `exists=${stat.exists}`,
    `is_dir=${stat.is_dir}`,
    `is_file=${stat.is_file}`,
    `size_bytes=${stat.size_bytes ?? "n/a"}`,
    `mtime_ms=${stat.modified_unix_ms ?? "n/a"}`,
    `sha256=${stat.sha256 ?? "n/a"}`,
    stat.hash_note === null ? "" : `hash_note="${stat.hash_note}"`,
  ]
    .filter((part) => part !== "")
    .join(" ");
}

/** Expected bundle id per task, so AC-01 never compares against a literal. */
const TASK_BUNDLE_IDS: Record<string, string> = {
  [TASK_001_ID]: TASK_001_BUNDLE_ID,
};

function bundleIdForTask(taskId: string, info: BuildInfo): string {
  return TASK_BUNDLE_IDS[taskId] ?? info.bundle_id;
}

async function runScenario01(context: AdapterContext): Promise<AdapterOutcome> {
  const info = await context.host.buildInfo();
  const badge = formatBuildBadge(info);
  const shaOk = info.git_sha.length >= 7 && info.git_sha !== "unknown";
  const expectedBundleId = bundleIdForTask(context.manifestTaskId, info);
  const idOk = info.bundle_id === expectedBundleId;
  const actual = [
    badge,
    `bundle_id=${info.bundle_id}`,
    `app_path=${info.app_path ?? "<not a bundled .app>"}`,
    `built_at_utc=${info.built_at_utc}`,
    `data_dir=${info.data_dir}`,
  ].join(" | ");

  if (!shaOk) return fail(actual, `git_sha is not resolvable (${info.git_sha})`);
  // Running inside the 009 harness: the 001 adapter cannot prove 001 install
  // claims here (different bundle id, different resources). Refuse explicitly
  // instead of emitting a misleading FAIL against the wrong identity.
  if (info.bundle_id === HARNESS_BUNDLE_ID && info.bundle_id !== expectedBundleId) {
    return block(
      actual,
      `ADAPTER_UNAVAILABLE: ${TASK_001_ID} — this build is the 009 harness (bundle_id=${HARNESS_BUNDLE_ID}); the 001 adapter only proves claims on a ${TASK_001_BUNDLE_ID} fixture build. No 001 scenario was executed.`,
    );
  }
  if (!idOk) return fail(actual, `bundle_id ${info.bundle_id} != ${expectedBundleId}`);
  // AC-01 is an install/launch claim: without a resolved .app on disk there is
  // nothing installed to launch, and the honest outcome is FAIL, not observed.
  if (info.app_path === null) {
    return fail(
      `${actual} | installation path resolvable=false`,
      "no .app bundle could be resolved from the running executable (not an installed app)",
    );
  }

  // N-4: "the bundle exists" must be an actual stat of the bundle directory and
  // of the executable inside it — not a hard-coded `true`.
  const bundleStat = await context.host.statPath(info.app_path);
  const executablePath = info.executable_path;
  const executableStat =
    executablePath === null ? null : await context.host.statPath(executablePath);
  const statDetail = [
    `installation path resolvable=true`,
    `bundle_stat(${bundleStat.resolved}): ${describeStat(bundleStat)}`,
    executableStat === null || executablePath === null
      ? "executable_stat: <executable path unresolved>"
      : `executable_stat(${executableStat.resolved}): ${describeStat(executableStat)}`,
  ].join(" | ");
  const artifacts = [`app=${info.app_path}`];
  if (executablePath !== null) artifacts.push(`executable=${executablePath}`);

  if (!bundleStat.exists || !bundleStat.is_dir) {
    return fail(`${actual} | ${statDetail}`, `the .app bundle is not a directory on disk (${info.app_path})`);
  }
  if (executableStat === null || !executableStat.exists || !executableStat.is_file) {
    return fail(`${actual} | ${statDetail}`, `the executable inside the bundle is not a file on disk (${executablePath ?? "<unresolved>"})`);
  }
  if (executableStat.size_bytes === null || executableStat.size_bytes <= 0) {
    return fail(`${actual} | ${statDetail}`, "the executable inside the bundle is empty");
  }
  return observed(`${actual} | ${statDetail}`, artifacts, INSTALL_HUMAN_CHECKS);
}

const DAEMON_HUMAN_CHECKS = [
  "red close button / ⌘W hides the window and leaves the process + daemon alive",
  "tray menu contains exactly Show Window / Daemon Status / Quit",
  "Kill Daemon turns the badge to STOPPED with the last heartbeat and reason",
  "Start Daemon produces a different pid",
  "the three-button active-task modal (Cancel / Keep running in background / Stop task and quit)",
];

async function runScenario02(context: AdapterContext): Promise<AdapterOutcome> {
  let status = await context.host.daemonStatus();
  const actions: string[] = [`initial ${describeDaemon(status)}`];
  if (status.state !== "RUNNING") {
    status = await context.host.startDaemon();
    actions.push(`startDaemon -> ${describeDaemon(status)}`);
  }
  if (status.state !== "RUNNING" || status.pid === null) {
    await context.host.showWindow();
    actions.push("showWindow dispatched");
    return fail(actions.join(" | "), `daemon is ${status.state} (${status.reason})`);
  }

  // A single status read only proves "a daemon answers once". Prove liveness by
  // re-reading after a beat: the pid must stay and the heartbeat must advance.
  await context.sleep(HEARTBEAT_PROBE_MS);
  const later = await context.host.daemonStatus();
  actions.push(`after ${HEARTBEAT_PROBE_MS}ms ${describeDaemon(later)}`);
  await context.host.showWindow();
  actions.push("showWindow dispatched");

  if (later.state !== "RUNNING" || later.pid !== status.pid) {
    return fail(actions.join(" | "), `daemon changed state/pid: ${status.pid} -> ${later.pid} (${later.state})`);
  }
  if (later.last_heartbeat_utc === null || later.last_heartbeat_utc === status.last_heartbeat_utc) {
    return fail(
      actions.join(" | "),
      `heartbeat did not advance (${status.last_heartbeat_utc} -> ${later.last_heartbeat_utc})`,
    );
  }
  return observed(actions.join(" | "), [status.heartbeat_path, status.log_path], DAEMON_HUMAN_CHECKS);
}

const MANIFEST_HUMAN_CHECKS = [
  "Choose manifest… through the native file picker on the repo path",
  "read the 4-row scenario table and the result panel in the real window",
  "load the TASK-I0.1-002 fixture and confirm the UI shows ADAPTER_UNAVAILABLE, not PASS",
  "load the invalid fixture and the missing path, and read the red error bars",
  "scroll the Open logs panel and confirm no secret and no full home path is shown",
];

async function runScenario03(context: AdapterContext): Promise<AdapterOutcome> {
  const path = await context.host.bundledManifestPath("client-scenario.yaml");
  const loaded = await loadManifest(context.host, path, {
    resolveAcceptanceSet: (taskId: string) =>
      resolveAcceptanceSet(context.host, context.spikeRoot, taskId),
  });
  if (!loaded.ok) return fail(`load ${path} failed`, `${loaded.error.code}: ${loaded.error.message}`);
  const manifest = loaded.manifest;
  const ids = manifest.scenarios.map((scenario) => scenario.scenario_id).join(", ");
  const refs = manifest.scenarios.map((scenario) => scenario.acceptance_ref).join(", ");
  const actual = `loaded ${manifest.task_id} from ${manifest.source_path} | rows=${manifest.scenarios.length} | scenario_ids=[${ids}] | acceptance_refs=[${refs}]`;
  if (manifest.task_id !== TASK_001_ID) return fail(actual, `manifest task_id ${manifest.task_id} != ${TASK_001_ID}`);
  if (manifest.scenarios.length !== 4) return fail(actual, `expected 4 scenarios, got ${manifest.scenarios.length}`);
  return observed(actual, [manifest.source_path], MANIFEST_HUMAN_CHECKS);
}

const ADR_HUMAN_CHECKS = [
  "Platform & Limitations page vs the ADR file, item by item, in the real window",
  "Open ADR from the page and compare the Environment and Known Limitations sections",
];

async function runScenario04(context: AdapterContext): Promise<AdapterOutcome> {
  const [matrix, adr] = await Promise.all([context.host.readPlatformMatrix(), context.host.readAdr()]);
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
  return observed(
    actual,
    ["adr/ADR-SPIKE-001-desktop-shell-platform.md", "adr/platform-behavior-matrix.yaml"],
    ADR_HUMAN_CHECKS,
  );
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
