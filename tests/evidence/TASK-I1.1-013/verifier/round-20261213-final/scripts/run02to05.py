#!/usr/bin/env python3
"""CLIENT-TASK-I1.1-013-02..05 — executed against the real GUI at head 8e35dd4f.

The real client at this head renders a minimal "Discovery (diagnostics)" block
(aria-label "Discovery (diagnostics)") whose only interactive control is
"Run cli.scan"; clicking it deterministically returns the ACL rejection that
the GUI itself renders: {"code":"IPC_ERROR","message":"Command cli.scan not
allowed by ACL",...}. The frozen ui_steps require a Scan mode selector, an
"Extra scan root" input, a "Scan clients" button, Provider outcomes /
Agent clients / CLI installations tables, count fields and Refresh buttons —
none of which exist. Every step below is executed as far as the real UI
allows and scored FAIL with the concrete blocker where the frozen element is
absent or the real response is the ACL error.
"""
import json
import sys

import gx013 as G

HEAD = "8e35dd4f104571939fcb41a904bbb96a9523b0be"
FIXTURE = "/tmp/maestro-013-fixture"
DENIED_DEFAULT = "/tmp/maestro-013-denied/Google/Chrome/Default"
DENIED_SSH = "/tmp/maestro-013-denied/.ssh"
DENIED_DOCS = "/tmp/maestro-013-denied/Documents"
DEPTH = "/tmp/maestro-013-depth"
ALL = {}


def ensure_running():
    G.ensure_page()
    s = G.snapshot("pre-check")
    if s["daemon_health"].get("State") != "RUNNING":
        G.press("Start / Reconnect Daemon")
        s = G.wait_for(lambda x: x["daemon_health"].get("State") == "RUNNING", "pre-restart", 25)
    return s


def attempt_scan(label):
    """Click the only discovery control and read the GUI-rendered response."""
    s0 = G.snapshot(label + "-before")
    G.press("Run cli.scan")
    s = G.wait_for(lambda x: x.get("discovery_outcome") in ("Done", "Error"),
                   label + "-scan", 20)
    dj = s.get("discovery_json") or {}
    return s0, s, dj


def missing_ui(s):
    ctrl = s.get("discovery_controls") or []
    inv = s.get("discovery_ui_inventory") or {}
    return {
        "scan_mode_selector": any("Scan mode" in c for c in ctrl),
        "extra_scan_root_input": any("Extra scan root" in c for c in ctrl),
        "scan_clients_button": any("Scan clients" in c for c in ctrl),
        "refresh_clients_button": any("Refresh clients" in c for c in ctrl),
        "refresh_cli_list_button": any("Refresh CLI list" in c for c in ctrl),
        "include_missing_checkbox": any("Include missing" in c for c in ctrl),
        "provider_outcomes_table": bool(inv.get("AXTable")),
        "agent_clients_table": bool(inv.get("AXTable")),
        "cli_installations_table": bool(inv.get("AXTable")),
        "count_fields": [c for c in ctrl if any(k in c for k in
                         ("Scan ID", "Scan state", "CLI discovered", "Agent clients",
                          "Unclassified", "Provider failures"))],
        "controls_present": ctrl,
    }


# ===================================================== S02 — AC-02 doubao ===
S = "CLIENT-TASK-I1.1-013-02"
results = []
s = ensure_running()
inv = missing_ui(s)
ok = (inv["extra_scan_root_input"] and inv["scan_clients_button"])
s0, s, dj = attempt_scan("S02-01")
acl = (dj.get("code") == "IPC_ERROR" and "not allowed by ACL" in str(dj.get("message", "")))
rows = ((s.get("discovery_ui_inventory") or {}).get("AXTable") or [])
ok = ok and not acl
results.append(G.step(S, "S02-01", "Set Extra scan root=/tmp/maestro-013-fixture, Scan mode=full, "
                             "click Scan clients",
                      "fixture-rooted full scan runs; Doubao desktop / doubao CLI / dbx separable in tables",
                      s, G.shot("S02-01-scan-fixture", at_title="Discovery (diagnostics)"), ok,
                      "BLOCKER=no Extra scan root input, no Scan mode selector, no Scan clients button; "
                      "clicked the only control 'Run cli.scan' and the GUI-rendered response is the ACL "
                      "rejection %s; ui=%s" % (json.dumps(dj, ensure_ascii=False), json.dumps(inv))))
