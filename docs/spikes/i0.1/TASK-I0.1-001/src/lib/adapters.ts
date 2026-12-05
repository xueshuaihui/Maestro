/**
 * Scenario Adapter dispatch.
 *
 * The Harness NEVER fabricates a result. If a manifest belongs to a task whose
 * adapter is not registered in this build (e.g. TASK-I0.1-002..007, whose
 * adapters live in their own write scope per DOC-044 §9), dispatch returns
 * `ADAPTER_UNAVAILABLE: <task>` and the UI renders it as such.
 */

import type { HostBridge } from "./host";
import type { ManifestScenario } from "./manifest";

export type OutcomeStatus = "PASS" | "FAIL" | "BLOCKED";

export interface AdapterOutcome {
  status: OutcomeStatus;
  /** What really happened, quoting observed values (pid, sha, ids, errors). */
  actual: string;
  error: string | null;
  artifacts: string[];
}

export interface AdapterContext {
  host: HostBridge;
  /** Task id of the loaded manifest, so adapters can refuse foreign manifests. */
  manifestTaskId: string;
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
}

const registry = new Map<string, ScenarioAdapter>();

export function registerAdapter(adapter: ScenarioAdapter): void {
  registry.set(adapter.taskId, adapter);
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
  };
}

export async function dispatchScenario(
  host: HostBridge,
  taskId: string,
  scenario: ManifestScenario,
): Promise<DispatchResult> {
  const adapter = getAdapter(taskId);
  if (!adapter) return adapterUnavailable(taskId, scenario);

  try {
    const outcome = await adapter.run(scenario, { host, manifestTaskId: taskId });
    return {
      status: outcome.status,
      expected: scenario.expected_result,
      actual: outcome.actual,
      error: outcome.error,
      adapter: `${adapter.taskId} (${adapter.label})`,
      scenario_id: scenario.scenario_id,
      acceptance_ref: scenario.acceptance_ref,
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
    };
  }
}

/** Adapters are appended in `registerDefaultAdapters()` (src/lib/defaultAdapters.ts). */
export function readinessSummary(): string {
  const ids = registeredTaskIds();
  return ids.length === 0
    ? "no scenario adapters registered"
    : `adapters: ${ids.join(", ")}`;
}
