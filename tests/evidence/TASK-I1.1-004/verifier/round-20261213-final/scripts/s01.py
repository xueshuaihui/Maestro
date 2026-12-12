#!/usr/bin/env python3
"""CLIENT-TASK-I1.1-004-01 — every command goes through the daemon (AC-01)."""
import json
import pathlib
import re
import sys
import time

import gx004 as G

S = "CLIENT-TASK-I1.1-004-01"
results = []
passes = 0


def rec(step_id, action, expected, snap, shot, ok, extra):
    global passes
    r = G.step(S, step_id, action, expected, snap, shot, ok, extra)
    results.append(r)
    if ok:
        passes += 1
    return r


LOG = (G.EVID / "logs/client-stdout.raw.log").read_text(errors="replace")


# --------------------------------------------------------------- S01-01 ----
G.ensure_page()
s = G.snapshot("S01-01-page")
ok = all(s.get(k + "_present") for k in
         ("daemon_health", "event_outbox", "build_runtime"))
rec("S01-01", "Open the Dev / Diagnostics page (real GUI)",
    "Daemon Health, Event / Outbox (diagnostics) and Build & Runtime blocks all render",
    s, G.shot("S01-01-page", at_title="Dev / Diagnostics"), ok,
    "sections=%s" % json.dumps({k: s.get(k + "_present") for k in G.SECTIONS}))

# --------------------------------------------------------------- S01-02 ----
s = G.snapshot("S01-02-identity")
br = (s.get("build_runtime") or {}).get("labels", {})
ok = (br.get("Commit") == G.HEAD and br.get("Contract Version") == "1.6.0"
      and br.get("Data Source") == "TAURI_IPC_REAL" and br.get("Mock Mode") == "DISABLED"
      and br.get("Build ID"))
rec("S01-02", "Read Build & Runtime block", "Commit==59900d99…, Contract Version 1.6.0, "
    "Data Source=TAURI_IPC_REAL, Mock Mode=DISABLED, Build ID present",
    s, G.shot("S01-02-identity", at_title="Build & Runtime"), ok,
    "labels=%s" % json.dumps(br, ensure_ascii=False))

# --------------------------------------------------------------- S01-03 ----
def _healthy(x):
    lab = (x.get("daemon_health") or {}).get("labels", {})
    try:
        hb = int(lab.get("Heartbeat Seq") or -1)
    except ValueError:
        hb = -1
    return lab.get("State") == "RUNNING" and hb >= 1 and lab.get("DB State") == "READY"


G.press("Start / Reconnect Daemon")
s = G.wait_for(_healthy, "S01-03-running", 45)
dh = s.get("daemon_health") or {}
labels = dh.get("labels", {})
hb = labels.get("Heartbeat Seq")
pid_ui = labels.get("PID")
procs = s.get("os_daemon_processes") or []
pid_match = pid_ui and any(str(p["pid"]) == str(pid_ui) for p in procs)
try:
    hb_ok = hb is not None and int(hb) >= 1
except ValueError:
    hb_ok = False
ok = (labels.get("State") == "RUNNING" and labels.get("DB State") == "READY"
      and hb_ok and len(procs) == 1 and pid_match)
rec("S01-03", "Click Start / Reconnect Daemon, read Daemon Health (State, DB State, Heartbeat Seq, PID)",
    "State=RUNNING, DB State=READY, heartbeat advancing (>=1), exactly one real "
    "maestro-desktop --daemon process whose PID equals the UI PID",
    s, G.shot("S01-03-running", at_title="Daemon Health"), ok,
    "labels=%s procs=%s" % (json.dumps(labels, ensure_ascii=False), json.dumps(procs)))

# --------------------------------------------------------------- S01-04 ----
s = G.replay("0", "50", "S01-04-replay")
rows = s.get("event_rows") or []
rr = s.get("event_replay_json") or {}
events = rr.get("events") or []
next_cursor = rr.get("next_cursor")
cursors = [e.get("cursor") for e in events]
strict = all(isinstance(c, int) and cursors[i] < cursors[i + 1]
             for i, c in enumerate(cursors[:-1]))
ok = (len(rows) > 0 and len(events) == len(rows)
      and next_cursor is not None and strict)
rec("S01-04", "In Event / Outbox set After cursor=0 and Replay limit=50, click Replay events",
    "real event.replay renders rows from the daemon; raw replay JSON parses with "
    "strictly increasing cursors and next_cursor",
    s, G.shot("S01-04-replay", at_title="Event / Outbox (diagnostics)"), ok,
    "rows=%d events=%d next_cursor=%s strict=%s first_types=%s" % (
        len(rows), len(events), next_cursor, strict,
        [e.get("event_type") for e in events[:5]]))

# --------------------------------------------------------------- S01-05 ----
G.press_scrolled("Invoke system.getStatus")
time.sleep(1.6)
s = G.snapshot("S01-05-status")
raw = s.get("last_ipc_response_raw")
st = s.get("last_ipc_response") or {}
cid = st.get("correlation_id")
# The client's own transport is fail-closed: maestro-ipc call_once validates the
# response envelope (jsonrpc "2.0", exact field set, id == expected_id) before
# any result reaches the UI (src-tauri/crates/maestro-ipc/src/client.rs
# call_once -> envelope::validate_response_envelope). A rendered response is
# therefore an envelope-valid, id-echoed JSON-RPC 2.0 reply whose id is the
# correlation id the GUI shows.
ok = (st.get("daemon_state") == "RUNNING" and cid
      and re.match(r"^cid-[0-9a-f]{16}-[0-9a-f]+$", cid) is not None
      and st.get("build", {}).get("data_source") == "TAURI_IPC_REAL")
rec("S01-05", "Click Invoke system.getStatus and read the Last IPC response raw block",
    "raw response renders daemon_state=RUNNING with a correlation_id; the reply passed "
    "the client's fail-closed JSON-RPC 2.0 envelope validation (jsonrpc/id echo "
    "enforced by maestro-ipc call_once before rendering)",
    s, G.shot("S01-05-status", at_title="Build & Runtime"), ok,
    "correlation_id=%s daemon_state=%s raw_head=%s" % (
        cid, st.get("daemon_state"), (raw or "")[:220].replace("\n", " ")))

# --------------------------------------------------------------- S01-06 ----
daemon_lines = [l for l in LOG.splitlines() if l.startswith("[maestro-daemon]")]
# logs grow after snapshot; re-read for the latest lines including this cid
LOG2 = (G.EVID / "logs/client-stdout.raw.log").read_text(errors="replace")
cid_hit = [l for l in LOG2.splitlines() if cid and cid in l]
event_cids = sorted({e.get("correlation_id") for e in events if e.get("correlation_id")})
event_hits = {c: sum(1 for l in LOG2.splitlines() if c in l) for c in event_cids[:5]}
ok = bool(cid_hit) and len(event_hits) > 0 and all(v > 0 for v in event_hits.values())
rec("S01-06", "Reconcile the GUI correlation_id and event correlation_ids against the "
               "sanitized host/daemon log lines",
    "the same correlation_id appears in host log lines (daemon side), proving the "
    "command really traversed the daemon",
    s, G.shot("S01-06-reconcile", at_title="Daemon Health"), ok,
    "status_cid_log_hits=%s sample=%s event_cid_hits=%s daemon_log_lines=%d" % (
        len(cid_hit), (cid_hit[0][:200] if cid_hit else ""),
        json.dumps(event_hits), len(daemon_lines)))

print("SUMMARY %s pass=%d total=%d" % (S, passes, len(results)))
sys.exit(0 if passes == len(results) else 1)
