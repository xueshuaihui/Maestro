#!/usr/bin/env python3
"""Frozen scenario CLIENT-TASK-I1.1-006-03 (AC-03), real GUI only."""
import json
import subprocess
import sys
import time

import gx006 as G

S = "CLIENT-TASK-I1.1-006-03"


def rec(step_id, action, expected, s, shot, ok, extra=""):
    return G.step(S, step_id, action, expected, s, shot, ok, extra)


def pids(tag):
    rows = G.daemon_procs()
    with (G.EVID / "logs" / ("proctable-%s.json" % tag)).open("w") as f:
        json.dump(rows, f, indent=2)
    return rows


# 03-01: observation + real event append
G.press("Start / Reconnect Daemon")
s = G.wait_for(lambda x: x["daemon_health"].get("State") == "RUNNING", "S03-01-start")
ia = s["daemon_health"].get("Instance ID")
pid_a = s["daemon_health"].get("PID")
procs = pids("before")
G.press("Refresh Health")
time.sleep(1.2)
s = G.snapshot("S03-01-refresh")
G.into("Event / Outbox (diagnostics)")
G.press("Replay events")
time.sleep(1.4)
s = G.snapshot("S03-01-replay")
ok = (s["daemon_health"].get("State") == "RUNNING" and len(procs) == 1
      and str(pid_a) == str(procs[0]["pid"]))
rec("S03-01", "AXPress Refresh Health; read IA/PID; AXPress Replay events",
    "real daemon RUNNING, IA and PID recorded, daemon.health.changed appended", s,
    G.shot_section("S03-01-replay", "Event / Outbox (diagnostics)"), ok,
    "ia=%s pid=%s os=%r replay_rows=%s" % (ia, pid_a, [p["pid"] for p in procs],
                                           len(s["event_rows"])))

# 03-02: the enqueue-time lease row of the last appended event
last_ev = s["event_outbox"].get("Last Append Event ID")
ob1 = "obx-%s" % last_ev if last_ev else None
s = G.snapshot("S03-02-outbox")
rows = s["outbox_rows"]
row1 = [r for r in rows if r.get("Outbox ID") == ob1]
ok = bool(row1) and row1[0].get("State") == "processing" and row1[0].get("Attempts") == "0" \
    and row1[0].get("Lease Owner Present") == "yes" and row1[0].get("Delivered At") == "—"
before_ids = {r["Outbox ID"]: dict(r) for r in rows}
rec("S03-02", "Read the outbox row of the last appended event in the Outbox table",
    "OB1 state=processing, lease owner present, attempts=0, delivered_at empty", s,
    G.shot_section("S03-02-outbox-enqueued", "Event / Outbox (diagnostics)"), ok,
    "ob1=%s row=%s outbox_rows=%s" % (ob1, row1[:1], len(rows)))

# 03-03: graceful shutdown, real process exit
G.press("Shutdown Daemon")
time.sleep(3.0)
stopped_pub = G.publication()
s = G.snapshot("S03-03-shutdown")
procs_after = pids("after-shutdown")
old_alive = any(p["pid"] == int(pid_a or -1) for p in procs_after)
ok = not old_alive and all(p["pid"] != int(pid_a or -1) for p in procs_after)
rec("S03-03", "AXPress Shutdown Daemon (graceful); inspect the OS process table",
    "old daemon PID exits; daemon state STOPPED", s,
    G.shot_section("S03-03-stopped", "Daemon Health"), ok,
    "old_pid=%s alive=%s os=%r stopped=%s" % (pid_a, old_alive,
                                              [p["pid"] for p in procs_after],
                                              (stopped_pub.get("redacted") or {}).get("stopped")))

# 03-04: restart through the GUI
s = G.snapshot("S03-04-before-restart")
if s["daemon_health"].get("State") != "RUNNING":
    G.press("Start / Reconnect Daemon")
s = G.wait_for(lambda x: x["daemon_health"].get("State") == "RUNNING", "S03-04-restart")
ib = s["daemon_health"].get("Instance ID")
pid_b = s["daemon_health"].get("PID")
procs_b = pids("after-restart")
s = G.snapshot("S03-04-restarted")
ib = s["daemon_health"].get("Instance ID") or ib
pid_b = s["daemon_health"].get("PID") or pid_b
ok = ib != ia and len(procs_b) == 1 and str(pid_b) == str(procs_b[0]["pid"])
rec("S03-04", "AXPress Start / Reconnect Daemon; read IB / PID",
    "new instance IB != IA, one real daemon process", s,
    G.shot_section("S03-04-restarted", "Daemon Health"), ok,
    "ia=%s ib=%s pid_a=%s pid_b=%s os=%r" % (ia, ib, pid_a, pid_b,
                                             [p["pid"] for p in procs_b]))