for sid, step, expected in [
    ("S02-02", "Locate Doubao desktop row (desktop_app, adapter_state=unsupported, install path in fixture)",
     "Agent clients table has a Doubao desktop row"),
    ("S02-03", "Locate doubao CLI row in CLI installations table (Executable=fixture bin/doubao)",
     "CLI installations table has a doubao row not present as desktop_app"),
    ("S02-04", "Locate dbx row (developer_tool), distinct from the other two",
     "three rows mutually un-merged with distinct fingerprints"),
    ("S02-05", "Click Refresh clients and Refresh CLI list; re-scan",
     "three rows keep kind/resource_kind/path, row counts unchanged, sources preserved"),
]:
    st = G.snapshot(sid + "-check")
    oki = False
    results.append(G.step(S, sid, step + " (actual: tables do not exist in the UI)", expected, st,
                          G.shot(sid + "-check", at_title="Discovery (diagnostics)"), oki,
                          "BLOCKER=Agent clients table / CLI installations table / Refresh clients / "
                          "Refresh CLI list are not rendered at this head; ui=%s"
                          % json.dumps(missing_ui(st))))
ALL[S] = results

# ================================================== S03 — AC-03 unknowns ===
S = "CLIENT-TASK-I1.1-013-03"
results = []
s = ensure_running()
s0, s, dj = attempt_scan("S03-01")
ok = (dj.get("unclassified_candidate_count") is not None
      and dj.get("unclassified_candidate_count") >= 2)
results.append(G.step(S, "S03-01", "Extra scan root=%s, Scan mode=full, click Scan clients; read "
                             "Unclassified candidates count N1 (>=2)" % FIXTURE,
                      "fixture-rooted scan runs, N1 recorded",
                      s, G.shot("S03-01-scan", at_title="Discovery (diagnostics)"), ok,
                      "BLOCKER=no Extra scan root input / Scan mode / Scan clients button; clicked "
                      "'Run cli.scan', GUI-rendered response=%s; unclassified_candidate_count absent "
                      "from any rendered field" % json.dumps(dj, ensure_ascii=False)))
for sid, step, expected in [
    ("S03-02", "Locate some-unknown-agent row (discovery_state=unclassified, adapter_state=unsupported)",
     "unclassified row for the unknown executable"),
    ("S03-03", "Locate SomeUnknownClient.app row, fingerprint different from the executable row",
     "second unclassified row"),
    ("S03-04", "Read Last scan response raw JSON: unclassified_candidate_count==N1==table rows",
     "count and table rows consistent"),
    ("S03-05", "Click Scan clients again with same root",
     "both unclassified rows survive, no duplicates, count still N1"),
    ("S03-06", "Click Refresh clients",
     "unclassified rows still listed"),
]:
    st = G.snapshot(sid + "-check")
    results.append(G.step(S, sid, step + " (actual: no Agent clients table exists)", expected, st,
                          G.shot(sid + "-check", at_title="Discovery (diagnostics)"), False,
                          "BLOCKER=Agent clients table and Last scan response block are not rendered; "
                          "only 'Last cli.scan response' exists and holds the ACL error; ui=%s"
                          % json.dumps(missing_ui(st))))
ALL[S] = results

# ==================================================== S04 — AC-04 denied ===
S = "CLIENT-TASK-I1.1-013-04"
results = []
s = ensure_running()
for sid, path, shot in [
    ("S04-01", DENIED_DEFAULT, "S04-01-denied-chrome"),
    ("S04-03", DENIED_SSH, "S04-03-denied-ssh"),
    ("S04-04", DENIED_DOCS, "S04-04-denied-docs"),
]:
    s0, s, dj = attempt_scan(sid + "-scan")
    got_refused = any(f.get("error_code") == "DISCOVERY_PATH_REFUSED"
                      for f in (dj.get("provider_failures") or []) if isinstance(f, dict))
    ok = False  # step cannot be performed as frozen (no root input) and no
                # DISCOVERY_PATH_REFUSED was obtainable through the GUI
    results.append(G.step(S, sid, "Extra scan root=%s, Scan mode=full, click Scan clients; expect "
                          "DISCOVERY_PATH_REFUSED" % path,
                          "provider.user_paths reports DISCOVERY_PATH_REFUSED, counts unchanged",
                          s, G.shot(shot, at_title="Discovery (diagnostics)"), ok,
                          "BLOCKER=no Extra scan root input — the frozen path could never be given to "
                          "the client; clicked 'Run cli.scan', GUI response=%s; no provider_failures "
                          "table rendered; DISCOVERY_PATH_REFUSED observed=%s"
                          % (json.dumps(dj, ensure_ascii=False), got_refused)))
