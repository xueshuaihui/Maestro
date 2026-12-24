import { useCallback, useEffect, useMemo, useState } from "react";
import type { JSX } from "react";
import { Button, Card, Input, Space, Tabs, Typography } from "@maestro/ui";

import {
  newIdempotencyKey,
  toAppError,
  type AppError,
  type AssetView,
  type BuiltinJobView,
  type BuiltinWorkflowView,
  type IpcClient,
  type WorkflowEdgeInput,
  type WorkflowNodeInput,
} from "../../shared/api/ipc.js";
import {
  draftWorkflowOptions,
  isBuiltinAsset,
  isConflictError,
  isDaemonDisconnected,
  isPermissionDenied,
  type WorkflowTabKey,
} from "./workflow-library-model.js";
import { WorkflowCanvasPanel, type WorkflowCanvasSource } from "./workflow-canvas-panel.js";
import {
  BuiltinWorkflowsPanel,
  GateWorkbenchPanel,
  NodeRoleBindingPanel,
  OfflineNotice,
  WorkflowConflictAlert,
  WorkflowErrorAlert,
  WorkflowListPanel,
  WorkflowOutcomeAlert,
  WorkflowRefreshingNotice,
} from "./workflow-library-panels.js";

export interface WorkflowLibraryPageProps {
  readonly client: IpcClient;
  /** Test hook: initial tab (`p06` | `p07` | `p11`). */
  readonly initialTab?: WorkflowTabKey;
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
 * S4-I workflow library page (P06 / P07 / P11):
 *
 * - P06 工作流库: built-in templates from `builtinWorkflow.list` (read-only
 *   badge, read-only detail, adopt via `builtinWorkflow.adopt`) plus the user
 *   workflow list from `workflow.list` (validate/publish/create) and detail from
 *   `workflow.get`.
 * - P07 节点与岗位: draft workflow nodes with the backend role projection
 *   (`role_state` / `role_block_reason`), bind/rebind via
 *   `workflow.setNodeRole`, read-only three-section built-in job template.
 * - P11 门禁与接管工作台: read-only handbook baseline (gates, 76 checks,
 *   evidence paths, human signature, H1–H17, capabilities, metrics).
 */
export function WorkflowLibraryPage({
  client,
  initialTab = "p06",
}: WorkflowLibraryPageProps): JSX.Element {
  const [tab, setTab] = useState<WorkflowTabKey>(initialTab);
  const [canvasSource, setCanvasSource] = useState<WorkflowCanvasSource>("builtin");

  // P06 built-in templates
  const [builtinWorkflows, setBuiltinWorkflows] = useState<readonly BuiltinWorkflowView[]>([]);
  const [builtinLoading, setBuiltinLoading] = useState(true);
  const [builtinError, setBuiltinError] = useState<AppError | null>(null);
  const [selectedBuiltinKey, setSelectedBuiltinKey] = useState<string | null>(null);
  const [adoptName, setAdoptName] = useState("");
  const [adoptingKey, setAdoptingKey] = useState<string | null>(null);
  const [permissionRequested, setPermissionRequested] = useState(false);

  // Shared user workflows / roles / jobs
  const [workflows, setWorkflows] = useState<readonly AssetView[]>([]);
  const [listLoading, setListLoading] = useState(true);
  const [roles, setRoles] = useState<readonly AssetView[]>([]);
  const [jobs, setJobs] = useState<readonly BuiltinJobView[]>([]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<AppError | null>(null);
  const [conflictError, setConflictError] = useState<AppError | null>(null);
  const [outcome, setOutcome] = useState<string | null>(null);
  const [refreshing, setRefreshing] = useState(false);

  // Create draft form
  const [form, setForm] = useState<CreateForm>(EMPTY_FORM);

  // P06 user workflow detail
  const [userDetailId, setUserDetailId] = useState<string | null>(null);
  const [userDetail, setUserDetail] = useState<AssetView | null>(null);
  const [userDetailLoading, setUserDetailLoading] = useState(false);
  const [userDetailError, setUserDetailError] = useState<AppError | null>(null);

  // P07 node role binding
  const [selectedDraftId, setSelectedDraftId] = useState<string | null>(null);
  const [draftDetail, setDraftDetail] = useState<AssetView | null>(null);
  const [draftDetailLoading, setDraftDetailLoading] = useState(false);
  const [draftDetailError, setDraftDetailError] = useState<AppError | null>(null);
  const [selectedNodeKey, setSelectedNodeKey] = useState<string | null>(null);
  const [bindRoleVersionId, setBindRoleVersionId] = useState("");
  const [bindBusy, setBindBusy] = useState(false);
  const [bindOutcome, setBindOutcome] = useState<string | null>(null);
  const [bindError, setBindError] = useState<AppError | null>(null);

  const offline =
    isDaemonDisconnected(error) ||
    isDaemonDisconnected(builtinError) ||
    isDaemonDisconnected(userDetailError) ||
    isDaemonDisconnected(draftDetailError);

  const loadBuiltins = useCallback(async () => {
    setBuiltinLoading(true);
    try {
      const list = await client.listBuiltinWorkflows();
      setBuiltinWorkflows(list.items);
      setBuiltinError(null);
      setSelectedBuiltinKey((current) => current ?? list.items[0]?.builtin_key ?? null);
    } catch (reason: unknown) {
      setBuiltinError(toAppError(reason, "cid-workflow-builtin-list"));
    } finally {
      setBuiltinLoading(false);
    }
  }, [client]);

  const refresh = useCallback(async () => {
    setListLoading(true);
    try {
      const [page, rolePage, jobList] = await Promise.all([
        client.listWorkflows({ pageSize: 50 }),
        client.listRoles({ pageSize: 50 }),
        client.listBuiltinJobs(),
      ]);
      // P06 user list shows user-owned workflows only; the 4 built-ins are
      // rendered by the read-only built-in panel above (no duplicate rows with
      // clickable publish/validate actions).
      setWorkflows(page.items.filter((item) => !isBuiltinAsset(item)));
      setRoles(rolePage.items.filter((role) => role.status === "published"));
      setJobs(jobList.items);
      setError(null);
    } catch (reason: unknown) {
      setError(toAppError(reason, "cid-workflow-refresh"));
    } finally {
      setListLoading(false);
    }
  }, [client]);

  useEffect(() => {
    void loadBuiltins();
    void refresh();
  }, [loadBuiltins, refresh]);

  const recordActionError = useCallback((reason: unknown, cid: string) => {
    const appError = toAppError(reason, cid);
    if (isConflictError(appError)) {
      setConflictError(appError);
    } else {
      setError(appError);
    }
  }, []);

  const loadUserDetail = useCallback(
    async (workflowId: string) => {
      setUserDetailLoading(true);
      try {
        const asset = await client.getWorkflow(workflowId);
        setUserDetail(asset);
        setUserDetailError(null);
      } catch (reason: unknown) {
        setUserDetailError(toAppError(reason, "cid-workflow-detail"));
      } finally {
        setUserDetailLoading(false);
      }
    },
    [client],
  );

  const loadDraftDetail = useCallback(
    async (workflowId: string) => {
      setDraftDetailLoading(true);
      try {
        const asset = await client.getWorkflow(workflowId);
        setDraftDetail(asset);
        setDraftDetailError(null);
      } catch (reason: unknown) {
        setDraftDetailError(toAppError(reason, "cid-workflow-draft-detail"));
      } finally {
        setDraftDetailLoading(false);
      }
    },
    [client],
  );

  const reconnect = useCallback(async () => {
    await Promise.all([loadBuiltins(), refresh()]);
    if (selectedDraftId !== null) void loadDraftDetail(selectedDraftId);
    if (userDetailId !== null) void loadUserDetail(userDetailId);
  }, [
    loadBuiltins,
    refresh,
    loadDraftDetail,
    loadUserDetail,
    selectedDraftId,
    userDetailId,
  ]);

  // TC-139.S04: while disconnected keep polling so the page recovers on its own
  // as soon as the daemon is reachable again; never re-submits a write.
  useEffect(() => {
    if (!offline) return undefined;
    const timer = setInterval(() => {
      void reconnect();
    }, 3000);
    return () => {
      clearInterval(timer);
    };
  }, [offline, reconnect]);

  const handleRefresh = useCallback(async () => {
    setRefreshing(true);
    try {
      await reconnect();
    } finally {
      setRefreshing(false);
    }
  }, [reconnect]);

  useEffect(() => {
    if (userDetailId !== null) void loadUserDetail(userDetailId);
  }, [userDetailId, loadUserDetail]);

  useEffect(() => {
    if (selectedDraftId !== null) void loadDraftDetail(selectedDraftId);
  }, [selectedDraftId, loadDraftDetail]);

  const drafts = useMemo(() => draftWorkflowOptions(workflows), [workflows]);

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
    setConflictError(null);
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
      recordActionError(reason, "cid-workflow-create");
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
      if (userDetailId === workflow.asset_id) void loadUserDetail(workflow.asset_id);
    } catch (reason: unknown) {
      recordActionError(reason, "cid-workflow-publish");
    } finally {
      setBusy(false);
    }
  };

