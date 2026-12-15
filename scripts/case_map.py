#!/usr/bin/env python3
"""PROC-002 task <-> case gap mapping.

Cross-checks three sources:
  contracts/traceability.csv   requirement -> tasks, test_ids
  cases/*/TC-*.yaml            case clusters (scenarios live here)
  docs/tasks/tasks.yaml        task cards, each carrying test_ids

Emits four-quadrant gap classification per requirement and per task:
  READY      has case cluster(s) + has task(s)      -> can start now
  NEED_TASK  has case cluster(s), no task            -> split a task
  NEED_CASE  has task(s), no case cluster            -> task is unverifiable, write cases first
  BACKLOG    neither                                 -> not yet in scope

Usage:
  python3 scripts/case_map.py            # report to stdout
  python3 scripts/case_map.py --write    # also write cases/gap-report.md
"""
from __future__ import annotations

import argparse
import csv
import sys
from collections import Counter, defaultdict
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parents[1]
CASES = ROOT / "cases"
TRACE = ROOT / "contracts" / "traceability.csv"
TASKS = ROOT / "docs" / "tasks" / "tasks.yaml"
OUT = CASES / "gap-report.md"


def split_ids(raw: str) -> list[str]:
    return [x.strip() for x in str(raw or "").replace(",", ";").split(";") if x.strip()]


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--write", action="store_true")
    args = ap.parse_args()

    with TRACE.open(encoding="utf-8-sig") as fh:
        trace = [r for r in csv.DictReader(fh) if r.get("requirement_id")]

    tasks_doc = yaml.safe_load(TASKS.read_text(encoding="utf-8"))
    tasks = {t["task_id"]: t for t in tasks_doc["tasks"]}

    case_clusters: dict[str, dict] = {}
    cluster_of_req: dict[str, set[str]] = defaultdict(set)
    for path in sorted(CASES.glob("*/TC-*.yaml")):
        doc = yaml.safe_load(path.read_text(encoding="utf-8"))
        if not isinstance(doc, dict):
            continue
        cid = doc["cluster"]
        case_clusters[cid] = doc
        for rid in doc.get("requirement_ids") or []:
            cluster_of_req[rid].add(cid)

    task_clusters: dict[str, set[str]] = {}
    cluster_tasks: dict[str, set[str]] = defaultdict(set)
    for tid, t in tasks.items():
        tc = {x.strip() for x in (t.get("test_ids") or []) if str(x).strip()}
        task_idents = {x.split(".")[0] for x in tc}  # TC-001.S01 -> TC-001
        task_clusters[tid] = task_idents
        for c in task_idents:
            cluster_tasks[c].add(tid)

    rows = []
    quad = Counter()
    for r in trace:
        rid = r["requirement_id"].strip()
        tids = [x for x in split_ids(r.get("task_ids")) if x in tasks]
        declared_tc = {x.split(".")[0] for x in split_ids(r.get("test_ids"))}
        have_case = {c for c in declared_tc if c in case_clusters}
        if have_case and tids:
            q = "READY"
        elif have_case and not tids:
            q = "NEED_TASK"
        elif tids and not have_case:
            q = "NEED_CASE"
        else:
            q = "BACKLOG"
        quad[q] += 1
        rows.append({
            "requirement_id": rid,
            "quad": q,
            "clusters_declared": sorted(declared_tc),
            "clusters_with_cases": sorted(have_case),
            "tasks": tids,
        })

    dead_tasks = {
        tid: sorted(c for c in cs if c not in case_clusters)
        for tid, cs in task_clusters.items()
        if cs and any(c not in case_clusters for c in cs)
    }
    no_case_tasks = [tid for tid, cs in task_clusters.items() if not cs]
    orphan_clusters = sorted(c for c in case_clusters if not cluster_tasks.get(c))

    print("requirements:", len(rows))
    for k in ("READY", "NEED_TASK", "NEED_CASE", "BACKLOG"):
        print(f"  {k:10s} {quad[k]}")
    print("case clusters:", len(case_clusters), "| tasks:", len(tasks))
    print("clusters without any task (orphan):", len(orphan_clusters), orphan_clusters[:10])
    print("tasks referencing a non-existent cluster:", len(dead_tasks))
    print("tasks with no test_ids:", len(no_case_tasks))

    if args.write:
        by_quad = defaultdict(list)
        for r in rows:
            by_quad[r["quad"]].append(r)
        lines = [
            "# 需求 / 用例 / 任务 缺口报告（PROC-002）",
            "",
            "> 由 `scripts/case_map.py --write` 生成，请勿手工编辑。",
            "",
            f"- 需求总数：{len(rows)}",
            f"- 用例簇：{len(case_clusters)}",
            f"- 任务：{len(tasks)}",
            "",
            "| 象限 | 含义 | 数量 |",
            "| --- | --- | --- |",
            f"| READY | 有簇有任务，可立即开工 | {quad['READY']} |",
            f"| NEED_TASK | 有簇无任务，需拆任务 | {quad['NEED_TASK']} |",
            f"| NEED_CASE | 有任务无簇，任务不可验证 | {quad['NEED_CASE']} |",
            f"| BACKLOG | 两者皆无 | {quad['BACKLOG']} |",
            "",
            "## NEED_CASE（优先补用例，否则任务完成无法验收）",
            "",
            "| 需求 | 声明簇 | 关联任务 |",
            "| --- | --- | --- |",
        ]
        for r in sorted(by_quad["NEED_CASE"], key=lambda x: x["requirement_id"]):
            lines.append(f"| {r['requirement_id']} | {', '.join(r['clusters_declared']) or '—'} | {', '.join(r['tasks'])} |")
        lines += ["", "## NEED_TASK（用例已就绪，等拆任务）", "", "| 需求 | 可用簇 |", "| --- | --- |"]
        for r in sorted(by_quad["NEED_TASK"], key=lambda x: x["requirement_id"]):
            lines.append(f"| {r['requirement_id']} | {', '.join(r['clusters_with_cases'])} |")
        if orphan_clusters:
            lines += ["", "## 无任务承接的用例簇", ""] + [f"- {c}" for c in orphan_clusters]
        if dead_tasks:
            lines += ["", "## 引用不存在簇的任务（需补用例或改正 test_ids）", "", "| 任务 | 悬空簇 |", "| --- | --- |"]
            for tid in sorted(dead_tasks):
                lines.append(f"| {tid} | {', '.join(dead_tasks[tid])} |")
        if no_case_tasks:
            lines += ["", "## 完全没有 test_ids 的任务", ""] + [f"- {t}" for t in no_case_tasks]
        OUT.write_text("\n".join(lines) + "\n", encoding="utf-8")
        print("wrote", OUT.relative_to(ROOT))

    return 0




if __name__ == "__main__":
    sys.exit(main())
