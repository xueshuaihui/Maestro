#!/usr/bin/env python3
"""S05-04/05/06 corrected: discovered_count lives in the cli.scan.completed
event payload (the raw CliScanResult has no discovered_count field); the
replay window is positioned at the tail of the event log where the two S05
scans live."""
import json
import sys
import time

import gx013b as G

S = "CLIENT-TASK-I1.1-013-05"
FIX = "/tmp/maestro-013-depth"
WHOLE_DISK_ROOTS = ("/", "/Users", "/Users/xuesh", "C:\\", "c:")

s = G.snapshot("S05-04-cursor", write_file=False)
cur = int(((s.get("event_outbox") or {}).get("labels") or {}).get("Event Cursor") or 0)
after = max(0, cur - 22)
s = G.replay(str(after), "50", "S05-04-events")
raw_events = (s.get("event_replay_json") or {}).get("events") or []
sid1 = "scan-926183b290cae996"
sid2 = "scan-926183b290cb8016"
comp = {}
prog = {}
for e in raw_events:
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
                    "/Users/xuesh/.local/share/applications", "/System/Applications",
                    "/usr/local/bin", "/usr/bin", "/bin", "/usr/sbin", "/sbin",
                    "/opt/homebrew/bin", "/opt/homebrew/Caskroom")
bad = [p for p in paths
       if p != "-" and not any(p == a or p.startswith(a + "/") for a in allowed_prefixes)]
whole = [p for p in paths if p in WHOLE_DISK_ROOTS]
deep_leak = [p for p in paths if "level1" in p and "level4" in p]
ok = (len(mine) >= 2 and not bad and not whole and not deep_leak)
G.step(S, "S05-04", "Replay events (After cursor=%d, limit=50) and record every cli.scan.progress "
                    "candidate_path of this scan" % after,
       "each candidate_path lies inside a provider's declared finite root or the Extra scan "
       "root; no whole-disk root and no deep fixture path appears",
       s, G.shot("S05-04-events", at_title="Event / Outbox (diagnostics)"), ok,
       "event_cursor_before=%d replayed=%d progress_paths=%s outside_allowed=%r whole_disk=%r "
       "deep_leak=%r" % (cur, len(raw_events), json.dumps(paths, ensure_ascii=False),
                         bad, whole, deep_leak))

# --------------------------------------------------------------- S05-05 ----
d1 = (comp.get(sid1) or {}).get("discovered_count")
d2 = (comp.get(sid2) or {}).get("discovered_count")
ok = (d1 is not None and d2 is not None and int(d1) == int(d2))
G.step(S, "S05-05", "Embed the deep fixture one level deeper (level5) and scan again; compare "
                    "cli.scan.completed discovered_count of both scans",
       "discovered_count does not grow with directory depth (depth cap holds: "
       "deep-unknown-agent is invisible in both scans)",
       s, G.shot("S05-05-rescan", at_title="Discovery (diagnostics)"), ok,
       "scan1=%s discovered1=%s scan2=%s discovered2=%s completed_payloads=%s" % (
           sid1, d1, sid2, d2,
           json.dumps({k: v for k, v in comp.items()}, ensure_ascii=False)[:500]))

# --------------------------------------------------------------- S05-06 ----
s2 = G.snapshot("S05-06-check")
dj2 = G.scan(s2)
ok = (dj2.get("state") in ("completed", "partial"))
G.step(S, "S05-06", "Confirm the latest scan shows state completed/partial in the UI",
       "Scan state is completed or partial; no timeout, no frontend disconnect",
       s2, G.shot("S05-06-check", at_title="Discovery (diagnostics)"), ok,
       "state=%s counters=%s" % (dj2.get("state"), json.dumps(G.counters(s2), ensure_ascii=False)))

print("SUMMARY S05 rerun done")
sys.exit(0)
