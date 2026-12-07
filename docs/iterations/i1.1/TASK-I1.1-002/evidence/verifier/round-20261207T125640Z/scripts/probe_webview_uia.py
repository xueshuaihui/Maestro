"""Probe how the WebView2 subtree is reachable from this UIA client."""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import uia_common as uc
import uiautomation as auto

win = uc.wait_window(30)
print("window:", win.Name, win.ClassName)

# 1) direct children
kids = win.GetChildren()
print("direct children:", [(k.ControlTypeName, k.ClassName) for k in kids])

pane = next((k for k in kids if k.ClassName == "WRY_WEBVIEW"), None)
print("pane found:", pane is not None)
if pane is not None:
    print("pane children (ControlView):", [(c.ControlTypeName, c.ClassName) for c in pane.GetChildren()])
    try:
        raw = auto.TreeWalker.RawViewWalker
        child = raw.GetFirstChild(pane)
        seen = []
        while child is not None and len(seen) < 40:
            seen.append((child.ControlTypeName, child.ClassName, (child.Name or "")[:40]))
            child = raw.GetNextSibling(child)
        print("pane raw children:", seen)
    except Exception as exc:
        print("raw walk error:", repr(exc))

    # 2) UIA search rooted at pane, deep
    for depth in (3, 8, 20):
        found = pane.Control(searchDepth=depth, Name="Show Loading")
        print(f"search Show Loading depth={depth}:", found.Exists(0.5, 0.2))

    # 3) walk tree via library helper
    try:
        import itertools
        nodes = []
        auto.WalkTree(pane, lambda c, d: nodes.append((d, c.ControlTypeName, (c.Name or "")[:30])) or True, maxDepth=6)
        print("WalkTree count:", len(nodes), "first:", nodes[:5])
    except Exception as exc:
        print("WalkTree error:", repr(exc))