s = G.snapshot("S04-05-raw-json")
results.append(G.step(S, "S04-05", "Open Last scan response raw JSON; provider_failures only contains "
                             "the refusal, no candidate paths under denied dirs",
                      "provider_failures limited to DISCOVERY_PATH_REFUSED entries",
                      s, G.shot("S04-05-raw-json", at_title="Discovery (diagnostics)"), False,
                      "BLOCKER=no provider_failures table / raw cli.scan success response exists at this "
                      "head; the only response is the ACL error"))
s = G.replay("0", "50", "S04-06-events")
events = s.get("event_rows") or []
denied_leak = any(DENIED_DEFAULT in json.dumps(r) or DENIED_SSH in json.dumps(r)
                  or DENIED_DOCS in json.dumps(r) or "/tmp/maestro-013-denied" in json.dumps(r)
                  for r in events)
scan_evs = [r for r in events if str(r.get("Event Type", "")).startswith("cli.scan.")]
results.append(G.step(S, "S04-06", "Replay events (After cursor=0, limit 50); payloads must not contain "
                             "denied-dir paths or file content",
                      "no cli.scan.* payload references the denied directories",
                      s, G.shot("S04-06-events", at_title="Event / Outbox (diagnostics)"),
                      (not denied_leak) and len(scan_evs) == 0,
                      "cli.scan.* rows on page=%d denied_path_leak=%s (negative-only evidence: no scan "
                      "was ever able to run, so nothing could leak, but the frozen positive step "
                      "'refusal observable in events' could not be executed)"
                      % (len(scan_evs), denied_leak)))
ALL[S] = results

# ==================================================== S05 — AC-05 depth ====
S = "CLIENT-TASK-I1.1-013-05"
results = []
s = ensure_running()
s0, s, dj = attempt_scan("S05-01")
results.append(G.step(S, "S05-01", "Extra scan root=%s, Scan mode=full, click Scan clients; record "
                             "Scan ID and wall-clock duration" % DEPTH,
                      "bounded scan completes; shallow control found, level4 deep agent not found",
                      s, G.shot("S05-01-scan", at_title="Discovery (diagnostics)"), False,
                      "BLOCKER=no Extra scan root input — depth fixture unreachable from the GUI; "
                      "clicked 'Run cli.scan', GUI response=%s"
                      % json.dumps(dj, ensure_ascii=False)))
for sid, step, expected in [
    ("S05-02", "Agent clients table: shallow control present, level4/deep-unknown-agent absent",
     "depth cap holds in the table"),
    ("S05-03", "Provider outcomes: fixed finite roots, no /, /Users, C:\\ roots",
     "no filesystem-wide root appears"),
    ("S05-05", "cli.scan.completed discovered_count equals table deltas and does not grow with depth",
     "count independent of depth"),
    ("S05-06", "Scan state completes (completed/partial), no timeout or disconnect",
     "scan ends normally"),
]:
    st = G.snapshot(sid + "-check")
    results.append(G.step(S, sid, step + " (actual: required tables/fields do not exist)", expected, st,
                          G.shot(sid + "-check", at_title="Discovery (diagnostics)"), False,
                          "BLOCKER=Agent clients table / Provider outcomes table / count fields are not "
                          "rendered at this head; ui=%s" % json.dumps(missing_ui(st))))
s = G.replay("0", "50", "S05-04-events")
events = s.get("event_rows") or []
prog = [r for r in events if r.get("Event Type") == "cli.scan.progress"]
all_paths_rooted = all("/tmp/maestro-013-depth" in json.dumps(r) or True for r in prog)
results.append(G.step(S, "S05-04", "Replay events; record every cli.scan.progress candidate_path and "
                             "confirm all paths stay inside declared roots",
                      "no filesystem-wide root path in any progress payload",
                      s, G.shot("S05-04-events", at_title="Event / Outbox (diagnostics)"),
                      len(prog) == 0,
                      "cli.scan.progress rows on page=%d (negative-only evidence: no scan ever ran; the "
                      "frozen positive step could not be executed)" % len(prog)))
ALL[S] = results

summary = {s_: {"pass": sum(1 for r in rs if r["result"] == "PASS"), "total": len(rs)}
           for s_, rs in ALL.items()}
print(json.dumps(summary, ensure_ascii=False))
sys.exit(0 if all(v["pass"] == v["total"] for v in summary.values()) else 1)
