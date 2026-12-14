#!/usr/bin/env python3
"""Cold-start recovery snapshot for the PROC-001 single-machine migration (P-012).

Authority:
  * docs/46_任务事务成本优化与快速推进方案.md — section 7 P4 (recovery drill),
    section 9 P-012 (cold-start, resume unfinished task with epoch+1, no dup write),
    section 10 (single point of failure -> event chain + resume.py).
  * AGENT_EXECUTION_GUIDE.md — section 14 (single-machine recovery, 5 steps).
  * DOC-045 — takeover rule (lease, epoch+1, maintainer approval).
  * docs/iterations/PROC-001-migration-ledger.md — claim/complete source of truth.

This script is a strict **read-only** scene reconstructor. It never writes git
state, never edits the ledger, never pushes. It parses unfinished claims from
the markdown ledger, probes the local repository (branches / worktrees / merge
ancestry) and GitHub (open PRs, best-effort), then emits per-task *advice*:

  * continue_pr        — branch valid and PR open (do not redo)
  * supplement_complete— merge already in main but ledger still says claimed
  * takeover           — no valid branch / no progress -> epoch+1 (approval needed)
  * blocked            — ambiguous, needs a human decision (avoid duplicate work)

`gh` is optional: if it is missing, unauthenticated, or the network is down the
PR probe degrades to ``uncertain`` ("需人工查 PR") instead of crashing. All
subprocess calls have a short timeout so a cold start finishes in seconds.

Exit codes: 0 OK (including degraded/uncertain), 2 ledger/repo parse or usage
error, 3 filesystem IO error. ``--json`` yields a structured snapshot for the
Orchestrator. ``--dry-run`` is explicit confirmation of the read-only mode.
"""
from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
from datetime import datetime, timezone
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[1]
DEFAULT_LEDGER = ROOT / "docs" / "iterations" / "PROC-001-migration-ledger.md"
DEFAULT_REPO = ROOT

EXIT_OK = 0
EXIT_USAGE = 2
EXIT_IO = 3
PROBE_TIMEOUT_S = 8

EPOCH_FENCE = (
    "旧 epoch（< 当前 epoch）的 push / PR / merge 一律拒绝，不得静默覆盖；"
    "takeover 须写 --op takeover 事件：旧 claim superseded、新 claim_id、epoch+1、"
    "维护者批准、原因与旧分支处置；同一任务仅 epoch 最大者活跃。"
)
FENCE_SHORT = " takeover(epoch+1, 需维护者批准)"

_EMPTY = frozenset({"", "—", "-", "–", "n/a", "na", "none", "null"})
_SCOPE_EXT = r"(?:py|json|md|ya?ml|ts|rs|sh|toml)"


class UsageError(Exception):
    """Ledger/repo parse or CLI usage failure (exit 2)."""


class ResumeIOError(Exception):
    """Filesystem IO failure (exit 3)."""


def norm(value: Any) -> str:
    """Normalize a markdown cell into a clean scalar ('' for empty markers)."""
    if value is None:
        return ""
    text = str(value).strip().strip("`").strip()
    return "" if text.lower() in _EMPTY else text


def parse_epoch(value: Any) -> int:
    text = norm(value)
    match = re.search(r"\d+", text)
    return int(match.group(0)) if match else 0


# --------------------------------------------------------------------------- #
# Ledger parsing (markdown tables + claim detail blocks)
# --------------------------------------------------------------------------- #
def _split_row(line: str) -> list[str]:
    return [cell.strip() for cell in line.strip().strip("|").split("|")]


def _is_separator(cells: list[str]) -> bool:
    return bool(cells) and all(re.fullmatch(r":?-{2,}:?", c or "") for c in cells)


