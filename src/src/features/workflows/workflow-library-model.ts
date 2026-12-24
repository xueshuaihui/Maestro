/**
 * S4-I workflow library pure helpers (P06 / P07 / P11).
 *
 * Kept free of React and IPC so the page, the presentational panels and the
 * component tests share the exact same rules without a DOM or a live client.
 */
import type {
  AppError,
  AssetView,
  BuiltinJobView,
  BuiltinWorkflowView,
  WorkflowNodeView,
} from "../../shared/api/ipc.js";
import {
  BUILTIN_WORKFLOW_CATALOG,
  type BuiltinWorkflowCatalog,
  type BuiltinWorkflowCatalogCheck,
  type BuiltinWorkflowCatalogEscalation,
  type BuiltinWorkflowCatalogGate,
  type BuiltinWorkflowCatalogWorkflow,
} from "./builtin-workflow-data.js";

export type WorkflowTabKey = "p06" | "p07" | "p11" | "p12";

export interface WorkflowBadge {
  readonly label: string;
  readonly tone: "neutral" | "amber" | "green";
}

/** Built-in workflows are read-only templates; non-published states turn amber. */
export function builtinWorkflowBadges(
  workflow: Pick<BuiltinWorkflowView, "workflow_status" | "version_status">,
): readonly WorkflowBadge[] {
  const badges: WorkflowBadge[] = [
    { label: "内置只读", tone: "neutral" },
    { label: "只读", tone: "neutral" },
  ];
  if (workflow.workflow_status !== "published") {
    badges.push({ label: `定义状态：${workflow.workflow_status}`, tone: "amber" });
  }
  if (workflow.version_status !== "published") {
    badges.push({ label: `版本状态：${workflow.version_status}`, tone: "amber" });
  }
  return badges;
}

/** Graceful degradation for a read-only flow that is not adoptable right now. */
export function builtinWorkflowAdoptable(
  workflow: Pick<BuiltinWorkflowView, "workflow_status" | "version_status">,
): boolean {
  return workflow.workflow_status === "published" && workflow.version_status === "published";
}

export interface NodeTypeCounts {
  readonly total: number;
  readonly agent: number;
  readonly human: number;
  readonly other: number;
}

/** Count agent vs human nodes for the P06 card summary. */
export function nodeTypeCounts(
  nodes: readonly Pick<WorkflowNodeView, "node_type">[],
): NodeTypeCounts {
  let agent = 0;
  let human = 0;
  let other = 0;
  for (const node of nodes) {
    if (node.node_type === "agent_task") agent += 1;
    else if (node.node_type === "human_task" || node.node_type === "approval") human += 1;
    else other += 1;
  }
  return { total: nodes.length, agent, human, other };
}

/** Gate option badges read from the real `gate_options` object. */
export function gateOptionBadges(
  workflow: Pick<BuiltinWorkflowView, "gate_options">,
  gateId: string,
): readonly WorkflowBadge[] {
  const raw = workflow.gate_options[gateId];
  if (typeof raw !== "object" || raw === null) return [];
  const option = raw as Record<string, unknown>;
  const badges: WorkflowBadge[] = [];
  if (option["optional"] === true) badges.push({ label: "可选门禁", tone: "amber" });
  if (option["croppable"] === true) badges.push({ label: "可裁剪", tone: "amber" });
  return badges;
}

/** Parse `builtin:<job_key>:v<n>` into `job_key`, else null. */
export function jobKeyFromRoleVersion(roleVersionId: string | null | undefined): string | null {
  if (typeof roleVersionId !== "string") return null;
  const match = /^builtin:([a-z0-9_]+):v\d+$/.exec(roleVersionId.trim());
  return match === null ? null : (match[1] ?? null);
}

/** Daemon disconnect is the only code family that turns pages into offline mode. */
export function isDaemonDisconnected(error: AppError | null): boolean {
  if (error === null) return false;
  return error.code === "DAEMON_UNAVAILABLE" || error.code === "IPC_UNAVAILABLE";
}

/** Permission denied is a distinct state from read-only (TC-136.S05). */
export function isPermissionDenied(error: AppError | null): boolean {
  if (error === null) return false;
  return /PERMISSION|FORBIDDEN|UNAUTHORIZED/i.test(error.code);
}

