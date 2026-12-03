#!/usr/bin/env node
// Spike daemon stand-in.
//
// The real Maestro Daemon does not exist yet (I1.1+). This child process only proves that the
// desktop shell can start, supervise and stop a long-running local process and observe a heartbeat.
// It is NOT a Daemon implementation and must not be reused as one.

import { writeFileSync, mkdirSync } from "node:fs";
import { dirname } from "node:path";

const args = process.argv.slice(2);
const beatIndex = args.indexOf("--heartbeat");
const heartbeatPath = beatIndex >= 0 ? args[beatIndex + 1] : null;

if (!heartbeatPath) {
  console.error("missing --heartbeat <path>");
  process.exit(64);
}

mkdirSync(dirname(heartbeatPath), { recursive: true });

let seq = 0;
const intervalMs = 400;

function beat() {
  seq += 1;
  const payload = { pid: process.pid, seq, ts_utc: new Date().toISOString() };
  writeFileSync(heartbeatPath, JSON.stringify(payload), "utf8");
  // Keep a human-readable trace: the supervisor redirects stdout here and appends across restarts.
  console.log(`beat seq=${seq} pid=${process.pid} at=${payload.ts_utc}`);
}

beat();
const timer = setInterval(beat, intervalMs);

function shutdown(signal) {
  clearInterval(timer);
  try {
    writeFileSync(heartbeatPath, JSON.stringify({ pid: process.pid, seq, stopped_by: signal, ts_utc: new Date().toISOString() }), "utf8");
  } catch {
    // best effort only
  }
  process.exit(0);
}

process.on("SIGTERM", () => shutdown("SIGTERM"));
process.on("SIGINT", () => shutdown("SIGINT"));
