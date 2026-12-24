/**
 * Interactive workflow canvas (P12).
 *
 * Renders the real `nodes` / `edges` returned by `builtinWorkflow.list` or
 * `workflow.get` on a `@xyflow/react` canvas: automatic layered DAG layout,
 * zoom / pan / minimap / fit-view, draggable nodes, gate-option edge labels,
 * role availability (ready / blocked) and click-to-select linkage with P07.
 *
 * Pure layout helpers live here too so they can be unit tested without a DOM.
 */
import { useCallback, useEffect, useMemo } from "react";
import type { CSSProperties, JSX } from "react";
import {
  Background,
  BackgroundVariant,
  Controls,
  Handle,
  MarkerType,
  MiniMap,
  Position,
  ReactFlow,
  ReactFlowProvider,
  useNodesState,
  useReactFlow,
} from "@xyflow/react";
import type { Edge, Node, NodeProps } from "@xyflow/react";

import type { BuiltinJobView, WorkflowEdgeView, WorkflowNodeView } from "../../shared/api/ipc.js";
import { BUILTIN_WORKFLOW_CATALOG } from "./builtin-workflow-data.js";
import { gateOptionBadges, jobKeyFromRoleVersion, isNodeBlocked, roleStateLabel } from "./workflow-library-model.js";

export const CANVAS_NODE_WIDTH = 216;
export const CANVAS_NODE_HEIGHT = 92;
export const CANVAS_GAP_X = 84;
export const CANVAS_GAP_Y = 30;

export interface LayoutNode {
  readonly nodeKey: string;
  readonly x: number;
  readonly y: number;
  readonly layer: number;
}

export interface LayoutEdge {
  readonly id: string;
  readonly fromNodeKey: string;
  readonly toNodeKey: string;
  readonly backEdge: boolean;
}

export interface WorkflowGraphLayout {
  readonly nodes: readonly LayoutNode[];
  readonly edges: readonly LayoutEdge[];
  readonly width: number;
  readonly height: number;
  readonly layers: number;
}

/**
 * Longest-path layered layout for a DAG. Unknown edge endpoints are ignored;
 * cycles do not hang the layout (remaining nodes are appended to the last
 * layer and the offending edge is flagged as a back edge).
 */
