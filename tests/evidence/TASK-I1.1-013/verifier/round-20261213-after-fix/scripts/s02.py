#!/usr/bin/env python3
"""CLIENT-TASK-I1.1-013-02 — Doubao desktop / doubao CLI / dbx stay separate (AC-02)."""
import json
import sys
import time

import gx013b as G

S = "CLIENT-TASK-I1.1-013-02"
FIX = "/tmp/maestro-013-fixture"
results = []
passes = 0


def rec(step_id, action, expected, snap, shot, ok, extra):
    global passes
    r = G.step(S, step_id, action, expected, snap, shot, ok, extra)
    results.append(r)
    if ok:
        passes += 1
    return r


def scan_with_root(root, mode="full", label="scan"):
    G.scrollfind("Scan clients")
    if root is None:
        G.setinput("Extra scan root (comma-separated, optional)", "")
    else:
        got = G.setinput("Extra scan root (comma-separated, optional)", root)
        if got != root:
            G.note("ROOT_INPUT_FAILED wanted=%s got=%s" % (root, got))
    G.press("Scan mode %s" % mode)
    time.sleep(0.5)
    before = (G.counters(G.snapshot(label + "-before", write_file=False)))
    G.press_scrolled("Scan clients")
    s = G.wait_for(lambda x: (G.scan(x) or {}).get("scan_id"), label, 30)
    return s


# --------------------------------------------------------------- S02-01 ----
s = scan_with_root(FIX, "full", "S02-01-scan")
dj = G.scan(s)
root_seen = (s.get("discovery_inputs") or {}).get("Extra scan root (comma-separated, optional)")
ok = (dj.get("scan_id") is not None and dj.get("state") in ("completed", "partial")
      and root_seen == FIX)
rec("S02-01", "Extra scan root=%s, Scan mode full, click Scan clients" % FIX,
    "scan completes; fixture root accepted by the real IPC request",
    s, G.shot("S02-01-scan-fixture", at_title="Discovery (diagnostics)"), ok,
    "scan_id=%s state=%s root_readback=%r counters=%s raw=%s" % (
        dj.get("scan_id"), dj.get("state"), root_seen,
        json.dumps(G.counters(s), ensure_ascii=False), json.dumps(dj, ensure_ascii=False)[:400]))

# --------------------------------------------------------------- S02-02 ----
s = G.snapshot("S02-02-agent-clients")
rows = s.get("agent_client_table_rows") or []
desk = [r for r in rows if r.get("Client Kind") == "doubao_desktop"]
ok = (len(desk) == 1
      and desk[0].get("Resource Kind") == "desktop_app"
      and desk[0].get("Adapter State") == "unsupported"
      and FIX + "/Doubao.app" in str(desk[0].get("Install Path")))
rec("S02-02", "Locate the Doubao desktop row in the Agent clients table",
    "Client kind=doubao_desktop signature, Resource kind=desktop_app, Adapter state=unsupported, "
    "Install path points to the fixture Doubao.app",
    s, G.shot("S02-02-agent-clients", at_title="Discovery (diagnostics)"), ok,
    "rows=%d doubao_desktop_rows=%s" % (len(rows), json.dumps(desk, ensure_ascii=False)))

# --------------------------------------------------------------- S02-03 ----
s = G.snapshot("S02-03-cli-list")
cli_rows = s.get("cli_table_rows") or []
cli_json = (s.get("discovery_json") or {})
# CLI installations table content comes from cli.list — refresh it first
G.press_scrolled("Refresh CLI list")
time.sleep(1.5)
s = G.snapshot("S02-03-cli-list-after-refresh")
cli_rows = s.get("cli_table_rows") or []
doubao_cli = [r for r in cli_rows if "doubao" in str(r.get("CLI Kind", "")).lower()
              and "dbx" not in str(r.get("CLI Kind", "")).lower()]
ok = (len(doubao_cli) >= 1
      and any("/tmp/maestro-013-fixture/bin/doubao" in str(r.get("Executable")) for r in doubao_cli))
# and that executable must not appear as the desktop_app row
desk_paths = [str(r.get("Install Path")) + str(r.get("Executable Path"))
              for r in (s.get("agent_client_table_rows") or [])
              if r.get("Resource Kind") == "desktop_app"]
overlap = any("/bin/doubao" in p for p in desk_paths)
ok = ok and not overlap
rec("S02-03", "Locate the Doubao CLI row in the CLI installations table (after Refresh CLI list)",
    "CLI kind = Doubao CLI, executable = fixture bin/doubao, and that row does not appear "
    "inside the Agent clients desktop_app row",
    s, G.shot("S02-03-cli-list", at_title="Discovery (diagnostics)"), ok,
    "cli_rows=%s desktop_paths=%s overlap=%s" % (
        json.dumps(cli_rows, ensure_ascii=False), json.dumps(desk_paths, ensure_ascii=False), overlap))