  const handleAdopt = async (workflow: BuiltinWorkflowView) => {
    if (adoptName.trim().length === 0) {
      setOutcome(null);
      setError({
        code: "IPC_INVALID_ARGUMENT",
        message: "采纳名称不能为空",
        retryable: false,
        correlation_id: "cid-workflow-adopt-form",
      });
      return;
    }
    setAdoptingKey(workflow.builtin_key);
    setError(null);
    setConflictError(null);
    setOutcome(null);
    try {
      const adopted = await client.adoptBuiltinWorkflow({
        builtinKey: workflow.builtin_key,
        name: adoptName.trim(),
        idempotencyKey: newIdempotencyKey(),
      });
      setOutcome(
        `state=WORKFLOW_ADOPTED builtin_key=${adopted.builtin_key} workflow_id=${adopted.workflow_id} version_id=${adopted.workflow_version_id} name=${adopted.name} status=${adopted.status}`,
      );
      await refresh();
    } catch (reason: unknown) {
      recordActionError(reason, "cid-workflow-adopt");
    } finally {
      setAdoptingKey(null);
    }
  };

  const handleBind = async () => {
    if (selectedDraftId === null || selectedNodeKey === null) {
      setBindError({
        code: "IPC_INVALID_ARGUMENT",
        message: "选择草稿工作流与节点后再绑定岗位版本",
        retryable: false,
        correlation_id: "cid-workflow-node-form",
      });
      return;
    }
    setBindBusy(true);
    setBindError(null);
    setConflictError(null);
    setBindOutcome(null);
    try {
      const result = await client.setWorkflowNodeRole({
        workflowVersionId: draftDetail?.version_id ?? selectedDraftId,
        nodeKey: selectedNodeKey,
        requiredRoleVersionId: bindRoleVersionId,
        idempotencyKey: newIdempotencyKey(),
      });
      setBindOutcome(
        `state=NODE_ROLE_SET workflow_version_id=${result.workflow_version_id} node_key=${result.node_key} required_role_version_id=${result.required_role_version_id || "（已清空）"}`,
      );
      await refresh();
      await loadDraftDetail(selectedDraftId);
    } catch (reason: unknown) {
      const appError = toAppError(reason, "cid-workflow-node-role");
      if (isConflictError(appError)) {
        setConflictError(appError);
      } else {
        setBindError(appError);
      }
    } finally {
      setBindBusy(false);
    }
  };

