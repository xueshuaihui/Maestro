/**
 * S4-I workflow library presentational panels (P06 / P07 / P11).
 *
 * Split out from `WorkflowLibraryPage` so every state (loading / empty / error /
 * offline cache / permission denied / read-only detail / duplicate-safe adopt /
 * blocked node / gate workbench) can be rendered with `renderToStaticMarkup`
 * and asserted without a DOM or a live IPC client.
 */
import type { JSX } from "react";
import {
  Alert,
  Button,
  Card,
  Input,
  Select,
  Space,
  StatePanel,
  Table,
  Typography,
} from "@maestro/ui";

import type {
  AppError,
  AssetView,
  BuiltinJobView,
  BuiltinWorkflowView,
  WorkflowNodeView,
} from "../../shared/api/ipc.js";
import {
  DEFAULT_CATALOG,
  automationLabel,
  blockedNodeCount,
  builtinWorkflowAdoptable,
  builtinWorkflowBadges,
  catalogEscalations,
  catalogGates,
  catalogTotals,
  checksForGate,
  failureActionLabel,
  findJobForRoleVersion,
  gateOptionBadges,
  humanChecks,
  isNodeBlocked,
  nodeRoleOptions,
  nodeTypeCounts,
  roleStateLabel,
  ruleName,
  vetoesForGate,
  workflowSourceLabel,
  workflowStatusLabel,
  workflowsForGate,
  type RoleOption,
} from "./workflow-library-model.js";
import type { BuiltinWorkflowCatalog } from "./builtin-workflow-data.js";

export interface WorkflowErrorAlertProps {
  readonly error: AppError | null;
}

export function WorkflowErrorAlert({ error }: WorkflowErrorAlertProps): JSX.Element | null {
  if (error === null) return null;
  return (
    <Alert
      type="error"
      showIcon
      title={`${error.code}: ${error.message}`}
      description={`correlation_id=${error.correlation_id}`}
      style={{ marginBottom: 16 }}
    />
  );
}

export interface WorkflowOutcomeAlertProps {
  readonly text: string | null;
}

export function WorkflowOutcomeAlert({ text }: WorkflowOutcomeAlertProps): JSX.Element | null {
  if (text === null) return null;
  return <Alert type="success" showIcon title={text} style={{ marginBottom: 16 }} />;
}

export interface WorkflowRefreshingNoticeProps {
  readonly refreshing: boolean;
  readonly hasData: boolean;
}

/**
 * TC-112.S03 Refreshing: existing data stays visible with an overlay hint,
 * never the initial skeleton. Distinct copy/test id from Initial Loading.
 */
export function WorkflowRefreshingNotice({
  refreshing,
  hasData,
}: WorkflowRefreshingNoticeProps): JSX.Element | null {
  if (!refreshing || !hasData) return null;
  return (
    <Alert
      data-testid="workflow-refreshing"
      type="info"
      showIcon
      style={{ marginBottom: 16 }}
      title="正在刷新…（保留上次加载的数据）"
      description="旧数据保持可见并叠加刷新指示；刷新完成后列表与详情会替换为最新响应。"
    />
  );
}

export interface WorkflowConflictAlertProps {
  readonly error: AppError | null;
}

/** TC-112.S03 Conflict: a distinct banner that keeps the user's local input. */
export function WorkflowConflictAlert({ error }: WorkflowConflictAlertProps): JSX.Element | null {
  if (error === null) return null;
  return (
    <Alert
      data-testid="workflow-conflict"
      type="warning"
      showIcon
      style={{ marginBottom: 16 }}
      title="Conflict：同名或版本冲突，本地输入已保留"
      description={`${error.code}: ${error.message}（correlation_id=${error.correlation_id}）。请修改名称或刷新后再试，系统不会覆盖已有工作流。`}
    />
  );
}

export interface OfflineNoticeProps {
  readonly offline: boolean;
  readonly hasCache: boolean;
  readonly onReconnect: () => void;
}

/** TC-139.S04: daemon disconnect keeps the last cache (marked stale) and disables writes. */
export function OfflineNotice({
  offline,
  hasCache,
  onReconnect,
}: OfflineNoticeProps): JSX.Element | null {
  if (!offline) return null;
  return (
    <Alert
      data-testid="workflow-offline"
      type="warning"
      showIcon
      style={{ marginBottom: 16 }}
      title="Daemon 未连接：写操作已禁用"
      description={
        <Space orientation="vertical" size="small" style={{ width: "100%" }}>
          <span>
            {hasCache
              ? "以下内容为最后一次成功加载的缓存，可能已过期；重新连接后会自动重新拉取当前页数据。"
              : "当前没有可用的缓存数据；重新连接后会重新拉取工作流库。"}
          </span>
          <span>
            <Button size="small" onClick={onReconnect} aria-label="重新连接并重取工作流库">
              重新连接
            </Button>
          </span>
        </Space>
      }
    />
  );
}

export interface PermissionDeniedPanelProps {
  readonly requested: boolean;
  readonly onRequest: () => void;
}

/**
 * TC-136.S05: permission denied hides the built-in definition body entirely and
 * offers an access request entry; it never looks like the read-only state.
 */
export function PermissionDeniedPanel({
  requested,
  onRequest,
}: PermissionDeniedPanelProps): JSX.Element {
  return (
    <Card
      className="mv-card"
      title="工作流库 · 内置流程（无权限）"
      style={{ marginBottom: 16 }}
      data-testid="builtin-workflow-permission-denied"
    >
      <Alert
        type="warning"
        showIcon
        title="无权限查看内置工作流"
        description="当前用户没有查看内置流程定义的权限，内置定义正文已隐藏。"
      />
      <Space orientation="vertical" size="small" style={{ width: "100%", marginTop: 12 }}>
        <Button onClick={onRequest} aria-label="申请查看内置工作流权限">
          申请授权
        </Button>
        {requested ? (
          <Alert
            type="info"
            showIcon
            title="已记录授权申请：请联系项目管理员授予内置工作流查看权限（builtinWorkflow.list）"
          />
        ) : null}
      </Space>
    </Card>
  );
}

