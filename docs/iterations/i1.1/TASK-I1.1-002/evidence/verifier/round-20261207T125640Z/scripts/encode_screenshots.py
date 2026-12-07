"""Encode every screenshot PNG into a UTF-8 .png.b64 text file plus a manifest.

The repository bans binary PNG in tracked evidence, so the canonical artifact is
the base64 text file; the PNG only lives in a scratch directory.
"""
from __future__ import annotations

import base64
import hashlib
import json
from pathlib import Path

SHOTS = Path(__file__).resolve().parents[1] / "screenshots"


def main() -> int:
    manifest = []
    for png in sorted(SHOTS.glob("*.png")):
        raw = png.read_bytes()
        digest = hashlib.sha256(raw).hexdigest()
        b64_path = png.with_suffix(".png.b64")
        b64_path.write_text(base64.b64encode(raw).decode("ascii"), encoding="ascii")
        manifest.append(
            {
                "filename": png.name,
                "encoded_file": b64_path.name,
                "bytes": len(raw),
                "sha256": digest,
                "b64_bytes": b64_path.stat().st_size,
            }
        )
    (SHOTS / "screenshots-manifest.json").write_text(
        json.dumps({"count": len(manifest), "screenshots": manifest}, indent=2), encoding="utf-8"
    )
    print(json.dumps({"encoded": len(manifest)}, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