  const openCanvasForBuiltin = useCallback((builtinKey: string) => {
    setSelectedBuiltinKey(builtinKey);
    setCanvasSource("builtin");
    setSelectedNodeKey(null);
    setTab("p12");
  }, []);

  const openBindingForCanvasNode = useCallback(
    (nodeKey: string) => {
      setCanvasSource("draft");
      setSelectedNodeKey(nodeKey);
      const node = draftDetail?.nodes?.find((entry) => entry.node_key === nodeKey);
      setBindRoleVersionId(node?.required_role_version_id ?? "");
      setBindOutcome(null);
      setTab("p07");
    },
    [draftDetail],
  );

  const p06 = (
    <>
      <BuiltinWorkflowsPanel
        workflows={builtinWorkflows}
        loading={builtinLoading}
        error={builtinError}
        permissionDenied={isPermissionDenied(builtinError)}
        permissionRequested={permissionRequested}
        onRequestPermission={() => setPermissionRequested(true)}
        offline={offline}
        selectedKey={selectedBuiltinKey}
        onSelect={setSelectedBuiltinKey}
        adoptName={adoptName}
        onAdoptNameChange={setAdoptName}
        adoptingKey={adoptingKey}
        busy={busy || offline}
        jobs={jobs}
        onAdopt={(workflow) => void handleAdopt(workflow)}
        onRetry={() => void loadBuiltins()}
        onOpenCanvas={openCanvasForBuiltin}
      />

      <WorkflowListPanel
        workflows={workflows}
        busy={busy}
        offline={offline}
        loading={listLoading}
        onRetry={() => void handleRefresh()}
        onValidate={(workflow) => void handleValidate(workflow)}
        onPublish={(workflow) => void handlePublish(workflow)}
        onViewDetail={(workflow) => setUserDetailId(workflow.asset_id)}
        detail={userDetail}
        detailLoading={userDetailLoading}
        detailError={userDetailError}
        onRetryDetail={() => {
          if (userDetailId !== null) void loadUserDetail(userDetailId);
        }}
      />

      <Card className="mv-card" title="新建工作流草稿" style={{ marginBottom: 16 }}>
        <Space orientation="vertical" style={{ width: "100%" }}>
          <Input
            aria-label="工作流名称"
            placeholder="名称（name）"
            value={form.name}
            disabled={offline}
            onChange={(event) => setForm({ ...form, name: event.target.value })}
          />
          <Input
            aria-label="工作流描述"
            placeholder="描述（description，可选）"
            value={form.description}
            disabled={offline}
            onChange={(event) => setForm({ ...form, description: event.target.value })}
          />
          <Input
            aria-label="工作流节点"
            placeholder="节点 key:type 逗号分隔，如 plan:agent_task,review:human_task"
            value={form.nodes}
            disabled={offline}
            onChange={(event) => setForm({ ...form, nodes: event.target.value })}
          />
          <Input
            aria-label="工作流边"
            placeholder="边 from>to 逗号分隔，如 plan>review"
            value={form.edges}
            disabled={offline}
            onChange={(event) => setForm({ ...form, edges: event.target.value })}
          />
          <Button type="primary" disabled={busy || offline} onClick={() => void handleCreate()}>
            新建工作流
          </Button>
        </Space>
      </Card>
    </>
  );

