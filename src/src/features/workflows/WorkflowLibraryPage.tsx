import { useCallback, useEffect, useState } from "react";
import type { JSX } from "react";
import { Alert, Button, Card, Input, Select, Space, Table, Typography } from "@maestro/ui";

import {
  newIdempotencyKey,
  toAppError,
  type AppError,
  type AssetView,
  type IpcClient,
  type WorkflowEdgeInput,
  type WorkflowNodeInput,
} from "../../shared/api/ipc.js";

export interface WorkflowLibraryPageProps {
  readonly client: IpcClient;
}

interface CreateForm {
  readonly name: string;
  readonly description: string;
  readonly nodes: string;
  readonly edges: string;
}

const EMPTY_FORM: CreateForm = { name: "", description: "", nodes: "", edges: "" };

/** Parse `key:type,key:type` into workflow nodes (default type agent_task). */
export function parseNodesText(text: string): WorkflowNodeInput[] {
  return text
    .split(",")
    .map((entry) => entry.trim())
    .filter((entry) => entry.length > 0)
    .map((entry) => {
      const [rawKey, rawType] = entry.split(":");
      const nodeKey = (rawKey ?? "").trim();
      const nodeType = (rawType ?? "agent_task").trim() || "agent_task";
      return { nodeKey, title: nodeKey, nodeType };
    });
}

/** Parse `from>to,from>to` into workflow edges. */
export function parseEdgesText(text: string): WorkflowEdgeInput[] {
  return text
    .split(",")
    .map((entry) => entry.trim())
    .filter((entry) => entry.length > 0)
    .map((entry) => {
      const [from, to] = entry.split(">");
      return {
        fromNodeKey: (from ?? "").trim(),
        toNodeKey: (to ?? "").trim(),
      };
    });
}

/**
 * M2 D3 workflow template page.
 *
 * Every row comes from a real `workflow.list`; creating calls the real
 * `workflow.create` (persists `workflow_nodes` / `workflow_edges`), 校验 calls
 * read-only `workflow.validate`, and 发布 calls `workflow.publish`.
 */
