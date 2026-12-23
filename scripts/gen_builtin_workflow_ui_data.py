#!/usr/bin/env python3
"""Generate the P11 gate/escalation workbench catalog from the built-in asset.

Source of truth: ``data/builtin-workflows/v1.0.0.json``.
Output: ``src/src/features/workflows/builtin-workflow-data.ts``.

The desktop web build cannot import a JSON file outside ``src/`` (tsc rootDir),
so the read-only handbook reference rendered by the P11 workbench ships as a
generated TypeScript module. ``tests/test_builtin_workflow_lint.py`` and the
frontend drift test (``workflow-library.test.tsx``) fail when this module and
the asset disagree; re-run this script after changing the asset.

Usage:
    python scripts/gen_builtin_workflow_ui_data.py [--check]

``--check`` exits 1 when the generated file is out of date without rewriting.
"""
from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / "data" / "builtin-workflows" / "v1.0.0.json"
TARGET = ROOT / "src" / "src" / "features" / "workflows" / "builtin-workflow-data.ts"

WORKFLOW_KEYS = (
    "workflow_key",
    "name",
    "short_name",
    "trigger",
    "description",
    "default_level",
    "gates",
    "gate_options",
    "nodes",
)
NODE_KEYS = (
    "node_key",
    "title",
    "node_type",
    "required_role_version_id",
    "stage",
    "gate_id",
    "stage_card_id",
)
GATE_KEYS = ("gate_id", "name", "flows", "stage", "check_count", "checks")
CHECK_KEYS = (
    "id",
    "gate_id",
    "title",
    "automation",
    "expression",
    "evidence",
    "failure_action",
    "rule_ref",
    "veto_ref",
    "rework_step",
)
VETO_ITEM_KEYS = ("key", "text", "trigger", "trigger_checks")
ESCALATION_KEYS = (
    "id",
    "title",
    "trigger",
    "target",
    "deadline_hours",
    "timeout_default",
    "stops_downstream",
    "refs",
)
CAPABILITY_KEYS = ("key", "name", "evidence", "if_missing")
METRIC_KEYS = ("id", "key", "name", "formula", "target", "source")
RULE_KEYS = ("id", "name", "definition", "expression")
FAILURE_ACTION_KEYS = ("code", "name", "description", "counts_attempt", "stops_downstream")


def _pick(obj: dict[str, Any], keys: tuple[str, ...]) -> dict[str, Any]:
    return {key: obj.get(key) for key in keys}


def project(asset: dict[str, Any]) -> dict[str, Any]:
    """Return the exact read-only catalog shape shipped to the frontend."""
    return {
        "bundle_version": asset.get("bundle_version"),
        "handbook": {
            "name": asset["handbook"].get("name"),
            "edition": asset["handbook"].get("edition"),
            "version": asset["handbook"].get("version"),
            "baseline_note": asset["handbook"].get("baseline_note"),
        },
        "workflows": [
            {
                **_pick(wf, WORKFLOW_KEYS[:-1]),
                "nodes": [_pick(node, NODE_KEYS) for node in wf.get("nodes", [])],
                "gate_options": wf.get("gate_options", {}),
            }
            for wf in asset.get("workflows", [])
        ],
        "gates": [_pick(gate, GATE_KEYS) for gate in asset.get("gates", [])],
        "checks": [_pick(check, CHECK_KEYS) for check in asset.get("checks", [])],
        "vetoes": [
            {
                **_pick(veto, ("gate_id", "id")),
                "items": [_pick(item, VETO_ITEM_KEYS) for item in veto.get("items", [])],
            }
            for veto in asset.get("vetoes", [])
        ],
        "escalations": [_pick(esc, ESCALATION_KEYS) for esc in asset.get("escalations", [])],
        "capabilities": [_pick(cap, CAPABILITY_KEYS) for cap in asset.get("capabilities", [])],
        "metrics": [_pick(metric, METRIC_KEYS) for metric in asset.get("metrics", [])],
        "rules": [_pick(rule, RULE_KEYS) for rule in asset.get("rules", [])],
        "failure_actions": [
            _pick(action, FAILURE_ACTION_KEYS) for action in asset.get("failure_actions", [])
        ],
    }


