import { useCallback, useEffect, useState } from "react";
import type { JSX } from "react";
import {
  Alert,
  Button,
  Card,
  Input,
  Select,
  Space,
  Table,
  Typography,
} from "@maestro/ui";

import {
  latestAssistantOutput,
  newIdempotencyKey,
  toAppError,
  type AppError,
  type CliInstallationView,
  type ExecutionLogRecordView,
  type IpcClient,
  type RecoveredOutput,
  type WorkflowRunView,
  type WorkItemPriority,
  type WorkItemView,
  WORK_ITEM_PRIORITIES,
} from "../../shared/api/ipc.js";

export interface WorkItemsPageProps {
  readonly client: IpcClient;
}

interface CreateForm {
  readonly title: string;
  readonly description: string;
  readonly priority: WorkItemPriority;
}

const EMPTY_FORM: CreateForm = { title: "", description: "", priority: "normal" };

/**
 * M0 D5 + D6 workbench page.
 *
 * D5: every list value comes from a real `workItem.list`; every created row
 * comes from a real `workItem.create`.
 * D6: pick one requirement + one discovered CLI, type a real prompt, and send
 * it once over ACP via `execution.dispatchPrompt`. Session records come from
 * `workflowRun.list`; the invocation log comes from `executionLog.list` using
 * the deterministic `stream_id = "workflow-run:" + workflow_run_id`.
 *
 * No final demo prompt is hardcoded here: the operator types it at demo time.
 */
