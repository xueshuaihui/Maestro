import { spawn, type ChildProcess } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, existsSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { afterEach, describe, expect, it } from "vitest";

const here = dirname(fileURLToPath(import.meta.url));
const spikeRoot = resolve(here, "..");
const childScript = join(spikeRoot, "app", "daemon-child.mjs");

let proc: ChildProcess | null = null;
let workDir: string | null = null;

function waitFor<T>(fn: () => T | null, timeoutMs: number, stepMs = 100): Promise<T> {
  const deadline = Date.now() + timeoutMs;
  return new Promise((resolvePromise, reject) => {
    const tick = () => {
      const value = fn();
      if (value !== null) return resolvePromise(value);
      if (Date.now() > deadline) return reject(new Error("timeout waiting for condition"));
      setTimeout(tick, stepMs);
    };
    tick();
  });
}

afterEach(() => {
  if (proc) {
    proc.kill();
    proc = null;
  }
  if (workDir) {
    rmSync(workDir, { recursive: true, force: true });
    workDir = null;
  }
});

describe("daemon stand-in child process", () => {
  it("writes a live heartbeat and exits when terminated", async () => {
    expect(existsSync(childScript)).toBe(true);
    workDir = mkdtempSync(join(tmpdir(), "maestro-spike-daemon-"));
    const heartbeatPath = join(workDir, "heartbeat.json");

    proc = spawn(process.execPath, [childScript, "--heartbeat", heartbeatPath], {
      stdio: ["ignore", "pipe", "pipe"],
    });
    expect(proc.pid).toBeGreaterThan(0);

    const first = await waitFor(() => {
      if (!existsSync(heartbeatPath)) return null;
      try {
        return JSON.parse(readFileSync(heartbeatPath, "utf8")) as { pid: number; seq: number };
      } catch {
        return null;
      }
    }, 8_000);

    expect(first.pid).toBe(proc.pid);
    expect(first.seq).toBeGreaterThanOrEqual(1);

    const second = await waitFor(() => {
      try {
        const parsed = JSON.parse(readFileSync(heartbeatPath, "utf8")) as { seq: number };
        return parsed.seq > first.seq ? parsed : null;
      } catch {
        return null;
      }
    }, 5_000);
    expect(second.seq).toBeGreaterThan(first.seq);

    const exited = new Promise<string | number | null>((resolvePromise) => {
      proc?.once("exit", (code) => resolvePromise(code));
    });
    proc.kill();
    const outcome = await Promise.race([
      exited,
      new Promise<string>((resolvePromise) => setTimeout(() => resolvePromise("timeout"), 5_000)),
    ]);
    expect(outcome).not.toBe("timeout");
    expect(proc.exitCode !== null || proc.signalCode !== null).toBe(true);
  });
});
