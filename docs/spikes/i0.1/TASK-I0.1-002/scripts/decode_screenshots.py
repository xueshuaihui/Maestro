"""Decode base64-encoded verifier screenshots back to byte-identical PNGs.

The committed evidence stores screenshots as base64 text (`<name>.png.b64`)
because `docs/tests/test_doc_encoding.py` strict-decodes every file under
`docs/`. `evidence/verifier/screenshots-manifest.json` records each entry's
byte length and SHA-256; this script rebuilds the PNGs into an output
directory and verifies both invariants.

Usage:
    python scripts/decode_screenshots.py <output-dir>

Exit codes: 0 = all screenshots rebuilt byte-identically; 1 = manifest
missing or any entry fails verification.
"""

from __future__ import annotations

import base64
import hashlib
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
MANIFEST = ROOT / "evidence" / "verifier" / "screenshots-manifest.json"


def main() -> int:
    if len(sys.argv) != 2:
        print("usage: decode_screenshots.py <output-dir>", file=sys.stderr)
        return 1
    out_dir = Path(sys.argv[1])
    if not MANIFEST.is_file():
        print(f"FAIL: missing {MANIFEST}", file=sys.stderr)
        return 1
    manifest = json.loads(MANIFEST.read_text(encoding="utf-8"))
    out_dir.mkdir(parents=True, exist_ok=True)
    ok = 0
    for entry in manifest["screenshots"]:
        b64_path = ROOT / entry["b64_file"]
        data = base64.b64decode(
            "".join(b64_path.read_text(encoding="ascii").split())
        )
        if len(data) != entry["bytes"]:
            print(
                f"FAIL {entry['name']}: {len(data)} bytes != {entry['bytes']}",
                file=sys.stderr,
            )
            continue
        if hashlib.sha256(data).hexdigest() != entry["sha256"]:
            print(f"FAIL {entry['name']}: sha256 mismatch", file=sys.stderr)
            continue
        (out_dir / entry["name"]).write_bytes(data)
        ok += 1
    total = len(manifest["screenshots"])
    print(f"decoded {ok}/{total} screenshots into {out_dir}")
    return 0 if ok == total else 1


if __name__ == "__main__":
    sys.exit(main())
