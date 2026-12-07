"""Crop a region out of a fresh full-window capture (image coordinates) -> PNG / grayscale PNG."""
import sys

import uiautomation as auto

import shotpy

TITLE = "Maestro Desktop Client"


def crop_raw(raw, W, H, x, y, w, h, gray=False, scale=1):
    out = bytearray(w * scale * h * scale * 3 + h * scale)
    stride_out = w * scale * 3 + 1
    for row in range(h):
        for k in range(scale):
            start = (row * scale + k) * stride_out
            out[start] = 0
            for col in range(w):
                s = (y + row) * (3 * W + 1) + 1 + (x + col) * 3
                r, g, b = raw[s], raw[s + 1], raw[s + 2]
                if gray:
                    v = int(0.299 * r + 0.587 * g + 0.114 * b)
                    r = g = b = v
                d = start + 1 + col * 3 * scale
                for rep in range(scale):
                    out[d + rep * 3] = r
                    out[d + rep * 3 + 1] = g
                    out[d + rep * 3 + 2] = b
    return bytes(out), w * scale, h * scale


def main():
    x, y, w, h = (int(v) for v in sys.argv[1:5])
    out = sys.argv[5]
    gray = len(sys.argv) > 6 and sys.argv[6] == "gray"
    scale = int(sys.argv[7]) if len(sys.argv) > 7 else 1
    win = auto.WindowControl(searchDepth=1, Name=TITLE)
    r = win.BoundingRectangle
    raw, W, H = shotpy.capture(r.left, r.top, r.right - r.left, r.bottom - r.top)
    data, w2, h2 = crop_raw(raw, W, H, x, y, w, h, gray=gray, scale=scale)
    shotpy.write_png(out, data, w2, h2)
    print(f"{out} {w2}x{h2} from window {W}x{H}")


if __name__ == "__main__":
    main()
