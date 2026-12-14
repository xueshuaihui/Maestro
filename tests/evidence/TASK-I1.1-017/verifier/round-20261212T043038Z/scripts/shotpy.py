"""Fast in-process window screenshot via GDI BitBlt -> PNG (no PIL dependency)."""
import ctypes
import ctypes.wintypes as wt
import struct
import sys
import zlib

user32 = ctypes.windll.user32
gdi32 = ctypes.windll.gdi32

SRCCOPY = 0x00CC0020
DIB_RGB_COLORS = 0
BI_RGB = 0

user32.GetDC.restype = ctypes.c_void_p
user32.GetDC.argtypes = [ctypes.c_void_p]
user32.ReleaseDC.argtypes = [ctypes.c_void_p, ctypes.c_void_p]
gdi32.CreateCompatibleDC.restype = ctypes.c_void_p
gdi32.CreateCompatibleDC.argtypes = [ctypes.c_void_p]
gdi32.CreateCompatibleBitmap.restype = ctypes.c_void_p
gdi32.CreateCompatibleBitmap.argtypes = [ctypes.c_void_p, ctypes.c_int, ctypes.c_int]
gdi32.SelectObject.restype = ctypes.c_void_p
gdi32.SelectObject.argtypes = [ctypes.c_void_p, ctypes.c_void_p]
gdi32.BitBlt.argtypes = [
    ctypes.c_void_p,
    ctypes.c_int,
    ctypes.c_int,
    ctypes.c_int,
    ctypes.c_int,
    ctypes.c_void_p,
    ctypes.c_int,
    ctypes.c_int,
    ctypes.c_uint,
]
gdi32.GetDIBits.argtypes = [
    ctypes.c_void_p,
    ctypes.c_void_p,
    ctypes.c_uint,
    ctypes.c_uint,
    ctypes.c_void_p,
    ctypes.c_void_p,
    ctypes.c_uint,
]
gdi32.DeleteObject.argtypes = [ctypes.c_void_p]
gdi32.DeleteDC.argtypes = [ctypes.c_void_p]


class BITMAPINFOHEADER(ctypes.Structure):
    _fields_ = [
        ("biSize", wt.DWORD),
        ("biWidth", ctypes.c_long),
        ("biHeight", ctypes.c_long),
        ("biPlanes", wt.WORD),
        ("biBitCount", wt.WORD),
        ("biCompression", wt.DWORD),
        ("biSizeImage", wt.DWORD),
        ("biXPelsPerMeter", ctypes.c_long),
        ("biYPelsPerMeter", ctypes.c_long),
        ("biClrUsed", wt.DWORD),
        ("biClrImportant", wt.DWORD),
    ]


class BITMAPINFO(ctypes.Structure):
    _fields_ = [("bmiHeader", BITMAPINFOHEADER), ("bmiColors", wt.DWORD * 3)]


def capture(x, y, w, h):
    hdc_screen = user32.GetDC(0)
    hdc_mem = gdi32.CreateCompatibleDC(hdc_screen)
    hbmp = gdi32.CreateCompatibleBitmap(hdc_screen, w, h)
    gdi32.SelectObject(hdc_mem, hbmp)
    gdi32.BitBlt(hdc_mem, 0, 0, w, h, hdc_screen, x, y, SRCCOPY)

    bi = BITMAPINFO()
    bi.bmiHeader.biSize = ctypes.sizeof(BITMAPINFOHEADER)
    bi.bmiHeader.biWidth = w
    bi.bmiHeader.biHeight = -h
    bi.bmiHeader.biPlanes = 1
    bi.bmiHeader.biBitCount = 32
    bi.bmiHeader.biCompression = BI_RGB
    buf = ctypes.create_string_buffer(w * h * 4)
    gdi32.GetDIBits(hdc_mem, hbmp, 0, h, buf, ctypes.byref(bi), DIB_RGB_COLORS)

    data = buf.raw
    raw = bytearray(w * h * 3 + h)
    for row in range(h):
        src = row * w * 4
        dst = row * (w * 3 + 1)
        raw[dst] = 0
        for col in range(w):
            s = src + col * 4
            d = dst + 1 + col * 3
            raw[d] = data[s + 2]
            raw[d + 1] = data[s + 1]
            raw[d + 2] = data[s]

    gdi32.DeleteObject(hbmp)
    gdi32.DeleteDC(hdc_mem)
    user32.ReleaseDC(0, hdc_screen)
    return bytes(raw), w, h


def write_png(path, raw, w, h):
    def chunk(tag, data):
        return (
            struct.pack(">I", len(data))
            + tag
            + data
            + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)
        )

    ihdr = struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0)
    with open(path, "wb") as f:
        f.write(b"\x89PNG\r\n\x1a\n")
        f.write(chunk(b"IHDR", ihdr))
        f.write(chunk(b"IDAT", zlib.compress(raw, 6)))
        f.write(chunk(b"IEND", b""))


def capture_crop_zoom(x, y, w, h, path, scale=4):
    raw, ww, hh = capture(x, y, w, h)
    # nearest-neighbour upscale for legibility of focus rings
    out = bytearray(ww * scale * hh * scale * 3 + hh * scale)
    stride_in = ww * 3 + 1
    stride_out = ww * scale * 3 + 1
    for row in range(hh):
        base_out = row * scale * stride_out
        base_in = row * stride_in
        src = raw[base_in + 1 : base_in + 1 + ww * 3]
        line = bytearray()
        for col in range(ww):
            px = src[col * 3 : col * 3 + 3]
            line += px * scale
        for k in range(scale):
            start = base_out + k * stride_out
            out[start] = 0
            out[start + 1 : start + 1 + len(line)] = line
    write_png(path, bytes(out), ww * scale, hh * scale)
    return ww * scale, hh * scale


def capture_crop_zoom_gray(x, y, w, h, path, scale=3):
    raw, ww, hh = capture(x, y, w, h)
    stride_in = ww * 3 + 1
    row_in = bytearray(ww * 3)
    for row in range(hh):
        base = row * stride_in + 1
        for col in range(ww):
            b = raw[base + col * 3]
            g = raw[base + col * 3 + 1]
            r = raw[base + col * 3 + 2]
            v = int(0.299 * r + 0.587 * g + 0.114 * b)
            row_in[col * 3] = v
            row_in[col * 3 + 1] = v
            row_in[col * 3 + 2] = v
    out = bytearray(ww * scale * hh * scale * 3 + hh * scale)
    stride_out = ww * scale * 3 + 1
    for row in range(hh):
        line = row_in
        for k in range(scale):
            start = (row * scale + k) * stride_out
            out[start] = 0
            for col in range(ww):
                px = line[col * 3 : col * 3 + 3]
                out[start + 1 + col * 3 * scale : start + 1 + col * 3 * scale + 3 * scale] = px * scale
    write_png(path, bytes(out), ww * scale, hh * scale)
    return ww * scale, hh * scale


def capture_window(title, path):
    from winctrl import get_window

    win = get_window()
    r = win.BoundingRectangle
    raw, w, h = capture(r.left, r.top, r.right - r.left, r.bottom - r.top)
    write_png(path, raw, w, h)
    return w, h


if __name__ == "__main__":
    title = sys.argv[1]
    out = sys.argv[2]
    w, h = capture_window(title, out)
    print(f"{out} {w}x{h}")