export interface BuiltinWorkflowsPanelProps {
  readonly workflows: readonly BuiltinWorkflowView[];
  readonly loading: boolean;
  readonly error: AppError | null;
  readonly permissionDenied: boolean;
  readonly permissionRequested: boolean;
  readonly onRequestPermission: () => void;
  readonly offline: boolean;
  readonly selectedKey: string | null;
  readonly onSelect: (builtinKey: string) => void;
  readonly adoptName: string;
  readonly onAdoptNameChange: (value: string) => void;
  readonly adoptingKey: string | null;
  readonly busy: boolean;
  readonly jobs: readonly BuiltinJobView[];
  readonly onAdopt: (workflow: BuiltinWorkflowView) => void;
  readonly onRetry: () => void;
  /** Optional shortcut to open the interactive DAG canvas (P12). */
  readonly onOpenCanvas?: (builtinKey: string) => void;
}

/**
 * P06 built-in workflow library: read-only cards, read-only detail (no inputs
 * and no edit/publish buttons) and the adopt entry that creates a user draft.
 */
export function BuiltinWorkflowsPanel({
  workflows,
  loading,
  error,
  permissionDenied,
  permissionRequested,
  onRequestPermission,
  offline,
  selectedKey,
  onSelect,
  adoptName,
  onAdoptNameChange,
  adoptingKey,
  busy,
  jobs,
  onAdopt,
  onRetry,
  onOpenCanvas,
}: BuiltinWorkflowsPanelProps): JSX.Element {
  if (permissionDenied) {
    return (
      <PermissionDeniedPanel requested={permissionRequested} onRequest={onRequestPermission} />
    );
  }
  const selected = workflows.find((workflow) => workflow.builtin_key === selectedKey) ?? null;
  const nameReady = adoptName.trim().length > 0;

  const columns = [
    {
      title: "名称",
      key: "name",
      render: (_value: unknown, workflow: BuiltinWorkflowView) => (
        <div>
          <Typography.Text strong>{workflow.name}</Typography.Text>
          <div className="mv-mono">{workflow.builtin_key}</div>
        </div>
      ),
    },
    {
      title: "门禁序列",
      key: "gates",
      render: (_value: unknown, workflow: BuiltinWorkflowView) => (
        <Space size="small" wrap>
          {workflow.gates.map((gateId) => (
            <span key={gateId} className="mv-mono">
              {gateId}
              {gateOptionBadges(workflow, gateId).map((badge) => (
                <span key={badge.label} className="mv-badge amber" style={{ marginLeft: 4 }}>
                  {badge.label}
                </span>
              ))}
            </span>
          ))}
          {workflow.gates.length === 0 ? "—" : null}
        </Space>
      ),
    },
    {
      title: "节点（Agent / 人工）",
      key: "nodes",
      render: (_value: unknown, workflow: BuiltinWorkflowView) => {
        const counts = nodeTypeCounts(workflow.nodes);
        return (
          <span>
            {counts.total}（{counts.agent} / {counts.human}）
          </span>
        );
      },
    },
    {
      title: "状态",
      key: "badges",
      render: (_value: unknown, workflow: BuiltinWorkflowView) => (
        <Space size="small" wrap>
          {builtinWorkflowBadges(workflow).map((badge) => (
            <span
              key={badge.label}
              className={badge.tone === "amber" ? "mv-badge amber" : "mv-badge"}
            >
              {badge.label}
            </span>
          ))}
        </Space>
      ),
    },
    {
      title: "操作",
      key: "actions",
      render: (_value: unknown, workflow: BuiltinWorkflowView) => (
        <Space size="small" wrap>
          <Button
            size="small"
            aria-label={`查看内置流程${workflow.name}详情`}
            onClick={() => onSelect(workflow.builtin_key)}
          >
            查看详情
          </Button>
          {onOpenCanvas === undefined ? null : (
            <Button
              size="small"
              aria-label={`查看${workflow.name}流程画布`}
              onClick={() => onOpenCanvas(workflow.builtin_key)}
            >
              流程画布
            </Button>
          )}
          <Button
            type="primary"
            size="small"
            autoInsertSpace={false}
            aria-label={`采纳${workflow.name}`}
            disabled={
              busy ||
              offline ||
              adoptingKey !== null ||
              !nameReady ||
              !builtinWorkflowAdoptable(workflow)
            }
            onClick={() => onAdopt(workflow)}
          >
            {adoptingKey === workflow.builtin_key ? "采纳中…" : "采纳"}
          </Button>
        </Space>
      ),
    },
  ];

  return (
    <Card
      className="mv-card"
      title={`内置流程（${workflows.length}）`}
      style={{ marginBottom: 16 }}
      data-testid="builtin-workflows-panel"
    >
      <Space orientation="vertical" size="middle" style={{ width: "100%" }}>
        <Typography.Paragraph type="secondary" style={{ marginBottom: 0 }}>
          内置流程来自只读模板：可查看门禁、节点与岗位映射，或填写草稿名称后点击「采纳」生成独立的用户草稿。只读详情内不提供编辑与发布入口。
        </Typography.Paragraph>

        <div className="mv-field">
          <span className="mv-muted">采纳后的草稿名称</span>
          <Input
            aria-label="采纳后的工作流名称"
            placeholder="输入新草稿名称，如：我的需求驱动流程"
            value={adoptName}
            disabled={offline}
            onChange={(event) => onAdoptNameChange(event.target.value)}
            style={{ maxWidth: 520 }}
          />
          <span className="mv-muted mv-tiny">
            {nameReady ? "名称已填写，可点击任一内置流程行的「采纳」" : "请先填写名称，采纳入口才会启用"}
          </span>
        </div>

        {loading && workflows.length > 0 ? (
          <span className="mv-muted" data-testid="builtin-refreshing">
            正在刷新内置流程，保留上次列表…
          </span>
        ) : null}

        {loading && workflows.length === 0 ? (
          <StatePanel state="loading" />
        ) : error !== null && workflows.length === 0 ? (
          <StatePanel
            state="error"
            error={{
              code: error.code,
              message: error.message,
              retryable: error.retryable,
              correlation_id: error.correlation_id,
            }}
            onRetry={onRetry}
          />
        ) : workflows.length === 0 ? (
          <div>
            <StatePanel state="empty" emptyLabel="暂无内置流程" emptyCount={0} />
            <Button size="small" onClick={onRetry}>
              重新加载内置流程
            </Button>
          </div>
        ) : (
          <Table
            rowKey="builtin_key"
            dataSource={workflows}
            columns={columns}
            pagination={false}
          />
        )}

        {selected === null ? null : (
          <BuiltinWorkflowDetail workflow={selected} jobs={jobs} />
        )}
      </Space>
    </Card>
  );
}

