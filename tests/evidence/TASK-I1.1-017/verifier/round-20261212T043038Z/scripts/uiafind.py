"""Find UIA controls whose name contains a substring; write JSON, print ASCII summary."""
import json
import os
import sys

import dbread


def main():
    needle = sys.argv[1]
    out = sys.argv[2]
    types = sys.argv[3].split(",") if len(sys.argv) > 3 else None
    data = dbread.read()
    matches = [
        c for c in (data.get("controls") or [])
        if needle.lower() in (c.get("name") or "").lower()
        and (types is None or c.get("type") in types)
    ]
    payload = {"ok": data.get("ok"), "needle": needle, "matches": matches,
               "controls_total": len(data.get("controls") or [])}
    with open(out, "w", encoding="utf-8", newline="\n") as fh:
        json.dump(payload, fh, ensure_ascii=False, indent=1)
    print(json.dumps({"out": out, "matches": len(matches),
                      "types": [m["type"] for m in matches],
                      "count": payload["controls_total"]}))
    return 0


if __name__ == "__main__":
    sys.exit(main())
