/**
 * Scenario Manifest parsing + validation.
 *
 * A manifest is the union of two frozen schemas of the Maestro baseline:
 *  - .maestro/schemas/client-validation.schema.json (scenario_id / operation /
 *    acceptance_ref, acceptance_ref = ^AC-[0-9]{2}$)
 *  - .maestro/schemas/task-execution-plan.schema.json (scenario_mode /
 *    preconditions / ui_steps / expected_result / failure_or_recovery /
 *    cleanup_steps, plus mode_rationale for client_regression_smoke)
 *
 * The loader must never silently accept a malformed manifest, so every
 * failure is reported with a machine-readable code and an exact field path.
 */

import { load as parseYaml } from "js-yaml";

import { checkAcceptanceRef, type AcceptanceSetState } from "./taskRegistry";

export type ScenarioMode = "feature_path" | "diagnostics_path" | "client_regression_smoke";

export const SCENARIO_MODES: readonly ScenarioMode[] = [
  "feature_path",
  "diagnostics_path",
  "client_regression_smoke",
];

export interface ManifestScenario {
  scenario_id: string;
  operation: string;
  acceptance_ref: string;
  scenario_mode: ScenarioMode;
  preconditions: string[];
  ui_steps: string[];
  expected_result: string;
  failure_or_recovery: string;
  cleanup_steps: string[];
  mode_rationale?: string;
}

export interface ScenarioManifest {
  task_id: string;
  manifest_version: number;
  scenarios: ManifestScenario[];
  source_path: string;
}

export type ManifestErrorCode =
  | "MANIFEST_INVALID"
  | "MANIFEST_NOT_FOUND"
  | "MANIFEST_READ_ERROR"
  | "AC_SET_UNVERIFIED";

export interface ManifestError {
  code: ManifestErrorCode;
  field: string | null;
  message: string;
}

export type ManifestLoadResult =
  | { ok: true; manifest: ScenarioManifest }
  | { ok: false; error: ManifestError };

const ACCEPTANCE_REF = /^AC-[0-9]{2}$/;

const STRING_FIELDS = [
  "scenario_id",
  "operation",
  "acceptance_ref",
  "expected_result",
  "failure_or_recovery",
] as const;
const STRING_LIST_FIELDS = ["preconditions", "ui_steps", "cleanup_steps"] as const;

