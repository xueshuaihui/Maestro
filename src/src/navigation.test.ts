import test from "node:test";
import assert from "node:assert/strict";

import {
  DESIGN_SYSTEM_PATH,
  DIAGNOSTICS_PATH,
  LEGACY_REDIRECTS,
  NAV_GROUPS,
  NAV_ITEMS,
  OVERVIEW_PATH,
  RUNTIME_PATH,
  isKnownPath,
  isLegacyPath,
  labelForPath,
  legacyRedirectTarget,
  resolveLegacyHashTarget,
} from "./features/navigation/navigation.js";
import {
  backRoute,
  createRouteState,
  forwardRoute,
  hashToPath,
  hashToQuery,
  pathToHash,
  pushRoute,
  syncRouteFromHash,
} from "./features/navigation/router.js";

const EXPECTED_LABELS = [
  "组织总览",
  "工作与项目",
  "Agent 协作",
  "AI 组织",
  "工作流中心",
  "知识中心",
  "执行环境",
  "质量与治理",
];

const EXPECTED_GROUPS = ["WORKSPACE", "ORGANIZATION", "INFRASTRUCTURE"];

const EXPECTED_REDIRECTS: Readonly<Record<string, string>> = {
  "/startup-cli": "/runtime",
  "/work-items": "/work",
  "/execution-center": "/workflow?tab=runs",
  "/teams": "/org?tab=structure",
  "/workflows": "/workflow?tab=templates",
  "/employees": "/org?tab=employees",
  "/roles": "/org?tab=roles",
  "/artifacts-events": "/work?tab=artifacts",
  "/projects": "/work",
  "/iterations": "/work?tab=board",
  "/workspaces-integrations": "/work",
  "/defects-rework": "/quality",
  "/run-queue": "/workflow?tab=runs",
  "/settings": "/runtime",
};

test("TC-001 success: eight first-level entries, three groups and fourteen redirects", () => {
  assert.deepEqual(NAV_GROUPS, EXPECTED_GROUPS);
  assert.deepEqual(
    NAV_ITEMS.map((entry) => entry.label),
    EXPECTED_LABELS,
  );
  assert.deepEqual(
    NAV_ITEMS.map((entry) => entry.path),
    ["/overview", "/work", "/collab", "/org", "/workflow", "/knowledge", "/runtime", "/quality"],
  );
  assert.equal(new Set(NAV_ITEMS.map((entry) => entry.path)).size, 8);
  assert.equal(NAV_ITEMS.length, 8);
  assert.deepEqual(LEGACY_REDIRECTS, EXPECTED_REDIRECTS);
  assert.equal(Object.keys(LEGACY_REDIRECTS).length, 14);
  for (const entry of NAV_ITEMS) {
    assert.equal(isKnownPath(entry.path), true);
    assert.equal(isLegacyPath(entry.path), false);
  }
  assert.equal(isKnownPath(DIAGNOSTICS_PATH), true);
  assert.equal(isKnownPath(DESIGN_SYSTEM_PATH), true);
  assert.equal(isKnownPath("/work-items"), false);
  assert.equal(isKnownPath("/unknown"), false);
  assert.equal(labelForPath("/workflow"), "工作流中心");
  assert.equal(labelForPath(DIAGNOSTICS_PATH), "Dev / Diagnostics");
  assert.equal(RUNTIME_PATH, "/runtime");
  assert.equal(OVERVIEW_PATH, "/overview");
});

test("TC-001 recovery: route history supports back and forward without duplicates", () => {
  const first = createRouteState("/work");
  const second = pushRoute(first, "/workflow", { tab: "runs" });
  const third = pushRoute(second, DIAGNOSTICS_PATH);
  assert.equal(third.path, DIAGNOSTICS_PATH);
  assert.deepEqual(backRoute(third).path, "/workflow");
  assert.deepEqual(backRoute(third).query, { tab: "runs" });
  assert.deepEqual(forwardRoute(backRoute(third)).path, DIAGNOSTICS_PATH);
  assert.equal(backRoute(first).path, "/work", "back at first entry must be stable");
  assert.equal(
    forwardRoute(third).path,
    DIAGNOSTICS_PATH,
    "forward at last entry must be stable",
  );
  assert.equal(pushRoute(third, DIAGNOSTICS_PATH), third);
});

test("TC-001 boundary: hash changes mirror into stable routes and legacy redirects", () => {
  const state = createRouteState("/work");
  assert.equal(pathToHash("/org"), "#/org");
  assert.equal(pathToHash("/work", { projectId: "p1", workItemId: "w1", tab: "board" }), "#/work?projectId=p1&workItemId=w1&tab=board");
  assert.equal(hashToPath(""), "/");
  assert.equal(hashToPath("#/org"), "/org");
  assert.deepEqual(hashToQuery("#/work?projectId=p1&tab=board"), { projectId: "p1", tab: "board" });
  assert.equal(syncRouteFromHash(state, "#/org").path, "/org");
  assert.equal(syncRouteFromHash(state, "#/work"), state);
  for (const [legacy, target] of Object.entries(EXPECTED_REDIRECTS)) {
    assert.equal(isLegacyPath(legacy), true);
    assert.equal(legacyRedirectTarget(legacy), target);
    assert.equal(resolveLegacyHashTarget(legacy), target);
  }
  assert.equal(resolveLegacyHashTarget("/work"), undefined);
  assert.equal(resolveLegacyHashTarget("/execution-center", { projectId: "p1" }), "/workflow?projectId=p1&tab=runs");
});
