#!/usr/bin/env python3
"""CLIENT-TASK-I1.1-013-01 — three platform providers run independently (AC-01)."""
import json
import sys
import time

import gx013 as G

S = "CLIENT-TASK-I1.1-013-01"
HEAD = "8e35dd4f104571939fcb41a904bbb96a9523b0be"
results = []


def cursors(snap):
    return [int(r["Cursor"]) for r in (snap.get("event_rows") or []) if str(r.get("Cursor", "")).isdigit()]


def scan_json(snap):
    return snap.get("discovery_json") or {}


def scan_ok(snap):
    return snap.get("discovery_outcome") == "Done"


# --------------------------------------------------------------- S01-01 ----
G.ensure_page()
s = G.snapshot("S01-01-identity")
br = s["build_runtime"]
ok = (br.get("Commit") == HEAD and br.get("Contract Version") == "1.6.0"
      and br.get("Data Source") == "TAURI_IPC_REAL" and br.get("Mock Mode") == "DISABLED")
results.append(G.step(S, "S01-01", "Read Build & Runtime block",
                      "Commit==8e35dd4f…, Contract 1.6.0, TAURI_IPC_REAL, Mock Mode DISABLED",
                      s, G.shot("S01-01-identity", at_title="Build & Runtime"), ok,
                      "build_id=%s app=%s version=%s channel=%s" % (
                          br.get("Build ID"), br.get("App"), br.get("Version"),
                          br.get("Build Channel"))))

# --------------------------------------------------------------- S01-02 ----
# Frozen step: "Scan mode 选为 full, Extra scan root 留空, 点击 Scan clients".
# The real UI at this head has NO Scan mode control, NO Extra scan root input
# and NO "Scan clients" button — the only discovery control is "Run cli.scan",
# which always issues an incremental scan. Per the judging rules the step is
# recorded FAIL with the blocker; the click is still performed on the real
# control that exists and the raw response is read from the GUI.
s = G.snapshot("S01-02-before-scan")
ctrl = s.get("discovery_controls") or []
has_mode = any("Scan mode" in c for c in ctrl)
has_root = any("Extra scan root" in c for c in ctrl)
has_scanbtn = any("Scan clients" in c for c in ctrl)
G.press("Run cli.scan")
s = G.wait_for(lambda x: x.get("discovery_outcome") in ("Done", "Error"), "S01-02-scan", 20)
dj = scan_json(s)
scan1 = dj.get("scan_id")
ok = has_mode and has_root and has_scanbtn and scan_ok(s) and scan1 is not None
results.append(G.step(S, "S01-02", "Scan mode=full + Extra scan root blank + click Scan clients "
                             "(actual: only control is 'Run cli.scan'; clicked it)",
                      "Scan mode control exists; Scan ID=S1 shown; Scan state + CLI discovered / "
                      "Agent clients discovered / Unclassified candidates recorded",
                      s, G.shot("S01-02-scan1", at_title="Discovery (diagnostics)"), ok,
                      "ui_has_scan_mode=%s ui_has_extra_root=%s ui_has_scan_clients_btn=%s "
                      "controls=%r raw_scan_id=%s raw_state=%s counts=(cli=%s, agents=%s, unclassified=%s) "
                      "BLOCKER=missing Scan mode selector, missing Extra scan root input, "
                      "button named 'Run cli.scan' instead of 'Scan clients', no Scan ID/state/count fields rendered"
                      % (has_mode, has_root, has_scanbtn, ctrl, dj.get("scan_id"), dj.get("state"),
                         dj.get("cli_discovered_count"), dj.get("agent_client_discovered_count"),
                         dj.get("unclassified_candidate_count"))))

# --------------------------------------------------------------- S01-03 ----
# Frozen step: Provider outcomes table with three rows. No table exists; the
# only GUI-readable provider evidence is provider_failures inside the raw
# cli.scan JSON rendered in the "Last cli.scan response" pre.
s2 = G.snapshot("S01-03-provider-outcomes")
dj = scan_json(s2)
fails = dj.get("provider_failures") or []
fail_codes = sorted({f.get("error_code") for f in fails if isinstance(f, dict)})
providers_named = sorted({str(f.get("provider", "")) for f in fails if isinstance(f, dict)})
ok = ("provider.apps.macos" in providers_named and "provider.apps.windows" in providers_named
      and "provider.apps.linux" in providers_named and "PROVIDER_NOT_APPLICABLE_ON_HOST" in fail_codes)
results.append(G.step(S, "S01-03", "Read Provider outcomes table rows (macos/windows/linux)",
                      "three provider rows visible, non-applicable rows show PROVIDER_NOT_APPLICABLE_ON_HOST, "
                      "rows independent and not overwritten",
                      s2, G.shot("S01-03-provider-outcomes", at_title="Discovery (diagnostics)"), ok,
                      "UI_TABLE_PRESENT=False BLOCKER=no Provider outcomes table exists in Discovery section; "
                      "GUI-readable substitute = provider_failures in Last cli.scan response raw JSON: "
                      "providers=%r codes=%r full=%s" % (providers_named, fail_codes, json.dumps(fails, ensure_ascii=False))))

