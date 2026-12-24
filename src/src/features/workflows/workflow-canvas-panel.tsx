/**
 * P12 interactive workflow canvas panel.
 *
 * Lets the user switch between the 4 read-only built-in templates and their own
 * workflow drafts, inspect the real DAG with zoom / pan / minimap / node drag,
 * and click a node to see its gate, role version and read-only job template.
 */
import { useMemo } from "react";
import type { JSX } from "react";
import { Alert, Button, Card, Empty, Select, Space, Tabs, Typography } from "@maestro/ui";

import type {
  AppError,
  AssetView,
  BuiltinJobView,
  BuiltinWorkflowView,
  WorkflowNodeView,
} from "../../shared/api/ipc.js";
import { BUILTIN_WORKFLOW_CATALOG } from "./builtin-workflow-data.js";
import { NodeJobTemplateSection } from "./workflow-library-panels.js";
import {
  builtinWorkflowBadges,
  findJobForRoleVersion,
  isNodeBlocked,
  roleStateLabel,
} from "./workflow-library-model.js";
import { WorkflowCanvasView, layoutWorkflowGraph } from "./workflow-canvas.js";

export type WorkflowCanvasSource = "builtin" | "draft";

export interface WorkflowCanvasPanelProps {
  readonly source: WorkflowCanvasSource;
  readonly onSourceChange: (source: WorkflowCanvasSource) => void;
  readonly builtinWorkflows: readonly BuiltinWorkflowView[];
  readonly selectedBuiltinKey: string | null;
  readonly onSelectBuiltinKey: (key: string) => void;
  readonly drafts: readonly AssetView[];
  readonly selectedDraftId: string | null;
  readonly onSelectDraft: (id: string) => void;
  readonly draftDetail: AssetView | null;
  readonly draftDetailLoading: boolean;
  readonly draftDetailError: AppError | null;
  readonly onRetryDetail: () => void;
  readonly jobs: readonly BuiltinJobView[];
  readonly selectedNodeKey: string | null;
  readonly onSelectNode: (nodeKey: string) => void;
  readonly onOpenBinding: (nodeKey: string) => void;
  readonly offline: boolean;
}

function nodeBadgeTone(node: WorkflowNodeView): string {
  if (isNodeBlocked(node)) return "mv-badge amber";
  if (node.role_state === "ready") return "mv-badge green";
  return "mv-badge";
}

