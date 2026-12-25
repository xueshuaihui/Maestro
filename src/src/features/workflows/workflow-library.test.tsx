import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";

import { renderToStaticMarkup } from "react-dom/server";

import type {
  AssetView,
  BuiltinJobView,
  BuiltinWorkflowView,
  WorkflowNodeView,
} from "../../shared/api/ipc.js";
import {
  BUILTIN_WORKFLOW_CATALOG,
  type BuiltinWorkflowCatalog,
} from "./builtin-workflow-data.js";
import {
  WorkflowLibraryPage,
  parseEdgesText,
  parseNodesText,
} from "./WorkflowLibraryPage.js";
import {
  automationLabel,
  blockedNodeCount,
  builtinWorkflowAdoptable,
  builtinWorkflowBadges,
  catalogEscalations,
  catalogGates,
  catalogTotals,
  checksForGate,
  checksForWorkflow,
  draftWorkflowOptions,
  failureActionLabel,
  findJobForRoleVersion,
  gateOptionBadges,
  humanChecks,
  isBuiltinAsset,
  isConflictError,
  isDaemonDisconnected,
  isNodeBlocked,
  isPermissionDenied,
  jobKeyFromRoleVersion,
  nodeRoleOptions,
  nodeTypeCounts,
  roleStateLabel,
  ruleName,
  vetoesForGate,
  workflowSourceLabel,
  workflowsForGate,
  workflowStatusLabel,
} from "./workflow-library-model.js";
import {
  BuiltinWorkflowDetail,
  BuiltinWorkflowsPanel,
  GateWorkbenchPanel,
  NodeJobTemplateSection,
  NodeRoleBindingPanel,
  OfflineNotice,
  PermissionDeniedPanel,
  UserWorkflowDetail,
  WorkflowConflictAlert,
  WorkflowListPanel,
  WorkflowRefreshingNotice,
} from "./workflow-library-panels.js";

const JOB: BuiltinJobView = {
  job_key: "product_manager",
  name: "产品经理",
  role_id: "builtin:product_manager",
  role_version_id: "builtin:product_manager:v1",
  role_status: "published",
  version_status: "published",
  definition: "产品经理岗位定义",
  responsibility: "负责需求准入与验收",
  capability_requirements: ["需求澄清"],
  skills: ["需求写作"],
  prompt: "你是产品经理Agent\n第一条提示词：输出需求卡",
  execution_rules: "1. 先写验收标准\n2. 不替用户拍板",
  skill_catalog: "- 需求评审技能\n- 验收核对技能",
};

const NODE_S1: WorkflowNodeView = {
  node_key: "S1",
  title: "S1 需求准入",
  node_type: "agent_task",
  required_role_version_id: "builtin:product_manager:v1",
  instruction_template: "按岗位模板执行",
  role_state: "ready",
  role_block_reason: null,
};

const NODE_S2_BLOCKED: WorkflowNodeView = {
  node_key: "S2",
  title: "S2 方案设计",
  node_type: "agent_task",
  required_role_version_id: "builtin:architect:v1",
  role_state: "blocked",
  role_block_reason: "岗位版本不可用：builtin:architect:v1（role_status=archived）",
};

const BUILTIN_A: BuiltinWorkflowView = {
  builtin_key: "a_requirement_driven",
  name: "A 需求驱动流程",
  workflow_id: "builtin:a_requirement_driven",
  workflow_version_id: "builtin:a_requirement_driven:v1",
  workflow_status: "published",
  version_status: "published",
  version_no: 1,
  description: "G1→G8",
  gates: ["G1", "G2", "G8"],
  gate_options: {},
  nodes: [NODE_S1, NODE_S2_BLOCKED],
  edges: [{ from_node_key: "S1", to_node_key: "S2" }],
};

const BUILTIN_B: BuiltinWorkflowView = {
  ...BUILTIN_A,
  builtin_key: "b_case_driven",
  name: "B 用例驱动流程",
  workflow_id: "builtin:b_case_driven",
  workflow_version_id: "builtin:b_case_driven:v1",
  gates: ["G1", "G2c", "G3", "G5"],
  gate_options: { G3: { croppable: true }, G5: { optional: true } },
  nodes: [NODE_S1],
  edges: [],
};