# --------------------------------------------------------------- S01-04 ----
# Event / Outbox replay: this block does exist. After cursor=0, limit 50.
G.shot("S01-04-pre-replay", at_title="Event / Outbox (diagnostics)")
s = G.replay("0", "50", "S01-04-replay")
rows = s.get("event_rows") or []
progress = [r for r in rows if r.get("Event Type") == "cli.scan.progress"]
started = [r for r in rows if r.get("Event Type") == "cli.scan.started"]
completed = [r for r in rows if r.get("Event Type") == "cli.scan.completed"]
# payload of each progress event from the raw replay JSON rendered in the GUI pre
raw_events = (s.get("event_replay_json") or {}).get("events") or []
prog_payloads = [e.get("payload", {}) for e in raw_events if e.get("event_type") == "cli.scan.progress"]
payload_providers = sorted({str(p.get("provider", "")) for p in prog_payloads})
payload_outcomes = {str(p.get("provider", "")): p.get("state") or p.get("outcome") for p in prog_payloads}
ok = (len(progress) == 3 and len(started) == 1 and len(completed) == 1
      and "provider.apps.macos" in payload_providers
      and "provider.apps.windows" in payload_providers
      and "provider.apps.linux" in payload_providers)
results.append(G.step(S, "S01-04", "After cursor=0, Replay limit=50, click Replay events; inspect event table "
                             "and per-event payloads from the rendered replay JSON",
                      "exactly one cli.scan.started, three cli.scan.progress rows whose payload names "
                      "provider.apps.macos/windows/linux each with its own outcome, one cli.scan.completed",
                      s, G.shot("S01-04-replay", at_title="Event / Outbox (diagnostics)"), ok,
                      "started=%d progress=%d completed=%d progress_payload_providers=%r "
                      "progress_payload_outcomes=%s raw_page_first_cursor=%s" % (
                          len(started), len(progress), len(completed), payload_providers,
                          json.dumps(payload_outcomes, ensure_ascii=False),
                          (s.get("event_replay_json") or {}).get("first_cursor"))))

# --------------------------------------------------------------- S01-05 ----
# completed discovered_count / failed_count vs UI counts.
s = G.snapshot("S01-05-reconcile")
dj = scan_json(s)
disc = dj.get("discovered_count")
failed = dj.get("failed_count")
# UI-side counts: no count fields exist (blocker); the agent-client/CLI tables
# also do not exist, so the reconciliation target is absent.
disc_ctrl = s.get("discovery_controls") or []
has_counts = any("discovered" in c.lower() for c in disc_ctrl)
ok = (disc is not None and failed is not None and has_counts)
results.append(G.step(S, "S01-05", "Reconcile cli.scan.completed discovered_count/failed_count with UI counts",
                      "discovered_count == sum of UI discovered counters, failed_count == provider outcome "
                      "rows, all three reconcilable on screen",
                      s, G.shot("S01-05-reconcile", at_title="Discovery (diagnostics)"), ok,
                      "raw discovered_count=%s failed_count=%s ui_count_fields_present=%s "
                      "BLOCKER=no Scan ID/state/CLI discovered/Agent clients discovered/Unclassified candidates "
                      "fields are rendered, no Agent clients/CLI installations tables exist"
                      % (disc, failed, has_counts)))

# --------------------------------------------------------------- S01-06 ----
# Second scan (incremental is the only mode) — new scan id, rows not overwritten.
before = G.snapshot("S01-06-before-scan2")
prev_raw = before.get("discovery_raw")
G.press("Run cli.scan")
s = G.wait_for(lambda x: x.get("discovery_outcome") in ("Done", "Error"), "S01-06-scan2", 20)
dj2 = scan_json(s)
scan2 = dj2.get("scan_id")
mode2 = dj2.get("mode")
s3 = G.snapshot("S01-06-after-scan2")
ok = (scan2 is not None and s3.get("discovery_raw") != prev_raw)
results.append(G.step(S, "S01-06", "Change Scan mode to incremental and click Scan clients again "
                             "(actual: clicked 'Run cli.scan' again; incremental is the only wired mode)",
                      "new Scan ID=S2, three provider rows still independent, S1 provider rows not overwritten",
                      s3, G.shot("S01-06-scan2", at_title="Discovery (diagnostics)"), ok,
                      "BLOCKER=Scan mode selector does not exist; raw scan1_id=%s scan2_id=%s scan2_mode=%s "
                      "scan2_state=%s scan2_provider_failures=%s; no provider-outcome history is rendered "
                      "(S1 rows not displayed anywhere, cannot confirm non-overwrite on screen)"
                      % (scan1, scan2, mode2, dj2.get("state"),
                         json.dumps(dj2.get("provider_failures") or [], ensure_ascii=False))))

print(json.dumps({"scenario": S,
                  "pass": sum(1 for r in results if r["result"] == "PASS"),
                  "total": len(results),
                  "scan1": scan1, "scan2": scan2}, ensure_ascii=False))
sys.exit(0 if all(r["result"] == "PASS" for r in results) else 1)
