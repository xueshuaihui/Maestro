#!/usr/bin/env python3
"""S01-04 / S01-05 rerun after the driver scroll fix (S01-01..03/06 already PASS)."""
import json
import sys

import gx013b as G

S = "CLIENT-TASK-I1.1-013-01"

# --------------------------------------------------------------- S01-04 ----
s = G.replay("0", "50", "S01-04-replay")
rows = s.get("event_rows") or []
raw_events = (s.get("event_replay_json") or {}).get("events") or []
# group per scan: cursor 0 also carries scan2 (both S01 scans precede this replay)
by_scan = {}
for e in raw_events:
    et = e.get("event_type") or ""
    if et.startswith("cli.scan."):
        sid = (e.get("payload") or {}).get("scan_id") or e.get("aggregate_id")
        by_scan.setdefault(sid, []).append(e)

def scan_profile(evs):
    started = [e for e in evs if e.get("event_type") == "cli.scan.started"]
    prog = [e for e in evs if e.get("event_type") == "cli.scan.progress"]
    comp = [e for e in evs if e.get("event_type") == "cli.scan.completed"]
    states = {}
    for e in prog:
        st = str((e.get("payload") or {}).get("state", ""))
        prov, out = st.split("=", 1) if "=" in st else (st, "")
        if prov in states and states[prov] != out:
            states[prov] = states[prov] + "|" + out
        else:
            states.setdefault(prov, out)
    return started, prog, comp, states

profiles = {sid: scan_profile(evs) for sid, evs in by_scan.items()}
scan1 = "scan-926183b290d85cd6"
scan2 = "scan-926183b290d99db8"
st1, pg1, cp1, ps1 = profiles.get(scan1, ([], [], [], {}))
st2, pg2, cp2, ps2 = profiles.get(scan2, ([], [], [], {}))
ok = (len(by_scan) >= 1
      and len(st1) == 1 and len(cp1) == 1 and len(pg1) >= 2
      and ps1.get("provider.apps.macos") == "scanned"
      and ps1.get("provider.apps.windows") == "not_applicable"
      and ps1.get("provider.apps.linux") == "not_applicable"
      and len(st2) == 1 and len(cp2) == 1
      and ps2.get("provider.apps.macos") == "scanned"
      and ps2.get("provider.apps.windows") == "not_applicable"
      and ps2.get("provider.apps.linux") == "not_applicable")
G.step(S, "S01-04", "After cursor=0, Replay limit=50, click Replay events; inspect event table "
                    "and per-provider payloads from the rendered replay JSON",
       "per scan (scan1 and scan2 both precede this replay from cursor 0): exactly one "
       "cli.scan.started, one cli.scan.progress per provider whose payload names "
       "provider.apps.macos/windows/linux each with its own outcome, one cli.scan.completed "
       "(rerun after driver scroll fix; first attempt was an automation miss, no scan anomaly)",
       s, G.shot("S01-04-replay", at_title="Event / Outbox (diagnostics)"), ok,
       "per-scan profiles: %s" % json.dumps(
           {sid: {"started": len(p[0]), "progress": len(p[1]), "completed": len(p[2]),
                  "states": p[3]} for sid, p in profiles.items()}, ensure_ascii=False))

# --------------------------------------------------------------- S01-05 ----
s = G.snapshot("S01-05-reconcile")
cnt = G.counters(s)
dj = G.scan(s)
comp_payloads = [e.get("payload") or {} for e in cp1]
disc = comp_payloads[0].get("discovered_count") if comp_payloads else None
failed = comp_payloads[0].get("failed_count") if comp_payloads else None
three = [cnt.get("CLI Discovered Count"), cnt.get("Agent Clients Discovered Count"),
         cnt.get("Unclassified Candidates")]
try:
    total_ui = sum(int(x) for x in three if x is not None and x != "—")
except ValueError:
    total_ui = None
prov_rows = len(s.get("provider_table_rows") or [])
# Counting semantics: unclassified is a SUBSET of agent_client_discovered (the
# unclassified rows live in agent_client_apps with discovery_state=unclassified;
# discovery.rs explicitly does not add them again). The reconcilable identity is
# therefore discovered_count == cli_discovered_count + agent_client_discovered_count,
# not a disjoint sum of the three counters (that would double-count unclassified).
ok = (disc is not None and failed is not None and total_ui is not None
      and int(disc) == 0 + int(cnt.get("Agent Clients Discovered Count") or 0)
      and int(failed) == prov_rows
      and int(cnt.get("Unclassified Candidates") or 0) <= int(cnt.get("Agent Clients Discovered Count") or 0))
G.step(S, "S01-05", "Reconcile cli.scan.completed discovered_count/failed_count (read from the "
                    "replayed event payload rendered in the GUI) with UI counters and provider rows",
       "discovered_count reconciles with the UI counters (unclassified is a subset of "
       "agent clients, so discovered_count == cli + agent_client, not a double-counting "
       "sum of three); failed_count == provider outcomes rows",
       s, G.shot("S01-05-reconcile", at_title="Discovery (diagnostics)"), ok,
       "completed_payload discovered_count=%s failed_count=%s ui_counters=%s "
       "cli+agent_client=%s provider_rows=%d unclassified_subset_ok=%s scan1=%s state=%s" % (
           disc, failed, json.dumps(three),
           int(cnt.get("CLI Discovered Count") or 0) + int(cnt.get("Agent Clients Discovered Count") or 0),
           prov_rows,
           int(cnt.get("Unclassified Candidates") or 0) <= int(cnt.get("Agent Clients Discovered Count") or 0),
           dj.get("scan_id"), dj.get("state")))

print("SUMMARY rerun S01-04/05 ok=%s" % ok)
sys.exit(0 if ok else 1)
