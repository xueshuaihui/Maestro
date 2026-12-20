import { useCallback, useEffect, useRef, useState } from "react";
import type { JSX } from "react";
import { Alert, Button, Card, Input, Space, Table, Typography } from "@maestro/ui";

import {
  newIdempotencyKey,
  toAppError,
  type AppError,
  type DefectSeverity,
  type DefectView,
  type IpcClient,
  type ReworkCycleView,
  type ReworkState,
} from "../../shared/api/ipc.js";

export interface DefectsReworkPageProps {
  readonly client: IpcClient;
}

interface DefectForm {
  readonly qaNodeTaskId: string;
  readonly title: string;
  readonly description: string;
  readonly severity: DefectSeverity;
  readonly testCommitHash: string;
}

interface TriageForm {
  readonly defectId: string;
  readonly targetDevelopmentTaskId: string;
}

interface ReworkForm {
  readonly defectId: string;
  readonly developmentTaskId: string;
}

const EMPTY_DEFECT: DefectForm = {
  qaNodeTaskId: "",
  title: "",
  description: "",
  severity: "major",
  testCommitHash: "",
};

const EMPTY_TRIAGE: TriageForm = { defectId: "", targetDevelopmentTaskId: "" };
const EMPTY_REWORK: ReworkForm = { defectId: "", developmentTaskId: "" };

const NEXT_REWORK_STATES: Readonly<Record<string, readonly ReworkState[]>> = {
  opened: ["assigned", "cancelled"],
  assigned: ["fixing", "cancelled"],
  fixing: ["fix_review", "cancelled"],
  fix_review: ["qa_pending", "cancelled"],
  qa_pending: ["retesting", "cancelled"],
  retesting: ["closed", "reopened", "cancelled"],
  reopened: ["assigned", "escalated", "cancelled"],
  escalated: ["assigned", "accepted_risk", "cancelled"],
  closed: [],
  accepted_risk: [],
  cancelled: [],
};

/**
 * M3 D3 defect + rework page (`/defects-rework`).
 *
 * Defects come from real `defect.create/list/get/triage`; rework cycles come
 * from real `rework.createCycle/list/get/transition` and progress only through
 * the bounded state machine.
 */
