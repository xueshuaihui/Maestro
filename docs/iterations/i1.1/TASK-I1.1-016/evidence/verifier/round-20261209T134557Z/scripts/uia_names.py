"""Print the named nodes of a uia_dump.py output (compact evidence helper)."""
import json
import sys

path = sys.argv[1]
with open(path, "r", encoding="utf-8") as fh:
    data = json.load(fh)
for n in data.get("nodes", []):
    if n.get("name", "").strip():
        print("%-20s %-60r %s" % (n["type"], n["name"], n["rect"]))
print("TOTAL_NODES=%s TEXT_ITEMS=%s" % (data.get("total_nodes"), data.get("uia_text_item_count")))