export interface BuiltinWorkflowDetailProps {
  readonly workflow: BuiltinWorkflowView;
  readonly jobs: readonly BuiltinJobView[];
}

/**
 * Read-only detail of one built-in workflow. Contains no input/select/textarea
 * and no edit/publish buttons: the template can only be viewed and adopted.
 */
export function BuiltinWorkflowDetail({
  workflow,
  jobs,
}: BuiltinWorkflowDetailProps): JSX.Element {
  const nodeColumns = [
    { title: "节点", dataIndex: "node_key", key: "node_key" },
    { title: "标题", dataIndex: "title", key: "title" },
    { title: "类型", dataIndex: "node_type", key: "node_type" },
    {
      title: "所需岗位版本（required_role_version_id）",
      key: "required_role_version_id",
      render: (_value: unknown, node: WorkflowNodeView) => {
        const job = findJobForRoleVersion(jobs, node.required_role_version_id);
        return (
          <span>
            <span className="mv-mono">{node.required_role_version_id ?? "—"}</span>
            {job === null ? null : (
              <span className="mv-badge" style={{ marginLeft: 6 }}>
                {job.name}
              </span>
            )}
          </span>
        );
      },
    },
  ];

  return (
    <section
      className="mv-job-detail"
      aria-label={`内置工作流详情：${workflow.name}`}
      data-readonly="true"
      data-testid="builtin-workflow-detail"
    >
      <div className="mv-between">
        <div>
          <Typography.Title level={5} style={{ marginBottom: 2 }}>
            {workflow.name}
          </Typography.Title>
          <span className="mv-mono">{workflow.workflow_id}</span>
        </div>
        <Space size="small" wrap>
          {builtinWorkflowBadges(workflow).map((badge) => (
            <span
              key={`detail-${badge.label}`}
              className={badge.tone === "amber" ? "mv-badge amber" : "mv-badge"}
            >
              {badge.label}
            </span>
          ))}
          <span className="mv-badge">v{workflow.version_no}</span>
        </Space>
      </div>

      <Typography.Paragraph type="secondary" style={{ marginBottom: 0 }}>
        只读详情：以下内容来自内置流程定义，仅供查看与采纳；编辑与发布入口不在此处提供。
      </Typography.Paragraph>

      <dl className="mv-kv">
        <dt>说明</dt>
        <dd>{workflow.description || "—"}</dd>
        <dt>门禁序列</dt>
        <dd>
          <Space size="small" wrap>
            {workflow.gates.map((gateId) => (
              <span key={`detail-gate-${gateId}`}>
                <span className="mv-mono">{gateId}</span>
                {gateOptionBadges(workflow, gateId).map((badge) => (
                  <span key={badge.label} className="mv-badge amber" style={{ marginLeft: 4 }}>
                    {badge.label}
                  </span>
                ))}
              </span>
            ))}
            {workflow.gates.length === 0 ? "—" : null}
          </Space>
        </dd>
        <dt>状态</dt>
        <dd>
          定义 {workflow.workflow_status} / 版本 {workflow.version_status}
        </dd>
        <dt>采纳条件</dt>
        <dd>
          {builtinWorkflowAdoptable(workflow)
            ? "已发布：可在上方填写名称后点击「采纳」生成独立用户草稿"
            : "当前不可采纳：仅在定义与版本均为 published 时可采纳"}
        </dd>
      </dl>

      <section aria-label="内置流程节点与岗位映射">
        <Typography.Text strong>
          节点与岗位映射（{workflow.nodes.length} 个节点，{workflow.edges.length} 条边）
        </Typography.Text>
        <Table
          rowKey="node_key"
          dataSource={[...workflow.nodes]}
          columns={nodeColumns}
          pagination={false}
          size="small"
        />
        <Typography.Paragraph type="secondary" style={{ marginTop: 8, marginBottom: 0 }}>
          边：
          {workflow.edges.length === 0
            ? "—"
            : workflow.edges
                .map((edge) => `${edge.from_node_key}→${edge.to_node_key}`)
                .join("、")}
        </Typography.Paragraph>
      </section>
    </section>
  );
}

export interface WorkflowListPanelProps {
  readonly workflows: readonly AssetView[];
  readonly busy: boolean;
  readonly offline: boolean;
  readonly loading?: boolean;
  readonly onRetry?: () => void;
  readonly onValidate: (workflow: AssetView) => void;
  readonly onPublish: (workflow: AssetView) => void;
  readonly onViewDetail: (workflow: AssetView) => void;
  readonly detail: AssetView | null;
  readonly detailLoading: boolean;
  readonly detailError: AppError | null;
  readonly onRetryDetail?: () => void;
}