def iter_tables(lines: list[str]):
    """Yield (headers, rows) for every pipe table that has a separator line."""
    idx = 0
    while idx < len(lines):
        line = lines[idx].strip()
        if line.startswith("|") and idx + 1 < len(lines):
            headers = _split_row(lines[idx])
            next_line = lines[idx + 1].strip()
            if next_line.startswith("|") and _is_separator(_split_row(next_line)):
                rows: list[list[str]] = []
                cur = idx + 2
                while cur < len(lines) and lines[cur].strip().startswith("|"):
                    cells = _split_row(lines[cur])
                    if not _is_separator(cells):
                        rows.append(cells)
                    cur += 1
                yield headers, rows
                idx = cur
                continue
        idx += 1


def _extract_scopes(block: str, task_id: str) -> list[str]:
    """Return write_scopes paths associated with task_id inside a detail block."""
    body_lines = block.splitlines()[1:]
    scopes: list[str] = []
    for line in body_lines:
        if "write_scopes" not in line.lower():
            continue
        lead = re.match(r"\s*-\s+([Pp]-\d+)[：:]", line)
        if lead and lead.group(1).upper() != task_id.upper():
            continue
        scopes += re.findall(r"`([^`]+\." + _SCOPE_EXT + r")`", line, re.I)
    return sorted(set(scopes))


def _detail_scopes(text: str, task_id: str) -> list[str]:
    for block in re.split(r"(?m)^###\s+", text)[1:]:
        title = block.splitlines()[0] if block.splitlines() else ""
        related = {t.upper() for t in re.findall(r"[Pp]-\d+", title)}
        for match in re.finditer(r"(?m)^-\s+([Pp]-\d+)[：:]", block):
            related.add(match.group(1).upper())
        if task_id.upper() not in related:
            continue
        scopes = _extract_scopes(block, task_id)
        if scopes:
            return scopes
    return []


def parse_ledger(text: str) -> dict[str, dict[str, Any]]:
    """Parse workstation + transaction tables into per-task claim dicts."""
    lines = text.splitlines()
    station: dict[str, dict[str, str]] = {}
    tx: dict[str, dict[str, str]] = {}

    for headers, rows in iter_tables(lines):
        hset = set(headers)
        if {"工位", "任务", "claim_id"} <= hset:
            for row in rows:
                data = dict(zip(headers, row))
                tid = norm(data.get("任务"))
                if tid:
                    station[tid] = data
        elif {"ID", "状态", "claim_id"} <= hset and "Merge SHA" in hset:
            for row in rows:
                data = dict(zip(headers, row))
                tid = norm(data.get("ID"))
                if re.fullmatch(r"[Pp]-\d+", tid):
                    tx[tid.upper()] = data

    if not tx:
        raise UsageError("无法从账本解析 P 任务事务表（缺少含 ID/claim_id/状态/Merge SHA 的表）")

    claims: dict[str, dict[str, Any]] = {}
    for tid, row in tx.items():
        st = station.get(tid, {})
        claims[tid] = {
            "task_id": tid,
            "claim_id": norm(row.get("claim_id")) or norm(st.get("claim_id")),
            "epoch": parse_epoch(row.get("epoch")) or parse_epoch(st.get("epoch")),
            "owner": norm(st.get("owner")),
            "base_sha": norm(st.get("base_sha")),
            "write_scopes": _detail_scopes(text, tid),
            "tier": norm(row.get("级别")) or norm(st.get("tier")),
            "worktree_id": norm(st.get("工位")),
            "status": norm(row.get("状态")),
            "head_sha": norm(row.get("Head SHA")),
            "merge_sha": norm(row.get("Merge SHA")),
            "gate": norm(row.get("gate")),
            "dependency": norm(row.get("依赖")),
        }
    return claims


def is_unfinished(claim: dict[str, Any]) -> bool:
    status = claim.get("status", "").lower()
    return ("claimed" in status or "in_progress" in status) and "completed" not in status


