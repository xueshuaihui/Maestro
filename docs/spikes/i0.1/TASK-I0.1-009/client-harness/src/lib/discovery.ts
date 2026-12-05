/**
 * Declarative per-task adapter discovery (DOC-044 §9).
 *
 * TASK-I0.1-002..007 must add scenarios and adapters **inside their own write
 * scope** and must not modify Harness Foundation source. They do that by
 * dropping `spikes/i0.1/<TASK-ID>/adapter.json`:
 *
 * ```json
 * {
 *   "task_id": "TASK-I0.1-002",
 *   "label": "manifest browser",
 *   "operations": [
 *     { "name": "fingerprint", "kind": "binary_fingerprint",
 *       "executable": "harness", "argv": ["--print-build-info"] },
 *     { "name": "manifest", "kind": "read_text_file",
 *       "relative_path": "client-scenario.yaml" }
 *   ],
 *   "scenario_bindings": { "AC-01": "fingerprint" }
 * }
 * ```
 *
 * The Harness scans the spike root, validates each descriptor against a strict
 * allow-list and only then registers a generic adapter. Anything else is
 * refused with `ADAPTER_UNAVAILABLE` semantics: it is never executed and it can
 * never be silently "registered".
 *
 * Rules enforced here (and re-enforced in Rust before any spawn):
 *  - the Harness Foundation's own id (`TASK-I0.1-001`) cannot be redefined;
 *  - unknown operation kinds are refused;
 *  - paths must be relative, inside the task directory, with no `..`/`~`;
 *  - argv must be free of shell metacharacters and shell shims;
 *  - `read_text_file` may omit `executable` or set it to `null` (equivalent);
 *    a real executable string on a read operation is refused.
 */

import {
  registerAdapter,
  unregisterAdapter,
  type AdapterContext,
  type AdapterOutcome,
  type ScenarioAdapter,
} from "./adapters";
import type {
  BuiltinOperationKind,
  BuiltinOperationRequest,
  DescriptorSource,
  HostBridge,
} from "./host";
import type { ManifestScenario } from "./manifest";
import { checkAcceptanceRef, resolveAcceptanceSet } from "./taskRegistry";

