#!/usr/bin/env python3
"""Assert every shipped dependency has an allow-listed license (TC-045 layer).

This is a **dependency inventory + license whitelist assertion**, not a full
SBOM and not signature verification:

  * Rust side: `src-tauri/Cargo.lock` must contain exactly the seven local
    workspace members and zero third-party packages (D-K7). A registry package
    would carry a `source` entry and fails here.
  * Front-end side: every package installed under `src/node_modules`
    (top-level and pnpm's `.pnpm` store, so transitive packages are included)
    must declare an SPDX license that is in the whitelist.

Exit 0 when clean, 1 when a dependency is missing a license, lacks a package
manifest, or falls outside the whitelist. Stdlib only: it must run in the node
CI job without pip installs.
"""
from __future__ import annotations

import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
LOCK = ROOT / "src-tauri/Cargo.lock"
NODE_ROOT = ROOT / "src/node_modules"
NODE_MANIFEST = ROOT / "src/package.json"

WHITELIST = frozenset(
    {
        "Apache-2.0",
        "MIT",
        "BSD-2-Clause",
        "BSD-3-Clause",
        "ISC",
        "Unicode-3.0",
        "MPL-2.0",
    }
)

EXPECTED_RUST_MEMBERS = {
    "maestro-domain",
    "maestro-ports",
    "maestro-application",
    "maestro-infrastructure",
    "maestro-ipc",
    "maestro-adapters",
    "maestro-daemon",
}


def rust_packages() -> tuple[set[str], list[str]]:
    text = LOCK.read_text(encoding="utf-8")
    blocks = text.split("[[package]]")[1:]
    names: set[str] = set()
    problems: list[str] = []
    for block in blocks:
        name_match = re.search(r'^name = "([^"]+)"', block, re.MULTILINE)
        version_match = re.search(r'^version = "([^"]+)"', block, re.MULTILINE)
        if not name_match:
            problems.append("Cargo.lock has a package block without a name")
            continue
        name = name_match.group(1)
        version = version_match.group(1) if version_match else "?"
        names.add(name)
        if re.search(r"^source = ", block, re.MULTILINE):
            problems.append(f"Cargo.lock has a third-party crate: {name}@{version} (D-K7 forbids it)")
    if names != EXPECTED_RUST_MEMBERS:
        problems.append(
            "Cargo.lock members drift: "
            f"got {sorted(names)} expected {sorted(EXPECTED_RUST_MEMBERS)}"
        )
    return names, problems


def license_tokens(value: str) -> set[str]:
    return {token for token in re.split(r"[()\s]+|AND|OR|WITH|/", value) if token}


def node_packages() -> list[Path]:
    manifests: list[Path] = []
    if not NODE_ROOT.is_dir():
        return manifests
    for entry in sorted(NODE_ROOT.iterdir()):
        if entry.name.startswith(".") or not entry.is_dir():
            continue
        if entry.name.startswith("@"):
            manifests.extend(sorted(entry.glob("*/package.json")))
        elif (entry / "package.json").is_file():
            manifests.append(entry / "package.json")
    store = NODE_ROOT / ".pnpm"
    if store.is_dir():
        for package_dir in sorted(store.iterdir()):
            store_modules = package_dir / "node_modules"
            if not store_modules.is_dir():
                continue
            for entry in sorted(store_modules.iterdir()):
                if entry.name.startswith("@"):
                    manifests.extend(sorted(entry.glob("*/package.json")))
                elif (entry / "package.json").is_file():
                    manifests.append(entry / "package.json")
    return manifests


def node_licenses() -> tuple[list[tuple[str, str, str]], list[str]]:
    problems: list[str] = []
    found: list[tuple[str, str, str]] = []
    manifests = node_packages()
    if not manifests:
        problems.append("no node packages under src/node_modules — run pnpm install first")
        return found, problems
    seen: set[tuple[str, str]] = set()
    for manifest in manifests:
        data = json.loads(manifest.read_text(encoding="utf-8"))
        name = data.get("name")
        version = data.get("version")
        if not name or not version:
            problems.append(f"{manifest}: missing name/version")
            continue
        if (name, version) in seen:
            continue
        seen.add((name, version))
        license_value = data.get("license")
        if isinstance(license_value, dict):
            license_value = license_value.get("type")
        if not isinstance(license_value, str) or not license_value.strip():
            problems.append(f"{name}@{version}: no SPDX license field")
            continue
        tokens = license_tokens(license_value)
        outside = sorted(token for token in tokens if token not in WHITELIST)
        if outside:
            problems.append(
                f"{name}@{version}: license {license_value!r} has non-whitelisted "
                f"terms {outside}"
            )
        found.append((name, version, license_value))

    direct = json.loads(NODE_MANIFEST.read_text(encoding="utf-8"))
    installed = {name for name, _, _ in found}
    # Both dependency kinds: a runtime `dependencies` entry that is never
    # installed would otherwise escape the "must be installed" assertion while
    # still reaching the build. devDependencies alone was too narrow.
    declared = set(direct.get("dependencies", {})) | set(direct.get("devDependencies", {}))
    for dependency in sorted(declared):
        if dependency not in installed:
            problems.append(f"direct dependency {dependency} is not installed")
    return found, problems


def main() -> int:
    problems: list[str] = []
    members, rust_problems = rust_packages()
    problems.extend(rust_problems)
    licenses, node_problems = node_licenses()
    problems.extend(node_problems)

    if problems:
        print("check_licenses: FAIL")
        for problem in problems:
            print(f"  - {problem}")
        return 1
    described = ", ".join(f"{name}@{version} ({license_value})" for name, version, license_value in licenses)
    print(
        f"check_licenses: PASS (Rust: {len(members)} local members, 0 third-party; "
        f"node: {described})"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
