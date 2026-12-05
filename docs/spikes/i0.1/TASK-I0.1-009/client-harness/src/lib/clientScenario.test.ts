/**
 * Guards the two files the client gate depends on:
 *  - client-scenario.yaml (4 scenarios, AC-01..04 one-to-one)
 *  - fixtures/manifests/*.yaml (one foreign valid manifest, one invalid sample)
 *
 * If any of these regress, `pnpm test` fails — the loader cannot silently start
 * showing a different scenario list than the task card froze.
 */

import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

import { describe, expect, it } from "vitest";

import manifestRaw from "../../client-scenario.yaml?raw";
import fixture002Raw from "../../fixtures/manifests/TASK-I0.1-002.client-scenario.yaml?raw";
import invalidRaw from "../../fixtures/manifests/invalid-missing-ui-steps.yaml?raw";
import { acceptanceRefs, parseManifest } from "./manifest";

const EXPECTED_IDS = [
  "CLIENT-TASK-I0.1-009-01",
  "CLIENT-TASK-I0.1-009-02",
  "CLIENT-TASK-I0.1-009-03",
  "CLIENT-TASK-I0.1-009-04",
];

const HERE = dirname(fileURLToPath(import.meta.url));
/** `spikes/i0.1/TASK-I0.1-009/client-harness/client-scenario.yaml` */
const HARNESS_MANIFEST = resolve(HERE, "../../client-scenario.yaml");
/** `spikes/i0.1/TASK-I0.1-009/client-scenario.yaml` (the task-card authority) */
const ROOT_MANIFEST = resolve(HERE, "../../../client-scenario.yaml");

function sha256(text: string): string {
  return createHash("sha256").update(text).digest("hex");
}

describe("client-scenario.yaml", () => {
  const parsed = parseManifest(manifestRaw, "client-scenario.yaml");

  it("is valid and declares the task identity", () => {
    expect(parsed.ok).toBe(true);
    if (!parsed.ok) return;
    expect(parsed.manifest.task_id).toBe("TASK-I0.1-009");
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

describe("single source of truth for the 009 manifest (CR R-4)", () => {
  it("keeps the root manifest and the harness copy byte-identical (same sha256)", () => {
    const rootText = readFileSync(ROOT_MANIFEST, "utf8");
    const harnessText = readFileSync(HARNESS_MANIFEST, "utf8");
    expect(rootText).toBe(harnessText);
    expect(sha256(rootText)).toBe(sha256(harnessText));
  });

  it("quotes the e48b655 baseline in the root manifest, never the superseded one", () => {
    const rootText = readFileSync(ROOT_MANIFEST, "utf8");
    expect(rootText).toContain("e48b655");
    // Split so the superseded commit id itself never appears in the tree
    // (`grep -r <id>` must stay empty); the assertion is the same.
    const superseded = ["fe4fb", "61e"].join("");
    expect(rootText).not.toContain(superseded);
    expect(rootText).not.toContain(`baseline=${superseded}`);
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