/** TC-112.S03 Conflict: conflict-class errors get their own banner, keeping local input. */
export function isConflictError(error: AppError | null): boolean {
  if (error === null) return false;
  return /CONFLICT/i.test(error.code) || /already exists|already published|同名/i.test(error.message);
}

/** True when an asset row is a seeded built-in template. */
export function isBuiltinAsset(asset: Pick<AssetView, "asset_id" | "builtin_key">): boolean {
  if (asset.asset_id.startsWith("builtin:")) return true;
  return typeof asset.builtin_key === "string" && asset.builtin_key.length > 0;
}

/** Visible source label for a workflow row (never invents state). */
export function workflowSourceLabel(
  asset: Pick<AssetView, "asset_id" | "builtin_key" | "status">,
): string {
  if (isBuiltinAsset(asset)) return "内置流程（只读）";
  return asset.status === "published" ? "用户已发布" : "用户草稿";
}

/** Map raw status to the visible label. */
export function workflowStatusLabel(status: string): string {
  switch (status) {
    case "draft":
      return "未发布（草稿）";
    case "published":
      return "已发布";
    case "deprecated":
      return "已停用";
    case "retired":
      return "已退役";
    default:
      return status;
  }
}

/** Visible label for the projected node role state (`ready` / `blocked` / `unassigned`). */
export function roleStateLabel(state: string | undefined): string {
  switch (state) {
    case "ready":
      return "就绪";
    case "blocked":
      return "blocked · 岗位版本不可用";
    case "unassigned":
      return "未绑定岗位版本";
    case "builtin_template":
      return "内置模板";
    default:
      return state ?? "未提供状态";
  }
}

/** A node is blocked when the backend projection says so. */
export function isNodeBlocked(node: Pick<WorkflowNodeView, "role_state">): boolean {
  return node.role_state === "blocked";
}

export interface RoleOption {
  readonly value: string;
  readonly label: string;
  readonly source: "builtin" | "role";
  readonly available: boolean;
}

/**
 * Options for binding a node's `required_role_version_id`: built-in job
 * versions first (`builtin:<job_key>:v1` from `builtinJob.list`), then user
 * published role versions from `role.list` that are not already listed.
 */
export function nodeRoleOptions(
  jobs: readonly BuiltinJobView[],
  roles: readonly AssetView[],
): readonly RoleOption[] {
  const options: RoleOption[] = [];
  const seen = new Set<string>();
  for (const job of jobs) {
    if (seen.has(job.role_version_id)) continue;
    seen.add(job.role_version_id);
    options.push({
      value: job.role_version_id,
      label: `${job.name} · ${job.role_version_id}`,
      source: "builtin",
      available: job.role_status === "published" && job.version_status === "published",
    });
  }
  for (const role of roles) {
    if (isBuiltinAsset(role) || seen.has(role.version_id)) continue;
    if (role.status !== "published") continue;
    seen.add(role.version_id);
    options.push({
      value: role.version_id,
      label: `${role.name ?? role.asset_id} · ${role.version_id}`,
      source: "role",
      available: true,
    });
  }
  return options;
}

/** Resolve the built-in job whose exact version is bound to a node. */
export function findJobForRoleVersion(
  jobs: readonly BuiltinJobView[],
  roleVersionId: string | null | undefined,
): BuiltinJobView | null {
  if (typeof roleVersionId !== "string" || roleVersionId.length === 0) return null;
  return jobs.find((job) => job.role_version_id === roleVersionId) ?? null;
}

/** Count nodes that are blocked by an unavailable role version. */
export function blockedNodeCount(nodes: readonly Pick<WorkflowNodeView, "role_state">[]): number {
  return nodes.filter(isNodeBlocked).length;
}

/** Only draft workflow versions can receive node role bindings or be edited. */
export function draftWorkflowOptions(
  assets: readonly AssetView[],
): readonly AssetView[] {
  return assets.filter((asset) => !isBuiltinAsset(asset) && asset.status === "draft");
}

