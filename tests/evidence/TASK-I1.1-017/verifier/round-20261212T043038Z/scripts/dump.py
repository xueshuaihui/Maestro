"""Dump rendered diagnostics sections from the live WebView2 renderer.

Usage: python dump.py <tag> [section-name ...]
Writes uia/dump-<tag>.json (UTF-8) and prints only ASCII summary.
"""
import json
import os
import sys

import vlib

DEFAULT = [
    "Daemon Health",
    "Database (diagnostics)",
    "Failure Injection (diagnostics only)",
    "Build & Runtime",
]


def main():
    tag = sys.argv[1]
    wanted = sys.argv[2:] or DEFAULT
    st = vlib.cdp(tag)
    out = {
        "captured_at_utc": st.get("captured_at_utc"),
        "out": st.get("_out"),
        "scrollY": st.get("scrollY"),
        "modal": st.get("modal"),
        "idempotency_line": st.get("idempotency_line"),
        "sections": {},
    }
    for name in wanted:
        s = st["sections"].get(name, {})
        out["sections"][name] = {
            "rows": s.get("rows"),
            "ps": s.get("ps"),
            "buttons": s.get("buttons"),
            "checkboxes": s.get("checkboxes"),
            "table": s.get("table"),
            "pres": s.get("pres"),
        }
    path = os.path.join(vlib.UIA_DIR, "dump-" + tag + ".json")
    with open(path, "w", encoding="utf-8", newline="\n") as fh:
        json.dump(out, fh, ensure_ascii=False, indent=1)
    print(json.dumps({"out": path, "sections": list(out["sections"]), "bytes": os.path.getsize(path)}))
    return 0


if __name__ == "__main__":
    sys.exit(main())
