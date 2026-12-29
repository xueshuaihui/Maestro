import test from "node:test";
import assert from "node:assert/strict";

import { renderToStaticMarkup } from "react-dom/server";
import { Table } from "@maestro/ui";

import type { AssetView } from "../../shared/api/ipc.js";
import { RoleLibraryPage, isBuiltinJob, roleColumns } from "./RoleLibraryPage.js";

const BUILTIN: AssetView = {
  asset_id: "builtin:product_manager",
  version_id: "builtin:product_manager:v1",
  name: "产品经理",
  status: "published",
  deprecated_at: null,
  deprecated_by: null,
  superseded_by_version_id: null,
  version: 1,
};

const CUSTOM: AssetView = {
  asset_id: "role-12345678",
  version_id: "role-v1-12345678",
  name: "自建岗位",
  status: "draft",
  deprecated_at: null,
  deprecated_by: null,
  superseded_by_version_id: null,
  version: 1,
};

test("F1 role library: visible language is 岗位库 and wire identifiers remain role.*", () => {
  const html = renderToStaticMarkup(<RoleLibraryPage client={{} as never} />);
  assert.ok(html.includes('aria-label="岗位库"'));
  assert.ok(html.includes("新建岗位草稿"));
  assert.ok(html.includes('aria-label="岗位名称"'));
  assert.ok(html.includes('aria-label="岗位职责"'));
  assert.ok(html.includes('aria-label="岗位技能"'));
  assert.ok(html.includes("新建岗位"));
  assert.ok(html.includes("岗位列表"));
  assert.ok(html.includes("role.create"));
  assert.ok(html.includes("role.updateDraft"));
  assert.ok(html.includes("role.publish"));
  assert.ok(html.includes("role.list"));
  assert.ok(html.includes("编辑草稿"));
});

test("F1 role library: built-in jobs are shown as read-only templates", () => {
  assert.equal(isBuiltinJob(BUILTIN), true);
  assert.equal(isBuiltinJob(CUSTOM), false);

  const html = renderToStaticMarkup(
    <Table
      rowKey="asset_id"
      dataSource={[BUILTIN, CUSTOM]}
      columns={roleColumns(false, () => {})}
      pagination={false}
    />,
  );
  assert.ok(html.includes("内置岗位（只读模板）"));
  assert.ok(html.includes("自建岗位"));
  assert.ok(html.includes("产品经理"));
  assert.ok(html.includes("只读"));
  assert.ok(html.includes("disabled"), "built-in publish button must be disabled");
});
