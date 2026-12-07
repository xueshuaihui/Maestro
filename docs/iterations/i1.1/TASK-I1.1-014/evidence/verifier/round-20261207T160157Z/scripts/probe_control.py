"""Probe a control's enabled/disabled state and accessibility markers via UIA."""
import json
import sys

import uiautomation as auto

TITLE = "Maestro Desktop Client"


def find(win, name, ctype=None):
    out = []

    def rec(ctrl, depth):
        if depth > 30:
            return
        try:
            nm = (ctrl.Name or "")
            ct = ctrl.ControlTypeName
        except Exception:
            return
        if nm == name and (ctype is None or ct == ctype):
            out.append(ctrl)
        try:
            for k in ctrl.GetChildren():
                rec(k, depth + 1)
        except Exception:
            pass

    rec(win, 0)
    return out


def main():
    names = sys.argv[1:]
    win = auto.WindowControl(searchDepth=1, Name=TITLE)
    result = {}
    for nm in names:
        ctrls = find(win, nm)
        entries = []
        for c in ctrls:
            try:
                ep = c.GetElement()
                info = {
                    "type": c.ControlTypeName,
                    "is_enabled": c.IsEnabled,
                    "rect": [
                        c.BoundingRectangle.left,
                        c.BoundingRectangle.top,
                        c.BoundingRectangle.right,
                        c.BoundingRectangle.bottom,
                    ],
                }
                try:
                    pat = ep.GetCurrentPattern(10010)  # UIA_IsEnabledPropertyId handled below
                    info["pattern"] = str(pat)
                except Exception:
                    pass
                info["is_keyboard_focusable"] = c.IsKeyboardFocusable
                info["help_text"] = c.HelpText if hasattr(c, "HelpText") else ""
                info["accelerator"] = c.AcceleratorKey if hasattr(c, "AcceleratorKey") else ""
                try:
                    info["aria_and_class"] = ep.CurrentClassName
                except Exception:
                    pass
                entries.append(info)
            except Exception as exc:  # noqa: BLE001
                entries.append({"error": str(exc)})
        result[nm] = entries
    print(json.dumps(result, ensure_ascii=False, indent=1))


if __name__ == "__main__":
    main()