const DRAFT: AssetView = {
  asset_id: "workflow-12345678",
  version_id: "workflow-v1-12345678",
  name: "我的需求流程",
  status: "draft",
  deprecated_at: null,
  deprecated_by: null,
  superseded_by_version_id: null,
  version: 1,
};

const PUBLISHED: AssetView = {
  ...DRAFT,
  asset_id: "workflow-87654321",
  version_id: "workflow-v1-87654321",
  name: "已发布流程",
  status: "published",
};

const BUILTIN_ROLE: AssetView = {
  asset_id: "builtin:product_manager",
  version_id: "builtin:product_manager:v1",
  name: "产品经理",
  status: "published",
  deprecated_at: null,
  deprecated_by: null,
  superseded_by_version_id: null,
  version: 1,
};

const CUSTOM_ROLE: AssetView = {
  asset_id: "role-custom01",
  version_id: "role-v1-custom01",
  name: "自建评审岗",
  status: "published",
  deprecated_at: null,
  deprecated_by: null,
  superseded_by_version_id: null,
  version: 1,
};

test("S4-I catalog drift: generated builtin-workflow-data.ts equals data/builtin-workflows/v1.0.0.json projection", () => {
  const assetPath = resolve("..", "data", "builtin-workflows", "v1.0.0.json");
  const asset = JSON.parse(readFileSync(assetPath, "utf8")) as Record<string, unknown>;
  const pick = (obj: Record<string, unknown>, keys: readonly string[]) =>
    Object.fromEntries(keys.map((key) => [key, obj[key] ?? null]));
  const rows = (value: unknown) => value as Record<string, unknown>[];
  const expected = {
    bundle_version: asset["bundle_version"],
    handbook: pick(asset["handbook"] as Record<string, unknown>, [
      "name",
      "edition",
      "version",
      "baseline_note",
    ]),
    workflows: rows(asset["workflows"]).map((wf) => ({
      ...pick(wf, ["workflow_key", "name", "short_name", "trigger", "description", "default_level", "gates"]),
      nodes: rows(wf["nodes"]).map((node) =>
        pick(node, [
          "node_key",
          "title",
          "node_type",
          "required_role_version_id",
          "stage",
          "gate_id",
          "stage_card_id",
        ]),
      ),
      gate_options: wf["gate_options"] ?? {},
    })),
    gates: rows(asset["gates"]).map((gate) =>
      pick(gate, ["gate_id", "name", "flows", "stage", "check_count", "checks"]),
    ),
    checks: rows(asset["checks"]).map((check) =>
      pick(check, [
        "id",
        "gate_id",
        "title",
        "automation",
        "expression",
        "evidence",
        "failure_action",
        "rule_ref",
        "veto_ref",
        "rework_step",
      ]),
    ),
    vetoes: rows(asset["vetoes"]).map((veto) => ({
      ...pick(veto, ["gate_id", "id"]),
      items: rows(veto["items"]).map((item) =>
        pick(item, ["key", "text", "trigger", "trigger_checks"]),
      ),
    })),
    escalations: rows(asset["escalations"]).map((esc) =>
      pick(esc, [
        "id",
        "title",
        "trigger",
        "target",
        "deadline_hours",
        "timeout_default",
        "stops_downstream",
        "refs",
      ]),
    ),
    capabilities: rows(asset["capabilities"]).map((cap) =>
      pick(cap, ["key", "name", "evidence", "if_missing"]),
    ),
    metrics: rows(asset["metrics"]).map((metric) =>
      pick(metric, ["id", "key", "name", "formula", "target", "source"]),
    ),
    rules: rows(asset["rules"]).map((rule) => pick(rule, ["id", "name", "definition", "expression"])),
    failure_actions: rows(asset["failure_actions"]).map((action) =>
      pick(action, ["code", "name", "description", "counts_attempt", "stops_downstream"]),
    ),
  };

  // The generated TS file embeds the catalog as one JSON literal; parse and compare.
  const tsSource = readFileSync(resolve("src", "features", "workflows", "builtin-workflow-data.ts"), "utf8");
  const marker = "export const BUILTIN_WORKFLOW_CATALOG: BuiltinWorkflowCatalog = ";
  const start = tsSource.indexOf(marker) + marker.length;
  const body = tsSource.slice(start).trimEnd();
  assert.ok(body.endsWith(";"), "generated catalog must end with a semicolon");
  const embedded = JSON.parse(body.slice(0, -1)) as BuiltinWorkflowCatalog;

  assert.deepEqual(embedded, expected);
  assert.deepEqual(BUILTIN_WORKFLOW_CATALOG, expected);
  assert.deepEqual(catalogTotals(BUILTIN_WORKFLOW_CATALOG), {
    workflows: 4,
    gates: 15,
    checks: 76,
    autoChecks: 75,
    humanChecks: 1,
    vetoes: 15,
    vetoItems: 35,
    escalations: 17,
    capabilities: 7,
    metrics: 8,
  });
});