/** User workflow list + detail (nodes/edges/gates come from `workflow.get`). */
export function WorkflowListPanel({
  workflows,
  busy,
  offline,
  loading = false,
  onRetry,
  onValidate,
  onPublish,
  onViewDetail,
  detail,
  detailLoading,
  detailError,
  onRetryDetail,
}: WorkflowListPanelProps): JSX.Element {
  const columns = [
    {
      title: "名称",
      key: "name",
      render: (_value: unknown, workflow: AssetView) => (
        <div>
          <Typography.Text strong>{workflow.name ?? workflow.asset_id}</Typography.Text>
          <div className="mv-mono">{workflow.asset_id}</div>
        </div>
      ),
    },
    {
      title: "来源",
      key: "source",
      render: (_value: unknown, workflow: AssetView) => (
        <span className="mv-badge">{workflowSourceLabel(workflow)}</span>
      ),
    },
    {
      title: "版本",
      dataIndex: "version_id",
      key: "version_id",
    },
    {
      title: "状态",
      key: "status",
      render: (_value: unknown, workflow: AssetView) => (
        <span>{workflowStatusLabel(workflow.status)}</span>
      ),
    },
    {
      title: "操作",
      key: "actions",
      render: (_value: unknown, workflow: AssetView) => (
        <Space size="small" wrap>
          <Button size="small" onClick={() => onViewDetail(workflow)}>
            详情
          </Button>
          <Button
            size="small"
            disabled={busy || offline}
            onClick={() => onValidate(workflow)}
          >
            校验
          </Button>
          <Button
            size="small"
            disabled={busy || offline || workflow.status !== "draft"}
            onClick={() => onPublish(workflow)}
          >
            发布
          </Button>
        </Space>
      ),
    },
  ];

  return (
    <Card
      className="mv-card"
      title={`工作流列表（${workflows.length}）`}
      style={{ marginBottom: 16 }}
      data-testid="workflow-list-panel"
    >
      <Space orientation="vertical" size="middle" style={{ width: "100%" }}>
        {loading && workflows.length === 0 ? (
          <StatePanel state="loading" />
        ) : workflows.length === 0 ? (
          <div>
            <StatePanel
              state="empty"
              emptyLabel="暂无工作流，先新建草稿或采纳内置流程"
              emptyCount={0}
            />
            {onRetry === undefined ? null : (
              <Button size="small" onClick={onRetry}>
                重新加载工作流
              </Button>
            )}
          </div>
        ) : (
          <Table
            rowKey="asset_id"
            dataSource={workflows}
            columns={columns}
            pagination={false}
            locale={{ emptyText: "暂无工作流，先新建草稿或采纳内置流程" }}
          />
        )}
        {detailLoading ? (
          <StatePanel state="loading" />
        ) : detailError !== null ? (
          <section data-testid="workflow-detail-partial" aria-label="列表可见但节点摘要加载失败">
            <Alert
              type="warning"
              showIcon
              style={{ marginBottom: 8 }}
              title="Partial Data：列表可见，但该工作流的节点摘要加载失败"
              description={`${detailError.code}: ${detailError.message}（correlation_id=${detailError.correlation_id}）。缺失字段单独标注，不以空值或零值冒充。`}
            />
            {onRetryDetail === undefined ? null : (
              <Button size="small" onClick={onRetryDetail}>
                重试加载节点摘要
              </Button>
            )}
          </section>
        ) : detail === null ? null : (
          <UserWorkflowDetail workflow={detail} />
        )}
      </Space>
    </Card>
  );
}

export interface UserWorkflowDetailProps {
  readonly workflow: AssetView;
}

/** Detail of a user workflow from the real `workflow.get` projection. */
export function UserWorkflowDetail({ workflow }: UserWorkflowDetailProps): JSX.Element {
  const nodes = workflow.nodes ?? [];
  const edges = workflow.edges ?? [];
  const gates = workflow.gates ?? [];
  return (
    <section
      className="mv-job-detail"
      aria-label={`用户工作流详情：${workflow.name ?? workflow.asset_id}`}
      data-testid="user-workflow-detail"
    >
      <Typography.Title level={5} style={{ marginBottom: 2 }}>
        {workflow.name ?? workflow.asset_id}
      </Typography.Title>
      <dl className="mv-kv">
        <dt>工作流 ID</dt>
        <dd className="mv-mono">{workflow.asset_id}</dd>
        <dt>版本</dt>
        <dd className="mv-mono">{workflow.version_id}</dd>
        <dt>来源</dt>
        <dd>{workflowSourceLabel(workflow)}</dd>
        <dt>状态</dt>
        <dd>{workflowStatusLabel(workflow.status)}</dd>
        <dt>门禁序列</dt>
        <dd>
          {gates.length === 0 ? (
            "未声明门禁"
          ) : (
            <Space size="small" wrap>
              {gates.map((gateId) => (
                <span key={gateId} className="mv-mono">
                  {gateId}
                </span>
              ))}
            </Space>
          )}
        </dd>
        <dt>节点 / 边</dt>
        <dd>
          {nodes.length} 个节点 / {edges.length} 条边
        </dd>
      </dl>
      {nodes.length === 0 ? (
        <Typography.Paragraph type="secondary" style={{ marginBottom: 0 }}>
          该版本响应未携带节点信息。
        </Typography.Paragraph>
      ) : (
        <Table
          rowKey="node_key"
          dataSource={[...nodes]}
          pagination={false}
          size="small"
          columns={[
            { title: "节点", dataIndex: "node_key", key: "node_key" },
            { title: "标题", dataIndex: "title", key: "title" },
            { title: "类型", dataIndex: "node_type", key: "node_type" },
            {
              title: "所需岗位版本",
              key: "required_role_version_id",
              render: (_value: unknown, node: WorkflowNodeView) => (
                <span className="mv-mono">{node.required_role_version_id ?? "—"}</span>
              ),
            },
            {
              title: "岗位状态",
              key: "role_state",
              render: (_value: unknown, node: WorkflowNodeView) =>
                node.role_state === undefined ? (
                  "—"
                ) : (
                  <div>
                    <span className={isNodeBlocked(node) ? "mv-badge amber" : "mv-badge"}>
                      {roleStateLabel(node.role_state)}
                    </span>
                    {isNodeBlocked(node) && node.role_block_reason ? (
                      <div className="mv-block-reason">{node.role_block_reason}</div>
                    ) : null}
                  </div>
                ),
            },
          ]}
        />
      )}
    </section>
  );
}

