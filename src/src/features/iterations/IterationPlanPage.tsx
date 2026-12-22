import { useCallback, useEffect, useRef, useState } from "react";
import type { JSX } from "react";
import { Alert, Button, Card, Input, Space, Table, Typography } from "@maestro/ui";

import {
  newIdempotencyKey,
  toAppError,
  type AppError,
  type DevelopmentTaskInput,
  type DevelopmentTaskView,
  type IpcClient,
  type IterationView,
} from "../../shared/api/ipc.js";

export interface IterationPlanPageProps {
  readonly client: IpcClient;
}

interface IterationForm {
  readonly workItemId: string;
  readonly name: string;
  readonly goal: string;
  readonly exitCriteria: string;
}

export interface TaskForm {
  readonly iterationId: string;
  readonly taskKey: string;
  readonly title: string;
  readonly acceptanceCriteria: string;
  readonly dependencyTaskKeys: string;
  readonly requiredRoleVersionId: string;
}

const EMPTY_ITERATION: IterationForm = {
  workItemId: "",
  name: "",
  goal: "",
  exitCriteria: "",
};

const EMPTY_TASK: TaskForm = {
  iterationId: "",
  taskKey: "",
  title: "",
  acceptanceCriteria: "",
  dependencyTaskKeys: "",
  requiredRoleVersionId: "",
};

function splitCsv(text: string): string[] {
  return text
    .split(",")
    .map((entry) => entry.trim())
    .filter((entry) => entry.length > 0);
}

/**
 * Map the task form to the `developmentTask.createBatch` task payload. Optional
 * fields are omitted (never sent as empty strings) when left blank, so an empty
 * 「所需岗位版本」 does not become `required_role_version_id: ""`, while a filled
 * value is trimmed and forwarded verbatim for the workflow node role match.
 */
export function buildTaskInput(form: TaskForm, iterationId: string): DevelopmentTaskInput {
  const dependencies = splitCsv(form.dependencyTaskKeys);
  const requiredRoleVersionId = form.requiredRoleVersionId.trim();
  return {
    taskKey: form.taskKey.trim(),
    title: form.title.trim(),
    iterationId,
    acceptanceCriteria: splitCsv(form.acceptanceCriteria),
    ...(dependencies.length > 0 ? { dependencyTaskKeys: dependencies } : {}),
    ...(requiredRoleVersionId.length > 0 ? { requiredRoleVersionId } : {}),
  };
}

/** Next state of the minimal iteration state machine, or null when terminal. */
export function nextIterationState(status: string): string | null {
  switch (status) {
    case "draft":
      return "planned";
    case "planned":
      return "active";
    case "active":
      return "review";
    case "review":
      return "completed";
    default:
      return null;
  }
}

/** Next state of a claimed development task, or null when no forward move. */
export function nextTaskState(status: string): string | null {
  switch (status) {
    case "claimed":
      return "in_progress";
    case "in_progress":
      return "review";
    case "review":
      return "done";
    default:
      return null;
  }
}

/**
 * M2 D4 iteration plan + task claim page (`/iterations`).
 *
 * Iterations come from real `iteration.list` / `iteration.create` /
 * `iteration.transition`; tasks come from real `developmentTask.createBatch` /
 * `developmentTask.list` / `developmentTask.claim` / `developmentTask.transition`
 * / `developmentTask.releaseClaim`. Nothing here invents a status.
 */
