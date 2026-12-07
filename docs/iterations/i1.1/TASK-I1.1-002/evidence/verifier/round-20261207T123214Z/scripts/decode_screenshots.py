"""Decode .png.b64 evidence back to PNG and verify byte counts and sha256.

Usage:
    python decode_screenshots.py <output_dir>
"""
from __future__ import annotations

import base64
import hashlib
import json
import sys
from pathlib import Path

SHOTS = Path(__file__).resolve().parents[1] / "screenshots"


def main() -> int:
    out_dir = Path(sys.argv[1]) if len(sys.argv) > 1 else SHOTS.parent / "scripts" / "tmp" / "restored"
    out_dir.mkdir(parents=True, exist_ok=True)
    manifest = json.loads((SHOTS / "screenshots-manifest.json").read_text(encoding="utf-8"))
    ok = 0
    lines = []
    for entry in manifest["screenshots"]:
        raw = base64.b64decode((SHOTS / entry["encoded_file"]).read_text(encoding="ascii"))
        digest = hashlib.sha256(raw).hexdigest()
        good = len(raw) == entry["bytes"] and digest == entry["sha256"]
        (out_dir / entry["filename"]).write_bytes(raw)
        lines.append(
            f"{entry['filename']}: bytes={len(raw)}/{entry['bytes']} sha256_match={digest == entry['sha256']} -> {'OK' if good else 'MISMATCH'}"
        )
        ok += 1 if good else 0
    verdict = f"RESTORE_VERIFICATION={'PASS' if ok == len(manifest['screenshots']) else 'FAIL'} count={ok}/{len(manifest['screenshots'])}"
    print("\n".join(lines))
    print(verdict)
    (SHOTS.parent / "logs" / "screenshot-restore-verification.txt").write_text(
        "\n".join(lines + [verdict]) + "\n", encoding="utf-8"
    )
    return 0 if ok == len(manifest["screenshots"]) else 1


if __name__ == "__main__":
    raise SystemExit(main())
