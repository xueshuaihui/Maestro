#!/usr/bin/env python3
"""PROC-002 case library lint + coverage accounting.

Reads cases/*/TC-*.yaml, validates against cases/schema/case-cluster.schema.json,
and cross-checks against contracts/traceability.csv.

Exit code 0 = no hard error (coverage below target only warns unless --strict).
Exit code 1 = schema / reference / uniqueness error.
Exit code 2 = --strict and coverage target not met.

Usage:
  python3 scripts/case_lint.py
  python3 scripts/case_lint.py --write          # regenerate cases/INDEX.md + cases/coverage.json
  python3 scripts/case_lint.py --strict         # fail when requirement/page coverage below target
"""
from __future__ import annotations

import argparse
import csv
import json
import re
import sys
from collections import Counter, defaultdict
from pathlib import Path

import yaml
from jsonschema import Draft202012Validator

ROOT = Path(__file__).resolve().parents[1]
CASES = ROOT / "cases"
SCHEMA = CASES / "schema" / "case-cluster.schema.json"
TRACE = ROOT / "contracts" / "traceability.csv"
INDEX = CASES / "INDEX.md"
COVERAGE = CASES / "coverage.json"
PAGES_DOC = ROOT / "docs" / "03_信息架构与页面交互规格.md"

KIND_TARGETS = {"happy", "boundary", "error", "recovery"}
TARGET_SCENARIOS_PER_REQUIREMENT = 1
TARGET_PAGE_STATES = {"loading", "empty", "error", "disabled", "conflict"}


def load_requirements() -> dict[str, dict[str, str]]:
    with TRACE.open(encoding="utf-8-sig") as fh:
        return {r["requirement_id"].strip(): r for r in csv.DictReader(fh) if r.get("requirement_id")}