  const p07 = (
    <>
      <div style={{ marginBottom: 8 }}>
        <Button
          size="small"
          aria-label="在流程画布查看当前草稿"
          disabled={selectedDraftId === null}
          onClick={() => {
            setCanvasSource("draft");
            setTab("p12");
          }}
        >
          在流程画布查看当前草稿
        </Button>
      </div>
      <NodeRoleBindingPanel
      jobs={jobs}
      roles={roles}
      drafts={drafts}
      selectedWorkflowId={selectedDraftId}
      onSelectWorkflow={(workflowId) => {
        setSelectedDraftId(workflowId);
        setSelectedNodeKey(null);
        setBindRoleVersionId("");
        setDraftDetail(null);
        setBindOutcome(null);
        setBindError(null);
      }}
      detail={draftDetail}
      detailLoading={draftDetailLoading}
      detailError={draftDetailError}
      selectedNodeKey={selectedNodeKey}
      onSelectNode={(nodeKey) => {
        setSelectedNodeKey(nodeKey);
        const node = draftDetail?.nodes?.find((entry) => entry.node_key === nodeKey);
        setBindRoleVersionId(node?.required_role_version_id ?? "");
        setBindOutcome(null);
      }}
      bindRoleVersionId={bindRoleVersionId}
      onBindRoleVersionChange={setBindRoleVersionId}
      onBind={() => void handleBind()}
      busy={bindBusy || offline}
      offline={offline}
      outcome={bindOutcome}
      error={bindError}
      onRetryDetail={() => {
        if (selectedDraftId !== null) void loadDraftDetail(selectedDraftId);
      }}
      />
    </>
  );