export interface CatalogTotals {
  readonly workflows: number;
  readonly gates: number;
  readonly checks: number;
  readonly autoChecks: number;
  readonly humanChecks: number;
  readonly vetoes: number;
  readonly vetoItems: number;
  readonly escalations: number;
  readonly capabilities: number;
  readonly metrics: number;
}

/** Pure totals used by the P11 summary chips. */
export function catalogTotals(catalog: BuiltinWorkflowCatalog): CatalogTotals {
  const humanChecks = catalog.checks.filter((check) => check.automation === "human").length;
  const vetoItems = catalog.vetoes.reduce((sum, veto) => sum + veto.items.length, 0);
  return {
    workflows: catalog.workflows.length,
    gates: catalog.gates.length,
    checks: catalog.checks.length,
    autoChecks: catalog.checks.length - humanChecks,
    humanChecks,
    vetoes: catalog.vetoes.length,
    vetoItems,
    escalations: catalog.escalations.length,
    capabilities: catalog.capabilities.length,
    metrics: catalog.metrics.length,
  };
}

/** Checks of one gate in catalog order. */
export function checksForGate(
  catalog: BuiltinWorkflowCatalog,
  gateId: string,
): readonly BuiltinWorkflowCatalogCheck[] {
  return catalog.checks.filter((check) => check.gate_id === gateId);
}

/** Checks that belong to the gates of one workflow (`workflow_key`). */
export function checksForWorkflow(
  catalog: BuiltinWorkflowCatalog,
  workflowKey: string,
): readonly BuiltinWorkflowCatalogCheck[] {
  const workflow = catalog.workflows.find((entry) => entry.workflow_key === workflowKey);
  if (workflow === undefined) return [];
  const gates = new Set(workflow.gates);
  return catalog.checks.filter((check) => gates.has(check.gate_id));
}

/** The workflow that declares a gate, if exactly one does. */
export function workflowsForGate(
  catalog: BuiltinWorkflowCatalog,
  gateId: string,
): readonly BuiltinWorkflowCatalogWorkflow[] {
  return catalog.workflows.filter((workflow) => workflow.gates.includes(gateId));
}

/** Gates in catalog order for the P11 gate table. */
export function catalogGates(catalog: BuiltinWorkflowCatalog): readonly BuiltinWorkflowCatalogGate[] {
  return catalog.gates;
}

/** H1–H17 sheets in numeric order (H1..H17, not lexical). */
export function catalogEscalations(
  catalog: BuiltinWorkflowCatalog,
): readonly BuiltinWorkflowCatalogEscalation[] {
  return [...catalog.escalations].sort((left, right) => {
    const leftNo = Number(left.id.replace(/^H/, ""));
    const rightNo = Number(right.id.replace(/^H/, ""));
    return leftNo - rightNo;
  });
}

/** Visible label for an automation kind. */
export function automationLabel(automation: string): string {
  if (automation === "human") return "人工签署（人签）";
  if (automation === "auto") return "自动判定";
  return automation;
}

/** Visible label for a failure action code using the catalog table. */
export function failureActionLabel(
  catalog: BuiltinWorkflowCatalog,
  code: string,
): string {
  if (code === "conditional") return "conditional（转有条件通过并补件）";
  const action = catalog.failure_actions.find((entry) => entry.code === code);
  return action === undefined ? code : `${action.code} ${action.name}`;
}

/** Human check items with their signing rule, derived from the catalog. */
export function humanChecks(
  catalog: BuiltinWorkflowCatalog,
): readonly BuiltinWorkflowCatalogCheck[] {
  return catalog.checks.filter((check) => check.automation === "human");
}

/** Veto entries bound to one gate. */
export function vetoesForGate(
  catalog: BuiltinWorkflowCatalog,
  gateId: string,
) {
  return catalog.vetoes.filter((veto) => veto.gate_id === gateId);
}

/** Rule name lookup for `rule_ref` rendering. */
export function ruleName(catalog: BuiltinWorkflowCatalog, ruleId: string | null): string | null {
  if (ruleId === null) return null;
  return catalog.rules.find((rule) => rule.id === ruleId)?.name ?? ruleId;
}

/** Default catalog re-exported for panels that do not receive one explicitly. */
export const DEFAULT_CATALOG: BuiltinWorkflowCatalog = BUILTIN_WORKFLOW_CATALOG;