def load_pages() -> list[str]:
    if not PAGES_DOC.exists():
        return []
    text = PAGES_DOC.read_text(encoding="utf-8")
    return sorted(set(re.findall(r"\bP\d{2}\b", text)))


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--write", action="store_true", help="regenerate INDEX.md and coverage.json")
    ap.add_argument("--strict", action="store_true", help="fail on coverage gaps")
    args = ap.parse_args()

    errors: list[str] = []
    warnings: list[str] = []

    if not SCHEMA.exists():
        print(f"FATAL: schema not found at {SCHEMA}")
        return 1
    schema = json.loads(SCHEMA.read_text(encoding="utf-8"))
    validator = Draft202012Validator(schema)

    reqs = load_requirements()
    pages = load_pages()

    clusters: list[dict] = []
    seen_cluster: dict[str, Path] = {}
    seen_scenario: dict[str, Path] = {}
    scenario_owner: dict[str, str] = {}

    files = sorted(CASES.glob("*/TC-*.yaml"))
    if not files:
        print("FATAL: no case files under cases/*/TC-*.yaml")
        return 1

    for path in files:
        rel = path.relative_to(ROOT)
        try:
            doc = yaml.safe_load(path.read_text(encoding="utf-8"))
        except Exception as exc:  # noqa: BLE001
            errors.append(f"{rel}: YAML parse error: {exc}")
            continue
        if not isinstance(doc, dict):
            errors.append(f"{rel}: top level must be a mapping")
            continue

        for err in sorted(validator.iter_errors(doc), key=lambda e: list(e.path)):
            loc = "/".join(str(p) for p in err.path) or "<root>"
            errors.append(f"{rel}: schema [{loc}] {err.message}")

        cid = doc.get("cluster")
        if cid:
            if cid in seen_cluster:
                errors.append(f"{rel}: duplicate cluster id {cid} (also in {seen_cluster[cid]})")
            seen_cluster[cid] = rel
            if path.stem != cid:
                errors.append(f"{rel}: filename must equal cluster id ({cid}.yaml)")

        # directory must match domain
        if doc.get("domain") and path.parent.name != doc["domain"]:
            errors.append(f"{rel}: parent dir '{path.parent.name}' != domain '{doc['domain']}'")

        for rid in doc.get("requirement_ids") or []:
            if rid not in reqs:
                errors.append(f"{rel}: unknown requirement_id {rid} (not in contracts/traceability.csv)")

        page = doc.get("page")
        if page and page != "none" and pages and page not in pages:
            errors.append(f"{rel}: page {page} not declared in docs/03_信息架构与页面交互规格.md")

        scen = doc.get("scenarios") or []
        kinds = Counter(s.get("kind") for s in scen if isinstance(s, dict))
        for required_kind in ("happy",):
            if kinds[required_kind] == 0:
                errors.append(f"{rel}: cluster has no '{required_kind}' scenario")
        if not any(k in kinds for k in ("error", "recovery", "boundary")):
            warnings.append(f"{rel}: no error/recovery/boundary scenario (only happy paths)")

        for s in scen:
            if not isinstance(s, dict):
                continue
            sid = s.get("id", "")
            if sid in seen_scenario:
                errors.append(f"{rel}: duplicate scenario id {sid} (also in {seen_scenario[sid]})")
            seen_scenario[sid] = rel
            if cid and not sid.startswith(f"{cid}."):
                errors.append(f"{rel}: scenario {sid} must be prefixed with its cluster id")
            scenario_owner[sid] = cid or ""
            if s.get("automation") == "client" and doc.get("tier") == "A":
                warnings.append(f"{rel}: client scenario {sid} inside a Tier A cluster — tier mismatch")
            for a in s.get("assertions") or []:
                if len(str(a)) < 8:
                    warnings.append(f"{rel}: {sid} assertion looks too vague: {a!r}")
            steps = s.get("steps") or []
            for st in steps:
                if isinstance(st, dict) and st.get("expect", "").strip().lower() in {"", "ok", "正常", "通过"}:
                    errors.append(f"{rel}: {sid} step expect must state an observable outcome")

    # ---- coverage accounting ----
    req_scenarios: dict[str, set[str]] = defaultdict(set)
    page_kinds: dict[str, Counter] = defaultdict(Counter)
    automation = Counter()
    kind_total = Counter()
    status_total = Counter()
    cluster_tier = {}

    for path in files:
        try:
            doc = yaml.safe_load(path.read_text(encoding="utf-8"))
        except Exception:  # noqa: BLE001
            continue
        if not isinstance(doc, dict):
            continue
        cluster_tier[doc.get("cluster")] = doc.get("tier")
        for rid in doc.get("requirement_ids") or []:
            for s in doc.get("scenarios") or []:
                if isinstance(s, dict) and s.get("id"):
                    req_scenarios[rid].add(s["id"])
        for s in doc.get("scenarios") or []:
            if not isinstance(s, dict):
                continue
            page_kinds[doc.get("page")][s.get("kind")] += 1
            automation[s.get("automation")] += 1
            kind_total[s.get("kind")] += 1
            status_total[s.get("status")] += 1

    uncovered_reqs = sorted(r for r in reqs if len(req_scenarios.get(r, ())) < TARGET_SCENARIOS_PER_REQUIREMENT)
    thin_reqs = sorted(r for r in reqs if len(req_scenarios.get(r, ())) == 1)
    covered_reqs = [r for r in reqs if r in req_scenarios]

    # ---- traceability consistency: a case cluster claiming a requirement must be
    # listed in that requirement's test_ids, otherwise the two ledgers disagree.
    cluster_of_scenario: dict[str, str] = {}
    for path in files:
        try:
            doc = yaml.safe_load(path.read_text(encoding="utf-8"))
        except Exception:  # noqa: BLE001
            continue
        if not isinstance(doc, dict):
            continue
        for s in doc.get("scenarios") or []:
            if isinstance(s, dict) and s.get("id"):
                cluster_of_scenario[s["id"]] = doc.get("cluster")
    for rid, sids in sorted(req_scenarios.items()):
        mapped = {x.strip() for x in str(reqs[rid].get("test_ids", "")).replace(",", ";").split(";") if x.strip()}
        claimed = {cluster_of_scenario.get(s) for s in sids}
        if mapped and not (claimed & mapped):
            warnings.append(
                f"traceability drift: {rid} is claimed by {sorted(c for c in claimed if c)} "
                f"but traceability.csv maps it to {sorted(mapped)}"
            )

    scenario_total = len(seen_scenario)
    total_reqs = len(reqs)

    # page x state matrix: "state" kind scenarios count as state coverage probes
    page_matrix = {}
    for p in (pages or []) + [k for k in sorted(page_kinds) if k not in (pages or []) and k != "none"]:
        k = page_kinds.get(p, Counter())
        page_matrix[p] = {
            "scenarios": sum(k.values()),
            "state_probe": k.get("state", 0),
            "happy": k.get("happy", 0),
            "error": k.get("error", 0) + k.get("recovery", 0),
        }

    coverage = {
        "generated_by": "scripts/case_lint.py",
        "clusters": len(files),
        "scenarios": scenario_total,
        "requirements_total": total_reqs,
        "requirements_covered": len(covered_reqs),
        "requirements_uncovered": len(uncovered_reqs),
        "requirements_single_scenario": len(thin_reqs),
        "by_automation": dict(automation),
        "by_kind": dict(kind_total),
        "by_status": dict(status_total),
        "by_tier": dict(Counter(cluster_tier.values())),
        "page_matrix": page_matrix,
        "uncovered_requirements": uncovered_reqs,
    }

    if args.write:
        COVERAGE.write_text(json.dumps(coverage, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
        lines = [
            "# 用例库索引（PROC-002）",
            "",
            "> 本文件由 `scripts/case_lint.py --write` 生成，请勿手工编辑。",
            "",
            f"- 用例簇：{len(files)}",
            f"- 场景：{scenario_total}",
            f"- 需求覆盖：{len(covered_reqs)}/{total_reqs}（未覆盖 {len(uncovered_reqs)}）",
            f"- 自动化分层：{dict(automation)}",
            f"- 场景类型：{dict(kind_total)}",
            f"- 状态：{dict(status_total)}",
            "",
            "## 用例簇",
            "",
            "| 簇 | 标题 | 域 | 页面 | 层级 | 场景数 | 需求 |",
            "| --- | --- | --- | --- | --- | --- | --- |",
        ]
        for path in files:
            try:
                doc = yaml.safe_load(path.read_text(encoding="utf-8"))
            except Exception:  # noqa: BLE001
                continue
            if not isinstance(doc, dict):
                continue
            lines.append(
                "| {c} | {t} | {d} | {p} | {tier} | {n} | {r} |".format(
                    c=doc.get("cluster"), t=doc.get("title"), d=doc.get("domain"),
                    p=doc.get("page"), tier=doc.get("tier"),
                    n=len(doc.get("scenarios") or []),
                    r=", ".join(doc.get("requirement_ids") or []),
                )
            )
        lines += ["", "## 页面覆盖", "", "| 页面 | 场景 | 状态探针 | 主流程 | 异常 |", "| --- | --- | --- | --- | --- |"]
        for p, m in page_matrix.items():
            lines.append(f"| {p} | {m['scenarios']} | {m['state_probe']} | {m['happy']} | {m['error']} |")
        if uncovered_reqs:
            lines += ["", "## 未覆盖需求", ""]
            lines += [f"- {r}" for r in uncovered_reqs]
        INDEX.write_text("\n".join(lines) + "\n", encoding="utf-8")

    # ---- report ----
    print(f"case clusters : {len(files)}")
    print(f"scenarios     : {scenario_total}")
    print(f"requirements  : {len(covered_reqs)}/{total_reqs} covered, {len(uncovered_reqs)} uncovered")
    print(f"by automation : {dict(automation)}")
    print(f"by kind       : {dict(kind_total)}")
    print(f"by status     : {dict(status_total)}")

    for w in warnings:
        print(f"WARN  {w}")
    for e in errors:
        print(f"ERROR {e}")

    if errors:
        print(f"\nFAIL: {len(errors)} error(s), {len(warnings)} warning(s)")
        return 1

    if args.strict:
        problems = []
        if uncovered_reqs:
            problems.append(f"{len(uncovered_reqs)} requirement(s) without any scenario")
        missing_kinds = KIND_TARGETS - set(kind_total)
        if missing_kinds:
            problems.append(f"missing scenario kinds: {sorted(missing_kinds)}")
        if problems:
            print("\nSTRICT FAIL: " + "; ".join(problems))
            return 2

    print(f"\nPASS: 0 error(s), {len(warnings)} warning(s)")
    return 0


if __name__ == "__main__":
    sys.exit(main())