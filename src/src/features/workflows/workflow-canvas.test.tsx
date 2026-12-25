import test from "node:test";
import assert from "node:assert/strict";
import { renderToStaticMarkup } from "react-dom/server";

import type {
  AssetView,
  BuiltinJobView,
  BuiltinWorkflowView,
  WorkflowEdgeView,
  WorkflowNodeView,
} from "../../shared/api/ipc.js";
import { WorkflowCanvasPanel } from "./workflow-canvas-panel.js";
import {
  CANVAS_GAP_X,
  CANVAS_NODE_WIDTH,
  WorkflowCanvasView,
  layoutWorkflowGraph,
} from "./workflow-canvas.js";

const JOB_PM: BuiltinJobView = {
  job_key: "product_manager",
  name: "产品经理",
  role_id: "builtin:product_manager",
  role_version_id: "builtin:product_manager:v1",
  role_status: "published",
  version_status: "published",
  definition: "产品经理岗位定义",
  responsibility: "需求准入",
  capability_requirements: ["需求澄清"],
  skills: ["需求写作"],
  prompt: "你是产品经理Agent",
  execution_rules: "1. 先写验收标准",
  skill_catalog: "- 需求评审技能",
};

const NODE = (
  nodeKey: string,
  title: string,
  overrides: Partial<WorkflowNodeView> = {},
): WorkflowNodeView => ({
  node_key: nodeKey,
  title,
  node_type: "agent_task",
  required_role_version_id: "builtin:product_manager:v1",
  instruction_template: "按岗位模板执行",
  role_state: "ready",
  role_block_reason: null,
  ...overrides,
});

const PARALLEL_NODES: readonly WorkflowNodeView[] = [
  NODE("S4", "S4 技术方案与契约"),
  NODE("S5-FE", "S5-FE 前端实现与自测"),
  NODE("S5-BE", "S5-BE 后端实现与自测", {
    required_role_version_id: "builtin:ghost:v9",
    role_state: "blocked",
    role_block_reason: "岗位版本不存在：builtin:ghost:v9（节点所需岗位版本不可用）",
  }),
  NODE("S5-INT", "S5-INT 集成验证", { node_type: "human_task" }),
];

const PARALLEL_EDGES: readonly WorkflowEdgeView[] = [
  { from_node_key: "S4", to_node_key: "S5-FE" },
  { from_node_key: "S4", to_node_key: "S5-BE" },
  { from_node_key: "S5-FE", to_node_key: "S5-INT" },
  { from_node_key: "S5-BE", to_node_key: "S5-INT" },
];

test("P12 layout: parallel branches share a layer and converge at a later layer", () => {
  const layout = layoutWorkflowGraph(PARALLEL_NODES, PARALLEL_EDGES);
  assert.equal(layout.nodes.length, 4);
  assert.equal(layout.edges.length, 4);
  assert.equal(layout.layers, 3);
  const byKey = new Map(layout.nodes.map((node) => [node.nodeKey, node]));
  assert.equal(byKey.get("S4")?.layer, 0);
  assert.equal(byKey.get("S5-FE")?.layer, 1);
  assert.equal(byKey.get("S5-BE")?.layer, 1);
  assert.equal(byKey.get("S5-INT")?.layer, 2);
  const x = (key: string) => byKey.get(key)?.x ?? -1;
  assert.equal(x("S5-FE"), x("S5-BE"));
  assert.equal(x("S5-INT") - x("S5-FE"), CANVAS_NODE_WIDTH + CANVAS_GAP_X);
  assert.notEqual(byKey.get("S5-FE")?.y, byKey.get("S5-BE")?.y);
});

test("P12 layout: cycles and unknown endpoints never hang or drop nodes", () => {
  const nodes = [NODE("A", "A"), NODE("B", "B"), NODE("C", "C")];
  const edges: WorkflowEdgeView[] = [
    { from_node_key: "A", to_node_key: "B" },
    { from_node_key: "B", to_node_key: "A" },
    { from_node_key: "A", to_node_key: "MISSING" },
  ];
  const layout = layoutWorkflowGraph(nodes, edges);
  assert.equal(layout.nodes.length, 3);
  assert.equal(layout.edges.length, 2);
  assert.equal(layout.edges.some((edge) => edge.backEdge), true);
});

test("P12 canvas: renders toolbar, minimap, node cards, blocked state and gate options", () => {
  const html = renderToStaticMarkup(
    <WorkflowCanvasView
      nodes={PARALLEL_NODES}
      edges={PARALLEL_EDGES}
      gateOptions={{ G4: { croppable: true }, G5: { optional: true } }}
      jobs={[JOB_PM]}
      catalogWorkflowKey="a_requirement_driven"
      selectedNodeKey="S5-BE"
      onSelectNode={() => undefined}
    />,
  );
  assert.ok(html.includes('data-testid="workflow-canvas"'));
  assert.ok(html.includes("4 个节点 · 4 条边"));
  assert.ok(html.includes("画布适应视图"));
  assert.ok(html.includes("画布放大"));
  assert.ok(html.includes("画布缩小"));
  assert.ok(html.includes("画布重置视图"));
  assert.ok(html.includes("react-flow__minimap"));
  assert.ok(html.includes("画布节点索引"));
  assert.ok(html.includes("S4 技术方案与契约"));
  assert.ok(html.includes("S5-BE 后端实现与自测"));
  assert.ok(html.includes("blocked"));
  assert.ok(html.includes("岗位版本不存在：builtin:ghost:v9"));
  assert.ok(html.includes("G4"));
  assert.ok(html.includes("可裁剪"));
  assert.ok(html.includes("可选门禁"));
});