TS_HEADER = '''/**
 * GENERATED FILE — do not edit by hand.
 *
 * Produced by `scripts/gen_builtin_workflow_ui_data.py` from
 * `data/builtin-workflows/v1.0.0.json`. It is the read-only handbook reference
 * rendered by the P11 gate/escalation workbench (gates, checks, evidence paths,
 * human signature item, H1–H17 escalation sheets, capabilities and metrics).
 *
 * The frontend drift test fails when this catalog and the asset disagree; run
 * `python scripts/gen_builtin_workflow_ui_data.py` to regenerate.
 */

export interface BuiltinWorkflowCatalogNode {
  readonly node_key: string;
  readonly title: string;
  readonly node_type: string;
  readonly required_role_version_id: string;
  readonly stage: string;
  readonly gate_id: string | null;
  readonly stage_card_id: string | null;
}

export interface BuiltinWorkflowCatalogGateOptions {
  readonly optional?: boolean;
  readonly croppable?: boolean;
}

export interface BuiltinWorkflowCatalogWorkflow {
  readonly workflow_key: string;
  readonly name: string;
  readonly short_name: string;
  readonly trigger: string;
  readonly description: string;
  readonly default_level: string;
  readonly gates: readonly string[];
  readonly gate_options: Readonly<Record<string, BuiltinWorkflowCatalogGateOptions>>;
  readonly nodes: readonly BuiltinWorkflowCatalogNode[];
}

export interface BuiltinWorkflowCatalogGate {
  readonly gate_id: string;
  readonly name: string;
  readonly flows: readonly string[];
  readonly stage: string;
  readonly check_count: number;
  readonly checks: readonly string[];
}

export interface BuiltinWorkflowCatalogCheck {
  readonly id: string;
  readonly gate_id: string;
  readonly title: string;
  readonly automation: string;
  readonly expression: string;
  readonly evidence: string;
  readonly failure_action: string;
  readonly rule_ref: string | null;
  readonly veto_ref: string | null;
  readonly rework_step: string | null;
}

export interface BuiltinWorkflowCatalogVetoItem {
  readonly key: string;
  readonly text: string;
  readonly trigger: string;
  readonly trigger_checks: readonly string[];
}

export interface BuiltinWorkflowCatalogVeto {
  readonly gate_id: string;
  readonly id: string;
  readonly items: readonly BuiltinWorkflowCatalogVetoItem[];
}

export interface BuiltinWorkflowCatalogEscalation {
  readonly id: string;
  readonly title: string;
  readonly trigger: string;
  readonly target: string;
  readonly deadline_hours: number;
  readonly timeout_default: string;
  readonly stops_downstream: boolean;
  readonly refs: readonly string[];
}

export interface BuiltinWorkflowCatalogCapability {
  readonly key: string;
  readonly name: string;
  readonly evidence: string;
  readonly if_missing: Readonly<Record<string, unknown>>;
}

export interface BuiltinWorkflowCatalogMetric {
  readonly id: string;
  readonly key: string;
  readonly name: string;
  readonly formula: string;
  readonly target: string;
  readonly source: string;
}

export interface BuiltinWorkflowCatalogRule {
  readonly id: string;
  readonly name: string;
  readonly definition: string;
  readonly expression: string;
}

export interface BuiltinWorkflowCatalogFailureAction {
  readonly code: string;
  readonly name: string;
  readonly description: string;
  readonly counts_attempt: boolean;
  readonly stops_downstream: boolean;
}

export interface BuiltinWorkflowCatalogHandbook {
  readonly name: string;
  readonly edition: string;
  readonly version: string;
  readonly baseline_note: string;
}

export interface BuiltinWorkflowCatalog {
  readonly bundle_version: string;
  readonly handbook: BuiltinWorkflowCatalogHandbook;
  readonly workflows: readonly BuiltinWorkflowCatalogWorkflow[];
  readonly gates: readonly BuiltinWorkflowCatalogGate[];
  readonly checks: readonly BuiltinWorkflowCatalogCheck[];
  readonly vetoes: readonly BuiltinWorkflowCatalogVeto[];
  readonly escalations: readonly BuiltinWorkflowCatalogEscalation[];
  readonly capabilities: readonly BuiltinWorkflowCatalogCapability[];
  readonly metrics: readonly BuiltinWorkflowCatalogMetric[];
  readonly rules: readonly BuiltinWorkflowCatalogRule[];
  readonly failure_actions: readonly BuiltinWorkflowCatalogFailureAction[];
}

export const BUILTIN_WORKFLOW_CATALOG: BuiltinWorkflowCatalog = '''
TS_FOOTER = ";\n"


def render(asset: dict[str, Any]) -> str:
    payload = project(asset)
    body = json.dumps(payload, ensure_ascii=False, indent=2)
    return TS_HEADER + body + TS_FOOTER


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--check", action="store_true", help="fail if the target is stale")
    args = parser.parse_args(argv)
    asset = json.loads(SOURCE.read_text(encoding="utf-8"))
    rendered = render(asset).replace("\r\n", "\n")
    if args.check:
        current = TARGET.read_text(encoding="utf-8").replace("\r\n", "\n") if TARGET.exists() else ""
        if current != rendered:
            print(f"STALE: {TARGET.relative_to(ROOT)} does not match {SOURCE.relative_to(ROOT)}")
            return 1
        print(f"OK: {TARGET.relative_to(ROOT)} matches {SOURCE.relative_to(ROOT)}")
        return 0
    TARGET.parent.mkdir(parents=True, exist_ok=True)
    TARGET.write_text(rendered, encoding="utf-8", newline="\n")
    payload = project(asset)
    print(
        "wrote "
        f"{TARGET.relative_to(ROOT)}: workflows={len(payload['workflows'])} gates={len(payload['gates'])} "
        f"checks={len(payload['checks'])} vetoes={len(payload['vetoes'])} "
        f"escalations={len(payload['escalations'])} capabilities={len(payload['capabilities'])} "
        f"metrics={len(payload['metrics'])} rules={len(payload['rules'])}"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
