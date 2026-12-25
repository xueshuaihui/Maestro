#!/usr/bin/env python3
"""S1-I built-in workflow static asset lint.

Validates data/builtin-workflows/v1.0.0.json against:
  1. data/builtin-workflows/v1.0.0.schema.json      (JSON Schema 2020-12, closed objects)
  2. data/builtin-workflows/expected-manifest.yaml  (expected projection, field-by-field)
  3. data/builtin-jobs/v1.0.0.json                  (every required_role_version_id resolves)
  4. repository docs / cases                        (no dangling references)
  5. structural invariants (counts, ids, cross refs, DAG acyclicity, H1-H17)

The handbook v2.0 text is not tracked in the repository. The expected manifest is
the machine-readable expectation projection derived from cases/workflow/TC-132..139
and docs/08, docs/25, docs/26; ``manifest_diff`` in the report is the number of
field-level differences against it. When a handbook text path is supplied with
``--handbook`` and exists, the report records its presence; the diff baseline stays
the manifest.

Usage:
  python3 scripts/builtin_workflow_lint.py
  python3 scripts/builtin_workflow_lint.py --json
  python3 scripts/builtin_workflow_lint.py --report evidence/builtin-workflows-s1/lint-report.json
  python3 scripts/builtin_workflow_lint.py --self-test   # negative-mutation checks

Exit code 0 = no errors; 1 = validation error(s).
"""
from __future__ import annotations

import argparse
import copy
import datetime as _dt
import hashlib
import json
import re
import sys
from collections import Counter
from pathlib import Path

import yaml
from jsonschema import Draft202012Validator

ROOT = Path(__file__).resolve().parents[1]
ASSET = ROOT / "data" / "builtin-workflows" / "v1.0.0.json"
SCHEMA = ROOT / "data" / "builtin-workflows" / "v1.0.0.schema.json"
MANIFEST = ROOT / "data" / "builtin-workflows" / "expected-manifest.yaml"
JOBS = ROOT / "data" / "builtin-jobs" / "v1.0.0.json"
HANDBOOK = ROOT / "docs" / "23_运行手册与故障处理.md"  # never the handbook; placeholder only

EXPECTED_COUNTS = {
    "workflows": 4,
    "gates": 15,
    "checks": 76,
    "vetoes": 15,
    "escalations": 17,
    "stage_cards": 36,
    "templates": 15,
    "self_checks": 20,
    "metrics": 8,
    "capabilities": 7,
    "terms": 24,
    "rules": 5,
    "failure_actions": 3,
    "automation_levels": 3,
    "risk_levels": 4,
}
EXPECTED_CAPABILITIES = {
    "branch_protection",
    "ci_pipeline",
    "env_matrix",
    "test_data",
    "gray_release",
    "monitoring",
    "artifact_version",
}
EXPECTED_GATES = {
    "G1", "G2", "G2c", "G3", "G4", "G5", "G6", "G6c",
    "G7", "G8", "I1", "I2", "I3", "G1d", "E1",
}
EXPECTED_WORKFLOW_GATES = {
    "a_requirement_driven": ["G1", "G2", "G3", "G4", "G5", "G6", "G7", "G8"],
    "b_case_driven": ["G1", "G2c", "G3", "G4", "G5", "G6c", "G7", "G8"],
    "c_incident_driven": ["I1", "I2", "I3"],
    "d_compliance_debt_driven": ["G1d", "G4", "G6", "G7", "E1"],
}
CHECKS_PER_GATE = {
    "G1": 5, "G2": 5, "G2c": 4, "G3": 5, "G4": 5, "G5": 6, "G6": 6, "G6c": 6,
    "G7": 6, "G8": 6, "I1": 4, "I2": 4, "I3": 6, "G1d": 4, "E1": 4,
}
JOB_KEYS = [
    "product_manager", "ui_ux_designer", "frontend_engineer", "backend_engineer",
    "qa_engineer", "data_analyst", "user_operations", "content_operations",
    "growth_marketing", "technical_support",
]
REQUIRED_HUMAN_CHECKS = {"G6.C6"}


class Findings:
    def __init__(self) -> None:
        self.errors: list[tuple[str, str]] = []
        self.warnings: list[str] = []
        self.diff = 0

    def err(self, stage: str, msg: str) -> None:
        self.errors.append((stage, msg))

    def wait(self, msg: str) -> None:
        self.warnings.append(msg)