function invalid(field: string | null, message: string): ManifestLoadResult {
  return { ok: false, error: { code: "MANIFEST_INVALID", field, message } };
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function requireString(value: unknown, field: string): string | ManifestLoadResult {
  if (typeof value !== "string" || value.trim().length === 0) {
    return invalid(field, `${field} must be a non-empty string`);
  }
  return value;
}

function requireStringList(value: unknown, field: string, minItems: number): string[] | ManifestLoadResult {
  if (!Array.isArray(value) || value.length < minItems) {
    return invalid(field, `${field} must be an array with at least ${minItems} item(s)`);
  }
  for (let i = 0; i < value.length; i += 1) {
    const item: unknown = value[i];
    if (typeof item !== "string" || item.trim().length === 0) {
      return invalid(`${field}[${i}]`, `${field}[${i}] must be a non-empty string`);
    }
  }
  return value as string[];
}

function isManifestLoadResult(value: unknown): value is ManifestLoadResult {
  return isRecord(value) && "ok" in value;
}

function parseScenario(raw: unknown, index: number): ManifestScenario | ManifestLoadResult {
  const base = `scenarios[${index}]`;
  if (!isRecord(raw)) return invalid(base, `${base} must be an object`);

  const strings: Record<string, string> = {};
  for (const field of STRING_FIELDS) {
    const parsed = requireString(raw[field], `${base}.${field}`);
    if (isManifestLoadResult(parsed)) return parsed;
    strings[field] = parsed;
  }

  const lists: Record<string, string[]> = {};
  for (const field of STRING_LIST_FIELDS) {
    const parsed = requireStringList(raw[field], `${base}.${field}`, field === "ui_steps" ? 1 : 0);
    if (!Array.isArray(parsed)) return parsed;
    lists[field] = parsed;
  }

  const acceptanceRef = strings["acceptance_ref"] ?? "";
  if (!ACCEPTANCE_REF.test(acceptanceRef)) {
    return invalid(
      `${base}.acceptance_ref`,
      `${base}.acceptance_ref must match ^AC-[0-9]{2}$ (got "${acceptanceRef}")`,
    );
  }

  const mode = raw["scenario_mode"];
  if (typeof mode !== "string" || !SCENARIO_MODES.includes(mode as ScenarioMode)) {
    return invalid(
      `${base}.scenario_mode`,
      `${base}.scenario_mode must be one of ${SCENARIO_MODES.join(", ")}`,
    );
  }

  const scenario: ManifestScenario = {
    scenario_id: strings["scenario_id"] ?? "",
    operation: strings["operation"] ?? "",
    acceptance_ref: acceptanceRef,
    scenario_mode: mode as ScenarioMode,
    preconditions: lists["preconditions"] ?? [],
    ui_steps: lists["ui_steps"] ?? [],
    expected_result: strings["expected_result"] ?? "",
    failure_or_recovery: strings["failure_or_recovery"] ?? "",
    cleanup_steps: lists["cleanup_steps"] ?? [],
  };

  if (mode === "client_regression_smoke") {
    const rationale = requireString(raw["mode_rationale"], `${base}.mode_rationale`);
    if (isManifestLoadResult(rationale)) return rationale;
    scenario.mode_rationale = rationale;
  }

  return scenario;
}

export function parseManifest(text: string, sourcePath: string): ManifestLoadResult {
  let raw: unknown;
  try {
    raw = parseYaml(text);
  } catch (error) {
    return invalid("<yaml>", `YAML parse error: ${(error as Error).message}`);
  }
  if (!isRecord(raw)) return invalid("<root>", "manifest root must be a mapping");

  const taskId = requireString(raw["task_id"], "task_id");
  if (isManifestLoadResult(taskId)) return taskId;

  const version = raw["manifest_version"];
  if (version !== 1) {
    return invalid("manifest_version", `manifest_version must be 1 (got ${JSON.stringify(version)})`);
  }

  const rawScenarios = raw["scenarios"];
  if (!Array.isArray(rawScenarios) || rawScenarios.length === 0) {
    return invalid("scenarios", "scenarios must be a non-empty array");
  }

  const scenarios: ManifestScenario[] = [];
  const seen = new Set<string>();
  for (let i = 0; i < rawScenarios.length; i += 1) {
    const parsed = parseScenario(rawScenarios[i], i);
    if (isManifestLoadResult(parsed)) return parsed;
    if (seen.has(parsed.scenario_id)) {
      return invalid(`scenarios[${i}].scenario_id`, `duplicate scenario_id "${parsed.scenario_id}"`);
    }
    seen.add(parsed.scenario_id);
    scenarios.push(parsed);
  }

  return {
    ok: true,
    manifest: { task_id: taskId, manifest_version: 1, scenarios, source_path: sourcePath },
  };
}

/** Error raised by the host bridge when a manifest path cannot be read. */
export class ManifestReadError extends Error {
  readonly path: string;

  constructor(path: string, cause: string) {
    super(`MANIFEST_NOT_FOUND: ${path} (${cause})`);
    this.name = "ManifestReadError";
    this.path = path;
  }
}

export interface ManifestTextSource {
  readManifestText(path: string): Promise<string>;
}

/**
 * Semantic acceptance-set resolution (QA-4). `parseManifest` above is the
 * format layer and only knows `^AC-[0-9]{2}$`; this layer asks the repo task
 * registry what the task's real AC set is, so `AC-99` and `AC-05` (for a
 * four-AC task) are rejected instead of being shaped-valid and accepted.
 */
export interface ManifestAcceptanceResolver {
  resolveAcceptanceSet(taskId: string): Promise<AcceptanceSetState>;
}

/** Read + verify a manifest. Never throws: every failure becomes a codified error. */
export async function loadManifest(
  source: ManifestTextSource,
  path: string,
  acceptance?: ManifestAcceptanceResolver,
): Promise<ManifestLoadResult> {
  let text: string;
  try {
    text = await source.readManifestText(path);
  } catch (error) {
    const cause = error instanceof Error ? error.message : String(error);
    if (cause.includes("MANIFEST_NOT_FOUND") || cause.includes("No such file")) {
      return {
        ok: false,
        error: { code: "MANIFEST_NOT_FOUND", field: null, message: `MANIFEST_NOT_FOUND: ${path}` },
      };
    }
    return {
      ok: false,
      error: { code: "MANIFEST_READ_ERROR", field: null, message: `MANIFEST_READ_ERROR: ${cause}` },
    };
  }
  const parsed = parseManifest(text, path);
  if (!parsed.ok) return parsed;

  const state: AcceptanceSetState =
    acceptance === undefined
      ? {
          state: "unverified",
          task_id: parsed.manifest.task_id,
          reason: "no task registry resolver was configured for this caller",
          path: "<none>",
        }
      : await acceptance.resolveAcceptanceSet(parsed.manifest.task_id);

  for (const [index, scenario] of parsed.manifest.scenarios.entries()) {
    const verdict = checkAcceptanceRef(scenario.acceptance_ref, state);
    if (!verdict.ok) {
      return {
        ok: false,
        error: {
          code: verdict.code === "AC_SET_UNVERIFIED" ? "AC_SET_UNVERIFIED" : "MANIFEST_INVALID",
          field: `scenarios[${index}].acceptance_ref`,
          message: verdict.message,
        },
      };
    }
  }
  return parsed;
}

/** Distribution of acceptance refs, used to prove the 1:1 AC mapping in the UI. */
export function acceptanceRefs(manifest: ScenarioManifest): string[] {
  return manifest.scenarios.map((scenario) => scenario.acceptance_ref);
}

export function describeManifest(manifest: ScenarioManifest): string {
  return `${manifest.task_id} · ${manifest.scenarios.length} scenario(s) · ${manifest.source_path}`;
}
