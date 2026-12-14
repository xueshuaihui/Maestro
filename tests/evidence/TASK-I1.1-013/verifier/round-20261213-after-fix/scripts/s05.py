#!/usr/bin/env python3
"""CLIENT-TASK-I1.1-013-05 — bounded scan face, depth cap, no whole-disk roots (AC-05)."""
import json
import os
import shutil
import sys
import time

import gx013b as G

S = "CLIENT-TASK-I1.1-013-05"
FIX = "/tmp/maestro-013-depth"
ROOT = "Extra scan root (comma-separated, optional)"
WHOLE_DISK_ROOTS = ("/", "/Users", "/Users/xuesh", "C:\\", "c:")


def scan(root, label):
    G.scrollfind("Scan clients")
    G.setinput(ROOT, root)
    G.press("Scan mode full")
    time.sleep(0.5)
    t0 = time.time()
    G.press_scrolled("Scan clients")
    s = G.wait_for(lambda x: (G.scan(x) or {}).get("scan_id"), label, 30)
    return s, time.time() - t0


def refresh_clients():
    G.press_scrolled("Refresh clients")
    time.sleep(1.5)


# --------------------------------------------------------------- S05-01 ----
s, wall = scan(FIX, "S05-01-scan")
dj = G.scan(s)
sid1 = dj.get("scan_id")
ok = (sid1 is not None and dj.get("state") in ("completed", "partial") and wall < 30)
G.step(S, "S05-01", "Extra scan root=%s, Scan mode full, click Scan clients; record Scan ID and "
                    "wall-clock duration" % FIX,
       "scan finishes within the bounded budget with state completed/partial; no timeout or "
       "frontend disconnect",
       s, G.shot("S05-01-scan", at_title="Discovery (diagnostics)"), ok,
       "scan_id=%s state=%s wall_seconds=%.1f counters=%s" % (
           sid1, dj.get("state"), wall, json.dumps(G.counters(s), ensure_ascii=False)))
c1 = counts = G.counters(s)
disc1 = dj.get("discovered_count")

# --------------------------------------------------------------- S05-02 ----
refresh_clients()
s = G.snapshot("S05-02-check")
rows = s.get("agent_client_table_rows") or []
shallow = [r for r in rows if "maestro-013-depth/SomeKnownClient.app" in str(r.get("Install Path"))]
deep = [r for r in rows if "deep-unknown-agent" in json.dumps(r)]
ok = (len(shallow) == 1 and len(deep) == 0)
G.step(S, "S05-02", "Refresh clients, then check the Agent clients table for the shallow control "
                    "and the level4 deep fixture",
       "shallow SomeKnownClient.app (root level, depth 0) is discovered; the deep-unknown-agent "
       "below level1/2/3/4 (depth 4 > DEPTH_CAP 3) is NOT present in the table",
       s, G.shot("S05-02-check", at_title="Discovery (diagnostics)"), ok,
       "shallow=%s deep_rows=%d" % (json.dumps(shallow, ensure_ascii=False), len(deep)))

# --------------------------------------------------------------- S05-03 ----
s = G.snapshot("S05-03-providers")
prows = s.get("provider_table_rows") or []
root_texts = json.dumps(prows, ensure_ascii=False)
whole_disk = [r for r in WHOLE_DISK_ROOTS if '"%s"' % r in root_texts]
ok = (len(prows) >= 2 and not whole_disk
      and all(p.get("Provider", "").startswith("provider.") for p in prows))
G.step(S, "S05-03", "Record all Provider outcomes rows for this scan",
       "root set stays the frozen finite roots; no whole-disk root ('/', '/Users', 'C:\\') "
       "appears in any provider row",
       s, G.shot("S05-03-providers", at_title="Discovery (diagnostics)"), ok,
       "provider_rows=%s whole_disk_hits=%r" % (
           json.dumps([{k: v for k, v in r.items()} for r in prows], ensure_ascii=False)[:900],
           whole_disk))

# --------------------------------------------------------------- S05-04 ----
s = G.replay("0", "50", "S05-04-events")
raw_events = (s.get("event_replay_json") or {}).get("events") or []
mine = [e for e in raw_events if (e.get("payload") or {}).get("scan_id") == sid1
        and e.get("event_type") == "cli.scan.progress"]
paths = [str((e.get("payload") or {}).get("candidate_path", "")) for e in mine]
allowed_prefixes = ("/Applications", "/Applications/WorkBuddy.app", "/opt/homebrew/Caskroom",
                    "/Users/xuesh/.vscode/extensions", FIX, "/usr/share/applications",
                    "/usr/local/share/applications", "/private/tmp/maestro-013-depth", "-",
                    "/System/Applications", "/usr/local/bin", "/usr/bin", "/bin", "/usr/sbin",
                    "/sbin", "/opt/homebrew/bin")
bad = [p for p in paths
       if p != "-" and not any(p == a or p.startswith(a + "/") for a in allowed_prefixes)]
whole = [p for p in paths if p in WHOLE_DISK_ROOTS]
ok = (len(mine) >= 2 and not bad and not whole)
G.step(S, "S05-04", "Replay events and record every cli.scan.progress candidate_path of this scan",
       "each candidate_path lies inside a provider's declared finite root or the Extra scan "
       "root; no whole-disk root path appears",
       s, G.shot("S05-04-events", at_title="Event / Outbox (diagnostics)"), ok,
       "progress_events=%d candidate_paths=%s outside_allowed=%r whole_disk=%r" % (
           len(mine), json.dumps(paths, ensure_ascii=False), bad, whole))

# --------------------------------------------------------------- S05-05 ----
# embed the deep fixture one level deeper, then rescan: count must not grow
lvl5 = FIX + "/level1/level2/level3/level4/level5"
os.makedirs(lvl5, exist_ok=True)
shutil.move(FIX + "/level1/level2/level3/level4/deep-unknown-agent",
            lvl5 + "/deep-unknown-agent")
s, wall2 = scan(FIX, "S05-05-rescan")
dj2 = G.scan(s)
sid2 = dj2.get("scan_id")
disc2 = dj2.get("discovered_count")
ok = (sid2 is not None and sid2 != sid1 and disc1 is not None and disc2 is not None
      and int(disc2) == int(disc1))
G.step(S, "S05-05", "Embed the deep fixture one level deeper (level5) and scan again",
       "discovered_count does not grow with directory depth (depth cap holds); scan still "
       "completes normally",
       s, G.shot("S05-05-rescan", at_title="Discovery (diagnostics)"), ok,
       "scan1=%s discovered1=%s scan2=%s discovered2=%s wall2=%.1f" % (
           sid1, disc1, sid2, disc2, wall2))

# --------------------------------------------------------------- S05-06 ----
ok = (dj2.get("state") in ("completed", "partial"))
G.step(S, "S05-06", "Confirm the scan ends with state completed/partial in the UI",
       "Scan state is completed or partial; no timeout, no frontend disconnect",
       s, G.shot("S05-06-check", at_title="Discovery (diagnostics)"), ok,
       "state=%s counters=%s" % (dj2.get("state"), json.dumps(G.counters(s), ensure_ascii=False)))

print("SUMMARY %s done" % S)
sys.exit(0)