export function WorkflowCanvasPanel({
  source,
  onSourceChange,
  builtinWorkflows,
  selectedBuiltinKey,
  onSelectBuiltinKey,
  drafts,
  selectedDraftId,
  onSelectDraft,
  draftDetail,
  draftDetailLoading,
  draftDetailError,
  onRetryDetail,
  jobs,
  selectedNodeKey,
  onSelectNode,
  onOpenBinding,
  offline,
}: WorkflowCanvasPanelProps): JSX.Element {
  const builtin = builtinWorkflows.find((flow) => flow.builtin_key === selectedBuiltinKey) ?? null;
  const catalogKey = source === "builtin" ? (builtin?.builtin_key ?? null) : (draftDetail?.builtin_key ?? null);
  const nodes = source === "builtin" ? (builtin?.nodes ?? []) : (draftDetail?.nodes ?? []);
  const edges = source === "builtin" ? (builtin?.edges ?? []) : (draftDetail?.edges ?? []);
  const gateOptions = source === "builtin" ? (builtin?.gate_options ?? {}) : (draftDetail?.gate_options ?? {});
  const gates = source === "builtin" ? (builtin?.gates ?? []) : (draftDetail?.gates ?? []);
  const graph = useMemo(() => layoutWorkflowGraph(nodes, edges), [nodes, edges]);
  const selectedNode = nodes.find((node) => node.node_key === selectedNodeKey) ?? null;
  const boundJob = selectedNode === null ? null : findJobForRoleVersion(jobs, selectedNode.required_role_version_id);
  const catalogFlow = useMemo(
    () => BUILTIN_WORKFLOW_CATALOG.workflows.find((flow) => flow.workflow_key === catalogKey) ?? null,
    [catalogKey],
  );
  const selectedGate = useMemo(
    () => catalogFlow?.nodes.find((node) => node.node_key === selectedNodeKey)?.gate_id ?? null,
    [catalogFlow, selectedNodeKey],
  );

  return (
    <Card className="mv-card" title="流程交互画布（P12）" style={{ marginBottom: 16 }} data-testid="workflow-canvas-panel">
      <Space orientation="vertical" size="middle" style={{ width: "100%" }}>
        <Typography.Paragraph type="secondary" style={{ marginBottom: 0 }}>
          直接读取内置流程定义或 `workflow.get` 的真实节点与边，自动分层绘制可缩放、可平移、可拖拽的 DAG 画布；
          点选节点联动右侧门禁与岗位详情，草稿节点可一键跳转 P07 绑定岗位版本。
        </Typography.Paragraph>

        <Tabs
          activeKey={source}
          onChange={(key) => onSourceChange(key as WorkflowCanvasSource)}
          items={[
            {
              key: "builtin",
              label: "内置流程（只读）",
              children: (
                <Space size="small" wrap>
                  <Select<string>
                    aria-label="画布内置流程选择"
                    style={{ minWidth: 280 }}
                    value={selectedBuiltinKey}
                    onChange={onSelectBuiltinKey}
                    options={builtinWorkflows.map((flow) => ({
                      value: flow.builtin_key,
                      label: `${flow.name}（${flow.builtin_key}）`,
                    }))}
                  />
                  {builtin === null ? null : (
                    <Space size={4} wrap>
                      {builtinWorkflowBadges(builtin).map((badge) => (
                        <span key={badge.label} className={badge.tone === "amber" ? "mv-badge amber" : "mv-badge"}>
                          {badge.label}
                        </span>
                      ))}
                    </Space>
                  )}
                </Space>
              ),
            },
            {
              key: "draft",
              label: "用户工作流草稿",
              children: (
                <Space size="small" wrap>
                  <Select<string>
                    aria-label="画布用户工作流选择"
                    style={{ minWidth: 280 }}
                    value={selectedDraftId}
                    onChange={onSelectDraft}
                    options={drafts.map((draft) => ({
                      value: draft.asset_id,
                      label: `${draft.name ?? draft.asset_id}（${draft.asset_id}）`,
                    }))}
                  />
                  {draftDetail === null ? (
                    <span className="mv-muted mv-tiny">
                      {drafts.length === 0 ? "暂无用户草稿：先在 P06 采纳内置流程或新建草稿" : "选择草稿以加载节点与边"}
                    </span>
                  ) : (
                    <span className="mv-mono mv-tiny">
                      {draftDetail.version_id} · {draftDetail.status}
                    </span>
                  )}
                </Space>
              ),
            },
          ]}
        />

        {source === "draft" && draftDetailError !== null ? (
          <Alert
            type="error"
            showIcon
            title="画布详情加载失败"
            description={draftDetailError.message}
            action={
              <Button size="small" onClick={onRetryDetail} disabled={offline || draftDetailLoading}>
                重试
              </Button>
            }
          />
        ) : null}

        <div className="mv-canvas-layout">
          <div className="mv-canvas-main">
            <WorkflowCanvasView
              nodes={nodes}
              edges={edges}
              gateOptions={gateOptions}
              jobs={jobs}
              catalogWorkflowKey={catalogKey}
              selectedNodeKey={selectedNodeKey}
              onSelectNode={onSelectNode}
              ariaLabel={source === "builtin" ? "内置流程交互画布" : "用户工作流交互画布"}
            />
            <div className="mv-muted mv-tiny" style={{ marginTop: 6 }}>
              分层：{graph.layers} 层 · 节点：{nodes.length} · 边：{edges.length} · 门禁序列：
              {gates.length === 0 ? "—" : gates.join(" → ")}
            </div>
          </div>

          <aside className="mv-canvas-aside" aria-label="画布节点详情">
            <Typography.Title level={5} style={{ marginTop: 0 }}>
              节点详情
            </Typography.Title>
            {selectedNode === null ? (
              <Empty
                image={Empty.PRESENTED_IMAGE_SIMPLE}
                description="在左侧画布点击任一节点查看门禁、岗位与模板"
              />
            ) : (
              <Space orientation="vertical" size="small" style={{ width: "100%" }}>
                <div>
                  <Typography.Text strong>{selectedNode.title}</Typography.Text>
                  <div className="mv-mono mv-tiny">{selectedNode.node_key}</div>
                </div>
                <dl className="mv-kv">
                  <dt>类型</dt>
                  <dd>{selectedNode.node_type}</dd>
                  <dt>门禁</dt>
                  <dd>{selectedGate ?? "—"}</dd>
                  <dt>所需岗位版本</dt>
                  <dd>
                    <span className="mv-mono">{selectedNode.required_role_version_id ?? "—"}</span>
                    {boundJob === null ? null : <div>{boundJob.name}</div>}
                  </dd>
                  <dt>岗位状态</dt>
                  <dd>
                    <span className={nodeBadgeTone(selectedNode)}>{roleStateLabel(selectedNode.role_state)}</span>
                    {isNodeBlocked(selectedNode) && selectedNode.role_block_reason ? (
                      <div className="mv-block-reason">{selectedNode.role_block_reason}</div>
                    ) : null}
                  </dd>
                </dl>
                {source === "draft" ? (
                  <Button
                    size="small"
                    type="primary"
                    aria-label={`画布跳转绑定节点${selectedNode.node_key}`}
                    onClick={() => onOpenBinding(selectedNode.node_key)}
                    disabled={offline}
                  >
                    在 P07 绑定此节点岗位
                  </Button>
                ) : null}
                {boundJob === null ? null : (
                  <NodeJobTemplateSection job={boundJob} nodeKey={selectedNode.node_key} />
                )}
              </Space>
            )}
          </aside>
        </div>
      </Space>
    </Card>
  );
}