export function DefectsReworkPage({ client }: DefectsReworkPageProps): JSX.Element {
  const [defects, setDefects] = useState<readonly DefectView[]>([]);
  const [cycles, setCycles] = useState<readonly ReworkCycleView[]>([]);
  const [defectForm, setDefectForm] = useState<DefectForm>(EMPTY_DEFECT);
  const [triageForm, setTriageForm] = useState<TriageForm>(EMPTY_TRIAGE);
  const [reworkForm, setReworkForm] = useState<ReworkForm>(EMPTY_REWORK);
  const [resolutionNote, setResolutionNote] = useState("");
  const [busy, setBusy] = useState(false);
  const [outcome, setOutcome] = useState<string | null>(null);
  const [error, setError] = useState<AppError | null>(null);
  const busyRef = useRef(false);
  const lastActionAt = useRef(0);

  const beginAction = (): boolean => {
    const now = Date.now();
    if (busyRef.current || now - lastActionAt.current < 800) return false;
    busyRef.current = true;
    setBusy(true);
    return true;
  };
  const endAction = () => {
    busyRef.current = false;
    lastActionAt.current = Date.now();
    setBusy(false);
  };

  const refresh = useCallback(async () => {
    try {
      const [defectPage, cyclePage] = await Promise.all([
        client.listDefects({}),
        client.listReworkCycles({ pageSize: 50 }),
      ]);
      setDefects(defectPage.items);
      setCycles(cyclePage.items);
    } catch (reason: unknown) {
      setError(toAppError(reason, "cid-defects-refresh"));
    }
  }, [client]);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  const fail = (message: string, correlationId: string) => {
    setOutcome(null);
    setError({
      code: "IPC_INVALID_ARGUMENT",
      message,
      retryable: false,
      correlation_id: correlationId,
    });
  };

  const handleRefresh = async () => {
    if (!beginAction()) return;
    setError(null);
    try {
      await refresh();
      setOutcome("state=DEFECTS_REFRESHED");
    } catch (reason: unknown) {
      setError(toAppError(reason, "cid-defects-refresh-manual"));
    } finally {
      endAction();
    }
  };

  const handleCreateDefect = async () => {
    if (!beginAction()) return;
    setError(null);
    setOutcome(null);
    try {
      if (
        defectForm.qaNodeTaskId.trim().length === 0 ||
        defectForm.title.trim().length === 0 ||
        defectForm.description.trim().length === 0 ||
        defectForm.testCommitHash.trim().length === 0
      ) {
        fail(
          "QA node task id, title, description and test commit hash are required",
          "cid-defect-form",
        );
        return;
      }
      const created = await client.createDefect({
        qaNodeTaskId: defectForm.qaNodeTaskId.trim(),
        title: defectForm.title.trim(),
        description: defectForm.description.trim(),
        severity: defectForm.severity,
        testCommitHash: defectForm.testCommitHash.trim(),
        idempotencyKey: newIdempotencyKey(),
      });
      setOutcome(
        `state=DEFECT_CREATED defect_id=${created.defect_id} severity=${defectForm.severity} status=${created.status}`,
      );
      setDefectForm({
        ...EMPTY_DEFECT,
        qaNodeTaskId: defectForm.qaNodeTaskId,
        severity: defectForm.severity,
      });
      await refresh();
    } catch (reason: unknown) {
      setError(toAppError(reason, "cid-defect-create"));
    } finally {
      endAction();
    }
  };

  const handleTriage = async () => {
    if (!beginAction()) return;
    setError(null);
    setOutcome(null);
    try {
      if (
        triageForm.defectId.trim().length === 0 ||
        triageForm.targetDevelopmentTaskId.trim().length === 0
      ) {
        fail("defect id and target development task id are required", "cid-triage-form");
        return;
      }
      const triaged = await client.triageDefect({
        defectId: triageForm.defectId.trim(),
        targetDevelopmentTaskId: triageForm.targetDevelopmentTaskId.trim(),
        idempotencyKey: newIdempotencyKey(),
      });
      setOutcome(
        `state=DEFECT_TRIAGED defect_id=${triaged.defect_id} status=${triaged.status} target=${triaged.target_development_task_id ?? ""}`,
      );
      setTriageForm(EMPTY_TRIAGE);
      await refresh();
    } catch (reason: unknown) {
      setError(toAppError(reason, "cid-defect-triage"));
    } finally {
      endAction();
    }
  };

  const handleCreateRework = async () => {
    if (!beginAction()) return;
    setError(null);
    setOutcome(null);
    try {
      if (
        reworkForm.defectId.trim().length === 0 ||
        reworkForm.developmentTaskId.trim().length === 0
      ) {
        fail("defect id and development task id are required", "cid-rework-form");
        return;
      }
      const cycle = await client.createReworkCycle({
        defectId: reworkForm.defectId.trim(),
        developmentTaskId: reworkForm.developmentTaskId.trim(),
        idempotencyKey: newIdempotencyKey(),
      });
      setOutcome(
        `state=REWORK_CREATED rework_cycle_id=${cycle.rework_cycle_id} round=${cycle.round_no ?? 1} state=${cycle.state}`,
      );
      setReworkForm(EMPTY_REWORK);
      await refresh();
    } catch (reason: unknown) {
      setError(toAppError(reason, "cid-rework-create"));
    } finally {
      endAction();
    }
  };

  const handleTransition = async (cycle: ReworkCycleView, target: ReworkState) => {
    if (!beginAction()) return;
    setError(null);
    setOutcome(null);
    try {
      const note = resolutionNote.trim();
      const moved = await client.transitionReworkCycle({
        reworkCycleId: cycle.rework_cycle_id,
        targetState: target,
        expectedVersion: cycle.version ?? 1,
        ...(note.length > 0 ? { resolutionNote: note } : {}),
        idempotencyKey: newIdempotencyKey(),
      });
      setOutcome(
        `state=REWORK_${moved.state.toUpperCase()} rework_cycle_id=${moved.rework_cycle_id} version=${moved.version ?? ""}`,
      );
      await refresh();
    } catch (reason: unknown) {
      setError(toAppError(reason, "cid-rework-transition"));
    } finally {
      endAction();
    }
  };

  const defectColumns = [
    { title: "缺陷 ID", dataIndex: "defect_id", key: "defect_id" },
    { title: "状态", dataIndex: "status", key: "status" },
    { title: "级别", dataIndex: "severity", key: "severity" },
    { title: "标题", dataIndex: "title", key: "title" },
    { title: "QA 节点", dataIndex: "qa_node_task_id", key: "qa_node_task_id" },
    {
      title: "目标开发任务",
      dataIndex: "target_development_task_id",
      key: "target_development_task_id",
    },
    { title: "测试提交", dataIndex: "test_commit_hash", key: "test_commit_hash" },
  ];

  const cycleColumns = [
    { title: "返工轮次 ID", dataIndex: "rework_cycle_id", key: "rework_cycle_id" },
    { title: "缺陷", dataIndex: "defect_id", key: "defect_id" },
    { title: "轮次", dataIndex: "round_no", key: "round_no" },
    { title: "状态", dataIndex: "state", key: "state" },
    { title: "版本", dataIndex: "version", key: "version" },
    { title: "执行节点", dataIndex: "execution_node_task_id", key: "execution_node_task_id" },
    {
      title: "QA 重测节点",
      dataIndex: "qa_retest_node_task_id",
      key: "qa_retest_node_task_id",
    },
    { title: "说明", dataIndex: "resolution_note", key: "resolution_note" },
    {
      title: "操作",
      key: "actions",
      render: (_value: unknown, cycle: ReworkCycleView) => (
        <Space wrap>
          {(NEXT_REWORK_STATES[cycle.state] ?? []).map((target) => (
            <Button
              key={target}
              size="small"
              disabled={busy}
              onClick={() => void handleTransition(cycle, target)}
            >
              {`推进返工 ${cycle.rework_cycle_id} ${target}`}
            </Button>
          ))}
        </Space>
      ),
    },
  ];

  return (
    <section aria-label="缺陷与返工" className="maestro-page">
      <Typography.Title level={4}>缺陷与返工</Typography.Title>
      <Typography.Paragraph type="secondary">
        M3 D3 · 缺陷来自真实 <code>defect.create/list/get/triage</code>；返工轮次来自真实{" "}
        <code>rework.createCycle/list/get/transition</code>，按有界状态机推进并带版本乐观并发。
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

      <Card className="mv-card" title="登记缺陷" style={{ marginBottom: 16 }}>
        <Space direction="vertical" style={{ width: "100%" }}>
          <Input
            aria-label="QA 节点任务 ID"
            placeholder="QA 节点任务 ID（qa_node_task_id）"
            value={defectForm.qaNodeTaskId}
            autoCapitalize="off"
            autoCorrect="off"
            spellCheck={false}
            onChange={(event) =>
              setDefectForm({ ...defectForm, qaNodeTaskId: event.target.value })
            }
          />
          <Input
            aria-label="缺陷标题"
            placeholder="缺陷标题（title）"
            value={defectForm.title}
            onChange={(event) => setDefectForm({ ...defectForm, title: event.target.value })}
          />
          <Input
            aria-label="缺陷描述"
            placeholder="缺陷描述（description）"
            value={defectForm.description}
            onChange={(event) =>
              setDefectForm({ ...defectForm, description: event.target.value })
            }
          />
          <Input
            aria-label="严重级别"
            placeholder="严重级别（blocker/critical/major/minor/trivial）"
            value={defectForm.severity}
            autoCapitalize="off"
            autoCorrect="off"
            spellCheck={false}
            onChange={(event) =>
              setDefectForm({
                ...defectForm,
                severity: event.target.value as DefectSeverity,
              })
            }
          />
          <Input
            aria-label="测试提交哈希"
            placeholder="测试提交哈希（test_commit_hash）"
            value={defectForm.testCommitHash}
            autoCapitalize="off"
            autoCorrect="off"
            spellCheck={false}
            onChange={(event) =>
              setDefectForm({ ...defectForm, testCommitHash: event.target.value })
            }
          />
          <Space>
            <Button
              type="primary"
              disabled={busy}
              onClick={() => void handleCreateDefect()}
            >
              登记缺陷
            </Button>
            <Button disabled={busy} onClick={() => void handleRefresh()}>
              刷新缺陷与返工
            </Button>
          </Space>
        </Space>
      </Card>

      <Card className="mv-card" title="分诊缺陷" style={{ marginBottom: 16 }}>
        <Space direction="vertical" style={{ width: "100%" }}>
          <Input
            aria-label="分诊缺陷 ID"
            placeholder="缺陷 ID（defect_id）"
            value={triageForm.defectId}
            autoCapitalize="off"
            autoCorrect="off"
            spellCheck={false}
            onChange={(event) =>
              setTriageForm({ ...triageForm, defectId: event.target.value })
            }
          />
          <Input
            aria-label="分诊目标开发任务 ID"
            placeholder="目标开发任务 ID（target_development_task_id）"
            value={triageForm.targetDevelopmentTaskId}
            autoCapitalize="off"
            autoCorrect="off"
            spellCheck={false}
            onChange={(event) =>
              setTriageForm({
                ...triageForm,
                targetDevelopmentTaskId: event.target.value,
              })
            }
          />
          <Button type="primary" disabled={busy} onClick={() => void handleTriage()}>
            分诊缺陷
          </Button>
        </Space>
      </Card>

      <Card className="mv-card" title={`缺陷列表（${defects.length}）`} style={{ marginBottom: 16 }}>
        <Table
          rowKey="defect_id"
          dataSource={defects}
          columns={defectColumns}
          pagination={false}
        />
      </Card>

      <Card className="mv-card" title="创建返工轮次" style={{ marginBottom: 16 }}>
        <Space direction="vertical" style={{ width: "100%" }}>
          <Input
            aria-label="返工缺陷 ID"
            placeholder="缺陷 ID（defect_id）"
            value={reworkForm.defectId}
            autoCapitalize="off"
            autoCorrect="off"
            spellCheck={false}
            onChange={(event) =>
              setReworkForm({ ...reworkForm, defectId: event.target.value })
            }
          />
          <Input
            aria-label="返工开发任务 ID"
            placeholder="开发任务 ID（development_task_id）"
            value={reworkForm.developmentTaskId}
            autoCapitalize="off"
            autoCorrect="off"
            spellCheck={false}
            onChange={(event) =>
              setReworkForm({ ...reworkForm, developmentTaskId: event.target.value })
            }
          />
          <Button type="primary" disabled={busy} onClick={() => void handleCreateRework()}>
            创建返工
          </Button>
        </Space>
      </Card>

      <Card className="mv-card" title={`返工轮次列表（${cycles.length}）`}>
        <Space direction="vertical" style={{ width: "100%", marginBottom: 16 }}>
          <Input
            aria-label="返工说明"
            placeholder="返工说明（resolution_note，accepted_risk 必填）"
            value={resolutionNote}
            onChange={(event) => setResolutionNote(event.target.value)}
          />
        </Space>
        <Table
          rowKey="rework_cycle_id"
          dataSource={cycles}
          columns={cycleColumns}
          pagination={false}
        />
      </Card>
    </section>
  );
}
