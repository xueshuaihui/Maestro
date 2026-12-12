"""Auxiliary-only schema audit for CLIENT-TASK-I1.1-017-03.

Compares contracts/ipc.schema.json $defs/SystemStatus at the PR base (1.5.0)
with the PR head (1.6.0) and records that no pre-existing key was removed or
retyped. This is supporting evidence only; the acceptance evidence is the real
GUI system.getStatus round trip captured in scenarios/s03.json.
"""
import json
import os
import subprocess
import sys

import s17

BASE = "854b72d69c534ba2e8b56b1772b7dbe16ea9b97b"
REPO = r"C:\Users\xuesh\.maestro\worktrees\w-client-017"
NINE = ["instance_id", "pid", "parent_pid", "heartbeat_seq", "heartbeat_at",
        "started_at", "uptime_ms", "reason", "scan_state"]


def ss_of(doc):
    return doc["$defs"]["SystemStatus"]


raw_base = subprocess.run(["git", "show", BASE + ":contracts/ipc.schema.json"],
                          cwd=REPO, capture_output=True, text=True, check=True).stdout
base = json.loads(raw_base)
head = json.load(open(os.path.join(REPO, "contracts", "ipc.schema.json"), encoding="utf-8"))

bp = ss_of(base).get("properties", {})
hp = ss_of(head).get("properties", {})
removed = sorted(set(bp) - set(hp))
added = sorted(set(hp) - set(bp))
retyped = {k: {"base": bp[k], "head": hp[k]} for k in bp if k in hp and bp[k].get("type") != hp[k].get("type")}

s03 = json.load(open(os.path.join(s17.SCEN_DIR, "s03.json"), encoding="utf-8"))
raw_resp = s03["steps"][1]["raw_json"]

audit = {
    "auxiliary_only": True,
    "note": "supporting evidence only; the GUI system.getStatus round trip in "
            "scenarios/s03.json steps[1] is the acceptance evidence",
    "captured_at_utc": s17.utc(),
    "repo": REPO,
    "base_commit": BASE,
    "head_schema_title": head.get("title"),
    "base_schema_title": base.get("title"),
    "head_system_status_properties": sorted(hp),
    "base_system_status_properties": sorted(bp),
    "head_required": sorted(ss_of(head).get("required", [])),
    "base_required": sorted(ss_of(base).get("required", [])),
    "nine_formal_fields_present_head": {k: k in hp for k in NINE},
    "removed_keys": removed,
    "added_keys": added,
    "retyped_existing_keys": retyped,
    "scan_state_type": {"base": bp.get("scan_state"), "head": hp.get("scan_state")},
    "correlation_id_and_build_in_schema_both_versions": {
        "base": {"correlation_id": "correlation_id" in bp, "build": "build" in bp},
        "head": {"correlation_id": "correlation_id" in hp, "build": "build" in hp},
    },
    "real_response_keys": sorted(raw_resp),
    "real_response_has_all_six_legacy": {k: k in raw_resp for k in
                                          ["daemon_state", "db_state", "active_runs",
                                           "scan_state", "correlation_id", "build"]},
    "verdict": {
        "no_removed_or_retyped_keys": not removed and not retyped,
        "nine_formal_fields_in_schema": all(k in hp for k in NINE),
        "title_is_1_6_0": "1.6.0" in str(head.get("title")),
    },
}
path = s17.save_json("logs/schema-audit-03.json", audit)
print(json.dumps({"out": path, **audit["verdict"], "removed": removed,
                  "added": added, "retyped": retyped}, ensure_ascii=False, indent=1))
