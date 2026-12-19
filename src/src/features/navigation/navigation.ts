/**
 * The 14 first-level navigation entries from docs/03 §11, in document order.
 * Labels are frozen; routes are stable IDs and never carry business objects.
 */

export interface NavItem {
  readonly id: string;
  readonly label: string;
  readonly path: string;
}

function item(id: string, label: string): NavItem {
  return { id, label, path: `/${id}` };
}

export const NAV_ITEMS: readonly NavItem[] = [
  item("startup-cli", "启动与资源"),
  item("work-items", "需求工作台"),
  item("execution-center", "执行中心"),
  item("teams", "团队库"),
  item("workflows", "工作流库"),
  item("employees", "员工档案"),
  item("roles", "角色库"),
  item("artifacts-events", "产物与事件"),
  item("projects", "项目与仓库"),
  item("iterations", "研发计划"),
  item("workspaces-integrations", "工作区与集成"),
  item("defects-rework", "缺陷与返工"),
  item("run-queue", "运行队列"),
  item("settings", "系统设置"),
];

/** P00 first-level route; the empty hash path renders the same first screen. */
export const STARTUP_CLI_PATH = "/startup-cli";

export const DIAGNOSTICS_PATH = "/diagnostics";

/** M0 D5: the first-level 需求工作台 route gets a real work item page. */
export const WORK_ITEMS_PATH = "/work-items";

/** M2 D1: the 角色库 route gets a real asset library page. */
export const ROLES_PATH = "/roles";

/** M2 D2: the 团队库 and 员工档案 routes get real library pages. */
export const TEAMS_PATH = "/teams";
export const EMPLOYEES_PATH = "/employees";

/** M2 D3: the 工作流库 route gets a real template page. */
export const WORKFLOWS_PATH = "/workflows";

/** M2 D4: the 研发计划 route gets the iteration + task claim page. */
export const ITERATIONS_PATH = "/iterations";

/** M3 D1: the 工作区与集成 route gets the repository + Git worktree page. */
export const WORKSPACES_PATH = "/workspaces-integrations";

/** M3 D2: the 产物与事件 route gets the artifact + handoff page. */
export const ARTIFACTS_EVENTS_PATH = "/artifacts-events";

/** M3 D3: the 缺陷与返工 route gets the defect + rework cycle page. */
export const DEFECTS_REWORK_PATH = "/defects-rework";

/**
 * The design-system gallery is a diagnostics sub-route, not a 15th first-level
 * entry: TASK-I1.1-002 is gated on exactly 14 nav items and this task must not
 * disturb that baseline.
 */
export const DESIGN_SYSTEM_PATH = "/diagnostics/design-system";

export function isKnownPath(path: string): boolean {
  return (
    NAV_ITEMS.some((entry) => entry.path === path) ||
    path === DIAGNOSTICS_PATH ||
    path === DESIGN_SYSTEM_PATH
  );
}

export function labelForPath(path: string): string {
  return NAV_ITEMS.find((entry) => entry.path === path)?.label ?? "Dev / Diagnostics";
}