test("P12 canvas: built-in template nodes without role_state show neutral 内置模板", () => {
  const templateNode: WorkflowNodeView = {
    node_key: "S1",
    title: "S1 需求准入",
    node_type: "agent_task",
    required_role_version_id: "builtin:product_manager:v1",
  };
  const html = renderToStaticMarkup(
    <WorkflowCanvasView
      nodes={[templateNode]}
      edges={[]}
      catalogWorkflowKey="a_requirement_driven"
      onSelectNode={() => undefined}
    />,
  );
  assert.ok(html.includes("内置模板"));
});

test("P12 canvas: empty node set degrades to a readable empty notice", () => {
  const html = renderToStaticMarkup(
    <WorkflowCanvasView nodes={[]} edges={[]} onSelectNode={() => undefined} />,
  );
  assert.ok(html.includes("该工作流版本未携带节点，无法绘制流程画布"));
});

const BUILTIN_A: BuiltinWorkflowView = {
  builtin_key: "a_requirement_driven",
  name: "A 需求驱动流程",
  workflow_id: "builtin:a_requirement_driven",
  workflow_version_id: "builtin:a_requirement_driven:v1",
  workflow_status: "published",
  version_status: "published",
  version_no: 1,
  description: "G1→G8",
  gates: ["G1", "G4", "G5"],
  gate_options: { G3: { croppable: true } },
  nodes: PARALLEL_NODES,
  edges: PARALLEL_EDGES,
};

const DRAFT: AssetView = {
  asset_id: "workflow-12345678",
  version_id: "workflow-v1-12345678",
  name: "流程画布草稿",
  status: "draft",
  deprecated_at: null,
  deprecated_by: null,
  superseded_by_version_id: null,
  version: 1,
  nodes: PARALLEL_NODES,
  edges: PARALLEL_EDGES,
  gates: ["G4"],
  gate_options: {},
  builtin_key: "a_requirement_driven",
};

test("P12 panel: built-in canvas shows selected node detail and gate/role projection", () => {
  const html = renderToStaticMarkup(
    <WorkflowCanvasPanel
      source="builtin"
      onSourceChange={() => undefined}
      builtinWorkflows={[BUILTIN_A]}
      selectedBuiltinKey="a_requirement_driven"
      onSelectBuiltinKey={() => undefined}
      drafts={[DRAFT]}
      selectedDraftId={null}
      onSelectDraft={() => undefined}
      draftDetail={null}
      draftDetailLoading={false}
      draftDetailError={null}
      onRetryDetail={() => undefined}
      jobs={[JOB_PM]}
      selectedNodeKey="S5-BE"
      onSelectNode={() => undefined}
      onOpenBinding={() => undefined}
      offline={false}
    />,
  );
  assert.ok(html.includes("流程交互画布"));
  assert.equal(html.includes("（P12）"), false);
  assert.ok(html.includes("内置流程（只读）"));
  assert.ok(html.includes("用户工作流草稿"));
  assert.ok(html.includes("分层：3 层"));
  assert.ok(html.includes("S5-BE 后端实现与自测"));
  assert.ok(html.includes("builtin:ghost:v9"));
  assert.ok(html.includes("岗位版本不存在：builtin:ghost:v9"));
  assert.ok(html.includes("builtin:ghost:v9"));
  assert.equal(html.includes("绑定此节点岗位"), false);
});

test("P12 panel: draft canvas offers P07 binding shortcut for the selected node", () => {
  const html = renderToStaticMarkup(
    <WorkflowCanvasPanel
      source="draft"
      onSourceChange={() => undefined}
      builtinWorkflows={[BUILTIN_A]}
      selectedBuiltinKey="a_requirement_driven"
      onSelectBuiltinKey={() => undefined}
      drafts={[DRAFT]}
      selectedDraftId="workflow-12345678"
      onSelectDraft={() => undefined}
      draftDetail={DRAFT}
      draftDetailLoading={false}
      draftDetailError={null}
      onRetryDetail={() => undefined}
      jobs={[JOB_PM]}
      selectedNodeKey="S4"
      onSelectNode={() => undefined}
      onOpenBinding={() => undefined}
      offline={false}
    />,
  );
  assert.ok(html.includes("画布跳转绑定节点S4"));
  assert.ok(html.includes("绑定此节点岗位"));
  assert.ok(html.includes("S4 技术方案与契约"));
  assert.ok(html.includes("G4"));
});