export function WorkItemsPage({ client }: WorkItemsPageProps): JSX.Element {
  const [form, setForm] = useState<CreateForm>(EMPTY_FORM);
  const [items, setItems] = useState<readonly WorkItemView[]>([]);
  const [clis, setClis] = useState<readonly CliInstallationView[]>([]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<AppError | null>(null);
  const [outcome, setOutcome] = useState("");

  const [selectedItemId, setSelectedItemId] = useState<string | null>(null);
  const [selectedCliId, setSelectedCliId] = useState<string | null>(null);
  const [prompt, setPrompt] = useState("");
  const [dispatchBusy, setDispatchBusy] = useState(false);
  const [createKey, setCreateKey] = useState<string | null>(null);
  const [dispatchKey, setDispatchKey] = useState<string | null>(null);
  const [runs, setRuns] = useState<readonly WorkflowRunView[]>([]);
  const [logs, setLogs] = useState<readonly ExecutionLogRecordView[]>([]);
  const [selectedRunId, setSelectedRunId] = useState<string | null>(null);
  const [recovered, setRecovered] = useState<RecoveredOutput | null>(null);

  const refresh = useCallback(async () => {
    try {
      const [page, cliPage] = await Promise.all([
        client.listWorkItems(),
        client.listCli(),
      ]);
      setItems(page.items);
      setClis(cliPage.items);
      setError(null);
    } catch (reason: unknown) {
      setError(toAppError(reason, "cid-d5-list-error"));
    }
  }, [client]);

  const refreshRuns = useCallback(
    async (workItemId?: string) => {
      try {
        const page = await client.listWorkflowRuns(
          workItemId ? { workItemId, pageSize: 50 } : { pageSize: 50 },
        );
        setRuns(page.items);
      } catch (reason: unknown) {
        setError(toAppError(reason, "cid-d6-runs-error"));
      }
    },
    [client],
  );

  // M0 D7: recovering one run's persisted output from its execution stream.
  // The stream id is the same deterministic key the daemon writes at dispatch.
  const loadRunResult = useCallback(
    async (run: WorkflowRunView) => {
      setSelectedRunId(run.workflow_run_id);
      try {
        const page = await client.listExecutionLog({
          streamId: `workflow-run:${run.workflow_run_id}`,
          limit: 50,
        });
        setLogs(page.items);
        setRecovered(latestAssistantOutput(page.items));
        setError(null);
      } catch (reason: unknown) {
        setError(toAppError(reason, "cid-d7-recover-error"));
      }
    },
    [client],
  );

  useEffect(() => {
    void refresh();
    void refreshRuns();
  }, [refresh, refreshRuns]);

  const handleCreate = useCallback(async () => {
    if (form.title.trim().length === 0) {
      setOutcome("state=FAILED message=title is required");
      return;
    }
    setBusy(true);
    try {
      const key = createKey ?? newIdempotencyKey();
      setCreateKey(key);
      const created = await client.createWorkItem({
        projectId: "project-m0",
        title: form.title.trim(),
        description: form.description,
        priority: form.priority,
        idempotencyKey: key,
      });
      setOutcome(
        `state=CREATED work_item_id=${created.work_item_id} status=${created.status} version=${created.version ?? "—"}`,
      );
      setForm(EMPTY_FORM);
      setCreateKey(null);
      setError(null);
      await refresh();
    } catch (reason: unknown) {
      const appError = toAppError(reason, "cid-d5-create-error");
      setError(appError);
      setOutcome(`state=FAILED error_code=${appError.code} message=${appError.message}`);
    } finally {
      setBusy(false);
    }
  }, [client, createKey, form, refresh]);

  const handleDispatch = useCallback(async () => {
    if (!selectedItemId || !selectedCliId) {
      setOutcome("state=FAILED message=select a work item and a CLI first");
      return;
    }
    if (prompt.trim().length === 0) {
      setOutcome("state=FAILED message=prompt is required");
      return;
    }
    const cli = clis.find((entry) => entry.installation_id === selectedCliId);
    if (!cli) {
      setOutcome("state=FAILED message=selected CLI is not in the discovered list");
      return;
    }
    setDispatchBusy(true);
    try {
      const key = dispatchKey ?? newIdempotencyKey();
      setDispatchKey(key);
      const run = await client.dispatchPrompt({
        workItemId: selectedItemId,
        cliId: cli.installation_id,
        cliPath: cli.executable_path,
        prompt,
        idempotencyKey: key,
      });
      setOutcome(
        `state=DISPATCHED workflow_run_id=${run.workflow_run_id} state=${run.state} run_no=${run.run_no}`,
      );
      setDispatchKey(null);
      setError(null);
      await refreshRuns(selectedItemId);
      const logPage = await client.listExecutionLog({
        streamId: `workflow-run:${run.workflow_run_id}`,
        limit: 50,
      });
      setLogs(logPage.items);
      setSelectedRunId(run.workflow_run_id);
      setRecovered(latestAssistantOutput(logPage.items));
    } catch (reason: unknown) {
      const appError = toAppError(reason, "cid-d6-dispatch-error");
      setError(appError);
      setDispatchKey(null);
      setOutcome(`state=FAILED error_code=${appError.code} message=${appError.message}`);
    } finally {
      setDispatchBusy(false);
    }
  }, [client, clis, dispatchKey, prompt, refreshRuns, selectedCliId, selectedItemId]);

  const runColumns = [
    { title: "会话（Run ID）", dataIndex: "workflow_run_id", key: "workflow_run_id" },
    { title: "需求 ID", dataIndex: "work_item_id", key: "work_item_id" },
    { title: "状态", dataIndex: "state", key: "state" },
    { title: "轮次", dataIndex: "run_no", key: "run_no" },
  ];

  const logColumns = [
    { title: "序", dataIndex: "seq", key: "seq" },
    { title: "事件", dataIndex: "event_type", key: "event_type" },
    { title: "摘要", dataIndex: "summary", key: "summary" },
    { title: "content_hash", dataIndex: "content_hash", key: "content_hash" },
  ];

  return (
    <section aria-label="需求工作台">
      <Typography.Title level={4}>需求工作台</Typography.Title>
      <Typography.Paragraph type="secondary">
        M0 D5 · 表单创建 Work Item，落库后列表可见，刷新后仍在。 M0 D6 · 选需求 +
        选 CLI + 输入真实 prompt，经 ACP 发起一次分发；会话记录与调用日志可查。
      </Typography.Paragraph>

      <Card title="新建需求" style={{ marginBottom: 16 }}>
        <Space direction="vertical" style={{ width: "100%" }} size="middle">
          <Input
            aria-label="需求标题"
            placeholder="需求标题"
            value={form.title}
            onChange={(event) => setForm({ ...form, title: event.target.value })}
          />
          <Input.TextArea
            aria-label="需求描述"
            placeholder="需求描述"
            value={form.description}
            onChange={(event) => setForm({ ...form, description: event.target.value })}
            rows={3}
          />
          <Select<WorkItemPriority>
            aria-label="优先级"
            value={form.priority}
            onChange={(value) => setForm({ ...form, priority: value })}
            style={{ width: 160 }}
            options={WORK_ITEM_PRIORITIES.map((priority) => ({ value: priority, label: priority }))}
          />
          <Space>
            <Button type="primary" loading={busy} onClick={() => void handleCreate()}>
              创建需求
            </Button>
            <Button onClick={() => void refresh()} disabled={busy}>
              刷新列表
            </Button>
          </Space>
          {outcome.length > 0 ? <Typography.Text code>{outcome}</Typography.Text> : null}
          {error !== null ? <Alert type="error" showIcon message={error.message} /> : null}
        </Space>
      </Card>

      <Card title="真实分发（ACP）" style={{ marginBottom: 16 }}>
        <Space direction="vertical" style={{ width: "100%" }} size="middle">
          <Select<string>
            aria-label="分发需求"
            placeholder="选择一条需求"
            value={selectedItemId}
            onChange={(value) => {
              setSelectedItemId(value);
              void refreshRuns(value);
            }}
            style={{ width: "100%", maxWidth: 520 }}
            options={items.map((item) => ({
              value: item.work_item_id,
              label: `${item.title}（${item.work_item_id}）`,
            }))}
          />
          <Select<string>
            aria-label="分发 CLI"
            placeholder="选择一个已发现的 CLI"
            value={selectedCliId}
            onChange={setSelectedCliId}
            style={{ width: "100%", maxWidth: 520 }}
            options={clis.map((cli) => ({
              value: cli.installation_id,
              label: `${cli.display_name}（${cli.cli_kind}）`,
            }))}
          />
          <Input.TextArea
            aria-label="分发 prompt"
            placeholder="输入真实 prompt（演示文本由项目负责人确认）"
            value={prompt}
            onChange={(event) => setPrompt(event.target.value)}
            rows={3}
          />
          <Space>
            <Button
              type="primary"
              loading={dispatchBusy}
              onClick={() => void handleDispatch()}
            >
              发起分发
            </Button>
            <Button
              onClick={() => {
                void refreshRuns(selectedItemId ?? undefined);
              }}
              disabled={dispatchBusy}
            >
              刷新会话记录
            </Button>
          </Space>
          {outcome.length > 0 ? <Typography.Text code>{outcome}</Typography.Text> : null}
        </Space>
      </Card>

      <Card title={`会话记录（${runs.length}）`} style={{ marginBottom: 16 }}>
        <Table
          rowKey="workflow_run_id"
          dataSource={runs}
          columns={runColumns}
          pagination={false}
          rowClassName={(run) => (run.workflow_run_id === selectedRunId ? "d7-selected-run" : "")}
          onRow={(run) => ({
            onClick: () => void loadRunResult(run),
            style: { cursor: "pointer" },
          })}
          locale={{ emptyText: "暂无会话记录，先发起一次分发" }}
        />
      </Card>

      <Card title="最近执行结果（D7 回收）" style={{ marginBottom: 16 }}>
        {recovered === null ? (
          <Typography.Text type="secondary">
            点击上方会话记录可回收该次执行的输出与终态
          </Typography.Text>
        ) : (
          <Space direction="vertical" size="small" style={{ width: "100%" }}>
            <Typography.Text code>
              {`work_item_id=${recovered.work_item_id ?? "—"} workflow_run_id=${recovered.workflow_run_id ?? "—"} stop_reason=${recovered.stop_reason ?? "—"}`}
            </Typography.Text>
            <Typography.Text type="secondary">
              {`session_id=${recovered.session_id ?? "—"} occurred_at=${recovered.occurred_at ?? "—"}`}
            </Typography.Text>
            <Typography.Paragraph>
              {recovered.assistant_text ?? "（该次执行无可回收的输出文本）"}
            </Typography.Paragraph>
          </Space>
        )}
      </Card>

      <Card title={`调用日志（${logs.length}）`}>
        <Table
          rowKey="record_id"
          dataSource={logs}
          columns={logColumns}
          pagination={false}
          locale={{ emptyText: "暂无调用日志，分发成功后自动加载最近会话的日志" }}
        />
      </Card>
    </section>
  );
}
