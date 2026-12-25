#!/usr/bin/env python3
"""docs/ lifecycle governance: whitelist-based archival cleanup.

2026-12-26 governance change (see docs/00 §8 and docs/54):
  the historical record repositories docs/spikes/** (953 files / 166M) and
  docs/iterations/** (1218 files / 28M) were moved out of the work tree in one
  reviewable commit; their conclusions live in
  docs/54_版本历史压缩总结_V1.1-V2.0.md and the raw originals are recoverable
  from the pre-delete commit via `git show <sha>:<path>`.
  Retention policy therefore reads "compressed summary in-repo + git history",
  not "raw operational records in-repo forever".

Three-state lifecycle:
  ACTIVE    -> detailed specs, task cards, live baseline documents
  COMPLETED -> details frozen; conclusion compressed into docs/54
  ARCHIVED  -> bulk payloads / raw run records keep living in git history only

Immutable retention list (never deleted by --apply):
  - docs/*.md (incl. docs/54), docs/FILE_INDEX.txt, docs/SHA256SUMS.txt
  - docs/tasks/** (tasks.yaml, cards, state, event chain)
  - docs/archive/**
  - cases/**, contracts/**, migrations/**, evidence/**, CHANGELOG.md (outside docs/)

Current state: both cleanup scopes are already empty, so --dry-run reports a
zero-scope plan instead of failing. Reuse --apply only after the owner approves
a new scope in docs/00 §8 (and log it in docs/54).

Cleanup whitelist (both scopes are explicit and bounded):
  1. docs/spikes/<iter>/<task>/** except evidence/ and adr/ (build/run payloads)
  2. docs/iterations/<iter>/** with binary payload extensions only
     (screenshots, database snapshots, base64 blobs, archives)

Usage:
  python3 scripts/docs_lifecycle.py --dry-run [--report PATH]
  python3 scripts/docs_lifecycle.py --apply
  python3 scripts/docs_lifecycle.py --verify
"""
from __future__ import annotations

import argparse
import hashlib
import re
import subprocess
import sys
from collections import defaultdict
from datetime import datetime, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DOCS = ROOT / "docs"
LIFECYCLE_LOG = DOCS / "iterations" / "M3-lifecycle-log.md"
LIFECYCLE_PLAN = DOCS / "iterations" / "M3-lifecycle-plan.txt"
SHA_MANIFEST = DOCS / "SHA256SUMS.txt"
FILE_INDEX = DOCS / "FILE_INDEX.txt"

BINARY_EXTENSIONS = {
    ".png", ".jpg", ".jpeg", ".gif", ".mp4", ".webm", ".mov",
    ".db", ".db-wal", ".db-shm", ".b64", ".bin", ".zip", ".tar",
    ".gz", ".7z", ".exe", ".msi", ".dmg", ".ico", ".woff", ".woff2",
    ".ttf", ".pdf", ".wasm", ".o", ".a", ".so", ".dll",
}

PROTECTED_PARTS = {"evidence", "adr"}
PROTECTED_NAMES = {
    "tasks.yaml", "FILE_INDEX.txt", "SHA256SUMS.txt",
    "AGENT_EXECUTION_GUIDE.md", "BUILD.md",
}


def _spikes_payload_files() -> list[Path]:
    base = DOCS / "spikes"
    if not base.is_dir():
        return []
    out: list[Path] = []
    for f in base.rglob("*"):
        if not f.is_file():
            continue
        rel = f.relative_to(DOCS)
        if PROTECTED_PARTS.intersection(rel.parts):
            continue
        if f.name in PROTECTED_NAMES:
            continue
        out.append(f)
    return sorted(out)


def _iteration_binary_files() -> list[Path]:
    base = DOCS / "iterations"
    if not base.is_dir():
        return []
    out: list[Path] = []
    for f in base.rglob("*"):
        if not f.is_file():
            continue
        if f.suffix.lower() not in BINARY_EXTENSIONS:
            continue
        if f.name in PROTECTED_NAMES:
            continue
        out.append(f)
    return sorted(out)


def _index_rel_paths(path: Path) -> set[str]:
    text = SHA_MANIFEST.read_text(encoding="utf-8")
    return {
        line.split("  ", 1)[1]
        for line in text.splitlines()
        if "  " in line
    }


LINK_PATTERN = re.compile(r"!?\[[^\]]*\]\(([^)]+)\)")
NON_AUTHORED_DIRS = {"node_modules", ".pnpm", "dist", "target", "build"}


