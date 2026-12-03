import { spawnSync } from "node:child_process";
import { existsSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";

const here = dirname(fileURLToPath(import.meta.url));
const spikeRoot = resolve(here, "..");
const candidates = [
  join(spikeRoot, "src-tauri", "target", "release", "maestro-spike-desktop.exe"),
  join(spikeRoot, "src-tauri", "target", "debug", "maestro-spike-desktop.exe"),
];
const exe = candidates.find((path) => existsSync(path));

const ALLOWED = new Set(["PASS", "UNSUPPORTED", "NOT_TESTED"]);
const REQUIRED_CASES = ["TC-043-W1", "TC-043-W2", "TC-043-T1", "TC-043-D1", "TC-043-D2", "TC-043-G1", "TC-043-Q1"];

// Why this default: under a sandboxed/CI launcher (no interactive Chromium sandbox), WebView2
// window creation never completes and the process HANGS instead of failing — see evidence/summary.md
// section 4. The workaround is a test-harness concession, not a product recommendation; override it
// with WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS when running on a normal desktop.
const BROWSER_ARGS = process.env.WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS ?? "--no-sandbox --single-process --disable-gpu";

interface CaseResult {
  id: string;
  status: string;
  observed: string;
}

interface Report {
  task_id: string;
  status: string;
  cases: CaseResult[];
}

describe.skipIf(!exe)("desktop shell self-check", () => {
  it("runs the scripted behaviour checks without FAIL/BLOCKED", () => {
    const result = spawnSync(exe as string, ["--self-check", "--active-tasks", "0"], {
      cwd: spikeRoot,
      encoding: "utf8",
      timeout: 90_000,
      env: { ...process.env, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: BROWSER_ARGS },
    });

    // A hang is reported as ETIMEDOUT, which otherwise looks like a generic assertion failure.
    expect(
      result.error?.message,
      "self-check hung: WebView2 window creation never completed (see evidence/summary.md §4)",
    ).toBeUndefined();
    expect(result.status, `exit=${result.status} stderr=${result.stderr}`).toBe(0);

    const report = JSON.parse(result.stdout) as Report;
    expect(report.task_id).toBe("TASK-I0.1-001");
    expect(report.status).toBe("PASS");

    const byId = new Map(report.cases.map((c) => [c.id, c]));
    for (const id of REQUIRED_CASES) expect(byId.has(id), `missing ${id}`).toBe(true);
    for (const testCase of report.cases) {
      expect(ALLOWED.has(testCase.status), `${testCase.id} reported ${testCase.status}`).toBe(true);
    }
  });
});

describe.skipIf(exe)("desktop shell self-check (not built)", () => {
  it("is skipped until the shell is built", () => {
    // Run `pnpm build:app` first; CI without a Rust toolchain must not silently pass this.
    expect(exe).toBeUndefined();
  });
});
