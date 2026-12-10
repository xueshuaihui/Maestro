"""Collect correlation ids rendered in a diagnostics dump.

Usage: python collect_cids.py <out.json> <dump.json> [dump.json ...]
Extracts the DB block "Correlation ID", "Result Correlation ID", the
"Last DB Result" line and the Daemon Health correlation id from each dump.
Prints an ASCII summary.
"""
import json
import os
import re
import sys


def rows_of(dump):
    return dump.get("sections", {}).get("Database (diagnostics)", {})


def pick(rows, label):
    for r in rows or []:
        if r and r[0] == label:
            return r[1]
    return None


def main():
    out = sys.argv[1]
    payload = {"dumps": []}
    for path in sys.argv[2:]:
        with open(path, "r", encoding="utf-8") as fh:
            dump = json.load(fh)
        db = rows_of(dump)
        rows = db.get("rows") or []
        ps = db.get("ps") or []
        outcome = ""
        for p in ps:
            if "Last DB Result" in p:
                outcome = p.split("Last DB Result", 1)[1].strip()
        error = ""
        for p in ps:
            if "Last DB error:" in p:
                error = p.split("Last DB error:", 1)[1].strip()
        cid_re = re.compile(r"cid-[0-9a-f]+-[0-9a-f]+")
        payload["dumps"].append({
            "dump": os.path.basename(path),
            "captured_at_utc": dump.get("captured_at_utc"),
            "status_correlation_id": pick(rows, "Correlation ID"),
            "result_kind": pick(rows, "Result Kind"),
            "result_correlation_id": pick(rows, "Result Correlation ID"),
            "last_db_outcome": outcome,
            "last_db_error": error,
            "db_state": pick(rows, "DB State"),
            "schema_version": pick(rows, "Schema Version"),
            "backup_count": pick(rows, "Backup Count"),
            "cids_in_outcome": cid_re.findall(outcome + " " + error),
            "modal": dump.get("modal") is not None,
        })
    with open(out, "w", encoding="utf-8", newline="\n") as fh:
        json.dump(payload, fh, ensure_ascii=False, indent=1)
    print(json.dumps({"out": out, "dumps": len(payload["dumps"])}))
    for d in payload["dumps"]:
        print("%-34s status=%-22s result=%-22s kind=%-7s state=%-7s backups=%s"
              % (d["dump"], d["status_correlation_id"], d["result_correlation_id"],
                 d["result_kind"], d["db_state"], d["backup_count"]))
    return 0


if __name__ == "__main__":
    sys.exit(main())
