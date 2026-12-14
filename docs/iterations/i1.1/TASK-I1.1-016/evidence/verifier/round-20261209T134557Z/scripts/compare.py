"""Compare DB evidence between two fscheck JSON files: python compare.py a.json b.json"""
import json
import sys

a = json.load(open(sys.argv[1], "r", encoding="utf-8"))
b = json.load(open(sys.argv[2], "r", encoding="utf-8"))
ta = a["db_sqlite"].get("tables")
tb = b["db_sqlite"].get("tables")
sa = (a["db_sqlite"].get("schema_meta") or {}).get("schema_version")
sb = (b["db_sqlite"].get("schema_meta") or {}).get("schema_version")
print(json.dumps({
    "tables_equal": ta == tb,
    "table_count_a": None if ta is None else len(ta),
    "table_count_b": None if tb is None else len(tb),
    "schema_version_a": sa,
    "schema_version_b": sb,
    "only_in_a": sorted(set(ta or []) - set(tb or [])),
    "only_in_b": sorted(set(tb or []) - set(ta or [])),
}, indent=1))