  const p12 = (
    <WorkflowCanvasPanel
      source={canvasSource}
      onSourceChange={setCanvasSource}
      builtinWorkflows={builtinWorkflows}
      selectedBuiltinKey={selectedBuiltinKey}
      onSelectBuiltinKey={(key) => {
        setSelectedBuiltinKey(key);
        setSelectedNodeKey(null);
      }}
      drafts={drafts}
      selectedDraftId={selectedDraftId}
      onSelectDraft={(id) => {
        setSelectedDraftId(id);
        setSelectedNodeKey(null);
        setBindRoleVersionId("");
        setDraftDetail(null);
        setBindOutcome(null);
        setBindError(null);
      }}
      draftDetail={draftDetail}
      draftDetailLoading={draftDetailLoading}
      draftDetailError={draftDetailError}
      onRetryDetail={() => {
        if (selectedDraftId !== null) void loadDraftDetail(selectedDraftId);
      }}
      jobs={jobs}
      selectedNodeKey={selectedNodeKey}
      onSelectNode={setSelectedNodeKey}
      onOpenBinding={openBindingForCanvasNode}
      offline={offline}
    />
  );

  return (
    <section aria-label="工作流库" className="maestro-page">
      <Typography.Title level={4}>工作流库</Typography.Title>
      <Typography.Paragraph type="secondary">
        S4-I · 内置流程（只读模板 + 采纳）、用户工作流草稿、节点岗位版本绑定、门禁与接管工作台、流程交互画布（P12）。
      </Typography.Paragraph>

      <Space size="small" style={{ marginBottom: 12 }} wrap>
        <Button onClick={() => void handleRefresh()} disabled={refreshing} aria-label="刷新工作流库">
          {refreshing ? "刷新中…" : "↻ 刷新工作流库"}
        </Button>
      </Space>
      <OfflineNotice
        offline={offline}
        hasCache={workflows.length > 0 || builtinWorkflows.length > 0}
        onReconnect={() => void reconnect()}
      />
      <WorkflowRefreshingNotice
        refreshing={refreshing}
        hasData={workflows.length > 0 || builtinWorkflows.length > 0}
      />
      <WorkflowConflictAlert error={conflictError} />
      <WorkflowErrorAlert error={error} />
      <WorkflowOutcomeAlert text={outcome} />

      <Tabs
        activeKey={tab}
        onChange={(key) => setTab(key as WorkflowTabKey)}
        items={[
          { key: "p06", label: "工作流库（P06）", children: p06 },
          { key: "p07", label: "节点与岗位（P07）", children: p07 },
          { key: "p11", label: "门禁与接管工作台（P11）", children: <GateWorkbenchPanel /> },
          { key: "p12", label: "流程画布（P12）", children: p12 },
        ]}
      />
    </section>
  );
}