export function layoutWorkflowGraph(
  nodes: readonly WorkflowNodeView[],
  edges: readonly WorkflowEdgeView[],
): WorkflowGraphLayout {
  const keys = nodes.map((node) => node.node_key);
  const keySet = new Set(keys);
  const validEdges = edges.filter(
    (edge) => keySet.has(edge.from_node_key) && keySet.has(edge.to_node_key),
  );

  const outgoing = new Map<string, string[]>();
  const indegree = new Map<string, number>();
  const layer = new Map<string, number>();
  for (const key of keys) {
    outgoing.set(key, []);
    indegree.set(key, 0);
    layer.set(key, 0);
  }
  for (const edge of validEdges) {
    outgoing.get(edge.from_node_key)?.push(edge.to_node_key);
    indegree.set(edge.to_node_key, (indegree.get(edge.to_node_key) ?? 0) + 1);
  }

  const queue: string[] = keys.filter((key) => (indegree.get(key) ?? 0) === 0);
  const visited = new Set<string>();
  while (queue.length > 0) {
    const current = queue.shift();
    if (current === undefined || visited.has(current)) continue;
    visited.add(current);
    const currentLayer = layer.get(current) ?? 0;
    for (const next of outgoing.get(current) ?? []) {
      layer.set(next, Math.max(layer.get(next) ?? 0, currentLayer + 1));
      const remaining = (indegree.get(next) ?? 1) - 1;
      indegree.set(next, remaining);
      if (remaining === 0) queue.push(next);
    }
  }

  // Any node left unvisited belongs to a cycle: put it one layer past its
  // predecessors so the canvas still shows every node without looping.
  let maxLayer = 0;
  for (const value of layer.values()) maxLayer = Math.max(maxLayer, value);
  for (const key of keys) {
    if (!visited.has(key)) {
      visited.add(key);
      layer.set(key, maxLayer + 1);
    }
  }

  const byLayer = new Map<number, string[]>();
  for (const key of keys) {
    const slot = layer.get(key) ?? 0;
    const list = byLayer.get(slot) ?? [];
    list.push(key);
    byLayer.set(slot, list);
  }
  const layerIndexes = [...byLayer.keys()].sort((a, b) => a - b);
  const tallest = Math.max(1, ...[...byLayer.values()].map((list) => list.length));
  const totalHeight = tallest * CANVAS_NODE_HEIGHT + (tallest - 1) * CANVAS_GAP_Y;

  const positioned = new Map<string, LayoutNode>();
  for (const slot of layerIndexes) {
    const list = byLayer.get(slot) ?? [];
    const columnHeight = list.length * CANVAS_NODE_HEIGHT + (list.length - 1) * CANVAS_GAP_Y;
    const offsetY = Math.max(0, (totalHeight - columnHeight) / 2);
    list.forEach((nodeKey, index) => {
      positioned.set(nodeKey, {
        nodeKey,
        layer: slot,
        x: slot * (CANVAS_NODE_WIDTH + CANVAS_GAP_X),
        y: offsetY + index * (CANVAS_NODE_HEIGHT + CANVAS_GAP_Y),
      });
    });
  }

  const layoutNodes = keys.map((key) => positioned.get(key)).filter((entry): entry is LayoutNode => entry !== undefined);
  const layoutEdges: LayoutEdge[] = validEdges.map((edge, index) => ({
    id: `e-${edge.from_node_key}-${edge.to_node_key}-${index}`,
    fromNodeKey: edge.from_node_key,
    toNodeKey: edge.to_node_key,
    backEdge: (layer.get(edge.from_node_key) ?? 0) >= (layer.get(edge.to_node_key) ?? 0),
  }));

  const layerCount = layerIndexes.length === 0 ? 0 : (layerIndexes[layerIndexes.length - 1] ?? 0) + 1;
  return {
    nodes: layoutNodes,
    edges: layoutEdges,
    width: layerCount * CANVAS_NODE_WIDTH + Math.max(0, layerCount - 1) * CANVAS_GAP_X,
    height: totalHeight,
    layers: layerCount,
  };
}

export interface CanvasNodeData extends Record<string, unknown> {
  readonly label: string;
  readonly nodeKey: string;
  readonly nodeType: string;
  readonly gateId: string;
  readonly gateBadges: readonly string[];
  readonly roleVersionId: string | null;
  readonly jobName: string;
  readonly roleState: string;
  readonly blockedReason: string | null;
  readonly selected: boolean;
}

export type WorkflowCanvasNode = Node<CanvasNodeData, "workflowNode">;

function shortRoleVersion(roleVersionId: string | null): string {
  if (roleVersionId === null || roleVersionId.length === 0) return "未绑定岗位";
  const jobKey = jobKeyFromRoleVersion(roleVersionId);
  if (jobKey !== null) return `${jobKey}:v1`;
  return roleVersionId;
}

function nodeBorderColor(data: CanvasNodeData): string {
  if (isNodeBlocked({ role_state: data.roleState })) return "var(--maestro-red)";
  if (data.selected) return "var(--maestro-blue)";
  if (data.nodeType === "human_task" || data.nodeType === "approval") return "var(--maestro-purple)";
  return "var(--maestro-line)";
}

function nodeBackground(data: CanvasNodeData): string {
  if (isNodeBlocked({ role_state: data.roleState })) return "var(--maestro-redbg)";
  if (data.selected) return "var(--maestro-bluebg)";
  if (data.nodeType === "human_task" || data.nodeType === "approval") return "var(--maestro-purplebg)";
  return "var(--maestro-panel)";
}

function roleBadgeStyle(data: CanvasNodeData, badgeStyle: CSSProperties): CSSProperties {
  if (isNodeBlocked({ role_state: data.roleState })) {
    return { ...badgeStyle, color: "var(--maestro-red)", background: "var(--maestro-redbg)" };
  }
  if (data.roleState === "ready") {
    return { ...badgeStyle, color: "var(--maestro-green)", background: "var(--maestro-greenbg)" };
  }
  return badgeStyle;
}

