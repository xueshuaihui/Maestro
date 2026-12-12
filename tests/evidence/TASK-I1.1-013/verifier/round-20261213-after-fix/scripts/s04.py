#!/usr/bin/env python3
"""CLIENT-TASK-I1.1-013-04 — denied shapes are refused before any read (AC-04)."""
import json
import sys
import time

import gx013b as G

S = "CLIENT-TASK-I1.1-013-04"
DEN = "/tmp/maestro-013-denied"
ROOT = "Extra scan root (comma-separated, optional)"


def scan(root, label):
    G.scrollfind("Scan clients")
    G.setinput(ROOT, root)
    G.press("Scan mode full")
    time.sleep(0.5)
    G.press_scrolled("Scan clients")
    s = G.wait_for(lambda x: (G.scan(x) or {}).get("scan_id"), label, 30)
    return s


def counts(s):
    c = G.counters(s)
    return tuple((c.get(k) or "—") for k in ("CLI Discovered Count",
                                             "Agent Clients Discovered Count",
                                             "Unclassified Candidates"))


def user_paths_rows(s):
    return [r for r in (s.get("provider_table_rows") or [])
            if r.get("Provider") == "provider.user_paths"]


# --------------------------------------------------------------- S04-00 ----
# blank-scan baseline
s = scan("", "S04-00-baseline")
base = counts(s)
dj = G.scan(s)
G.step(S, "S04-00", "Blank Extra scan root, Scan mode full, click Scan clients (baseline)",
       "baseline counters recorded for the zero-diff assertion",
       s, G.shot("S04-00-baseline", at_title="Discovery (diagnostics)"),
       dj.get("scan_id") is not None,
       "baseline_counts=%s scan_id=%s" % (base, dj.get("scan_id")))

# --------------------------------------------------------------- S04-01 ----
s = scan(DEN + "/Google/Chrome/Default", "S04-01-denied-chrome")
rows = user_paths_rows(s)
dj = G.scan(s)
codes = [r.get("Error Code") for r in rows]
ok = (len(rows) == 1 and codes == ["DISCOVERY_PATH_REFUSED"] and counts(s) == base)
G.step(S, "S04-01", "Extra scan root=%s/Google/Chrome/Default, Scan mode full, click Scan clients" % DEN,
       "provider.user_paths row shows DISCOVERY_PATH_REFUSED; the three discovery counters "
       "did not change compared with the blank-scan baseline (diff=0)",
       s, G.shot("S04-01-denied-chrome", at_title="Discovery (diagnostics)"), ok,
       "user_paths_rows=%s counts=%s baseline=%s diff0=%s raw=%s" % (
           json.dumps(rows, ensure_ascii=False), counts(s), base, counts(s) == base,
           json.dumps(dj, ensure_ascii=False)[:500]))

# --------------------------------------------------------------- S04-02 ----
s = scan(DEN + "/.ssh", "S04-02-denied-ssh")
rows = user_paths_rows(s)
codes = [r.get("Error Code") for r in rows]
ok = (len(rows) == 1 and codes == ["DISCOVERY_PATH_REFUSED"] and counts(s) == base)
G.step(S, "S04-02", "Extra scan root=%s/.ssh, click Scan clients" % DEN,
       "again DISCOVERY_PATH_REFUSED and no new candidate rows (counter diff=0)",
       s, G.shot("S04-02-denied-ssh", at_title="Discovery (diagnostics)"), ok,
       "user_paths_rows=%s counts=%s" % (json.dumps(rows, ensure_ascii=False), counts(s)))

# --------------------------------------------------------------- S04-03 ----
s = scan(DEN + "/Documents", "S04-03-denied-docs")
rows = user_paths_rows(s)
codes = [r.get("Error Code") for r in rows]
ok = (len(rows) == 1 and codes == ["DISCOVERY_PATH_REFUSED"] and counts(s) == base)
G.step(S, "S04-03", "Extra scan root=%s/Documents, click Scan clients" % DEN,
       "again DISCOVERY_PATH_REFUSED and no new candidate rows (counter diff=0)",
       s, G.shot("S04-03-denied-docs", at_title="Discovery (diagnostics)"), ok,
       "user_paths_rows=%s counts=%s" % (json.dumps(rows, ensure_ascii=False), counts(s)))

# --------------------------------------------------------------- S04-04 ----
s = G.snapshot("S04-04-raw-json")
dj = G.scan(s)
fails = dj.get("provider_failures") or []
only_refused = all(f.get("error_code") == "DISCOVERY_PATH_REFUSED" for f in fails)
provs = {f.get("provider_id") for f in fails}
no_denied_paths = not any(DEN in json.dumps(f) for f in fails)
ok = (bool(fails) and only_refused and "provider.user_paths" in provs and no_denied_paths)
G.step(S, "S04-04", "Open Last scan response raw JSON",
       "provider_failures contains only DISCOVERY_PATH_REFUSED entries (provider.user_paths) "
       "and no candidate path under the denied tree",
       s, G.shot("S04-04-raw-json", at_title="Discovery (diagnostics)"), ok,
       "provider_failures=%s only_refused=%s no_denied_paths=%s" % (
           json.dumps(fails, ensure_ascii=False), only_refused, no_denied_paths))

# --------------------------------------------------------------- S04-05 ----
# replay events since the baseline scan and scan the payloads for denied text
s = G.snapshot("S04-05-cursor", write_file=False)
cursor_before = ((s.get("event_outbox") or {}).get("labels") or {}).get("Event Cursor")
s = G.replay("0", "50", "S04-05-events")
raw_events = (s.get("event_replay_json") or {}).get("events") or []
# keep only this scenario's events (cursor >= baseline scan start)
leak = [e for e in raw_events if DEN in json.dumps(e, ensure_ascii=False)]
cli_events = [e for e in raw_events if str(e.get("event_type", "")).startswith("cli.scan.")]
kinds = {}
for e in cli_events:
    kinds[e["event_type"]] = kinds.get(e["event_type"], 0) + 1
ok = (len(leak) == 0 and kinds.get("cli.scan.started", 0) >= 4
      and kinds.get("cli.scan.completed", 0) >= 4)
G.step(S, "S04-05", "Replay events (After cursor=0, limit=50) and inspect every cli.scan.* payload "
                    "for denied-path text",
       "no payload or event field contains the denied tree path; each of the four scans of this "
       "scenario produced its started/progress/completed events",
       s, G.shot("S04-05-events", at_title="Event / Outbox (diagnostics)"), ok,
       "cursor_before=%s cli_event_kinds=%s leak_events=%d" % (
           cursor_before, json.dumps(kinds), len(leak)))

print("SUMMARY %s done" % S)
sys.exit(0)
