import test from "node:test";
import assert from "node:assert/strict";

import {
  DEFAULT_LAYOUT,
  LAYOUT_STORAGE_KEY,
  clampInspectorWidth,
  clampSiderWidth,
  contextToQuery,
  loadLayout,
  parseLayout,
  saveLayout,
  validateContext,
  validateRouteContext,
  type LayoutState,
  type LayoutStorage,
} from "./features/navigation/layout.js";

function memoryStorage(initial: Record<string, string> = {}): LayoutStorage & {
  readonly data: Record<string, string>;
} {
  const data = { ...initial };
  return {
    data,
    getItem: (key) => (Object.prototype.hasOwnProperty.call(data, key) ? (data[key] ?? null) : null),
    setItem: (key, value) => {
      data[key] = value;
    },
  };
}

const DAEMON_PROJECTS = [{ id: "p1" }, { id: "p2" }];
const DAEMON_WORK_ITEMS = [
  { id: "w1", project_id: "p1" },
  { id: "w2", project_id: "p2" },
];

test("layout persistence: key, defaults, clamping and round-trip", () => {
  const storage = memoryStorage();
  assert.deepEqual(loadLayout(storage), DEFAULT_LAYOUT);
  const layout: LayoutState = {
    siderCollapsed: true,
    siderWidth: 310,
    inspectorOpen: true,
    inspectorWidth: 420,
    lastProjectId: "p1",
    lastWorkItemId: "w1",
  };
  saveLayout(layout, storage);
  assert.equal(Object.keys(storage.data).length, 1);
  assert.ok(Object.prototype.hasOwnProperty.call(storage.data, LAYOUT_STORAGE_KEY));
  assert.deepEqual(loadLayout(storage), layout);
  assert.equal(clampSiderWidth(10), 180);
  assert.equal(clampSiderWidth(9999), 420);
  assert.equal(clampInspectorWidth(10), 240);
  assert.equal(clampInspectorWidth(9999), 560);
  assert.deepEqual(parseLayout({ siderWidth: Number.NaN, bad: 1 }), DEFAULT_LAYOUT);
  assert.deepEqual(loadLayout(memoryStorage({ [LAYOUT_STORAGE_KEY]: "{broken" })), DEFAULT_LAYOUT);
});

test("layout hierarchy: ORG <= PROJECT <= WORK_ITEM validated against Daemon data", () => {
  assert.deepEqual(
    validateContext({ projectId: "p1", workItemId: "w1" }, DAEMON_PROJECTS, DAEMON_WORK_ITEMS),
    { projectId: "p1", workItemId: "w1", downgraded: false, offline: false },
  );
  // Work item exists but belongs to another project -> downgrade to S-PROJECT.
  assert.deepEqual(
    validateContext({ projectId: "p1", workItemId: "w2" }, DAEMON_PROJECTS, DAEMON_WORK_ITEMS),
    { projectId: "p1", workItemId: null, downgraded: true, offline: false },
  );
  // Unknown project -> downgrade to S-ORG and clear work item too.
  assert.deepEqual(
    validateContext({ projectId: "ghost", workItemId: "w1" }, DAEMON_PROJECTS, DAEMON_WORK_ITEMS),
    { projectId: null, workItemId: null, downgraded: true, offline: false },
  );
  // Child ID without a parent never survives.
  assert.deepEqual(
    validateContext({ projectId: null, workItemId: "w1" }, DAEMON_PROJECTS, DAEMON_WORK_ITEMS),
    { projectId: null, workItemId: null, downgraded: true, offline: false },
  );
});

test("refresh restore: hash query wins, invalid IDs are cleared, offline keeps IDs", () => {
  const persisted: LayoutState = {
    ...DEFAULT_LAYOUT,
    siderCollapsed: true,
    siderWidth: 288,
    inspectorOpen: true,
    inspectorWidth: 360,
    lastProjectId: "p1",
    lastWorkItemId: "w1",
  };
  // Refresh restores layout and validates the hash query against Daemon data.
  assert.deepEqual(
    validateRouteContext("#/work?projectId=p2&workItemId=w2&tab=board", persisted, DAEMON_PROJECTS, DAEMON_WORK_ITEMS),
    { projectId: "p2", workItemId: "w2", downgraded: false, offline: false },
  );
  assert.deepEqual(
    validateRouteContext("#/work?projectId=p2&workItemId=w1", persisted, DAEMON_PROJECTS, DAEMON_WORK_ITEMS),
    { projectId: "p2", workItemId: null, downgraded: true, offline: false },
  );
  assert.deepEqual(
    validateRouteContext("#/overview", persisted, DAEMON_PROJECTS, DAEMON_WORK_ITEMS),
    { projectId: "p1", workItemId: "w1", downgraded: false, offline: false },
  );
  // S-OFFLINE: Daemon unavailable -> keep last valid context without overwriting.
  assert.deepEqual(
    validateRouteContext("#/work?projectId=ghost", persisted, null, null),
    { projectId: "ghost", workItemId: "w1", downgraded: false, offline: true },
  );
  assert.deepEqual(
    contextToQuery({ projectId: "p1", workItemId: "w1" }, "board"),
    { projectId: "p1", workItemId: "w1", tab: "board" },
  );
});
