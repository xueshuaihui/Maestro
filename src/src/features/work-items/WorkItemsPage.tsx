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
  boardColumnForStatus,
  executionLogError,
  filterExecutionLogs,
  filterWorkflowRuns,
  formatRunDuration,
  formatRunRound,
  formatRunState,
  latestAssistantOutput,
  latestExecutionFailure,
  newIdempotencyKey,
  toAppError,
  type AppError,
  type AssetView,
  type CliInstallationView,
  type ExecutionFailure,
  type ExecutionLogRecordView,
  type IpcClient,
  type LogEventFilter,
  type RecoveredOutput,
  type RunStateFilter,
  type WorkflowRunView,
  type WorkItemBoardTargetStatus,
  type WorkItemPriority,
  type WorkItemView,
  WORK_ITEM_BOARD_COLUMNS,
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
 * D8: the minimal three-column board (待开始 / 进行中 / 完成) groups the real
 * `workItem.list` rows by their persisted status; moving a card calls the real
 * `workItem.setStatus` command, so the switch survives a restart.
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
  const [runFailure, setRunFailure] = useState<ExecutionFailure | null>(null);
  // M1 D3: id of the run accepted asynchronously whose terminal state is
  // being polled in the background (null once it completed or failed).
  const [pendingRunId, setPendingRunId] = useState<string | null>(null);
  // M1 D4: observability filters over the persisted run list and invocation
  // logs (state / event kind), applied client-side to the real rows.
  const [runFilter, setRunFilter] = useState<RunStateFilter>("all");
  const [logFilter, setLogFilter] = useState<LogEventFilter>("all");
  const [boardBusy, setBoardBusy] = useState(false);
  // F3: bind the current work item revision to published workflow/team versions.
  const [workflows, setWorkflows] = useState<readonly AssetView[]>([]);
  const [teams, setTeams] = useState<readonly AssetView[]>([]);
  const [bindItemId, setBindItemId] = useState<string | null>(null);
  const [bindWorkflowVersionId, setBindWorkflowVersionId] = useState<string | null>(null);
  const [bindTeamVersionId, setBindTeamVersionId] = useState<string | null>(null);
  const [bindBusy, setBindBusy] = useState(false);

  const refresh = useCallback(async () => {
    try {
      const [page, cliPage, workflowPage, teamPage] = await Promise.all([
        client.listWorkItems(),
        client.listCli(),
        client.listWorkflows({ pageSize: 50 }),
        client.listTeams({ pageSize: 50 }),
      ]);
      setItems(page.items);
      setClis(cliPage.items);
      setWorkflows(workflowPage.items.filter((entry) => entry.status === "published"));
      setTeams(teamPage.items.filter((entry) => entry.status === "published"));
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
        setRunFailure(latestExecutionFailure(page.items));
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

  // M0 D8: switch one Work Item's board column through the real additive
  // `workItem.setStatus` command; the refreshed list is read back from SQLite.
  const handleMoveStatus = useCallback(
    async (item: WorkItemView, target: WorkItemBoardTargetStatus, targetLabel: string) => {
      if (item.status === target) return;
      setBoardBusy(true);
      try {
        const updated = await client.setWorkItemStatus({
          workItemId: item.work_item_id,
          status: target,
          idempotencyKey: newIdempotencyKey(),
        });
        setOutcome(
          `state=STATUS_SET work_item_id=${updated.work_item_id} status=${updated.status} target=${targetLabel}`,
        );
        setError(null);
        await refresh();
        if (selectedItemId === item.work_item_id) await refreshRuns(item.work_item_id);
      } catch (reason: unknown) {
        const appError = toAppError(reason, "cid-d8-status-error");
        setError(appError);
        setOutcome(`state=FAILED error_code=${appError.code} message=${appError.message}`);
      } finally {
        setBoardBusy(false);
      }
    },
    [client, refresh, refreshRuns, selectedItemId],
  );

  // F3: bind the current requirement revision to an already published
  // workflow version and team version, refreshing both frozen snapshots.
  const handleBindRevisions = useCallback(async () => {
    if (bindItemId === null || bindWorkflowVersionId === null || bindTeamVersionId === null) {
      setOutcome("state=FAILED message=选择需求、已发布工作流版本和已发布团队版本");
      return;
    }
    setBindBusy(true);
    try {
      const bound = await client.bindWorkItemRevisions({
        workItemId: bindItemId,
        workflowVersionId: bindWorkflowVersionId,
        teamVersionId: bindTeamVersionId,
        idempotencyKey: newIdempotencyKey(),
      });
      setOutcome(
        `state=REVISIONS_BOUND work_item_id=${bound.work_item_id} work_item_revision_id=${bound.work_item_revision_id} workflow_version_id=${bound.workflow_version_id} team_version_id=${bound.team_version_id}`,
      );
      setError(null);
      await refresh();
    } catch (reason: unknown) {
      const appError = toAppError(reason, "cid-f3-bind-error");
      setError(appError);
      setOutcome(`state=FAILED error_code=${appError.code} message=${appError.message}`);
    } finally {
      setBindBusy(false);
    }
  }, [bindItemId, bindTeamVersionId, bindWorkflowVersionId, client, refresh]);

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
      // M1 D3: dispatch asynchronously so a long ACP prompt never blocks the
      // UI thread, other IPC commands or the daemon connection. The accepted
      // WorkflowRun comes back immediately in state `running`.
      const run = await client.dispatchPrompt({
        workItemId: selectedItemId,
        cliId: cli.installation_id,
        cliPath: cli.executable_path,
        prompt,
        idempotencyKey: key,
        mode: "async",
      });
      setOutcome(
        `state=DISPATCHED workflow_run_id=${run.workflow_run_id} state=${run.state} run_no=${run.run_no}`,
      );
      // The dispatch request was accepted (or already terminal): the next
      // round must mint a fresh idempotency key, exactly like the sync flow.
      setDispatchKey(null);
      setError(null);
      setSelectedRunId(run.workflow_run_id);
      setRecovered(null);
      setRunFailure(null);
      setLogs([]);
      // D8/D9: the real dispatch advances the Work Item's board status on the
      // daemon side; refresh the list so the card moves columns immediately.
      await refresh();
      await refreshRuns(selectedItemId);
      if (run.state === "completed" || run.state === "failed") {
        // Synchronous fallback if a backend answers with a terminal state.
        const logPage = await client.listExecutionLog({
          streamId: `workflow-run:${run.workflow_run_id}`,
          limit: 50,
        });
        setLogs(logPage.items);
        setRecovered(latestAssistantOutput(logPage.items));
        setRunFailure(latestExecutionFailure(logPage.items));
      } else {
        setPendingRunId(run.workflow_run_id);
      }
    } catch (reason: unknown) {
      const appError = toAppError(reason, "cid-d6-dispatch-error");
      setError(appError);
      setDispatchKey(null);
      setOutcome(`state=FAILED error_code=${appError.code} message=${appError.message}`);
      // M1 D2: a failed dispatch is persisted as a terminal failed run and the
      // board falls back to 待开始; refresh both and show that run's error.
      try {
        await refresh();
        const page = await client.listWorkflowRuns({ workItemId: selectedItemId, pageSize: 50 });
        setRuns(page.items);
        const failedRun = page.items.find((entry) => entry.state === "failed");
        if (failedRun) {
          const logPage = await client.listExecutionLog({
            streamId: `workflow-run:${failedRun.workflow_run_id}`,
            limit: 50,
          });
          setLogs(logPage.items);
          setSelectedRunId(failedRun.workflow_run_id);
          setRecovered(latestAssistantOutput(logPage.items));
          setRunFailure(latestExecutionFailure(logPage.items));
        }
      } catch {
        // Keep the original dispatch failure visible even if refresh fails.
      }
    } finally {
      setDispatchBusy(false);
    }
  }, [client, clis, dispatchKey, prompt, refresh, refreshRuns, selectedCliId, selectedItemId]);

  // M1 D3: while a background run is in flight (or a reloaded page sees a
  // running run), poll the persisted run state. Every poll is a normal fast
  // IPC read, so the UI stays live even when ACP takes a long time.
  const activeRun =
    runs.find((run) => run.state === "running" || run.state === "created") ?? null;
  const activeRunId = activeRun?.workflow_run_id ?? pendingRunId;
  const activeItemId = activeRun?.work_item_id ?? selectedItemId;
  useEffect(() => {
    if (activeRunId === null) return;
    let cancelled = false;
    let timer: number | undefined;
    const tick = async () => {
      try {
        const page = await client.listWorkflowRuns(
          activeItemId === null
            ? { pageSize: 50 }
            : { workItemId: activeItemId, pageSize: 50 },
        );
        if (cancelled) return;
        const run = page.items.find((entry) => entry.workflow_run_id === activeRunId);
        if (run && (run.state === "completed" || run.state === "failed")) {
          // Read the log BEFORE updating `runs`: turning the run terminal in
          // the list makes `activeRunId` null and cleans this effect up, so
          // the final state must be committed in one pass before that.
          const logPage = await client.listExecutionLog({
            streamId: `workflow-run:${run.workflow_run_id}`,
            limit: 50,
          });
          if (cancelled) return;
          const failure = latestExecutionFailure(logPage.items);
          setRuns(page.items);
          setLogs(logPage.items);
          setSelectedRunId(run.workflow_run_id);
          setRecovered(latestAssistantOutput(logPage.items));
          setRunFailure(failure);
          setOutcome(
            run.state === "failed"
              ? `state=FAILED workflow_run_id=${run.workflow_run_id} state=failed run_no=${run.run_no} message=${failure?.error ?? "execution failed"}`
              : `state=DISPATCHED workflow_run_id=${run.workflow_run_id} state=completed run_no=${run.run_no}`,
          );
          if (run.state === "failed") setDispatchKey(null);
          setPendingRunId((current) => (current === run.workflow_run_id ? null : current));
          void refresh();
          void refreshRuns(activeItemId ?? undefined);
          return;
        }
        setRuns(page.items);
      } catch {
        // A transient read failure must not drop the poll; retry next tick.
      }
      if (!cancelled) {
        timer = window.setTimeout(() => void tick(), 500);
      }
    };
    void tick();
    return () => {
      cancelled = true;
      if (timer !== undefined) window.clearTimeout(timer);
    };
  }, [activeItemId, activeRunId, client, refresh, refreshRuns]);

  const selectedRun = runs.find((run) => run.workflow_run_id === selectedRunId) ?? null;
  const visibleRuns = filterWorkflowRuns(runs, runFilter);
  const visibleLogs = filterExecutionLogs(logs, logFilter);

  const runFilterOptions: { value: RunStateFilter; label: string }[] = [
    { value: "all", label: "全部状态" },
    { value: "running", label: "运行中" },
    { value: "completed", label: "仅完成" },
    { value: "failed", label: "仅失败" },
  ];
  const logFilterOptions: { value: LogEventFilter; label: string }[] = [
    { value: "all", label: "全部日志" },
    { value: "completed", label: "仅完成事件" },
    { value: "failed", label: "仅失败事件" },
  ];

  const runColumns = [
    { title: "会话（Run ID）", dataIndex: "workflow_run_id", key: "workflow_run_id" },
    { title: "需求 ID", dataIndex: "work_item_id", key: "work_item_id" },
    {
      title: "终态",
      dataIndex: "state",
      key: "state",
      render: (_value: string, run: WorkflowRunView) =>
        `${formatRunState(run.state)}（${run.state}）`,
    },
    {
      title: "轮次",
      dataIndex: "run_no",
      key: "run_no",
      render: (_value: number, run: WorkflowRunView) => formatRunRound(run),
    },
    {
      title: "耗时",
      key: "duration",
      render: (_value: unknown, run: WorkflowRunView) => formatRunDuration(run) ?? "—",
    },
  ];

  const logColumns = [
    { title: "序", dataIndex: "seq", key: "seq" },
    { title: "事件", dataIndex: "event_type", key: "event_type" },
    { title: "摘要", dataIndex: "summary", key: "summary" },
    {
      title: "时间",
      dataIndex: "occurred_at",
      key: "occurred_at",
      render: (_value: string | null, entry: ExecutionLogRecordView) => entry.occurred_at ?? "—",
    },
    {
      title: "错误",
      key: "error",
      render: (_value: unknown, entry: ExecutionLogRecordView) =>
        executionLogError(entry) ?? "—",
    },
    { title: "content_hash", dataIndex: "content_hash", key: "content_hash" },
  ];

  const boardCount = (key: string) => items.filter((item) => boardColumnForStatus(item.status) === key).length;

  return (
    <section aria-label="需求工作台" className="maestro-page">
      <div className="mv-head">
        <div>
          <Typography.Title level={4}>需求工作台</Typography.Title>
          <div className="mv-sub">
            每个需求或任务选择一个工作流和一个团队。工作流定义怎么做，团队成员负责执行其中的节点。
          </div>
        </div>
      </div>

      <div className="mv-notice">
        <b>需求 → 工作流 + 团队 → 节点执行</b>
        <div className="mv-sub">
          M0 D5 · 表单创建 Work Item，落库后列表可见，刷新后仍在。 M0 D6 · 选需求 + 选 CLI + 输入真实 prompt，经 ACP 发起分发；会话与调用日志可查。 M0 D8 · 三列看板切换状态并持久化。 M1 D1/D3/D4 · 多轮分发、后台异步回收、日志可观测。
        </div>
      </div>

      <div className="mv-grid four" aria-label="Work item counters">
        <div className="mv-card stat"><div className="mv-muted mv-tiny">全部需求</div><b>{items.length}</b></div>
        <div className="mv-card stat"><div className="mv-muted mv-tiny">进行中</div><b>{boardCount("doing")}</b></div>
        <div className="mv-card stat"><div className="mv-muted mv-tiny">待开始</div><b>{boardCount("todo")}</b></div>
        <div className="mv-card stat"><div className="mv-muted mv-tiny">已完成</div><b>{boardCount("done")}</b></div>
      </div>

      <Card title={`任务看板（${items.length} 条需求）`} style={{ marginBottom: 16 }} className="mv-card">
        <div className="d8-board">
          {WORK_ITEM_BOARD_COLUMNS.map((column) => {
            const columnItems = items.filter(
              (item) => boardColumnForStatus(item.status) === column.key,
            );
            return (
              <div key={column.key} className="d8-board-column">
                <Typography.Title level={5}>
                  {`${column.label}（${columnItems.length}）`}
                </Typography.Title>
                {columnItems.length === 0 ? (
                  <Typography.Text type="secondary">暂无需求</Typography.Text>
                ) : (
                  columnItems.map((item) => (
                    <div key={item.work_item_id} className="d8-board-item">
                      <Typography.Text strong>{item.title}</Typography.Text>
                      <Typography.Text type="secondary" className="d8-board-item-meta">
                        {`${item.work_item_id} · status=${item.status}`}
                      </Typography.Text>
                      <Space size="small" wrap>
                        {WORK_ITEM_BOARD_COLUMNS.filter(
                          (target) => target.key !== column.key,
                        ).map((target) => (
                          <Button
                            key={target.key}
                            size="small"
                            disabled={boardBusy}
                            onClick={() =>
                              void handleMoveStatus(item, target.targetStatus, target.label)
                            }
                          >
                            {`移到${target.label}`}
                          </Button>
                        ))}
                      </Space>
                    </div>
                  ))
                )}
              </div>
            );
          })}
        </div>
      </Card>

      <Card title="绑定需求修订（工作流 + 团队）" style={{ marginBottom: 16 }} className="mv-card">
        <Space direction="vertical" style={{ width: "100%" }} size="middle">
          <Typography.Text type="secondary">
            将需求当前修订绑定到已发布的工作流版本与团队版本，并把两者的真实快照写入修订记录。
          </Typography.Text>
          <Select<string>
            aria-label="绑定需求"
            placeholder="选择一条需求"
            value={bindItemId}
            onChange={setBindItemId}
            style={{ width: "100%", maxWidth: 520 }}
            options={items.map((item) => ({
              value: item.work_item_id,
              label: `${item.title}（${item.work_item_id}）`,
            }))}
          />
          <Select<string>
            aria-label="绑定工作流版本"
            placeholder="选择一个已发布的工作流版本"
            value={bindWorkflowVersionId}
            onChange={setBindWorkflowVersionId}
            style={{ width: "100%", maxWidth: 520 }}
            options={workflows.map((workflow) => ({
              value: workflow.version_id,
              label: `${workflow.name ?? workflow.asset_id}（${workflow.version_id}）`,
            }))}
          />
          <Select<string>
            aria-label="绑定团队版本"
            placeholder="选择一个已发布的团队版本"
            value={bindTeamVersionId}
            onChange={setBindTeamVersionId}
            style={{ width: "100%", maxWidth: 520 }}
            options={teams.map((team) => ({
              value: team.version_id,
              label: `${team.name ?? team.asset_id}（${team.version_id}）`,
            }))}
          />
          <Button type="primary" loading={bindBusy} disabled={bindBusy} onClick={() => void handleBindRevisions()}>
            绑定修订
          </Button>
          {outcome.length > 0 ? <Typography.Text code>{outcome}</Typography.Text> : null}
          {error !== null ? <Alert type="error" showIcon message={error.message} /> : null}
        </Space>
      </Card>

      <Card title="新建需求" style={{ marginBottom: 16 }} className="mv-card">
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

      <Card title="真实分发（ACP）" style={{ marginBottom: 16 }} className="mv-card">
        <Space direction="vertical" style={{ width: "100%" }} size="middle">
          <Select<string>
            aria-label="分发需求"
            placeholder="选择一条需求"
            value={selectedItemId}
            onChange={(value) => {
              setSelectedItemId(value);
              // M1 D1: clear the previous item's recovered round before the
              // refreshed multi-round history arrives.
              setSelectedRunId(null);
              setRecovered(null);
              setRunFailure(null);
              setLogs([]);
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
              disabled={dispatchBusy || activeRunId !== null}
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

      <Card
        title={
          runFilter === "all"
            ? `会话记录（${runs.length}）`
            : `会话记录（${visibleRuns.length}/${runs.length}）`
        }
        style={{ marginBottom: 16 }}
      >
        <Space wrap style={{ marginBottom: 12 }}>
          <Typography.Text type="secondary">会话状态筛选</Typography.Text>
          {runFilterOptions.map((option) => (
            <Button
              key={option.value}
              size="small"
              type={runFilter === option.value ? "primary" : "default"}
              onClick={() => setRunFilter(option.value)}
            >
              {option.label}
            </Button>
          ))}
        </Space>
        <Table
          rowKey="workflow_run_id"
          dataSource={visibleRuns}
          columns={runColumns}
          pagination={false}
          rowClassName={(run) => (run.workflow_run_id === selectedRunId ? "d7-selected-run" : "")}
          onRow={(run) => ({
            onClick: () => void loadRunResult(run),
            style: { cursor: "pointer" },
          })}
          locale={{
            emptyText:
              runFilter === "all"
                ? "暂无会话记录，先发起一次分发"
                : "当前会话状态筛选下无匹配记录",
          }}
        />
      </Card>

      <Card
        title={
          selectedRun === null
            ? "最近执行结果（D7 回收）"
            : selectedRun.state === "failed"
              ? `最近执行结果（D7 回收 · ${formatRunRound(selectedRun)} · 失败）`
              : `最近执行结果（D7 回收 · ${formatRunRound(selectedRun)}）`
        }
        style={{ marginBottom: 16 }}
      >
        <Space direction="vertical" size="small" style={{ width: "100%" }}>
        {selectedRun !== null ? (
          <Typography.Text code>
            {`终态=${formatRunState(selectedRun.state)}（${selectedRun.state}） 耗时=${formatRunDuration(selectedRun) ?? "—"} started_at=${selectedRun.started_at ?? "—"} ended_at=${selectedRun.ended_at ?? "—"}`}
          </Typography.Text>
        ) : null}
        {recovered === null ? (
          runFailure === null ? (
            selectedRun !== null &&
            (selectedRun.state === "running" || selectedRun.state === "created") ? (
              <Typography.Text type="secondary">
                {`执行中（${formatRunRound(selectedRun)} 后台 ACP 运行中，界面可继续操作）`}
              </Typography.Text>
            ) : (
              <Typography.Text type="secondary">
                点击上方会话记录可回收该次执行的输出与终态
              </Typography.Text>
            )
          ) : (
            <Space direction="vertical" size="small" style={{ width: "100%" }}>
              <Alert type="error" showIcon message={`执行失败：${runFailure.error}`} />
              <Typography.Text code>
                {`workflow_run_id=${selectedRunId ?? "—"} state=${selectedRun?.state ?? "failed"} recorded_at=${runFailure.occurred_at ?? "—"}`}
              </Typography.Text>
            </Space>
          )
        ) : (
          <Space direction="vertical" size="small" style={{ width: "100%" }}>
            <Typography.Text code>
              {`work_item_id=${recovered.work_item_id ?? "—"} workflow_run_id=${recovered.workflow_run_id ?? "—"} stop_reason=${recovered.stop_reason ?? "—"}`}
            </Typography.Text>
            <Typography.Text type="secondary">
              {`session_id=${recovered.session_id ?? "—"} occurred_at=${recovered.occurred_at ?? "—"}`}
            </Typography.Text>
            {recovered.error_message !== null ? (
              <Alert
                type="error"
                showIcon
                message={`执行未产生回答：${recovered.error_message}`}
              />
            ) : null}
            <Typography.Paragraph>
              {recovered.assistant_text ?? "（该次执行无可回收的回答文本）"}
            </Typography.Paragraph>
          </Space>
        )}
        </Space>
      </Card>

      <Card
        title={
          logFilter === "all"
            ? `调用日志（${logs.length}）`
            : `调用日志（${visibleLogs.length}/${logs.length}）`
        }
      >
        <Space wrap style={{ marginBottom: 12 }}>
          <Typography.Text type="secondary">日志筛选</Typography.Text>
          {logFilterOptions.map((option) => (
            <Button
              key={option.value}
              size="small"
              type={logFilter === option.value ? "primary" : "default"}
              onClick={() => setLogFilter(option.value)}
            >
              {option.label}
            </Button>
          ))}
        </Space>
        <Table
          rowKey="record_id"
          dataSource={visibleLogs}
          columns={logColumns}
          pagination={false}
          locale={{
            emptyText:
              logFilter === "all"
                ? "暂无调用日志，分发成功后自动加载最近会话的日志"
                : "当前日志筛选下无匹配日志",
          }}
        />
      </Card>
    </section>
  );
}
