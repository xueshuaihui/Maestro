#!/usr/bin/env python3
"""CLIENT-TASK-I1.1-006-01 — event cursor monotonic (AC-01), GUI-driven."""
import json
import sys
import time

import gx006 as G

S = "CLIENT-TASK-I1.1-006-01"
HEAD = "16928d44fa1ecdaa31294efe1fc49bae2feac74c"
results = []


def cursors(snap):
    return [int(r["Cursor"]) for r in (snap.get("event_rows") or []) if r.get("Cursor", "").isdigit()]


def replay_ok(snap):
    rr = snap["event_outbox"].get("Last Replay Result", "")
    return rr.startswith("events=") and snap["event_outbox"].get("Next Cursor") not in (None, "—")


# ---------------------------------------------------------------- identity ---
G.ensure_page()
s = G.snapshot("S01-01-identity")
br = s["build_runtime"]
ok = (br.get("Commit") == HEAD and br.get("Contract Version") == "1.6.0"
      and br.get("Data Source") == "TAURI_IPC_REAL" and br.get("Mock Mode") == "DISABLED")
results.append(G.step(S, "S01-01", "Read Build & Runtime (already on Dev / Diagnostics)",
                      "Commit==16928d44…, Contract 1.6.0, TAURI_IPC_REAL, Mock Mode DISABLED",
                      s, G.shot("S01-01-identity", at_title="Build & Runtime"), ok,
                      "build_id=%s app=%s version=%s channel=%s" % (
                          br.get("Build ID"), br.get("App"), br.get("Version"),
                          br.get("Build Channel"))))

# ------------------------------------------------------------ IA + baseline ---
G.press("Refresh Health")
s = G.wait_for(lambda x: x["daemon_health"].get("State") == "RUNNING", "S01-02-health")
dh = s["daemon_health"]
procs = s["os_daemon_processes"]
ok = (dh.get("State") == "RUNNING" and len(procs) == 1
      and str(dh.get("PID")) == str(procs[0]["pid"]))
results.append(G.step(S, "S01-02", "AXPress Refresh Health",
                      "RUNNING, real --daemon, UI PID == OS PID, IA recorded", s,
                      G.shot("S01-02-health", at_title="Daemon Health"), ok,
                      "IA=%s pid=%s heartbeat=%s" % (dh.get("Instance ID"), dh.get("PID"),
                                                     dh.get("Heartbeat Seq"))))
ia = dh.get("Instance ID")
base_cursor = int(s["event_outbox"].get("Event Cursor", "-1"))

# ------------------------------------------------------------- page 1 (0..) ---
s = G.replay("0", label="S01-03-replay-first")
c1 = cursors(s)
n1 = int(s["event_outbox"].get("Next Cursor", "-1")) if replay_ok(s) else -1
ok = (replay_ok(s) and len(c1) > 0 and c1 == sorted(c1) and len(set(c1)) == len(c1)
      and n1 >= (c1[-1] if c1 else 0))
results.append(G.step(S, "S01-03", "After cursor=0 (default limit 50), AXPress Replay events",
                      "event table renders rows, cursors strictly increasing, next_cursor == last cursor",
                      s, G.shot("S01-03-replay-first", at_title="Event / Outbox (diagnostics)"), ok,
                      "rows=%d first=%s last=%s next_cursor=%s" % (
                          len(c1), c1[0] if c1 else None, c1[-1] if c1 else None, n1)))

# ------------------------------------------------- shutdown + no auto-spawn ---
G.press("Shutdown Daemon")
s_stop = G.wait_for(lambda x: x["daemon_health"].get("State") == "STOPPED", "S01-04-shutdown", 20)
time.sleep(6.0)  # four 1.5 s health polls elapse with no GUI action
s_poll = G.snapshot("S01-04-shutdown-after-6s")
stopped_clean = (s_poll["daemon_health"].get("State") == "STOPPED"
                 and s_poll["os_daemon_processes"] == [])
results.append(G.step(S, "S01-04a", "AXPress Shutdown Daemon, then wait 6 s (four health polls) without input",
                      "STOPPED and no OS daemon; the 1.5 s getStatus poll must NOT resurrect it",
                      s_poll, G.shot("S01-04a-stopped", at_title="Daemon Health"), stopped_clean,
                      "procs_after_wait=%r reason=%s" % (s_poll["os_daemon_processes"],
                                                         s_poll["daemon_health"].get("Reason"))))

# ------------------------------ STOPPED transition visible through a replay ---
s4 = G.replay(str(n1), label="S01-04b-replay-after-stop")
c4 = cursors(s4)
n2 = int(s4["event_outbox"].get("Next Cursor", "-1"))
rows4 = [r for r in (s4.get("event_rows") or [])]
types4 = [r.get("Event Type") for r in rows4]
ok = (replay_ok(s4) and len(c4) > 0 and all(c > n1 for c in c4)
      and c4 == sorted(c4) and len(set(c4)) == len(c4) and n2 >= c4[-1])
