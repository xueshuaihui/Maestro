"""Dismiss the Windows firewall prompt (Python) if still open by clicking 取消.
Read-only intent: decline network access; does not change firewall rules.
"""
import sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parent))
import uiautomation as auto

root = auto.GetRootControl()
found = []
for w in root.GetChildren():
    try:
        if w.ControlTypeName == "WindowControl" and ("安全" in (w.Name or "") or "Security" in (w.Name or "")):
            found.append(w)
    except Exception:
        pass

print("candidate dialogs:", [w.Name for w in found])
dismissed = False
for w in found:
    # look for a 取消 button
    btn = w.Control(searchDepth=6, Name="取消")
    if btn.Exists(1, 0.3):
        try:
            btn.GetInvokePattern().Invoke()
            dismissed = True
            print("clicked 取消 in", w.Name)
        except Exception as exc:
            print("invoke failed:", repr(exc))
print("dismissed:", dismissed)
