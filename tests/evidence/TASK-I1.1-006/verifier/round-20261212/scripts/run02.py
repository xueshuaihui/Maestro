#!/usr/bin/env python3
"""Frozen scenario CLIENT-TASK-I1.1-006-02 (AC-02), real GUI only."""
import sys
import time

import gx006 as G

S = "CLIENT-TASK-I1.1-006-02"


def rec(step_id, action, expected, s, shot, ok, extra=""):
    return G.step(S, step_id, action, expected, s, shot, ok, extra)


# 02-01: fresh instance so the first observation of this instance is a real insert
G.press("Start / Reconnect Daemon")
s = G.wait_for(lambda x: x["daemon_health"].get("State") == "RUNNING"
               and x["event_outbox"].get("Last Append Outcome") == "inserted", "S02-01-inserted")
ia = s["daemon_health"].get("Instance ID")
ev1 = s["event_outbox"].get("Last Append Event ID")
c1 = s["event_outbox"].get("Last Append Cursor")
ok = (s["event_outbox"].get("Last Append Outcome") == "inserted"
      and str(ev1).startswith("evt-") and str(c1).isdigit())
rec("S02-01", "AXPress Start / Reconnect Daemon (IA); read Last Append outcome on the first observation",
    "first observation of this instance appends: outcome=inserted, EV1 and cursor e1 recorded", s,
    G.shot_section("S02-01-inserted", "Event / Outbox (diagnostics)"), ok,
    "ia=%s ev1=%s e1=%s" % (ia, ev1, c1))

# 02-02: replay from 0 and look for EV1's row
G.into("Event / Outbox (diagnostics)")
G.settext("After cursor", "0")
G.settext("Replay limit", "50")
G.press("Replay events")
time.sleep(1.5)
s = G.snapshot("S02-02-replay")
rows = [r for r in s["event_rows"] if r.get("Event ID") == ev1]
n1 = len(s["event_rows"])
ok = len(rows) == 1 and n1 > 0
rec("S02-02", "After cursor=0, limit=50, AXPress Replay events; locate EV1",
    "EV1 appears exactly once; event row count N1 recorded", s,
    G.shot_section("S02-02-replay", "Event / Outbox (diagnostics)"), ok,
    "rows=%s ev1_rows=%s event_cursor=%s err=%s" % (n1, len(rows),
                                                    s["event_outbox"].get("Event Cursor"),
                                                    (s["event_replay_raw"] or "")[:120]))

# 02-03: two identical observations
outcomes = []
for i in (1, 2):
    G.press("Refresh Health")
    time.sleep(1.3)
    s = G.snapshot("S02-03-refresh-%d" % i)
    outcomes.append((s["event_outbox"].get("Last Append Outcome"),
                     s["event_outbox"].get("Last Append Event ID"),
                     s["event_outbox"].get("Event Cursor")))
    shot = G.shot_section("S02-03-refresh-%d" % i, "Event / Outbox (diagnostics)")
ok = all(o[0] == "duplicate" and o[1] == ev1 for o in outcomes)
rec("S02-03", "AXPress Refresh Health twice (state stays RUNNING)",
    "both observations report outcome=duplicate with the same EV1", s, shot, ok,
    "outcomes=%r ev1=%s" % (outcomes, ev1))

# 02-04: replay again from 0 - EV1 still one row, count unchanged
G.settext("After cursor", "0")
G.press("Replay events")
time.sleep(1.5)
s = G.snapshot("S02-04-replay-again")
rows2 = [r for r in s["event_rows"] if r.get("Event ID") == ev1]
ok = len(rows2) == 1 and len(s["event_rows"]) == n1
rec("S02-04", "After cursor=0, AXPress Replay events again",
    "EV1 still a single row; total row count still N1 (no second row)", s,
    G.shot_section("S02-04-replay-again", "Event / Outbox (diagnostics)"), ok,
    "rows=%s (N1=%s) ev1_rows=%s" % (len(s["event_rows"]), n1, len(rows2)))

# 02-05: page after e1 - EV1 must not reappear
G.settext("After cursor", str(c1))
G.press("Replay events")
time.sleep(1.5)
s = G.snapshot("S02-05-page-after-e1")
ok = all(r.get("Event ID") != ev1 for r in s["event_rows"]) and s["event_rows"] != []
rec("S02-05", "After cursor=e1, AXPress Replay events",
    "no row after e1 carries EV1", s,
    G.shot_section("S02-05-after-e1", "Event / Outbox (diagnostics)"), ok,
    "rows=%s ids=%r" % (len(s["event_rows"]), [r.get("Event ID") for r in s["event_rows"]][:5]))

# 02-06: EV1 identity / payload stability across the two refreshes
s = G.snapshot("S02-06-identity")
ev_json = s.get("event_replay_json") or {}
ev = [e for e in (ev_json.get("events") or []) if e.get("event_id") == ev1]
ok = len(ev) == 1 and ev[0]["event_type"] == "daemon.health.changed" \
    and ev[0]["aggregate_id"] == ia \
    and ev[0]["payload"].get("previous_state") == "RUNNING" \
    and ev[0]["payload"].get("state") == "RUNNING"
rec("S02-06", "Read EV1 row fields from the rendered replay page",
    "EV1 event_type=daemon.health.changed, aggregate_id=IA, previous_state=state=RUNNING", s,
    G.shot_section("S02-06-identity", "Event / Outbox (diagnostics)"), ok,
    "ev=%s" % (ev[:1],))

# cleanup
G.press("Shutdown Daemon")
s = G.wait_for(lambda x: x["daemon_health"].get("State") == "STOPPED", "S02-07-cleanup")
rec("S02-cleanup", "AXPress Shutdown Daemon",
    "daemon stopped, no OS daemon process", s, None,
    s["daemon_health"].get("State") == "STOPPED" and not s["os_daemon_processes"],
    "os=%r" % s["os_daemon_processes"])

print("SCENARIO02 DONE")
sys.exit(0)
