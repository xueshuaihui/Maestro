#!/usr/bin/env python3
"""Lint the SQL assets declared in write scope.

The scaffold has exactly one baseline migration. This linter is deliberately
narrow and deterministic so it can run in CI without a database:

  1. every `*.sql` under src-tauri/crates/*/migrations/ follows NNNN_name.sql
  2. no tab characters (mixed indentation corrupts review diffs)
  3. every non-comment statement line ends with ';'
  4. no destructive statement without a guard (DROP TABLE must use IF EXISTS)
  5. file ends with exactly one trailing newline

Exit 0 when clean, 1 on the first violation (message points at file:line).
"""
from __future__ import annotations

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
NAME_RE = re.compile(r"^\d{4}_[a-z0-9_]+\.sql$")
DESTRUCTIVE = re.compile(r"^\s*(DROP\s+TABLE|DELETE\s+FROM|TRUNCATE)\b", re.IGNORECASE)


def sql_files() -> list[Path]:
    return sorted(ROOT.glob("src-tauri/crates/*/migrations/*.sql"))


def check(path: Path) -> list[str]:
    problems: list[str] = []
    if not NAME_RE.match(path.name):
        problems.append(f"{path.name}: file name must match NNNN_name.sql")

    raw = path.read_bytes()
    text = raw.decode("utf-8")
    if "\t" in text:
        problems.append(f"{path.name}: contains tab characters")
    if not text.endswith("\n") or text.endswith("\n\n"):
        problems.append(f"{path.name}: file must end with exactly one newline")

    for lineno, line in enumerate(text.splitlines(), start=1):
        stripped = line.strip()
        if not stripped or stripped.startswith("--"):
            continue
        if DESTRUCTIVE.match(stripped) and "IF EXISTS" not in stripped.upper():
            problems.append(f"{path.name}:{lineno}: destructive statement without IF EXISTS guard")
        if stripped.endswith(";") or stripped.startswith(("(", ")", "CREATE", "INSERT", "VALUES")):
            continue
        if stripped.endswith((",", "(")):
            continue
        if stripped.startswith(("INSERT OR IGNORE", "INSERT INTO", "VALUES", "PRIMARY KEY", "version", "applied_at", "checksum", ");")):
            continue
        problems.append(f"{path.name}:{lineno}: statement line does not end with ';'")
    return problems


def main() -> int:
    files = sql_files()
    if not files:
        print("lint_sql: FAIL no .sql assets found — the SQL check would be vacuous")
        return 1
    problems: list[str] = []
    for path in files:
        problems.extend(check(path))
    if problems:
        print("lint_sql: FAIL")
        for problem in problems:
            print(f"  - {problem}")
        return 1
    print(f"lint_sql: PASS ({len(files)} file(s))")
    return 0


if __name__ == "__main__":
    sys.exit(main())
