#!/usr/bin/env python3
""".rules/ governance for the paused baseline (2026-12-28).

On 2026-12-28 the 6 product documents moved to the Feishu wiki
(https://my.feishu.cn/wiki/H7CPwyUTLiVER2k7fgQcZwTinfe) and local docs/ was
removed. Project-level rules now live in .rules/; this script is the equivalent
of the retired scripts/docs_lifecycle.py, retargeted to the rule set:

  --verify   the on-disk index pair (FILE_INDEX.txt + SHA256SUMS.txt) matches
             the actual rule files, then run the rule/encoding/hash guards.
  --sync     regenerate the index pair from .rules/*.md (two-space hash format,
             LF endings, sorted by (depth, path), excluding the two index files).

Usage:
  python3 scripts/rules_lifecycle.py --verify
  python3 scripts/rules_lifecycle.py --sync
"""
from __future__ import annotations

import argparse
import hashlib
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
RULES = ROOT / ".rules"
SHA_MANIFEST = RULES / "SHA256SUMS.txt"
FILE_INDEX = RULES / "FILE_INDEX.txt"
INDEX_NAMES = {SHA_MANIFEST.name, FILE_INDEX.name}

EXPECTED = [
    "README.md",
    "engineering.md",
    "feishu-cli.md",
    "online-docs.md",
    "prototype.md",
]

INDEX_HEADER = [
    "# .rules/ 文件索引（自动生成，勿手改；重建见 .rules/README.md 维护规则 2）",
    "# 排序键：(路径深度, 路径)；不含本文件与 SHA256SUMS.txt",
]


def documents() -> list[Path]:
    return sorted(
        (p for p in RULES.glob("*.md")),
        key=lambda p: (len(p.relative_to(RULES).parts), str(p.relative_to(RULES))),
    )


def render(files: list[Path]) -> tuple[str, str]:
    names = [str(p.relative_to(RULES)) for p in files]
    sums = "\n".join(
        f"{hashlib.sha256(p.read_bytes()).hexdigest()}  {p.relative_to(RULES)}" for p in files
    )
    index = "\n".join(INDEX_HEADER + [f"File count: {len(names)}"] + names)
    return sums + "\n", index + "\n"


def sync() -> int:
    files = documents()
    sums_text, index_text = render(files)
    SHA_MANIFEST.write_text(sums_text, encoding="utf-8", newline="\n")
    FILE_INDEX.write_text(index_text, encoding="utf-8", newline="\n")
    print(f"SYNC: {len(files)} rule documents indexed, hashes rewritten")
    stray = sorted(
        p.name for p in RULES.iterdir() if p.is_file() and p.name not in INDEX_NAMES
        and not p.name.endswith(".md")
    )
    if stray:
        print(f"WARN: .rules/ holds non-markdown files not covered by the index: {stray}")
    return 0


def verify_indices() -> list[str]:
    problems: list[str] = []
    files = documents()
    if sorted(p.name for p in files) != sorted(EXPECTED):
        missing = sorted(set(EXPECTED) - {p.name for p in files})
        extra = sorted({p.name for p in files} - set(EXPECTED))
        problems.append(f"rule set drifted: missing={missing} extra={extra}")
    if not SHA_MANIFEST.is_file():
        return problems + [".rules/SHA256SUMS.txt is missing (run --sync)"]
    if not FILE_INDEX.is_file():
        return problems + [".rules/FILE_INDEX.txt is missing (run --sync)"]

    expected_sums, expected_index = render(files)
    if SHA_MANIFEST.read_text(encoding="utf-8") != expected_sums:
        problems.append(".rules/SHA256SUMS.txt is stale (run --sync)")
    if FILE_INDEX.read_text(encoding="utf-8") != expected_index:
        problems.append(".rules/FILE_INDEX.txt is stale (run --sync)")

    for line in SHA_MANIFEST.read_text(encoding="utf-8").splitlines():
        if not line.strip():
            continue
        parts = line.split("  ", 1)
        if len(parts) != 2:
            problems.append(f"malformed hash line: {line!r}")
            continue
        digest, rel = parts
        path = RULES / rel
        if not path.is_file():
            problems.append(f"hashed file missing: {rel}")
            continue
        if hashlib.sha256(path.read_bytes()).hexdigest() != digest:
            problems.append(f"hash mismatch: {rel}")
    return problems


def run(command: list[str], cwd: Path) -> str:
    proc = subprocess.run(command, cwd=cwd, capture_output=True, text=True)
    output = (proc.stdout or "") + (proc.stderr or "")
    first = next((line for line in output.strip().splitlines() if line), "").strip()
    if proc.returncode == 0:
        return f"PASS {first}"
    if "OFFLINE" in output or "ARCHIVED" in output:
        marker = next((l for l in output.splitlines() if "OFFLINE" in l or "ARCHIVED" in l), "")
        return f"OFFLINE {marker.strip()}"
    return f"FAIL exit={proc.returncode} {first}"


def verify() -> int:
    problems = verify_indices()
    if problems:
        print(f"FAIL: {len(problems)} index problems")
        for p in problems:
            print(" -", p)
        return 1
    print(f"PASS: index pair matches {len(documents())} rule documents")

    results = [
        ("test_rules_contract", run([sys.executable, "tests/test_rules_contract.py"], ROOT)),
        ("test_doc_encoding", run([sys.executable, "tests/test_doc_encoding.py"], ROOT)),
        ("shasum -c SHA256SUMS.txt", run(["shasum", "-a", "256", "-c", "SHA256SUMS.txt"], RULES)),
    ]
    for name, line in results:
        print(f"  {name}: {line}")
    failed = [name for name, line in results if line.startswith("FAIL")]
    if failed:
        print(f"FAIL: {len(failed)} guard(s) red: {failed}")
        return 1
    print("PASS: rules lifecycle verify (indices + 3 guards)")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--verify", action="store_true", help="indices match the tree, then run guards")
    parser.add_argument("--sync", action="store_true", help="regenerate FILE_INDEX.txt and SHA256SUMS.txt")
    args = parser.parse_args()
    if args.sync:
        return sync()
    if args.verify:
        return verify()
    parser.print_help()
    return 2


if __name__ == "__main__":
    raise SystemExit(main())
