/**
 * Window-close policy for the desktop shell.
 *
 * The shell must never let a user lose in-flight work by clicking the window close button while
 * tasks are still running. The same rule is implemented in `src-tauri/src/main.rs`; keeping it here
 * as pure TypeScript makes the rule testable without launching a window.
 */
export type CloseDecision = "allow" | "block";

export interface CloseContext {
  /** Number of tasks currently executing (or awaiting human approval). */
  activeTasks: number;
  /** Set when the user picked "退出" from the tray menu, which is an explicit quit. */
  forceQuit: boolean;
}

export interface CloseOutcome {
  decision: CloseDecision;
  /** Message the shell should surface when the close is intercepted. */
  notice: string | null;
}

export function closeDecision(ctx: CloseContext): CloseDecision {
  if (!Number.isInteger(ctx.activeTasks) || ctx.activeTasks < 0) {
    // A negative or fractional count can only come from a bug; treating it as "no work" would hide it.
    throw new RangeError(`activeTasks must be a non-negative integer, got ${ctx.activeTasks}`);
  }
  if (ctx.forceQuit) return "allow";
  if (ctx.activeTasks > 0) return "block";
  return "allow";
}

export function describeCloseOutcome(ctx: CloseContext): CloseOutcome {
  const decision = closeDecision(ctx);
  if (decision === "allow") return { decision, notice: null };
  return {
    decision,
    notice: `有 ${ctx.activeTasks} 个活动任务，已阻止关闭`,
  };
}

/**
 * Steps the shell performs on explicit quit. Order matters: the daemon must be stopped before the
 * process exits, otherwise the child keeps running with no supervisor.
 */
export function quitPlan(ctx: { daemonRunning: boolean; activeTasks: number; forceQuit: boolean }): string[] {
  const steps: string[] = [];
  if (ctx.activeTasks > 0 && !ctx.forceQuit) {
    steps.push("block:active-tasks");
    return steps;
  }
  if (ctx.daemonRunning) steps.push("stop-daemon");
  steps.push("exit-app");
  return steps;
}