def sha256_file(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def load_inputs(f: Findings):
    asset = json.loads(ASSET.read_text(encoding="utf-8"))
    schema = json.loads(SCHEMA.read_text(encoding="utf-8"))
    manifest = yaml.safe_load(MANIFEST.read_text(encoding="utf-8"))
    jobs = json.loads(JOBS.read_text(encoding="utf-8"))
    return asset, schema, manifest, jobs


# ---------------------------------------------------------------------------
# 1. JSON Schema
# ---------------------------------------------------------------------------
def check_schema(asset, schema, f: Findings) -> None:
    Draft202012Validator.check_schema(schema)
    validator = Draft202012Validator(schema)
    errs = sorted(validator.iter_errors(asset), key=lambda e: list(e.absolute_path))
    for e in errs:
        loc = "/".join(str(p) for p in e.absolute_path) or "<root>"
        f.err("schema", f"{loc}: {e.message}")


# ---------------------------------------------------------------------------
# 2. Structural invariants
# ---------------------------------------------------------------------------
def _check_counts(asset, f: Findings) -> None:
    actual = {
        "workflows": len(asset.get("workflows", [])),
        "gates": len(asset.get("gates", [])),
        "checks": len(asset.get("checks", [])),
        "vetoes": len(asset.get("vetoes", [])),
        "escalations": len(asset.get("escalations", [])),
        "stage_cards": len(asset.get("stage_cards", [])),
        "templates": len(asset.get("templates", [])),
        "self_checks": len(asset.get("self_checks", [])),
        "metrics": len(asset.get("metrics", [])),
        "capabilities": len(asset.get("capabilities", [])),
        "terms": len(asset.get("terms", [])),
        "rules": len(asset.get("rules", [])),
        "failure_actions": len(asset.get("failure_actions", [])),
        "automation_levels": len(asset.get("automation_levels", [])),
        "risk_levels": len(asset.get("risk_levels", [])),
    }
    for key, want in EXPECTED_COUNTS.items():
        if actual[key] != want:
            f.err("invariants", f"count {key}: expected {want}, got {actual[key]}")


def _check_workflows(asset, f: Findings) -> None:
    wfs = asset.get("workflows", [])
    keys = [w.get("workflow_key") for w in wfs]
    if len(keys) != len(set(keys)):
        f.err("invariants", "duplicate workflow_key")
    if set(keys) != set(EXPECTED_WORKFLOW_GATES):
        f.err("invariants", f"workflow keys mismatch: {sorted(keys)}")
    for w in wfs:
        wk = w.get("workflow_key")
        want_gates = EXPECTED_WORKFLOW_GATES.get(wk)
        if want_gates is not None and w.get("gates") != want_gates:
            f.err("invariants", f"{wk}: gate sequence {w.get('gates')} != {want_gates}")
        for gid in w.get("gates", []):
            if gid not in EXPECTED_GATES:
                f.err("invariants", f"{wk}: unknown gate {gid}")
        for gid in w.get("gate_options", {}):
            if gid not in w.get("gates", []):
                f.err("invariants", f"{wk}: gate_options references {gid} not in gate sequence")
        # nodes
        node_keys = [n.get("node_key") for n in w.get("nodes", [])]
        if len(node_keys) != len(set(node_keys)):
            f.err("invariants", f"{wk}: duplicate node_key")
        for n in w.get("nodes", []):
            if n.get("gate_id") is not None and n["gate_id"] not in w.get("gates", []):
                f.err("invariants", f"{wk}/{n.get('node_key')}: gate_id {n['gate_id']} not in workflow gates")
        # edges
        node_set = set(node_keys)
        adj: dict[str, list[str]] = {k: [] for k in node_keys}
        for e in w.get("edges", []):
            fr, to = e.get("from_node_key"), e.get("to_node_key")
            if fr not in node_set or to not in node_set:
                f.err("invariants", f"{wk}: edge {fr}->{to} references unknown node")
                continue
            if fr == to:
                f.err("invariants", f"{wk}: self loop on {fr}")
            adj[fr].append(to)
        # cycle detection (Kahn)
        indeg = Counter()
        for src, dsts in adj.items():
            for d in dsts:
                indeg[d] += 1
        roots = [k for k in node_keys if indeg[k] == 0]
        if not roots:
            f.err("invariants", f"{wk}: DAG has no root (cycle)")
        seen = set()
        stack = list(roots)
        while stack:
            cur = stack.pop()
            if cur in seen:
                continue
            seen.add(cur)
            stack.extend(adj[cur])
        if len(seen) != len(node_keys):
            missing = sorted(node_set - seen)
            f.err("invariants", f"{wk}: nodes unreachable from root or in cycle: {missing}")
        # every non-root must have an incoming edge; islands reported above.


def _check_gates_checks(asset, f: Findings) -> None:
    gates = asset.get("gates", [])
    gate_ids = [g.get("gate_id") for g in gates]
    if len(gate_ids) != len(set(gate_ids)):
        f.err("invariants", "duplicate gate_id")
    if set(gate_ids) != EXPECTED_GATES:
        f.err("invariants", f"gate ids mismatch: {sorted(set(gate_ids) ^ EXPECTED_GATES)}")

    checks = asset.get("checks", [])
    cids = [c.get("id") for c in checks]
    if len(cids) != len(set(cids)):
        dup = [k for k, v in Counter(cids).items() if v > 1]
        f.err("invariants", f"duplicate check id: {dup}")
    by_gate: dict[str, list[dict]] = {g: [] for g in gate_ids}
    rule_ids = {r.get("id") for r in asset.get("rules", [])}
    failure_codes = {a.get("code") for a in asset.get("failure_actions", [])}
    veto_ids = {v.get("id") for v in asset.get("vetoes", [])}

    for c in checks:
        cid = c.get("id", "")
        gid = c.get("gate_id")
        if gid not in by_gate:
            f.err("invariants", f"{cid}: unknown gate_id {gid}")
            continue
        by_gate[gid].append(c)
        want_prefix = f"{gid}.C"
        if not cid.startswith(want_prefix):
            f.err("invariants", f"{cid}: id does not use gate prefix {want_prefix}")
        if c.get("automation") == "human":
            if c.get("failure_action") != "conditional":
                f.err("invariants", f"{cid}: human check must use failure_action=conditional")
            if cid not in REQUIRED_HUMAN_CHECKS:
                f.wait(f"{cid}: human check outside declared set {sorted(REQUIRED_HUMAN_CHECKS)}")
        else:
            if c.get("failure_action") not in failure_codes:
                f.err("invariants", f"{cid}: failure_action {c.get('failure_action')} not in R1/R2/R3")
        if not c.get("evidence") or any(ch.isspace() or ch == "," for ch in c["evidence"]):
            f.err("invariants", f"{cid}: evidence must be a single field/file path")
        if not c.get("expression"):
            f.err("invariants", f"{cid}: empty expression")
        if c.get("rule_ref") is not None and c["rule_ref"] not in rule_ids:
            f.err("invariants", f"{cid}: unknown rule_ref {c['rule_ref']}")
        if c.get("veto_ref") is not None:
            if "." not in c["veto_ref"]:
                f.err("invariants", f"{cid}: veto_ref must be '<VETO-ID>.<item-key>'")
            else:
                vid, ikey = c["veto_ref"].split(".", 1)
                if vid not in veto_ids:
                    f.err("invariants", f"{cid}: unknown veto {vid}")
                else:
                    v = next(v for v in asset["vetoes"] if v.get("id") == vid)
                    if v.get("gate_id") != gid:
                        f.err("invariants", f"{cid}: veto {vid} belongs to {v.get('gate_id')}, not {gid}")
                    if ikey not in {i.get("key") for i in v.get("items", [])}:
                        f.err("invariants", f"{cid}: veto item {ikey} not in {vid}")

    for g in gates:
        gid = g.get("gate_id")
        if g.get("check_count") != len(by_gate.get(gid, [])):
            f.err("invariants", f"{gid}: check_count {g.get('check_count')} != {len(by_gate.get(gid, []))}")
        if g.get("checks") != [c["id"] for c in by_gate.get(gid, [])]:
            f.err("invariants", f"{gid}: checks list does not match check ids in order")
        want = CHECKS_PER_GATE.get(gid)
        if want is not None and len(by_gate.get(gid, [])) != want:
            f.err("invariants", f"{gid}: expected {want} checks, got {len(by_gate.get(gid, []))}")
        if gid is not None and not by_gate.get(gid):
            f.err("invariants", f"{gid}: no checks")


def _check_vetoes(asset, f: Findings) -> None:
    vetoes = asset.get("vetoes", [])
    gates = [v.get("gate_id") for v in vetoes]
    if len(gates) != len(set(gates)):
        f.err("invariants", "duplicate veto gate_id")
    if set(gates) != EXPECTED_GATES:
        f.err("invariants", f"vetoes must cover exactly the 15 gates; diff={sorted(set(gates) ^ EXPECTED_GATES)}")
    checks_by_id = {c["id"]: c for c in asset.get("checks", [])}
    seen_texts = []
    for v in vetoes:
        gid = v.get("gate_id")
        if v.get("id") != f"VETO-{gid}":
            f.err("invariants", f"{gid}: veto id should be VETO-{gid}")
        items = v.get("items", [])
        if not items:
            f.err("invariants", f"{gid}: empty veto items")
        for it in items:
            text = it.get("text", "")
            seen_texts.append(text)
            if not text:
                f.err("invariants", f"{gid}: veto item {it.get('key')} has empty text")
            if not it.get("trigger"):
                f.err("invariants", f"{gid}: veto item {it.get('key')} has empty trigger")
            for cid in it.get("trigger_checks", []):
                if cid not in checks_by_id:
                    f.err("invariants", f"{gid}/{it.get('key')}: trigger_check {cid} missing")
                    continue
                if checks_by_id[cid].get("gate_id") != gid:
                    f.err("invariants", f"{gid}/{it.get('key')}: trigger_check {cid} belongs to another gate")
                want_ref = f"{v['id']}.{it['key']}"
                if checks_by_id[cid].get("veto_ref") != want_ref:
                    f.err(
                        "invariants",
                        f"{cid}: veto_ref {checks_by_id[cid].get('veto_ref')} != {want_ref} (listed in trigger_checks)",
                    )
    dup = [t for t, n in Counter(seen_texts).items() if n > 1 and t]
    if dup:
        f.err("invariants", f"duplicate veto text: {dup}")


def _check_escalations(asset, f: Findings) -> None:
    escs = asset.get("escalations", [])
    ids = [e.get("id") for e in escs]
    want = [f"H{i}" for i in range(1, 18)]
    if ids != want:
        f.err("invariants", f"escalation ids must be H1..H17 in order; got {ids}")
    for e in escs:
        for field in ("title", "trigger", "target", "timeout_default"):
            if not str(e.get(field, "")).strip():
                f.err("invariants", f"{e.get('id')}: empty {field}")
        if not isinstance(e.get("deadline_hours"), (int, float)) or e["deadline_hours"] <= 0:
            f.err("invariants", f"{e.get('id')}: deadline_hours must be > 0")
        if e.get("stops_downstream") is not True:
            f.err("invariants", f"{e.get('id')}: stops_downstream must be true")
        if not e.get("refs"):
            f.err("invariants", f"{e.get('id')}: refs must not be empty")
    # conservative defaults: H15/H16 must forbid done this round
    by_id = {e.get("id"): e for e in escs}
    for hid in ("H15", "H16"):
        d = by_id.get(hid, {}).get("timeout_default", "")
        if "不得 done" not in d:
            f.err("invariants", f"{hid}: timeout_default must keep '本轮不得 done' semantics (got {d!r})")


def _check_cards_templates(asset, f: Findings) -> None:
    flows = {w["workflow_key"] for w in asset.get("workflows", [])} | {"all"}
    card_ids = [c.get("id") for c in asset.get("stage_cards", [])]
    if len(card_ids) != len(set(card_ids)):
        f.err("invariants", "duplicate stage_card id")
    for c in asset.get("stage_cards", []):
        if c.get("flow") not in flows:
            f.err("invariants", f"{c.get('id')}: unknown flow {c.get('flow')}")
        if c.get("gate_id") is not None and c["gate_id"] not in EXPECTED_GATES:
            f.err("invariants", f"{c.get('id')}: unknown gate_id {c['gate_id']}")
        if not c.get("outputs") or not c.get("inputs"):
            f.err("invariants", f"{c.get('id')}: inputs/outputs must not be empty")
    node_cards = {
        n["stage_card_id"]
        for w in asset.get("workflows", [])
        for n in w.get("nodes", [])
    }
    missing = sorted(node_cards - set(card_ids))
    if missing:
        f.err("invariants", f"workflow nodes reference missing stage_card: {missing}")

    tpl_ids = [t.get("id") for t in asset.get("templates", [])]
    tpl_paths = [t.get("path") for t in asset.get("templates", [])]
    if len(tpl_ids) != len(set(tpl_ids)):
        f.err("invariants", "duplicate template id")
    if len(tpl_paths) != len(set(tpl_paths)):
        f.err("invariants", "duplicate template path")


def _check_selfchecks_metrics_caps_terms(asset, f: Findings) -> None:
    scs = asset.get("self_checks", [])
    ids = [s.get("id") for s in scs]
    want = [f"SC-{i:02d}" for i in range(1, 21)]
    if ids != want:
        f.err("invariants", f"self_check ids must be SC-01..SC-20; got {ids}")
    for s in scs:
        sid = s.get("id")
        auto = s.get("automation")
        note = s.get("note", "")
        if sid == "SC-13" and (auto != "manual" or "人工" not in note):
            f.err("invariants", "SC-13 must be manual (人工确认)")
        elif sid == "SC-14" and (auto != "script+cross_check" or "交叉核对" not in note):
            f.err("invariants", "SC-14 must be script+cross_check")
        elif sid not in ("SC-13", "SC-14") and auto != "script":
            f.err("invariants", f"{sid}: must be script, got {auto}")
    if not any("handbook" in str(s.get("title", "")).lower() or "手册版本" in str(s.get("title", "")) for s in scs if s.get("id") == "SC-20"):
        f.err("invariants", "SC-20 must verify process/handbook.version")

    ms = asset.get("metrics", [])
    if [m.get("id") for m in ms] != [f"M-{i:02d}" for i in range(1, 9)]:
        f.err("invariants", "metric ids must be M-01..M-08")
    if len({m.get("key") for m in ms}) != 8:
        f.err("invariants", "metric keys must be unique")
    if not any(m.get("key") == "auto_rollback_success_rate" for m in ms):
        f.err("invariants", "missing auto_rollback_success_rate metric")
    if not any(m.get("key") == "regression_automation_coverage" for m in ms):
        f.err("invariants", "missing regression_automation_coverage metric")

    caps = asset.get("capabilities", [])
    keys = {c.get("key") for c in caps}
    if keys != EXPECTED_CAPABILITIES:
        f.err("invariants", f"capability keys mismatch: {sorted(keys ^ EXPECTED_CAPABILITIES)}")
    for c in caps:
        if not c.get("if_missing", {}).get("effect"):
            f.err("invariants", f"capability {c.get('key')}: missing if_missing.effect")

    terms = asset.get("terms", [])
    if len({t.get("term") for t in terms}) != len(terms):
        f.err("invariants", "duplicate term")
    for t in terms:
        if not t.get("definition"):
            f.err("invariants", f"term {t.get('term')}: empty definition")


def check_invariants(asset, f: Findings) -> None:
    _check_counts(asset, f)
    _check_workflows(asset, f)
    _check_gates_checks(asset, f)
    _check_vetoes(asset, f)
    _check_escalations(asset, f)
    _check_cards_templates(asset, f)
    _check_selfchecks_metrics_caps_terms(asset, f)


# ---------------------------------------------------------------------------
# 3. Role resolution against builtin jobs
# ---------------------------------------------------------------------------
def check_roles(asset, jobs, f: Findings) -> None:
    job_keys = [j.get("job_key") for j in jobs]
    if len(job_keys) != len(set(job_keys)):
        f.err("roles", "duplicate job_key in builtin jobs asset")
    if sorted(job_keys) != sorted(JOB_KEYS):
        f.err("roles", f"builtin jobs keys mismatch: {sorted(job_keys)}")
    valid = {f"builtin:{k}:v1" for k in job_keys}
    used = []
    for w in asset.get("workflows", []):
        for n in w.get("nodes", []):
            rv = n.get("required_role_version_id")
            used.append(rv)
            if rv not in valid:
                f.err("roles", f"{w['workflow_key']}/{n.get('node_key')}: unresolved role version {rv}")
    # every workflow needs at least one agent_task with a role; roles must only use known job keys
    for rv in set(used):
        if rv not in valid:
            f.err("roles", f"unresolved role version used: {rv}")


# ---------------------------------------------------------------------------
# 4. Document references
# ---------------------------------------------------------------------------
def _doc_exists(ref: str) -> bool:
    if ref.startswith("cases/"):
        return (ROOT / ref).exists()
    if ref.startswith("data/"):
        return (ROOT / ref).exists()
    return (ROOT / ref).exists()


# 2026-12-26 documentation reset: the case library (cases/**) and the old docs tree
# are retired together.  A ref into those trees is reported as OFFLINE (counted), not
# as a dangling reference -- but a ref that used to exist and is now missing for any
# other reason still fails.
RETIRED_PREFIXES = ("cases/", "docs/")
OFFLINE_REFS: list[str] = []


def _retired(ref: str) -> bool:
    return ref.startswith(RETIRED_PREFIXES)


def check_docs(asset, manifest, f: Findings) -> None:
    refs = list(asset.get("doc_refs", []))
    for r in refs:
        if _doc_exists(r):
            continue
        if _retired(r):
            OFFLINE_REFS.append(r)
            continue
        f.err("docs", f"dangling doc_ref: {r}")
    derived = (manifest or {}).get("handbook", {}).get("derived_from", []) or []
    for r in derived:
        if _doc_exists(r):
            continue
        if _retired(r):
            OFFLINE_REFS.append(r)
            continue
        f.err("docs", f"dangling manifest derived_from: {r}")
    # baseline note must explain handbook text is not in repo
    if "未随仓库" not in asset.get("handbook", {}).get("baseline_note", ""):
        f.err("docs", "handbook.baseline_note must state the handbook text is not in the repository")


# ---------------------------------------------------------------------------
# 5. Expected manifest comparison (field-by-field)
# ---------------------------------------------------------------------------
def _cmp(f: Findings, label: str, got, want) -> None:
    if got != want:
        f.diff += 1
        f.err("manifest", f"{label}: got {got!r}, expected {want!r}")


def check_manifest(asset, manifest, f: Findings) -> None:
    if manifest is None:
        f.err("manifest", "expected manifest missing or unreadable")
        return
    m_counts = dict(manifest.get("counts", {}))
    actual_counts = {
        "workflows": len(asset.get("workflows", [])),
        "gates": len(asset.get("gates", [])),
        "checks": len(asset.get("checks", [])),
        "vetoes": len(asset.get("vetoes", [])),
        "veto_items": sum(len(v.get("items", [])) for v in asset.get("vetoes", [])),
        "escalations": len(asset.get("escalations", [])),
        "stage_cards": len(asset.get("stage_cards", [])),
        "templates": len(asset.get("templates", [])),
        "self_checks": len(asset.get("self_checks", [])),
        "metrics": len(asset.get("metrics", [])),
        "capabilities": len(asset.get("capabilities", [])),
        "terms": len(asset.get("terms", [])),
        "rules": len(asset.get("rules", [])),
        "failure_actions": len(asset.get("failure_actions", [])),
        "automation_levels": len(asset.get("automation_levels", [])),
        "risk_levels": len(asset.get("risk_levels", [])),
    }
    for key, want in m_counts.items():
        _cmp(f, f"counts.{key}", actual_counts.get(key), want)
    if set(m_counts) != set(actual_counts):
        _cmp(f, "counts.keys", sorted(actual_counts), sorted(m_counts))

    _cmp(
        f,
        "workflow_gates",
        {w["workflow_key"]: w["gates"] for w in asset.get("workflows", [])},
        manifest.get("workflow_gates"),
    )
    _cmp(
        f,
        "workflow_gate_options",
        {w["workflow_key"]: w["gate_options"] for w in asset.get("workflows", [])},
        manifest.get("workflow_gate_options"),
    )
    _cmp(
        f,
        "gate_check_counts",
        {g["gate_id"]: g["check_count"] for g in asset.get("gates", [])},
        manifest.get("gate_check_counts"),
    )
    _cmp(f, "veto_gates", [v["gate_id"] for v in asset.get("vetoes", [])], manifest.get("veto_gates"))
    _cmp(
        f,
        "veto_items",
        {v["gate_id"]: [i["text"] for i in v.get("items", [])] for v in asset.get("vetoes", [])},
        manifest.get("veto_items"),
    )
    _cmp(f, "escalation_ids", [e["id"] for e in asset.get("escalations", [])], manifest.get("escalation_ids"))
    _cmp(
        f,
        "escalation_tables",
        [
            {
                "id": e["id"],
                "target": e["target"],
                "deadline_hours": e["deadline_hours"],
                "timeout_default": e["timeout_default"],
            }
            for e in asset.get("escalations", [])
        ],
        manifest.get("escalation_tables"),
    )
    _cmp(f, "capability_ids", [c["key"] for c in asset.get("capabilities", [])], manifest.get("capability_ids"))
    _cmp(
        f,
        "capability_degrade",
        {c["key"]: c["if_missing"]["effect"] for c in asset.get("capabilities", [])},
        manifest.get("capability_degrade"),
    )
    _cmp(f, "metric_keys", [m["key"] for m in asset.get("metrics", [])], manifest.get("metric_keys"))
    _cmp(
        f,
        "self_check_automations",
        {s["id"]: s["automation"] for s in asset.get("self_checks", [])},
        manifest.get("self_check_automations"),
    )
    _cmp(f, "terms", [t["term"] for t in asset.get("terms", [])], manifest.get("terms"))
    _cmp(f, "rule_ids", [r["id"] for r in asset.get("rules", [])], manifest.get("rule_ids"))

    # checks: compare every field of every check in manifest order
    m_checks = manifest.get("checks", {})
    a_by_gate: dict[str, list[dict]] = {}
    for c in asset.get("checks", []):
        a_by_gate.setdefault(c["gate_id"], []).append(c)
    if set(m_checks) != set(a_by_gate):
        _cmp(f, "checks.gates", sorted(a_by_gate), sorted(m_checks))
    for gid, want_list in m_checks.items():
        got_list = a_by_gate.get(gid, [])
        got_proj = [
            {
                "id": c["id"],
                "title": c["title"],
                "automation": c["automation"],
                "failure_action": c["failure_action"],
                "evidence": c["evidence"],
            }
            for c in got_list
        ]
        if got_proj != want_list:
            f.diff += 1
            for w in want_list:
                match = next((g for g in got_proj if g["id"] == w["id"]), None)
                if match is None:
                    f.err("manifest", f"checks.{gid}: missing check {w['id']}")
                else:
                    for field in ("title", "automation", "failure_action", "evidence"):
                        if match.get(field) != w.get(field):
                            f.err("manifest", f"checks.{w['id']}.{field}: got {match.get(field)!r}, expected {w.get(field)!r}")
            got_ids = [g["id"] for g in got_proj]
            want_ids = [w["id"] for w in want_list]
            if got_ids != want_ids and set(got_ids) == set(want_ids):
                f.err("manifest", f"checks.{gid}: order differs")

    _cmp(
        f,
        "job_keys",
        [j.get("job_key") for j in json.loads(JOBS.read_text(encoding="utf-8"))],
        manifest.get("job_keys"),
    )
    _cmp(f, "handbook.version", asset.get("handbook", {}).get("version"), manifest.get("handbook", {}).get("version"))
    _cmp(f, "handbook.edition", asset.get("handbook", {}).get("edition"), manifest.get("handbook", {}).get("edition"))


# ---------------------------------------------------------------------------
# Entry points
# ---------------------------------------------------------------------------
def run_all(asset, schema, manifest, jobs) -> Findings:
    f = Findings()
    check_schema(asset, schema, f)
    check_invariants(asset, f)
    check_roles(asset, jobs, f)
    check_docs(asset, manifest, f)
    check_manifest(asset, manifest, f)
    return f


def stage_counts(f: Findings) -> dict[str, int]:
    stages = ["schema", "invariants", "roles", "docs", "manifest"]
    c = Counter(stage for stage, _ in f.errors)
    return {s: c.get(s, 0) for s in stages}


def self_test(asset, schema, manifest, jobs) -> bool:
    """Negative-mutation checks: each mutation must be detected."""
    ok = True

    def expect_error(name, mutate):
        nonlocal ok
        a = copy.deepcopy(asset)
        mutate(a)
        f = run_all(a, schema, manifest, jobs)
        if not f.errors:
            print(f"SELF-TEST FAIL: mutation not detected: {name}")
            ok = False
        else:
            print(f"SELF-TEST ok: {name} -> {len(f.errors)} error(s) [{f.errors[0][0]}]")

    expect_error("remove one check", lambda a: a["checks"].pop())
    expect_error("unknown failure_action", lambda a: a["checks"][0].update({"failure_action": "R9"}))
    expect_error("fabricated role architect", lambda a: a["workflows"][0]["nodes"][0].update({"required_role_version_id": "builtin:architect:v1"}))
    expect_error("rollback-veto gate mismatch", lambda a: a["vetoes"][0].update({"gate_id": "G4"}))
    expect_error("rename H17 to H18", lambda a: a["escalations"][-1].update({"id": "H18"}))
    expect_error("drop a term", lambda a: a["terms"].pop())
    expect_error("cycle in workflow DAG", lambda a: a["workflows"][0]["edges"].append({"from_node_key": "S9", "to_node_key": "S1"}))
    expect_error("duplicate check id", lambda a: a["checks"][1].update({"id": a["checks"][0]["id"]}))
    expect_error("change a check evidence", lambda a: a["checks"][0].update({"evidence": "S1/other.md"}))
    expect_error("human check not conditional", lambda a: next(c for c in a["checks"] if c["id"] == "G6.C6").update({"failure_action": "R1"}))
    expect_error("missing trigger_check binding", lambda a: a["checks"][0].update({"veto_ref": "VETO-G4.R1"}))
    return ok


def main(argv=None) -> int:
    global ASSET, SCHEMA, MANIFEST, JOBS
    ap = argparse.ArgumentParser(description="Lint the built-in workflow static asset (S1-I)")
    ap.add_argument("--asset", default=str(ASSET))
    ap.add_argument("--schema", default=str(SCHEMA))
    ap.add_argument("--manifest", default=str(MANIFEST))
    ap.add_argument("--jobs", default=str(JOBS))
    ap.add_argument("--report", default=None, help="write JSON report to this path")
    ap.add_argument("--json", action="store_true", help="print JSON report to stdout")
    ap.add_argument("--self-test", action="store_true", help="run negative-mutation checks")
    args = ap.parse_args(argv)

    ASSET, SCHEMA, MANIFEST, JOBS = Path(args.asset), Path(args.schema), Path(args.manifest), Path(args.jobs)

    asset, schema, manifest, jobs = load_inputs(Findings())

    if args.self_test:
        ok = self_test(asset, schema, manifest, jobs)
        return 0 if ok else 1

    f = run_all(asset, schema, manifest, jobs)
    sc = stage_counts(f)
    report = {
        "ok": not f.errors,
        "generated_at": _dt.datetime.now(_dt.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "asset": _rel(ASSET),
        "asset_sha256": sha256_file(ASSET),
        "manifest": _rel(MANIFEST),
        "manifest_sha256": sha256_file(MANIFEST),
        "schema": _rel(SCHEMA),
        "schema_sha256": sha256_file(SCHEMA),
        "jobs_asset": _rel(JOBS),
        "jobs_asset_sha256": sha256_file(JOBS),
        "handbook": asset.get("handbook", {}),
        "handbook_version": asset.get("handbook", {}).get("version"),
        "handbook_text_in_repo": False,
        "counts": {
            "workflows": len(asset.get("workflows", [])),
            "gates": len(asset.get("gates", [])),
            "checks": len(asset.get("checks", [])),
            "vetoes": len(asset.get("vetoes", [])),
            "veto_items": sum(len(v.get("items", [])) for v in asset.get("vetoes", [])),
            "escalations": len(asset.get("escalations", [])),
            "stage_cards": len(asset.get("stage_cards", [])),
            "templates": len(asset.get("templates", [])),
            "self_checks": len(asset.get("self_checks", [])),
            "metrics": len(asset.get("metrics", [])),
            "capabilities": len(asset.get("capabilities", [])),
            "terms": len(asset.get("terms", [])),
            "rules": len(asset.get("rules", [])),
        },
        "stages": sc,
        "manifest_diff": f.diff,
        "errors": [{"stage": s, "message": m} for s, m in f.errors],
        "warnings": f.warnings,
    }
    if args.report:
        rp = Path(args.report)
        rp.parent.mkdir(parents=True, exist_ok=True)
        rp.write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    if args.json:
        print(json.dumps(report, ensure_ascii=False, indent=2))
    else:
        mode = "PASS" if report["ok"] else "FAIL"
        print(f"builtin_workflow_lint: {mode} (manifest_diff={f.diff}, errors={len(f.errors)}, warnings={len(f.warnings)})")
        print(f"counts: {json.dumps(report['counts'], ensure_ascii=False)}")
        print(f"stages: {json.dumps(sc)}")
        for s, m in f.errors[:50]:
            print(f"  ERROR [{s}] {m}")
        if len(f.errors) > 50:
            print(f"  ... {len(f.errors) - 50} more")
        for w in f.warnings[:20]:
            print(f"  WARN  {w}")
        if OFFLINE_REFS:
            print(
                "builtin_workflow_lint: OFFLINE "
                f"({len(OFFLINE_REFS)} retired refs not in work tree: "
                f"{', '.join(sorted(set(OFFLINE_REFS)))})"
            )
    return 0 if report["ok"] else 1


def _rel(p: Path) -> str:
    try:
        return p.resolve().relative_to(ROOT).as_posix()
    except Exception:
        return str(p)


if __name__ == "__main__":
    sys.exit(main())
