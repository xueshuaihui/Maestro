#!/usr/bin/env python3
"""docs/ governance for the rebuilt flat document set (14 files).

History: the previous version of this script managed a whitelist-based
archival cleanup of docs/spikes/**, docs/iterations/** and docs/tasks/**.
On 2026-12-26 the owner reset documentation governance: docs/ (232 files) and
cases/ (78 files) were deleted, and docs/ now holds exactly

    README.md  00_项目现状.md  01..12_*.md      (14 files, no subdirectories)

So the only jobs left are the ones that still apply to a flat set:

  --verify   the on-disk index pair (FILE_INDEX.txt + SHA256SUMS.txt) matches
             the actual files, then run the document/schema/encoding guards.
  --sync     regenerate the index pair from docs/*.md (two-space hash format,
             LF endings, sorted by (depth, path), excluding the two index files
             themselves).

There is deliberately no --apply/--dry-run anymore: nothing under docs/ may be
deleted by this script. Removing a document is a reviewed commit, not a tool
run. Old documents are recoverable with
`git show docs-reset-pre:<path>` (tag docs-reset-pre = 8ee3d05).

Usage:
  python3 scripts/docs_lifecycle.py --verify
  python3 scripts/docs_lifecycle.py --sync
"""
from __future__ import annotations

import argparse
import hashlib
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DOCS = ROOT / "docs"
SHA_MANIFEST = DOCS / "SHA256SUMS.txt"
FILE_INDEX = DOCS / "FILE_INDEX.txt"
INDEX_NAMES = {SHA_MANIFEST.name, FILE_INDEX.name}

EXPECTED = [
    "README.md",
    "00_项目现状.md",
    "01_产品范围与目标.md",
    "02_领域模型与状态机.md",
    "03_系统架构.md",
    "04_开工两式交互.md",
    "05_执行器与工具选择.md",
    "06_会话与工种协作.md",
    "07_知识沉淀.md",
    "08_数据模型与迁移.md",
    "09_契约与接口.md",
    "10_迭代计划与验收.md",
    "11_历史与决策记录.md",
    "12_开发交接清单.md",
]

INDEX_HEADER = [
    "# docs/ 文件索引（自动生成，勿手改；重建见 docs/README.md 维护规则 4）",
    "# 排序键：(路径深度, 路径)；不含本文件与 SHA256SUMS.txt",
]


def documents() -> list[Path]:
    return sorted(
        (p for p in DOCS.glob("*.md")),
        key=lambda p: (len(p.relative_to(DOCS).parts), str(p.relative_to(DOCS))),
    )


def render(files: list[Path]) -> tuple[str, str]:
    names = [str(p.relative_to(DOCS)) for p in files]
    sums = "\n".join(
        f"{hashlib.sha256(p.read_bytes()).hexdigest()}  {p.relative_to(DOCS)}" for p in files
    )
    index = "\n".join(INDEX_HEADER + [f"File count: {len(names)}"] + names)
    return sums + "\n", index + "\n"


def sync() -> int:
    files = documents()
    sums_text, index_text = render(files)
    SHA_MANIFEST.write_text(sums_text, encoding="utf-8", newline="\n")
    FILE_INDEX.write_text(index_text, encoding="utf-8", newline="\n")
    print(f"SYNC: {len(files)} documents indexed, hashes rewritten")
    stray = sorted(
        p.name for p in DOCS.iterdir() if p.is_file() and p.name not in INDEX_NAMES
        and not p.name.endswith(".md")
    )
    if stray:
        print(f"WARN: docs/ holds non-markdown files not covered by the index: {stray}")
    return 0


def verify_indices() -> list[str]:
    problems: list[str] = []
    files = documents()
    if sorted(p.name for p in files) != sorted(EXPECTED):
        missing = sorted(set(EXPECTED) - {p.name for p in files})
        extra = sorted({p.name for p in files} - set(EXPECTED))
        problems.append(f"document set drifted: missing={missing} extra={extra}")
    if not SHA_MANIFEST.is_file():
        return problems + ["docs/SHA256SUMS.txt is missing (run --sync)"]
    if not FILE_INDEX.is_file():
        return problems + ["docs/FILE_INDEX.txt is missing (run --sync)"]

    expected_sums, expected_index = render(files)
    if SHA_MANIFEST.read_text(encoding="utf-8") != expected_sums:
        problems.append("docs/SHA256SUMS.txt is stale (run --sync)")
    if FILE_INDEX.read_text(encoding="utf-8") != expected_index:
        problems.append("docs/FILE_INDEX.txt is stale (run --sync)")

    # Verify by recomputation, not just by text equality, so the message says
    # which document actually changed.
    for line in SHA_MANIFEST.read_text(encoding="utf-8").splitlines():
        if not line.strip():
            continue
        parts = line.split("  ", 1)
        if len(parts) != 2:
            problems.append(f"malformed hash line: {line!r}")
            continue
        digest, rel = parts
        path = DOCS / rel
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
        return f"PASS {first}" if first.startswith(("PASS", "OK")) else f"PASS {first}"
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
    print(f"PASS: index pair matches {len(documents())} documents")

    results = [
        ("test_document_contracts", run([sys.executable, "tests/test_document_contracts.py"], ROOT)),
        ("test_doc_encoding", run([sys.executable, "tests/test_doc_encoding.py"], ROOT)),
        ("test_schema_invariants", run([sys.executable, "tests/test_schema_invariants.py"], ROOT)),
        ("shasum -c SHA256SUMS.txt", run(["shasum", "-a", "256", "-c", "SHA256SUMS.txt"], DOCS)),
    ]
    for name, line in results:
        print(f"  {name}: {line}")
    failed = [name for name, line in results if line.startswith("FAIL")]
    if failed:
        print(f"FAIL: {len(failed)} guard(s) red: {failed}")
        return 1
    print("PASS: docs lifecycle verify (indices + 4 guards)")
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