# --------------------------------------------------------------------------- #
# Repository probing (injectable runner -> fully mockable in tests)
# --------------------------------------------------------------------------- #
class CommandRunner:
    """Real subprocess runner with short timeouts and graceful degradation."""

    def __init__(self, repo: Path, timeout: int = PROBE_TIMEOUT_S):
        self.repo = repo
        self.timeout = timeout

    def _run(self, args: list[str]) -> tuple[int, str, str]:
        try:
            proc = subprocess.run(
                args, cwd=str(self.repo), capture_output=True, text=True,
                timeout=self.timeout,
            )
            return proc.returncode, proc.stdout, proc.stderr
        except FileNotFoundError:
            return 127, "", f"command not found: {args[0]}"
        except subprocess.TimeoutExpired:
            return 124, "", f"timeout after {self.timeout}s: {' '.join(args)}"
        except OSError as exc:  # pragma: no cover - environment specific
            return 126, "", str(exc)

    def is_git_repo(self) -> bool:
        rc, out, _ = self._run(["git", "rev-parse", "--is-inside-work-tree"])
        return rc == 0 and out.strip() == "true"

    def list_branches(self) -> list[str]:
        rc, out, _ = self._run(["git", "branch", "--list", "--format=%(refname:short)"])
        branches = out.splitlines() if rc == 0 else []
        rc, out, _ = self._run(["git", "branch", "-r", "--list", "--format=%(refname:short)"])
        if rc == 0:
            branches += out.splitlines()
        return [b.strip() for b in branches if b.strip()]

    def list_worktree_branches(self) -> list[str]:
        rc, out, _ = self._run(["git", "worktree", "list", "--porcelain"])
        if rc != 0:
            return []
        result = []
        for line in out.splitlines():
            if line.startswith("branch refs/heads/"):
                result.append(line[len("branch refs/heads/"):].strip())
        return result

    def is_ancestor(self, sha: str) -> bool | None:
        """True if sha is reachable from main; None if indeterminate."""
        for ref in ("main", "origin/main", "master", "origin/master"):
            rc, _, _ = self._run(["git", "merge-base", "--is-ancestor", sha, ref])
            if rc == 0:
                return True
            if rc == 1:
                return False
        return None

    def pr_open(self, branch: str) -> dict[str, Any]:
        if not branch:
            return {"status": "none", "number": None, "url": None, "note": "无分支可查 PR"}
        rc, out, err = self._run([
            "gh", "pr", "list", "--head", branch, "--state", "open",
            "--json", "number,title,url,state,headRefName",
        ])
        if rc != 0:
            detail = (err or out).strip().replace("\n", " ")[:120]
            return {
                "status": "uncertain", "number": None, "url": None,
                "note": f"gh 不可用/未认证/网络失败，需人工查 PR（{detail or 'rc=' + str(rc)}）",
            }
        try:
            data = json.loads(out)
        except (ValueError, TypeError):
            return {
                "status": "uncertain", "number": None, "url": None,
                "note": "gh 输出非 JSON，需人工查 PR",
            }
        if not isinstance(data, list) or not data:
            return {"status": "none", "number": None, "url": None, "note": "无开放 PR"}
        item = data[0] if isinstance(data[0], dict) else {}
        return {
            "status": "open",
            "number": item.get("number"),
            "url": item.get("url"),
            "note": "gh pr list 命中开放 PR",
        }


def find_branch(task_id: str, claim_id: str, branches: list[str],
                worktrees: list[str]) -> dict[str, Any]:
    """Resolve a feature branch for a claim (exact name, then fuzzy match)."""
    refs: dict[str, set[str]] = {}
    for raw in list(branches) + list(worktrees):
        short = raw[len("origin/"):] if raw.startswith("origin/") else raw
        refs.setdefault(short, set()).add(raw)

    exact = f"feature/{task_id}/{claim_id}" if claim_id else ""
    matched = exact if exact in refs else None
    if matched is None:
        tid, cid = task_id.lower(), claim_id.lower()
        scored: list[tuple[int, int, str]] = []
        for short in refs:
            low = short.lower()
            if tid in low:
                priority = 2 if cid and cid in low else 1
                scored.append((-priority, 0 if low.startswith("feature/") else 1, short))
        if scored:
            scored.sort()
            matched = scored[0][2]

    wt_norm = {w[len("origin/"):] if w.startswith("origin/") else w for w in worktrees}
    if matched is None:
        return {"name": None, "exists": False, "local": False, "remote": False,
                "worktree": False}
    raw_refs = refs.get(matched, set())
    return {
        "name": matched,
        "exists": True,
        "local": any(not r.startswith("origin/") for r in raw_refs),
        "remote": any(r.startswith("origin/") for r in raw_refs),
        "worktree": matched in wt_norm,
    }


