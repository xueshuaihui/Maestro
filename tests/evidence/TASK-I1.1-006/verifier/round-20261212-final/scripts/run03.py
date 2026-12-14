#!/usr/bin/env python3
"""CLIENT-TASK-I1.1-006-03 — outbox recoverable after restart (AC-03), GUI-driven.

The outbox row of a health transition is enqueued already leased by the
producing instance, so the frozen observation order shows it as
`processing / attempts 0 / lease yes`. A graceful GUI shutdown ends that
instance with the lease still held; `Start / Reconnect Daemon` runs the
recovery pass and every later observation must show one terminal
`dispatch_unknown / attempts 1` row and exactly one `outbox.dispatch.unknown`
event for that outbox id.

A second pass repeats the same criterion after an abnormal SIGKILL so the
recovered-from-crash path is covered too.
"""
import json
import subprocess
import sys
import time

import gx006 as G

S = "CLIENT-TASK-I1.1-006-03"
G.ensure_page()
results = []
log = []


def rows(snap):
    return snap.get("outbox_rows") or []


def by_id(snap, oid):
    return next((r for r in rows(snap) if r.get("Outbox ID") == oid), None)


def unknown_events(snap):
    page = snap.get("event_replay_json") or {}
    out = []
    for e in page.get("events") or []:
        if e.get("event_type") != "outbox.dispatch.unknown":
            continue
        payload = e.get("payload")
        if isinstance(payload, str):
            try:
                payload = json.loads(payload)
            except Exception:
                payload = {}
        out.append({"cursor": e.get("cursor"), "event_id": e.get("event_id"),
                    "outbox_id": (payload or {}).get("outbox_id"),
                    "idempotency_key": (payload or {}).get("idempotency_key"),
                    "reason": (payload or {}).get("reason")})
    return out


def pending(snap):
    return [r for r in rows(snap)
            if r.get("State") == "processing" and r.get("Lease Owner Present") == "yes"
            and r.get("Attempts") == "0"]


# ---------------------------------------------------------------- S03-01 ------
G.press("Refresh Health")
s1 = G.wait_for(lambda x: x["daemon_health"].get("State") == "RUNNING", "S03-01-health", 15)
ia = s1["daemon_health"].get("Instance ID")
c0 = int(s1["event_outbox"].get("Event Cursor", "-1"))
pend1 = pending(s1)
ids1 = [r["Outbox ID"] for r in pend1]
ok = (s1["daemon_health"].get("State") == "RUNNING" and len(s1["os_daemon_processes"]) == 1
      and len(ids1) >= 1)
results.append(G.step(S, "S03-01", "AXPress Refresh Health; read the enqueue-time outbox rows",
                      "RUNNING with one real daemon; at least one row processing / 0 / lease yes",
                      s1, G.shot("S03-01-enqueued", at_value="Outbox ID"), ok,
                      "IA=%s c0=%s pending_ids=%r" % (ia, c0, ids1)))

# ---------------------------------------------------------------- S03-02 ------
s2 = G.replay(str(c0), label="S03-02-tail")
ok = (s2["event_outbox"].get("Last Replay Result", "").startswith("events=")
      and (s2.get("event_replay_json") or {}).get("events") == [])
results.append(G.step(S, "S03-02", "Replay events with after=event_cursor (%d)" % c0,
                      "tail page is empty, no IPC error", s2, G.shot("S03-02-tail", at_title="Event / Outbox (diagnostics)"), ok,
                      "result=%s" % s2["event_outbox"].get("Last Replay Result")))

# ---------------------------------------------------------------- S03-03 ------
G.press("Shutdown Daemon")
s3 = G.wait_for(lambda x: x["daemon_health"].get("State") == "STOPPED", "S03-03-stopped", 20)
time.sleep(1.5)
s3 = G.snapshot("S03-03-stopped-settled")
pub3 = s3.get("publication") or {}
ok = (s3["daemon_health"].get("State") == "STOPPED" and s3["os_daemon_processes"] == []
      and (pub3.get("exists") is False or (pub3.get("redacted") or {}).get("stopped") is True))
results.append(G.step(S, "S03-03", "AXPress Shutdown Daemon (real graceful stop of IA)",
                      "STOPPED, no OS daemon left; the rows stay leased by the dead instance",
                      s3, G.shot("S03-03-stopped", at_title="Daemon Health"), ok,
                      "procs=%r publication=%r" % (s3["os_daemon_processes"],
                                                   s3["publication"].get("redacted"))))

# ---------------------------------------------------------------- S03-04 ------
G.press("Start / Reconnect Daemon")
s4 = G.wait_for(lambda x: x["daemon_health"].get("State") == "RUNNING"
                and x["daemon_health"].get("Instance ID") != ia, "S03-04-restart", 25)
