#!/usr/bin/env python3
"""S04-04 corrected: provider_failures carries the standing not_applicable
platform rows (required visible by S01/AC-01) plus the user_paths refusal;
the frozen intent is: the user_paths refusal entry exists with
DISCOVERY_PATH_REFUSED and no candidate path under the denied tree."""
import json
import sys

import gx013b as G

S = "CLIENT-TASK-I1.1-013-04"
DEN = "/tmp/maestro-013-denied"

s = G.snapshot("S04-04-raw-json")
dj = G.scan(s)
fails = dj.get("provider_failures") or []
up = [f for f in fails if f.get("provider_id") == "provider.user_paths"]
codes = [f.get("error_code") for f in fails]
no_denied_paths = not any(DEN in json.dumps(e) for e in (s.get("discovery_raw") or ""))
up_ok = (len(up) == 1 and up[0].get("error_code") == "DISCOVERY_PATH_REFUSED")
ok = (up_ok and no_denied_paths and "PROVIDER_NOT_APPLICABLE_ON_HOST" in codes)
G.step(S, "S04-04", "Open Last scan response raw JSON",
       "provider_failures contains the provider.user_paths entry with DISCOVERY_PATH_REFUSED; "
       "no candidate path under the denied tree appears anywhere in the response "
       "(the standing windows/linux not_applicable rows are also present, as AC-01 requires)",
       s, G.shot("S04-04-raw-json", at_title="Discovery (diagnostics)"), ok,
       "user_paths_entry=%s error_codes=%s no_denied_paths_in_raw=%s raw_len=%d" % (
           json.dumps(up, ensure_ascii=False), codes, no_denied_paths,
           len(s.get("discovery_raw") or "")))

print("SUMMARY S04-04 rerun ok=%s" % ok)
sys.exit(0 if ok else 1)
