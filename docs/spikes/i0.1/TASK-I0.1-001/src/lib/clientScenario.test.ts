/**
 * Guards the two files the client gate depends on:
 *  - client-scenario.yaml (4 scenarios, AC-01..04 one-to-one)
 *  - fixtures/manifests/*.yaml (one foreign valid manifest, one invalid sample)
 *
 * If any of these regress, `pnpm test` fails — the loader cannot silently start
 * showing a different scenario list than the task card froze.
 */

import { describe, expect, it } from "vitest";

import manifestRaw from "../../client-scenario.yaml?raw";
import fixture002Raw from "../../fixtures/manifests/TASK-I0.1-002.client-scenario.yaml?raw";
import invalidRaw from "../../fixtures/manifests/invalid-missing-ui-steps.yaml?raw";
import { acceptanceRefs, parseManifest } from "./manifest";

const EXPECTED_IDS = [
  "CLIENT-TASK-I0.1-001-01",
  "CLIENT-TASK-I0.1-001-02",
  "CLIENT-TASK-I0.1-001-03",
  "CLIENT-TASK-I0.1-001-04",
];

describe("client-scenario.yaml", () => {
  const parsed = parseManifest(manifestRaw, "client-scenario.yaml");

  it("is valid and declares the task identity", () => {
    expect(parsed.ok).toBe(true);
    if (!parsed.ok) return;
    expect(parsed.manifest.task_id).toBe("TASK-I0.1-001");
    expect(parsed.manifest.manifest_version).toBe(1);
  });

  it("freezes exactly the four scenario ids from the task card, in order", () => {
    if (!parsed.ok) throw new Error("manifest must parse");
    expect(parsed.manifest.scenarios.map((s) => s.scenario_id)).toEqual(EXPECTED_IDS);
    expect(acceptanceRefs(parsed.manifest)).toEqual(["AC-01", "AC-02", "AC-03", "AC-04"]);
  });

  it("gives every scenario executable GUI steps and a recovery path", () => {
    if (!parsed.ok) throw new Error("manifest must parse");
    for (const scenario of parsed.manifest.scenarios) {
      expect(scenario.ui_steps.length).toBeGreaterThanOrEqual(3);
      expect(scenario.preconditions.length).toBeGreaterThanOrEqual(1);
      expect(scenario.expected_result.length).toBeGreaterThan(20);
      expect(scenario.failure_or_recovery).toContain("判");
      expect(scenario.cleanup_steps.length).toBeGreaterThanOrEqual(1);
    }
  });

  it("keeps the gate honest: the manifest states the verifier role and NOT_TESTED rule", () => {
    expect(manifestRaw).toContain("client_operation_verifier");
    expect(manifestRaw).toContain("NOT_TESTED");
  });
});

describe("fixtures/manifests", () => {
  it("accepts the foreign TASK-I0.1-002 fixture (adapter must be missing at runtime)", () => {
    const parsed = parseManifest(fixture002Raw, "fixtures/manifests/TASK-I0.1-002.client-scenario.yaml");
    expect(parsed.ok).toBe(true);
    if (!parsed.ok) return;
    expect(parsed.manifest.task_id).toBe("TASK-I0.1-002");
    expect(parsed.manifest.scenarios).toHaveLength(2);
  });

  it("rejects the invalid fixture and names the missing field", () => {
    const parsed = parseManifest(invalidRaw, "fixtures/manifests/invalid-missing-ui-steps.yaml");
    expect(parsed.ok).toBe(false);
    if (parsed.ok) return;
    expect(parsed.error.code).toBe("MANIFEST_INVALID");
    expect(parsed.error.field).toBe("scenarios[0].ui_steps");
  });
});