def check_evidence(task_id: str, gate: str, ledger_text: str,
                   repo: Path) -> dict[str, Any]:
    """Report gate.json / real-client smoke evidence presence for a task."""
    gate_declared = bool(norm(gate))
    gate_path = repo / "docs" / "tasks" / task_id / "gate.json"
    gate_file = gate_path.is_file()
    paths: list[str] = []
    missing: list[str] = []
    if gate_file:
        paths.append(str(gate_path))
    if not gate_file:
        missing.append("gate.json（未找到文件）" if gate_declared
                       else "gate.json（账本 gate 为空且文件缺失）")
    smoke_re = re.compile(r"/[^\s`，；。|)]*maestro-" + re.escape(task_id.lower())
                          + r"[^\s`，；。|)]*", re.I)
    smoke = [m.group(0) for m in smoke_re.finditer(ledger_text)]
    if smoke:
        paths.extend(sorted(set(smoke)))
    else:
        missing.append("真机 smoke 报告路径（账本未记录含该任务的证据目录）")
    return {
        "gate_declared": gate_declared,
        "gate_file": gate_file,
        "paths": sorted(set(paths)),
        "missing": missing,
    }


def decide(claim: dict[str, Any], branch: dict[str, Any], pr: dict[str, Any],
           merge_in_main: bool | None, evidence: dict[str, Any]) -> tuple[str, list[str]]:
    """Return (recommendation, reasons) for one unfinished claim."""
    reasons: list[str] = []
    if merge_in_main is True:
        rec = "supplement_complete"
        reasons.append(
            f"Merge SHA {claim['merge_sha']} 已在 main 可达，账本状态仍为 claimed"
            " → 直接补写 complete 事件，不重做"
        )
        if evidence["missing"]:
            reasons.append("补 complete 时建议附证据；当前缺失: " + "、".join(evidence["missing"]))
        return rec, reasons

    if not branch["exists"] and claim.get("merge_sha") and merge_in_main is None:
        return "blocked", [
            f"Merge SHA {claim['merge_sha']} 可达性无法确认且无分支 → blocked，"
            "需人工判定是否已合并，避免重复写",
        ]

    if branch["exists"] and pr["status"] == "open":
        return "continue_pr", [
            f"功能分支 {branch['name']} 存在且关联 PR #{pr['number']} 开放 → 继续该 PR，不重做",
        ]

    if branch["exists"] and pr["status"] == "uncertain":
        reasons.append(
            f"功能分支 {branch['name']} 存在，但 PR 状态需人工核实（{pr['note']}）→ 暂按继续处理"
        )
        if evidence["missing"]:
            reasons.append("证据待补: " + "、".join(evidence["missing"]))
        return "continue_pr", reasons

    if branch["exists"] and pr["status"] == "none":
        return "takeover", [
            f"分支 {branch['name']} 存在但无开放 PR 且 Merge SHA 未可达 main → 疑似无进展，建议 takeover",
            "takeover 须维护者批准并写 --op takeover 事件（旧 claim superseded、epoch+1）",
        ]

    reasons.append("未找到有效功能分支/Worktree，且无合并证据 → 建议 takeover epoch+1")
    reasons.append("takeover 须维护者批准并写 --op takeover 事件（旧 claim superseded、epoch+1）")
    return "takeover", reasons


