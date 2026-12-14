"""Read-only probe of the scratch failure-injection database and its marker.

Usage: python injprobe.py <out.json>
"""
import json
import os
import sqlite3
import sys
import time

ROOT = os.path.join(os.environ["LOCALAPPDATA"], "local.maestro.desktop")


def main():
    out = sys.argv[1]
    db = os.path.join(ROOT, "diagnostics", "failure-injection.db")
    marker = db + ".unstartable"
    payload = {"captured_at_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
               "db": db, "db_exists": os.path.exists(db),
               "marker": marker, "marker_exists": os.path.exists(marker)}
    if os.path.exists(db):
        payload["db_bytes"] = os.path.getsize(db)
        with open(db, "rb") as fh:
            payload["header_hex"] = fh.read(16).hex()
        con = sqlite3.connect("file:%s?mode=ro" % db.replace("\\", "/"), uri=True, timeout=5)
        try:
            payload["tables"] = [r[0] for r in con.execute(
                "SELECT name FROM sqlite_master WHERE type='table' ORDER BY name")]
            try:
                payload["schema_meta"] = dict(con.execute(
                    "SELECT key, value FROM schema_meta").fetchall())
            except sqlite3.Error as exc:
                payload["schema_meta_error"] = str(exc)
        finally:
            con.close()
    if os.path.exists(marker):
        payload["marker_text"] = open(marker, "r", encoding="utf-8",
                                      errors="replace").read()
    with open(out, "w", encoding="utf-8", newline="\n") as fh:
        json.dump(payload, fh, ensure_ascii=False, indent=1)
    print(json.dumps({"out": out, "db_exists": payload["db_exists"],
                      "db_bytes": payload.get("db_bytes"),
                      "marker_exists": payload["marker_exists"],
                      "tables": payload.get("tables"),
                      "schema_meta": payload.get("schema_meta"),
                      "marker_code_present": "code=DB_MIGRATION_FAILED"
                      in payload.get("marker_text", "")}))
    return 0


if __name__ == "__main__":
    sys.exit(main())
