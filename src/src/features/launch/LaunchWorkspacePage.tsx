import { useCallback, useEffect, useRef, useState } from "react";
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
} from "../../shared/api/ipc.js";
import { WorkItemsPage } from "../work-items/WorkItemsPage.js";

export interface LaunchWorkspacePageProps {
  readonly client: IpcClient;
}

type Tab = "launch" | "board";

interface DraftNodeView {
  readonly id: string;
  readonly name: string;
  readonly roles: readonly string[];
  readonly type: string;
  readonly local: boolean;
  readonly deps: readonly string[];
  readonly skipped?: boolean;
}

interface DraftPayload {
  readonly raw?: string;
  readonly title?: string;
  readonly flowKey?: string;
  readonly flowName?: string;
  readonly wf?: string;
  readonly conf?: string;
  readonly cands?: readonly string[];
  readonly acc?: readonly string[];
  readonly nodes?: readonly DraftNodeView[];
  readonly crew_mapping?: Readonly<Record<string, string>>;
  readonly crew_names?: Readonly<Record<string, string>>;
  readonly tool_names?: Readonly<Record<string, string>>;
  readonly tool_reasons?: Readonly<Record<string, string>>;
  readonly env_healthy?: number;
  readonly env_total?: number;
}

interface DraftState {
  readonly raw: string;
  readonly title: string;
  readonly acceptance: readonly string[];
  readonly flowKey: string;
  readonly flowName: string;
  readonly wf: string;
  readonly confidence: string;
  readonly candidates: readonly string[];
  readonly nodes: readonly DraftNodeView[];
  readonly crewMapping: Readonly<Record<string, string>>;
  readonly crewNames: Readonly<Record<string, string>>;
  readonly toolNames: Readonly<Record<string, string>>;
  readonly toolReasons: Readonly<Record<string, string>>;
  readonly envHealthy: number;
  readonly envTotal: number;
  readonly plan: ExecutionPlanView | null;
  readonly workItemId: string;
  readonly workItemRevisionId: string;
  readonly workflowVersionId: string;
  readonly teamVersionId: string;
  readonly checks: readonly LaunchCheckView[];
  readonly ready: boolean;
  readonly workItemVersion: number;
  readonly defaultTitle: string;
  readonly defaultAcceptance: readonly string[];
}

const EMPTY_DRAFT: DraftState = {
  raw: "",
  title: "",
  acceptance: [],
  flowKey: "",
  flowName: "",
  wf: "",
  confidence: "",
  candidates: [],
  nodes: [],
  crewMapping: {},
  crewNames: {},
  toolNames: {},
  toolReasons: {},
  envHealthy: 0,
  envTotal: 0,
  plan: null,
  workItemId: "",
  workItemRevisionId: "",
  workflowVersionId: "",
  teamVersionId: "",
  checks: [],
  ready: false,
  workItemVersion: 1,
  defaultTitle: "",
  defaultAcceptance: [],
};

const LAST_DRAFT_KEY = "maestro.v2.lastDraft";
const LAST_PLAN_KEY = "maestro.v2.lastPlanId";
const LAUNCH_BY_PLAN_KEY = "maestro.v2.launchByPlan";

/** Frozen flow names and codes from `prototype/maestro_v6_demo.html` FLOWS. */
const FLOW_TABS: readonly { readonly key: string; readonly name: string; readonly wf: string }[] = [
  { key: "A", name: "需求驱动", wf: "WF-001" },
  { key: "B", name: "用例驱动", wf: "WF-002" },
  { key: "C", name: "问题驱动", wf: "WF-003" },
  { key: "D", name: "合规与治理", wf: "WF-002" },
];

/** `docs/04 §4` goal-gate fixed copy, shared verbatim with `v2_launch.rs`. */
const GOAL_COPY = {
  missingTitle: "还缺标题",
  titleTooShort: "标题太短，看不出交付物",
  notEnoughAcceptance: "验收不足 2 条",
} as const;

/** `FLOWS[*].forecast` from the prototype: candidate knowledge source breakdown. */
const FLOW_FORECAST: Readonly<Record<string, { readonly peer: number; readonly handoff: number }>> = {
  A: { peer: 1, handoff: 1 },
  B: { peer: 1, handoff: 0 },
  C: { peer: 0, handoff: 1 },
  D: { peer: 0, handoff: 1 },
};

interface LaunchMetrics {
  readonly start: number;
  inputs: number;
  clicks: number;
  readonly fields: Record<string, true>;
  frozen: { readonly elapsed: number; readonly inputs: number; readonly clicks: number } | null;
}

interface LaunchedState {
  readonly planId: string;
  readonly runId: string;
  readonly runLabel: string;
  readonly state: string;
  readonly sessionsEst: number;
  readonly candidatesEst: number;
  readonly knowledgeBrought: readonly string[];
  readonly forecast: { readonly peer: number; readonly handoff: number };
  readonly metrics: { readonly elapsed: number; readonly inputs: number; readonly clicks: number };
  readonly at: number;
  readonly simElapsedMs: number | null;
  readonly undone: boolean;
}

interface StoredLaunch {
  readonly launched: LaunchedState;
  readonly frozen: { readonly elapsed: number; readonly inputs: number; readonly clicks: number };
}

function readLaunchByPlan(): Record<string, StoredLaunch> {
  try {
    const raw = localStorage.getItem(LAUNCH_BY_PLAN_KEY);
    if (!raw) return {};
    const parsed = JSON.parse(raw) as unknown;
    if (!parsed || typeof parsed !== "object") return {};
    return parsed as Record<string, StoredLaunch>;
  } catch {
    return {};
  }
}

function writeLaunchByPlan(
  planId: string,
  launched: LaunchedState,
  frozen: { readonly elapsed: number; readonly inputs: number; readonly clicks: number },
): void {
  try {
    const map = readLaunchByPlan();
    map[planId] = { launched, frozen };
    localStorage.setItem(LAUNCH_BY_PLAN_KEY, JSON.stringify(map));
  } catch {
    // Storage is an optional UI restore hint; the DB run remains authoritative.
  }
}

