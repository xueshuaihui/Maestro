#!/usr/bin/env python3
"""Assert the pinned toolchain manifest matches the machine that runs the check.

`ops/ledger/toolchain-versions.json` is what the real-client
scenario shows to the verifier. If it can drift away from the actual toolchain,
AC-01 becomes a claim instead of a fact — so CI fails when they disagree.

Read-only: never installs, never upgrades, never edits the manifest.
"""
from __future__ import annotations

import json
import re
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
# 2026-12-28 baseline reset: manifest relocated to ops/ledger/ (live CI asset).
MANIFEST = ROOT / "ops/ledger/toolchain-versions.json"


def first_line(command: list[str]) -> str | None:
    if shutil.which(command[0]) is None:
        return None
    try:
        out = subprocess.run(command, capture_output=True, text=True, timeout=60, check=False)
    except (OSError, subprocess.SubprocessError):
        return None
    if out.returncode != 0:
        return None
    return (out.stdout or out.stderr).strip().splitlines()[0]


def semver(text: str | None) -> str | None:
    if not text:
        return None
    match = re.search(r"(\d+\.\d+\.\d+)", text)
    return match.group(1) if match else None


def main() -> int:
    manifest = json.loads(MANIFEST.read_text(encoding="utf-8"))
    observed = {
        "rustc": semver(first_line(["rustc", "--version"])),
        "cargo": semver(first_line(["cargo", "--version"])),
        "node": semver(first_line(["node", "--version"])),
        "pnpm": semver(first_line(["pnpm", "--version"])),
    }

    problems: list[str] = []
    for tool, expected in manifest["toolchain"].items():
        if tool == "typescript":
            continue  # checked separately against src/node_modules
        actual = observed.get(tool)
        if actual is None:
            problems.append(f"{tool}: not installed, cannot verify pinned version {expected}")
        elif actual != expected:
            problems.append(f"{tool}: manifest says {expected}, machine has {actual}")

    typescript_pkg = ROOT / "src/node_modules/typescript/package.json"
    if typescript_pkg.is_file():
        actual_ts = json.loads(typescript_pkg.read_text(encoding="utf-8"))["version"]
        if actual_ts != manifest["toolchain"]["typescript"]:
            problems.append(
                f"typescript: manifest says {manifest['toolchain']['typescript']}, installed {actual_ts}"
            )
    else:
        problems.append("typescript: not installed under src/node_modules (run pnpm install first)")

    workspace_manifest = (ROOT / "src-tauri/Cargo.toml").read_text(encoding="utf-8")
    members = re.findall(r'"(crates/[^"]+)"', workspace_manifest)
    declared = manifest["workspace_members"]
    if sorted(members) != sorted(declared):
        problems.append(f"workspace members drift: Cargo.toml {sorted(members)} != manifest {sorted(declared)}")

    if problems:
        print("check_toolchain: FAIL")
        for problem in problems:
            print(f"  - {problem}")
        return 1
    print(f"check_toolchain: PASS ({len(manifest['toolchain'])} pinned tools, {len(declared)} members)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