def _referenced_by_retained_docs(spike_candidates: list[Path]) -> set[Path]:
    """Protect any binary explicitly linked from retained Markdown docs."""
    drop = set(spike_candidates)
    refs: set[Path] = set()
    for md in ROOT.rglob("*.md"):
        if md in drop:
            continue
        if NON_AUTHORED_DIRS.intersection(md.relative_to(ROOT).parts):
            continue
        try:
            text = md.read_text(encoding="utf-8")
        except OSError:
            continue
        for raw in LINK_PATTERN.findall(text):
            target = raw.strip().split()[0].strip("<>")
            if not target or target.startswith(("http://", "https://", "mailto:", "#", "data:")):
                continue
            target = target.split("#", 1)[0].split("?", 1)[0]
            if target:
                refs.add((md.parent / target).resolve())
    return refs


def collect() -> dict:
    spikes = _spikes_payload_files()
    iters = _iteration_binary_files()
    protected = _referenced_by_retained_docs(spikes)
    spikes = [f for f in spikes if f.resolve() not in protected]
    iters = [f for f in iters if f.resolve() not in protected]
    spike_set = set(spikes)
    all_files = spikes + iters
    indexed = _index_rel_paths(SHA_MANIFEST)
    groups: dict[str, dict[str, int]] = defaultdict(lambda: {"files": 0, "bytes": 0, "indexed": 0})
    for f in all_files:
        key = "spikes_payload" if f in spike_set else "iterations_binary"
        rel = str(f.relative_to(DOCS))
        groups[key]["files"] += 1
        groups[key]["bytes"] += f.stat().st_size
        if rel in indexed:
            groups[key]["indexed"] += 1
    return {
        "spikes": spikes,
        "iterations": iters,
        "all": all_files,
        "manifest_paths": [str(f.relative_to(ROOT)) for f in all_files],
        "groups": dict(groups),
        "total_bytes": sum(f.stat().st_size for f in all_files),
    }


def _format_report(plan: dict) -> str:
    lines = [
        "# Maestro docs/ lifecycle cleanup plan (dry-run)",
        f"# Generated: {datetime.now(timezone.utc).isoformat()}",
        "# Retention: docs/*.md (incl. docs/54), docs/tasks/**, docs/archive/**,",
        "#            cases/**, contracts/**, migrations/**, CHANGELOG.md",
        "# Note: docs/spikes/** and docs/iterations/** were moved out of the work",
        "#       tree on 2026-12-26; conclusions live in docs/54, originals in git history",
        "# Scope A: docs/spikes/** non-evidence/non-adr payloads",
        "# Scope B: docs/iterations/** binary extensions only",
        "",
    ]
    for key, stat in plan["groups"].items():
        lines.append(
            f"## {key}: {stat['files']} files, "
            f"{stat['bytes']} bytes ({stat['bytes'] / 1e6:.2f} MB), "
            f"{stat['indexed']} index rows"
        )
    lines.append(f"## TOTAL: {len(plan['all'])} files, {plan['total_bytes']} bytes "
                 f"({plan['total_bytes'] / 1e6:.2f} MB)")
    lines.append("")
    for f in plan["all"]:
        lines.append(f"{f.stat().st_size:>12}  {f.relative_to(ROOT)}")
    return "\n".join(lines) + "\n"


def _prune_indices(removed: set[str]) -> tuple[int, int]:
    def _gone(rel: str) -> bool:
        return rel in removed and not (DOCS / rel).is_file()

    sha_before = SHA_MANIFEST.read_text(encoding="utf-8").splitlines()
    sha_after = [
        line for line in sha_before
        if not ("  " in line and _gone(line.split("  ", 1)[1]))
    ]
    idx_before = FILE_INDEX.read_text(encoding="utf-8").splitlines()
    idx_after = [
        line for line in idx_before
        if not _gone(line)
    ]
    SHA_MANIFEST.write_text("\n".join(sha_after) + "\n", encoding="utf-8")
    FILE_INDEX.write_text("\n".join(idx_after) + "\n", encoding="utf-8")
    return len(sha_before) - len(sha_after), len(idx_before) - len(idx_after)