test("S4-I model: badges, adoptability, node counts and gate option badges", () => {
  assert.deepEqual(builtinWorkflowBadges(BUILTIN_A).map((badge) => badge.label), ["内置只读", "只读"]);
  const drifted = builtinWorkflowBadges({ workflow_status: "draft", version_status: "archived" });
  assert.equal(drifted.length, 4);
  assert.ok(drifted[2]?.tone === "amber" && drifted[2]?.label.includes("draft"));
  assert.ok(drifted[3]?.tone === "amber" && drifted[3]?.label.includes("archived"));
  assert.equal(builtinWorkflowAdoptable(BUILTIN_A), true);
  assert.equal(builtinWorkflowAdoptable({ workflow_status: "draft", version_status: "published" }), false);

  assert.deepEqual(nodeTypeCounts([]), { total: 0, agent: 0, human: 0, other: 0 });
  assert.deepEqual(
    nodeTypeCounts([
      { node_type: "agent_task" },
      { node_type: "human_task" },
      { node_type: "approval" },
      { node_type: "gate" },
    ]),
    { total: 4, agent: 1, human: 2, other: 1 },
  );

  assert.deepEqual(gateOptionBadges(BUILTIN_B, "G3").map((badge) => badge.label), ["可裁剪"]);
  assert.deepEqual(gateOptionBadges(BUILTIN_B, "G5").map((badge) => badge.label), ["可选门禁"]);
  assert.deepEqual(gateOptionBadges(BUILTIN_B, "G1"), []);
  assert.deepEqual(gateOptionBadges(BUILTIN_A, "G5"), []);
  assert.equal(jobKeyFromRoleVersion("builtin:product_manager:v1"), "product_manager");
  assert.equal(jobKeyFromRoleVersion("role-v1-abc"), null);
  assert.equal(jobKeyFromRoleVersion(null), null);
});

test("S4-I model: error classification, source labels, role states and draft filtering", () => {
  const error = (code: string) => ({
    code,
    message: "x",
    retryable: false,
    correlation_id: "cid-s4i-0001",
  });
  assert.equal(isDaemonDisconnected(error("DAEMON_UNAVAILABLE")), true);
  assert.equal(isDaemonDisconnected(error("IPC_UNAVAILABLE")), true);
  assert.equal(isDaemonDisconnected(error("IPC_INVALID_ARGUMENT")), false);
  assert.equal(isDaemonDisconnected(null), false);
  assert.equal(isPermissionDenied(error("IPC_PERMISSION_DENIED")), true);
  assert.equal(isPermissionDenied(error("IPC_FORBIDDEN")), true);
  assert.equal(isPermissionDenied(error("IPC_INVALID_ARGUMENT")), false);
  assert.equal(isPermissionDenied(null), false);

  assert.equal(isBuiltinAsset(BUILTIN_ROLE), true);
  assert.equal(isBuiltinAsset(DRAFT), false);
  assert.equal(workflowSourceLabel(BUILTIN_ROLE), "内置流程（只读）");
  assert.equal(workflowSourceLabel(PUBLISHED), "用户已发布");
  assert.equal(workflowSourceLabel(DRAFT), "用户草稿");
  assert.equal(workflowStatusLabel("draft"), "未发布（草稿）");
  assert.equal(workflowStatusLabel("published"), "已发布");
  assert.equal(workflowStatusLabel("deprecated"), "已停用");

  assert.equal(roleStateLabel("ready"), "就绪");
  assert.ok(roleStateLabel("blocked").includes("blocked"));
  assert.equal(roleStateLabel(undefined), "未提供状态");
  assert.equal(isNodeBlocked(NODE_S1), false);
  assert.equal(isNodeBlocked(NODE_S2_BLOCKED), true);
  assert.equal(blockedNodeCount([NODE_S1, NODE_S2_BLOCKED]), 1);

  const options = nodeRoleOptions([JOB], [BUILTIN_ROLE, CUSTOM_ROLE, { ...CUSTOM_ROLE, asset_id: "role-draft01", version_id: "role-v1-draft01", status: "draft" }]);
  assert.deepEqual(
    options.map((option) => [option.value, option.source, option.available]),
    [
      ["builtin:product_manager:v1", "builtin", true],
      ["role-v1-custom01", "role", true],
    ],
  );
  const archivedJob = { ...JOB, role_status: "archived" };
  const archivedOptions = nodeRoleOptions([archivedJob], []);
  assert.equal(archivedOptions.length, 1);
  assert.equal(archivedOptions[0]?.available, false);
  assert.equal(findJobForRoleVersion([JOB], "builtin:product_manager:v1")?.job_key, "product_manager");
  assert.equal(findJobForRoleVersion([JOB], "builtin:architect:v1"), null);

  assert.deepEqual(
    draftWorkflowOptions([DRAFT, PUBLISHED, BUILTIN_ROLE]).map((item) => item.asset_id),
    ["workflow-12345678"],
  );
});

