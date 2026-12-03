#!/usr/bin/env node
// Runs the built desktop shell in self-check mode and prints a machine-readable summary.
// A missing binary is a hard failure: the spike must never report PASS without a real run.

import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const spikeRoot = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const evidenceDir = join(spikeRoot, "evidence");
const outPath = join(evidenceDir, "selfcheck-run.json");
const candidates = [
  join(spikeRoot, "src-tauri", "target", "release", "maestro-spike-desktop.exe"),
  join(spikeRoot, "src-tauri", "target", "debug", "maestro-spike-desktop.exe"),
];
const exe = candidates.find((path) => existsSync(path));

if (!exe) {
  console.error("FAIL: desktop shell is not built. Run: pnpm build:app");
  process.exit(3);
}

mkdirSync(evidenceDir, { recursive: true });

// Under a sandboxed/CI launcher, WebView2 window creation never completes and the process hangs
// instead of failing (evidence/summary.md §4). Override this on a normal desktop if needed.
const browserArgs =
  process.env.WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS ?? "--no-sandbox --single-process --disable-gpu";

const started = new Date().toISOString();
const run = spawnSync(exe, ["--self-check", "--active-tasks", "0", "--out", outPath], {
  cwd: spikeRoot,
  encoding: "utf8",
  timeout: 90_000,
  env: { ...process.env, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: browserArgs },
});
const finished = new Date().toISOString();

if (run.error) {
  const hint =
    run.error.code === "ETIMEDOUT"
      ? " (webview window creation hung — see evidence/summary.md §4)"
      : "";
  console.error(`FAIL: could not launch ${exe}: ${run.error.message}${hint}`);
  process.exit(3);
}

let report = null;
try {
  report = JSON.parse(run.stdout);
} catch {
  console.error("FAIL: self-check produced no parsable JSON on stdout");
  console.error(run.stdout?.slice(0, 2000));
  console.error(run.stderr?.slice(0, 2000));
  process.exit(3);
}

const lines = [
  `binary: ${exe}`,
  `window: started ${started} finished ${finished} exit=${run.status}`,
  "",
  "id            status       observed",
  "------------  -----------  ------------------------------------------------------------",
];
for (const testCase of report.cases) {
  lines.push(
    `${testCase.id.padEnd(12)}  ${testCase.status.padEnd(11)}  ${String(testCase.observed).slice(0, 78)}`,
  );
}
lines.push("", `overall: ${report.status}`);
console.log(lines.join("\n"));

writeFileSync(
  join(evidenceDir, "selfcheck-console.log"),
  `${lines.join("\n")}\n\n--- stdout ---\n${run.stdout}\n--- stderr ---\n${run.stderr}\n`,
  "utf8",
);

process.exit(report.status === "PASS" ? 0 : 2);