def _sha256(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def _sync_indices_for_lifecycle() -> None:
    """Refresh changed hashes (e.g. docs/00) and register lifecycle artifacts."""
    sha_lines = SHA_MANIFEST.read_text(encoding="utf-8").splitlines()
    refreshed: list[str] = []
    known: set[str] = set()
    for line in sha_lines:
        if "  " not in line:
            refreshed.append(line)
            continue
        digest, rel = line.split("  ", 1)
        known.add(rel)
        path = DOCS / rel
        if path.is_file():
            new = _sha256(path)
            refreshed.append(f"{new}  {rel}" if new != digest else line)
    for name in ("iterations/M3-lifecycle-plan.txt", "iterations/M3-lifecycle-log.md"):
        path = DOCS / name
        if path.is_file() and name not in known:
            refreshed.append(f"{_sha256(path)}  {name}")
            known.add(name)
    SHA_MANIFEST.write_text("\n".join(refreshed) + "\n", encoding="utf-8")

    idx_lines = FILE_INDEX.read_text(encoding="utf-8").splitlines()
    idx_known = set(idx_lines)
    for name in ("iterations/M3-lifecycle-plan.txt", "iterations/M3-lifecycle-log.md"):
        if (DOCS / name).is_file() and name not in idx_known:
            idx_lines.append(name)
            idx_known.add(name)
    count = sum(1 for line in idx_lines if line and not line.startswith("#")
                and not line.startswith("File count:"))
    idx_lines = [
        f"File count: {count}" if line.startswith("File count:") else line
        for line in idx_lines
    ]
    FILE_INDEX.write_text("\n".join(idx_lines) + "\n", encoding="utf-8")


def _append_lifecycle_log(plan: dict, freed: int, sha_removed: int, idx_removed: int) -> None:
    ts = datetime.now(timezone.utc).isoformat()
    digest = hashlib.sha256(
        "\n".join(plan.get("manifest_paths") or [
            str(f.relative_to(ROOT)) for f in plan["all"]
        ]).encode("utf-8")
    ).hexdigest()[:16]
    lines = [
        "",
        f"## {ts} · docs/ lifecycle cleanup (Option A)",
        "",
        "- 触发：项目负责人确认选项 A（保留全部操作记录、任务卡与用例库）",
        "- 机制：`scripts/docs_lifecycle.py`（三态 ACTIVE/COMPLETED/ARCHIVED + 白名单清理）",
        f"- 清理范围：spikes 非 evidence/adr 运行产物 + iterations 历史二进制（清单哈希 `{digest}`）",
        f"- 删除文件数：{len(plan['all'])}；释放：{freed} bytes ({freed / 1e6:.2f} MB)",
        f"- 索引同步：`docs/SHA256SUMS.txt` 移除 {sha_removed} 行；"
        f"`docs/FILE_INDEX.txt` 移除 {idx_removed} 行",
        "- 保留清单：spikes evidence/adr、tasks.yaml 与全部任务卡、"
        "iterations/*-session.md 与全部文本结论、cases/、contracts/、CHANGELOG.md、evidence/",
        "- 可复核清单：`docs/iterations/M3-lifecycle-plan.txt`",
        "- 守卫复验：见文末同次记录或当次终端输出",
    ]
    if not LIFECYCLE_LOG.parent.is_dir():
        # Legacy iterations/ tree is archived; the entry goes to the caller's log
        # (docs/54 追加节) instead of resurrecting a deleted directory.
        print("lifecycle log archived: append this entry to docs/54 manually")
        print("\n".join(lines))
        return
    with LIFECYCLE_LOG.open("a", encoding="utf-8") as fh:
        fh.write("\n".join(lines) + "\n")


def _run_guards() -> list[str]:
    commands = [
        ("case_lint --strict", [sys.executable, "scripts/case_lint.py", "--strict"]),
        ("test_i0_1_evidence", [sys.executable, "tests/test_i0_1_evidence.py"]),
        ("test_document_contracts", [sys.executable, "tests/test_document_contracts.py"]),
        ("test_case_library", [sys.executable, "tests/test_case_library.py"]),
        ("sha256sum -c SHA256SUMS.txt", ["sha256sum", "-c", "SHA256SUMS.txt"]),
    ]
    results: list[str] = []
    for name, cmd in commands:
        cwd = DOCS if name.startswith("sha256sum") else ROOT
        proc = subprocess.run(cmd, cwd=cwd, capture_output=True, text=True)
        tail = (proc.stdout or proc.stderr).strip().splitlines()
        summary = tail[-1] if tail else "(no output)"
        results.append(f"{'PASS' if proc.returncode == 0 else 'FAIL'} {name}: {summary[:160]}")
    return results


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--dry-run", action="store_true", help="Print full deletion plan")
    mode.add_argument("--apply", action="store_true", help="Execute whitelisted cleanup")
    mode.add_argument("--finalize", action="store_true",
                      help="Resume index/log sync from the saved plan after an interrupted --apply")
    mode.add_argument("--verify", action="store_true", help="Run guard checks only")
    parser.add_argument("--report", type=Path, help="Write full dry-run path list")
    args = parser.parse_args(argv)

    if args.verify:
        for line in _run_guards():
            print(line)
        return 0

    if args.finalize:
        rows = LIFECYCLE_PLAN.read_text(encoding="utf-8").splitlines()
        entries = [
            (int(parts[0]), parts[1])
            for line in rows
            if line.strip()[:1].isdigit()
            for parts in [line.split(None, 1)]
            if len(parts) == 2 and parts[1].startswith("docs/")
        ]
        removed_rel = {
            str(Path(path).relative_to("docs")) for _, path in entries
        }
        freed = sum(size for size, p in entries if not (ROOT / p).is_file())
        resume_plan = {"all": [], "manifest_paths": [p for _, p in entries],
                       "total_bytes": freed}
        return _finalize(resume_plan, removed_rel, freed, 0, "\n".join(rows) + "\n")

    plan = collect()
    plan_report = _format_report(plan)
    if args.dry_run:
        target = args.report or LIFECYCLE_PLAN
        target.write_text(plan_report, encoding="utf-8")
        print(f"DRY-RUN: {len(plan['all'])} files, {plan['total_bytes']} bytes "
              f"({plan['total_bytes'] / 1e6:.2f} MB)")
        for key, stat in plan["groups"].items():
            print(f"  {key}: {stat['files']} files, {stat['bytes'] / 1e6:.2f} MB, "
                  f"{stat['indexed']} index rows")
        print(f"Full path list: {target}")
        return 0

    # --apply: delete in bounded batches by parent directory, verify whitelist each time
    by_parent: dict[Path, list[Path]] = defaultdict(list)
    for f in plan["all"]:
        by_parent[f.parent].append(f)
    spike_set = set(plan["spikes"])
    removed_rel: set[str] = set()
    freed = 0
    batches = 0
    for parent, files in sorted(by_parent.items()):
        for f in files:
            rel = str(f.relative_to(DOCS))
            if f in spike_set:
                assert "evidence" not in Path(rel).parts and "adr" not in Path(rel).parts
            else:
                assert f.suffix.lower() in BINARY_EXTENSIONS
            assert f.is_file()
            freed += f.stat().st_size
            f.unlink()
            removed_rel.add(rel)
        batches += 1
    # Remove directories that became empty inside the two whitelisted scopes only
    for scope in (DOCS / "spikes", DOCS / "iterations"):
        for d in sorted(scope.rglob("*"), key=lambda p: len(p.parts), reverse=True):
            if d.is_symlink() or not d.is_dir():
                continue
            try:
                if not any(d.iterdir()):
                    d.rmdir()
            except OSError:
                continue
    return _finalize(plan, removed_rel, freed, batches, plan_report)


def _finalize(plan: dict, removed_rel: set[str], freed: int, batches: int,
              plan_report: str) -> int:
    sha_removed, idx_removed = _prune_indices(removed_rel)
    if LIFECYCLE_LOG.parent.is_dir():
        if not LIFECYCLE_LOG.is_file():
            LIFECYCLE_LOG.write_text("# docs/ lifecycle operation log\n", encoding="utf-8")
        if not LIFECYCLE_PLAN.is_file():
            LIFECYCLE_PLAN.write_text(plan_report, encoding="utf-8")
    _append_lifecycle_log(plan, freed, sha_removed, idx_removed)
    _sync_indices_for_lifecycle()
    guards = _run_guards()
    if LIFECYCLE_LOG.parent.is_dir():
        with LIFECYCLE_LOG.open("a", encoding="utf-8") as fh:
            fh.write("- 守卫明细：\n")
            for line in guards:
                fh.write(f"  - {line}\n")
        _sync_indices_for_lifecycle()
    print(f"APPLIED: {len(removed_rel)} files across {batches} directories, "
          f"freed {freed} bytes ({freed / 1e6:.2f} MB)")
    print(f"Indices: SHA256SUMS -{sha_removed}, FILE_INDEX -{idx_removed}")
    for line in guards:
        print(" ", line)
    return 0 if all(line.startswith("PASS") for line in guards) else 1


if __name__ == "__main__":
    raise SystemExit(main())
