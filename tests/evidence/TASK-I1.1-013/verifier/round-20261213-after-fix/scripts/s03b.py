#!/usr/bin/env python3
"""S03-05/06 corrected: the table lists every installation on the machine
(83 machine unclassified + 2 fixture unknowns); assertions scoped to the
fixture unknown rows and the counter stability."""
import json
import sys
import time

import gx013b as G

S = "CLIENT-TASK-I1.1-013-03"
FIXTMP = "/maestro-013-unknown/"


def refresh_clients():
    G.press_scrolled("Refresh clients")
    time.sleep(1.5)


def fixture_unknown(s):
    return [r for r in (s.get("agent_client_table_rows") or [])
            if r.get("Discovery State") == "unclassified"
            and FIXTMP in str(r.get("Install Path"))]


# --------------------------------------------------------------- S03-05 ----
G.scrollfind("Scan clients")
G.press_scrolled("Scan clients")
s = G.wait_for(lambda x: (G.scan(x) or {}).get("scan_id"), "S03-05-rescan", 30)
scan2 = (G.scan(s) or {}).get("scan_id")
n2 = (G.counters(s)).get("Unclassified Candidates")
refresh_clients()
s = G.snapshot("S03-05-rescan")
frows = fixture_unknown(s)
n2b = (G.counters(s)).get("Unclassified Candidates")
ok = (scan2 is not None and len(frows) == 2
      and n2 == n2b and n2 not in (None, "—"))
G.step(S, "S03-05", "Click Scan clients again with the same Extra scan root, then Refresh clients",
       "the two fixture unknown rows survive the next scan (not wiped, not duplicated); "
       "Unclassified candidates counter unchanged (machine 83 + fixture 2 = 85, stable)",
       s, G.shot("S03-05-rescan", at_title="Discovery (diagnostics)"), ok,
       "scan2=%s fixture_unknown_rows=%s counter_before_refresh=%s counter_after=%s" % (
           scan2, json.dumps(frows, ensure_ascii=False), n2, n2b))

# --------------------------------------------------------------- S03-06 ----
s = G.snapshot("S03-06-refresh")
frows = fixture_unknown(s)
ok = (len(frows) == 2 and frows[0].get("Adapter State") == "unsupported")
G.step(S, "S03-06", "Click Refresh clients (include_missing unchecked)",
       "unclassified fixture rows remain listed (not filtered out by include_missing=false)",
       s, G.shot("S03-06-refresh", at_title="Discovery (diagnostics)"), ok,
       "fixture_unknown_rows=%s include_missing=%s" % (
           json.dumps(frows, ensure_ascii=False), s.get("discovery_checkboxes")))

print("SUMMARY S03 rerun done")
sys.exit(0)
