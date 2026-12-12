#!/usr/bin/env python3
"""CLIENT-TASK-I1.1-006-02 — same event_id dedupe (AC-02), GUI-driven."""
import json
import sys

import gx006 as G

S = "CLIENT-TASK-I1.1-006-02"
G.ensure_page()


def rows(snap):
    return snap.get("event_rows") or []


def count_id(snap, event_id):
    return sum(1 for r in rows(snap) if r.get("Event ID") == event_id)


def append_of(snap):
    ev = snap["event_outbox"]
    return (ev.get("Last Append Outcome"), ev.get("Last Append Event ID"),
            ev.get("Last Append Cursor"))


results = []

# --------------------------------------------- S02-01 two observations of EV1 ---
G.press("Refresh Health")
s1 = G.wait_for(lambda x: x["daemon_health"].get("State") == "RUNNING", "S02-01-obs1", 15)
G.press("Refresh Health")
s2 = G.wait_for(lambda x: x["daemon_health"].get("State") == "RUNNING", "S02-01-obs2", 15)
o1, e1_id, e1_cur = append_of(s1)
o2, e2_id, e2_cur = append_of(s2)
ok = (o1 == "duplicate" and o2 == "duplicate" and e1_id == e2_id and e1_cur == e2_cur
      and e1_id is not None and e1_cur is not None)
results.append(G.step(S, "S02-01", "AXPress Refresh Health twice on the same daemon instance",
                      "both observations outcome=duplicate with identical event_id and cursor",
                      s2, G.shot("S02-01-two-observations", at_title="Event / Outbox (diagnostics)"), ok,
                      "obs1=(%s,%s,%s) obs2=(%s,%s,%s) instance=%s" % (
                          o1, e1_id, e1_cur, o2, e2_id, e2_cur,
                          s2["daemon_health"].get("Instance ID"))))

e1 = int(e1_cur)

# ------------------------------------------------------- S02-02 EV1 one row ---
after = e1 - 1
s3 = G.replay(str(after), label="S02-02-replay")
n1 = len(rows(s3))
c1 = count_id(s3, e1_id)
ok = (s3["event_outbox"].get("Last Replay Result", "").startswith("events=")
      and c1 == 1 and n1 >= 1)
results.append(G.step(S, "S02-02", "Replay events with after=%d (just before EV1)" % after,
                      "the page renders EV1 exactly once; N1 rows recorded", s3,
                      G.shot("S02-02-replay", at_title="Event / Outbox (diagnostics)"), ok,
                      "EV1=%s cursor=%s rows=%d EV1_rows=%d" % (e1_id, e1, n1, c1)))

# ------------------------------------------ S02-03 two more observations again ---
G.press("Refresh Health")
s4 = G.wait_for(lambda x: x["daemon_health"].get("State") == "RUNNING", "S02-03-obs3", 15)
G.press("Refresh Health")
s5 = G.wait_for(lambda x: x["daemon_health"].get("State") == "RUNNING", "S02-03-obs4", 15)
o3, e3, c3 = append_of(s4)
o4, e4, c4 = append_of(s5)
ok = (o3 == "duplicate" and o4 == "duplicate" and e3 == e4 == e1_id and c3 == c4 == e1_cur)
results.append(G.step(S, "S02-03", "AXPress Refresh Health twice more",
                      "still duplicate, same EV1 event_id and same cursor",
                      s5, G.shot("S02-03-refresh-again", at_title="Event / Outbox (diagnostics)"), ok,
                      "obs3=(%s,%s,%s) obs4=(%s,%s,%s)" % (o3, e3, c3, o4, e4, c4)))

# ----------------------------------------- S02-04 same page, row count stable ---
s6 = G.replay(str(after), label="S02-04-replay-again")
n2 = len(rows(s6))
c2 = count_id(s6, e1_id)
same_set = sorted((r.get("Event ID") for r in rows(s6))) == sorted((r.get("Event ID") for r in rows(s3)))
ok = (n2 == n1 and c2 == 1 and same_set)
results.append(G.step(S, "S02-04", "Replay events again with the same after=%d" % after,
                      "identical row set, row count did not grow, EV1 still exactly one row",
                      s6, G.shot("S02-04-replay-again", at_title="Event / Outbox (diagnostics)"), ok,
                      "N1=%d N2=%d EV1_rows=%d identical_set=%s" % (n1, n2, c2, same_set)))

# ---------------------------------------------- S02-05 EV1 is not re-inserted ---
s7 = G.replay(str(e1), label="S02-05-after-e1")
c3cnt = count_id(s7, e1_id)
cursors7 = [int(r["Cursor"]) for r in rows(s7) if r.get("Cursor", "").isdigit()]
ok = (c3cnt == 0 and all(c > e1 for c in cursors7))
results.append(G.step(S, "S02-05", "Replay events with after=EV1 cursor (%d)" % e1,
                      "EV1 absent after its own cursor: dedupe kept a single row, no second copy",
                      s7, G.shot("S02-05-after-e1", at_title="Event / Outbox (diagnostics)"), ok,
                      "EV1_rows=%d cursors=%s" % (c3cnt, cursors7)))

# ------------------------------------------------------- S02-06 row identity ---
row = next((r for r in rows(s6) if r.get("Event ID") == e1_id), None)
ev_types = sorted({r.get("Event Type") for r in rows(s6)})
ok = (row is not None and row.get("Event Type") == "daemon.health.changed"
      and row.get("Cursor") == str(e1) and row.get("Correlation ID") not in (None, "", "—"))
results.append(G.step(S, "S02-06", "Read the EV1 row rendered by the replay page",
                      "type daemon.health.changed, cursor == Last Append Cursor, correlation id present",
                      s6, G.shot("S02-06-row-identity", at_title="Event / Outbox (diagnostics)"), ok,
                      "row=%r page_types=%r" % (row, ev_types)))

print(json.dumps({"pass": sum(1 for r in results if r["result"] == "PASS"),
                  "total": len(results), "EV1": e1_id, "cursor": e1,
                  "N1": n1}, ensure_ascii=False))
sys.exit(0 if all(r["result"] == "PASS" for r in results) else 1)
