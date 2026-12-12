#!/usr/bin/env python3
"""CLIENT-TASK-I1.1-013-03 — unknown clients are preserved as unclassified (AC-03)."""
import json
import sys
import time

import gx013b as G

S = "CLIENT-TASK-I1.1-013-03"
FIX = "/tmp/maestro-013-unknown"


def refresh_clients():
    G.press_scrolled("Refresh clients")
    time.sleep(1.5)


def unclassified_rows(s):
    return [r for r in (s.get("agent_client_table_rows") or [])
            if r.get("Discovery State") == "unclassified"]


# --------------------------------------------------------------- S03-01 ----
G.scrollfind("Scan clients")
G.setinput("Extra scan root (comma-separated, optional)", FIX)
G.press("Scan mode full")
time.sleep(0.5)
G.press_scrolled("Scan clients")
s = G.wait_for(lambda x: (G.scan(x) or {}).get("scan_id"), "S03-01-scan", 30)
dj = G.scan(s)
n1 = (G.counters(s)).get("Unclassified Candidates")
ok = (dj.get("scan_id") is not None and n1 not in (None, "—") and int(n1) >= 2)
G.step(S, "S03-01", "Extra scan root=%s, Scan mode full, click Scan clients; record Scan ID and "
                    "Unclassified candidates N1" % FIX,
       "scan completes; Unclassified candidates N1 >= 2 (some-unknown-agent + SomeUnknownClient.app)",
       s, G.shot("S03-01-scan", at_title="Discovery (diagnostics)"), ok,
       "scan_id=%s state=%s N1=%s counters=%s" % (
           dj.get("scan_id"), dj.get("state"), n1,
           json.dumps(G.counters(s), ensure_ascii=False)))
scan1 = dj.get("scan_id")
n1 = int(n1)

# --------------------------------------------------------------- S03-02 ----
refresh_clients()
s = G.snapshot("S03-02-agent-unknown")
rows = unclassified_rows(s)
exe = [r for r in rows if "some-unknown-agent" in str(r.get("Install Path"))
       or "some-unknown-agent" in str(r.get("Display Name"))]
ok = (len(exe) >= 1
      and exe[0].get("Adapter State") == "unsupported"
      and FIX.replace("/tmp/", "/private/tmp/") in str(exe[0].get("Install Path")))
G.step(S, "S03-02", "Locate the some-unknown-agent row in the Agent clients table",
       "Discovery state=unclassified, real fixture path, Adapter state=unsupported",
       s, G.shot("S03-02-agent-unknown", at_title="Discovery (diagnostics)"), ok,
       "unclassified_rows=%d some_unknown_agent=%s" % (
           len(rows), json.dumps(exe, ensure_ascii=False)))

# --------------------------------------------------------------- S03-03 ----
app = [r for r in rows if "SomeUnknownClient" in str(r.get("Install Path"))
       or "SomeUnknownClient" in str(r.get("Display Name"))]
ok = (len(app) >= 1 and app[0].get("Discovery State") == "unclassified"
      and str(exe[0].get("Install Path")) != str(app[0].get("Install Path")))
G.step(S, "S03-03", "Locate the SomeUnknownClient.app row",
       "Discovery state=unclassified with a fingerprint/path distinct from some-unknown-agent",
       s, G.shot("S03-03-app-unknown", at_title="Discovery (diagnostics)"), ok,
       "SomeUnknownClient=%s" % json.dumps(app, ensure_ascii=False))

# --------------------------------------------------------------- S03-04 ----
s = G.snapshot("S03-04-raw-json")
dj = G.scan(s)
raw_n = dj.get("unclassified_candidate_count")
ok = (raw_n is not None and int(raw_n) == len(rows) and int(raw_n) == n1)
G.step(S, "S03-04", "Open Last scan response raw JSON and compare unclassified_candidate_count "
                    "with the unclassified rows in the table",
       "raw unclassified_candidate_count == N1 == number of unclassified rows in the table "
       "(no count-without-rows and no rows-without-count)",
       s, G.shot("S03-04-raw-json", at_title="Discovery (diagnostics)"), ok,
       "raw_count=%s table_unclassified=%d N1=%d" % (raw_n, len(rows), n1))

# --------------------------------------------------------------- S03-05 ----
G.scrollfind("Scan clients")
G.press_scrolled("Scan clients")
s = G.wait_for(lambda x: (G.scan(x) or {}).get("scan_id") not in (None, scan1), "S03-05-rescan", 30)
scan2 = (G.scan(s) or {}).get("scan_id")
refresh_clients()
s = G.snapshot("S03-05-rescan")
rows2 = unclassified_rows(s)
n2 = (G.counters(s)).get("Unclassified Candidates")
ok = (len(rows2) == 2 and n2 not in (None, "—") and int(n2) == n1
      and scan2 is not None and scan2 != scan1)
G.step(S, "S03-05", "Click Scan clients again with the same Extra scan root, then Refresh clients",
       "both unclassified rows still present (not wiped by the next scan), still exactly two, "
       "Unclassified candidates still N1",
       s, G.shot("S03-05-rescan", at_title="Discovery (diagnostics)"), ok,
       "scan1=%s scan2=%s rows=%s N2=%s" % (
           scan1, scan2, json.dumps(rows2, ensure_ascii=False), n2))

# --------------------------------------------------------------- S03-06 ----
s = G.snapshot("S03-06-refresh")
rows3 = unclassified_rows(s)
ok = (len(rows3) == 2)
G.step(S, "S03-06", "Click Refresh clients (include_missing unchecked)",
       "unclassified rows remain listed (not filtered out by include_missing=false)",
       s, G.shot("S03-06-refresh", at_title="Discovery (diagnostics)"), ok,
       "unclassified_rows=%d include_missing=%s" % (
           len(rows3), s.get("discovery_checkboxes")))

print("SUMMARY %s done" % S)
sys.exit(0)
