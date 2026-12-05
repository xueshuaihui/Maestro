import { describe, expect, it } from "vitest";

import { acceptanceRefs, loadManifest, parseManifest } from "./manifest";
import { resolveAcceptanceSet, type TaskRegistrySource } from "./taskRegistry";

const REGISTRY_001 =
  "tasks:\n" +
  "- task_id: TASK-I0.1-001\n" +
  "  acceptance_criteria_items: [a, b, c, d]\n";

function registrySource(text: string): TaskRegistrySource {
  return { readTaskRegistry: async (): Promise<string> => text };
}

/** The production resolver chain, with the registry text injected. */
function resolverWith(text: string) {
  return {
    resolveAcceptanceSet: (taskId: string) =>
      resolveAcceptanceSet(registrySource(text), "/fake/spikes/i0.1", taskId),
  };
}

const VALID = `
task_id: TASK-I0.1-001
manifest_version: 1
scenarios:
  - scenario_id: CLIENT-TASK-I0.1-001-01
    operation: install and launch on the target OS
    acceptance_ref: AC-01
    scenario_mode: feature_path
    preconditions:
      - macOS 26.6.2 x86_64
    ui_steps:
      - open the .app
    expected_result: main window appears
    failure_or_recovery: record spctl output and hand back
    cleanup_steps:
      - quit via tray
  - scenario_id: CLIENT-TASK-I0.1-001-03
    operation: load a manifest
    acceptance_ref: AC-03
    scenario_mode: diagnostics_path
    preconditions: []
    ui_steps:
      - click Scenario Loader
    expected_result: four rows
    failure_or_recovery: MANIFEST_INVALID shown
    cleanup_steps: []
`;

describe("scenario manifest validation", () => {
  it("accepts a manifest that satisfies the frozen field set", () => {
    const result = parseManifest(VALID, "/tmp/client-scenario.yaml");
    expect(result.ok).toBe(true);
    if (!result.ok) return;
    expect(result.manifest.task_id).toBe("TASK-I0.1-001");
    expect(result.manifest.scenarios).toHaveLength(2);
    expect(acceptanceRefs(result.manifest)).toEqual(["AC-01", "AC-03"]);
    expect(result.manifest.scenarios[0]?.ui_steps).toEqual(["open the .app"]);
  });

  it("rejects a scenario without ui_steps and points at the exact field", () => {
    const broken = VALID.replace("    ui_steps:\n      - open the .app\n", "    ui_steps: []\n");
    const result = parseManifest(broken, "/tmp/broken.yaml");
    expect(result.ok).toBe(false);
    if (result.ok) return;
    expect(result.error.code).toBe("MANIFEST_INVALID");
    expect(result.error.field).toBe("scenarios[0].ui_steps");
    expect(result.error.message).toContain("at least 1");
  });

  it("rejects an acceptance_ref that is not ^AC-[0-9]{2}$", () => {
    const broken = VALID.replace("acceptance_ref: AC-03", "acceptance_ref: AC-3");
    const result = parseManifest(broken, "/tmp/broken.yaml");
    expect(result.ok).toBe(false);
    if (result.ok) return;
    expect(result.error.field).toBe("scenarios[1].acceptance_ref");
  });

  it("rejects an unknown scenario_mode and a missing required field", () => {
    const badMode = parseManifest(VALID.replace("scenario_mode: feature_path", "scenario_mode: demo_path"), "/tmp/x.yaml");
    expect(badMode.ok).toBe(false);
    if (!badMode.ok) expect(badMode.error.field).toBe("scenarios[0].scenario_mode");

    const noCleanup = parseManifest(VALID.replace("    cleanup_steps: []\n", ""), "/tmp/x.yaml");
    expect(noCleanup.ok).toBe(false);
    if (!noCleanup.ok) expect(noCleanup.error.field).toBe("scenarios[1].cleanup_steps");
  });

  it("rejects duplicates, wrong manifest_version and malformed YAML", () => {
    const duplicate = parseManifest(
      VALID.replace("CLIENT-TASK-I0.1-001-03", "CLIENT-TASK-I0.1-001-01").replace("acceptance_ref: AC-03", "acceptance_ref: AC-01"),
      "/tmp/x.yaml",
    );
    expect(duplicate.ok).toBe(false);
    if (!duplicate.ok) expect(duplicate.error.field).toBe("scenarios[1].scenario_id");

    const wrongVersion = parseManifest(VALID.replace("manifest_version: 1", "manifest_version: 2"), "/tmp/x.yaml");
    expect(wrongVersion.ok).toBe(false);
    if (!wrongVersion.ok) expect(wrongVersion.error.field).toBe("manifest_version");

    const brokenYaml = parseManifest("task_id: [unclosed", "/tmp/x.yaml");
    expect(brokenYaml.ok).toBe(false);
    if (!brokenYaml.ok) expect(brokenYaml.error.field).toBe("<yaml>");
  });

  it("requires mode_rationale for client_regression_smoke", () => {
    const smoke = VALID.replace("scenario_mode: feature_path", "scenario_mode: client_regression_smoke");
    const result = parseManifest(smoke, "/tmp/x.yaml");
    expect(result.ok).toBe(false);
    if (!result.ok) expect(result.error.field).toBe("scenarios[0].mode_rationale");
  });

  it("reports a missing file as MANIFEST_NOT_FOUND without throwing", async () => {
    const host = {
      readManifestText: (): Promise<string> => {
        throw new Error("MANIFEST_NOT_FOUND: /missing/client-scenario.yaml");
      },
    };
    const result = await loadManifest(host, "/missing/client-scenario.yaml");
    expect(result.ok).toBe(false);
    if (result.ok) return;
    expect(result.error.code).toBe("MANIFEST_NOT_FOUND");
    expect(result.error.message).toBe("MANIFEST_NOT_FOUND: /missing/client-scenario.yaml");
  });

  it("loads real text through the host bridge", async () => {
    const host = { readManifestText: async (): Promise<string> => VALID };
    const result = await loadManifest(host, "/virt/client-scenario.yaml", resolverWith(REGISTRY_001));
    expect(result.ok).toBe(true);
    if (result.ok) expect(result.manifest.source_path).toBe("/virt/client-scenario.yaml");
  });
});

