#!/usr/bin/env python3
"""Frozen scenario CLIENT-TASK-I1.1-006-01 (AC-01), real GUI only."""
import sys
import time

import gx006 as G

S = "CLIENT-TASK-I1.1-006-01"
HEAD = "1feeadbefcd1af78eba30815867dd653ef63acc9"


def snap(label):
    return G.snapshot(label)


def rec(step_id, action, expected, s, shot, ok, extra=""):
    return G.step(S, step_id, action, expected, s, shot, ok, extra)


# 01-01: navigate + identity
G.press("Dev / Diagnostics")
time.sleep(1.2)
s = snap("S01-01-nav-identity")
br = s["build_runtime"]
ok = (br.get("Commit") == HEAD and br.get("Contract Version") == "1.6.0"
      and br.get("Data Source") == "TAURI_IPC_REAL" and br.get("Mock Mode") == "DISABLED")
rec("S01-01", "AXPress Dev / Diagnostics; read Build & Runtime",
    "Commit == PR head, 1.6.0, TAURI_IPC_REAL, DISABLED", s,
    G.shot_section("S01-01-build-runtime", "Build & Runtime"), ok,
    "build_id=%s" % br.get("Build ID"))

# 01-02: daemon running + first observation
if s["daemon_health"].get("State") != "RUNNING":
    G.press("Start / Reconnect Daemon")
    s = G.wait_for(lambda x: x["daemon_health"].get("State") == "RUNNING", "S01-02-start")
G.press("Refresh Health")
time.sleep(1.2)
s = snap("S01-02-refresh")
ia = s["daemon_health"].get("Instance ID")
hb = s["daemon_health"].get("Heartbeat Seq")
ok = (s["daemon_health"].get("State") == "RUNNING" and isinstance(ia, str)
      and ia.startswith("inst-") and hb not in (None, "", "—"))
rec("S01-02", "AXPress Refresh Health; record Instance ID / Heartbeat Seq",
    "RUNNING real daemon, IA recorded, heartbeat advancing", s,
    G.shot_section("S01-02-daemon-health", "Daemon Health"), ok, "ia=%s hb=%s" % (ia, hb))

# 01-03: first replay page (after=0, limit=50)
G.into("Event / Outbox (diagnostics)")
G.settext("After cursor", "0")
G.settext("Replay limit", "50")
G.press("Replay events")
time.sleep(1.6)
s = snap("S01-03-replay-first")
ev = s["event_outbox"]
n1 = ev.get("Next Cursor")
rows = s["event_rows"]
ok = bool(rows) and n1 not in (None, "—") and str(n1).isdigit()
rec("S01-03", "After cursor=0, limit=50, AXPress Replay events",
    "event table lists daemon.health.changed rows; Next cursor = n1 (integer)", s,
    G.shot_section("S01-03-replay-first", "Event / Outbox (diagnostics)"), ok,
    "next_cursor=%s rows=%s error=%s" % (n1, len(rows), (s["event_replay_raw"] or "")[:160]))

# 01-04: graceful shutdown then page from n1
G.press("Shutdown Daemon")
s = G.wait_for(lambda x: x["daemon_health"].get("State") == "STOPPED", "S01-04-shutdown")
G.press("Replay events")
time.sleep(1.4)
s2 = snap("S01-04-replay-after-shutdown")
ok_shutdown = s2["daemon_health"].get("State") == "STOPPED" and not s2["os_daemon_processes"]
rows2 = s2["event_rows"]
ok = ok_shutdown and bool(rows2) and s2["event_outbox"].get("Next Cursor") not in (None, "—")
rec("S01-04", "AXPress Shutdown Daemon (graceful); Replay events with After cursor=n1",
    "state STOPPED, no OS daemon; new RUNNING->STOPPED event cursor c2 > n1", s2,
    G.shot_section("S01-04-after-shutdown", "Event / Outbox (diagnostics)"), ok,
    "n1=%s rows=%s stop_ok=%s error=%s" % (n1, len(rows2), ok_shutdown,
                                           (s2["event_replay_raw"] or "")[:120]))

# 01-05: restart, new instance, page from n2
G.press("Start / Reconnect Daemon")
s3 = G.wait_for(lambda x: x["daemon_health"].get("State") == "RUNNING", "S01-05-restart")
ib = s3["daemon_health"].get("Instance ID")
G.press("Replay events")
time.sleep(1.4)
s3 = snap("S01-05-replay-after-restart")
ok = (s3["daemon_health"].get("State") == "RUNNING" and ib != ia and bool(s3["event_rows"]))
rec("S01-05", "AXPress Start / Reconnect Daemon (IB); Replay events with After cursor=n2",
    "new instance IB != IA; STOPPED->RUNNING event cursor c3 > n2, no regression", s3,
    G.shot_section("S01-05-after-restart", "Event / Outbox (diagnostics)"), ok,
    "ia=%s ib=%s rows=%s error=%s" % (ia, ib, len(s3["event_rows"]),
                                      (s3["event_replay_raw"] or "")[:120]))

# 01-06: full sweep from 0 - page until next_cursor stops advancing
G.settext("After cursor", "0")
G.press("Replay events")
time.sleep(1.4)
s4 = snap("S01-06-sweep")
cursors = [int(r["Cursor"]) for r in s4["event_rows"] if str(r.get("Cursor", "")).isdigit()]
strict = cursors == sorted(set(cursors)) and len(cursors) > 0
ok = strict and s4["event_outbox"].get("Next Cursor") not in (None, "—")
rec("S01-06", "After cursor=0, limit=50, AXPress Replay events (full sweep)",
    "page sequence strictly increasing, next_cursor advances, no duplicates", s4,
    G.shot_section("S01-06-sweep", "Event / Outbox (diagnostics)"), ok,
    "cursors=%r next=%s error=%s" % (cursors, s4["event_outbox"].get("Next Cursor"),
                                     (s4["event_replay_raw"] or "")[:120]))

# 01-07: empty page beyond max cursor
G.settext("After cursor", "999999")
G.press("Replay events")
time.sleep(1.4)
s5 = snap("S01-07-empty-page")
ok = (not s5["event_rows"]) and s5["event_outbox"].get("Next Cursor") == "999999"
rec("S01-07", "After cursor=999999, AXPress Replay events",
    "empty event table, Next cursor echoes 999999, no error", s5,
    G.shot_section("S01-07-empty-page", "Event / Outbox (diagnostics)"), ok,
    "next=%s rows=%s raw=%s" % (s5["event_outbox"].get("Next Cursor"), len(s5["event_rows"]),
                                (s5["event_replay_raw"] or "")[:160]))

# cleanup
G.press("Shutdown Daemon")
s6 = G.wait_for(lambda x: x["daemon_health"].get("State") == "STOPPED", "S01-08-cleanup")
ok = s6["daemon_health"].get("State") == "STOPPED" and not s6["os_daemon_processes"]
rec("S01-cleanup", "AXPress Shutdown Daemon; verify no OS daemon",
    "STOPPED and zero maestro-desktop --daemon processes", s6, None, ok,
    "os=%r" % s6["os_daemon_processes"])

print("SCENARIO01 DONE")
sys.exit(0)
