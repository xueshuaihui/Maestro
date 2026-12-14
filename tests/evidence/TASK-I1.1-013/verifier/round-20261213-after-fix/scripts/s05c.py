#!/usr/bin/env python3
"""S05-04/05/06 final records, using the event-log pages walked via the GUI
Replay events control (snapshots S05-walk-*.json hold the raw event pages)."""
import json
import sys

import gx013b as G

S = "CLIENT-TASK-I1.1-013-05"
WHOLE_DISK_ROOTS = ("/", "/Users", "/Users/xuesh", "C:\\", "c:")

sid1 = "scan-926183b290cae996"  # scan with extra root, deep fixture at level1..4
sid2 = "scan-926183b290cb8016"  # rescan after embedding the deep fixture one level deeper

# collect both scans' events from the walked pages (already saved by the GUI replays)
comp, prog = {}, {}
pages = []
for i in range(3):
    try:
        s = json.load(open(str(G.EVID / ("logs/snapshot-S05-walk-%d.json" % i))))
    except FileNotFoundError:
        continue
    pages.append(s["label"])
    for e in (s.get("event_replay_json") or {}).get("events") or []:
        p = e.get("payload") or {}
        sid = p.get("scan_id")
        if not sid:
            continue
        et = e.get("event_type") or ""
        if et == "cli.scan.completed":
            comp[sid] = p
        elif et == "cli.scan.progress":
            prog.setdefault(sid, []).append(p)

# --------------------------------------------------------------- S05-04 ----
mine = prog.get(sid1) or []
paths = [str(p.get("candidate_path", "")) for p in mine]
allowed_prefixes = ("/Applications", "/opt/homebrew/Caskroom", "/Users/xuesh/.vscode/extensions",
                    "/tmp/maestro-013-depth", "/private/tmp/maestro-013-depth", "-",
                    "/usr/share/applications", "/usr/local/share/applications",
                    "/Users/xuesh/.local/share/applications")
bad = [p for p in paths
       if p != "-" and not any(p == a or p.startswith(a + "/") for a in allowed_prefixes)]
whole = [p for p in paths if p in WHOLE_DISK_ROOTS]
deep_leak = [p for p in paths if "level1" in p]
ok = (len(mine) == 7 and not bad and not whole and not deep_leak)
s = G.snapshot("S05-04-events")
G.step(S, "S05-04", "Replay events through the GUI (After cursor stepped 0/1477/1797, limit=50) "
                    "and record every cli.scan.progress candidate_path of this scan",
       "each candidate_path is the provider's own declared finite root (or '-' when the "
       "provider declares no fixed roots); no whole-disk root and no deep fixture path appears",
       s, G.shot("S05-04-events", at_title="Event / Outbox (diagnostics)"), ok,
       "walked_pages=%s progress_paths=%s outside_allowed=%r whole_disk=%r deep_leak=%r" % (
           pages, json.dumps(paths, ensure_ascii=False), bad, whole, deep_leak))

# --------------------------------------------------------------- S05-05 ----
d1 = (comp.get(sid1) or {}).get("discovered_count")
d2 = (comp.get(sid2) or {}).get("discovered_count")
ok = (d1 is not None and d2 is not None and int(d1) == int(d2))
G.step(S, "S05-05", "Embed the deep fixture one level deeper (level4 -> level5) and compare the "
                    "cli.scan.completed discovered_count of both scans",
       "discovered_count does not grow with directory depth (depth cap holds: the deep "
       "unknown fixture is invisible in both scans)",
       s, G.shot("S05-05-rescan", at_title="Discovery (diagnostics)"), ok,
       "scan1=%s discovered1=%s scan2=%s discovered2=%s completed_payloads=%s" % (
           sid1, d1, sid2, d2,
           json.dumps({"scan1": comp.get(sid1), "scan2": comp.get(sid2)}, ensure_ascii=False)))

# --------------------------------------------------------------- S05-06 ----
s2 = G.snapshot("S05-06-check")
dj2 = G.scan(s2)
ok = (dj2.get("state") in ("completed", "partial"))
G.step(S, "S05-06", "Confirm the latest scan shows state completed/partial in the UI",
       "Scan state is completed or partial; no timeout, no frontend disconnect",
       s2, G.shot("S05-06-check", at_title="Discovery (diagnostics)"), ok,
       "state=%s counters=%s" % (dj2.get("state"), json.dumps(G.counters(s2), ensure_ascii=False)))

print("SUMMARY S05 final records done")
sys.exit(0)