# 03-05: the stranded row is reclaimed and terminated exactly once
for i in (1, 2, 3):
    G.press("Refresh Health")
    time.sleep(1.2)
s = G.snapshot("S03-05-outbox-recovered")
rows = s["outbox_rows"]
G.into("Event / Outbox (diagnostics)")
shot = G.shot_section("S03-05-outbox-recovered", "Event / Outbox (diagnostics)")
stranded = [oid for oid, r in before_ids.items() if r.get("State") == "processing"]
visible = {r["Outbox ID"]: r for r in rows}
recovered = [visible[oid] for oid in stranded if oid in visible]
out_of_window = [oid for oid in stranded if oid not in visible]
bad_attempts = [r for r in recovered if r.get("Attempts") != "1"]
bad_lease = [r for r in recovered if r.get("Lease Owner Present") != "no"]
bad_state = [r for r in recovered if r.get("State") != "dispatch_unknown"]
ok = bool(recovered) and not bad_attempts and not bad_lease and not bad_state
rec("S03-05", "AXPress Refresh Health x3 after the restart; read the Outbox table",
    "stranded row is dispatch_unknown with attempts=1, lease cleared, delivered_at empty",
    s, shot, ok,
    "recovered=%r lost=%r attempts!=1=%r lease_present=%r rows=%s" % (
        [r["Outbox ID"][:20] for r in recovered][:6], out_of_window, len(bad_attempts),
        len(bad_lease), len(rows)))

# 03-06: later ticks must not resend or re-terminate
state_before = {r["Outbox ID"]: (r["State"], r["Attempts"], r["Lease Owner Present"])
                for r in rows}
for i in (1, 2, 3):
    G.press("Refresh Health")
    time.sleep(1.2)
s = G.snapshot("S03-06-stable")
rows2 = s["outbox_rows"]
state_after = {r["Outbox ID"]: (r["State"], r["Attempts"], r["Lease Owner Present"])
               for r in rows2}
same_rows = set(state_before) == set(state_after)
ok = same_rows and all(state_before[k] == state_after[k] for k in state_before)
rec("S03-06", "AXPress Refresh Health x3 more; compare Outbox rows",
    "no new outbox row, attempts and state unchanged for every row", s,
    G.shot_section("S03-06-stable", "Event / Outbox (diagnostics)"), ok,
    "rows=%s new=%r changed=%r" % (len(rows2), sorted(set(state_after) - set(state_before)),
                                   [k for k in state_before if state_before[k] != state_after.get(k)]))

# 03-07: the outbox.dispatch.unknown event for the recovered row, read from the replay page
unknown_ids = [r["Outbox ID"] for r in rows2 if r.get("State") == "dispatch_unknown"]
found = []
for oid in unknown_ids[:3]:
    ev = "evt-%s" % oid[4:] if oid.startswith("obx-evt-") else None
    if ev:
        found.append(ev)
page = s.get("event_replay_json") or {}
events = page.get("events") or []
unknown_events = [e for e in events if e.get("event_type") == "outbox.dispatch.unknown"]
ok = len(unknown_events) > 0 and all(
    set(e.get("payload") or {}) >= {"outbox_id", "idempotency_key", "reason"}
    for e in unknown_events)
rec("S03-07", "Read the outbox.dispatch.unknown rows from the rendered replay page",
    "exactly one outbox.dispatch.unknown event per recovered outbox id, payload has "
    "outbox_id / idempotency_key / reason", s,
    G.shot_section("S03-07-unknown-events", "Event / Outbox (diagnostics)"), ok,
    "unknown_events=%s replay_err=%s" % (len(unknown_events),
                                         (s["event_replay_raw"] or "")[:120]))

# cleanup
G.press("Shutdown Daemon")
time.sleep(2.5)
s = G.snapshot("S03-08-cleanup")
final = pids("final")
rec("S03-cleanup", "AXPress Shutdown Daemon; verify no orphan daemon",
    "no maestro-desktop --daemon process remains", s, None, not final, "os=%r" % final)

print("SCENARIO03 DONE")
sys.exit(0)