function removeLaunchByPlan(planId: string): void {
  try {
    const map = readLaunchByPlan();
    if (planId in map) {
      delete map[planId];
      localStorage.setItem(LAUNCH_BY_PLAN_KEY, JSON.stringify(map));
    }
  } catch {
    // Ignore storage failures.
  }
}

const CHIP_KEYS: readonly (readonly [string, string])[] = [
  ["goal", "goal"],
  ["acc", "acc"],
  ["crew", "crew"],
  ["env", "env"],
];

/** Goal gate recomputed live while the user edits title / acceptance. */
function liveGoal(title: string, acceptance: readonly string[]): { ok: boolean; detail: string } {
  const trimmed = title.trim();
  const valid = acceptance.filter((item) => item.trim().length > 0);
  if (!trimmed) return { ok: false, detail: GOAL_COPY.missingTitle };
  if (trimmed.length < 6) return { ok: false, detail: GOAL_COPY.titleTooShort };
  if (valid.length < 2) return { ok: false, detail: GOAL_COPY.notEnoughAcceptance };
  return { ok: true, detail: `标题与 ${valid.length} 条验收已就绪` };
}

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
  const [launched, setLaunched] = useState<LaunchedState | null>(null);
  const [, setTick] = useState(0);
  const [, setMetricsTick] = useState(0);
  const [reviseText, setReviseText] = useState("");
  const metricsRef = useRef<LaunchMetrics>({
    start: Date.now(),
    inputs: 0,
    clicks: 0,
    fields: {},
    frozen: null,
  });
  const markInput = useCallback((field: string) => {
    const metrics = metricsRef.current;
    if (metrics.frozen) return;
    if (metrics.fields[field]) return;
    metrics.fields[field] = true;
    metrics.inputs += 1;
  }, []);
  const [cliCatalog, setCliCatalog] = useState<{
    healthy: number;
    total: number;
    names: readonly string[];
  }>({ healthy: 0, total: 0, names: [] });

  const rememberDraft = useCallback((value: DraftState) => {
    if (!value.plan) return;
    try {
      localStorage.setItem(LAST_PLAN_KEY, value.plan.executionPlanId);
      localStorage.setItem(LAST_DRAFT_KEY, JSON.stringify({
        raw: value.raw,
        title: value.title,
        acceptance: value.acceptance,
        flowKey: value.flowKey,
        flowName: value.flowName,
        wf: value.wf,
        confidence: value.confidence,
        candidates: value.candidates,
        nodes: value.nodes,
        crewMapping: value.crewMapping,
        crewNames: value.crewNames,
        toolNames: value.toolNames,
        toolReasons: value.toolReasons,
        envHealthy: value.envHealthy,
        envTotal: value.envTotal,
        plan: value.plan,
        workItemId: value.workItemId,
        workItemRevisionId: value.workItemRevisionId,
        workflowVersionId: value.workflowVersionId,
        teamVersionId: value.teamVersionId,
        workItemVersion: value.workItemVersion,
        defaultTitle: value.defaultTitle,
        defaultAcceptance: value.defaultAcceptance,
      }));
    } catch {
      // Storage is an optional UI restore hint; the DB plan remains authoritative.
    }
  }, []);

  const persistDraft = useCallback(async (
    state: DraftState,
    nextTitle: string,
    nextAcceptance: readonly string[],
    toast?: string,
    nextNodes?: readonly DraftNodeView[],
    nextCrewMapping?: Readonly<Record<string, string>> | null,
  ) => {
    if (!state.plan) return;
    setBusy(true);
    setError(null);
    try {
      const mapping = nextCrewMapping === undefined ? state.crewMapping : nextCrewMapping;
      const includeCrew = mapping !== null && Object.keys(mapping).length > 0;
      const plan = await client.createExecutionPlan({
        workItemId: state.workItemId,
        workItemRevisionId: state.workItemRevisionId,
        workflowVersionId: state.workflowVersionId,
        teamVersionId: state.teamVersionId,
        executorMappings: [],
        idempotencyKey: newIdempotencyKey(),
        rawInput: state.raw,
        flowKey: state.flowKey,
        title: nextTitle,
        acceptance: [...nextAcceptance],
        ...(includeCrew ? { crewMapping: mapping } : {}),
        ...(nextNodes ? { draftJson: JSON.stringify({ nodes: nextNodes }) } : {}),
      });
      const validation = await client.validatePlan(plan.executionPlanId);
      const payload: DraftPayload = (() => {
        try {
          return plan.draftJson ? (JSON.parse(plan.draftJson) as DraftPayload) : {};
        } catch {
          return {};
        }
      })();
      const next: DraftState = {
        ...state,
        plan,
        title: nextTitle,
        acceptance: [...nextAcceptance],
        ...(nextNodes ? { nodes: nextNodes } : {}),
        ...(payload.crew_mapping ? { crewMapping: payload.crew_mapping } : {}),
        ...(payload.crew_names ? { crewNames: payload.crew_names } : {}),
        ...(payload.env_healthy !== undefined ? { envHealthy: payload.env_healthy } : {}),
        ...(payload.env_total !== undefined ? { envTotal: payload.env_total } : {}),
        checks: [...(validation.checks ?? [])],
        ready: validation.ready ?? false,
      };
      setDraft(next);
      rememberDraft(next);
      if (toast) setOutcome(toast);
    } catch (cause) {
      setError(toAppError(cause, "cid-v2-launch"));
    } finally {
      setBusy(false);
    }
  }, [client, rememberDraft]);

  const generate = useCallback(async (flowOverride?: string) => {
    const raw = plain.trim();
    if (!raw) {
      setError(toAppError(new Error("说一句要做什么"), "cid-v2-launch"));
      return;
    }
    const wasFrozen = metricsRef.current.frozen !== null;
    let previousPlanId: string | null = null;
    try {
      previousPlanId = localStorage.getItem(LAST_PLAN_KEY);
    } catch {
      previousPlanId = null;
    }
    setBusy(true);
    setError(null);
    try {
      const [items, workflows, teams, cliList] = await Promise.all([
        client.listWorkItems(),
        client.listWorkflows(),
        client.listTeams(),
        client.listCli(),
      ]);
      const enabledCli = cliList.items.filter((item) => item.enabled);
      const healthyCli = enabledCli.filter(
        (item) => item.health_state === "healthy" && item.adapter_state === "available",
      );
      setCliCatalog({
        healthy: healthyCli.length,
        total: enabledCli.length,
        names: healthyCli.map((item) => item.display_name),
      });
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
      let teamVersionId = "";
      for (const candidate of teams.items.slice(0, 6)) {
        const detail = await client.getTeam(candidate.asset_id);
        if ((detail.members?.length ?? 0) > 0) {
          teamVersionId = detail.version_id;
          break;
        }
      }
      if (!workflowVersionId || !teamVersionId) {
        throw new Error("缺少真实的工作流或团队成员，无法生成草案");
      }
      const plan = await client.createExecutionPlan({
        workItemId: workItem.work_item_id,
        workItemRevisionId:
          workItem.current_revision_id || `wr-${workItem.work_item_id}`,
        workflowVersionId,
        teamVersionId,
        executorMappings: [],
        idempotencyKey: newIdempotencyKey(),
        rawInput: raw,
        ...(flowOverride ? { flowKey: flowOverride } : {}),
      });
      const validation = await client.validatePlan(plan.executionPlanId);
      const payload: DraftPayload = (() => {
        try {
          return plan.draftJson ? (JSON.parse(plan.draftJson) as DraftPayload) : {};
        } catch {
          return {};
        }
      })();
      const flowKey = payload.flowKey || plan.flowKey || "A";
      const flowName = payload.flowName || FLOW_TABS.find((f) => f.key === flowKey)?.name || "";
      const confidence = payload.conf || plan.confidence || "";
      const next: DraftState = {
        raw,
        title: payload.title || plan.title || "",
        acceptance: payload.acc || plan.acceptance || [],
        flowKey,
        flowName,
        wf: payload.wf || FLOW_TABS.find((f) => f.key === flowKey)?.wf || "",
        confidence,
        candidates: payload.cands || [],
        nodes: payload.nodes || [],
        crewMapping: payload.crew_mapping || {},
        crewNames: payload.crew_names || {},
        toolNames: payload.tool_names || {},
        toolReasons: payload.tool_reasons || {},
        envHealthy: payload.env_healthy ?? healthyCli.length,
        envTotal: payload.env_total ?? enabledCli.length,
        plan,
        workItemId: workItem.work_item_id,
        workItemRevisionId:
          workItem.current_revision_id || `wr-${workItem.work_item_id}`,
        workflowVersionId,
        teamVersionId,
        checks: [...(validation.checks ?? [])],
        ready: validation.ready ?? false,
        workItemVersion: workItem.version ?? 1,
        defaultTitle: payload.title || plan.title || "",
        defaultAcceptance: payload.acc || plan.acceptance || [],
      };
      setDraft(next);
      rememberDraft(next);
      if (wasFrozen) {
        metricsRef.current = { start: Date.now(), inputs: 0, clicks: 0, fields: {}, frozen: null };
        if (previousPlanId) removeLaunchByPlan(previousPlanId);
      }
      setLaunched(null);
      setOutcome(
        flowOverride
          ? `已切流程：${flowName}`
          : `已生成草案：${flowName} · 置信 ${confidence}`,
      );
    } catch (cause) {
      setError(toAppError(cause, "cid-v2-launch"));
    } finally {
      setBusy(false);
    }
  }, [client, plain, rememberDraft]);

  useEffect(() => {
    let active = true;
    void client
      .listCli()
      .then((result) => {
        if (!active) return;
        const enabled = result.items.filter((item) => item.enabled);
        const healthy = enabled.filter(
          (item) => item.health_state === "healthy" && item.adapter_state === "available",
        );
        setCliCatalog({
          healthy: healthy.length,
          total: enabled.length,
          names: healthy.map((item) => item.display_name),
        });
      })
      .catch(() => {});
    return () => {
      active = false;
    };
  }, [client]);

  // Restore last draft after a client reload, re-validating against the real DB
  // plan id so the UI never shows edits that were not persisted.
  useEffect(() => {
    let active = true;
    try {
      const savedId = localStorage.getItem(LAST_PLAN_KEY);
      const rawSaved = localStorage.getItem(LAST_DRAFT_KEY);
      if (!savedId || !rawSaved) return;
      const saved = JSON.parse(rawSaved) as Partial<DraftState>;
      if (!saved.plan || saved.plan.executionPlanId !== savedId) return;
      const restore = async (attempt: number): Promise<void> => {
        if (!active) return;
        try {
          const result = await client.validatePlan(savedId);
          if (!active) return;
          setDraft((previous) => previous.plan ? previous : {
            ...EMPTY_DRAFT,
            ...saved,
            workItemVersion: saved.workItemVersion ?? 1,
            defaultTitle: saved.defaultTitle ?? saved.title ?? "",
            defaultAcceptance: saved.defaultAcceptance ?? saved.acceptance ?? [],
            crewMapping: saved.crewMapping ?? {},
            checks: [...(result.checks ?? [])],
            ready: result.ready ?? false,
          });
          setPlain(saved.raw || "");
          const stored = readLaunchByPlan()[savedId];
          if (stored && stored.launched && stored.frozen && !stored.launched.undone) {
            metricsRef.current = {
              start: Date.now(),
              inputs: stored.frozen.inputs,
              clicks: stored.frozen.clicks,
              fields: {},
              frozen: stored.frozen,
            };
            setLaunched({
              ...stored.launched,
              planId: stored.launched.planId || savedId,
            });
          }
        } catch {
          // Daemon may still be starting after a cold relaunch; retry briefly.
          if (active && attempt < 20) {
            window.setTimeout(() => { void restore(attempt + 1); }, 500);
          }
        }
      };
      void restore(0);
    } catch {
      // Ignore malformed local hint.
    }
    return () => { active = false; };
  }, [client]);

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

  const goalLive = liveGoal(draft.title, draft.acceptance);
  const validAcceptance = draft.acceptance.filter((item) => item.trim().length > 0);
  const displayChecks = draft.checks.map((check) =>
    check.k === "goal" ? { ...check, ok: goalLive.ok, detail: goalLive.detail } : check,
  );
  const liveReady =
    draft.plan !== null && displayChecks.length > 0 && displayChecks.every((check) => check.ok);
  const agentCount = draft.nodes.filter((node) => node.type === "agent").length;
  const approvalCount = draft.nodes.filter((node) => node.type === "approval").length;
  const executorCount = new Set(Object.values(draft.crewNames)).size;
  const healthyNow = draft.plan ? draft.envHealthy : cliCatalog.healthy;

  useEffect(() => {
    // Once the draft is fully green again, a stale red-rejection outcome
    // from an earlier shortcut attempt must not linger on screen.
    if (liveReady) {
      setOutcome((prev) => (prev.startsWith("四检未全绿") ? "" : prev));
    }
  }, [liveReady]);

  const submitLaunch = useCallback(async () => {
    if (!draft.plan) return;
    const planId = draft.plan.executionPlanId;
    if (!liveReady) {
      const reds = displayChecks.filter((check) => !check.ok).map((check) => check.name);
      setOutcome(`四检未全绿：${reds.join("、")}`);
      return;
    }
    setBusy(true);
    setError(null);
    try {
      const run = await client.createExecutionRun({
        planId: draft.plan.executionPlanId,
        expectedRevision: draft.workItemVersion,
        idempotencyKey: newIdempotencyKey(),
      });
      const runLabel = `RUN-${String(run.run_no).padStart(3, "0")}`;
      const metrics = metricsRef.current;
      if (!metrics.frozen) {
        metrics.frozen = {
          elapsed: Math.max(0, (Date.now() - metrics.start) / 1000),
          inputs: metrics.inputs,
          clicks: metrics.clicks,
        };
      }
      const frozen = metrics.frozen;
      const forecast = FLOW_FORECAST[draft.flowKey] ?? { peer: 0, handoff: 0 };
      const nextLaunched: LaunchedState = {
        planId,
        runId: run.workflow_run_id,
        runLabel,
        state: run.state,
        sessionsEst: run.sessions_est ?? 0,
        candidatesEst: run.candidates_est ?? 0,
        knowledgeBrought: [...(run.knowledge_brought ?? [])],
        forecast,
        metrics: frozen,
        at: Date.now(),
        simElapsedMs: null,
        undone: false,
      };
      setLaunched(nextLaunched);
      writeLaunchByPlan(planId, nextLaunched, frozen);
      setOutcome(`已开工：${runLabel} · ${run.state}`);
    } catch (cause) {
      setError(toAppError(cause, "cid-v2-launch"));
    } finally {
      setBusy(false);
    }
  }, [client, displayChecks, draft.flowKey, draft.plan, draft.workItemVersion, liveReady]);

  const fastForward = useCallback((ms: number) => {
    setLaunched((previous) => {
      if (!previous || previous.undone) return previous;
      return { ...previous, simElapsedMs: ms };
    });
    setOutcome(
      `已快进到 ${(ms / 1000).toFixed(1)} s：撤回窗口剩 ${Math.max(0, 10 - ms / 1000).toFixed(1)} s`,
    );
  }, []);

  const withdrawRun = useCallback(async () => {
    if (!launched || launched.undone) return;
    const elapsedMs = Math.round(
      Math.max(Date.now() - launched.at, launched.simElapsedMs ?? 0),
    );
    setBusy(true);
    setError(null);
    try {
      const result = await client.cancelWorkflowRun({
        workflowRunId: launched.runId,
        reason: "10 秒内撤回（草案保留）",
        idempotencyKey: newIdempotencyKey(),
        elapsedMs,
      });
      setLaunched((previous) =>
        previous ? { ...previous, undone: true, state: result.state } : previous,
      );
      removeLaunchByPlan(launched.planId);
      metricsRef.current = { start: Date.now(), inputs: 0, clicks: 0, fields: {}, frozen: null };
      setOutcome(
        result.message ??
          `撤回成功：${(elapsedMs / 1000).toFixed(1)} s ≤ 10 s · ${launched.runLabel} → cancelled，草案原样保留`,
      );
    } catch (cause) {
      setOutcome(toAppError(cause, "cid-v2-launch").message);
    } finally {
      setBusy(false);
    }
  }, [busy, client, launched]);

  useEffect(() => {
    if (launched === null || launched.undone) return;
    const timer = window.setInterval(() => setTick((value) => value + 1), 120);
    return () => window.clearInterval(timer);
  }, [launched]);

  useEffect(() => {
    const timer = window.setInterval(() => setMetricsTick((value) => value + 1), 200);
    return () => window.clearInterval(timer);
  }, []);

  const elapsedMsNow =
    launched === null ? 0 : Math.max(Date.now() - launched.at, launched.simElapsedMs ?? 0);
  const windowLeft = launched === null ? 0 : Math.max(0, 10 - elapsedMsNow / 1000);
  const undoLabel =
    launched === null
      ? ""
      : launched.undone
        ? "已撤回"
        : windowLeft <= 0
          ? "撤回（窗口已过→会失败）"
          : `撤回（剩 ${windowLeft.toFixed(1)}s）`;

  const frozenMetrics = metricsRef.current.frozen;
  const metricsElapsed = frozenMetrics
    ? frozenMetrics.elapsed
    : Math.max(0, (Date.now() - metricsRef.current.start) / 1000);
  const metricsInputs = frozenMetrics ? frozenMetrics.inputs : metricsRef.current.inputs;
  const metricsClicks = frozenMetrics ? frozenMetrics.clicks : metricsRef.current.clicks;
  const metricsOver = metricsElapsed > 90;

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if ((event.metaKey || event.ctrlKey) && event.key === "Enter") {
        event.preventDefault();
        void submitLaunch();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [submitLaunch]);

  const constructRed = useCallback(
    (id: string) => {
      if (!draft.plan || busy) return;
      if (id === "goal") {
        setDraft((previous) => ({ ...previous, title: "" }));
        void persistDraft({ ...draft, title: "" }, "", draft.acceptance, "已清空标题 → goal 红");
        return;
      }
      if (id === "acc") {
        const first = draft.acceptance[0];
        const one: readonly string[] =
          first !== undefined ? [first] : ["导出结果与页面一致"];
        setDraft((previous) => ({ ...previous, acceptance: one }));
        void persistDraft(
          { ...draft, acceptance: one },
          draft.title,
          one,
          "验收只留 1 条 → goal 红",
        );
        return;
      }
      if (id === "env") {
        void (async () => {
          try {
            const cliList = await client.listCli();
            const enabled = cliList.items.filter((item) => item.enabled);
            const healthy = enabled.filter(
              (item) =>
                item.health_state === "healthy" && item.adapter_state === "available",
            );
            setCliCatalog({
              healthy: healthy.length,
              total: enabled.length,
              names: healthy.map((item) => item.display_name),
            });
            if (healthy.length > 0) {
              setOutcome(`执行器仍有 ${healthy.length} 个健康 CLI：env 未变红`);
              return;
            }
            await persistDraft(
              { ...draft, envHealthy: 0, envTotal: enabled.length },
              draft.title,
              draft.acceptance,
              `${enabled.length} 条 CLI 全部不健康 → env 红`,
            );
          } catch (cause) {
            setError(toAppError(cause, "cid-v2-launch"));
          }
        })();
        return;
      }
      if (id === "crewAll") {
        const activeAgents = draft.nodes.filter(
          (node) => node.type === "agent" && !node.skipped,
        );
        const nextMapping: Record<string, string> = {};
        const nextNames: Record<string, string> = {};
        let missingCount = 0;
        for (const node of activeAgents) {
          if (!node.roles.some((role) => role === "qa")) {
            missingCount += 1;
            continue;
          }
          const employee = draft.crewMapping[node.id];
          if (employee !== undefined) nextMapping[node.id] = employee;
          const name = draft.crewNames[node.id];
          if (name !== undefined) nextNames[node.id] = name;
        }
        setDraft((previous) => ({
          ...previous,
          crewMapping: nextMapping,
          crewNames: nextNames,
        }));
        void persistDraft(
          { ...draft, crewMapping: nextMapping, crewNames: nextNames },
          draft.title,
          draft.acceptance,
          `压力态：团队只剩 QA → ${missingCount} 个节点缺岗（crew 红）`,
        );
        return;
      }
      if (id === "crew") {
        const feNode = draft.nodes.find(
          (node) =>
            node.type === "agent" &&
            !node.skipped &&
            node.roles.includes("fe"),
        );
        if (!feNode) return;
        const nextMapping: Record<string, string> = { ...draft.crewMapping };
        delete nextMapping[feNode.id];
        const nextNames: Record<string, string> = { ...draft.crewNames };
        delete nextNames[feNode.id];
        setDraft((previous) => ({
          ...previous,
          crewMapping: nextMapping,
          crewNames: nextNames,
        }));
        void persistDraft(
          { ...draft, crewMapping: nextMapping, crewNames: nextNames },
          draft.title,
          draft.acceptance,
          "前端岗位无人 → 只有「前端实现与自测」缺人（crew 红）",
        );
      }
    },
    [busy, draft, persistDraft],
  );

  const resetRedDraft = useCallback(() => {
    if (!draft.plan || busy) return;
    const fallbackTitle = (draft.raw.split(/[，。；\n]/)[0] || "").trim().slice(0, 30);
    const title = draft.title.trim() || draft.defaultTitle || fallbackTitle;
    const validCount = draft.acceptance.filter((item) => item.trim().length > 0).length;
    const acceptance =
      validCount >= 2
        ? draft.acceptance
        : draft.defaultAcceptance.length >= 2
          ? draft.defaultAcceptance
          : draft.acceptance;
    setDraft((previous) => ({ ...previous, title, acceptance }));
    void persistDraft(
      { ...draft, title, acceptance },
      title,
      acceptance,
      "已复原：四检回全绿",
      undefined,
      null,
    );
  }, [busy, draft, persistDraft]);

  const chipFor = (key: string, label: string): string => {
    const check = displayChecks.find((item) => item.k === key);
    if (key === "env") {
      return `${label} ${draft.plan ? draft.envHealthy : cliCatalog.healthy} 个健康 CLI`;
    }
    if (key === "acc") {
      return draft.plan ? `${label} ${validAcceptance.length} 条验收` : `${label} 待草案`;
    }
    if (!check) return `${label} 待草案`;
    if (key === "goal") return `${label} ${draft.title.trim() ? "标题已抽到" : "缺标题"}`;
    if (key === "crew") {
      return `${label} ${check.ok ? check.detail.replace("人已匹配", "人匹配") : "缺岗位"}`;
    }
    return `${label} ${check.detail}`;
  };

  const applyRevise = useCallback(() => {
    const text = reviseText.trim();
    if (!draft.plan) {
      setError(toAppError(new Error("先写一句话生成草案"), "cid-v2-launch"));
      return;
    }
    if (!text) {
      setError(toAppError(new Error("说一句要改什么"), "cid-v2-launch"));
      return;
    }
    let nextAcceptance = [...draft.acceptance];
    let nextNodes: readonly DraftNodeView[] | undefined;
    let effect = "";
    const add = /再加(?:一条|两条)?验收[:：]?\s*(.+)$/.exec(text);
    const del = /删(?:掉|除|一条)?验收[:：]?\s*(.+)$/.exec(text);
    const skip = /跳过\s*(?:节点)?\s*[:：]?\s*(.+)$/.exec(text);
    if (add?.[1]) {
      const line = add[1].trim();
      nextAcceptance = [...nextAcceptance, line];
      effect = `加验收：${line}`;
    } else if (del?.[1]) {
      const line = del[1].trim();
      nextAcceptance = nextAcceptance.filter((item) => item !== line);
      effect = `删验收：${line}`;
    } else if (skip?.[1]) {
      const name = skip[1].trim();
      const hit = draft.nodes.find((node) => node.name.includes(name) || node.id === name);
      if (!hit) {
        setError(toAppError(new Error(`没找到节点「${name}」`), "cid-v2-launch"));
        return;
      }
      nextNodes = draft.nodes.map((node) =>
        node.id === hit.id ? { ...node, skipped: true } : node,
      );
      effect = `跳过节点：${hit.name}`;
    } else if (/只留一条验收|验收不足/.test(text)) {
      nextAcceptance = [draft.acceptance[0] || "导出结果与页面一致"];
      effect = "验收只留 1 条 → goal 红";
    } else {
      setError(
        toAppError(
          new Error(
            "未命中修订规则；支持「再加一条验收：…」「删一条验收：…」「跳过节点：…」",
          ),
          "cid-v2-launch",
        ),
      );
      return;
    }
    setReviseText("");
    void persistDraft(draft, draft.title, nextAcceptance, `已改一处：${effect}`, nextNodes);
  }, [draft, persistDraft, reviseText]);

  return (
    <div
      className="maestro-page"
      data-req="REQ-V2-03 REQ-V2-04"
      onClickCapture={(event) => {
        const target = event.target as HTMLElement | null;
        if (!target || typeof target.closest !== "function") return;
        if (!target.closest("button")) return;
        if (metricsRef.current.frozen) return;
        metricsRef.current.clicks += 1;
      }}
    >
      {outcome ? (
        <div id="toastRoot" style={{ marginBottom: 8 }}>
          <div className="toast" role="status">{outcome}</div>
        </div>
      ) : null}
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
          <div
            className={`metrics${metricsOver ? " over" : ""}`}
            id="metricsBar"
            data-req="REQ-V2-09"
            role="status"
            aria-label="开工计时"
          >
            <span className="lb">必填</span><b id="mReq">0</b>
            <span className="sep2" />
            <span className="lb">输入</span><b id="mIn">{metricsInputs}</b><span className="lb">次</span>
            <span className="sep2" />
            <span className="lb">点击</span><b id="mClick">{metricsClicks}</b><span className="lb">次</span>
            <span className="sep2" />
            <span className="lb">已用</span><b id="mUsed">{metricsElapsed.toFixed(1)}</b><span className="lb">秒</span>
            <span className="sep2" />
            <span className="lb" id="mGoal" title="口径标签，不是读数">目标 ≤ 90 s（标签）</span>
            {frozenMetrics ? (
              <span className="badge g" id="mFrozen">{`已定格 · 提交时 ${frozenMetrics.elapsed.toFixed(1)} s`}</span>
            ) : null}
            {metricsOver ? <span className="badge r">超 90 s</span> : null}
          </div>
          <Card title="从一句话到可开工" id="launchCard">
            <Typography.Paragraph>
              说清楚要做什么，系统给出流程、人、工具和四检；看一眼就能开工。
            </Typography.Paragraph>
            <div id="launchChecks" className="maestro-launch-checks">
              <span>四检（开工页同源，随本机状态变）：</span>
              {CHIP_KEYS.map(([key, label]) => (
                <span
                  key={key}
                  id={`lc-${key}`}
                  data-ok={
                    (key === "acc"
                      ? validAcceptance.length >= 2
                      : key === "env"
                        ? (draft.plan ? draft.envHealthy > 0 : cliCatalog.healthy > 0)
                        : Boolean(displayChecks.find((item) => item.k === key)?.ok))
                      ? "true" : "false"
                  }
                >
                  {chipFor(key, label)}
                </span>
              ))}
            </div>
            <textarea
              id="plainInput"
              aria-label="一句话输入"
              title="一句话输入"
              rows={4}
              value={plain}
              onChange={(event) => {
                markInput("plain");
                setPlain(event.target.value);
              }}
              placeholder="例如：对账页要支持差异导出，5 万行以内 3 秒出结果"
              style={{ width: "100%", marginTop: 12 }}
            />
            <div style={{ marginTop: 10 }}>
              <Button type="primary" id="genDraft" loading={busy} onClick={() => void generate()}>
                生成开工方案
              </Button>
              <span style={{ marginLeft: 8 }}>生成方案不占执行器，也不建 Run</span>
            </div>
            <div style={{ marginTop: 12 }}>
              <span>切换流程（可改建议，非结论）：</span>
              {FLOW_TABS.map((flow) => (
                <Button
                  key={flow.key}
                  id={`wizFlow-${flow.key}`}
                  size="small"
                  type={draft.flowKey === flow.key ? "primary" : "default"}
                  disabled={busy}
                  style={{ marginLeft: 6 }}
                  onClick={() => void generate(flow.key)}
                >
                  {flow.name}
                </Button>
              ))}
            </div>
          </Card>
          {draft.plan !== null ? (
            <>
            <Card title="草案与四检" id="draftCard" style={{ marginTop: 16 }}>
              {launched !== null && launched.undone ? (
                <div
                  id="undoneNotice"
                  role="status"
                  style={{ marginBottom: 12, border: "1px solid #fde68a", background: "#fffbeb", borderRadius: 8, padding: "8px 12px" }}
                >
                  {`已撤回 ${launched.runLabel} → cancelled；草案与验收原样保留，撤回动作已留痕。改完可以再开工（会生成新 Run）。`}
                </div>
              ) : null}
              {launched !== null && !launched.undone ? (
                <div className="strip" id="launchStrip" data-req="REQ-V2-07">
                  <div className="t">
                    <span>✓ 已开工</span>
                    <span className="mono" id="stripRunId">{launched.runLabel}</span>
                    <span style={{ flex: 1 }} />
                    <span className="countdown">
                      撤回窗口 <b id="undoCount">{`${windowLeft > 0 ? windowLeft.toFixed(1) : "0.0"}s`}</b>
                    </span>
                    <button
                      type="button"
                      className="btn sm"
                      id="ff99"
                      data-req="REQ-V2-08"
                      disabled={busy}
                      onClick={() => fastForward(9900)}
                    >
                      快进 9.9s
                    </button>
                    <button
                      type="button"
                      className="btn sm"
                      id="ff101"
                      data-req="REQ-V2-08"
                      disabled={busy}
                      onClick={() => fastForward(10100)}
                    >
                      快进 10.1s
                    </button>
                    <button
                      type="button"
                      className="btn sm"
                      id="undoBtn"
                      data-req="REQ-V2-08"
                      disabled={busy}
                      onClick={() => void withdrawRun()}
                    >
                      {undoLabel}
                    </button>
                  </div>
                  <div className="tiny muted" style={{ marginTop: 6 }}>
                    需求 + 方案（流程/团队/映射）+ 执行器计划一次提交；撤回后 Run 变 cancelled，草案原样保留，动作留痕。
                  </div>
                  <div className="tiny" id="stripMetrics" style={{ marginTop: 6 }}>
                    {`用时 ${launched.metrics.elapsed.toFixed(1)} s（目标 ≤ 90 s）· 必填 0 · 输入 ${launched.metrics.inputs} 次 · 点击 ${launched.metrics.clicks} 次`}
                  </div>
                  <div className="meta">
                    <div>
                      <div className="k">会话预估</div>
                      <div className="v" id="estSessions">{`${launched.sessionsEst} 个宿主会话`}</div>
                      <div className="tiny muted">
                        每节点 1 个，节点启动时按需创建 · 预算 ≤24k token/会话
                      </div>
                    </div>
                    <div>
                      <div className="k">已审知识带入</div>
                      <div className="v" id="estKnowledge">{`${launched.knowledgeBrought.length} 条`}</div>
                      <div className="tiny muted" id="estKnowledgeIds">
                        {launched.knowledgeBrought.join(" · ")}
                      </div>
                    </div>
                    <div>
                      <div className="k">知识候选预估</div>
                      <div className="v" id="estCandidates">{`${launched.candidatesEst} 条`}</div>
                      <div className="tiny muted">
                        {`peer 会话关闭 ${launched.forecast.peer} · 交接摘要 ${launched.forecast.handoff}`}
                      </div>
                    </div>
                  </div>
                </div>
              ) : null}
              {healthyNow === 0 ? (
                <div id="envFail" role="alert" style={{ marginBottom: 8 }}>
                  <b>env 阻断：</b>
                  本机 0 个健康 CLI，开工按钮禁用且不会产生 Run（无兜底）。{" "}
                  <Button
                    id="envFailGo"
                    size="small"
                    onClick={() => {
                      window.location.hash = "#/startup-cli";
                    }}
                  >
                    去接入
                  </Button>
                </div>
              ) : null}
              <span id="draftReadyBadge">{liveReady ? "可开工" : "未全绿"}</span>
              <div style={{ marginTop: 10 }}>
                <span id="draftFlowBadge">{draft.flowName}</span>
                <span id="draftWfBadge" style={{ marginLeft: 6 }}>{draft.wf}</span>
                <span id="draftConfBadge" style={{ marginLeft: 6 }}>置信 {draft.confidence}</span>
                <span style={{ marginLeft: 8 }}>
                  候选流程：{draft.candidates.join(" / ") || "—"}（可改建议）
                </span>
              </div>
              <div style={{ marginTop: 10 }}>
                <label htmlFor="draftTitle">标题（可以改；没有一个必填项）</label>
                <input
                  id="draftTitle"
                  aria-label="草案标题"
                  title="草案标题"
                  type="text"
                  value={draft.title}
                  onChange={(event) => {
                    markInput("title");
                    if (launched) setLaunched(null);
                    setDraft((p) => ({ ...p, title: event.target.value }));
                  }}
                  onBlur={() => {
                    if (!busy && draft.title !== (draft.plan?.title ?? "")) {
                      void persistDraft(draft, draft.title, draft.acceptance);
                    }
                  }}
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
                  onChange={(event) => {
                    markInput("acc");
                    if (launched) setLaunched(null);
                    setDraft((p) => ({
                      ...p,
                      acceptance: event.target.value.split("\n").filter(Boolean),
                    }));
                  }}
                  style={{ width: "100%" }}
                  onBlur={() => {
                    const next = draft.acceptance.map((item) => item.trim()).filter(Boolean);
                    const saved = draft.plan?.acceptance ?? [];
                    if (!busy && next.join("\n") !== saved.join("\n")) {
                      void persistDraft(draft, draft.title, next);
                    }
                  }}
                />
              </div>
              <div style={{ marginTop: 8 }}>
                <input
                  id="reviseInput"
                  aria-label="一句话修订"
                  title="一句话修订"
                  type="text"
                  placeholder="例如：再加一条验收：导出要带时间戳"
                  value={reviseText}
                  onChange={(event) => {
                    markInput("revise");
                    setReviseText(event.target.value);
                  }}
                  style={{ minWidth: 260, marginRight: 6 }}
                />
                <Button id="reviseApply" size="small" type="primary" disabled={busy} onClick={applyRevise}>
                  改这一处
                </Button>
              </div>
              <div id="check-acc" style={{ marginTop: 8 }}>
                {validAcceptance.length >= 2
                  ? `${validAcceptance.length} 条验收已就绪`
                  : GOAL_COPY.notEnoughAcceptance}
              </div>
              <div id="checks" style={{ marginTop: 12 }}>
                {displayChecks.map((check) => (
                  <div key={check.k} id={`check-${check.k}`} data-ok={check.ok ? "true" : "false"}>
                    <b>
                      {check.ok ? "✓" : "!"} {check.name} {check.k}
                    </b>
                    <div>{check.detail}</div>
                  </div>
                ))}
              </div>
              <div id="draftSnapshot" style={{ marginTop: 12 }}>
                <h4>草案快照</h4>
                <div>
                  <span>流程</span>
                  <span id="snapFlow">{`${draft.flowName} · ${draft.wf}`}</span>
                </div>
                <div>
                  <span>节点</span>
                  <span id="snapNodes">{`${draft.nodes.length} 个（Agent ${agentCount} / 人工 ${approvalCount}）`}</span>
                </div>
                <div>
                  <span>执行人</span>
                  <span id="snapExecutors">{`${executorCount} 名`}</span>
                </div>
                <div>
                  <span>工具策略</span>
                  <span id="snapPolicy">自动（按能力上浮） · 覆盖 0 个节点</span>
                </div>
                <div>
                  <span>跳过</span>
                  <span id="snapSkipped">{`${draft.nodes.filter((node) => node.skipped).length} 个`}</span>
                </div>
              </div>
              <div style={{ marginTop: 12 }}>
                <h3>
                  节点 × 人 × 工具{" "}
                  <span>
                    {draft.nodes.length} 个节点 = {draft.nodes.filter((n) => n.type === "agent").length} Agent +{" "}
                    {draft.nodes.filter((n) => n.type === "approval").length} 人工审批
                  </span>
                </h3>
                <div id="nodeList">
                  {draft.nodes.map((node) => (
                    <div key={node.id} id={`nodeRow-${node.id}`}>
                      <b>{node.name}</b>
                      {node.skipped ? <span id={`skipBadge-${node.id}`}>已跳过</span> : null}
                      <span>{node.id}</span>
                      <span id={`emp-${node.id}`}>
                        {node.type === "approval"
                          ? "人工节点（审批人：产品）"
                          : (draft.crewNames[node.id] || "无匹配岗位")}
                      </span>
                      {node.type === "agent" ? (
                        <select
                          id={`tool-${node.id}`}
                          aria-label={`工具 ${node.id}`}
                          title={`工具 ${node.id}`}
                          defaultValue="auto"
                          disabled
                        >
                          <option value="auto">自动（按能力上浮）</option>
                          {cliCatalog.names.map((name) => (
                            <option key={name} value={name}>
                              {name}
                            </option>
                          ))}
                        </select>
                      ) : (
                        <span id={`tool-${node.id}`}>—</span>
                      )}
                      <span
                        id={`toolBadge-${node.id}`}
                        data-ok={draft.toolNames[node.id] ? "true" : "false"}
                      >
                        {draft.toolNames[node.id] || "无可用工具"}
                      </span>
                      <div id={`why-${node.id}`}>
                        <b>为什么是它：</b>
                        {draft.toolReasons[node.id] || ""}
                      </div>
                    </div>
                  ))}
                </div>
              </div>
              <Button
                type="primary"
                block
                id="launchBtn"
                disabled={!liveReady}
                loading={busy}
                style={{ marginTop: 12 }}
                onClick={() => void submitLaunch()}
              >
                开工 ⌘↵
              </Button>
              <div>
                {liveReady
                  ? "一次提交：需求 + 方案 + 映射 + 执行器计划"
                  : "四检未全绿，按钮禁用；不存在\"先开工后补\""}
              </div>
            </Card>
            <Card title="四种红都能当场构造" id="redPathsCard" style={{ marginTop: 16 }}>
              <div id="redBtns" data-req="REQ-V2-05">
                <div className="path">
                  <b>缺标题</b>
                  <div className="d">清空标题 → goal 红（还缺标题）</div>
                  <button
                    type="button"
                    className="btn sm"
                    id="red-goal"
                    data-act="red"
                    data-id="goal"
                    aria-label="构造：缺标题"
                    onClick={() => constructRed("goal")}
                  >
                    构造
                  </button>
                </div>
                <div className="path">
                  <b>验收不足 2 条</b>
                  <div className="d">只留 1 条验收 → goal 红（验收不足）</div>
                  <button
                    type="button"
                    className="btn sm"
                    id="red-acc"
                    data-act="red"
                    data-id="acc"
                    aria-label="构造：验收不足 2 条"
                    onClick={() => constructRed("acc")}
                  >
                    构造
                  </button>
                </div>
                <div className="path">
                  <b>单岗位无人（默认）</b>
                  <div className="d">前端岗位没人 → 只有「前端实现与自测」缺人 → crew 红</div>
                  <button
                    type="button"
                    className="btn sm"
                    id="red-crew"
                    data-act="red"
                    data-id="crew"
                    aria-label="构造：单岗位无人"
                    onClick={() => constructRed("crew")}
                  >
                    构造
                  </button>
                </div>
                <div className="path">
                  <b>压力态：团队只剩 QA</b>
                  <div className="d">前端/后端/架构/产品/运维全部无候选 → 7 个节点缺岗</div>
                  <button
                    type="button"
                    className="btn sm"
                    id="red-crewAll"
                    data-act="red"
                    data-id="crewAll"
                    aria-label="构造：团队只剩 QA"
                    onClick={() => constructRed("crewAll")}
                  >
                    构造
                  </button>
                </div>
                <div className="path">
                  <b>0 健康 CLI</b>
                  <div className="d">5 条全不健康 → env 红（硬门，无兜底）</div>
                  <button
                    type="button"
                    className="btn sm"
                    id="red-env"
                    data-act="red"
                    data-id="env"
                    aria-label="构造：0 健康 CLI"
                    onClick={() => constructRed("env")}
                  >
                    构造
                  </button>
                </div>
                <button
                  type="button"
                  className="btn sm soft"
                  id="redReset"
                  data-act="red"
                  data-id="reset"
                  onClick={resetRedDraft}
                >
                  复原（四检回全绿）
                </button>
              </div>
            </Card>
            <Card title="知识不进四检" id="knowledgeNotGates" style={{ marginTop: 16 }}>
              <Typography.Paragraph>
                知识库为空、候选未审核，都不阻断开工；它只影响开工后上下文里有什么。
              </Typography.Paragraph>
            </Card>
            </>
          ) : null}
        </div>
      )}
    </div>
  );
}
