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

# docs/03 §12.2 的九个通用页面状态。任何有界面的页都必须全部可触发；
# 缺一个就意味着「某个真实状态没有设计、也没有人验收」，属于 error 而非 warning。
PAGE_STATES = {
    "Initial Loading": ("initial loading", "初始加载", "加载中", "加载态"),
    "Refreshing": ("refreshing", "刷新中", "后台刷新", "重连刷新"),
    "Empty": ("empty", "空", "零"),
    "Error-Retry": ("error-retry", "错误", "失败", "重试"),
    "Permission Denied": ("permission denied", "无权限", "权限不足", "无授权", "只读（查看内置）"),
    "Conflict": ("conflict", "冲突", "并发", "同名"),
    "Daemon Disconnected": ("daemon disconnected", "守护", "断连", "断线"),
    "Partial Data": ("partial data", "部分数据", "部分失败", "部分加载", "定义损坏", "证据缺失"),
    "Disabled": ("disabled", "禁用", "不可用", "未启用", "停用"),
}

COMMANDS_DOC = ROOT / "contracts" / "commands.yaml"
EVENTS_DOC = ROOT / "contracts" / "events.yaml"

# 系统/运维级命令：由 CLI、Daemon 或运维脚本调用，不挂任何页面按钮。
# 必须显式豁免，否则「未被任何页映射」就无法与「漏映射」区分。
NO_PAGE_COMMANDS = {
    "agentClient.get", "agentClient.list",
    "db.backup", "db.getStatus", "db.migrate", "db.restore",
    "diagnostics.export", "executionLog.append",
    "handoff.accept", "handoff.consume",
    "system.getVersion", "system.shutdown",
    "task.skip",
}
NO_PAGE_EVENTS = {
    "agent_client.changed", "agent_client.discovered",
    "approval.state.changed", "permission.requested", "permission.resolved",
}


def load_contract_methods() -> set[str]:
    if not COMMANDS_DOC.exists():
        return set()
    doc = yaml.safe_load(COMMANDS_DOC.read_text(encoding="utf-8")) or {}
    return {c["method"] for c in doc.get("commands") or [] if c.get("method")}


def load_contract_events() -> set[str]:
    if not EVENTS_DOC.exists():
        return set()
    doc = yaml.safe_load(EVENTS_DOC.read_text(encoding="utf-8")) or {}
    return {e["event_type"] for e in doc.get("events") or [] if e.get("event_type")}


