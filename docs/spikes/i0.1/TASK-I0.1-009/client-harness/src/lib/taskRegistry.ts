/**
 * Semantic acceptance-set checks (QA-4).
 *
 * The frozen client-validation schema only constrains `acceptance_ref` to
 * `^AC-[0-9]{2}$`, so a *shaped* but non-existent ref such as `AC-99` passes a
 * format-only validator, and a descriptor may bind a key that the task does not
 * own. The authority for a task's acceptance set is the repo task registry
 * (`docs/tasks/tasks.yaml`), which the Harness resolves relative to the live
 * spike root (`<spike-root>/../../tasks/tasks.yaml`).
 *
 * Rules:
 *  - a ref outside `^AC-[0-9]{2}$` is always rejected (`AC_REF_INVALID`);
 *  - a ref that the task's registry entry does not declare is rejected
 *    (`AC_REF_NOT_IN_TASK`);
 *  - when the registry cannot be read or does not contain the task, the check
 *    fails closed with `AC_SET_UNVERIFIED` — it is never silently accepted.
 */

import { load as parseYaml } from "js-yaml";

export const AC_REF_PATTERN = /^AC-[0-9]{2}$/;

export type AcSetSource = "registry" | "unknown";

export type AcceptanceSetState =
  | { state: "verified"; task_id: string; refs: string[]; path: string }
  | { state: "unverified"; task_id: string; reason: string; path: string };

export type AcceptanceRefVerdict =
  | { ok: true; ref: string; task_id: string }
  | { ok: false; code: "AC_REF_INVALID" | "AC_REF_NOT_IN_TASK" | "AC_SET_UNVERIFIED"; message: string };

/** `<spike-root>/../../tasks/tasks.yaml`, as documented in DOC-045. */
export function registryPathFor(spikeRoot: string): string {
  const root = spikeRoot.replace(/\/+$/, "");
  return `${root}/../../tasks/tasks.yaml`;
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

/**
 * `docs/tasks/tasks.yaml` declares `acceptance_criteria_items` per task and the
 * AC ids are positional (`AC-01` … `AC-NN`), which the repository contract test
 * (`tests/test_client_validation_contracts.py`) also enforces.
 */
export function parseAcceptanceSets(text: string): Map<string, string[]> {
  const document = parseYaml(text);
  if (!isRecord(document) || !Array.isArray(document["tasks"])) {
    throw new Error("TASK_REGISTRY_INVALID: expected a `tasks:` list");
  }
  const sets = new Map<string, string[]>();
  for (const task of document["tasks"]) {
    if (!isRecord(task)) continue;
    const taskId = task["task_id"];
    if (typeof taskId !== "string" || taskId.trim() === "") continue;
    const items = task["acceptance_criteria_items"];
    const count = Array.isArray(items) ? items.length : 0;
    sets.set(
      taskId,
      Array.from({ length: count }, (_, index) => `AC-${String(index + 1).padStart(2, "0")}`),
    );
  }
  return sets;
}

/** Pure check, so it can be unit-tested without a host or a filesystem. */
export function checkAcceptanceRef(ref: string, state: AcceptanceSetState): AcceptanceRefVerdict {
  if (!AC_REF_PATTERN.test(ref)) {
    return {
      ok: false,
      code: "AC_REF_INVALID",
      message: `AC_REF_INVALID: ${JSON.stringify(ref)} does not match ^AC-[0-9]{2}$`,
    };
  }
  if (state.state === "unverified") {
    return {
      ok: false,
      code: "AC_SET_UNVERIFIED",
      message: `AC_SET_UNVERIFIED: ${state.task_id} (${state.reason}); refusing to accept ${ref}`,
    };
  }
  if (!state.refs.includes(ref)) {
    return {
      ok: false,
      code: "AC_REF_NOT_IN_TASK",
      message: `AC_REF_NOT_IN_TASK: ${state.task_id} declares [${state.refs.join(", ")}]; ${ref} is not one of them`,
    };
  }
  return { ok: true, ref, task_id: state.task_id };
}

export interface TaskRegistrySource {
  readTaskRegistry(root: string | null): Promise<string>;
}

/**
 * Resolve the acceptance set of one task. Never throws: an unreachable registry
 * or a task missing from it becomes an explicit `unverified` state, which the
 * callers turn into a BLOCKED / MANIFEST_INVALID outcome.
 */
export async function resolveAcceptanceSet(
  source: TaskRegistrySource,
  spikeRoot: string | null,
  taskId: string,
): Promise<AcceptanceSetState> {
  if (spikeRoot === null || spikeRoot.trim() === "") {
    return {
      state: "unverified",
      task_id: taskId,
      reason: "no spike root resolved yet, so <spike-root>/../../tasks/tasks.yaml is unknown",
      path: "<unresolved>",
    };
  }
  const path = registryPathFor(spikeRoot);
  let text: string;
  try {
    text = await source.readTaskRegistry(spikeRoot);
  } catch (error) {
    const cause = error instanceof Error ? error.message : String(error);
    return {
      state: "unverified",
      task_id: taskId,
      reason: `registry unreadable (${cause})`,
      path,
    };
  }
  let sets: Map<string, string[]>;
  try {
    sets = parseAcceptanceSets(text);
  } catch (error) {
    const cause = error instanceof Error ? error.message : String(error);
    return { state: "unverified", task_id: taskId, reason: `registry unparseable (${cause})`, path };
  }
  const refs = sets.get(taskId);
  if (refs === undefined) {
    return {
      state: "unverified",
      task_id: taskId,
      reason: `${taskId} is not declared in the task registry`,
      path,
    };
  }
  return { state: "verified", task_id: taskId, refs, path };
}