export interface NodeRoleBindingPanelProps {
  readonly jobs: readonly BuiltinJobView[];
  readonly roles: readonly AssetView[];
  readonly drafts: readonly AssetView[];
  readonly selectedWorkflowId: string | null;
  readonly onSelectWorkflow: (workflowId: string) => void;
  readonly detail: AssetView | null;
  readonly detailLoading: boolean;
  readonly detailError: AppError | null;
  readonly selectedNodeKey: string | null;
  readonly onSelectNode: (nodeKey: string) => void;
  readonly bindRoleVersionId: string;
  readonly onBindRoleVersionChange: (value: string) => void;
  readonly onBind: () => void;
  readonly busy: boolean;
  readonly offline: boolean;
  readonly outcome: string | null;
  readonly error: AppError | null;
  readonly onRetryDetail: () => void;
}

/**
 * P07 node ↔ role version binding: draft workflow selector, node table with the
 * backend `role_state` / `role_block_reason` projection, built-in role version
 * options (`builtin:<job_key>:v1`) and the read-only three-section job template
 * of the bound built-in job.
 */
export function NodeRoleBindingPanel({
  jobs,
  roles,
  drafts,
  selectedWorkflowId,
  onSelectWorkflow,
  detail,
  detailLoading,
  detailError,
  selectedNodeKey,
  onSelectNode,
  bindRoleVersionId,
  onBindRoleVersionChange,
  onBind,
  busy,
  offline,
  outcome,
  error,
  onRetryDetail,
}: NodeRoleBindingPanelProps): JSX.Element {
  const options: readonly RoleOption[] = nodeRoleOptions(jobs, roles);
  const nodes = detail?.nodes ?? [];
  const selectedNode = nodes.find((node) => node.node_key === selectedNodeKey) ?? null;
  const boundJob =
    selectedNode === null ? null : findJobForRoleVersion(jobs, selectedNode.required_role_version_id);
  const blocked = blockedNodeCount(nodes);
  const isDraft = detail !== null && detail.status === "draft";

  const nodeColumns = [
    {
      title: "节点",
      key: "node_key",
      render: (_value: unknown, node: WorkflowNodeView) => (
        <div>
          <Typography.Text strong>{node.title}</Typography.Text>
          <div className="mv-mono">{node.node_key}</div>
        </div>
      ),
    },
    { title: "类型", dataIndex: "node_type", key: "node_type" },
    {
      title: "所需岗位版本",
      key: "required_role_version_id",
      render: (_value: unknown, node: WorkflowNodeView) => {
        const job = findJobForRoleVersion(jobs, node.required_role_version_id);
        return (
          <div>
            <span className="mv-mono">{node.required_role_version_id ?? "—"}</span>
            {job === null ? null : <div>{job.name}</div>}
          </div>
        );
      },
    },
    {
      title: "岗位状态",
      key: "role_state",
      render: (_value: unknown, node: WorkflowNodeView) => (
        <div>
          <span
            className={
              isNodeBlocked(node) ? "mv-badge amber" : node.role_state === "ready" ? "mv-badge green" : "mv-badge"
            }
          >
            {roleStateLabel(node.role_state)}
          </span>
          {isNodeBlocked(node) && node.role_block_reason ? (
            <div className="mv-block-reason" data-testid={`blocked-reason-${node.node_key}`}>
              {node.role_block_reason}
            </div>
          ) : null}
        </div>
      ),
    },
    {
      title: "操作",
      key: "actions",
      render: (_value: unknown, node: WorkflowNodeView) => (
        <Button
          size="small"
          aria-label={`选择节点${node.node_key}`}
          onClick={() => onSelectNode(node.node_key)}
        >
          选择
        </Button>
      ),
    },
  ];

  return (
    <Card
      className="mv-card"
      title="P07 节点与岗位绑定"
      style={{ marginBottom: 16 }}
      data-testid="node-role-binding-panel"
    >
      <Space orientation="vertical" size="middle" style={{ width: "100%" }}>
        <Typography.Paragraph type="secondary" style={{ marginBottom: 0 }}>
          仅草稿版本可绑定节点岗位。节点所需岗位版本写入{" "}
          <code>required_role_version_id</code>，内置岗位版本形如{" "}
          <code>builtin:&lt;job_key&gt;:v1</code>；岗位版本缺失、归档或未发布时节点显示{" "}
          <code>blocked</code> 并指明具体版本，改绑到可用版本后恢复就绪。
        </Typography.Paragraph>

        <div className="mv-field">
          <span className="mv-muted">选择草稿工作流</span>
          <Select<string>
            aria-label="选择需要绑定节点岗位的草稿工作流"
            placeholder="选择用户草稿工作流"
            disabled={drafts.length === 0}
            {...(selectedWorkflowId === null ? {} : { value: selectedWorkflowId })}
            onChange={(value) => onSelectWorkflow(value)}
            options={drafts.map((workflow) => ({
              value: workflow.asset_id,
              label: `${workflow.name ?? workflow.asset_id}（${workflow.version_id}）`,
            }))}
            style={{ width: "100%", maxWidth: 520 }}
          />
          <span className="mv-muted mv-tiny">
            {drafts.length === 0
              ? "暂无用户草稿：先在工作流库采纳内置流程或新建草稿"
              : `可选草稿：${drafts.map((workflow) => workflow.name ?? workflow.asset_id).join("、")}`}
          </span>
        </div>

        {outcome === null ? null : <WorkflowOutcomeAlert text={outcome} />}
        <WorkflowErrorAlert error={error} />

        {detailLoading ? (
          <StatePanel state="loading" />
        ) : detailError !== null ? (
          <StatePanel
            state="error"
            error={{
              code: detailError.code,
              message: detailError.message,
              retryable: detailError.retryable,
              correlation_id: detailError.correlation_id,
            }}
            onRetry={onRetryDetail}
          />
        ) : detail === null ? null : (
          <Space orientation="vertical" size="middle" style={{ width: "100%" }}>
            <div className="mv-between">
              <div>
                <Typography.Text strong>{detail.name ?? detail.asset_id}</Typography.Text>
                <div className="mv-mono">{detail.version_id}</div>
              </div>
              <Space size="small" wrap>
                <span className="mv-badge">{workflowSourceLabel(detail)}</span>
                <span className="mv-badge">{workflowStatusLabel(detail.status)}</span>
                {blocked > 0 ? (
                  <span className="mv-badge amber">blocked 节点：{blocked}</span>
                ) : null}
              </Space>
            </div>
            {!isDraft ? (
              <Alert
                type="warning"
                showIcon
                title={`该版本不是草稿（status=${detail.status}），节点岗位绑定已禁用`}
              />
            ) : null}
            <Table
              rowKey="node_key"
              dataSource={[...nodes]}
              columns={nodeColumns}
              pagination={false}
              size="small"
              locale={{ emptyText: "该工作流版本未携带节点" }}
            />

            {selectedNode === null ? (
              <Typography.Paragraph type="secondary" style={{ marginBottom: 0 }}>
                在上表点击「选择」选定节点后可绑定岗位版本。
              </Typography.Paragraph>
            ) : (
              <section aria-label={`节点 ${selectedNode.node_key} 岗位绑定`}>
                <Typography.Text strong>
                  为节点 {selectedNode.node_key}（{selectedNode.title}）绑定岗位版本
                </Typography.Text>
                <Space orientation="vertical" size="small" style={{ width: "100%", marginTop: 8 }}>
                  <Select<string>
                    aria-label="节点所需岗位版本"
                    placeholder="选择岗位版本（内置岗位优先）"
                    allowClear
                    value={bindRoleVersionId.length === 0 ? null : bindRoleVersionId}
                    onChange={(value) => onBindRoleVersionChange(value ?? "")}
                    options={options.map((option) => ({
                      value: option.value,
                      label: `${option.label}${option.available ? "" : "（当前不可用）"}`,
                      disabled: !option.available,
                    }))}
                    style={{ width: "100%", maxWidth: 520 }}
                  />
                  <Button
                    type="primary"
                    disabled={busy || offline || !isDraft || bindRoleVersionId.length === 0}
                    onClick={onBind}
                    aria-label={`绑定节点${selectedNode.node_key}的岗位版本`}
                  >
                    绑定岗位版本
                  </Button>
                  {selectedNode.required_role_version_id === null ? (
                    <span className="mv-muted mv-tiny">当前节点未绑定岗位版本。</span>
                  ) : (
                    <span className="mv-muted mv-tiny">
                      当前绑定：<span className="mv-mono">{selectedNode.required_role_version_id}</span>
                    </span>
                  )}
                </Space>

                {boundJob === null ? (
                  <Typography.Paragraph type="secondary" style={{ marginBottom: 0, marginTop: 8 }}>
                    当前绑定不是内置岗位版本；内置岗位的三段提示词只在绑定内置岗位后展示。
                  </Typography.Paragraph>
                ) : (
                  <NodeJobTemplateSection job={boundJob} nodeKey={selectedNode.node_key} />
                )}
              </section>
            )}
          </Space>
        )}
      </Space>
    </Card>
  );
}