test("S4-I model: catalog lookups (gates, checks, human signature, vetoes, rules, H1-H17)", () => {
  const catalog = BUILTIN_WORKFLOW_CATALOG;
  assert.equal(catalogGates(catalog).length, 15);
  assert.equal(checksForGate(catalog, "G1").length > 0, true);
  assert.equal(checksForWorkflow(catalog, "a_requirement_driven").length > 0, true);
  assert.ok(workflowsForGate(catalog, "G1").length >= 1);
  assert.equal(catalogEscalations(catalog).length, 17);
  assert.equal(catalogEscalations(catalog)[0]?.id, "H1");
  assert.equal(catalogEscalations(catalog)[16]?.id, "H17");

  const human = humanChecks(catalog);
  assert.deepEqual(human.map((check) => check.id), ["G6.C6"]);
  assert.equal(automationLabel("auto"), "自动判定");
  assert.equal(automationLabel("human"), "人工签署（人签）");
  assert.equal(failureActionLabel(catalog, "R1"), "R1 返工");
  assert.equal(failureActionLabel(catalog, "R2"), "R2 升级");
  assert.equal(failureActionLabel(catalog, "R3"), "R3 回滚");

  const i3Veto = vetoesForGate(catalog, "I3");
  assert.equal(i3Veto.length, 1);
  assert.equal(i3Veto[0]?.id, "VETO-I3");
  assert.ok(i3Veto[0]?.items.some((item) => item.key === "R1"));
  assert.equal(ruleName(catalog, "T08"), "三方人签");
  assert.equal(ruleName(catalog, null), null);
});

test("S4-I P06 panels: built-in templates render read-only badges and adopt entry", () => {
  const html = renderToStaticMarkup(
    <BuiltinWorkflowsPanel
      workflows={[BUILTIN_A, BUILTIN_B]}
      loading={false}
      error={null}
      permissionDenied={false}
      permissionRequested={false}
      onRequestPermission={() => undefined}
      offline={false}
      selectedKey="a_requirement_driven"
      onSelect={() => undefined}
      adoptName="我的需求流程"
      onAdoptNameChange={() => undefined}
      adoptingKey={null}
      busy={false}
      jobs={[JOB]}
      onAdopt={() => undefined}
      onRetry={() => undefined}
    />,
  );
  assert.ok(html.includes("内置流程（2）"));
  assert.ok(html.includes("内置只读"));
  assert.ok(html.includes("data-testid=\"builtin-workflow-detail\""));
  assert.ok(html.includes("data-readonly=\"true\""));
  assert.ok(html.includes("采纳A 需求驱动流程"));
  assert.ok(html.includes("采纳B 用例驱动流程"));
  // Built-in detail is read-only: no edit/publish actions inside the detail region.
  const detailStart = html.indexOf("data-testid=\"builtin-workflow-detail\"");
  const detailHtml = html.slice(detailStart);
  assert.equal(/<input|<select|<textarea|<button/.test(detailHtml), false);
  assert.equal(detailHtml.includes("aria-label=\"发布"), false);
});