def build_snapshot(ledger_path: Path, repo: Path, *, runner: CommandRunner | None = None,
                   task_filter: str | None = None) -> dict[str, Any]:
    """Parse ledger + probe repo -> structured, read-only scene snapshot."""
    try:
        ledger_text = ledger_path.read_text(encoding="utf-8")
    except OSError as exc:
        raise ResumeIOError(f"cannot read ledger {ledger_path}: {exc}") from exc

    if not repo.exists():
        raise ResumeIOError(f"repo path does not exist: {repo}")
    runner = runner or CommandRunner(repo)
    if not runner.is_git_repo():
        raise UsageError(f"repo is not a git work tree: {repo}")

    claims = parse_ledger(ledger_text)
    unfinished = {tid: c for tid, c in claims.items() if is_unfinished(c)}
    if task_filter:
        wanted = task_filter.upper()
        unfinished = {tid: c for tid, c in unfinished.items() if tid == wanted}
        if not unfinished and wanted not in claims:
            raise UsageError(f"task {task_filter} not found in ledger")
        if not unfinished:
            # Requested task exists but is not unfinished: empty result, no error.
            pass

    branches = runner.list_branches()
    worktrees = runner.list_worktree_branches()

    tasks: list[dict[str, Any]] = []
    for tid in sorted(unfinished):
        claim = unfinished[tid]
        branch = find_branch(tid, claim["claim_id"], branches, worktrees)
        pr = runner.pr_open(branch["name"]) if branch["exists"] else {
            "status": "none", "number": None, "url": None, "note": "无分支，未查 PR",
        }
        merge_in_main: bool | None = None
        if claim["merge_sha"]:
            merge_in_main = runner.is_ancestor(claim["merge_sha"])
        evidence = check_evidence(tid, claim["gate"], ledger_text, repo)
        rec, reasons = decide(claim, branch, pr, merge_in_main, evidence)
        tasks.append({
            "task_id": tid,
            "claim": {
                "claim_id": claim["claim_id"],
                "epoch": claim["epoch"],
                "owner": claim["owner"],
                "base_sha": claim["base_sha"],
                "write_scopes": claim["write_scopes"],
                "tier": claim["tier"],
                "worktree_id": claim["worktree_id"],
                "status": claim["status"],
                "head_sha": claim["head_sha"],
                "merge_sha": claim["merge_sha"],
                "dependency": claim["dependency"],
            },
            "branch": branch,
            "pr": pr,
            "merge": {"sha": claim["merge_sha"] or None, "in_main": merge_in_main},
            "evidence": evidence,
            "recommendation": rec,
            "reasons": reasons,
            "next_epoch": claim["epoch"] + 1 if rec == "takeover" else None,
        })

    by_recommendation: dict[str, int] = {}
    uncertain: list[str] = []
    for task in tasks:
        rec = task["recommendation"]
        by_recommendation[rec] = by_recommendation.get(rec, 0) + 1
        merge_unknown = task["merge"]["in_main"] is None and bool(task["merge"]["sha"])
        if task["pr"]["status"] == "uncertain" or merge_unknown:
            uncertain.append(task["task_id"])

    return {
        "schema_version": 1,
        "tool": "resume.py",
        "generated_at_utc": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "ledger": str(ledger_path),
        "repo": str(repo),
        "read_only": True,
        "epoch_fence": EPOCH_FENCE,
        "summary": {
            "total_claims": len(claims),
            "unfinished_claims": len(tasks),
            "by_recommendation": by_recommendation,
            "uncertain": sorted(set(uncertain)),
        },
        "tasks": tasks,
    }


# --------------------------------------------------------------------------- #
# Rendering
# --------------------------------------------------------------------------- #
def render_json(snapshot: dict[str, Any]) -> str:
    return json.dumps(snapshot, ensure_ascii=False, indent=2)


