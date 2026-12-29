import test from "node:test";
import assert from "node:assert/strict";

import { renderToStaticMarkup } from "react-dom/server";

import { App } from "../../app/App.js";
import type { IpcClient } from "../../shared/api/ipc.js";

const CLIENT = {} as IpcClient;
const GLOBALS = globalThis as unknown as { window?: unknown };

/** SSR the real shell at a given hash without a browser environment. */
function renderAtHash(hash: string): string {
  const previous = GLOBALS.window;
  GLOBALS.window = {
    location: { hash },
    history: { replaceState: () => undefined },
    addEventListener: () => undefined,
    removeEventListener: () => undefined,
  };
  try {
    return renderToStaticMarkup(<App client={CLIENT} />);
  } finally {
    if (previous === undefined) delete GLOBALS.window;
    else GLOBALS.window = previous;
  }
}

function assertRoleLibrary(html: string): void {
  assert.ok(html.includes('aria-label="岗位库"'), "role library section must be mounted");
  assert.ok(html.includes("岗位库 / 角色"), "AX-readable role entry copy must be visible");
  assert.ok(html.includes("新建岗位草稿"));
  assert.ok(html.includes("岗位列表"));
  assert.ok(html.includes("AI 组织"));
  assert.equal(html.includes("P09"), false, "internal page codes must not leak into the UI");
}

test("I2-T01 #/org default view and #/org?tab=roles mount the role library", () => {
  for (const hash of ["#/org", "#/org?tab=roles"]) {
    assertRoleLibrary(renderAtHash(hash));
  }
});

test("I2-T01 other org sub-tabs stay on the container placeholder", () => {
  const html = renderAtHash("#/org?tab=structure");
  assert.ok(html.includes('aria-label="AI 组织"'));
  assert.ok(html.includes('class="maestro-status"'));
  assert.equal(html.includes('aria-label="岗位库"'), false);
  assert.equal(html.includes("新建岗位草稿"), false);
});

test("I2-T01 /diagnostics keeps its Dev / Diagnostics title and unaffected routes", () => {
  const diagnostics = renderAtHash("#/diagnostics");
  assert.ok(diagnostics.includes("Dev / Diagnostics"));
  assert.equal(diagnostics.includes('aria-label="岗位库"'), false);

  for (const [hash, expected] of [
    ["#/overview", "组织总览"],
    ["#/work", "工作与项目"],
    ["#/workflow", "工作流库"],
    ["#/quality", "质量与治理"],
    ["#/runtime", "执行环境"],
  ] as const) {
    const html = renderAtHash(hash);
    assert.ok(html.includes(expected), `${hash} must keep ${expected}`);
    assert.equal(html.includes('aria-label="岗位库"'), false, `${hash} must not mount role library`);
  }
});