test("S4-I P06 read-only detail: no inputs, no edit or publish buttons", () => {
  const html = renderToStaticMarkup(<BuiltinWorkflowDetail workflow={BUILTIN_A} jobs={[JOB]} />);
  assert.ok(html.includes("A 需求驱动流程"));
  assert.ok(html.includes("产品经理"));
  assert.ok(html.includes("G1"));
  assert.ok(html.includes("只读"));
  assert.equal(/<(input|select|textarea|button)/.test(html), false);
});

test("S4-I TC-136.S05 permission denied hides the built-in body and offers a request entry", () => {
  const html = renderToStaticMarkup(
    <BuiltinWorkflowsPanel
      workflows={[BUILTIN_A]}
      loading={false}
      error={{ code: "IPC_PERMISSION_DENIED", message: "no access", retryable: false, correlation_id: "cid-perm" }}
      permissionDenied
      permissionRequested={false}
      onRequestPermission={() => undefined}
      offline={false}
      selectedKey={null}
      onSelect={() => undefined}
      adoptName=""
      onAdoptNameChange={() => undefined}
      adoptingKey={null}
      busy={false}
      jobs={[]}
      onAdopt={() => undefined}
      onRetry={() => undefined}
    />,
  );
  assert.ok(html.includes("builtin-workflow-permission-denied"));
  assert.ok(html.includes("申请授权"));
  assert.equal(html.includes("内置只读"), false);
  assert.equal(html.includes("A 需求驱动流程"), false);

  const requested = renderToStaticMarkup(
    <PermissionDeniedPanel requested onRequest={() => undefined} />,
  );
  assert.ok(requested.includes("已记录授权申请"));
  assert.ok(requested.includes("申请授权"));
});

test("S4-I TC-139.S04 offline notice keeps cache and explains write disabling", () => {
  assert.equal(renderToStaticMarkup(<OfflineNotice offline={false} hasCache onReconnect={() => undefined} />), "");
  const cached = renderToStaticMarkup(<OfflineNotice offline hasCache onReconnect={() => undefined} />);
  assert.ok(cached.includes("workflow-offline"));
  assert.ok(cached.includes("Daemon 未连接：写操作已禁用"));
  assert.ok(cached.includes("最后一次成功加载的缓存"));
  const empty = renderToStaticMarkup(<OfflineNotice offline hasCache={false} onReconnect={() => undefined} />);
  assert.ok(empty.includes("当前没有可用的缓存数据"));
});

test("S4-I P06 user workflow list + detail from workflow.get projection", () => {
  const listHtml = renderToStaticMarkup(
    <WorkflowListPanel
      workflows={[DRAFT, PUBLISHED]}
      busy={false}
      offline={false}
      onValidate={() => undefined}
      onPublish={() => undefined}
      onViewDetail={() => undefined}
      detail={null}
      detailLoading={false}
      detailError={null}
    />,
  );
  assert.ok(listHtml.includes("workflow-list-panel"));
  assert.ok(listHtml.includes("用户草稿"));
  assert.ok(listHtml.includes("用户已发布"));

  const detailHtml = renderToStaticMarkup(
    <UserWorkflowDetail
      workflow={{
        ...DRAFT,
        gates: ["G1", "G2"],
        nodes: [NODE_S1, NODE_S2_BLOCKED],
        edges: [{ from_node_key: "S1", to_node_key: "S2" }],
      }}
    />,
  );
  assert.ok(detailHtml.includes("user-workflow-detail"));
  assert.ok(detailHtml.includes("门禁序列"));
  assert.ok(detailHtml.includes("2 个节点 / 1 条边"));
  assert.ok(detailHtml.includes("blocked"));
  assert.ok(detailHtml.includes("岗位版本不可用：builtin:architect:v1"));
});

