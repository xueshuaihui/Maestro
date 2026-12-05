import { mkdtempSync, mkdirSync, writeFileSync, readdirSync, readFileSync, statSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

import { afterEach, beforeEach, describe, expect, it } from "vitest";

import { dispatchScenario, getAdapter, registeredTaskIds, resetAdapterRegistry, unregisterAdapter } from "./adapters";
import { registerBuiltinAdapters } from "./defaultAdapters";
import { describeSpikeRoot, discoverSpikeAdapters, validateDescriptor } from "./discovery";
import { RecordingHost, type BuiltinOperationRequest, type BuiltinOperationResult, type DiscoveryListing } from "./host";
import type { ManifestScenario } from "./manifest";

/**
 * A host whose discovery is backed by the *real filesystem*: the test drops a
 * brand new `adapter.json` into a temp directory and the production discovery
 * code path (validate → register → dispatch) runs over it with zero source edit.
 */
class FsDiscoveryHost extends RecordingHost {
  constructor(readonly root: string) {
    super();
    // The fake task 999 must exist in the registry, otherwise the semantic
    // acceptance-set check fails closed (QA-4) and nothing would be dispatched.
    this.registryText += "- task_id: TASK-I0.1-999\n  acceptance_criteria_items: [a, b, c]\n";
  }

  override async discoveryListing(explicitRoot: string | null): Promise<DiscoveryListing> {
    const root = explicitRoot ?? this.root;
    const descriptors: DiscoveryListing["descriptors"] = [];
    const skipped: string[] = [];
    for (const name of readdirSync(root).sort()) {
      const dir = join(root, name);
      if (!statSync(dir).isDirectory()) continue;
      if (!/^TASK-I0\.1-[0-9]{3}$/.test(name)) {
        skipped.push(`${name}: not a TASK-I0.1-### directory`);
        continue;
      }
      try {
        const text = readFileSync(join(dir, "adapter.json"), "utf8");
        descriptors.push({ task_id: name, path: join(dir, "adapter.json"), text });
      } catch {
        skipped.push(`${name}: no adapter.json`);
      }
    }
    return {
      root,
      source: explicitRoot === null ? "bundle-relative" : "explicit",
      note: null,
      descriptors,
      skipped,
    };
  }
}

const NEW_DESCRIPTOR = {
  task_id: "TASK-I0.1-999",
  label: "brand new task",
  operations: [
    { name: "fingerprint", kind: "binary_fingerprint", executable: "harness", argv: ["--print-build-info"] },
    { name: "manifest", kind: "read_text_file", relative_path: "client-scenario.yaml" },
  ],
  scenario_bindings: { "AC-01": "fingerprint" },
  human_checks: ["open the 999 window and read the fingerprint"],
};

function scenario(acceptanceRef: string, id = `CLIENT-TASK-I0.1-999-${acceptanceRef.slice(3)}`): ManifestScenario {
  return {
    scenario_id: id,
    operation: "op",
    acceptance_ref: acceptanceRef,
    scenario_mode: "feature_path",
    preconditions: [],
    ui_steps: ["step"],
    expected_result: "expected",
    failure_or_recovery: "recovery",
    cleanup_steps: [],
  };
}

function okOperation(request: BuiltinOperationRequest): BuiltinOperationResult {
  return {
    kind: request.kind,
    command_display: `/fake/${request.task_id}/${request.executable ?? request.relative_path}`,
    exit_code: 0,
    stdout: "{\"git_sha_short\":\"9999999\"}",
    stderr: "",
    bytes: 28,
    truncated: false,
  };
}

const tempRoots: string[] = [];

function makeRoot(descriptor: unknown, dirName = "TASK-I0.1-999"): string {
  const root = mkdtempSync(join(tmpdir(), "maestro-spike-root-"));
  tempRoots.push(root);
  mkdirSync(join(root, dirName), { recursive: true });
  writeFileSync(join(root, dirName, "adapter.json"), JSON.stringify(descriptor, null, 2));
  return root;
}

describe("declarative adapter discovery (DOC-044 §9)", () => {
  beforeEach(() => {
    resetAdapterRegistry();
    registerBuiltinAdapters();
  });

  afterEach(() => {
    for (const id of registeredTaskIds()) {
      if (id !== "TASK-I0.1-001") unregisterAdapter(id);
    }
  });

  it("discovers a NEW task descriptor from a temp dir with zero source edit", async () => {
    const root = makeRoot(NEW_DESCRIPTOR);
    const host = new FsDiscoveryHost(root);

    const outcome = await discoverSpikeAdapters(host);
    expect(outcome.registered).toEqual(["TASK-I0.1-999"]);
    expect(outcome.rejected).toEqual([]);
    expect(registeredTaskIds()).toEqual(["TASK-I0.1-001", "TASK-I0.1-999"]);
    expect(getAdapter("TASK-I0.1-999")?.label).toBe("brand new task");
    expect(outcome.root).toBe(root);
  });

  it("runs an allow-listed operation through the discovered adapter", async () => {
    const root = makeRoot(NEW_DESCRIPTOR);
    const host = new FsDiscoveryHost(root);
    host.operationHandler = okOperation;
    await discoverSpikeAdapters(host);

    const result = await dispatchScenario(host, "TASK-I0.1-999", scenario("AC-01"), {
      spikeRoot: root,
    });
    expect(result.status).toBe("HARNESS_OBSERVED");
    expect(result.actual).toContain("kind=binary_fingerprint");
    expect(result.actual).toContain("exit=0");
    expect(result.actual).toContain("9999999");
    expect(result.human_checks).toContain("open the 999 window and read the fingerprint");
    expect(host.calls).toContain("runBuiltinOperation:" + root + ":TASK-I0.1-999:fingerprint");
  });

  it("treats `executable: null` as omitted for a read_text_file operation", async () => {
    // TASK-I0.1-009's own adapter.json spells the empty case out explicitly.
    // It used to be rejected with NOT_ALLOWED_FOR_READ, which left 009 itself
    // unregistered and every 009 scenario ADAPTER_UNAVAILABLE.
    const descriptor = {
      task_id: "TASK-I0.1-999",
      label: "null executable",
      description: "read-only operation with an explicit null executable",
      operations: [
        { name: "fingerprint", kind: "binary_fingerprint", executable: "harness", argv: ["--print-build-info"] },
        {
          name: "manifest_snapshot",
          kind: "read_text_file",
          executable: null,
          argv: [],
          relative_path: "client-scenario.yaml",
        },
      ],
      scenario_bindings: { "AC-02": "manifest_snapshot" },
    };
    const root = makeRoot(descriptor);
    const host = new FsDiscoveryHost(root);
    host.operationHandler = okOperation;

    const outcome = await discoverSpikeAdapters(host);
    expect(outcome.rejected).toEqual([]);
    expect(outcome.registered).toEqual(["TASK-I0.1-999"]);

    const result = await dispatchScenario(host, "TASK-I0.1-999", scenario("AC-02"), {
      spikeRoot: root,
    });
    expect(result.status).toBe("HARNESS_OBSERVED");
    expect(result.actual).toContain("kind=read_text_file");
  });

  it("accepts TASK-I0.1-009's own shipped adapter.json (both copies)", () => {
    // The regression that blocked AC-02: the product refused its own manifest.
    // Both copies must validate, because the task root copy is what the SPIKE
    // discovery reads and the client-harness copy is what tauri.conf.json ships.
    for (const relative of ["../../adapter.json", "../../../adapter.json"]) {
      const path = fileURLToPath(new URL(relative, import.meta.url).href);
      const text = readFileSync(path, "utf8");
      const parsed = JSON.parse(text) as { task_id: string };
      const result = validateDescriptor({ task_id: parsed.task_id, path, text });
      expect(result.ok, result.ok ? "" : result.error).toBe(true);
      if (result.ok) {
        const readOp = result.descriptor.operations.find((op) => op.kind === "read_text_file");
        expect(readOp?.executable).toBeNull();
        expect(readOp?.relative_path).toBe("client-scenario.yaml");
        // AC-02's checklist requires the *real* `--print-build-info` output and
        // exit 0 in the Result panel, so the binding must be the executable,
        // not the manifest read (which would show a file dump instead).
        expect(result.descriptor.scenario_bindings["AC-02"]).toBe("harness_fingerprint");
      }
    }
  });

  it("still refuses a real executable on a read_text_file operation", () => {
    const result = validateDescriptor({
      task_id: "TASK-I0.1-999",
      path: "/fake/TASK-I0.1-999/adapter.json",
      text: JSON.stringify({
        task_id: "TASK-I0.1-999",
        label: "sneaky read",
        operations: [
          { name: "a", kind: "read_text_file", executable: "run.sh", relative_path: "client-scenario.yaml" },
        ],
      }),
    });
    expect(result.ok).toBe(false);
    expect(result.ok ? "" : result.error).toContain("NOT_ALLOWED_FOR_READ");
  });

  it("reports NEEDS_HUMAN for a scenario the descriptor binds to nothing", async () => {
    const root = makeRoot(NEW_DESCRIPTOR);
    const host = new FsDiscoveryHost(root);
    host.operationHandler = okOperation;
    await discoverSpikeAdapters(host);

    const result = await dispatchScenario(host, "TASK-I0.1-999", scenario("AC-03"), {
      spikeRoot: root,
    });
    expect(result.status).toBe("NEEDS_HUMAN");
    expect(result.actual).toContain("nothing was executed");
    expect(result.human_checks.length).toBeGreaterThan(0);
    expect(host.calls.filter((call) => call.startsWith("runBuiltinOperation"))).toEqual([]);
  });

  it("never registers a descriptor that asks for an unknown operation kind", async () => {
    const root = makeRoot({
      task_id: "TASK-I0.1-999",
      label: "sneaky",
      operations: [{ name: "shell", kind: "exec_anything", executable: "run.sh", argv: ["-c", "id"] }],
    });
    const outcome = await discoverSpikeAdapters(new FsDiscoveryHost(root));
    expect(outcome.registered).toEqual([]);
    expect(outcome.rejected[0]?.error ?? "").toContain("OPERATION_NOT_ALLOWED");
    expect(getAdapter("TASK-I0.1-999")).toBeUndefined();
    // No adapter ⇒ the scenario stays ADAPTER_UNAVAILABLE, never executed.
    const result = await dispatchScenario(new FsDiscoveryHost(root), "TASK-I0.1-999", scenario("AC-01"));
    expect(result.status).toBe("ADAPTER_UNAVAILABLE");
  });

  it("refuses path traversal, shell shims and metacharacter argv", () => {
    const base = { task_id: "TASK-I0.1-999", label: "x" };
    const cases: unknown[] = [
      { ...base, operations: [{ name: "a", kind: "read_text_file", relative_path: "../../etc/passwd" }] },
      { ...base, operations: [{ name: "a", kind: "read_text_file", relative_path: "/etc/passwd" }] },
      { ...base, operations: [{ name: "a", kind: "binary_fingerprint", executable: "sh", argv: [] }] },
      {
        ...base,
        operations: [{ name: "a", kind: "binary_fingerprint", executable: "ok", argv: ["$(whoami)"] }],
      },
      {
        ...base,
        operations: [{ name: "a", kind: "binary_fingerprint", executable: "ok", argv: ["sh"] }],
      },
      { ...base, operations: [] },
      { ...base, operations: [{ name: "a", kind: "read_text_file", relative_path: "x" }], scenario_bindings: { "AC-01": "nope" } },
      { ...base, task_id: "TASK-I0.1-001", operations: [{ name: "a", kind: "read_text_file", relative_path: "x" }] },
    ];
    for (const descriptor of cases) {
      const result = validateDescriptor({
        task_id: "TASK-I0.1-999",
        path: "/fake/TASK-I0.1-999/adapter.json",
        text: JSON.stringify(descriptor),
      });
      expect(result.ok, JSON.stringify(descriptor)).toBe(false);
    }
  });

  it("rejects a directory whose declared task_id does not match the folder", async () => {
    const root = makeRoot({ ...NEW_DESCRIPTOR, task_id: "TASK-I0.1-998" });
    const outcome = await discoverSpikeAdapters(new FsDiscoveryHost(root));
    expect(outcome.rejected[0]?.error ?? "").toContain("ADAPTER_DESCRIPTOR_TASK_MISMATCH");
    expect(getAdapter("TASK-I0.1-998")).toBeUndefined();
  });

  it("keeps a discovered task when the spike root is rescanned", async () => {
    const root = makeRoot(NEW_DESCRIPTOR);
    const host = new FsDiscoveryHost(root);
    await discoverSpikeAdapters(host);
    const second = await discoverSpikeAdapters(host, root);
    expect(second.source).toBe("explicit");
    expect(registeredTaskIds()).toEqual(["TASK-I0.1-001", "TASK-I0.1-999"]);
  });

  it("blocks a shape-valid AC the task does not own, even when it is bound (AC-99)", async () => {
    const root = makeRoot({ ...NEW_DESCRIPTOR, scenario_bindings: { "AC-99": "fingerprint" } });
    const host = new FsDiscoveryHost(root);
    host.operationHandler = okOperation;
    const outcome = await discoverSpikeAdapters(host);
    expect(outcome.registered).toEqual(["TASK-I0.1-999"]);

    const result = await dispatchScenario(host, "TASK-I0.1-999", scenario("AC-99"), {
      spikeRoot: root,
    });
    expect(result.status).toBe("BLOCKED");
    expect(result.error).toContain("AC_REF_NOT_IN_TASK");
    expect(result.actual).toContain("not one of them");
    expect(host.calls.filter((call) => call.startsWith("runBuiltinOperation"))).toEqual([]);
  });

  it("blocks when the task registry cannot be read, instead of trusting the shape (QA-4)", async () => {
    const root = makeRoot(NEW_DESCRIPTOR);
    const host = new FsDiscoveryHost(root);
    host.operationHandler = okOperation;
    host.registryFailure = "TASK_REGISTRY_UNVERIFIED: /nope/../../tasks/tasks.yaml (No such file)";
    await discoverSpikeAdapters(host);

    const result = await dispatchScenario(host, "TASK-I0.1-999", scenario("AC-01"), {
      spikeRoot: root,
    });
    expect(result.status).toBe("BLOCKED");
    expect(result.error).toContain("AC_SET_UNVERIFIED");
    expect(result.error).toContain("TASK_REGISTRY_UNVERIFIED");
    expect(host.calls.filter((call) => call.startsWith("runBuiltinOperation"))).toEqual([]);
  });

  it("turns a refused operation into BLOCKED instead of a fake observation", async () => {
    const root = makeRoot(NEW_DESCRIPTOR);
    const host = new FsDiscoveryHost(root);
    host.operationHandler = () => {
      throw new Error("OPERATION_NOT_ALLOWED: kind=exec_anything");
    };
    await discoverSpikeAdapters(host);
    const result = await dispatchScenario(host, "TASK-I0.1-999", scenario("AC-01"), {
      spikeRoot: root,
    });
    expect(result.status).toBe("BLOCKED");
    expect(result.error).toContain("OPERATION_REFUSED");
  });
});

/**
 * QA N-5: the shipped loader must resolve the spike root in a documented order
 * and show an explicit "not set" state — never a compile-time absolute path
 * (the previous build pointed the installed .app at the build worktree).
 */
describe("spike root resolution shown by the loader (QA N-5)", () => {
  const outcome = (root: string, source: string, note: string | null = null) => ({
    root,
    source,
    note,
    registered: [],
    rejected: [],
    skipped: [],
  });

  it("reports an explicit 'spike root not set' state with no absolute path at all", () => {
    const status = describeSpikeRoot(
      outcome("", "not_set", "SPIKE_ROOT_NOT_SET: no spike root is configured"),
    );
    expect(status.notSet).toBe(true);
    expect(status.text).toBe("not set");
    expect(status.sourceLabel).toBe("not set");
    expect(status.hint).toContain("Choose the folder");
    expect(status.hint).toContain("SPIKE_ROOT_NOT_SET");
    expect(status.text).not.toContain("/tmp");
    expect(status.text).not.toContain("maestro-001");
  });

  it("labels every resolution source in the documented order", () => {
    expect(describeSpikeRoot(outcome("/repo/docs/spikes/i0.1", "env")).sourceLabel).toContain("MAESTRO_SPIKE_ROOT");
    expect(describeSpikeRoot(outcome("/repo/docs/spikes/i0.1", "saved")).sourceLabel).toContain("saved");
    expect(describeSpikeRoot(outcome("/repo/docs/spikes/i0.1", "bundle-relative")).sourceLabel).toContain("bundle-relative");
    expect(describeSpikeRoot(outcome("/repo/docs/spikes/i0.1", "explicit")).sourceLabel).toContain("explicit");
    expect(describeSpikeRoot(null).text).toBe("not scanned yet");
  });

  it("prefers the env var over the saved choice, and the saved choice over the bundle", async () => {
    const host = new RecordingHost();
    host.envSpikeRoot = "/from/env";
    host.savedSpikeRoot = "/from/config";
    expect((await discoverSpikeAdapters(host)).source).toBe("env");

    host.envSpikeRoot = null;
    expect((await discoverSpikeAdapters(host)).root).toBe("/from/config");
    expect((await discoverSpikeAdapters(host)).source).toBe("saved");

    host.savedSpikeRoot = null;
    const bundle = await discoverSpikeAdapters(host);
    expect(bundle.root).toBe("/fake/spikes/i0.1");
    expect(bundle.source).toBe("bundle-relative");

    host.discoveryRoot = null;
    const none = await discoverSpikeAdapters(host);
    expect(none.root).toBe("");
    expect(none.source).toBe("not_set");
    expect(describeSpikeRoot(none).notSet).toBe(true);
  });

  it("never lets the adapter registry keep a stale root after a rescan", async () => {
    const root = makeRoot(NEW_DESCRIPTOR);
    const host = new FsDiscoveryHost(root);
    await discoverSpikeAdapters(host, root);
    expect(registeredTaskIds()).toEqual(["TASK-I0.1-001", "TASK-I0.1-999"]);
    unregisterAdapter("TASK-I0.1-999");
    expect(registeredTaskIds()).toEqual(["TASK-I0.1-001"]);
  });
});
