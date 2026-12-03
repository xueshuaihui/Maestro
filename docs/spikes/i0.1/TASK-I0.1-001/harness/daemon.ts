/**
 * Daemon lifecycle model used by the shell and by the tests.
 *
 * `src-tauri/src/daemon.rs` implements the same transitions against a real child process; this
 * model is what the spike asserts about ordering, restart counting and heartbeat freshness.
 */
export type DaemonPhase = "stopped" | "starting" | "running" | "crashed";

export interface Heartbeat {
  pid: number;
  seq: number;
  tsUtcMs: number;
}

export const HEARTBEAT_TIMEOUT_MS = 8_000;

export class DaemonLifecycle {
  phase: DaemonPhase = "stopped";
  pid: number | null = null;
  restarts = 0;
  lastHeartbeat: Heartbeat | null = null;

  start(pid: number): DaemonPhase {
    if (pid <= 0) throw new Error("pid must be positive");
    this.pid = pid;
    this.phase = "starting";
    return this.phase;
  }

  observeHeartbeat(beat: Heartbeat): DaemonPhase {
    if (this.pid !== null && beat.pid !== this.pid) {
      throw new Error(`heartbeat from unexpected pid ${beat.pid}`);
    }
    this.lastHeartbeat = beat;
    this.phase = "running";
    return this.phase;
  }

  isHealthy(nowMs: number, timeoutMs = HEARTBEAT_TIMEOUT_MS): boolean {
    if (this.phase !== "running" || !this.lastHeartbeat) return false;
    return nowMs - this.lastHeartbeat.tsUtcMs <= timeoutMs;
  }

  crash(): DaemonPhase {
    this.phase = "crashed";
    return this.phase;
  }

  restart(pid: number): DaemonPhase {
    if (this.phase !== "crashed") throw new Error("restart only applies to a crashed daemon");
    if (pid <= 0) throw new Error("pid must be positive");
    this.pid = pid;
    this.restarts += 1;
    this.phase = "starting";
    return this.phase;
  }

  stop(): DaemonPhase {
    this.phase = "stopped";
    this.lastHeartbeat = null;
    return this.phase;
  }

  requiresRestart(): boolean {
    return this.phase === "crashed";
  }
}