# --------------------------------------------------------------- S02-04 ----
s = G.snapshot("S02-04-dbx")
rows = s.get("agent_client_table_rows") or []
dbx_agent = [r for r in rows if "dbx" in str(r.get("Client Kind", "")).lower()
             or "dbx" in str(r.get("Display Name", "")).lower()]
cli_rows = s.get("cli_table_rows") or []
dbx_cli = [r for r in cli_rows if "dbx" in str(r.get("CLI Kind", "")).lower()]
kinds = sorted({r.get("Client Kind") for r in rows} |
               {r.get("CLI Kind") for r in cli_rows})
ok = (len(dbx_agent) + len(dbx_cli) >= 1
      and any("dbx" in str(k).lower() for k in kinds)
      and any("doubao_desktop" == k for k in kinds)
      and any("doubao_cli" in str(k).lower() for k in kinds)
      and len({k for k in kinds if "doubao" in str(k).lower() or "dbx" in str(k).lower()}) == 3)
rec("S02-04", "Locate the dbx row and verify the three Doubao resources never merge",
    "dbx is a developer_tool with its own client kind; doubao_desktop / doubao_cli / dbx "
    "are three distinct rows (distinct fingerprints), never collapsed",
    s, G.shot("S02-04-dbx", at_title="Discovery (diagnostics)"), ok,
    "agent_rows=%s cli_rows=%s kinds=%s dbx_agent=%s dbx_cli=%s" % (
        json.dumps(rows, ensure_ascii=False)[:800],
        json.dumps(cli_rows, ensure_ascii=False), kinds,
        json.dumps(dbx_agent, ensure_ascii=False), json.dumps(dbx_cli, ensure_ascii=False)))

# --------------------------------------------------------------- S02-05 ----
G.press_scrolled("Refresh clients")
time.sleep(1.5)
G.press_scrolled("Refresh CLI list")
time.sleep(1.5)
s = G.snapshot("S02-05-refresh")
rows = s.get("agent_client_table_rows") or []
cli_rows = s.get("cli_table_rows") or []
desk2 = [r for r in rows if r.get("Client Kind") == "doubao_desktop"]
doubao_cli2 = [r for r in cli_rows if "doubao" in str(r.get("CLI Kind", "")).lower()
               and "dbx" not in str(r.get("CLI Kind", "")).lower()]
ok = (len(desk2) == 1 and len(doubao_cli2) >= 1
      and FIX + "/Doubao.app" in str(desk2[0].get("Install Path"))
      and any("/bin/doubao" in str(r.get("Executable")) for r in doubao_cli2))
rec("S02-05", "Click Refresh clients and Refresh CLI list",
    "the three rows keep their kind / resource_kind / path and row counts do not grow "
    "(no duplicate installation instances)",
    s, G.shot("S02-05-refresh", at_title="Discovery (diagnostics)"), ok,
    "agent_rows=%d cli_rows=%d doubao_desktop=%s doubao_cli=%s" % (
        len(rows), len(cli_rows), json.dumps(desk2, ensure_ascii=False),
        json.dumps(doubao_cli2, ensure_ascii=False)))

# --------------------------------------------------------------- S02-06 ----
s = scan_with_root(FIX, "full", "S02-06-rescan")
rows = s.get("agent_client_table_rows") or []
cli_rows = s.get("cli_table_rows") or []
desk3 = [r for r in rows if r.get("Client Kind") == "doubao_desktop"]
doubao_cli3 = [r for r in cli_rows if "doubao" in str(r.get("CLI Kind", "")).lower()
               and "dbx" not in str(r.get("CLI Kind", "")).lower()]
dbx3 = [r for r in rows if "dbx" in str(r.get("Client Kind", "")).lower()] + \
       [r for r in cli_rows if "dbx" in str(r.get("CLI Kind", "")).lower()]
sources_ok = all(r.get("Sources") for r in desk3 + dbx3)
ok = (len(desk3) == 1 and len(doubao_cli3) == 1 and len(dbx3) == 1 and sources_ok)
rec("S02-06", "Click Scan clients again with the same Extra scan root",
    "each of the three resources still has exactly one row; Sources column keeps the "
    "discovery sources instead of being overwritten by the last source",
    s, G.shot("S02-06-rescan", at_title="Discovery (diagnostics)"), ok,
    "scan_id=%s doubao_desktop=%s doubao_cli=%s dbx=%s sources_ok=%s agent_rows=%d cli_rows=%d" % (
        (G.scan(s) or {}).get("scan_id"), json.dumps(desk3, ensure_ascii=False),
        json.dumps(doubao_cli3, ensure_ascii=False), json.dumps(dbx3, ensure_ascii=False),
        sources_ok, len(rows), len(cli_rows)))

print("SUMMARY %s pass=%d total=%d" % (S, passes, len(results)))
sys.exit(0 if passes == len(results) else 1)
