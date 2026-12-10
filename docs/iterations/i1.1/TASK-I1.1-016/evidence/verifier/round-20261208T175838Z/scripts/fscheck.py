"""Read-only file-system evidence for the Tauri app-data DB/backup artifacts.

Usage: python fscheck.py <out.json> [db_path]
Never writes to the database: sqlite3 is opened with mode=ro.
"""
import hashlib
import json
import os
import sqlite3
import sys
import time

ROOT = os.path.join(os.environ["LOCALAPPDATA"], "local.maestro.desktop")


def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as fh:
        for chunk in iter(lambda: fh.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def file_info(path):
    if not os.path.exists(path):
        return {"path": path, "exists": False}
    st = os.stat(path)
    return {
        "path": path,
        "exists": True,
        "bytes": st.st_size,
        "mtime_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(st.st_mtime)),
        "sha256": sha256(path),
        "header_hex": open(path, "rb").read(16).hex(),
    }


def sqlite_probe(path):
    if not os.path.exists(path):
        return {"exists": False}
    uri = "file:%s?mode=ro" % path.replace("\\", "/")
    out = {"exists": True, "uri": uri}
    try:
        con = sqlite3.connect(uri, uri=True, timeout=5)
        try:
            out["tables"] = [r[0] for r in con.execute(
                "SELECT name FROM sqlite_master WHERE type='table' ORDER BY name")]
            try:
                out["schema_meta"] = dict(con.execute(
                    "SELECT key, value FROM schema_meta").fetchall())
            except sqlite3.Error as exc:
                out["schema_meta_error"] = str(exc)
            try:
                out["applied_ledger"] = con.execute(
                    "SELECT key, value FROM schema_meta WHERE key LIKE 'migration.%' "
                    "ORDER BY key").fetchall()
            except sqlite3.Error as exc:
                out["ledger_error"] = str(exc)
        finally:
            con.close()
    except sqlite3.Error as exc:
        out["open_error"] = str(exc)
    return out


def backups():
    d = os.path.join(ROOT, "backups")
    if not os.path.isdir(d):
        return {"dir": d, "exists": False, "files": []}
    files = []
    for name in sorted(os.listdir(d)):
        p = os.path.join(d, name)
        if os.path.isfile(p):
            info = file_info(p)
            if name.endswith(".meta"):
                try:
                    info["metadata"] = json.load(open(p, "r", encoding="utf-8"))
                except Exception as exc:
                    info["metadata_error"] = str(exc)
            files.append(info)
    return {"dir": d, "exists": True, "files": files}


def injections():
    d = os.path.join(ROOT, "diagnostics")
    out = {"dir": d, "exists": os.path.isdir(d), "entries": []}
    if os.path.isdir(d):
        for name in sorted(os.listdir(d)):
            p = os.path.join(d, name)
            if os.path.isfile(p):
                info = file_info(p)
                if name.endswith(".unstartable"):
                    info["text"] = open(p, "r", encoding="utf-8", errors="replace").read()
                out["entries"].append(info)
    return out


def main():
    out_path = sys.argv[1]
    db = sys.argv[2] if len(sys.argv) > 2 else os.path.join(ROOT, "maestro.db")
    payload = {
        "captured_at_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
        "root": ROOT,
        "db": file_info(db),
        "db_sqlite": sqlite_probe(db),
        "migrations_dir": os.path.join(ROOT, "migrations"),
        "migrations_dir_exists": os.path.isdir(os.path.join(ROOT, "migrations")),
        "migrations": [],
        "backups": backups(),
        "injection": injections(),
    }
    mdir = os.path.join(ROOT, "migrations")
    if os.path.isdir(mdir):
        for name in sorted(os.listdir(mdir)):
            p = os.path.join(mdir, name)
            if os.path.isfile(p):
                payload["migrations"].append(file_info(p))
    with open(out_path, "w", encoding="utf-8") as fh:
        json.dump(payload, fh, ensure_ascii=False, indent=1)
    print(json.dumps({
        "out": out_path,
        "db": {"exists": payload["db"].get("exists"),
               "bytes": payload["db"].get("bytes"),
               "sha256": payload["db"].get("sha256"),
               "schema_meta": payload["db_sqlite"].get("schema_meta"),
               "tables": payload["db_sqlite"].get("tables")},
        "migrations": [os.path.basename(m["path"]) + " " + m.get("sha256", "")[:16]
                       for m in payload["migrations"]],
        "backups": [os.path.basename(f["path"]) + " " + str(f.get("bytes")) + " "
                    + f.get("sha256", "")[:16] for f in payload["backups"]["files"]],
        "injection": [os.path.basename(e["path"]) + " " + str(e.get("bytes"))
                      for e in payload["injection"]["entries"]],
    }, ensure_ascii=False, indent=1))
    return 0


if __name__ == "__main__":
    sys.exit(main())
