"""Minimal SemVer 2.0 comparison, enough for `min_shell_version` gating.

The repo already models SemVer in `maestro-domain`, but that is Rust; the
build/verification tooling needs its own tiny parser rather than shelling out.
Only the parts the update flow uses are implemented: numeric core comparison and
prerelease ordering (numeric identifiers sort before alphanumeric, a version with
a prerelease sorts before the same version without one).
"""
from __future__ import annotations

import re

_SEMVER = re.compile(
    r"^v?(?P<major>\d+)\.(?P<minor>\d+)\.(?P<patch>\d+)"
    r"(?:-(?P<pre>[0-9A-Za-z.-]+))?"
    r"(?:\+[0-9A-Za-z.-]+)?$"
)


class VersionError(ValueError):
    pass


def parse(text: str) -> tuple[int, int, int, tuple]:
    if not isinstance(text, str):
        raise VersionError(f"version must be a string, got {type(text).__name__}")
    match = _SEMVER.match(text.strip())
    if not match:
        raise VersionError(f"not a SemVer version: {text!r}")
    pre_text = match.group("pre")
    pre: tuple = ()
    if pre_text:
        parts = []
        for part in pre_text.split("."):
            if not part:
                raise VersionError(f"empty prerelease identifier in {text!r}")
            if part.isdigit():
                parts.append((0, int(part), ""))
            else:
                parts.append((1, 0, part))
        pre = tuple(parts)
    return (int(match.group("major")), int(match.group("minor")), int(match.group("patch")), pre)


def compare(left: str, right: str) -> int:
    """Return -1, 0 or 1 for left < right, left == right, left > right."""
    a = parse(left)
    b = parse(right)
    for index in range(3):
        if a[index] != b[index]:
            return -1 if a[index] < b[index] else 1
    a_pre, b_pre = a[3], b[3]
    if not a_pre and not b_pre:
        return 0
    if not a_pre:
        return 1  # 1.0.0 > 1.0.0-rc.1
    if not b_pre:
        return -1
    for x, y in zip(a_pre, b_pre):
        if x == y:
            continue
        return -1 if x < y else 1
    if len(a_pre) == len(b_pre):
        return 0
    return -1 if len(a_pre) < len(b_pre) else 1


def at_least(version: str, minimum: str) -> bool:
    return compare(version, minimum) >= 0