export function WorkflowLibraryPage({ client }: WorkflowLibraryPageProps): JSX.Element {
  const [workflows, setWorkflows] = useState<readonly AssetView[]>([]);
  const [roles, setRoles] = useState<readonly AssetView[]>([]);
  const [form, setForm] = useState<CreateForm>(EMPTY_FORM);
  const [busy, setBusy] = useState(false);
  const [outcome, setOutcome] = useState<string | null>(null);
  const [error, setError] = useState<AppError | null>(null);
  // F3: draft workflow node role assignment (frozen on publish).
  const [nodeWorkflowId, setNodeWorkflowId] = useState<string | null>(null);
  const [nodeKey, setNodeKey] = useState("");
  const [nodeRoleVersionId, setNodeRoleVersionId] = useState<string | undefined>(undefined);
  const [nodeBusy, setNodeBusy] = useState(false);

  const refresh = useCallback(async () => {
    try {
      const [page, rolePage] = await Promise.all([
        client.listWorkflows({ pageSize: 50 }),
        client.listRoles({ pageSize: 50 }),
      ]);
      setWorkflows(page.items);
      setRoles(rolePage.items.filter((role) => role.status === "published"));
    } catch (reason: unknown) {
      setError(toAppError(reason, "cid-workflow-refresh"));
    }
  }, [client]);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  const handleCreate = async () => {
    if (form.name.trim().length === 0) {
      setOutcome(null);
      setError({
        code: "IPC_INVALID_ARGUMENT",
        message: "name is required",
        retryable: false,
        correlation_id: "cid-workflow-form",
      });
      return;
    }
    setBusy(true);
    setError(null);
    setOutcome(null);
    try {
      const nodes = parseNodesText(form.nodes);
      const edges = parseEdgesText(form.edges);
      const created = await client.createWorkflow({
        name: form.name.trim(),
        ...(form.description.trim().length > 0 ? { description: form.description.trim() } : {}),
        nodes,
        edges,
        idempotencyKey: newIdempotencyKey(),
      });
      setOutcome(
        `state=WORKFLOW_CREATED asset_id=${created.asset_id} version_id=${created.version_id} status=${created.status}`,
      );
      setForm(EMPTY_FORM);
      await refresh();
    } catch (reason: unknown) {
      setError(toAppError(reason, "cid-workflow-create"));
    } finally {
      setBusy(false);
    }
  };

  const handleValidate = async (workflow: AssetView) => {
    setBusy(true);
    setError(null);
    setOutcome(null);
    try {
      const result = await client.validateWorkflow(workflow.asset_id);
      setOutcome(
        `state=WORKFLOW_VALID valid=${String(result.valid)} errors=${result.errors.length} warnings=${result.warnings.length}`,
      );
    } catch (reason: unknown) {
      setError(toAppError(reason, "cid-workflow-validate"));
    } finally {
      setBusy(false);
    }
  };

  const handlePublish = async (workflow: AssetView) => {
    setBusy(true);
    setError(null);
    setOutcome(null);
    try {
      const published = await client.publishWorkflow({
        assetId: workflow.asset_id,
        draftVersionId: workflow.version_id,
        idempotencyKey: newIdempotencyKey(),
      });
      setOutcome(
        `state=WORKFLOW_PUBLISHED asset_id=${published.asset_id} version_id=${published.version_id} status=${published.status}`,
      );
      await refresh();
    } catch (reason: unknown) {
      setError(toAppError(reason, "cid-workflow-publish"));
    } finally {
      setBusy(false);
    }
  };

  // F3: set required_role_version_id on a draft workflow node before publish.
  const handleSetNodeRole = async () => {
    if (nodeWorkflowId === null || nodeKey.trim().length === 0) {
      setOutcome(null);
      setError({
        code: "IPC_INVALID_ARGUMENT",
        message: "选择草稿工作流并填写节点 key",
        retryable: false,
        correlation_id: "cid-workflow-node-form",
      });
      return;
    }
    setNodeBusy(true);
    setError(null);
    setOutcome(null);
    try {
      const result = await client.setWorkflowNodeRole({
        workflowVersionId: nodeWorkflowId,
        nodeKey: nodeKey.trim(),
        requiredRoleVersionId: nodeRoleVersionId ?? "",
        idempotencyKey: newIdempotencyKey(),
      });
      setOutcome(
        `state=NODE_ROLE_SET workflow_version_id=${result.workflow_version_id} node_key=${result.node_key} required_role_version_id=${result.required_role_version_id || "（已清空）"}`,
      );
    } catch (reason: unknown) {
      setError(toAppError(reason, "cid-workflow-node-role"));
    } finally {
      setNodeBusy(false);
    }
  };

  const draftWorkflows = workflows.filter((workflow) => workflow.status === "draft");

  const columns = [
    { title: "工作流 ID", dataIndex: "asset_id", key: "asset_id" },
    { title: "版本 ID", dataIndex: "version_id", key: "version_id" },
    { title: "状态", dataIndex: "status", key: "status" },
    {
      title: "操作",
      key: "actions",
      render: (_value: unknown, workflow: AssetView) => (
        <Space>
          <Button size="small" disabled={busy} onClick={() => void handleValidate(workflow)}>
            校验
          </Button>
          <Button
            size="small"
            disabled={busy || workflow.status !== "draft"}
            onClick={() => void handlePublish(workflow)}
          >
            发布
          </Button>
        </Space>
      ),
    },
  ];

  return (
    <section aria-label="工作流库" className="maestro-page">
      <Typography.Title level={4}>工作流库</Typography.Title>
      <Typography.Paragraph type="secondary">
        M2 D3 · 工作流草稿来自真实 <code>workflow.create</code>（节点/边落真实{" "}
        <code>workflow_nodes</code>/<code>workflow_edges</code> 行），校验来自{" "}
        <code>workflow.validate</code>，发布来自 <code>workflow.publish</code>。
      </Typography.Paragraph>

      {error === null ? null : (
        <Alert
          type="error"
          showIcon
          title={`${error.code}: ${error.message}`}
          description={`correlation_id=${error.correlation_id}`}
          style={{ marginBottom: 16 }}
        />
      )}
      {outcome === null ? null : (
        <Alert type="success" showIcon title={outcome} style={{ marginBottom: 16 }} />
      )}

      <Card className="mv-card" title="新建工作流草稿" style={{ marginBottom: 16 }}>
        <Space direction="vertical" style={{ width: "100%" }}>
          <Input
            aria-label="工作流名称"
            placeholder="名称（name）"
            value={form.name}
            onChange={(event) => setForm({ ...form, name: event.target.value })}
          />
          <Input
            aria-label="工作流描述"
            placeholder="描述（description，可选）"
            value={form.description}
            onChange={(event) => setForm({ ...form, description: event.target.value })}
          />
          <Input
            aria-label="工作流节点"
            placeholder="节点 key:type 逗号分隔，如 plan:agent_task,review:human_task"
            value={form.nodes}
            onChange={(event) => setForm({ ...form, nodes: event.target.value })}
          />
          <Input
            aria-label="工作流边"
            placeholder="边 from>to 逗号分隔，如 plan>review"
            value={form.edges}
            onChange={(event) => setForm({ ...form, edges: event.target.value })}
          />
          <Button type="primary" disabled={busy} onClick={() => void handleCreate()}>
            新建工作流
          </Button>
        </Space>
      </Card>

      <Card className="mv-card" title="节点岗位版本（仅草稿可设置）" style={{ marginBottom: 16 }}>
        <Space direction="vertical" style={{ width: "100%" }}>
          <Typography.Paragraph type="secondary" style={{ marginBottom: 0 }}>
            在发布前为草稿工作流节点绑定已发布的岗位版本；发布后版本不可变，绑定结果写入需求修订的工作流快照。
          </Typography.Paragraph>
          <Select<string>
            aria-label="设置岗位的工作流草稿"
            placeholder="选择草稿工作流版本"
            value={nodeWorkflowId}
            onChange={setNodeWorkflowId}
            style={{ width: "100%", maxWidth: 520 }}
            options={draftWorkflows.map((workflow) => ({
              value: workflow.version_id,
              label: `${workflow.name ?? workflow.asset_id}（${workflow.version_id}）`,
            }))}
          />
          <Input
            aria-label="节点 key"
            placeholder="节点 key，如 plan"
            value={nodeKey}
            onChange={(event) => setNodeKey(event.target.value)}
            style={{ maxWidth: 520 }}
          />
          <Select<string>
            aria-label="节点所需岗位版本"
            placeholder="选择已发布的岗位版本（留空表示清空）"
            allowClear
            value={nodeRoleVersionId ?? null}
            onChange={(value) => setNodeRoleVersionId(value ?? undefined)}
            style={{ width: "100%", maxWidth: 520 }}
            options={roles.map((role) => ({
              value: role.version_id,
              label: `${role.name ?? role.asset_id}（${role.version_id}）`,
            }))}
          />
          <Button type="primary" disabled={nodeBusy} onClick={() => void handleSetNodeRole()}>
            设置节点岗位
          </Button>
        </Space>
      </Card>

      <Card className="mv-card" title={`工作流列表（${workflows.length}）`}>
        <Table
          rowKey="asset_id"
          dataSource={workflows}
          columns={columns}
          pagination={false}
          locale={{ emptyText: "暂无工作流，先新建一个草稿" }}
        />
      </Card>
    </section>
  );
}