describe("semantic acceptance-set check (QA-4)", () => {
  const host = (text: string) => ({ readManifestText: async (): Promise<string> => text });

  it("rejects AC-99 for TASK-I0.1-001 even though it matches ^AC-[0-9]{2}$", async () => {
    const broken = VALID.replace("acceptance_ref: AC-03", "acceptance_ref: AC-99");
    expect(parseManifest(broken, "/tmp/x.yaml").ok).toBe(true); // format layer alone accepts it
    const result = await loadManifest(host(broken), "/tmp/x.yaml", resolverWith(REGISTRY_001));
    expect(result.ok).toBe(false);
    if (result.ok) return;
    expect(result.error.code).toBe("MANIFEST_INVALID");
    expect(result.error.field).toBe("scenarios[1].acceptance_ref");
    expect(result.error.message).toContain("AC_REF_NOT_IN_TASK");
    expect(result.error.message).toContain("AC-99");
  });

  it("rejects AC-05 for TASK-I0.1-001, which declares exactly four ACs", async () => {
    const broken = VALID.replace("acceptance_ref: AC-03", "acceptance_ref: AC-05");
    const result = await loadManifest(host(broken), "/tmp/x.yaml", resolverWith(REGISTRY_001));
    expect(result.ok).toBe(false);
    if (result.ok) return;
    expect(result.error.message).toContain("AC_REF_NOT_IN_TASK");
    expect(result.error.message).toContain("TASK-I0.1-001 declares [AC-01, AC-02, AC-03, AC-04]");
  });

  it("accepts AC-01..AC-04 for TASK-I0.1-001", async () => {
    for (const ref of ["AC-01", "AC-02", "AC-03", "AC-04"]) {
      const text = VALID.replace("acceptance_ref: AC-01", `acceptance_ref: ${ref}`);
      const result = await loadManifest(host(text), "/tmp/x.yaml", resolverWith(REGISTRY_001));
      expect(result.ok, `${ref} must be accepted`).toBe(true);
    }
  });

  it("fails closed with AC_SET_UNVERIFIED when the registry cannot be read", async () => {
    const unreachable = {
      resolveAcceptanceSet: (taskId: string) =>
        resolveAcceptanceSet(
          {
            readTaskRegistry: async (): Promise<string> => {
              throw new Error("TASK_REGISTRY_UNVERIFIED: /nope/../../tasks/tasks.yaml (No such file)");
            },
          },
          "/nope",
          taskId,
        ),
    };
    const result = await loadManifest(host(VALID), "/tmp/x.yaml", unreachable);
    expect(result.ok).toBe(false);
    if (result.ok) return;
    expect(result.error.code).toBe("AC_SET_UNVERIFIED");
    expect(result.error.field).toBe("scenarios[0].acceptance_ref");
    expect(result.error.message).toContain("TASK_REGISTRY_UNVERIFIED");
  });

  it("fails closed when the caller configures no resolver at all", async () => {
    const result = await loadManifest(host(VALID), "/tmp/x.yaml");
    expect(result.ok).toBe(false);
    if (result.ok) return;
    expect(result.error.code).toBe("AC_SET_UNVERIFIED");
    expect(result.error.message).toContain("no task registry resolver");
  });

  it("never accepts an id outside the AC-[0-9]{2} shape, registry or not", async () => {
    const broken = VALID.replace("acceptance_ref: AC-03", "acceptance_ref: AC-3");
    const result = await loadManifest(host(broken), "/tmp/x.yaml", resolverWith(REGISTRY_001));
    expect(result.ok).toBe(false);
    if (result.ok) return;
    expect(result.error.code).toBe("MANIFEST_INVALID");
    expect(result.error.field).toBe("scenarios[1].acceptance_ref");
  });
});
