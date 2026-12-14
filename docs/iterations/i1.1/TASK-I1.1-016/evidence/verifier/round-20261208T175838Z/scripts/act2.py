"""One-shot CLI over vlib for interactive verification steps.

Commands:
  click <name> [wait_seconds]
  state <tag>            -> capture CDP state, print section summary
  uia <tag>              -> capture UIA dump, print control summary
  shot <tag>
  outcome <tag>          -> print rendered DB outcome/error lines + fields
"""
import json
import sys

import vlib


def main():
    cmd = sys.argv[1]
    if cmd == "click":
        wait = float(sys.argv[3]) if len(sys.argv) > 3 else 1.0
        print(json.dumps(vlib.click(sys.argv[2], wait=wait), ensure_ascii=False))
        return 0
    if cmd == "state":
        st = vlib.cdp(sys.argv[2])
        summary = {
            "tag": sys.argv[2],
            "out": st.get("_out"),
            "scrollY": st.get("scrollY"),
            "sections": {k: {"rows": v.get("rows"), "ps": v.get("ps"),
                             "buttons": [b["text"] + ("(disabled)" if b["disabled"] else "")
                                         for b in v.get("buttons") or []],
                             "checkboxes": v.get("checkboxes"),
                             "table": v.get("table")}
                         for k, v in st["sections"].items()},
            "modal": st.get("modal"),
            "idempotency_line": st.get("idempotency_line"),
        }
        print(json.dumps(summary, ensure_ascii=False, indent=1))
        return 0
    if cmd == "uia":
        print(json.dumps(vlib.uia(sys.argv[2]), ensure_ascii=False))
        return 0
    if cmd == "shot":
        print(json.dumps(vlib.shot(sys.argv[2])))
        return 0
    if cmd == "outcome":
        st = vlib.cdp(sys.argv[2])
        print(json.dumps({
            "out": st.get("_out"),
            "db_fields": vlib.db_fields(st),
            "outcome": vlib.outcome_line(st),
            "error": vlib.error_line(st),
            "idempotency": st.get("idempotency_line"),
            "backup_rows": vlib.backup_rows(st),
            "inj_fields": vlib.inj_fields(st),
            "modal": st.get("modal"),
        }, ensure_ascii=False, indent=1))
        return 0
    raise SystemExit("unknown command " + cmd)


if __name__ == "__main__":
    sys.exit(main())
