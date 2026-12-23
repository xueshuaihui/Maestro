#!/usr/bin/env python3
"""Build a signed Maestro runtime pack + index (UPD-001 §10.2).

Usage:
    python3 scripts/build-update-pack.py \
        --web-dir src/dist/web \
        --daemon-bin src-tauri/target/release/maestro-daemon \
        --base-url http://127.0.0.1:8787/releases/{release_id} \
        --key .devkeys/dev-2026.key.json \
        --out dist/update

The output tree is exactly what the dev update source (and later GitHub
Releases) serves:

    dist/update/stable/<platform>/<arch>/index-<platform>-<arch>.json(.sig)
    dist/update/releases/<release_id>/manifest-<tag>.json(.sig)
    dist/update/releases/<release_id>/pack-<tag>.tar.zst|tar.gz

`--base-url` must be absolute. `{release_id}` is expanded per release so the
same command works for a local directory and for GitHub release assets.
"""
from __future__ import annotations

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from update_pack import pack  # noqa: E402

if __name__ == "__main__":
    raise SystemExit(pack.main())