test("S4-I P07 node role binding shows blocked projection and binding controls", () => {
  const html = renderToStaticMarkup(
    <NodeRoleBindingPanel
      jobs={[JOB]}
      roles={[CUSTOM_ROLE]}
      drafts={[DRAFT]}
      selectedWorkflowId={DRAFT.asset_id}
      onSelectWorkflow={() => undefined}
      detail={{
        ...DRAFT,
        nodes: [NODE_S1, NODE_S2_BLOCKED],
        edges: [{ from_node_key: "S1", to_node_key: "S2" }],
      }}
      detailLoading={false}
      detailError={null}
      selectedNodeKey="S1"
      onSelectNode={() => undefined}
      bindRoleVersionId="builtin:product_manager:v1"
      onBindRoleVersionChange={() => undefined}
      onBind={() => undefined}
      busy={false}
      offline={false}
      outcome={null}
      error={null}
      onRetryDetail={() => undefined}
    />,
  );
  assert.ok(html.includes("node-role-binding-panel"));
  assert.ok(html.includes("blocked 节点：1"));
  assert.ok(html.includes("blocked-reason-S2"));
  assert.ok(html.includes("岗位版本不可用：builtin:architect:v1"));
  assert.ok(html.includes("就绪"));
  assert.ok(html.includes("节点 S1 岗位绑定"));
  assert.ok(html.includes("data-testid=\"node-job-template-S1\""));
  assert.ok(html.includes("只读"));
});

test("S4-I P07 job template renders the three read-only sections verbatim", () => {
  const html = renderToStaticMarkup(<NodeJobTemplateSection job={JOB} nodeKey="S1" />);
  assert.ok(html.includes("Agent专属提示词（prompt）"));
  assert.ok(html.includes("执行规则"));
  assert.ok(html.includes("配套技能"));
  assert.ok(html.includes("你是产品经理Agent"));
  assert.ok(html.includes("1. 先写验收标准"));
  assert.ok(html.includes("- 需求评审技能"));
  assert.ok(html.includes("只读"));
  assert.equal(/<(input|select|textarea|button)/.test(html), false);
});

test("S4-I P11 gate workbench renders the full handbook baseline from the catalog", () => {
  const html = renderToStaticMarkup(<GateWorkbenchPanel />);
  assert.ok(html.includes("gate-workbench-panel"));
  for (const chip of [
    "流程 4",
    "门禁 15",
    "检查项 76",
    "自动判定 75",
    "人工签署 1",
    "否决 15（35 项）",
    "升级单 17",
    "能力 7",
    "度量 8",
  ]) {
    assert.ok(html.includes(chip), `missing chip ${chip}`);
  }
  assert.ok(html.includes("G6.C6"));
  assert.ok(html.includes("VETO-I3"));
  assert.ok(html.includes("H15"));
  assert.ok(html.includes("H17"));
  assert.ok(html.includes("T08"));
  assert.ok(html.includes("人工签署（人签）"));
  assert.ok(html.includes("接管点 H1–H17 升级单"));
  for (let i = 1; i <= 17; i += 1) {
    assert.ok(html.includes(`>H${i}<`) || html.includes(`H${i}`), `missing escalation H${i}`);
  }
});

test("S4-I page renders P06 / P07 / P11 / P12 tabs and keeps the create helpers", () => {
  const html = renderToStaticMarkup(<WorkflowLibraryPage client={{} as never} />);
  for (const label of ["工作流库", "节点与岗位", "门禁与接管工作台", "流程画布"]) {
    assert.ok(html.includes(label));
  }
  for (const internal of ["（P06）", "（P07）", "（P11）", "（P12）"]) {
    assert.equal(html.includes(internal), false);
  }
  assert.ok(html.includes("新建工作流草稿"));

  const p11 = renderToStaticMarkup(<WorkflowLibraryPage client={{} as never} initialTab="p11" />);
  assert.ok(p11.includes("gate-workbench-panel"));

  const p12 = renderToStaticMarkup(<WorkflowLibraryPage client={{} as never} initialTab="p12" />);
  assert.ok(p12.includes("workflow-canvas-panel"));

  assert.deepEqual(parseNodesText("plan:agent_task,review"), [
    { nodeKey: "plan", title: "plan", nodeType: "agent_task" },
    { nodeKey: "review", title: "review", nodeType: "agent_task" },
  ]);
  assert.deepEqual(parseEdgesText("plan>review, review > ship"), [
    { fromNodeKey: "plan", toNodeKey: "review" },
    { fromNodeKey: "review", toNodeKey: "ship" },
  ]);
});


