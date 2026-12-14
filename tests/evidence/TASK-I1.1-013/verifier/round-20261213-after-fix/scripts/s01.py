#!/usr/bin/env python3
"""CLIENT-TASK-I1.1-013-01 — three platform providers run independently (AC-01)."""
import json
import sys
import time

import gx013b as G

S = "CLIENT-TASK-I1.1-013-01"
results = []
passes = 0


def rec(step_id, action, expected, snap, shot, ok, extra):
    global passes
    r = G.step(S, step_id, action, expected, snap, shot, ok, extra)
    results.append(r)
    if ok:
        passes += 1
    return r


# --------------------------------------------------------------- S01-01 ----
G.ensure_page()
s = G.snapshot("S01-01-identity")
br = (s.get("build_runtime") or {}).get("labels", {})
ok = (br.get("Commit") == G.HEAD and br.get("Contract Version") == "1.6.0"
      and br.get("Data Source") == "TAURI_IPC_REAL" and br.get("Mock Mode") == "DISABLED")
rec("S01-01", "Read Build & Runtime block", "Commit==4ffb8bd0…, Contract 1.6.0, TAURI_IPC_REAL, Mock Mode DISABLED",
    s, G.shot("S01-01-identity", at_title="Build & Runtime"), ok,
    "labels=%s" % json.dumps(br, ensure_ascii=False))

# --------------------------------------------------------------- S01-02 ----
# Frozen: Scan mode=full, Extra scan root blank, click Scan clients.
s = G.snapshot("S01-02-before")
d = s.get("discovery_inputs") or {}
root_before = d.get("Extra scan root (comma-separated, optional)")
G.press("Scan mode full")
time.sleep(0.6)
s = G.snapshot("S01-02-after-mode", write_file=False)
mode_state = s.get("discovery_radios") or {}
G.note("radio states after pressing 'Scan mode full': %s" % json.dumps(mode_state))
G.press("Scan clients")
s = G.wait_for(lambda x: (x.get("discovery_counters") or {}).get("CLI Discovered Count") not in (None, "—"),
               "S01-02-scan", 30)
dj = G.scan(s) or {}
scan1 = dj.get("scan_id")
cnt = G.counters(s)
mode_ok = "full" in " ".join(mode_state.keys())
ok = (scan1 is not None and dj.get("state") in ("completed", "partial") and mode_ok
      and root_before == "")
rec("S01-02", "Select Scan mode full (radio), Extra scan root left blank, click Scan clients",
    "Scan ID=S1 recorded with Scan state and the three discovery counters",
    s, G.shot("S01-02-scan1", at_title="Discovery (diagnostics)"), ok,
    "radios=%s root_before=%r scan_id=%s state=%s counters=%s raw=%s" % (
        list(mode_state.keys()), root_before, scan1, dj.get("state"),
        json.dumps(cnt, ensure_ascii=False), json.dumps(dj, ensure_ascii=False)[:600]))

# --------------------------------------------------------------- S01-03 ----
# Provider outcomes table: rows for every provider that is NOT usable on this
# host (per contract provider_failures = non-applicable/failed entries). The
# scanned (usable) provider must be observable with its own outcome via the
# per-provider cli.scan.progress payloads (S01-04).
s = G.snapshot("S01-03-provider-outcomes")
hdr = s.get("provider_table_header") or []
rows = s.get("provider_table_rows") or []
provs = {r.get("Provider"): r.get("Error Code") for r in rows}
ok = ("provider.apps.windows" in provs and "provider.apps.linux" in provs
      and provs.get("provider.apps.windows") == "PROVIDER_NOT_APPLICABLE_ON_HOST"
      and provs.get("provider.apps.linux") == "PROVIDER_NOT_APPLICABLE_ON_HOST")
macos_row = provs.get("provider.apps.macos")
rec("S01-03", "Read Provider outcomes table rows (macos/windows/linux)",
    "each platform provider observable with its own outcome; non-applicable rows show "
    "PROVIDER_NOT_APPLICABLE_ON_HOST; rows independent and not overwritten",
    s, G.shot("S01-03-provider-outcomes", at_title="Discovery (diagnostics)"), ok,
    "header=%s rows=%s (per contracts/ipc.schema.json provider_failures carries only "
    "non-applicable/failed providers; provider.apps.macos is usable on macOS so its "
    "outcome=scanned must be observable via cli.scan.progress payload in S01-04; "
    "table row for macos would be an empty-error row) macos_row=%r" % (
        hdr, json.dumps(rows, ensure_ascii=False), macos_row))

