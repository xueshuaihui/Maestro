"""Canonicalize captured stdout and reconcile every UI-visible correlation id."""
import json
import os
import shutil
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROUND = os.path.dirname(HERE)
LOG_DIR = os.path.join(ROUND, "logs")
SCEN_DIR = os.path.join(ROUND, "scenarios")
RAW = os.path.join(LOG_DIR, "client-stdout.log")
SAN = os.path.join(LOG_DIR, "client-stdout.sanitized.log")
DIAG = os.path.join(LOG_DIR, "client-diagnostic.log")

if os.path.exists(DIAG):
    shutil.copyfile(DIAG, RAW)


def check(cid, method, outcome, desktop_outcome=None):
    item = {"cid": cid, "method": method, "outcome": outcome}
    if desktop_outcome is not None:
        item["desktop_outcome"] = desktop_outcome
    return item


SPECS = {
    "s01": [
        check("cid-18efebf5c3e35c80-63", "db.migrate", "ok"),
        check("cid-18efebfe98909e2c-7f", "db.migrate", "ok"),
        check("cid-18efec0720c514dc-9a", "db.migrate", "idempotent_replay", "ok"),
        check("cid-18efec0f9ef36270-b4", "db.backup", "ok"),
        check("cid-18efec1b48003504-d8", "db.backup", "idempotent_replay", "ok"),
        check("cid-18efec286d1f2270-ff", "db.restore", "ok"),
    ],
    "s02": [
        check("cid-18efec3a3f4dff58-134", "db.migrate", "error"),
    ],
    "s03": [
        check("cid-18efec5c23b78d28-36", "db.restore", "ok"),
        check("cid-18efec664400f63c-55", "db.restore", "idempotent_replay", "ok"),
    ],
    "backfill_005": [
        check("cid-18efec7f221afd4c-1f", "db.migrate", "ok"),
        check("cid-18efec8768f72008-39", "db.backup", "ok"),
        check("cid-18efec8fab66cd00-52", "db.migrate", "ok"),
        check("cid-18efec9f0503d1a0-80", "db.migrate", "error"),
    ],
}

results = {}
for name, checks in SPECS.items():
    spec_path = os.path.join(SCEN_DIR, "audit-spec-%s.json" % name)
    out_path = os.path.join(LOG_DIR, "log-audit-%s.json" % name)
    spec = {"raw_log": RAW, "sanitized_log": SAN, "checks": checks}
    with open(spec_path, "w", encoding="utf-8") as fh:
        json.dump(spec, fh, ensure_ascii=False, indent=1)
    r = subprocess.run(
        [sys.executable, os.path.join(HERE, "audit.py"), spec_path, out_path],
        capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=120)
    results[name] = {
        "returncode": r.returncode,
        "stdout": r.stdout.strip(),
        "stderr": r.stderr.strip()[-500:],
        "checks": len(checks),
        "all_pass": r.returncode == 0,
    }
out = os.path.join(LOG_DIR, "final-audit-summary.json")
with open(out, "w", encoding="utf-8") as fh:
    json.dump(results, fh, ensure_ascii=False, indent=1)
print(json.dumps(results, ensure_ascii=False, indent=1))
