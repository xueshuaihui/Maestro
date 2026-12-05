import { readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

import { describe, expect, it } from "vitest";

import {
  AC_REF_PATTERN,
  checkAcceptanceRef,
  parseAcceptanceSets,
  registryPathFor,
  resolveAcceptanceSet,
  type TaskRegistrySource,
} from "./taskRegistry";

const REAL_REGISTRY = readFileSync(
  resolve(dirname(fileURLToPath(import.meta.url)), "../../../../../../tasks/tasks.yaml"),
  "utf8",
);

describe("task registry parsing", () => {
  it("derives AC ids positionally from acceptance_criteria_items", () => {
    const sets = parseAcceptanceSets(
      "tasks:\n" +
        "- task_id: TASK-X-001\n" +
        "  acceptance_criteria_items: [a, b, c]\n" +
        "- task_id: TASK-X-002\n" +
        "  acceptance_criteria_items: []\n",
    );
    expect(sets.get("TASK-X-001")).toEqual(["AC-01", "AC-02", "AC-03"]);
    expect(sets.get("TASK-X-002")).toEqual([]);
  });

  it("reads the repository's real registry: 001 has AC-01..AC-04, 002 has three", () => {
    const sets = parseAcceptanceSets(REAL_REGISTRY);
    expect(sets.get("TASK-I0.1-001")).toEqual(["AC-01", "AC-02", "AC-03", "AC-04"]);
    expect(sets.get("TASK-I0.1-002")).toHaveLength(3);
    expect(sets.has("TASK-I0.1-999")).toBe(false);
  });

  it("refuses a registry without a tasks list instead of guessing", () => {
    expect(() => parseAcceptanceSets("tasks: nope\n")).toThrow();
    expect(() => parseAcceptanceSets("not: a registry\n")).toThrow();
  });
});

describe("acceptance_ref verdicts", () => {
  const verified = {
    state: "verified" as const,
    task_id: "TASK-I0.1-001",
    refs: ["AC-01", "AC-02", "AC-03", "AC-04"],
    path: "/fake/tasks/tasks.yaml",
  };
  const unverified = {
    state: "unverified" as const,
    task_id: "TASK-I0.1-001",
    reason: "registry unreadable (TASK_REGISTRY_UNVERIFIED: nope)",
    path: "/fake/tasks/tasks.yaml",
  };

  it("accepts only refs in the task's own set", () => {
    expect(AC_REF_PATTERN.test("AC-01")).toBe(true);
    expect(checkAcceptanceRef("AC-01", verified)).toMatchObject({ ok: true, ref: "AC-01" });
    const ac99 = checkAcceptanceRef("AC-99", verified);
    expect(ac99.ok).toBe(false);
    if (!ac99.ok) expect(ac99.code).toBe("AC_REF_NOT_IN_TASK");
    const ac05 = checkAcceptanceRef("AC-05", verified);
    expect(ac05.ok).toBe(false);
    if (!ac05.ok) {
      expect(ac05.code).toBe("AC_REF_NOT_IN_TASK");
      expect(ac05.message).toContain("AC-01, AC-02, AC-03, AC-04");
    }
  });

  it("rejects a malformed id before looking at any set", () => {
    for (const bad of ["AC-3", "ac-01", "AC-001", "AC-XX", "01"]) {
      const verdict = checkAcceptanceRef(bad, verified);
      expect(verdict.ok, bad).toBe(false);
      if (!verdict.ok) expect(verdict.code).toBe("AC_REF_INVALID");
    }
    // Even with an unreachable registry, an out-of-shape id is AC_REF_INVALID.
    const malformed = checkAcceptanceRef("AC-3", unverified);
    expect(malformed.ok).toBe(false);
    if (!malformed.ok) expect(malformed.code).toBe("AC_REF_INVALID");
  });

  it("fails closed when the set is unverified", () => {
    const verdict = checkAcceptanceRef("AC-01", unverified);
    expect(verdict.ok).toBe(false);
    if (!verdict.ok) {
      expect(verdict.code).toBe("AC_SET_UNVERIFIED");
      expect(verdict.message).toContain("TASK_REGISTRY_UNVERIFIED");
    }
  });
});

describe("resolveAcceptanceSet", () => {
  const source = (text: string): TaskRegistrySource => ({
    readTaskRegistry: async (): Promise<string> => text,
  });

  it("resolves the real AC set for a known task", async () => {
    const state = await resolveAcceptanceSet(source(REAL_REGISTRY), "/repo/docs/spikes/i0.1", "TASK-I0.1-001");
    expect(state.state).toBe("verified");
    if (state.state === "verified") expect(state.refs).toEqual(["AC-01", "AC-02", "AC-03", "AC-04"]);
    expect(state.path).toBe("/repo/docs/spikes/i0.1/../../tasks/tasks.yaml");
  });

  it("is unverified (never silently accepting) without a spike root", async () => {
    const state = await resolveAcceptanceSet(source(REAL_REGISTRY), null, "TASK-I0.1-001");
    expect(state.state).toBe("unverified");
    if (state.state === "unverified") expect(state.reason).toContain("no spike root");
  });

  it("is unverified when the registry read fails", async () => {
    const state = await resolveAcceptanceSet(
      {
        readTaskRegistry: async (): Promise<string> => {
          throw new Error("TASK_REGISTRY_UNVERIFIED: /x/../../tasks/tasks.yaml (No such file)");
        },
      },
      "/x",
      "TASK-I0.1-001",
    );
    expect(state.state).toBe("unverified");
    if (state.state === "unverified") expect(state.reason).toContain("registry unreadable");
  });

  it("is unverified for a task the registry does not declare", async () => {
    const state = await resolveAcceptanceSet(source(REAL_REGISTRY), "/repo/docs/spikes/i0.1", "TASK-I0.1-999");
    expect(state.state).toBe("unverified");
    if (state.state === "unverified") expect(state.reason).toContain("not declared in the task registry");
  });

  it("builds the documented registry path relative to the spike root", () => {
    expect(registryPathFor("/repo/docs/spikes/i0.1/")).toBe("/repo/docs/spikes/i0.1/../../tasks/tasks.yaml");
  });
});
