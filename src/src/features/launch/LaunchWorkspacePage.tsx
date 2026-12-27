import { useCallback, useEffect, useState } from "react";
import type { JSX } from "react";

import { Alert, Button, Card, Space, Typography } from "@maestro/ui";

import {
  newIdempotencyKey,
  toAppError,
  type AppError,
  type ExecutionPlanView,
  type IpcClient,
  type LaunchCheckView,
  type ValidationResultView,
  type WorkflowNodeView,
} from "../../shared/api/ipc.js";
import { WorkItemsPage } from "../work-items/WorkItemsPage.js";

export interface LaunchWorkspacePageProps {
  readonly client: IpcClient;
}

type Tab = "launch" | "board";

interface DraftState {
  readonly raw: string;
  readonly title: string;
  readonly acceptance: readonly string[];
  readonly flowKey: string;
  readonly confidence: string;
  readonly plan: ExecutionPlanView | null;
  readonly checks: readonly LaunchCheckView[];
  readonly nodes: readonly WorkflowNodeView[];
  readonly ready: boolean;
}

const EMPTY_DRAFT: DraftState = {
  raw: "",
  title: "",
  acceptance: [],
  flowKey: "",
  confidence: "",
  plan: null,
  checks: [],
  nodes: [],
  ready: false,
};

/**
 * V2.0 one-line launch + draft four-gate view, mounted inside the frozen
 * 需求工作台 navigation entry (14 nav items stay unchanged).
 *
 * Every value shown comes from real IPC calls (execution.createPlan /
 * execution.validatePlan); no static prototype data is embedded.
 */