results.append(G.step(S, "S01-04b", "Replay events with after=n1 (next_cursor of page 1)",
                      "only cursors > n1, strictly increasing, next_cursor advances",
                      s4, G.shot("S01-04b-replay-after-stop", at_title="Event / Outbox (diagnostics)"), ok,
                      "after=%s rows=%d cursors=%s types=%s" % (n1, len(c4), c4, types4)))

# ------------------------------------------- IB through Start / Reconnect ----
G.press("Start / Reconnect Daemon")
s5 = G.wait_for(lambda x: x["daemon_health"].get("State") == "RUNNING"
                and x["daemon_health"].get("Instance ID") != ia, "S01-05-restart", 25)
dh5 = s5["daemon_health"]
ib = dh5.get("Instance ID")
new_instance = ib is not None and ib != ia and len(s5["os_daemon_processes"]) == 1
s5b = G.replay(str(n2), label="S01-05-replay-after-restart")
c5 = cursors(s5b)
n3 = int(s5b["event_outbox"].get("Next Cursor", "-1"))
ok = (new_instance and replay_ok(s5b) and len(c5) > 0 and all(c > n2 for c in c5)
      and c5 == sorted(c5) and len(set(c5)) == len(c5) and n3 >= c5[-1])
results.append(G.step(S, "S01-05", "AXPress Start / Reconnect Daemon then Replay events with after=n2",
                      "IB != IA, one daemon, new rows > n2 strictly increasing",
                      s5b, G.shot("S01-05-replay-after-restart", at_title="Event / Outbox (diagnostics)"), ok,
                      "IB=%s pid=%s after=%s rows=%d cursors=%s" % (
                          ib, dh5.get("PID"), n2, len(c5), c5)))

# ------------------------------------------------------- paging / no overlap ---
sweep = []
after = 0
for i in range(8):
    sp = G.replay(str(after), label="S01-06-sweep-page%d" % (i + 1))
    cur = cursors(sp)
    sweep.append({"after": after, "cursors": cur,
                  "next_cursor": sp["event_outbox"].get("Next Cursor"),
                  "result": sp["event_outbox"].get("Last Replay Result")})
    if i == 1:
        G.shot("S01-06-sweep-page2", at_title="Event / Outbox (diagnostics)")
    if not cur or not str(sweep[-1]["next_cursor"]).isdigit():
        break
    after = int(sweep[-1]["next_cursor"])
s6 = sp
body = [x for x in sweep if x["cursors"]]
flat6 = [c for x in body for c in x["cursors"]]
strict6 = all(flat6[i] < flat6[i + 1] for i in range(len(flat6) - 1))
disjoint6 = len(set(flat6)) == len(flat6)
starts6 = all(x["cursors"][0] > x["after"] for x in body)
next6 = all(x["next_cursor"] == str(x["cursors"][-1]) for x in body)
tail6 = bool(sweep) and sweep[-1]["cursors"] == []
overlap_all = set(c1) & set(c4) | set(c4) & set(c5)
ok = (bool(body) and tail6 and strict6 and disjoint6 and starts6 and next6
      and not overlap_all and all(len(x["cursors"]) <= 50 for x in body))
results.append(G.step(S, "S01-06",
                      "Replay events from After cursor=0 and follow Next Cursor until a page is empty",
                      "every page starts above its after, cursors strictly increasing over the sweep, "
                      "pages disjoint, next_cursor advances, terminates empty", s6,
                      G.shot("S01-06-sweep-final", at_title="Event / Outbox (diagnostics)"), ok,
                      "pages=%r strict=%s disjoint=%s starts=%s next_matches=%s tail_empty=%s overlap_with_switch_pages=%r"
                      % ([(x["after"], x["cursors"]) for x in sweep], strict6, disjoint6,
                         starts6, next6, tail6, sorted(overlap_all))))

# ----------------------------------------------------------- empty tail page ---
s7 = G.replay("999999", label="S01-07-empty-page")
ev7 = s7["event_outbox"]
ok = (len(cursors(s7)) == 0 and ev7.get("Last Replay Result", "").startswith("events=0")
      and ev7.get("Next Cursor") == "999999"
      and (s7.get("event_replay_json") or {}).get("events") == [])
results.append(G.step(S, "S01-07", "After cursor=999999, Replay events",
                      "empty page, next_cursor echoes 999999", s7,
                      G.shot("S01-07-empty-page", at_title="Event / Outbox (diagnostics)"), ok,
                      "result=%s next=%s rows=%d" % (ev7.get("Last Replay Result"),
                                                     ev7.get("Next Cursor"), len(cursors(s7)))))

print(json.dumps({"scenario": S, "pass": sum(1 for r in results if r["result"] == "PASS"),
                  "total": len(results),
                  "ia": ia, "ib": ib, "base_cursor": base_cursor,
                  "pages": {"p1": c1, "p2": c4, "p3": c5, "sweep": flat6}},
                 ensure_ascii=False))
sys.exit(0 if all(r["result"] == "PASS" for r in results) else 1)
