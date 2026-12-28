"""Validate the local .rules/ governance set for the paused baseline.

The 6 product documents now live in the Feishu wiki, not in local docs/.
This guard pins the rule set, its index/hash pair, the Feishu CLI target
mapping, and the absence of a resurrected local docs/ directory.
"""
from pathlib import Path
import hashlib
import re
import sys

ROOT = Path(__file__).resolve().parents[1]
RULES = ROOT / ".rules"
errors = []

EXPECTED_RULES = [
    "README.md",
    "engineering.md",
    "feishu-cli.md",
    "online-docs.md",
    "prototype.md",
]
INDEX_FILES = ["FILE_INDEX.txt", "SHA256SUMS.txt"]

# Feishu wiki target (space 7683189336593927346, root H7CPwyUTLiVER2k7fgQcZwTinfe).
WIKI_ROOT = "https://my.feishu.cn/wiki/H7CPwyUTLiVER2k7fgQcZwTinfe"
CHILD_OBJ_TOKENS = [
    "CkRWdCy3CoXqjSxEq1Xc4z8Pncd",  # README
    "OKENdwrRHopVlkxgX3ocWEJLnNe",  # 00
    "R8PDdGdwzoz8YVx7PcYcRPSbnTT",  # 01
    "MiC9dQW41oChI5xW9gwcZjmknWf",  # 02
    "NdUVd01SdoY7OBxwqF4cnnFBnVg",  # 03
    "DXiNdox6Co1EtHxJNi4c3Yi7nNc",  # 04
]

actual_md = sorted(p.name for p in RULES.glob("*.md")) if RULES.is_dir() else []
if actual_md != sorted(EXPECTED_RULES):
    errors.append(f".rules/ set mismatch: missing={sorted(set(EXPECTED_RULES) - set(actual_md))} "
                  f"extra={sorted(set(actual_md) - set(EXPECTED_RULES))}")

texts = {}
for name in EXPECTED_RULES:
    path = RULES / name
    if not path.is_file():
        continue
    text = path.read_text(encoding="utf-8")
    texts[name] = text
    if not text.strip() or not text.startswith("# "):
        errors.append(f"{name}: must be a non-empty Markdown file starting with a level-1 heading")

if (ROOT / "docs").exists():
    errors.append("local docs/ must stay removed (product docs are maintained in the Feishu wiki)")

if "README.md" in texts:
    readme = texts["README.md"]
    if WIKI_ROOT not in readme or "暂停" not in readme:
        errors.append("README.md: must declare the paused baseline and the wiki entry point")
if "feishu-cli.md" in texts:
    cli = texts["feishu-cli.md"]
    for needle in [WIKI_ROOT, "7683189336593927346", "H7CPwyUTLiVER2k7fgQcZwTinfe",
                   "lark-cli", "--doc-format markdown"] + CHILD_OBJ_TOKENS:
        if needle not in cli:
            errors.append(f"feishu-cli.md: missing required Feishu CLI fact {needle!r}")
if "online-docs.md" in texts:
    online = texts["online-docs.md"]
    for needle in ("[已实现]", "[仅设计]", "[待定]", "NOT_TESTED", "三态"):
        if needle not in online:
            errors.append(f"online-docs.md: missing three-state discipline keyword {needle!r}")
if "prototype.md" in texts and "prototype/web" not in texts["prototype.md"]:
    errors.append("prototype.md: must pin the local prototype/web baseline")
if "engineering.md" in texts:
    eng = texts["engineering.md"]
    for needle in ("契约先行", "client_harness.py", "幂等", "暂停"):
        if needle not in eng:
            errors.append(f"engineering.md: missing engineering discipline keyword {needle!r}")

index_path = RULES / "FILE_INDEX.txt"
sums_path = RULES / "SHA256SUMS.txt"
if not index_path.is_file():
    errors.append(".rules/FILE_INDEX.txt is missing")
else:
    index_text = index_path.read_text(encoding="utf-8")
    listed = [
        line.strip()
        for line in index_text.splitlines()
        if line.strip() and not line.startswith("#") and not line.startswith("File count:")
    ]
    count_match = re.search(r"^File count:\s*(\d+)$", index_text, re.M)
    if not count_match:
        errors.append(".rules/FILE_INDEX.txt is missing the 'File count: N' line")
    elif int(count_match.group(1)) != len(listed):
        errors.append(".rules/FILE_INDEX.txt File count disagrees with listed files")
    if sorted(listed) != sorted(EXPECTED_RULES):
        errors.append(".rules/FILE_INDEX.txt does not list exactly the rule set")
    if listed != sorted(listed, key=lambda p: (p.count("/"), p)):
        errors.append(".rules/FILE_INDEX.txt is not sorted by (depth, path)")

if not sums_path.is_file():
    errors.append(".rules/SHA256SUMS.txt is missing")
else:
    declared = {}
    for line in sums_path.read_text(encoding="utf-8").splitlines():
        line = line.strip()
        if not line:
            continue
        parts = line.split("  ", 1)
        if len(parts) != 2:
            errors.append(f".rules/SHA256SUMS.txt: malformed line {line!r}")
            continue
        digest, rel = parts
        declared[rel] = digest
    if sorted(declared) != sorted(EXPECTED_RULES):
        errors.append(".rules/SHA256SUMS.txt does not cover exactly the rule set")
    for rel, digest in declared.items():
        path = RULES / rel
        if path.is_file() and hashlib.sha256(path.read_bytes()).hexdigest() != digest:
            errors.append(f".rules/SHA256SUMS.txt: stale hash for {rel}")
extra_files = sorted(
    p.name for p in RULES.iterdir() if p.is_file() and p.name not in EXPECTED_RULES + INDEX_FILES
) if RULES.is_dir() else []
if extra_files:
    errors.append(f".rules/ contains unexpected files: {extra_files}")

print(f"rules={len(texts)} wiki_root={WIKI_ROOT}")
if errors:
    print(f"FAIL: {len(errors)} rule contract errors")
    for error in errors:
        print(" -", error)
    sys.exit(1)
print("PASS: .rules/ set, index/hash pair, Feishu CLI mapping, paused baseline")