ib = s4["daemon_health"].get("Instance ID")
s4 = G.wait_for(lambda x: all((by_id(x, o) or {}).get("State") == "dispatch_unknown" for o in ids1),
                "S03-04-recovered", 20)
rec = [by_id(s4, o) for o in ids1]
ok = (ib is not None and ib != ia and len(s4["os_daemon_processes"]) == 1
      and all(r is not None and r.get("State") == "dispatch_unknown" for r in rec))
results.append(G.step(S, "S03-04", "AXPress Start / Reconnect Daemon",
                      "IB != IA; the rows IA left leased are now dispatch_unknown",
                      s4, G.shot("S03-04-recovered", at_value="Outbox ID"), ok,
                      "IB=%s rows=%r" % (ib, rec)))

# ---------------------------------------------------------------- S03-05 ------
s5 = s4
for _ in range(2):
    G.press("Refresh Health")
    s5 = G.wait_for(lambda x: x["daemon_health"].get("State") == "RUNNING", "S03-05-poll", 10)
tup5 = [(r.get("State"), r.get("Attempts"), r.get("Lease Owner Present"), r.get("Delivered At"))
        for r in (by_id(s5, o) for o in ids1)]
ok = (len(tup5) >= 1
      and all(t == ("dispatch_unknown", "1", "no", "—") for t in tup5))
results.append(G.step(S, "S03-05", "AXPress Refresh Health twice",
                      "every stranded row is dispatch_unknown / attempts 1 / lease no / delivered —",
                      s5, G.shot("S03-05-stable", at_value="Outbox ID"), ok, "tuples=%r" % (tup5,)))

# ---------------------------------------------------------------- S03-06 ------
s6 = G.replay(str(c0), label="S03-06-unknown-events")
unk = unknown_events(s6)
per = {o: [u for u in unk if u["outbox_id"] == o] for o in ids1}
ok = (s6["event_outbox"].get("Last Replay Result", "").startswith("events=")
      and all(len(v) == 1 for v in per.values())
      and all(v and (v[0]["idempotency_key"] or "").startswith("idem-") and v[0]["reason"]
              for v in per.values()))
last_cursor = max((v[0]["cursor"] for v in per.values() if v), default=None)
results.append(G.step(S, "S03-06", "Replay events from the pre-shutdown cursor %d" % c0,
                      "exactly one outbox.dispatch.unknown event per outbox_id, payload complete",
                      s6, G.shot("S03-06-unknown-events", at_value="Cursor"), ok,
                      "per_id=%r all_unknown=%r" % (
                          {k: [(u["cursor"], u["reason"]) for u in v] for k, v in per.items()},
                          [(u["outbox_id"][-12:], u["cursor"]) for u in unk])))

# ---------------------------------------------------------------- S03-07 ------
s7 = s6
tups = []
for _ in range(3):
    G.press("Refresh Health")
    s7 = G.wait_for(lambda x: x["daemon_health"].get("State") == "RUNNING", "S03-07-poll", 10)
    tups.append([(r.get("State"), r.get("Attempts")) for r in (by_id(s7, o) for o in ids1)])
ok = all(t == [("dispatch_unknown", "1")] * len(ids1) for t in tups)
results.append(G.step(S, "S03-07", "AXPress Refresh Health three more times",
                      "state and attempts unchanged on every later observation",
                      s7, G.shot("S03-07-unchanged", at_value="Outbox ID"), ok, "tuples=%r" % (tups,)))

# ---------------------------------------------------------------- S03-08 ------
s8 = G.replay(str(last_cursor), label="S03-08-after-unknown")
later = [u for u in unknown_events(s8) if u["outbox_id"] in ids1]
ok = (last_cursor is not None and not later)
results.append(G.step(S, "S03-08", "Replay events with after=%s (last unknown-event cursor)" % last_cursor,
                      "no second outbox.dispatch.unknown for the same outbox ids",
                      s8, G.shot("S03-08-after-unknown", at_value="Cursor"), ok,
                      "later=%r result=%s" % (later, s8["event_outbox"].get("Last Replay Result"))))

# ------------------------------------------------ abnormal kill (second pass) --
old_pid = int(s7["daemon_health"].get("PID") or 0)
old_iid = s7["daemon_health"].get("Instance ID")
G.press("Start / Reconnect Daemon")
new_pid = None
pub_new = {}
for _ in range(60):
    cand = [p["pid"] for p in G.daemon_procs() if p["pid"] != old_pid]
    pub = G.publication()
    red = pub.get("redacted") or {}
    if cand and red.get("instance_id") not in (None, old_iid):
        new_pid = cand[0]
        pub_new = red
        break
    time.sleep(0.05)