export interface NodeJobTemplateSectionProps {
  readonly job: BuiltinJobView;
  readonly nodeKey: string;
}

/** Read-only three-section job template injected into the node prompt view. */
export function NodeJobTemplateSection({ job, nodeKey }: NodeJobTemplateSectionProps): JSX.Element {
  return (
    <section
      className="mv-job-detail"
      aria-label={`节点 ${nodeKey} 的岗位模板（只读）：${job.name}`}
      data-readonly="true"
      data-testid={`node-job-template-${nodeKey}`}
      style={{ marginTop: 12 }}
    >
      <div className="mv-between">
        <Typography.Text strong>
          岗位模板（只读注入节点提示词）：{job.name}（{job.job_key}）
        </Typography.Text>
        <Space size="small" wrap>
          <span className="mv-badge">只读</span>
          <span className="mv-mono">{job.role_version_id}</span>
        </Space>
      </div>
      <Typography.Paragraph type="secondary" style={{ marginBottom: 0 }}>
        以下三段来自内置岗位定义，节点模板只读引用，用户侧不可改写内置内容。
      </Typography.Paragraph>
      <section aria-label="Agent专属提示词">
        <Typography.Text strong>Agent专属提示词（prompt）</Typography.Text>
        <pre className="mv-pre">{job.prompt}</pre>
      </section>
      <section aria-label="执行规则">
        <Typography.Text strong>执行规则（execution_rules）</Typography.Text>
        <pre className="mv-pre">{job.execution_rules}</pre>
      </section>
      <section aria-label="配套技能">
        <Typography.Text strong>配套技能（skill_catalog）</Typography.Text>
        <pre className="mv-pre">{job.skill_catalog}</pre>
      </section>
    </section>
  );
}

export interface GateWorkbenchPanelProps {
  readonly catalog?: BuiltinWorkflowCatalog;
}

