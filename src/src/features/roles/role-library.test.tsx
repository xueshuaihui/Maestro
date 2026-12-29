import test from "node:test";
import assert from "node:assert/strict";

import { renderToStaticMarkup } from "react-dom/server";
import { Table } from "@maestro/ui";

import {
  asAsset,
  type AssetView,
  type IpcClient,
  type PublishAssetParams,
  type UpdateRoleDraftParams,
} from "../../shared/api/ipc.js";
import {
  RoleLibraryPage,
  isBuiltinJob,
  pendingDraftVersionId,
  publishRoleFlow,
  roleColumns,
  updateRoleDraftFlow,
} from "./RoleLibraryPage.js";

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

const PUBLISHED_WITH_DRAFT: AssetView = {
  asset_id: "role-87654321",
  version_id: "role-v1-87654321",
  draft_version_id: "role-v2-87654321",
  name: "已发布岗位（有草稿）",
  status: "published",
  deprecated_at: null,
  deprecated_by: null,
  superseded_by_version_id: null,
  version: 2,
};

const PUBLISHED_CLEAN: AssetView = {
  ...PUBLISHED_WITH_DRAFT,
  draft_version_id: null,
  name: "已发布岗位",
  version: 1,
};

/** Minimal fake client that records the real wire arguments of the flow. */
function fakeClient(options: {
  readonly role: AssetView;
  readonly draftVersionId?: string;
  readonly updateError?: Record<string, unknown>;
  readonly publishError?: Record<string, unknown>;
  readonly listWithDraft?: AssetView;
}) {
  const calls: {
    update?: UpdateRoleDraftParams;
    publish?: PublishAssetParams;
    list: number;
  } = { list: 0 };
  let publishedRole: AssetView = options.role;
  const client = {
    listRoles: async () => {
      calls.list += 1;
      return { items: [calls.publish ? publishedRole : (options.listWithDraft ?? options.role)] };
    },
    updateRoleDraft: async (params: UpdateRoleDraftParams) => {
      calls.update = params;
      if (options.updateError !== undefined) throw options.updateError;
      return asAsset({
        asset_id: params.roleId,
        version_id: options.draftVersionId ?? "role-v2-87654321",
        status: "draft",
        deprecated_at: null,
        deprecated_by: null,
        superseded_by_version_id: null,
        version: (options.role.version ?? 1) + 1,
      });
    },
    publishRole: async (params: PublishAssetParams) => {
      calls.publish = params;
      if (options.publishError !== undefined) throw options.publishError;
      publishedRole = asAsset({
        asset_id: params.assetId,
        version_id: params.draftVersionId,
        status: "published",
        deprecated_at: null,
        deprecated_by: null,
        superseded_by_version_id: null,
        version: (options.role.version ?? 1) + 1,
      });
      return publishedRole;
    },
  };
  return { client: client as unknown as IpcClient, calls };
}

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
  assert.ok(html.includes("draft_version_id"));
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

test("I2-T01 publish button is reachable for a published role with a pending draft", () => {
  assert.equal(pendingDraftVersionId(BUILTIN), null);
  assert.equal(pendingDraftVersionId(PUBLISHED_CLEAN), null);
  assert.equal(pendingDraftVersionId(CUSTOM), CUSTOM.version_id);
  assert.equal(pendingDraftVersionId(PUBLISHED_WITH_DRAFT), "role-v2-87654321");

  const actionsOf = (role: AssetView, busy = false) => {
    const column = roleColumns(busy, () => {}, () => {}).find((item) => item.key === "actions");
    assert.ok(column?.render !== undefined);
    return renderToStaticMarkup(column.render(undefined, role));
  };
  const pending = actionsOf(PUBLISHED_WITH_DRAFT);
  assert.equal(pending.includes("仅存在待发布草稿时可发布"), false);
  assert.equal(pending.includes("disabled"), false, "pending draft publish button must be enabled");
  assert.match(pending, /发\s*布/);
  const clean = actionsOf(PUBLISHED_CLEAN);
  assert.ok(clean.includes("仅存在待发布草稿时可发布"));
  assert.ok(clean.includes("disabled"));
  assert.ok(actionsOf(BUILTIN).includes("disabled"));
  assert.ok(actionsOf(PUBLISHED_WITH_DRAFT, true).includes("disabled"));
});

