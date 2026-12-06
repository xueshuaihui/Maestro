#!/usr/bin/env python3
"""Restore screenshot PNGs from repository-safe *.png.b64 artifacts and verify hashes."""

import argparse
import base64
import hashlib
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROUND_DIR = os.path.dirname(HERE)
SCREENSHOTS_DIR = os.path.join(ROUND_DIR, "screenshots")
MANIFEST = os.path.join(SCREENSHOTS_DIR, "screenshots-manifest.json")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--output-dir", required=True, help="Directory for restored PNG files (use a temp dir, not the repo)")
    args = parser.parse_args()

    with open(MANIFEST, "r", encoding="utf-8") as handle:
        manifest = json.load(handle)

    os.makedirs(args.output_dir, exist_ok=True)
    failures = []
    for item in manifest["screenshots"]:
        name = item["filename"]
        encoded_path = os.path.join(SCREENSHOTS_DIR, name + ".b64")
        with open(encoded_path, "r", encoding="ascii") as handle:
            data = base64.b64decode(handle.read(), validate=True)
        actual_size = len(data)
        actual_sha = hashlib.sha256(data).hexdigest()
        ok = actual_size == item["bytes"] and actual_sha == item["sha256"]
        if not ok:
            failures.append(name)
        restored = os.path.join(args.output_dir, name)
        with open(restored, "wb") as handle:
            handle.write(data)
        print("%s bytes=%d sha256=%s %s" % (name, actual_size, actual_sha, "OK" if ok else "MISMATCH"))

    if failures:
        print("RESTORE_VERIFICATION=FAIL mismatches=%s" % ",".join(failures))
        return 1
    print("RESTORE_VERIFICATION=PASS count=%d" % len(manifest["screenshots"]))
    return 0


if __name__ == "__main__":
    sys.exit(main())