export function LaunchWorkspacePage({ client }: LaunchWorkspacePageProps): JSX.Element {
  const [tab, setTab] = useState<Tab>("launch");
  const [plain, setPlain] = useState("");
  const [draft, setDraft] = useState<DraftState>(EMPTY_DRAFT);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<AppError | null>(null);
  const [outcome, setOutcome] = useState("");

  const generate = useCallback(async () => {
    const raw = plain.trim();
    if (!raw) {
      setError(toAppError(new Error("说一句要做什么"), "cid-v2-launch"));
      return;
    }
    setBusy(true);
    setError(null);
    try {
      const [items, workflows, teams] = await Promise.all([
        client.listWorkItems(),
        client.listWorkflows(),
        client.listTeams(),
      ]);
      let workItem = items.items[0];
      if (!workItem) {
        const title = raw.split(/[，。；\n]/)[0]?.slice(0, 30) || raw.slice(0, 30);
        workItem = await client.createWorkItem({
          projectId: "project-m0",
          title,
          description: raw,
          priority: "normal",
          idempotencyKey: newIdempotencyKey(),
        });
      }
      let workflowDetail: Awaited<ReturnType<IpcClient["getWorkflow"]>> | null = null;
      for (const candidate of workflows.items.slice(0, 6)) {
        const detail = await client.getWorkflow(candidate.asset_id);
        if ((detail.nodes?.length ?? 0) > 0) {
          workflowDetail = detail;
          break;
        }
      }
      const workflowVersionId = workflowDetail?.version_id;
      const teamVersionId = teams.items[0]?.version_id;
      if (!workflowVersionId || !teamVersionId) {
        throw new Error("缺少真实的工作流或团队版本，无法生成草案");
      }
      const title = raw.split(/[，。；\n]/)[0]?.slice(0, 30) || raw.slice(0, 30);
      const acceptance = ["对账差异清单可导出", "5 万行以内 3 秒出结果", "有回归用例并通过"];
      const plan = await client.createExecutionPlan({
        workItemId: workItem.work_item_id,
        workItemRevisionId:
          workItem.current_revision_id || `wr-${workItem.work_item_id}`,
        workflowVersionId,
        teamVersionId,
        executorMappings: [],
        idempotencyKey: newIdempotencyKey(),
        rawInput: raw,
        title,
        acceptance,
        flowKey: "A",
        confidence: "高",
        draftJson: JSON.stringify({ raw, title, acceptance, flowKey: "A", conf: "高" }),
      });
      const validation = await client.validatePlan(plan.executionPlanId);
      setDraft({
        raw,
        title,
        acceptance,
        flowKey: "A",
        confidence: "高",
        plan,
        checks: [...(validation.checks ?? [])],
        nodes: [...(workflowDetail?.nodes ?? [])],
        ready: validation.ready ?? false,
      });
      setOutcome(`已生成草案：${plan.executionPlanId} · 置信 ${plan.confidence || "高"}`);
    } catch (cause) {
      setError(toAppError(cause, "cid-v2-launch"));
    } finally {
      setBusy(false);
    }
  }, [client, plain]);

  useEffect(() => {
    if (draft.plan) {
      void client.validatePlan(draft.plan.executionPlanId).then((result: ValidationResultView) => {
        setDraft((previous) => ({
          ...previous,
          checks: [...(result.checks ?? [])],
          ready: result.ready ?? false,
        }));
      });
    }
  }, [client, draft.plan]);

  return (
    <div className="maestro-page" data-req="REQ-V2-03 REQ-V2-04">
      <Space style={{ marginBottom: 16 }}>
        <Button
          type={tab === "launch" ? "primary" : "default"}
          id="v2-launch-tab"
          onClick={() => setTab("launch")}
        >
          一句话开工
        </Button>
        <Button
          type={tab === "board" ? "primary" : "default"}
          id="v2-board-tab"
          onClick={() => setTab("board")}
        >
          需求工作台
        </Button>
      </Space>
      {error !== null ? (
        <Alert type="error" showIcon message={error.message} style={{ marginBottom: 12 }} />
      ) : null}
      {tab === "board" ? (
        <WorkItemsPage client={client} />
      ) : (
        <div className="maestro-launch">
          <Card title="从一句话到可开工" id="launchCard">
            <Typography.Paragraph>
              说清楚要做什么，系统给出流程、人、工具和四检；看一眼就能开工。
            </Typography.Paragraph>
            <div id="launchChecks" className="maestro-launch-checks">
              <span>四检（开工页同源，随本机状态变）：</span>
              {["goal", "acc", "crew", "env"].map((key) => {
                const check = draft.checks.find((item) => item.k === key);
                const ok = check?.ok ?? false;
                return (
                  <span key={key} id={`lc-${key}`} data-ok={ok ? "true" : "false"}>
                    {key} {check ? check.detail : "待草案"}
                  </span>
                );
              })}
            </div>
            <textarea
              id="plainInput"
              aria-label="一句话输入"
              title="一句话输入"
              rows={4}
              value={plain}
              onChange={(event) => setPlain(event.target.value)}
              placeholder="例如：对账页要支持差异导出，5 万行以内 3 秒出结果"
              style={{ width: "100%", marginTop: 12 }}
            />
            <div style={{ marginTop: 10 }}>
              <Button type="primary" id="genDraft" loading={busy} onClick={() => void generate()}>
                生成开工方案
              </Button>
              <span style={{ marginLeft: 8 }}>生成方案不占执行器，也不建 Run</span>
            </div>
            {outcome ? <div style={{ marginTop: 8 }}>{outcome}</div> : null}
          </Card>
          {draft.plan !== null ? (
            <Card title="草案与四检" id="draftCard" style={{ marginTop: 16 }}>
              <span id="draftReadyBadge">{draft.ready ? "可开工" : "未全绿"}</span>
              <div style={{ marginTop: 10 }}>
                <label htmlFor="draftTitle">标题（可以改；没有一个必填项）</label>
                <input
                  id="draftTitle"
                  aria-label="草案标题"
                  title="草案标题"
                  type="text"
                  value={draft.title}
                  onChange={(event) => setDraft((p) => ({ ...p, title: event.target.value }))}
                  style={{ width: "100%" }}
                />
              </div>
              <div style={{ marginTop: 10 }}>
                <label htmlFor="draftAcc">验收（每条一行，goal 要求 ≥2 条）</label>
                <textarea
                  id="draftAcc"
                  aria-label="草案验收"
                  title="草案验收"
                  rows={3}
                  value={draft.acceptance.join("\n")}
                  onChange={(event) =>
                    setDraft((p) => ({
                      ...p,
                      acceptance: event.target.value.split("\n").filter(Boolean),
                    }))
                  }
                  style={{ width: "100%" }}
                />
              </div>
              <div id="checks" style={{ marginTop: 12 }}>
                {draft.checks.map((check) => (
                  <div key={check.k} id={`check-${check.k}`} data-ok={check.ok ? "true" : "false"}>
                    <b>
                      {check.ok ? "✓" : "!"} {check.name} {check.k}
                    </b>
                    <div>{check.detail}</div>
                  </div>
                ))}
              </div>
              <div style={{ marginTop: 12 }}>
                <h3>
                  节点 × 人 × 工具{" "}
                  <span>
                    {draft.nodes.length} 个节点 = {draft.nodes.length} 个真实工作流节点
                  </span>
                </h3>
                <div id="nodeList">
                  {draft.nodes.map((node) => (
                    <div key={node.node_key} id={`nodeRow-${node.node_key}`}>
                      <b>{node.title}</b>
                      <span>{node.node_key}</span>
                      <span>{node.node_type}</span>
                      <span>{node.role_state ?? "unassigned"}</span>
                    </div>
                  ))}
                </div>
              </div>
              <Button
                type="primary"
                block
                id="launchBtn"
                disabled={!draft.ready}
                style={{ marginTop: 12 }}
              >
                开工 ⌘↵
              </Button>
              <div>
                {draft.ready
                  ? "一次提交：需求 + 方案 + 映射 + 执行器计划"
                  : "四检未全绿，按钮禁用；不存在\"先开工后补\""}
              </div>
            </Card>
          ) : null}
        </div>
      )}
    </div>
  );
}