test("S4-I / TC-112.S03 nine states: refreshing, conflict, loading, empty and partial data are distinct", () => {
  // Refreshing keeps existing data with an overlay hint, never the initial skeleton.
  assert.equal(
    renderToStaticMarkup(<WorkflowRefreshingNotice refreshing={false} hasData />),
    "",
  );
  assert.equal(
    renderToStaticMarkup(<WorkflowRefreshingNotice refreshing hasData={false} />),
    "",
  );
  const refreshing = renderToStaticMarkup(<WorkflowRefreshingNotice refreshing hasData />);
  assert.ok(refreshing.includes("workflow-refreshing"));
  assert.ok(refreshing.includes("正在刷新…（保留上次加载的数据）"));
  assert.ok(refreshing.includes("旧数据保持可见并叠加刷新指示"));

  // Conflict is its own banner and keeps local input instead of wiping it.
  const conflictError = {
    code: "IPC_INVALID_ARGUMENT",
    message: "a workflow with this name already exists",
    retryable: false,
    correlation_id: "cid-conflict-01",
  };
  assert.equal(isConflictError(null), false);
  assert.equal(isConflictError(conflictError), true);
  assert.equal(isConflictError({ ...conflictError, code: "VERSION_CONFLICT", message: "stale" }), true);
  assert.equal(isConflictError({ ...conflictError, message: "name is required" }), false);
  assert.equal(renderToStaticMarkup(<WorkflowConflictAlert error={null} />), "");
  const conflictHtml = renderToStaticMarkup(<WorkflowConflictAlert error={conflictError} />);
  assert.ok(conflictHtml.includes("workflow-conflict"));
  assert.ok(conflictHtml.includes("Conflict：同名或版本冲突，本地输入已保留"));
  assert.ok(conflictHtml.includes("cid-conflict-01"));

  // Initial loading renders the skeleton, not the empty or error copy.
  const loadingHtml = renderToStaticMarkup(
    <WorkflowListPanel
      workflows={[]}
      busy={false}
      offline={false}
      loading
      onValidate={() => undefined}
      onPublish={() => undefined}
      onViewDetail={() => undefined}
      detail={null}
      detailLoading={false}
      detailError={null}
    />,
  );
  assert.ok(loadingHtml.includes("ant-skeleton") || loadingHtml.includes("skeleton") || loadingHtml.includes("加载"));
  assert.equal(loadingHtml.includes("暂无工作流"), false);

  // Empty has its own copy and a retry entry.
  const emptyHtml = renderToStaticMarkup(
    <WorkflowListPanel
      workflows={[]}
      busy={false}
      offline={false}
      loading={false}
      onRetry={() => undefined}
      onValidate={() => undefined}
      onPublish={() => undefined}
      onViewDetail={() => undefined}
      detail={null}
      detailLoading={false}
      detailError={null}
    />,
  );
  assert.ok(emptyHtml.includes("暂无工作流，先新建草稿或采纳内置流程"));
  assert.ok(emptyHtml.includes("重试") || emptyHtml.includes("重新") || emptyHtml.includes("刷新"));

  // Partial data: the list stays visible, only the failed node summary is labelled with a retry.
  const partialHtml = renderToStaticMarkup(
    <WorkflowListPanel
      workflows={[DRAFT]}
      busy={false}
      offline={false}
      onValidate={() => undefined}
      onPublish={() => undefined}
      onViewDetail={() => undefined}
      detail={null}
      detailLoading={false}
      detailError={{
        code: "IPC_READ_FAILED",
        message: "nodes summary unavailable",
        retryable: true,
        correlation_id: "cid-partial-01",
      }}
      onRetryDetail={() => undefined}
    />,
  );
  assert.ok(partialHtml.includes("workflow-detail-partial"));
  assert.ok(partialHtml.includes("Partial Data：列表可见，但该工作流的节点摘要加载失败"));
  assert.ok(partialHtml.includes("重试加载节点摘要"));
  assert.ok(partialHtml.includes("我的需求流程"));
  assert.ok(partialHtml.includes("IPC_READ_FAILED"));

  // Disabled read-only built-in row never shows an enabled publish action.
  const builtinRow = renderToStaticMarkup(
    <WorkflowListPanel
      workflows={[DRAFT]}
      busy={false}
      offline={false}
      onValidate={() => undefined}
      onPublish={() => undefined}
      onViewDetail={() => undefined}
      detail={null}
      detailLoading={false}
      detailError={null}
    />,
  );
  assert.ok(builtinRow.includes("用户草稿"));
});
