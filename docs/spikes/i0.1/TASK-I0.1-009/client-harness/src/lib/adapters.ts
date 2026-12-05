/**
 * Scenario Adapter dispatch.
 *
 * The Harness NEVER fabricates a result. Two vocabularies are kept strictly
 * apart (DOC-044 §7-8):
 *
 *  - `HARNESS_OBSERVED` / `NEEDS_HUMAN` are the *harness* outcomes. They say
 *    "this build observed a machine-checkable side effect" or "this claim can
 *    only be closed by a human clicking the real window". Neither is a PASS.
 *  - `PASS` is the *client report's* exclusive vocabulary and belongs to the
 *    independent `client_operation_verifier`. This module cannot emit it: the
 *    `OutcomeStatus` union below has no `PASS` member, so a harness adapter
 *    cannot even express it.
 *
 * If a manifest belongs to a task whose adapter is not registered in this build
 * (e.g. TASK-I0.1-002..007 without a descriptor, whose adapters live in their
 * own write scope per DOC-044 §9), dispatch returns
 * `ADAPTER_UNAVAILABLE: <task>` and the UI renders it as such.
 */

import type { HostBridge } from "./host";
import type { ManifestScenario } from "./manifest";

/**
 * Harness-side outcome. `PASS` is intentionally absent: only the independent
 * client report may say PASS.
 */
export type OutcomeStatus = "HARNESS_OBSERVED" | "NEEDS_HUMAN" | "FAIL" | "BLOCKED";

export interface AdapterOutcome {
  status: OutcomeStatus;
  /** What really happened, quoting observed values (pid, sha, ids, errors). */
  actual: string;
  error: string | null;
  artifacts: string[];
  /**
   * GUI-only claims this observation does NOT close. Always rendered next to the
   * outcome so `HARNESS_OBSERVED` can never be read as a client PASS.
   */
  human_checks: string[];
}

export interface AdapterContext {
  host: HostBridge;
  /** Task id of the loaded manifest, so adapters can refuse foreign manifests. */
  manifestTaskId: string;
  /** Injectable wait, so tests do not sleep in real time. */
  sleep: (ms: number) => Promise<void>;
  /**
   * The spike root the adapter discovery resolved (null when the UI has none).
   * Used to reach `<spike-root>/../../tasks/tasks.yaml` for the AC-set check.
   */
  spikeRoot: string | null;
}

export interface ScenarioAdapter {
  taskId: string;
  label: string;
  /** One-line description of the real components it touches. */
  describe(): string;
  run(scenario: ManifestScenario, context: AdapterContext): Promise<AdapterOutcome>;
}

export type DispatchStatus = OutcomeStatus | "ADAPTER_UNAVAILABLE" | "NOT_TESTED";

export interface DispatchResult {
  status: DispatchStatus;
  expected: string;
  actual: string;
  error: string | null;
  adapter: string | null;
  scenario_id: string;
  acceptance_ref: string;
  human_checks: string[];
}

export interface DispatchOptions {
  sleep?: (ms: number) => Promise<void>;
  spikeRoot?: string | null;
}

const realSleep = (ms: number): Promise<void> =>
  new Promise((resolve) => {
    setTimeout(resolve, ms);
  });

const registry = new Map<string, ScenarioAdapter>();

export function registerAdapter(adapter: ScenarioAdapter): void {
  registry.set(adapter.taskId, adapter);
}

/** Drops a previously discovered adapter (re-scan of the spike root). */
export function unregisterAdapter(taskId: string): void {
  registry.delete(taskId);
}

export function getAdapter(taskId: string): ScenarioAdapter | undefined {
  return registry.get(taskId);
}

export function registeredTaskIds(): string[] {
  return [...registry.keys()].sort();
}

/** Test hook only: keeps unit tests hermetic. */
export function resetAdapterRegistry(): void {
  registry.clear();
}

export function adapterUnavailable(
  taskId: string,
  scenario: ManifestScenario,
): DispatchResult {
  return {
    status: "ADAPTER_UNAVAILABLE",
    expected: scenario.expected_result,
    actual: `ADAPTER_UNAVAILABLE: ${taskId} — no scenario adapter is registered in this Harness build for ${taskId}. The scenario was not executed.`,
    error: `ADAPTER_UNAVAILABLE: ${taskId}`,
    adapter: null,
    scenario_id: scenario.scenario_id,
    acceptance_ref: scenario.acceptance_ref,
    human_checks: [],
  };
}

export async function dispatchScenario(
  host: HostBridge,
  taskId: string,
  scenario: ManifestScenario,
  options: DispatchOptions = {},
): Promise<DispatchResult> {
  const adapter = getAdapter(taskId);
  if (!adapter) return adapterUnavailable(taskId, scenario);

  const context: AdapterContext = {
    host,
    manifestTaskId: taskId,
    sleep: options.sleep ?? realSleep,
    spikeRoot: options.spikeRoot ?? null,
  };

  try {
    const outcome = await adapter.run(scenario, context);
    return {
      status: outcome.status,
      expected: scenario.expected_result,
      actual: outcome.actual,
      error: outcome.error,
      adapter: `${adapter.taskId} (${adapter.label})`,
      scenario_id: scenario.scenario_id,
      acceptance_ref: scenario.acceptance_ref,
      human_checks: outcome.human_checks,
    };
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    return {
      status: "FAIL",
      expected: scenario.expected_result,
      actual: `adapter threw: ${message}`,
      error: message,
      adapter: `${adapter.taskId} (${adapter.label})`,
      scenario_id: scenario.scenario_id,
      acceptance_ref: scenario.acceptance_ref,
      human_checks: [],
    };
  }
}

/** One-line legend the UI shows, so the two vocabularies cannot be conflated. */
export const OUTCOME_LEGEND =
  "HARNESS_OBSERVED = a machine-checked side effect this build observed; NEEDS_HUMAN = the claim still needs a real click by the independent client verifier. Only the client report may say PASS.";

/** Adapters are appended in `registerBuiltinAdapters()` (src/lib/defaultAdapters.ts). */
export function readinessSummary(): string {
  const ids = registeredTaskIds();
  return ids.length === 0
    ? "no scenario adapters registered"
    : `adapters: ${ids.join(", ")}`;
}
