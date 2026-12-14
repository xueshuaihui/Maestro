"""Read-only SQLite probe for idempotency-ledger / migration evidence.

Usage: python dbprobe.py <out.json> [db]
Never writes: sqlite3 opened with mode=ro.
"""
import json
import os
import sqlite3
import sys
import time

ROOT = os.path.join(os.environ["LOCALAPPDATA"], "local.maestro.desktop")


def main():
    out = sys.argv[1]
    db = sys.argv[2] if len(sys.argv) > 2 else os.path.join(ROOT, "maestro.db")
    payload = {"captured_at_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
               "db": db, "exists": os.path.exists(db)}
    if os.path.exists(db):
        uri = "file:%s?mode=ro" % db.replace("\\", "/")
        con = sqlite3.connect(uri, uri=True, timeout=5)
        try:
            payload["schema_version"] = con.execute(
                "SELECT value FROM schema_meta WHERE key='schema_version'").fetchone()
            payload["migration_rows"] = con.execute(
                "SELECT key, value FROM schema_meta WHERE key LIKE 'migration.%.applied_at' "
                "ORDER BY key").fetchall()
            payload["table_count"] = con.execute(
                "SELECT count(*) FROM sqlite_master WHERE type='table'").fetchone()[0]
            try:
                payload["idempotency_count"] = con.execute(
                    "SELECT count(*) FROM command_idempotency").fetchone()[0]
                payload["idempotency_rows"] = con.execute(
                    "SELECT idempotency_key, command_name, state, substr(request_hash,1,16), "
                    "substr(response_json,1,160) FROM command_idempotency "
                    "ORDER BY rowid").fetchall()
            except sqlite3.Error as exc:
                payload["idempotency_error"] = str(exc)
        finally:
            con.close()
    with open(out, "w", encoding="utf-8", newline="\n") as fh:
        json.dump(payload, fh, ensure_ascii=False, indent=1)
    print(json.dumps({k: v for k, v in payload.items() if k != "idempotency_rows"}))
    return 0


if __name__ == "__main__":
    sys.exit(main())
