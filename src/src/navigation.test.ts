import test from "node:test";
import assert from "node:assert/strict";

import { DIAGNOSTICS_PATH, NAV_ITEMS, isKnownPath, labelForPath } from "./features/navigation/navigation.js";
import {
  backRoute,
  createRouteState,
  forwardRoute,
  hashToPath,
  pathToHash,
  pushRoute,
  syncRouteFromHash,
} from "./features/navigation/router.js";

const EXPECTED_LABELS = [
  "启动与资源",
  "需求工作台",
  "执行中心",
  "团队库",
  "工作流库",
  "员工档案",
  "角色库",
  "产物与事件",
  "项目与仓库",
  "研发计划",
  "工作区与集成",
  "缺陷与返工",
  "运行队列",
  "系统设置",
];

test("TC-001 success: fourteen first-level entries match docs/03 §11 exactly", () => {
  assert.deepEqual(
    NAV_ITEMS.map((entry) => entry.label),
    EXPECTED_LABELS,
  );
  assert.equal(new Set(NAV_ITEMS.map((entry) => entry.path)).size, 14);
  assert.equal(isKnownPath("/work-items"), true);
  assert.equal(isKnownPath(DIAGNOSTICS_PATH), true);
  assert.equal(isKnownPath("/unknown"), false);
  assert.equal(labelForPath("/run-queue"), "运行队列");
});

test("TC-001 recovery: route history supports back and forward without duplicates", () => {
  const first = createRouteState("/work-items");
  const second = pushRoute(first, "/run-queue");
  const third = pushRoute(second, DIAGNOSTICS_PATH);
  assert.equal(third.path, DIAGNOSTICS_PATH);
  assert.deepEqual(backRoute(third).path, "/run-queue");
  assert.deepEqual(forwardRoute(backRoute(third)).path, DIAGNOSTICS_PATH);
  assert.equal(backRoute(first).path, "/work-items", "back at first entry must be stable");
  assert.equal(
    forwardRoute(third).path,
    DIAGNOSTICS_PATH,
    "forward at last entry must be stable",
  );
  assert.equal(pushRoute(third, DIAGNOSTICS_PATH), third);
});

test("TC-001 boundary: hash changes mirror into stable routes", () => {
  const state = createRouteState("/work-items");
  assert.equal(pathToHash("/teams"), "#/teams");
  assert.equal(hashToPath(""), "/");
  assert.equal(hashToPath("#/teams"), "/teams");
  assert.equal(syncRouteFromHash(state, "#/teams").path, "/teams");
  assert.equal(syncRouteFromHash(state, "#/work-items"), state);
});