export function IterationPlanPage({ client }: IterationPlanPageProps): JSX.Element {
  const [iterations, setIterations] = useState<readonly IterationView[]>([]);
  const [tasks, setTasks] = useState<readonly DevelopmentTaskView[]>([]);
  const [iterationForm, setIterationForm] = useState<IterationForm>(EMPTY_ITERATION);
  const [taskForm, setTaskForm] = useState<TaskForm>(EMPTY_TASK);
  const [employeeId, setEmployeeId] = useState("");
  const [busy, setBusy] = useState(false);
  // Synchronous re-entrancy guard: a queued double activation (real mouse or
  // accessibility press) must never advance the same state machine twice.
  const busyRef = useRef(false);
  const lastActionAt = useRef(0);
  const beginAction = (): boolean => {
    const now = Date.now();
    if (busyRef.current || now - lastActionAt.current < 800) return false;
    busyRef.current = true;
    return true;
  };
  const [outcome, setOutcome] = useState<string | null>(null);
  const [error, setError] = useState<AppError | null>(null);

  const refresh = useCallback(async () => {
    try {
      const [iterationList, taskList] = await Promise.all([
        client.listIterations({ pageSize: 50 }),
        client.listDevelopmentTasks({}),
      ]);
      setIterations(iterationList.items);
      setTasks(taskList.items);
    } catch (reason: unknown) {
      setError(toAppError(reason, "cid-iteration-refresh"));
    }
  }, [client]);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  const fail = (message: string, correlationId: string) => {
    setOutcome(null);
    setError({ code: "IPC_INVALID_ARGUMENT", message, retryable: false, correlation_id: correlationId });
  };

  const handleCreateIteration = async () => {
    if (
      iterationForm.workItemId.trim().length === 0 ||
      iterationForm.name.trim().length === 0 ||
      iterationForm.goal.trim().length === 0 ||
      splitCsv(iterationForm.exitCriteria).length === 0
    ) {
      fail("需求 ID、名称、目标与退出条件均为必填", "cid-iteration-form");
      return;
    }
    if (!beginAction()) return;
    setBusy(true);
    setError(null);
    setOutcome(null);
    try {
      // The revision id is never typed by hand: read the real persisted
      // `current_revision_id` that `workItem.list` exposes for the Work Item.
      const workItemId = iterationForm.workItemId.trim();
      const workItems = await client.listWorkItems({ pageSize: 500 });
      const workItem = workItems.items.find((entry) => entry.work_item_id === workItemId);
      if (workItem === undefined || workItem.current_revision_id === undefined) {
        setBusy(false);
        fail("找不到该需求或它尚无持久化修订", "cid-iteration-form");
        return;
      }
      const created = await client.createIteration({
        workItemId,
        workItemRevisionId: workItem.current_revision_id,
        name: iterationForm.name.trim(),
        goal: iterationForm.goal.trim(),
        exitCriteria: splitCsv(iterationForm.exitCriteria),
        idempotencyKey: newIdempotencyKey(),
      });
      setOutcome(
        `state=ITERATION_CREATED iteration_id=${created.iteration_id} iteration_no=${created.iteration_no} status=${created.status}`,
      );
      setIterationForm(EMPTY_ITERATION);
      await refresh();
    } catch (reason: unknown) {
      setError(toAppError(reason, "cid-iteration-create"));
    } finally {
      busyRef.current = false;
      lastActionAt.current = Date.now();
      setBusy(false);
    }
  };

  const handleAdvanceIteration = async (iteration: IterationView) => {
    const target = nextIterationState(iteration.status);
    if (target === null) return;
    if (!beginAction()) return;
    setBusy(true);
    setError(null);
    setOutcome(null);
    try {
      const moved = await client.transitionIteration({
        id: iteration.iteration_id,
        targetState: target,
        expectedVersion: 1,
        idempotencyKey: newIdempotencyKey(),
      });
      setOutcome(
        `state=ITERATION_MOVED iteration_id=${moved.iteration_id} status=${moved.status}`,
      );
      await refresh();
    } catch (reason: unknown) {
      setError(toAppError(reason, "cid-iteration-transition"));
    } finally {
      busyRef.current = false;
      lastActionAt.current = Date.now();
      setBusy(false);
    }
  };

  const handleCreateTask = async () => {
    const acceptance = splitCsv(taskForm.acceptanceCriteria);
    if (
      taskForm.iterationId.trim().length === 0 ||
      taskForm.taskKey.trim().length === 0 ||
      taskForm.title.trim().length === 0 ||
      acceptance.length === 0
    ) {
      fail("迭代 ID、任务键、标题与验收条件均为必填", "cid-task-form");
      return;
    }
    const iterationId = taskForm.iterationId.trim();
    const targetIteration = iterations.find((entry) => entry.iteration_id === iterationId);
    const workItemId = targetIteration?.work_item_id ?? iterationForm.workItemId.trim();
    if (workItemId.length === 0) {
      fail("无法解析迭代所属的需求 ID，请先刷新迭代列表", "cid-task-form");
      return;
    }
    if (!beginAction()) return;
    setBusy(true);
    setError(null);
    setOutcome(null);
    try {
      const result = await client.createTaskBatch({
        workItemId,
        iterationId,
        tasks: [buildTaskInput(taskForm, iterationId)],
        idempotencyKey: newIdempotencyKey(),
      });
      setOutcome(
        `state=TASK_BATCH_CREATED created=${result.created_task_ids.join(",")} valid=${String(result.validation.valid)}`,
      );
      setTaskForm(EMPTY_TASK);
      await refresh();
    } catch (reason: unknown) {
      setError(toAppError(reason, "cid-task-create"));
    } finally {
      busyRef.current = false;
      lastActionAt.current = Date.now();
      setBusy(false);
    }
  };

  const handleClaim = async (task: DevelopmentTaskView) => {
    if (employeeId.trim().length === 0) {
      fail("领取任务前需要填写员工 ID", "cid-task-claim-form");
      return;
    }
    if (!beginAction()) return;
    setBusy(true);
    setError(null);
    setOutcome(null);
    try {
      const claim = await client.claimTask({
        developmentTaskId: task.development_task_id,
        employeeId: employeeId.trim(),
        idempotencyKey: newIdempotencyKey(),
      });
      setOutcome(
        `state=TASK_CLAIMED claim_id=${claim.claim_id} claim_state=${claim.state} task_status=${claim.task_status ?? "claimed"}`,
      );
      await refresh();
    } catch (reason: unknown) {
      setError(toAppError(reason, "cid-task-claim"));
    } finally {
      busyRef.current = false;
      lastActionAt.current = Date.now();
      setBusy(false);
    }
  };

  const handleAdvanceTask = async (task: DevelopmentTaskView) => {
    const target = nextTaskState(task.status);
    if (target === null) return;
    if (!beginAction()) return;
    setBusy(true);
    setError(null);
    setOutcome(null);
    try {
      const moved = await client.transitionTask({
        id: task.development_task_id,
        targetState: target,
        expectedVersion: task.revision_no ?? 1,
        idempotencyKey: newIdempotencyKey(),
      });
      setOutcome(
        `state=TASK_MOVED development_task_id=${moved.development_task_id} status=${moved.status}`,
      );
      await refresh();
    } catch (reason: unknown) {
      setError(toAppError(reason, "cid-task-transition"));
    } finally {
      busyRef.current = false;
      lastActionAt.current = Date.now();
      setBusy(false);
    }
  };

  const handleRelease = async (task: DevelopmentTaskView) => {
    if (!beginAction()) return;
    setBusy(true);
    setError(null);
    setOutcome(null);
    try {
      const released = await client.releaseClaim({
        id: task.development_task_id,
        idempotencyKey: newIdempotencyKey(),
      });
      setOutcome(`state=CLAIM_RELEASED state_value=${released.state} message=${released.message ?? ""}`);
      await refresh();
    } catch (reason: unknown) {
      setError(toAppError(reason, "cid-task-release"));
    } finally {
      busyRef.current = false;
      lastActionAt.current = Date.now();
      setBusy(false);
    }
  };

  const iterationColumns = [
    { title: "迭代 ID", dataIndex: "iteration_id", key: "iteration_id" },
    { title: "需求 ID", dataIndex: "work_item_id", key: "work_item_id" },
    { title: "序号", dataIndex: "iteration_no", key: "iteration_no" },
    { title: "名称", dataIndex: "name", key: "name" },
    { title: "状态", dataIndex: "status", key: "status" },
    {
      title: "操作",
      key: "actions",
      render: (_value: unknown, iteration: IterationView) => (
        <Button
          size="small"
          disabled={busy || nextIterationState(iteration.status) === null}
          onClick={() => void handleAdvanceIteration(iteration)}
        >
          {`推进迭代 ${iteration.name}`}
        </Button>
      ),
    },
  ];

  const taskColumns = [
    { title: "任务 ID", dataIndex: "development_task_id", key: "development_task_id" },
    { title: "任务键", dataIndex: "task_key", key: "task_key" },
    { title: "标题", dataIndex: "title", key: "title" },
    { title: "状态", dataIndex: "status", key: "status" },
    { title: "修订", dataIndex: "revision_no", key: "revision_no" },
    {
      title: "操作",
      key: "actions",
      render: (_value: unknown, task: DevelopmentTaskView) => (
        <Space>
          <Button
            size="small"
            disabled={busy || task.status !== "ready"}
            onClick={() => void handleClaim(task)}
          >
            {`领取任务 ${task.task_key}`}
          </Button>
          <Button
            size="small"
            disabled={busy || nextTaskState(task.status) === null}
            onClick={() => void handleAdvanceTask(task)}
          >
            {`推进任务 ${task.task_key}`}
          </Button>
          <Button
            size="small"
            disabled={busy || !["claimed", "in_progress"].includes(task.status)}
            onClick={() => void handleRelease(task)}
          >
            {`释放领取 ${task.task_key}`}
          </Button>
        </Space>
      ),
    },
  ];

  return (
    <section aria-label="研发计划" className="maestro-page">
      <Typography.Title level={4}>研发计划</Typography.Title>
      <Typography.Paragraph type="secondary">
        M2 D4 · 迭代来自真实 <code>iteration.create</code>/<code>iteration.list</code>/
        <code>iteration.transition</code>，任务来自 <code>developmentTask.createBatch</code>/
        <code>developmentTask.list</code>，领取与流转来自 <code>developmentTask.claim</code>/
        <code>developmentTask.transition</code>/<code>developmentTask.releaseClaim</code>。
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

      <Card className="mv-card" title="新建迭代" style={{ marginBottom: 16 }}>
        <Space direction="vertical" style={{ width: "100%" }}>
          <Input
            autoCapitalize="off"
            autoCorrect="off"
            spellCheck={false}
            aria-label="需求 ID"
            placeholder="需求 ID（work_item_id，修订 ID 自动从需求列表读取）"
            value={iterationForm.workItemId}
            onChange={(event) => setIterationForm({ ...iterationForm, workItemId: event.target.value })}
          />
          <Input
            autoCapitalize="off"
            autoCorrect="off"
            spellCheck={false}
            aria-label="迭代名称"
            placeholder="迭代名称（name）"
            value={iterationForm.name}
            onChange={(event) => setIterationForm({ ...iterationForm, name: event.target.value })}
          />
          <Input
            autoCapitalize="off"
            autoCorrect="off"
            spellCheck={false}
            aria-label="迭代目标"
            placeholder="迭代目标（goal）"
            value={iterationForm.goal}
            onChange={(event) => setIterationForm({ ...iterationForm, goal: event.target.value })}
          />
          <Input
            autoCapitalize="off"
            autoCorrect="off"
            spellCheck={false}
            aria-label="退出条件"
            placeholder="退出条件（exit_criteria，逗号分隔）"
            value={iterationForm.exitCriteria}
            onChange={(event) =>
              setIterationForm({ ...iterationForm, exitCriteria: event.target.value })
            }
          />
          <Button type="primary" disabled={busy} onClick={() => void handleCreateIteration()}>
            新建迭代
          </Button>
        </Space>
      </Card>

      <Card className="mv-card" title={`迭代列表（${iterations.length}）`} style={{ marginBottom: 16 }}>
        <Table
          rowKey="iteration_id"
          dataSource={iterations}
          columns={iterationColumns}
          pagination={false}
          locale={{ emptyText: "暂无迭代，先新建一个草稿" }}
        />
      </Card>

      <Card className="mv-card" title="新建任务" style={{ marginBottom: 16 }}>
        <Space direction="vertical" style={{ width: "100%" }}>
          <Input
            autoCapitalize="off"
            autoCorrect="off"
            spellCheck={false}
            aria-label="任务所属迭代"
            placeholder="迭代 ID（iteration_id）"
            value={taskForm.iterationId}
            onChange={(event) => setTaskForm({ ...taskForm, iterationId: event.target.value })}
          />
          <Input
            autoCapitalize="off"
            autoCorrect="off"
            spellCheck={false}
            aria-label="任务键"
            placeholder="任务键（task_key）"
            value={taskForm.taskKey}
            onChange={(event) => setTaskForm({ ...taskForm, taskKey: event.target.value })}
          />
          <Input
            autoCapitalize="off"
            autoCorrect="off"
            spellCheck={false}
            aria-label="任务标题"
            placeholder="任务标题（title）"
            value={taskForm.title}
            onChange={(event) => setTaskForm({ ...taskForm, title: event.target.value })}
          />
          <Input
            autoCapitalize="off"
            autoCorrect="off"
            spellCheck={false}
            aria-label="验收条件"
            placeholder="验收条件（acceptance_criteria，逗号分隔）"
            value={taskForm.acceptanceCriteria}
            onChange={(event) =>
              setTaskForm({ ...taskForm, acceptanceCriteria: event.target.value })
            }
          />
          <Input
            autoCapitalize="off"
            autoCorrect="off"
            spellCheck={false}
            aria-label="依赖任务键"
            placeholder="依赖任务键（dependency_task_keys，逗号分隔，可选）"
            value={taskForm.dependencyTaskKeys}
            onChange={(event) =>
              setTaskForm({ ...taskForm, dependencyTaskKeys: event.target.value })
            }
          />
          <Input
            autoCapitalize="off"
            autoCorrect="off"
            spellCheck={false}
            aria-label="所需岗位版本"
            placeholder="所需岗位版本 ID（required_role_version_id，可选）"
            value={taskForm.requiredRoleVersionId}
            onChange={(event) =>
              setTaskForm({ ...taskForm, requiredRoleVersionId: event.target.value })
            }
          />
          <Button type="primary" disabled={busy} onClick={() => void handleCreateTask()}>
            新建任务
          </Button>
        </Space>
      </Card>

      <Card className="mv-card" title={`任务列表（${tasks.length}）`}>
        <Space direction="vertical" style={{ width: "100%" }}>
          <Input
            autoCapitalize="off"
            autoCorrect="off"
            spellCheck={false}
            aria-label="员工 ID"
            placeholder="员工 ID（employee_id，领取任务时使用）"
            value={employeeId}
            onChange={(event) => setEmployeeId(event.target.value)}
          />
          <Table
            rowKey="development_task_id"
            dataSource={tasks}
            columns={taskColumns}
            pagination={false}
            locale={{ emptyText: "暂无任务，先在迭代下新建任务" }}
          />
        </Space>
      </Card>
    </section>
  );
}
