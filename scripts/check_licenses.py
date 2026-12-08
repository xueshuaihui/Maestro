#!/usr/bin/env python3
"""Assert every shipped dependency has an allow-listed license (TC-045 layer).

This is a **dependency inventory + license whitelist assertion**, not a full
SBOM and not signature verification:

  * Rust side: `src-tauri/Cargo.lock` must contain exactly the seven local
    workspace members plus exactly the pinned third-party inventory below.
    D-K7 originally read "zero third-party packages"; TASK-I1.1-005 needs a real
    SQLite driver, so PCR-I1.1-005-002 replaced the property with an explicit
    name@version inventory (D-K7'). The control is not weaker: the pinned items
    are compared as a **multiset** — so an added, removed, re-versioned or
    duplicated crate (including a transitive one) fails here — and every
    third-party source must be the crates.io registry, so re-sourcing a pinned
    name@version from a git/patch URL fails too. Every entry was license-reviewed
    once.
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
from collections import Counter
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

# The only third-party source the inventory permits. Cargo writes this exact
# string for crates.io; a git/patch source at the same name@version must fail.
CRATES_IO_SOURCE = "registry+https://github.com/rust-lang/crates.io-index"

EXPECTED_RUST_MEMBERS = {
    "maestro-domain",
    "maestro-ports",
    "maestro-application",
    "maestro-infrastructure",
    "maestro-ipc",
    "maestro-adapters",
    "maestro-daemon",
}

# The complete third-party inventory (D-K7', PCR-I1.1-005-002). Every entry was
# license-reviewed; all are MIT and/or Apache-2.0, both inside WHITELIST.
#
# Keep the licence of each entry in the comment: a version bump is a review point,
# not a formality.
PINNED_RUST_DEPENDENCIES = {
    # --- runtime: SQLite driver (0001..0004 migrations, backup/restore) ---
    "rusqlite": "0.43.0",  # MIT
    "libsqlite3-sys": "0.40.0",  # MIT
    "bitflags": "2.13.2",  # MIT OR Apache-2.0
    "fallible-iterator": "0.3.0",  # MIT/Apache-2.0
    "fallible-streaming-iterator": "0.1.9",  # MIT/Apache-2.0
    "smallvec": "1.16.6",  # MIT OR Apache-2.0
    # --- runtime: migration checksums ---
    "sha2": "0.10.9",  # MIT OR Apache-2.0
    "digest": "0.10.7",  # MIT OR Apache-2.0
    "crypto-common": "0.1.7",  # MIT OR Apache-2.0
    "block-buffer": "0.10.4",  # MIT OR Apache-2.0
    "generic-array": "0.14.7",  # MIT
    "typenum": "1.20.1",  # MIT OR Apache-2.0
    "cfg-if": "1.0.5",  # MIT OR Apache-2.0
    "cpufeatures": "0.2.17",  # MIT OR Apache-2.0
    # --- build-time only: compiling the bundled SQLite amalgamation ---
    "cc": "1.13.0",  # MIT OR Apache-2.0
    "shlex": "2.0.1",  # MIT OR Apache-2.0
    "find-msvc-tools": "0.1.17",  # MIT OR Apache-2.0
    "pkg-config": "0.3.34",  # MIT OR Apache-2.0
    "vcpkg": "0.2.15",  # MIT/Apache-2.0
    # --- pulled in by the build of the above on some hosts ---
    "libc": "0.2.191",  # MIT OR Apache-2.0
    "version_check": "0.9.5",  # MIT/Apache-2.0
}


def rust_packages() -> tuple[set[str], list[tuple[str, str]], list[str]]:
    text = LOCK.read_text(encoding="utf-8")
    blocks = text.split("[[package]]")[1:]
    members: set[str] = set()
    third_party: list[tuple[str, str, str]] = []
    problems: list[str] = []
    for block in blocks:
        name_match = re.search(r'^name = "([^"]+)"', block, re.MULTILINE)
        version_match = re.search(r'^version = "([^"]+)"', block, re.MULTILINE)
        source_match = re.search(r'^source = "([^"]+)"', block, re.MULTILINE)
        if not name_match:
            problems.append("Cargo.lock has a package block without a name")
            continue
        name = name_match.group(1)
        version = version_match.group(1) if version_match else "?"
        if source_match:
            third_party.append((name, version, source_match.group(1)))
        else:
            members.add(name)

    if members != EXPECTED_RUST_MEMBERS:
        problems.append(
            "Cargo.lock members drift: "
            f"got {sorted(members)} expected {sorted(EXPECTED_RUST_MEMBERS)}"
        )

    # Compare (name, version) as a multiset. Keying by name alone let a second,
    # unreviewed version of an already-pinned crate hide behind whichever block
    # Cargo wrote last (SEC-01 / CR-005-004).
    locked = Counter((name, version) for name, version, _ in third_party)
    pinned = Counter(PINNED_RUST_DEPENDENCIES.items())
    for name, version in sorted(locked - pinned):
        problems.append(
            f"Cargo.lock has an unpinned third-party crate: {name}@{version} "
            "(D-K7' requires exactly one reviewed, pinned version; review its "
            "license before adding or re-versioning it)"
        )
    for name, version in sorted(pinned - locked):
        problems.append(
            f"pinned crate {name}@{version} is gone from Cargo.lock "
            "(drop the inventory entry in the same change that removes it)"
        )

    versions_by_name: dict[str, set[str]] = {}
    for name, version, _source in third_party:
        versions_by_name.setdefault(name, set()).add(version)
    for name in sorted(versions_by_name):
        found = sorted(versions_by_name[name])
        if len(found) > 1:
            problems.append(
                f"Cargo.lock resolves {name} to multiple versions {found}; "
                "D-K7' pins exactly one and a duplicate can bypass the inventory"
            )

    # The source is part of the pin: a `git+…?branch=main` (or [patch]) source at
    # the same name@version would otherwise pass the inventory check unchanged
    # (SEC-02).
    for name, version, source in third_party:
        if source != CRATES_IO_SOURCE:
            problems.append(
                f"third-party crate {name}@{version} comes from {source!r}; "
                f"only {CRATES_IO_SOURCE!r} is pinned (re-source is a review point)"
            )

    return members, [(name, version) for name, version, _ in third_party], problems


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
    members, third_party, rust_problems = rust_packages()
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
        f"check_licenses: PASS (Rust: {len(members)} local members, "
        f"{len(third_party)} pinned third-party; node: {described})"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
