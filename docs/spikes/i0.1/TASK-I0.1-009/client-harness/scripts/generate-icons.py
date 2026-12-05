#!/usr/bin/env python3
"""Generate the app icons from code.

Why not commit the PNG/ICNS/ICO files: the repository contract
`tests/test_doc_encoding.py` requires EVERY file in docs/ to be strict UTF-8,
so binary icons must not be committed. They are produced deterministically here
and are git-ignored; `pnpm build` runs this first.

Outputs (src-tauri/icons/):
  icon-source.png (1024), icon.png (1024), 32x32.png, 64x64.png,
  128x128.png, 128x128@2x.png, icon.icns, icon.ico
"""

from __future__ import annotations

import os
import shutil
import struct
import subprocess
import sys
import tempfile
import zlib
from pathlib import Path

OUT = Path(__file__).resolve().parents[1] / "src-tauri" / "icons"

BG = (16, 24, 38)
BARS = [
    (0.242, 0.30, 0.724, (90, 200, 250)),
    (0.441, 0.22, 0.804, (255, 255, 255)),
    (0.641, 0.36, 0.664, (255, 159, 10)),
]
BAR_W = 0.120


def draw(size: int) -> bytes:
    """RGBA pixels: dark rounded card with three accent bars."""
    px = bytearray(size * size * 4)

    def put(x: int, y: int, rgb: tuple[int, int, int]) -> None:
        i = (y * size + x) * 4
        px[i] = rgb[0]
        px[i + 1] = rgb[1]
        px[i + 2] = rgb[2]
        px[i + 3] = 255

    def rect(x0: int, y0: int, x1: int, y1: int, radius: int, rgb: tuple[int, int, int]) -> None:
        for y in range(y0, y1):
            for x in range(x0, x1):
                dx = min(x - x0, x1 - 1 - x)
                dy = min(y - y0, y1 - 1 - y)
                if dx < radius and dy < radius:
                    cx = x0 + radius if x - x0 < radius else x1 - 1 - radius
                    cy = y0 + radius if y - y0 < radius else y1 - 1 - radius
                    if (x - cx) ** 2 + (y - cy) ** 2 > radius * radius:
                        continue
                put(x, y, rgb)

    rect(0, 0, size, size, int(size * 0.18), BG)
    for x_frac, top, bottom, color in BARS:
        rect(
            int(size * x_frac),
            int(size * top),
            int(size * (x_frac + BAR_W)),
            int(size * bottom),
            max(1, int(size * 0.04)),
            color,
        )
    return bytes(px)


def png(size: int) -> bytes:
    raw = bytearray()
    pixels = draw(size)
    for y in range(size):
        raw.append(0)
        raw += pixels[y * size * 4 : (y + 1) * size * 4]

    def chunk(tag: bytes, data: bytes) -> bytes:
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)

    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0))
        + chunk(b"IDAT", zlib.compress(bytes(raw), 9))
        + chunk(b"IEND", b"")
    )


def ico(size: int) -> bytes:
    """ICO container holding one PNG-compressed image (valid since Vista)."""
    data = png(size)
    header = struct.pack("<HHH", 0, 1, 1)
    entry = struct.pack("<BBBBHHII", size if size < 256 else 0, size if size < 256 else 0, 0, 0, 1, 32, len(data), 22)
    return header + entry + data


def icns(png_by_size: dict[int, bytes]) -> bytes | None:
    iconutil = shutil.which("iconutil")
    if iconutil is None:
        return None
    with tempfile.TemporaryDirectory() as tmp:
        iconset = Path(tmp) / "AppIcon.iconset"
        iconset.mkdir()
        mapping = {
            "icon_16x16.png": 16,
            "icon_16x16@2x.png": 32,
            "icon_32x32.png": 32,
            "icon_32x32@2x.png": 64,
            "icon_128x128.png": 128,
            "icon_128x128@2x.png": 256,
            "icon_256x256.png": 256,
            "icon_256x256@2x.png": 512,
            "icon_512x512.png": 512,
            "icon_512x512@2x.png": 1024,
        }
        for name, size in mapping.items():
            (iconset / name).write_bytes(png_by_size[size])
        out = Path(tmp) / "icon.icns"
        result = subprocess.run([iconutil, "-c", "icns", "-o", str(out), str(iconset)], capture_output=True)
        if result.returncode != 0:
            print(f"generate-icons: iconutil failed: {result.stderr.decode()[:200]}", file=sys.stderr)
            return None
        return out.read_bytes()


def main() -> int:
    OUT.mkdir(parents=True, exist_ok=True)
    sizes = [16, 32, 64, 128, 256, 512, 1024]
    png_by_size = {size: png(size) for size in sizes}

    (OUT / "icon-source.png").write_bytes(png_by_size[1024])
    (OUT / "icon.png").write_bytes(png_by_size[1024])
    (OUT / "32x32.png").write_bytes(png_by_size[32])
    (OUT / "64x64.png").write_bytes(png_by_size[64])
    (OUT / "128x128.png").write_bytes(png_by_size[128])
    (OUT / "128x128@2x.png").write_bytes(png_by_size[256])
    (OUT / "icon.ico").write_bytes(ico(256))

    icns_bytes = icns(png_by_size)
    if icns_bytes is None:
        print("generate-icons: WARNING — icon.icns not produced (iconutil unavailable)", file=sys.stderr)
    else:
        (OUT / "icon.icns").write_bytes(icns_bytes)

    print(f"generate-icons: wrote {len(os.listdir(OUT))} files to {OUT}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
