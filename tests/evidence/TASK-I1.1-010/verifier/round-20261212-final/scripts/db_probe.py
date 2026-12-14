#!/usr/bin/env python3
"""Read-only probe of main/scratch DB files and injection marker."""
import datetime
import hashlib
import json
import pathlib
import sqlite3
import sys

ROOT = pathlib.Path.home() / "Library/Application Support/local.maestro.desktop"
MAIN = ROOT / "maestro.db"
SCRATCH = ROOT / "diagnostics/failure-injection.db"
MARKER = pathlib.Path(str(SCRATCH) + ".unstartable")
EVID = pathlib.Path(__file__).resolve().parent.parent


def digest(p):
    return hashlib.sha256(p.read_bytes()).hexdigest() if p.exists() else None


def info(p):
    return {"path": str(p), "exists": p.exists(),
            "bytes": p.stat().st_size if p.exists() else None,
            "sha256": digest(p)}


payload = {
    "at_utc": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
    "label": sys.argv[1] if len(sys.argv) > 1 else "probe",
    "root": str(ROOT),
    "main_db": info(MAIN),
    "scratch_db": info(SCRATCH),
    "marker": info(MARKER),
    "marker_text": MARKER.read_text(errors="replace")[:800] if MARKER.exists() else None,
}
if SCRATCH.exists():
    try:
        con = sqlite3.connect("file:%s?mode=ro" % str(SCRATCH), uri=True, timeout=5)
        try:
            payload["scratch_tables"] = [r[0] for r in con.execute(
                "SELECT name FROM sqlite_master WHERE type='table' ORDER BY name")]
        finally:
            con.close()
    except Exception as exc:
        payload["scratch_tables_error"] = str(exc)

out = EVID / "logs" / ("db-probe-" + payload["label"] + ".json")
out.write_text(json.dumps(payload, ensure_ascii=False, indent=2))
print(json.dumps({
    "out": str(out), "main_exists": payload["main_db"]["exists"],
    "main_sha256": payload["main_db"]["sha256"],
    "scratch_exists": payload["scratch_db"]["exists"],
    "scratch_sha256": payload["scratch_db"]["sha256"],
    "marker_exists": payload["marker"]["exists"],
    "marker_has_code": "DB_MIGRATION_FAILED" in (payload["marker_text"] or ""),
}, ensure_ascii=False))