# --------------------------------------------------------------- S01-04 ----
# Event / Outbox: After cursor=0, Replay limit=50 (fresh profile DB, cursor<=1
# before the scan, so page 1 must carry exactly this scan's events).
s = G.replay("0", "50", "S01-04-replay")
rows = s.get("event_rows") or []
started = [r for r in rows if r.get("Event Type") == "cli.scan.started"]
progress = [r for r in rows if r.get("Event Type") == "cli.scan.progress"]
completed = [r for r in rows if r.get("Event Type") == "cli.scan.completed"]
raw_events = (s.get("event_replay_json") or {}).get("events") or []
prog_payloads = [e.get("payload", {}) for e in raw_events if e.get("event_type") == "cli.scan.progress"]
payload_provs = sorted({str(p.get("state", "")).split("=")[0] for p in prog_payloads})
payload_states = {str(p.get("state", "")).split("=")[0]: str(p.get("state", "")).split("=")[-1]
                  for p in prog_payloads}
ok = (len(started) == 1 and len(completed) == 1 and len(progress) >= 2
      and "provider.apps.macos" in payload_provs
      and "provider.apps.windows" in payload_provs
      and "provider.apps.linux" in payload_provs
      and payload_states.get("provider.apps.macos") == "scanned"
      and payload_states.get("provider.apps.windows") == "not_applicable"
      and payload_states.get("provider.apps.linux") == "not_applicable")
rec("S01-04", "After cursor=0, Replay limit=50, click Replay events; inspect event table "
               "and per-provider payloads from the rendered replay JSON",
    "exactly one cli.scan.started, one cli.scan.progress per provider whose payload names "
    "provider.apps.macos/windows/linux each with its own outcome, one cli.scan.completed",
    s, G.shot("S01-04-replay", at_title="Event / Outbox (diagnostics)"), ok,
    "started=%d progress=%d completed=%d payload_providers=%r payload_states=%s" % (
        len(started), len(progress), len(completed), payload_provs,
        json.dumps(payload_states, ensure_ascii=False)))

# --------------------------------------------------------------- S01-05 ----
s = G.snapshot("S01-05-reconcile")
dj = G.scan(s)
cnt = G.counters(s)
disc = dj.get("discovered_count")
failed = dj.get("failed_count")
three = [cnt.get("CLI Discovered Count"), cnt.get("Agent Clients Discovered Count"),
         cnt.get("Unclassified Candidates")]
try:
    total_ui = sum(int(x) for x in three if x is not None and x != "—")
except ValueError:
    total_ui = None
ok = (disc is not None and failed is not None and total_ui is not None
      and int(disc) == total_ui
      and failed == len([r for r in (s.get("provider_table_rows") or [])]))
rec("S01-05", "Reconcile cli.scan.completed discovered_count/failed_count with UI counters "
              "and provider outcomes table row count",
    "discovered_count == sum of the three UI counters; failed_count == provider outcomes rows",
    s, G.shot("S01-05-reconcile", at_title="Discovery (diagnostics)"), ok,
    "raw discovered_count=%s failed_count=%s ui_counters=%s ui_sum=%s provider_rows=%d" % (
        disc, failed, json.dumps(three), total_ui, len(s.get("provider_table_rows") or [])))

# --------------------------------------------------------------- S01-06 ----
G.press("Scan mode incremental")
time.sleep(0.6)
s = G.snapshot("S01-06-before-scan2", write_file=False)
G.note("radio states after pressing 'Scan mode incremental': %s"
       % json.dumps(s.get("discovery_radios") or {}))
G.press("Scan clients")
s = G.wait_for(lambda x: (G.scan(x) or {}).get("scan_id") not in (None, scan1),
               "S01-06-scan2", 30)
dj2 = G.scan(s)
scan2 = dj2.get("scan_id")
s3 = G.snapshot("S01-06-after-scan2")
rows2 = s3.get("provider_table_rows") or []
provs2 = {r.get("Provider") for r in rows2}
ok = (scan2 is not None and scan2 != scan1
      and "provider.apps.windows" in provs2 and "provider.apps.linux" in provs2
      and dj2.get("state") in ("completed", "partial"))
rec("S01-06", "Change Scan mode to incremental and click Scan clients again",
    "new Scan ID=S2, provider outcomes still independent, S1 rows not overwritten "
    "(S1 provider evidence persists in the event log)",
    s3, G.shot("S01-06-scan2", at_title="Discovery (diagnostics)"), ok,
    "scan1=%s scan2=%s scan2_state=%s provider_rows=%s counters=%s" % (
        scan1, scan2, dj2.get("state"), json.dumps(rows2, ensure_ascii=False),
        json.dumps(G.counters(s3), ensure_ascii=False)))

print("SUMMARY %s pass=%d total=%d scan1=%s scan2=%s" % (S, passes, len(results), scan1, scan2))
sys.exit(0 if passes == len(results) else 1)
