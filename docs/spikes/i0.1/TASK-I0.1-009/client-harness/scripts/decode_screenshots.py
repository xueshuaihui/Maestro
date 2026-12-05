#!/usr/bin/env python3
"""Rebuild the committed screenshots and prove they are byte-identical.

The Harness evidence package cannot commit PNG binaries: `docs/tests/
test_doc_encoding.py` strict-decodes every file under `docs/`, so a binary
image would fail the repository test suite. The screenshots are therefore
stored as base64 *text* under `evidence/screenshots/<name>.png.b64`, with the
byte length and SHA-256 of the original PNG recorded in
`evidence/screenshots/manifest.json`.

This script decodes each `.b64` into a target directory and compares the
SHA-256 of the decoded bytes with the recorded value. Exit 0 only when every
image matches.

Usage:
  python3 scripts/decode_screenshots.py [target-dir]

Default target: a fresh directory under the system temp dir, printed on exit.
"""

from __future__ import annotations

import base64
import hashlib
import json
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]  # product root: <product>/client-harness/scripts/..
MANIFESTS = [
    ROOT / "evidence" / "screenshots" / "manifest.json",
    ROOT / "evidence" / "verifier" / "screenshots-manifest.json",
]


def main() -> int:
    manifest_path = next((path for path in MANIFESTS if path.is_file()), None)
    if manifest_path is None:
        print(f"FAIL: no screenshot manifest at {[str(p) for p in MANIFESTS]}", file=sys.stderr)
        return 1
    MANIFEST = manifest_path
    manifest = json.loads(MANIFEST.read_text(encoding="utf-8"))
    target = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(tempfile.mkdtemp(prefix="maestro-shots-"))
    target.mkdir(parents=True, exist_ok=True)

    failures: list[str] = []
    for entry in manifest["screenshots"]:
        name = entry["name"]
        source = ROOT / entry["b64_file"]
        if not source.is_file():
            failures.append(f"{name}: missing {entry['b64_file']}")
            continue
        try:
            payload = b"".join(source.read_bytes().split())
            decoded = base64.b64decode(payload, validate=True)
        except Exception as exc:  # noqa: BLE001 - report, never traceback-and-die
            failures.append(f"{name}: base64 decode failed ({exc})")
            continue
        digest = hashlib.sha256(decoded).hexdigest()
        ok = True
        if len(decoded) != entry["bytes"]:
            failures.append(f"{name}: {len(decoded)} bytes != {entry['bytes']} recorded")
            ok = False
        if digest != entry["sha256"]:
            failures.append(f"{name}: sha256 {digest} != {entry['sha256']} recorded")
            ok = False
        if ok:
            (target / name).write_bytes(decoded)
        print(f"{name}: {len(decoded)} bytes sha256={digest}")

    if failures:
        print("FAIL: screenshot reconstruction differs from the recorded bytes:", file=sys.stderr)
        for failure in failures:
            print(f" - {failure}", file=sys.stderr)
        return 1
    print(f"PASS: {len(manifest['screenshots'])} screenshot(s) reconstructed byte-identically in {target}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