def load_page_command_map() -> dict[str, tuple[set[str], set[str]]]:
    """Parse the per-page command/event mapping tables from docs/03.

    §12.3 holds P00–P23; §20 holds P24–P29. Both are ``| PNn ... | `cmds` | `events` |``.
    """
    if not PAGES_DOC.exists():
        return {}
    text = PAGES_DOC.read_text(encoding="utf-8")
    mapping: dict[str, tuple[set[str], set[str]]] = {}
    for page, cmd_cell, ev_cell in re.findall(r"^\|\s*(P[0-9]{2})[^|]*\|([^|]+)\|([^|]+)\|\s*$", text, re.M):
        cmds, evs = mapping.setdefault(page, (set(), set()))
        cmds.update(re.findall(r"`([^`]+)`", cmd_cell))
        evs.update(re.findall(r"`([^`]+)`", ev_cell))
    return mapping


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
    contract_cmds = load_contract_methods()
    contract_events = load_contract_events()
    page_map = load_page_command_map()

    # The mapping tables are the contract between spec and case library; if they
    # reference something the contract does not define, that is a spec bug.
    for p, (cmds, evs) in sorted(page_map.items()):
        for c in sorted(cmds - contract_cmds):
            errors.append(f"docs/03: page {p} mapping references undefined command {c}")
        for e in sorted(evs - contract_events):
            errors.append(f"docs/03: page {p} mapping references undefined event {e}")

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

        # prototype_ref must resolve to a file that actually ships (fragment ignored).
        # Guards against pointing at renamed/moved prototypes, which no other guard catches.
        pref = doc.get("prototype_ref")
        if pref:
            target = str(pref).split("#", 1)[0].strip()
            if target and not (ROOT / target).is_file():
                errors.append(f"{rel}: prototype_ref target does not exist: {target}")

        declared_cmds = doc.get("commands") or []
        declared_evs = doc.get("events") or []
        has_page = bool(page) and page != "none"
        allowed_cmds, allowed_evs = page_map.get(page, (set(), set())) if has_page else (set(), set())
        for c in declared_cmds:
            if c not in contract_cmds:
                errors.append(f"{rel}: command {c} not defined in contracts/commands.yaml")
            elif c in NO_PAGE_COMMANDS:
                # System-level command: it has no page button by design, so the
                # cluster may claim it from any page (it asserts scheduling
                # behaviour, not a click). Requiring a mapping row here would
                # force a fake button onto the spec.
                continue
            elif has_page and page_map and c not in allowed_cmds:
                errors.append(f"{rel}: command {c} is not in the {page} mapping row of docs/03")
        for e in declared_evs:
            if e not in contract_events:
                errors.append(f"{rel}: event {e} not defined in contracts/events.yaml")
            elif has_page and page_map and e not in allowed_evs:
                errors.append(f"{rel}: event {e} is not in the {page} mapping row of docs/03")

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

    # ---- page nine-state coverage (docs/03 §12.2) ----
    # Nine generic page states are spec-mandated for every page that has a UI.
    # A page whose state scenarios never mention one of them has neither design
    # nor acceptance for that state, so this is an error, not a warning.
    page_state_text: dict[str, list[str]] = defaultdict(list)
    claimed_cmds: set[str] = set()
    claimed_evs: set[str] = set()
    for path in files:
        try:
            doc = yaml.safe_load(path.read_text(encoding="utf-8"))
        except Exception:  # noqa: BLE001
            continue
        if not isinstance(doc, dict):
            continue
        claimed_cmds.update(doc.get("commands") or [])
        claimed_evs.update(doc.get("events") or [])
        page = doc.get("page")
        if not page or page == "none":
            continue
        for s in doc.get("scenarios") or []:
            if not isinstance(s, dict) or s.get("kind") != "state":
                continue
            pre = s.get("preconditions") or []
            pre = " ".join(str(x) for x in pre) if isinstance(pre, list) else str(pre)
            blob = " ".join(
                [str(s.get("title", "")), pre]
                + [str(a) for a in s.get("assertions") or []]
                + [str(st.get("expect", "")) for st in s.get("steps") or [] if isinstance(st, dict)]
            )
            page_state_text[page].append(blob.lower())

    state_gaps: dict[str, list[str]] = {}
    for p in pages or []:
        blob = " ".join(page_state_text.get(p, []))
        if not blob:
            state_gaps[p] = sorted(PAGE_STATES)
            continue
        missing = [name for name, words in PAGE_STATES.items() if not any(w in blob for w in words)]
        if missing:
            state_gaps[p] = missing
    for p, missing in sorted(state_gaps.items()):
        if len(missing) == len(PAGE_STATES) and not page_state_text.get(p):
            errors.append(f"page {p}: no state scenario at all (docs/03 §12.2 requires nine states)")
        else:
            errors.append(f"page {p}: state scenarios cover {len(PAGE_STATES) - len(missing)}/9, missing {missing}")

    # ---- every mapped command/event must be owned by at least one cluster ----
    for p, (cmds, evs) in sorted(page_map.items()):
        for c in sorted(cmds):
            if c not in claimed_cmds:
                errors.append(f"page {p}: command {c} is mapped in docs/03 but claimed by no cluster")
        for e in sorted(evs):
            if e not in claimed_evs:
                errors.append(f"page {p}: event {e} is mapped in docs/03 but claimed by no cluster")

    # ---- contract entries with no page must be explicitly exempted ----
    mapped_cmds = {c for cmds, _ in page_map.values() for c in cmds}
    mapped_evs = {e for _, evs in page_map.values() for e in evs}
    for c in sorted(contract_cmds - mapped_cmds - NO_PAGE_COMMANDS):
        warnings.append(f"command {c} is neither page-mapped nor in NO_PAGE_COMMANDS")
    for e in sorted(contract_events - mapped_evs - NO_PAGE_EVENTS):
        warnings.append(f"event {e} is neither page-mapped nor in NO_PAGE_EVENTS")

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
        # A cluster may name a requirement that is not (yet) in traceability.csv; that is
        # already reported as an error above. Skip the drift comparison here instead of
        # raising KeyError and turning the whole gate into a traceback (round-2 review R2).
        row = reqs.get(rid)
        if row is None:
            continue
        mapped = {x.strip() for x in str(row.get("test_ids", "")).replace(",", ";").split(";") if x.strip()}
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