test("I2-T01 additive draft_version_id parses strictly on AssetView", () => {
  const recovered = asAsset({
    asset_id: "role-87654321",
    version_id: "role-v1-87654321",
    status: "published",
    draft_version_id: "role-v2-87654321",
    deprecated_at: null,
    deprecated_by: null,
    superseded_by_version_id: null,
  });
  assert.equal(recovered.draft_version_id, "role-v2-87654321");
  assert.equal(asAsset({ ...recovered, draft_version_id: null }).draft_version_id, null);
  assert.throws(
    () => asAsset({ ...recovered, draft_version_id: 42 }),
    /Asset\.draft_version_id must be a string or null/,
  );
});

test("I2-T01 updateDraft → publish reaches the real draft version (even after refresh)", async () => {
  const { client, calls } = fakeClient({ role: PUBLISHED_CLEAN });
  const update = await updateRoleDraftFlow(client, PUBLISHED_CLEAN, {
    name: "已发布岗位",
    responsibility: "review Rust PRs",
    skills: ["rust"],
  });
  assert.equal(update.error, undefined);
  assert.deepEqual(update.draftVersionByAsset, {
    "role-87654321": "role-v2-87654321",
  });
  assert.equal(calls.update?.expectedVersion, 1);
  assert.ok(update.outcome?.includes("state=ROLE_DRAFT_UPDATED"));

  // Fresh component instance / page refresh: no in-memory map at all.
  const refreshed = await publishRoleFlow(client, PUBLISHED_WITH_DRAFT);
  assert.equal(refreshed.error, undefined);
  assert.equal(calls.publish?.draftVersionId, "role-v2-87654321");
  assert.ok(refreshed.outcome?.includes("state=ROLE_PUBLISHED"));

  // With local state present, the newly written draft id wins.
  const local = await publishRoleFlow(client, PUBLISHED_WITH_DRAFT, {
    "role-87654321": "role-v3-87654321",
  });
  assert.equal(local.error, undefined);
  assert.equal(calls.publish?.draftVersionId, "role-v3-87654321");
});

test("I2-T01 negative updateDraft paths cannot publish and surface the exact error", async () => {
  const negatives = [
    {
      label: "non-subset qualification",
      error: {
        code: "IPC_INVALID_ARGUMENT",
        message:
          "team member role qualification must be included in employee global role qualification",
        retryable: false,
        correlation_id: "cid-subset-01",
      },
      expected:
        "team member role qualification must be included in employee global role qualification",
    },
    {
      label: "empty qualification",
      error: {
        code: "IPC_INVALID_ARGUMENT",
        message: "draft.responsibility must not be empty",
        retryable: false,
        correlation_id: "cid-empty-01",
      },
      expected: "draft.responsibility must not be empty",
    },
    {
      label: "version conflict",
      error: {
        code: "VERSION_CONFLICT",
        message: "expected_version 1 does not match current role version 2",
        retryable: false,
        correlation_id: "cid-conflict-01",
      },
      expected: "expected_version 1 does not match current role version 2",
    },
  ];
  for (const negative of negatives) {
    const { client, calls } = fakeClient({ role: PUBLISHED_CLEAN, updateError: negative.error });
    const update = await updateRoleDraftFlow(client, PUBLISHED_CLEAN, {
      name: "已发布岗位",
      responsibility: "",
    });
    assert.equal(update.outcome, undefined, `${negative.label}: no draft outcome`);
    assert.equal(update.draftVersionByAsset, undefined, `${negative.label}: no draft version`);
    assert.equal(update.error?.code, negative.error.code, negative.label);
    assert.equal(update.error?.message, negative.expected, negative.label);
    assert.equal(update.error?.correlation_id, negative.error.correlation_id, negative.label);
    assert.equal(calls.publish, undefined, `${negative.label}: publish must not be invoked`);
    const publish = await publishRoleFlow(client, PUBLISHED_CLEAN, update.draftVersionByAsset);
    assert.equal(publish.error?.code, "IPC_INVALID_ARGUMENT", negative.label);
    assert.equal(calls.publish, undefined, `${negative.label}: publish stays fail-closed`);
  }
});

test("I2-T01 publish failure is displayed verbatim instead of a success state", async () => {
  const failure = {
    code: "IPC_INVALID_ARGUMENT",
    message: "draft_version_id is not a draft version of this asset",
    retryable: false,
    correlation_id: "cid-publish-fail",
  };
  const { client, calls } = fakeClient({ role: PUBLISHED_WITH_DRAFT, publishError: failure });
  const result = await publishRoleFlow(client, PUBLISHED_WITH_DRAFT);
  assert.equal(result.outcome, undefined);
  assert.equal(result.error?.code, failure.code);
  assert.equal(result.error?.message, failure.message);
  assert.equal(result.error?.correlation_id, failure.correlation_id);
  assert.equal(calls.publish?.draftVersionId, "role-v2-87654321");
});