time.sleep(0.15)  # let the daemon finish its startup appends, no client tick yet
killed = False
if new_pid:
    r = subprocess.run(["kill", "-9", str(new_pid)], capture_output=True, text=True)
    killed = r.returncode == 0
    log.append("SIGKILL pid=%s rc=%s instance=%s" % (new_pid, r.returncode,
                                                     pub_new.get("instance_id")))
    print(log[-1])
time.sleep(1.2)
s9 = G.snapshot("S03-09-killed")
procs9 = s9["os_daemon_processes"]
pub9 = G.publication()
killed_instance = (pub_new.get("instance_id") or (pub9.get("redacted") or {}).get("instance_id")
                   or s9["daemon_health"].get("Instance ID"))
results.append(G.step(S, "S03-09", "AXPress Start / Reconnect, then SIGKILL the fresh daemon immediately",
                      "the daemon dies abnormally; the client reports DISCONNECTED and no OS daemon",
                      s9, G.shot("S03-09-killed", at_title="Daemon Health"),
                      bool(killed) and procs9 == [] and s9["daemon_health"].get("State") == "DISCONNECTED"
                      and killed_instance is not None,
                      "killed_pid=%s killed_instance=%s state=%s procs=%r publication=%r"
                      % (new_pid, killed_instance, s9["daemon_health"].get("State"), procs9,
                         pub9.get("redacted"))))

G.press("Start / Reconnect Daemon")
s10 = G.wait_for(lambda x: x["daemon_health"].get("State") == "RUNNING", "S03-10-restart2", 25)
ic = s10["daemon_health"].get("Instance ID")
s10r = G.replay(str(c0), label="S03-10-kill-events")
kill_events = [e for e in ((s10r.get("event_replay_json") or {}).get("events") or [])
               if e.get("aggregate_id") == killed_instance
               and e.get("event_type") == "daemon.health.changed"]
kill_ids = ["obx-" + e["event_id"] for e in kill_events]
s10 = G.wait_for(lambda x: kill_ids and all((by_id(x, o) or {}).get("State") == "dispatch_unknown"
                                           for o in kill_ids), "S03-10-recovered", 20)
rows_k = [by_id(s10, o) for o in kill_ids]
ok = (ic is not None and ic != killed_instance and len(s10["os_daemon_processes"]) == 1
      and len(kill_ids) >= 1
      and all(r is not None and r.get("State") == "dispatch_unknown"
              and r.get("Attempts") == "1" and r.get("Lease Owner Present") == "no"
              and r.get("Delivered At") == "—" for r in rows_k))
results.append(G.step(S, "S03-10", "AXPress Start / Reconnect Daemon after the SIGKILL",
                      "IC != the killed instance; the killed instance's transition row recovers to "
                      "dispatch_unknown / attempts 1 / lease no / delivered —",
                      s10, G.shot("S03-10-crash-recovered", at_value="Outbox ID"), ok,
                      "IC=%s killed=%s kill_ids=%r rows=%r"
                      % (ic, killed_instance, kill_ids, rows_k)))

unk_k = [u for u in unknown_events(s10r) if u["outbox_id"] in kill_ids]
per_k = {o: [u for u in unk_k if u["outbox_id"] == o] for o in kill_ids}
stable = []
for _ in range(2):
    G.press("Refresh Health")
    s12 = G.wait_for(lambda x: x["daemon_health"].get("State") == "RUNNING", "S03-11-poll", 10)
    stable.append([[r.get("State"), r.get("Attempts")] for r in (by_id(s12, o) for o in kill_ids)])
ok = (kill_ids and all(len(v) == 1 for v in per_k.values())
      and all(t == [["dispatch_unknown", "1"]] * len(kill_ids) for t in stable))
results.append(G.step(S, "S03-11", "Replay the kill pass events and refresh twice",
                      "exactly one unknown event per recovered outbox id and a stable terminal state",
                      s12, G.shot("S03-11-crash-stable", at_value="Outbox ID"), ok,
                      "per_id=%r stable=%r" % ({k: [(u["cursor"], u["reason"]) for u in v]
                                                for k, v in per_k.items()}, stable)))

print(json.dumps({"pass": sum(1 for r in results if r["result"] == "PASS"),
                  "total": len(results), "IA": ia, "IB": ib, "IC": ic,
                  "OB1": ids1, "kill_rows": kill_ids, "notes": log}, ensure_ascii=False))
sys.exit(0 if all(r["result"] == "PASS" for r in results) else 1)
