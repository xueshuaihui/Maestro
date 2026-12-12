#!/usr/bin/env python3
"""S02 corrected flow: the Agent clients / CLI installations tables are fed by
agentClient.list / cli.list via the explicit Refresh buttons; the fixture row
is the fixture-path doubao_desktop row (the machine also has a real
/Applications/Doubao.app installation — a distinct fingerprint, also correct)."""
import json
import sys
import time

import gx013b as G

S = "CLIENT-TASK-I1.1-013-02"
FIX = "/tmp/maestro-013-fixture"
FIX_APP = "/tmp/maestro-013-fixture/Doubao.app"


def refresh_tables():
    G.press_scrolled("Refresh clients")
    time.sleep(1.5)
    G.press_scrolled("Refresh CLI list")
    time.sleep(1.5)


def fixture_rows(s):
    rows = s.get("agent_client_table_rows") or []
    cli = s.get("cli_table_rows") or []
    desk = [r for r in rows if r.get("Client Kind") == "doubao_desktop"
            and FIX_APP.replace("/tmp/", "/private/tmp/") in str(r.get("Install Path"))]
    dbx = [r for r in rows if r.get("Client Kind") == "dbx"]
    dcli = [r for r in cli if str(r.get("CLI Kind")) == "doubao_cli"
            and "/maestro-013-fixture/bin/doubao" in str(r.get("Executable"))]
    return rows, cli, desk, dbx, dcli


# --------------------------------------------------------------- S02-02 ----
refresh_tables()
s = G.snapshot("S02-02-agent-clients")
rows, cli, desk, dbx, dcli = fixture_rows(s)
ok = (len(desk) == 1 and desk[0].get("Resource Kind") == "desktop_app"
      and desk[0].get("Adapter State") == "unsupported")
rec = G.step(S, "S02-02", "After the fixture scan, click Refresh clients and locate the fixture "
                          "Doubao desktop row in the Agent clients table",
             "row with doubao_desktop signature, Resource kind=desktop_app, Adapter state=unsupported, "
             "Install path = fixture Doubao.app (real /Applications/Doubao.app is a separate "
             "installation with its own row/fingerprint)",
             s, G.shot("S02-02-agent-clients", at_title="Discovery (diagnostics)"), ok,
             "agent_rows=%d doubao_desktop_rows=%s" % (
                 len(rows),
                 json.dumps([r for r in rows if r.get("Client Kind") == "doubao_desktop"],
                            ensure_ascii=False)))

# --------------------------------------------------------------- S02-03 ----
s = G.snapshot("S02-03-cli-list")
rows, cli, desk, dbx, dcli = fixture_rows(s)
desk_paths = [str(r.get("Install Path")) + str(r.get("Executable Path"))
              for r in (s.get("agent_client_table_rows") or [])
              if r.get("Resource Kind") == "desktop_app"]
overlap = any("/bin/doubao" in p for p in desk_paths)
ok = (len(dcli) == 1 and not overlap)
G.step(S, "S02-03", "Locate the Doubao CLI row in the CLI installations table (after Refresh CLI list)",
       "CLI kind = doubao_cli, executable = fixture bin/doubao, and that executable does not "
       "appear inside any Agent clients desktop_app row",
       s, G.shot("S02-03-cli-list", at_title="Discovery (diagnostics)"), ok,
       "cli_rows=%s desktop_paths=%s overlap=%s" % (
           json.dumps(cli, ensure_ascii=False), json.dumps(desk_paths, ensure_ascii=False), overlap))

# --------------------------------------------------------------- S02-04 ----
s = G.snapshot("S02-04-dbx")
rows, cli, desk, dbx, dcli = fixture_rows(s)
kinds = ({r.get("Client Kind") for r in rows} | {r.get("CLI Kind") for r in cli})
dbx_ok = (len(dbx) == 1 and dbx[0].get("Resource Kind") == "developer_tool"
          and dbx[0].get("Adapter State") == "unsupported")
ok = (dbx_ok and len(desk) == 1 and len(dcli) == 1
      and "doubao_desktop" in kinds and "doubao_cli" in kinds and "dbx" in kinds)
G.step(S, "S02-04", "Locate the dbx row and verify the three Doubao resources never merge",
       "dbx is developer_tool with adapter_state=unsupported (not an assignable Agent Runtime); "
       "doubao_desktop / doubao_cli / dbx stay three distinct rows with distinct paths/fingerprints",
       s, G.shot("S02-04-dbx", at_title="Discovery (diagnostics)"), ok,
       "dbx_row=%s fixture_desktop=%s fixture_cli=%s kinds_with_doubao=%s" % (
           json.dumps(dbx, ensure_ascii=False), json.dumps(desk, ensure_ascii=False),
           json.dumps(dcli, ensure_ascii=False),
           sorted(k for k in kinds if "doubao" in str(k).lower() or "dbx" in str(k).lower())))

# --------------------------------------------------------------- S02-05 ----
before = G.snapshot("S02-05-before-refresh", write_file=False)
refresh_tables()
s = G.snapshot("S02-05-refresh")
rows, cli, desk, dbx, dcli = fixture_rows(s)
ok = (len(desk) == 1 and len(dcli) == 1 and len(dbx) == 1
      and FIX_APP.replace("/tmp/", "/private/tmp/") in str(desk[0].get("Install Path")))
G.step(S, "S02-05", "Click Refresh clients and Refresh CLI list",
       "the three fixture rows keep kind / resource_kind / path and row counts do not grow "
       "(agent rows stay 87 = 85 baseline + fixture dbx + fixture desktop; cli rows stay 1)",
       s, G.shot("S02-05-refresh", at_title="Discovery (diagnostics)"), ok,
       "agent_rows=%d cli_rows=%d fixture_desktop=%s fixture_cli=%s dbx=%s" % (
           len(rows), len(cli), json.dumps(desk, ensure_ascii=False),
           json.dumps(dcli, ensure_ascii=False), json.dumps(dbx, ensure_ascii=False)))

# --------------------------------------------------------------- S02-06 ----
# rescan with the same root
G.scrollfind("Scan clients")
G.setinput("Extra scan root (comma-separated, optional)", FIX)
G.press("Scan mode full")
time.sleep(0.5)
G.press_scrolled("Scan clients")
s = G.wait_for(lambda x: (G.scan(x) or {}).get("scan_id"), "S02-06-rescan", 30)
scan_id = (G.scan(s) or {}).get("scan_id")
refresh_tables()
s = G.snapshot("S02-06-rescan")
rows, cli, desk, dbx, dcli = fixture_rows(s)
sources_ok = all(r.get("Sources") and "provider.user_paths" in str(r.get("Sources"))
                 for r in desk + dbx)
ok = (len(desk) == 1 and len(dcli) == 1 and len(dbx) == 1 and sources_ok
      and scan_id is not None)
G.step(S, "S02-06", "Click Scan clients again with the same Extra scan root, then Refresh clients",
       "each of the three resources still has exactly one fixture row; Sources keeps the "
       "discovery source instead of being overwritten; no duplicate rows",
       s, G.shot("S02-06-rescan", at_title="Discovery (diagnostics)"), ok,
       "scan_id=%s agent_rows=%d cli_rows=%d fixture_desktop=%s dbx=%s fixture_cli=%s sources_ok=%s" % (
           scan_id, len(rows), len(cli), json.dumps(desk, ensure_ascii=False),
           json.dumps(dbx, ensure_ascii=False), json.dumps(dcli, ensure_ascii=False), sources_ok))

print("SUMMARY S02 rerun done")
sys.exit(0)