function WorkflowNodeCard({ data }: NodeProps<WorkflowCanvasNode>): JSX.Element {
  const isHuman = data.nodeType === "human_task" || data.nodeType === "approval";
  const cardStyle: CSSProperties = {
    width: CANVAS_NODE_WIDTH,
    minHeight: CANVAS_NODE_HEIGHT,
    boxSizing: "border-box",
    padding: "8px 10px",
    borderRadius: 8,
    border: `1.5px solid ${nodeBorderColor(data)}`,
    background: nodeBackground(data),
    color: "var(--maestro-text)",
    fontSize: 12,
    lineHeight: 1.4,
    display: "flex",
    flexDirection: "column",
    gap: 4,
  };
  const badgeStyle: CSSProperties = {
    fontSize: 11,
    padding: "0 5px",
    borderRadius: 4,
    border: "1px solid var(--maestro-line)",
    background: "var(--maestro-panel)",
    color: "var(--maestro-muted)",
  };
  return (
    <div style={cardStyle} data-testid={`canvas-node-${data.nodeKey}`}>
      <Handle type="target" position={Position.Left} isConnectable={false} />
      <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 6 }}>
        <strong style={{ fontSize: 13, fontWeight: 600 }}>{data.label}</strong>
        <span style={{ ...badgeStyle, flexShrink: 0 }}>{isHuman ? "人工" : "Agent"}</span>
      </div>
      <div style={{ display: "flex", alignItems: "center", gap: 4, flexWrap: "wrap" }}>
        <code style={{ fontSize: 11, color: "var(--maestro-muted)" }}>{data.nodeKey}</code>
        {data.gateId ? <span style={badgeStyle}>{data.gateId}</span> : null}
        {data.gateBadges.map((label) => (
          <span key={label} style={{ ...badgeStyle, color: "var(--maestro-amber)", background: "var(--maestro-amberbg)" }}>
            {label}
          </span>
        ))}
        <button
          type="button"
          aria-label={`画布选中节点${data.nodeKey}`}
          onClick={(event) => {
            event.stopPropagation();
            document.dispatchEvent(new CustomEvent("maestro:canvas-select-node", { detail: data.nodeKey }));
          }}
          style={{ ...badgeStyle, cursor: "pointer", marginLeft: "auto", padding: "1px 6px", fontSize: 12 }}
        >
          选中
        </button>
      </div>
      <div style={{ display: "flex", alignItems: "center", gap: 4, flexWrap: "wrap" }}>
        <code style={{ fontSize: 11 }}>{shortRoleVersion(data.roleVersionId)}</code>
        <span style={roleBadgeStyle(data, badgeStyle)}>{roleStateLabel(data.roleState)}</span>
        {data.jobName ? <span style={{ fontSize: 11, color: "var(--maestro-muted)" }}>{data.jobName}</span> : null}
      </div>
      {isNodeBlocked({ role_state: data.roleState }) && data.blockedReason ? (
        <div style={{ fontSize: 11, color: "var(--maestro-red)" }} title={data.blockedReason}>
          {data.blockedReason.length > 48 ? `${data.blockedReason.slice(0, 48)}…` : data.blockedReason}
        </div>
      ) : null}
      <Handle type="source" position={Position.Right} isConnectable={false} />
    </div>
  );
}

const NODE_TYPES = { workflowNode: WorkflowNodeCard };

function CanvasToolbar({ title }: { readonly title: string }): JSX.Element {
  const rf = useReactFlow();
  const buttonStyle: CSSProperties = {
    padding: "3px 9px",
    borderRadius: 6,
    border: "1px solid var(--maestro-line)",
    background: "var(--maestro-panel)",
    color: "var(--maestro-text)",
    cursor: "pointer",
    fontSize: 12,
  };
  return (
    <div
      style={{
        display: "flex",
        alignItems: "center",
        justifyContent: "space-between",
        gap: 8,
        flexWrap: "wrap",
        padding: "6px 8px",
        marginBottom: 8,
        borderBottom: "1px solid var(--maestro-line)",
      }}
    >
      <span style={{ fontSize: 12, color: "var(--maestro-muted)" }}>{title}</span>
      <div style={{ display: "flex", alignItems: "center", gap: 6, flexWrap: "wrap" }}>
        <button type="button" aria-label="画布适应视图" style={buttonStyle} onClick={() => void rf.fitView({ padding: 0.15 })}>
          适应视图
        </button>
        <button type="button" aria-label="画布放大" style={buttonStyle} onClick={() => void rf.zoomIn({ duration: 150 })}>
          放大
        </button>
        <button type="button" aria-label="画布缩小" style={buttonStyle} onClick={() => void rf.zoomOut({ duration: 150 })}>
          缩小
        </button>
        <button type="button" aria-label="画布重置视图" style={buttonStyle} onClick={() => void rf.setViewport({ x: 0, y: 0, zoom: 1 })}>
          重置
        </button>
      </div>
    </div>
  );
}

