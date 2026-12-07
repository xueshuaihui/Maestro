"""Zoomed screenshot of the currently focused control (focus-ring evidence)."""
import sys

import uiautomation as auto

import shotpy

out = sys.argv[1]
margin = int(sys.argv[2]) if len(sys.argv) > 2 else 8
scale = int(sys.argv[3]) if len(sys.argv) > 3 else 4

f = auto.GetFocusedControl()
r = f.BoundingRectangle
x = max(0, r.left - margin)
y = max(0, r.top - margin)
w = (r.right - r.left) + margin * 2
h = (r.bottom - r.top) + margin * 2
w2, h2 = shotpy.capture_crop_zoom(x, y, w, h, out, scale)
print(f"{f.ControlTypeName} {f.Name[:40]!r} -> {out} {w2}x{h2}")
