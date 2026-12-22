import test from "node:test";
import assert from "node:assert/strict";

import { renderToStaticMarkup } from "react-dom/server";

import type { IpcClient } from "../../shared/api/ipc.js";
import {
  IterationPlanPage,
  buildTaskInput,
  type TaskForm,
} from "./IterationPlanPage.js";

const BASE_FORM: TaskForm = {
  iterationId: "it-1",
  taskKey: "T-1",
  title: "实现岗位匹配",
  acceptanceCriteria: "可领取, 可验证",
  dependencyTaskKeys: "",
  requiredRoleVersionId: "",
};

test("S4-A iteration plan: the task form renders the 所需角色版本 input", () => {
  const stubClient = {} as unknown as IpcClient;
  const html = renderToStaticMarkup(<IterationPlanPage client={stubClient} />);
  assert.ok(html.includes('aria-label="所需角色版本"'), "required role version input must render");
  assert.ok(html.includes("required_role_version_id"), "placeholder must name the wire field");
  assert.ok(html.includes("新建任务"));
  assert.ok(html.includes('aria-label="依赖任务键"'), "existing dependency input must stay");
});

test("S4-A iteration plan: buildTaskInput omits a blank requiredRoleVersionId", () => {
  const input = buildTaskInput(BASE_FORM, "it-1");
  assert.equal(Object.hasOwn(input, "requiredRoleVersionId"), false);
  assert.equal(Object.hasOwn(input, "dependencyTaskKeys"), false);
  assert.equal(input.taskKey, "T-1");
  assert.equal(input.title, "实现岗位匹配");
  assert.equal(input.iterationId, "it-1");
  assert.deepEqual(input.acceptanceCriteria, ["可领取", "可验证"]);

  const whitespace = buildTaskInput({ ...BASE_FORM, requiredRoleVersionId: "   " }, "it-1");
  assert.equal(Object.hasOwn(whitespace, "requiredRoleVersionId"), false);
});

test("S4-A iteration plan: buildTaskInput trims and forwards requiredRoleVersionId", () => {
  const input = buildTaskInput(
    {
      ...BASE_FORM,
      dependencyTaskKeys: "T-0, T-00",
      requiredRoleVersionId: "  builtin:product_manager:v1  ",
    },
    "it-2",
  );
  assert.equal(input.requiredRoleVersionId, "builtin:product_manager:v1");
  assert.deepEqual(input.dependencyTaskKeys, ["T-0", "T-00"]);
  assert.equal(input.iterationId, "it-2");
});
