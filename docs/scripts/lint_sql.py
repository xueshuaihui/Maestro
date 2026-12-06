#!/usr/bin/env python3
"""Lint the SQL assets: the scaffold baseline and the real product migrations.

The linter scans both places SQL is authored in this repo:

  * `src-tauri/crates/*/migrations/*.sql` — scaffold migrations
  * `migrations/*.sql` — the product migrations that ship with the schema

Rules:

  1. migration files follow `NNNN_name.sql` (four digits). Files under
     `migrations/` may additionally be `preflight_*.sql`, the documented
     read-only pre-upgrade reports (see `migrations/README.md`).
  2. no tab characters; the file ends with exactly one newline.
  3. every statement is terminated: statements are found by walking the text
     and counting semicolons at parenthesis depth 0 (strings/comments skipped),
     not by looking at the first token of a line. A statement that never ends,
     or a file that ends mid-parenthesis, fails.
  4. destructive statements carry a guard:
       - `DROP TABLE t` needs `IF EXISTS`, or the same file must first copy the
         table's data (`INSERT ... SELECT ... FROM t`) or rename a rebuilt table
         back to `t`. The four product migrations rebuild/retire legacy tables
         this way; a bare drop with no replacement still fails.
       - `DELETE FROM` needs a `WHERE`; `TRUNCATE` needs `IF EXISTS`.

Exit 0 when clean, 1 on the first violation of any file (message points at
file:line). A directory with no SQL at all fails: a vacuous check is worse than
no check.
"""
from __future__ import annotations

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
NAME_RE = re.compile(r"^\d{4}_[a-z0-9_]+\.sql$")
PREFLIGHT_RE = re.compile(r"^preflight_[a-z0-9_]+\.sql$")
DESTRUCTIVE = re.compile(r"^\s*(DROP\s+TABLE|DELETE\s+FROM|TRUNCATE)\b", re.IGNORECASE)


def sql_files() -> list[Path]:
    files = list(ROOT.glob("src-tauri/crates/*/migrations/*.sql"))
    files += list((ROOT / "migrations").glob("*.sql"))
    return sorted(set(files))


def scan(text: str) -> tuple[str, list[int]]:
    """Return comment/string-stripped text plus the source line of each char."""
    cleaned: list[str] = []
    lines: list[int] = []
    line = 1
    i = 0
    while i < len(text):
        ch = text[i]
        if ch == "\n":
            cleaned.append("\n")
            lines.append(line)
            line += 1
            i += 1
            continue
        if ch == "-" and text.startswith("--", i):
            while i < len(text) and text[i] != "\n":
                cleaned.append(" ")
                lines.append(line)
                i += 1
            continue
        if ch in ("'", '"'):
            quote = ch
            cleaned.append(" ")
            lines.append(line)
            i += 1
            while i < len(text):
                if text[i] == quote:
                    if quote == "'" and text.startswith("''", i):
                        cleaned.append("  ")
                        lines.append(line)
                        i += 2
                        continue
                    cleaned.append(" ")
                    lines.append(line)
                    i += 1
                    break
                if text[i] == "\n":
                    line += 1
                cleaned.append(" " if text[i] != "\n" else "\n")
                lines.append(line)
                i += 1
            continue
        cleaned.append(ch)
        lines.append(line)
        i += 1
    return "".join(cleaned), lines


def bad_statements(text: str) -> list[int]:
    """Line numbers where a statement is left unterminated."""
    cleaned, lines = scan(text)
    problems: list[int] = []
    depth = 0
    start_line = None
    has_content = False
    for position, ch in enumerate(cleaned):
        line = lines[position]
        if ch in " \t\r\n":
            continue
        if start_line is None:
            start_line = line
        has_content = True
        if ch == "(":
            depth += 1
        elif ch == ")":
            depth = max(0, depth - 1)
        elif ch == ";" and depth == 0:
            start_line = None
            has_content = False
    if has_content and start_line is not None:
        problems.append(start_line)
    return problems


def drop_is_compensated(text: str, table: str, drop_end: int) -> bool:
    before = text[:drop_end]
    after = text[drop_end:]
    copied = re.search(rf"\bFROM\s+{re.escape(table)}\b", before, re.IGNORECASE)
    rebuilt = re.search(
        rf"\bRENAME\s+TO\s+{re.escape(table)}\b", after, re.IGNORECASE
    )
    return bool(copied or rebuilt)


def check(path: Path) -> list[str]:
    problems: list[str] = []
    is_preflight = PREFLIGHT_RE.match(path.name)
    if not (NAME_RE.match(path.name) or is_preflight):
        problems.append(f"{path.name}: file name must match NNNN_name.sql")

    text = path.read_bytes().decode("utf-8")
    if "\t" in text:
        problems.append(f"{path.name}: contains tab characters")
    if not text.endswith("\n") or text.endswith("\n\n"):
        problems.append(f"{path.name}: file must end with exactly one newline")

    cleaned, _ = scan(text)
    if cleaned.count("(") != cleaned.count(")"):
        problems.append(
            f"{path.name}: unbalanced parentheses "
            f"({cleaned.count('(')} '(' vs {cleaned.count(')')} ')')"
        )
    for line in bad_statements(text):
        problems.append(f"{path.name}:{line}: statement is not terminated with ';'")

    for match in DESTRUCTIVE.finditer(cleaned):
        line = cleaned.count("\n", 0, match.start()) + 1
        start, end = match.span()
        stmt = cleaned[start:end]
        keyword = re.sub(r"\s+", " ", stmt.strip()).upper()
        tail = cleaned[end : end + 400]
        if keyword.startswith("DROP TABLE"):
            table_match = re.match(r"\s+([A-Za-z0-9_]+)", tail)
            table = table_match.group(1) if table_match else ""
            has_guard = re.match(r"\s+IF\s+EXISTS\b", tail, re.IGNORECASE)
            if not has_guard and not drop_is_compensated(text, table, end):
                problems.append(
                    f"{path.name}:{line}: DROP TABLE without IF EXISTS and without a "
                    "data-preserving rebuild/rename in the same file"
                )
        elif keyword.startswith("DELETE FROM"):
            if not re.search(r"\bWHERE\b", tail, re.IGNORECASE):
                problems.append(
                    f"{path.name}:{line}: DELETE FROM without a WHERE guard"
                )
        elif keyword.startswith("TRUNCATE"):
            if not re.match(r"\s+IF\s+EXISTS\b", tail, re.IGNORECASE):
                problems.append(
                    f"{path.name}:{line}: TRUNCATE without IF EXISTS guard"
                )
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
