"""Print selected keys of a JSON evidence file: python showjson.py <file> [key ...]"""
import json
import sys

path = sys.argv[1]
keys = sys.argv[2:]
with open(path, "r", encoding="utf-8-sig") as fh:
    data = json.load(fh)
if not keys:
    print(json.dumps(data, ensure_ascii=False, indent=1))
else:
    print(json.dumps({k: data.get(k) for k in keys}, ensure_ascii=False, indent=1))