/**
 * P11 gate & escalation workbench (read-only handbook baseline).
 *
 * Draws gates, the 76 per-check rules with evidence paths, the human signature
 * requirement, H1–H17 escalation sheets, the 7 engineering capabilities and the
 * 8 metrics directly from the generated catalog of the built-in asset.
 */
export function GateWorkbenchPanel({
  catalog = DEFAULT_CATALOG,
}: GateWorkbenchPanelProps): JSX.Element {
  const totals = catalogTotals(catalog);
  const escalations = catalogEscalations(catalog);
  const checks = (gateId: string) => checksForGate(catalog, gateId);

  return (
    <Card
      className="mv-card"
      title="P11 门禁与接管工作台（内置手册基线 · 只读）"
      style={{ marginBottom: 16 }}
      data-testid="gate-workbench-panel"
    >
      <Space orientation="vertical" size="middle" style={{ width: "100%" }}>
        <Typography.Paragraph type="secondary" style={{ marginBottom: 0 }}>
          数据源：<code>data/builtin-workflows/v1.0.0.json</code>（{catalog.handbook.name}{" "}
          {catalog.handbook.edition}）。本工作台展示内置流程的判定口径、证据路径、人签要求、H1–H17
          升级单、7 项工程能力与 8 项度量；运行态判定结果由门禁判定引擎写入事项目录的{" "}
          <code>gates/*.yaml</code> 与 <code>escalations/*.md</code>。
        </Typography.Paragraph>

        <Space size="small" wrap>
          <span className="mv-badge">流程 {totals.workflows}</span>
          <span className="mv-badge">门禁 {totals.gates}</span>
          <span className="mv-badge">检查项 {totals.checks}</span>
          <span className="mv-badge">自动判定 {totals.autoChecks}</span>
          <span className="mv-badge amber">人工签署 {totals.humanChecks}</span>
          <span className="mv-badge">否决 {totals.vetoes}（{totals.vetoItems} 项）</span>
          <span className="mv-badge">升级单 {totals.escalations}</span>
          <span className="mv-badge">能力 {totals.capabilities}</span>
          <span className="mv-badge">度量 {totals.metrics}</span>
        </Space>

        <section aria-label="失败动作">
          <Typography.Title level={5}>失败动作 R1 / R2 / R3</Typography.Title>
          <Table
            rowKey="code"
            size="small"
            pagination={false}
            dataSource={[...catalog.failure_actions]}
            columns={[
              { title: "代码", dataIndex: "code", key: "code" },
              { title: "名称", dataIndex: "name", key: "name" },
              { title: "说明", dataIndex: "description", key: "description" },
              {
                title: "消耗 attempt",
                key: "counts_attempt",
                render: (_v: unknown, row) => String(row.counts_attempt),
              },
              {
                title: "立即停手",
                key: "stops_downstream",
                render: (_v: unknown, row) => String(row.stops_downstream),
              },
            ]}
          />
        </section>

        <section aria-label="内置流程总览">
          <Typography.Title level={5}>内置流程总览</Typography.Title>
          <Table
            rowKey="workflow_key"
            size="small"
            pagination={false}
            dataSource={[...catalog.workflows]}
            columns={[
              {
                title: "流程",
                key: "name",
                render: (_v: unknown, row) => (
                  <div>
                    <Typography.Text strong>{row.name}</Typography.Text>
                    <div className="mv-mono">{row.workflow_key}</div>
                  </div>
                ),
              },
              { title: "默认等级", dataIndex: "default_level", key: "default_level" },
              {
                title: "门禁序列",
                key: "gates",
                render: (_v: unknown, row) => (
                  <Space size="small" wrap>
                    {row.gates.map((gateId) => {
                      const option = row.gate_options[gateId];
                      return (
                        <span key={`${row.workflow_key}-${gateId}`} className="mv-mono">
                          {gateId}
                          {option?.croppable ? (
                            <span className="mv-badge amber" style={{ marginLeft: 4 }}>
                              可裁剪
                            </span>
                          ) : null}
                          {option?.optional ? (
                            <span className="mv-badge amber" style={{ marginLeft: 4 }}>
                              可选
                            </span>
                          ) : null}
                        </span>
                      );
                    })}
                  </Space>
                ),
              },
              {
                title: "节点数",
                key: "nodes",
                render: (_v: unknown, row) => (
                  <span>{nodeTypeCounts(row.nodes).total}</span>
                ),
              },
            ]}
          />
        </section>

        <section aria-label="人签要求">
          <Typography.Title level={5}>人工签署（人签）</Typography.Title>
          <Typography.Paragraph type="secondary" style={{ marginBottom: 8 }}>
            唯一人签检查项缺签时只能转 <code>conditional</code>（24h 补件，禁止上线），不得伪造签名。
          </Typography.Paragraph>
          <Table
            rowKey="id"
            size="small"
            pagination={false}
            dataSource={[...humanChecks(catalog)]}
            columns={[
              { title: "检查项", dataIndex: "id", key: "id" },
              { title: "标题", dataIndex: "title", key: "title" },
              {
                title: "判定规则",
                key: "expression",
                render: (_v: unknown, row) => <span className="mv-mono">{row.expression}</span>,
              },
              {
                title: "证据/签名路径",
                dataIndex: "evidence",
                key: "evidence",
              },
              {
                title: "缺签失败动作",
                key: "failure_action",
                render: (_v: unknown, row) => failureActionLabel(catalog, row.failure_action),
              },
            ]}
          />
        </section>

        <section aria-label="门禁逐项判定口径">
          <Typography.Title level={5}>
            门禁逐项判定口径（{totals.gates} 道门禁 · {totals.checks} 个检查项）
          </Typography.Title>
          {catalogGates(catalog).map((gate) => {
            const gateChecks = checks(gate.gate_id);
            const gateVetoes = vetoesForGate(catalog, gate.gate_id);
            const flows = workflowsForGate(catalog, gate.gate_id)
              .map((workflow) => workflow.short_name)
              .join(" / ");
            return (
              <section
                key={gate.gate_id}
                aria-label={`门禁 ${gate.gate_id} ${gate.name}`}
                data-testid={`gate-section-${gate.gate_id}`}
                style={{ marginBottom: 16 }}
              >
                <Typography.Text strong>
                  门禁 {gate.gate_id} · {gate.name}
                </Typography.Text>
                <Space size="small" wrap style={{ marginLeft: 8 }}>
                  <span className="mv-badge">阶段 {gate.stage}</span>
                  <span className="mv-badge">检查项 {gate.check_count}</span>
                  {flows.length > 0 ? <span className="mv-badge">流程 {flows}</span> : null}
                  {gateVetoes.length > 0 ? (
                    <span className="mv-badge amber">一票否决 {gateVetoes.length} 组</span>
                  ) : null}
                </Space>
                <Table
                  rowKey="id"
                  size="small"
                  pagination={false}
                  dataSource={[...gateChecks]}
                  columns={[
                    { title: "检查项", dataIndex: "id", key: "id" },
                    { title: "标题", dataIndex: "title", key: "title" },
                    {
                      title: "判定方式",
                      key: "automation",
                      render: (_v: unknown, row) => (
                        <span
                          className={row.automation === "human" ? "mv-badge amber" : "mv-badge"}
                        >
                          {automationLabel(row.automation)}
                        </span>
                      ),
                    },
                    {
                      title: "判定规则（表达式）",
                      key: "expression",
                      render: (_v: unknown, row) => <span className="mv-mono">{row.expression}</span>,
                    },
                    { title: "证据路径", dataIndex: "evidence", key: "evidence" },
                    {
                      title: "失败动作",
                      key: "failure_action",
                      render: (_v: unknown, row) => failureActionLabel(catalog, row.failure_action),
                    },
                    {
                      title: "规则/否决",
                      key: "refs",
                      render: (_v: unknown, row) => {
                        const rule = ruleName(catalog, row.rule_ref);
                        return (
                          <span>
                            {rule === null ? null : <span className="mv-badge">{rule}</span>}
                            {row.veto_ref === null ? null : (
                              <span className="mv-badge amber" style={{ marginLeft: 4 }}>
                                {row.veto_ref}
                              </span>
                            )}
                            {rule === null && row.veto_ref === null ? "—" : null}
                          </span>
                        );
                      },
                    },
                    {
                      title: "返工步骤",
                      key: "rework_step",
                      render: (_v: unknown, row) => row.rework_step ?? "—",
                    },
                  ]}
                />
                {gateVetoes.length === 0 ? null : (
                  <div className="mv-tiny" style={{ marginTop: 4 }}>
                    {gateVetoes.map((veto) => (
                      <div key={veto.id} data-testid={`veto-${veto.id}`}>
                        <span className="mv-mono">{veto.id}</span>：
                        {veto.items.map((item) => `${item.key} ${item.text}`).join("；")}
                      </div>
                    ))}
                  </div>
                )}
              </section>
            );
          })}
        </section>

        <section aria-label="接管点 H1 至 H17">
          <Typography.Title level={5}>接管点 H1–H17 升级单（升级对象 · 时限 · 超时默认动作）</Typography.Title>
          <Table
            rowKey="id"
            size="small"
            pagination={false}
            dataSource={[...escalations]}
            columns={[
              { title: "编号", dataIndex: "id", key: "id" },
              { title: "标题", dataIndex: "title", key: "title" },
              { title: "触发条件", dataIndex: "trigger", key: "trigger" },
              { title: "升级对象", dataIndex: "target", key: "target" },
              {
                title: "时限（小时）",
                key: "deadline_hours",
                render: (_v: unknown, row) => <span>{row.deadline_hours}</span>,
              },
              {
                title: "超时默认动作",
                key: "timeout_default",
                render: (_v: unknown, row) => (
                  <span>
                    {row.timeout_default}
                    {row.timeout_default.includes("不得 done") ? (
                      <span className="mv-badge amber" style={{ marginLeft: 4 }}>
                        不得 done
                      </span>
                    ) : null}
                  </span>
                ),
              },
              {
                title: "升级即停手",
                key: "stops_downstream",
                render: (_v: unknown, row) => (row.stops_downstream ? "是" : "否"),
              },
            ]}
          />
        </section>

        <section aria-label="工程能力基线">
          <Typography.Title level={5}>工程能力基线（{totals.capabilities} 项）</Typography.Title>
          <Table
            rowKey="key"
            size="small"
            pagination={false}
            dataSource={[...catalog.capabilities]}
            columns={[
              { title: "能力", dataIndex: "key", key: "key" },
              { title: "名称", dataIndex: "name", key: "name" },
              { title: "证据链接", dataIndex: "evidence", key: "evidence" },
              {
                title: "缺失影响（if_missing）",
                key: "if_missing",
                render: (_v: unknown, row) =>
                  Object.entries(row.if_missing)
                    .map(([key, value]) => `${key}=${String(value)}`)
                    .join("；") || "—",
              },
            ]}
          />
        </section>

        <section aria-label="度量指标">
          <Typography.Title level={5}>度量指标（{totals.metrics} 项）</Typography.Title>
          <Table
            rowKey="id"
            size="small"
            pagination={false}
            dataSource={[...catalog.metrics]}
            columns={[
              { title: "编号", dataIndex: "id", key: "id" },
              { title: "名称", dataIndex: "name", key: "name" },
              { title: "公式", dataIndex: "formula", key: "formula" },
              { title: "目标", dataIndex: "target", key: "target" },
              { title: "数据源", dataIndex: "source", key: "source" },
            ]}
          />
        </section>
      </Space>
    </Card>
  );
}
