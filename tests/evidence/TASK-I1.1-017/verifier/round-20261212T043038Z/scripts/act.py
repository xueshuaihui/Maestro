"""Real GUI actions: mouse clicks and keyboard input against Maestro Desktop Client.

Uses Win32 SetCursorPos/mouse_event and keybd_event (real input injection),
plus UIA only for element lookup and verification.
"""
import argparse
import json
import sys
import time

import uiautomation as auto

from winctrl import get_window, TITLE


def find(win, name, ctype=None, nth=0, exact=True):
    matches = []
    for c in win.GetChildren():
        pass
    # recursive search using uiautomation control view
    def rec(ctrl, depth):
        if depth > 30:
            return
        try:
            nm = ctrl.Name or ""
            ct = ctrl.ControlTypeName
        except Exception:
            return
        ok = (nm == name) if exact else (name in nm)
        if ctype is not None:
            ok = ok and ct == ctype
        if ok:
            matches.append(ctrl)
        try:
            kids = ctrl.GetChildren()
        except Exception:
            kids = []
        for k in kids:
            rec(k, depth + 1)

    rec(win, 0)
    if nth >= len(matches):
        return None
    return matches[nth]


def real_click(x, y):
    """Real hardware-level mouse click (SetCursorPos + mouse_event)."""
    auto.Click(x, y, waitTime=0.05)


def center(ctrl):
    r = ctrl.BoundingRectangle
    return (r.left + r.right) // 2, (r.top + r.bottom) // 2


def cmd_click(args):
    win = get_window()
    try:
        win.SetFocus()
        time.sleep(0.15)
    except Exception:
        pass
    c = find(win, args.name, args.type, args.nth, exact=not args.contains)
    if c is None:
        print(json.dumps({"ok": False, "error": "element not found", "name": args.name}))
        return 2
    x, y = center(c)
    r = c.BoundingRectangle
    meta = {
        "clicked": args.name,
        "type": c.ControlTypeName,
        "point": [x, y],
        "rect": [r.left, r.top, r.right, r.bottom],
    }
    real_click(x, y)
    time.sleep(args.wait)
    print(json.dumps(dict({"ok": True}, **meta)))
    return 0


def cmd_type(args):
    auto.SetClipboardText(args.text)
    time.sleep(0.1)
    auto.SendKeys("{Ctrl}a", waitTime=0.1)
    auto.SendKeys("{Ctrl}v", waitTime=0.1)
    time.sleep(0.2)
    print(json.dumps({"ok": True, "typed_len": len(args.text)}))
    return 0


def cmd_keys(args):
    seq = args.seq
    for i, k in enumerate(seq.split(",")):
        auto.SendKeys(k.strip(), waitTime=0.25)
        time.sleep(args.interval)
    print(json.dumps({"ok": True, "sent": seq}))
    return 0


def cmd_focus(args):
    """Report current keyboard focus element and screenshot-ready rect."""
    f = auto.GetFocusedControl()
    out = {"automation_id": "", "name": "", "type": "", "class": "", "rect": []}
    if f is not None:
        r = f.BoundingRectangle
        out = {
            "automation_id": f.AutomationId or "",
            "name": (f.Name or "")[:120],
            "type": f.ControlTypeName,
            "class": f.ClassName or "",
            "rect": [r.left, r.top, r.right, r.bottom],
        }
    print(json.dumps(out, ensure_ascii=False))
    return 0


def cmd_dumpfocus(args):
    win = get_window()
    f = auto.GetFocusedControl()
    chain = []
    c = f
    while c is not None and len(chain) < 12:
        try:
            r = c.BoundingRectangle
            chain.append(
                {
                    "type": c.ControlTypeName,
                    "name": (c.Name or "")[:80],
                    "aid": c.AutomationId or "",
                    "rect": [r.left, r.top, r.right, r.bottom],
                }
            )
            c = c.GetParentControl()
        except Exception:
            break
    print(json.dumps({"chain": chain}, ensure_ascii=False, indent=1))
    return 0


def cmd_wheel(args):
    auto.SetCursorPos(args.x, args.y)
    time.sleep(0.2)
    for _ in range(args.times):
        if args.down:
            auto.WheelDown(waitTime=0.15)
        else:
            auto.WheelUp(waitTime=0.15)
        time.sleep(0.15)
    print(json.dumps({"ok": True, "times": args.times, "down": args.down}))
    return 0


def main():
    p = argparse.ArgumentParser()
    sub = p.add_subparsers(dest="cmd", required=True)

    pc = sub.add_parser("click")
    pc.add_argument("name")
    pc.add_argument("--type", default=None)
    pc.add_argument("--nth", type=int, default=0)
    pc.add_argument("--wait", type=float, default=0.6)
    pc.add_argument("--contains", action="store_true")
    pc.set_defaults(func=cmd_click)

    pt = sub.add_parser("type")
    pt.add_argument("text")
    pt.set_defaults(func=cmd_type)

    pk = sub.add_parser("keys")
    pk.add_argument("seq", help="comma separated, e.g. '{Tab},{Tab}'")
    pk.add_argument("--interval", type=float, default=0.35)
    pk.set_defaults(func=cmd_keys)

    pf = sub.add_parser("focus")
    pf.set_defaults(func=cmd_focus)

    pd = sub.add_parser("dumpfocus")
    pd.set_defaults(func=cmd_dumpfocus)

    pw = sub.add_parser("wheel")
    pw.add_argument("--x", type=int, default=800)
    pw.add_argument("--y", type=int, default=500)
    pw.add_argument("--times", type=int, default=3)
    pw.add_argument("--up", dest="down", action="store_false")
    pw.set_defaults(func=cmd_wheel, down=True)

    args = p.parse_args()
    sys.exit(args.func(args))


if __name__ == "__main__":
    main()