export const BUILTIN_ADAPTER_TASK_ID = "TASK-I0.1-001";
export const BUILTIN_KINDS: readonly BuiltinOperationKind[] = ["binary_fingerprint", "read_text_file"];
export const FORBIDDEN_EXECUTABLES = [
  "sh",
  "bash",
  "zsh",
  "dash",
  "ksh",
  "csh",
  "tcsh",
  "env",
  "xargs",
  "osascript",
  "python",
  "python3",
  "perl",
  "ruby",
  "node",
  "npx",
  "sudo",
  "open",
] as const;
export const SHELL_METACHARS = /[;&|$`<>\\(){}[\]*?~!]/;
const TASK_ID_PATTERN = /^TASK-I0\.1-[0-9]{3}$/;
const OPERATION_NAME_PATTERN = /^[a-z][a-z0-9._-]{0,63}$/;
const ACCEPTANCE_REF_PATTERN = /^AC-[0-9]{2}$/;
const MAX_OPERATIONS = 16;
const MAX_HUMAN_CHECKS = 16;
const DESCRIPTOR_KEYS = new Set([
  "task_id",
  "label",
  "description",
  "operations",
  "scenario_bindings",
  "human_checks",
]);

export interface DescriptorOperation {
  name: string;
  kind: BuiltinOperationKind;
  executable: string | null;
  argv: string[];
  relative_path: string | null;
}

export interface AdapterDescriptor {
  task_id: string;
  label: string;
  description: string;
  operations: DescriptorOperation[];
  scenario_bindings: Record<string, string>;
  human_checks: string[];
}

export type ValidationResult =
  | { ok: true; descriptor: AdapterDescriptor }
  | { ok: false; error: string };

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function validateRelativePath(raw: unknown, field: string): string {
  if (typeof raw !== "string" || raw.trim() === "") throw new Error(`${field}: PATH_EMPTY`);
  if (raw.length > 512) throw new Error(`${field}: PATH_TOO_LONG`);
  if (raw.startsWith("/") || /^[a-zA-Z]:/.test(raw)) throw new Error(`${field}: PATH_ABSOLUTE (${raw})`);
  if (raw.startsWith("~")) throw new Error(`${field}: PATH_HOME_SHORTCUT (${raw})`);
  if (raw.includes("\\") || raw.includes("\u0000")) throw new Error(`${field}: PATH_ILLEGAL_CHAR (${raw})`);
  const segments = raw.split("/");
  if (segments.some((segment) => segment === "..")) throw new Error(`${field}: PATH_TRAVERSAL (${raw})`);
  if (segments.some((segment) => segment === "." || segment === "")) {
    throw new Error(`${field}: PATH_DOT_SEGMENT (${raw})`);
  }
  return raw;
}

function hasControlChar(value: string): boolean {
  for (const char of value) {
    const code = char.codePointAt(0) ?? 0;
    if (code < 0x20 || code === 0x7f) return true;
  }
  return false;
}

function basenameOf(value: string): string {
  const parts = value.split(/[\\/]/);
  return parts[parts.length - 1] ?? "";
}

function validateArgv(raw: unknown, field: string): string[] {
  if (!Array.isArray(raw)) throw new Error(`${field}: ARGV_NOT_ARRAY`);
  if (raw.length > 16) throw new Error(`${field}: ARGV_TOO_LONG (${raw.length})`);
  return raw.map((arg, index) => {
    if (typeof arg !== "string") throw new Error(`${field}[${index}]: ARGV_NOT_STRING`);
    if (arg.length > 512) throw new Error(`${field}[${index}]: ARGV_ELEMENT_TOO_LONG`);
    if (SHELL_METACHARS.test(arg) || hasControlChar(arg)) {
      throw new Error(`${field}[${index}]: ARGV_SHELL_METACHAR (${arg})`);
    }
    if ((FORBIDDEN_EXECUTABLES as readonly string[]).includes(basenameOf(arg))) {
      throw new Error(`${field}[${index}]: ARGV_SHELL_SHIM (${arg})`);
    }
    return arg;
  });
}

function validateOperation(raw: unknown, index: number): DescriptorOperation {
  const field = `operations[${index}]`;
  if (!isRecord(raw)) throw new Error(`${field}: NOT_AN_OBJECT`);
  const name = raw.name;
  if (typeof name !== "string" || !OPERATION_NAME_PATTERN.test(name)) {
    throw new Error(`${field}.name: OPERATION_INVALID_NAME (${String(name)})`);
  }
  const rawKind = raw.kind;
  if (typeof rawKind !== "string" || !(BUILTIN_KINDS as readonly string[]).includes(rawKind)) {
    throw new Error(`${field}.kind: OPERATION_NOT_ALLOWED (${String(rawKind)})`);
  }
  const kind = rawKind as BuiltinOperationKind;
  const allowedKeys = new Set(["name", "kind", "executable", "argv", "relative_path", "description"]);
  for (const key of Object.keys(raw)) {
    if (!allowedKeys.has(key)) throw new Error(`${field}: UNKNOWN_KEY (${key})`);
  }

  const argv = raw.argv === undefined ? [] : validateArgv(raw.argv, `${field}.argv`);

  if (kind === "binary_fingerprint") {
    const executable = validateRelativePath(raw.executable, `${field}.executable`);
    const basename = basenameOf(executable);
    if ((FORBIDDEN_EXECUTABLES as readonly string[]).includes(basename)) {
      throw new Error(`${field}.executable: OPERATION_SHELL_SHIM (${executable})`);
    }
    if (basename === "") throw new Error(`${field}.executable: OPERATION_MISSING_EXECUTABLE`);
    return { name, kind, executable, argv, relative_path: null };
  }
  // `executable: null` and an omitted `executable` mean the same thing for a
  // read operation: there is none. Only a real executable string is refused,
  // so a descriptor that spells the empty case out explicitly is still safe.
  if (raw.executable !== undefined && raw.executable !== null) {
    throw new Error(`${field}.executable: NOT_ALLOWED_FOR_READ`);
  }
  const relativePath = validateRelativePath(raw.relative_path, `${field}.relative_path`);
  return { name, kind, executable: null, argv: [], relative_path: relativePath };
}

export function validateDescriptor(source: DescriptorSource): ValidationResult {
  let parsed: unknown;
  try {
    parsed = JSON.parse(source.text);
  } catch (cause) {
    return { ok: false, error: `${source.task_id}: ADAPTER_DESCRIPTOR_INVALID_JSON (${String(cause)})` };
  }
  if (!isRecord(parsed)) return { ok: false, error: `${source.task_id}: ADAPTER_DESCRIPTOR_NOT_AN_OBJECT` };

  for (const key of Object.keys(parsed)) {
    if (!DESCRIPTOR_KEYS.has(key)) {
      return { ok: false, error: `${source.task_id}: ADAPTER_DESCRIPTOR_UNKNOWN_KEY (${key})` };
    }
  }

  try {
    const taskId = parsed.task_id;
    if (typeof taskId !== "string" || !TASK_ID_PATTERN.test(taskId)) {
      throw new Error(`ADAPTER_DESCRIPTOR_INVALID_TASK_ID (${String(taskId)})`);
    }
    if (taskId === BUILTIN_ADAPTER_TASK_ID) {
      throw new Error(`ADAPTER_DESCRIPTOR_RESERVED_TASK_ID (${taskId} is the Harness Foundation)`);
    }
    if (taskId !== source.task_id) {
      throw new Error(`ADAPTER_DESCRIPTOR_TASK_MISMATCH (directory ${source.task_id} declares ${taskId})`);
    }
    const label = parsed.label;
    if (typeof label !== "string" || label.trim() === "" || label.length > 80) {
      throw new Error("ADAPTER_DESCRIPTOR_INVALID_LABEL");
    }
    const description = parsed.description === undefined ? "" : parsed.description;
    if (typeof description !== "string" || description.length > 400) {
      throw new Error("ADAPTER_DESCRIPTOR_INVALID_DESCRIPTION");
    }
    const rawOperations = parsed.operations;
    if (!Array.isArray(rawOperations) || rawOperations.length === 0) {
      throw new Error("ADAPTER_DESCRIPTOR_NO_OPERATIONS");
    }
    if (rawOperations.length > MAX_OPERATIONS) throw new Error("ADAPTER_DESCRIPTOR_TOO_MANY_OPERATIONS");
    const operations = rawOperations.map((operation, index) => validateOperation(operation, index));
    const names = operations.map((operation) => operation.name);
    if (new Set(names).size !== names.length) throw new Error("ADAPTER_DESCRIPTOR_DUPLICATE_OPERATION");

    const rawBindings = parsed.scenario_bindings === undefined ? {} : parsed.scenario_bindings;
    if (!isRecord(rawBindings)) throw new Error("ADAPTER_DESCRIPTOR_BINDINGS_NOT_AN_OBJECT");
    const scenarioBindings: Record<string, string> = {};
    for (const [ref, operationName] of Object.entries(rawBindings)) {
      if (!ACCEPTANCE_REF_PATTERN.test(ref)) throw new Error(`ADAPTER_DESCRIPTOR_INVALID_BINDING_KEY (${ref})`);
      if (typeof operationName !== "string" || !names.includes(operationName)) {
        throw new Error(`ADAPTER_DESCRIPTOR_UNKNOWN_BINDING_OPERATION (${ref} -> ${String(operationName)})`);
      }
      scenarioBindings[ref] = operationName;
    }

    const rawHuman = parsed.human_checks === undefined ? [] : parsed.human_checks;
    if (!Array.isArray(rawHuman) || rawHuman.length > MAX_HUMAN_CHECKS) {
      throw new Error("ADAPTER_DESCRIPTOR_INVALID_HUMAN_CHECKS");
    }
    const humanChecks = rawHuman.map((item, index) => {
      if (typeof item !== "string" || item.trim() === "" || item.length > 300) {
        throw new Error(`ADAPTER_DESCRIPTOR_INVALID_HUMAN_CHECK[${index}]`);
      }
      return item;
    });

    return {
      ok: true,
      descriptor: {
        task_id: taskId,
        label,
        description,
        operations,
        scenario_bindings: scenarioBindings,
        human_checks: humanChecks,
      },
    };
  } catch (cause) {
    const message = cause instanceof Error ? cause.message : String(cause);
    return { ok: false, error: `${source.task_id}: ${message}` };
  }
}

function observed(actual: string, artifacts: string[], humanChecks: string[]): AdapterOutcome {
  return { status: "HARNESS_OBSERVED", actual, error: null, artifacts, human_checks: humanChecks };
}

function needsHuman(actual: string, humanChecks: string[]): AdapterOutcome {
  return { status: "NEEDS_HUMAN", actual, error: null, artifacts: [], human_checks: humanChecks };
}

function fail(actual: string, error: string): AdapterOutcome {
  return { status: "FAIL", actual, error, artifacts: [], human_checks: [] };
}

function block(actual: string, error: string): AdapterOutcome {
  return { status: "BLOCKED", actual, error, artifacts: [], human_checks: [] };
}

const GENERIC_HUMAN_CHECK =
  "the scenario's GUI steps (client-scenario.yaml) must still be executed by the independent client verifier";

/**
 * Generic adapter for a discovered descriptor. It can only invoke the
 * allow-listed built-in operation declared by that task, and it never claims a
 * GUI observation it cannot make.
 */
export function createDescriptorAdapter(descriptor: AdapterDescriptor, root: string): ScenarioAdapter {
  return {
    taskId: descriptor.task_id,
    label: descriptor.label,
    describe: () =>
      descriptor.description === ""
        ? `declarative descriptor (${descriptor.operations.map((operation) => operation.name).join(", ")})`
        : descriptor.description,
    async run(scenario: ManifestScenario, context: AdapterContext): Promise<AdapterOutcome> {
      if (!scenario.scenario_id.startsWith(`CLIENT-${descriptor.task_id}-`)) {
        return block(
          `scenario ${scenario.scenario_id} is not owned by ${descriptor.task_id}`,
          `ADAPTER_SCOPE_VIOLATION: ${scenario.scenario_id}`,
        );
      }
      // QA-4: a binding key is only meaningful if the task really owns that AC.
      // Shape-valid but unknown refs (AC-99) and unverifiable registries block.
      const acSet = await resolveAcceptanceSet(
        context.host,
        context.spikeRoot ?? root,
        descriptor.task_id,
      );
      const verdict = checkAcceptanceRef(scenario.acceptance_ref, acSet);
      if (!verdict.ok) {
        return block(
          `${descriptor.task_id}: ${verdict.message}`,
          verdict.code === "AC_SET_UNVERIFIED"
            ? `AC_SET_UNVERIFIED: ${descriptor.task_id} (${acSet.state === "unverified" ? acSet.reason : "unknown"})`
            : `AC_REF_NOT_IN_TASK: ${descriptor.task_id}/${scenario.acceptance_ref}`,
        );
      }
      const operationName = descriptor.scenario_bindings[scenario.acceptance_ref];
      const humanChecks = [...descriptor.human_checks, GENERIC_HUMAN_CHECK];
      if (operationName === undefined) {
        return needsHuman(
          `no machine-checkable binding for ${scenario.acceptance_ref} in ${descriptor.task_id}/adapter.json; nothing was executed`,
          humanChecks,
        );
      }
      const operation = descriptor.operations.find((candidate) => candidate.name === operationName);
      if (operation === undefined) {
        // Cannot happen after validation; kept explicit so it can never execute.
        return block(
          `binding ${scenario.acceptance_ref} -> ${operationName} resolved to nothing`,
          `ADAPTER_BINDING_UNRESOLVED: ${descriptor.task_id}/${operationName}`,
        );
      }
      const request: BuiltinOperationRequest = {
        task_id: descriptor.task_id,
        operation: operation.name,
        kind: operation.kind,
        executable: operation.executable,
        argv: operation.argv,
        relative_path: operation.relative_path,
      };
      try {
        const result = await context.host.runBuiltinOperation(root, request);
        const actual = [
          `kind=${result.kind}`,
          `command=${result.command_display}`,
          `exit=${result.exit_code === null ? "timeout" : result.exit_code}`,
          `bytes=${result.bytes}`,
          `truncated=${result.truncated}`,
          `stdout=${JSON.stringify(result.stdout)}`,
          result.stderr === "" ? "" : `stderr=${JSON.stringify(result.stderr)}`,
        ]
          .filter((part) => part !== "")
          .join(" | ");
        if (result.exit_code !== 0) {
          return fail(actual, `${descriptor.task_id}/${operation.name} exited ${result.exit_code ?? "timeout"}`);
        }
        return observed(actual, [`descriptor=${descriptor.task_id}/adapter.json`], humanChecks);
      } catch (cause) {
        const message = cause instanceof Error ? cause.message : String(cause);
        return block(
          `${descriptor.task_id}/${operation.name} was refused by the harness: ${message}`,
          `OPERATION_REFUSED: ${message}`,
        );
      }
    },
  };
}

export interface DiscoveryOutcome {
  root: string;
  source: string;
  /** Present when a candidate was skipped or when no root is configured. */
  note: string | null;
  registered: string[];
  rejected: Array<{ task_id: string; path: string; error: string }>;
  skipped: string[];
}

/** How a root was resolved, in the documented order (QA N-5). */
export const SPIKE_ROOT_SOURCE_LABEL: Record<string, string> = {
  explicit: "explicit (chosen now, saved for the next start)",
  env: "env (MAESTRO_SPIKE_ROOT)",
  saved: "saved (last choice, app config dir)",
  "bundle-relative": "bundle-relative (spikes/i0.1 next to the app)",
  not_set: "not set",
};

export const SPIKE_ROOT_ORDER = "MAESTRO_SPIKE_ROOT → saved choice → app bundle → not set";

export interface SpikeRootStatus {
  /** True when the user must pick a folder before scenario 03 can run. */
  notSet: boolean;
  /** The resolved root, or the words "not set" — never a guessed path. */
  text: string;
  /** Human label for the resolution source. */
  sourceLabel: string;
  /** What to do about it; empty when a root is resolved. */
  hint: string;
}

/**
 * The Scenario Loader renders exactly this, so the "nothing configured" state is
 * a first-class, visible state instead of an absolute path baked in at build
 * time (QA N-5).
 */
export function describeSpikeRoot(outcome: DiscoveryOutcome | null): SpikeRootStatus {
  if (outcome === null) {
    return {
      notSet: false,
      text: "not scanned yet",
      sourceLabel: "unknown",
      hint: "",
    };
  }
  if (outcome.source === "not_set" || outcome.root === "") {
    return {
      notSet: true,
      text: "not set",
      sourceLabel: SPIKE_ROOT_SOURCE_LABEL.not_set ?? "not set",
      hint:
        "Choose the folder that contains the TASK-I0.1-### directories (in this repo: " +
        "<repo>/docs/spikes/i0.1). The choice is saved and reused on the next start." +
        (outcome.note === null ? "" : ` Harness said: ${outcome.note}`),
    };
  }
  return {
    notSet: false,
    text: outcome.root,
    sourceLabel: SPIKE_ROOT_SOURCE_LABEL[outcome.source] ?? outcome.source,
    hint: outcome.note ?? "",
  };
}

/**
 * Scan + validate + register. Adding a task needs a new descriptor file only —
 * no source edit — which is exactly DOC-044 §9's requirement.
 */
const discoveredTaskIds = new Set<string>();

export async function discoverSpikeAdapters(
  host: HostBridge,
  root: string | null = null,
): Promise<DiscoveryOutcome> {
  const listing = await host.discoveryListing(root);
  const registered: string[] = [];
  const rejected: Array<{ task_id: string; path: string; error: string }> = [];

  // A re-scan replaces the previous descriptor set instead of accumulating it.
  for (const taskId of [...discoveredTaskIds]) {
    unregisterAdapter(taskId);
    discoveredTaskIds.delete(taskId);
  }

  for (const source of listing.descriptors) {
    const validation = validateDescriptor(source);
    if (!validation.ok) {
      rejected.push({ task_id: source.task_id, path: source.path, error: validation.error });
      continue;
    }
    registerAdapter(createDescriptorAdapter(validation.descriptor, listing.root));
    discoveredTaskIds.add(validation.descriptor.task_id);
    registered.push(validation.descriptor.task_id);
  }

  return {
    root: listing.root,
    source: listing.source,
    note: listing.note ?? null,
    registered,
    rejected,
    skipped: listing.skipped,
  };
}
