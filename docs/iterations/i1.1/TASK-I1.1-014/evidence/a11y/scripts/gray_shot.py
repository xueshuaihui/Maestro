"""Grayscale (luminance) capture helper: capture a screen rect, convert to greyscale with
BT.601 weights, nearest-neighbour upscale, write PNG. Independent of shotpy's own
grayscale helper (kept separate so the conversion maths are auditable)."""
import sys

import shotpy


def capture_gray(x, y, w, h, path, scale=3):
    raw, ww, hh = shotpy.capture(x, y, w, h)
    stride_in = ww * 3 + 1
    stride_out = ww * scale * 3 + 1
    out = bytearray(stride_out * hh * scale)
    hue = 0
    for row in range(hh):
        gray_row = bytearray(ww * 3)
        base = row * stride_in + 1
        for col in range(ww):
            i = base + col * 3
            b = raw[i]
            g = raw[i + 1]
            r = raw[i + 2]
            v = int(0.299 * r + 0.587 * g + 0.114 * b + 0.5)
            j = col * 3
            gray_row[j] = v
            gray_row[j + 1] = v
            gray_row[j + 2] = v
        for k in range(scale):
            start = (row * scale + k) * stride_out
            out[start] = 0
            for col in range(ww):
                src = col * 3
                dst = start + 1 + col * 3 * scale
                out[dst:dst + 3 * scale] = gray_row[src:src + 3] * scale
    shotpy.write_png(path, bytes(out), ww * scale, hh * scale)
    return ww * scale, hh * scale


if __name__ == "__main__":
    x, y, w, h, path = (int(v) for v in sys.argv[1:5])
    print(capture_gray(x, y, w, h, sys.argv[5], scale=int(sys.argv[6]) if len(sys.argv) > 6 else 3))