def render_text(snapshot: dict[str, Any], *, dry_run: bool) -> str:
    mode = "dry-run（只读）" if dry_run else "只读"
    lines = [
        f"resume: 单机冷启动现场快照（{mode}，不写仓库/账本、不 push）",
        f"ledger: {snapshot['ledger']}",
        f"repo:   {snapshot['repo']}",
        f"EPOCH FENCE: {snapshot['epoch_fence']}",
        "",
        f"未完成 claim: {snapshot['summary']['unfinished_claims']}"
        f" / 账本 claim 总数: {snapshot['summary']['total_claims']}",
    ]
    if snapshot["summary"]["uncertain"]:
        lines.append("需人工核实: " + ", ".join(snapshot["summary"]["uncertain"]))
    for task in snapshot["tasks"]:
        c = task["claim"]
        lines.extend([
            "",
            f"[{task['task_id']}] {c['claim_id']} epoch={c['epoch']} "
            f"owner={c['owner'] or '?'} wt={c['worktree_id'] or '?'} tier={c['tier'] or '?'} "
            f"base={c['base_sha'] or '?'} status={c['status']}",
            "  write_scopes: " + (", ".join(c["write_scopes"]) or "账本未记录"),
            f"  分支: {task['branch']['name'] or '未找到'}"
            f"（local={'yes' if task['branch']['local'] else 'no'} "
            f"remote={'yes' if task['branch']['remote'] else 'no'} "
            f"worktree={'yes' if task['branch']['worktree'] else 'no'}）",
            f"  PR: {task['pr']['status']}"
            + (f" #{task['pr']['number']}" if task["pr"].get("number") else "")
            + (f" — {task['pr']['note']}" if task["pr"]["note"] else ""),
            f"  merge: {task['merge']['sha'] or '—'}"
            f" in_main={task['merge']['in_main']}",
            "  证据缺失: " + ("、".join(task["evidence"]["missing"]) or "无"),
            f"  建议: {task['recommendation'].upper()}"
            + (f"（epoch+1 → {task['next_epoch']}{FENCE_SHORT}）"
               if task["recommendation"] == "takeover" else ""),
        ])
        for r in task["reasons"]:
            lines.append(f"    · {r}")
    if not snapshot["tasks"]:
        lines.append("（无未完成 claim）")
    return "\n".join(lines) + "\n"


# --------------------------------------------------------------------------- #
# CLI
# --------------------------------------------------------------------------- #
def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        description="Rebuild the PROC-001 cold-start scene from the migration ledger (read-only)."
    )
    parser.add_argument(
        "--ledger", default=str(DEFAULT_LEDGER),
        help="migration ledger path (default: docs/iterations/PROC-001-migration-ledger.md)",
    )
    parser.add_argument(
        "--repo", default=str(DEFAULT_REPO),
        help="repository root to probe (default: current repository)",
    )
    parser.add_argument("--json", action="store_true", help="emit a structured JSON snapshot")
    parser.add_argument(
        "--dry-run", action="store_true",
        help="explicitly confirm read-only mode (scene is always read-only)",
    )
    parser.add_argument("--task", default=None, help="focus on a single task ID (e.g. P-012)")
    return parser


def main(argv: list[str] | None = None, *, _runner: CommandRunner | None = None) -> int:
    args = build_parser().parse_args(argv)
    ledger_path = Path(args.ledger)
    repo = Path(args.repo)
    try:
        snapshot = build_snapshot(
            ledger_path, repo, runner=_runner, task_filter=args.task,
        )
        sys.stdout.write(render_json(snapshot) if args.json
                         else render_text(snapshot, dry_run=args.dry_run))
        return EXIT_OK
    except UsageError as exc:
        print(f"ERROR: {exc}", file=sys.stderr)
        return EXIT_USAGE
    except ResumeIOError as exc:
        print(f"IO ERROR: {exc}", file=sys.stderr)
        return EXIT_IO


if __name__ == "__main__":
    raise SystemExit(main())