export interface WorkflowCanvasViewProps {
  readonly nodes: readonly WorkflowNodeView[];
  readonly edges: readonly WorkflowEdgeView[];
  readonly gateOptions?: Readonly<Record<string, unknown>>;
  readonly jobs?: readonly BuiltinJobView[];
  /** Built-in workflow_key used to enrich nodes with handbook gate_id labels. */
  readonly catalogWorkflowKey?: string | null;
  readonly selectedNodeKey?: string | null;
  readonly onSelectNode: (nodeKey: string) => void;
  readonly height?: number;
  readonly ariaLabel?: string;
}

export function WorkflowCanvasView({
  nodes,
  edges,
  gateOptions = {},
  jobs = [],
  catalogWorkflowKey = null,
  selectedNodeKey = null,
  onSelectNode,
  height = 520,
  ariaLabel = "工作流交互画布",
}: WorkflowCanvasViewProps): JSX.Element {
  const graph = useMemo(() => layoutWorkflowGraph(nodes, edges), [nodes, edges]);
  const gateByNode = useMemo(() => {
    const map = new Map<string, string>();
    if (catalogWorkflowKey === null) return map;
    const catalogFlow = BUILTIN_WORKFLOW_CATALOG.workflows.find(
      (flow) => flow.workflow_key === catalogWorkflowKey,
    );
    for (const node of catalogFlow?.nodes ?? []) {
      if (node.gate_id !== null) map.set(node.node_key, node.gate_id);
    }
    return map;
  }, [catalogWorkflowKey]);

  const jobNameFor = useCallback(
    (roleVersionId: string | null): string => {
      if (roleVersionId === null) return "";
      return jobs.find((job) => job.role_version_id === roleVersionId)?.name ?? "";
    },
    [jobs],
  );

  const flowNodes = useMemo<WorkflowCanvasNode[]>(
    () =>
      graph.nodes.map((positioned) => {
        const source = nodes.find((node) => node.node_key === positioned.nodeKey);
        const gateId = gateByNode.get(positioned.nodeKey) ?? "";
        const data: CanvasNodeData = {
          label: source?.title ?? positioned.nodeKey,
          nodeKey: positioned.nodeKey,
          nodeType: source?.node_type ?? "agent_task",
          gateId,
          gateBadges: gateId.length > 0 ? gateOptionBadges({ gate_options: gateOptions }, gateId).map((badge) => badge.label) : [],
          roleVersionId: source?.required_role_version_id ?? null,
          jobName: jobNameFor(source?.required_role_version_id ?? null),
          roleState:
            source?.role_state ?? (catalogWorkflowKey !== null ? "builtin_template" : "unassigned"),
          blockedReason: source?.role_block_reason ?? null,
          selected: selectedNodeKey === positioned.nodeKey,
        };
        return {
          id: positioned.nodeKey,
          type: "workflowNode",
          position: { x: positioned.x, y: positioned.y },
          data,
          draggable: true,
        };
      }),
    [graph, nodes, gateByNode, gateOptions, selectedNodeKey, jobNameFor],
  );

  const [localNodes, setLocalNodes, onNodesChange] = useNodesState<WorkflowCanvasNode>(flowNodes);
  useEffect(() => {
    setLocalNodes(flowNodes);
  }, [flowNodes, setLocalNodes]);

  useEffect(() => {
    const handler = (event: Event) => {
      const detail = (event as CustomEvent<string>).detail;
      if (typeof detail === "string") onSelectNode(detail);
    };
    document.addEventListener("maestro:canvas-select-node", handler);
    return () => document.removeEventListener("maestro:canvas-select-node", handler);
  }, [onSelectNode]);

  const targetGate = useMemo(() => {
    const map = new Map<string, string>();
    for (const [nodeKey, gateId] of gateByNode) {
      for (const badge of gateOptionBadges({ gate_options: gateOptions }, gateId)) {
        map.set(nodeKey, badge.label);
      }
    }
    return map;
  }, [gateByNode, gateOptions]);

  const flowEdges = useMemo<Edge[]>(
    () =>
      graph.edges.map((edge) => ({
        id: edge.id,
        source: edge.fromNodeKey,
        target: edge.toNodeKey,
        type: "smoothstep",
        animated: edge.backEdge,
        label: targetGate.get(edge.toNodeKey),
        labelStyle: { fontSize: 11, fill: "var(--maestro-amber)" },
        labelBgStyle: { fill: "var(--maestro-amberbg)" },
        style: { stroke: edge.backEdge ? "var(--maestro-red)" : "var(--maestro-blue)", strokeWidth: 1.5 },
        markerEnd: {
          type: MarkerType.ArrowClosed,
          color: edge.backEdge ? "#c2413b" : "#2563eb",
          width: 16,
          height: 16,
        },
      })),
    [graph, targetGate],
  );

  return (
    <div
      data-testid="workflow-canvas"
      aria-label={ariaLabel}
      style={{
        border: "1px solid var(--maestro-line)",
        borderRadius: 8,
        background: "var(--maestro-panel)",
        overflow: "hidden",
      }}
    >
      <ReactFlowProvider>
        <ul className="mv-sr-only" aria-label="画布节点索引">
          {nodes.map((node) => {
            const gateId = gateByNode.get(node.node_key) ?? "";
            const badges = gateId.length > 0 ? gateOptionBadges({ gate_options: gateOptions }, gateId) : [];
            return (
              <li key={node.node_key}>
                {node.title}（{node.node_key}）· {gateId || "—"}
                {badges.map((badge) => ` · ${badge.label}`).join("")} ·{" "}
                {roleStateLabel(node.role_state ?? (catalogWorkflowKey !== null ? "builtin_template" : "unassigned"))}
                {node.role_block_reason ? ` · ${node.role_block_reason}` : ""}
              </li>
            );
          })}
        </ul>
        <CanvasToolbar title={`${nodes.length} 个节点 · ${edges.length} 条边 · 可缩放/拖拽/点选节点`} />
        <div style={{ width: "100%", height }}>
          {nodes.length === 0 ? (
            <div style={{ padding: 24, color: "var(--maestro-muted)" }}>该工作流版本未携带节点，无法绘制流程画布。</div>
          ) : (
            <ReactFlow<WorkflowCanvasNode, Edge>
              nodes={localNodes}
              edges={flowEdges}
              nodeTypes={NODE_TYPES}
              onNodesChange={onNodesChange}
              onNodeClick={(_event, node) => onSelectNode(node.id)}
              fitView={graph.width <= 1100}
              fitViewOptions={{ padding: 0.12, maxZoom: 1 }}
              defaultViewport={{ x: 24, y: 20, zoom: 0.65 }}
              minZoom={0.2}
              maxZoom={2}
              nodesConnectable={false}
              elementsSelectable
              proOptions={{ hideAttribution: true }}
            >
              <Background variant={BackgroundVariant.Dots} gap={18} size={1} color="#e4e9f0" />
              <Controls showInteractive={false} />
              <MiniMap
                pannable
                zoomable
                nodeColor={(node) => {
                  const data = node.data as CanvasNodeData;
                  return isNodeBlocked({ role_state: data.roleState }) ? "#c2413b" : "#2563eb";
                }}
              />
            </ReactFlow>
          )}
        </div>
        <div
          style={{
            display: "flex",
            gap: 12,
            flexWrap: "wrap",
            padding: "6px 8px",
            borderTop: "1px solid var(--maestro-line)",
            fontSize: 11,
            color: "var(--maestro-muted)",
          }}
        >
          <span>蓝色边框：Agent / 就绪</span>
          <span>紫色边框：人工节点</span>
          <span>红色边框：blocked（岗位版本不可用）</span>
          <span>点击节点可在右侧查看并联动 P07 岗位绑定</span>
        </div>
      </ReactFlowProvider>
    </div>
  );
}
