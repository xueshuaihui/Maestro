#!/usr/bin/env python3
"""Validate the TASK-I0.1-009 evidence package.

Checks: task_id, status enum, one scenario per AC-01..AC-04, evidence references
exist, and PASS is only allowed when an independent verifier run proves it
(DOC-044 §8). Exit codes: 0 = structurally valid, 1 = invalid (reasons on stderr).
A PASS in result.json is gated on a real `evidence/verifier/round-*/run-metadata.json`
whose build, installed binary and tested commit agree; without such a run every
client scenario must stay NOT_TESTED/BLOCKED.
"""

from __future__ import annotations

import json
import sys
from pathlib import Path

import yaml

TASK_ID = "TASK-I0.1-009"
ROOT = Path(__file__).resolve().parents[2]
EVIDENCE = ROOT / "evidence"
STATUS_ENUM = {"PASS", "FAIL", "UNSUPPORTED", "NOT_TESTED", "BLOCKED"}
EXPECTED = {f"CLIENT-TASK-I0.1-009-0{i}": f"AC-0{i}" for i in range(1, 5)}
REQUIRED_RESULT_KEYS = [
    "task_id", "status", "tested_at_utc", "environment_ref", "capabilities",
    "test_cases", "client_scenarios", "evidence_refs", "limitations",
]


def independent_verifier_runs() -> dict[str, dict]:
    """Runs whose metadata proves a real install of a build from a known head."""
    runs: dict[str, dict] = {}
    verifier_dir = EVIDENCE / "verifier"
    if not verifier_dir.is_dir():
        return runs
    for run in sorted(verifier_dir.glob("round-*")):
        meta_path = run / "run-metadata.json"
        if not meta_path.is_file():
            continue
        try:
            meta = json.loads(meta_path.read_text(encoding="utf-8"))
        except (json.JSONDecodeError, OSError):
            continue
        sha = meta.get("tested_commit_sha") or ""
        installed = meta.get("installed_git_sha") or ""
        if len(sha) != 40 or installed != sha:
            continue
        if meta.get("build_git_sha_matches_head") is not True:
            continue
        runs[run.name] = meta
    return runs


def problems_from_manifest() -> list[str]:
    problems: list[str] = []
    path = ROOT / "client-scenario.yaml"
    if not path.is_file():
        return ["missing client-scenario.yaml"]
    try:
        data = yaml.safe_load(path.read_text(encoding="utf-8"))
    except yaml.YAMLError as exc:
        return [f"client-scenario.yaml is invalid YAML: {exc}"]
    if data.get("task_id") != TASK_ID:
        problems.append("client-scenario.yaml: wrong task_id")
    scenarios = data.get("scenarios")
    if not isinstance(scenarios, list) or len(scenarios) != 4:
        problems.append("client-scenario.yaml: expected exactly 4 scenarios")
        return problems
    got = {item.get("scenario_id"): item.get("acceptance_ref") for item in scenarios}
    if got != EXPECTED:
        problems.append(f"client-scenario.yaml: AC 1:1 mismatch: {got}")
    for item in scenarios:
        if not item.get("ui_steps"):
            problems.append(f"{item.get('scenario_id')}: ui_steps must be non-empty")
        for field in ("preconditions", "expected_result", "failure_or_recovery", "cleanup_steps"):
            if field not in item:
                problems.append(f"{item.get('scenario_id')}: missing {field}")
    return problems


def main() -> int:
    problems = problems_from_manifest()
    for name in ("SUMMARY.md", "environment.json", "result.json", "zero-diff-attestation.txt"):
        if not (EVIDENCE / name).is_file():
            problems.append(f"missing evidence/{name}")

    env_path = EVIDENCE / "environment.json"
    result_path = EVIDENCE / "result.json"
    if env_path.is_file():
        try:
            env = json.loads(env_path.read_text(encoding="utf-8"))
            for key in ("os", "arch", "versions", "host"):
                if key not in env:
                    problems.append(f"environment.json: missing {key}")
        except json.JSONDecodeError as exc:
            problems.append(f"environment.json invalid: {exc}")

    if result_path.is_file():
        try:
            result = json.loads(result_path.read_text(encoding="utf-8"))
        except json.JSONDecodeError as exc:
            result = {}
            problems.append(f"result.json invalid: {exc}")
        for key in REQUIRED_RESULT_KEYS:
            if key not in result:
                problems.append(f"result.json: missing {key}")
        if result.get("task_id") != TASK_ID:
            problems.append("result.json: wrong task_id")
        if result.get("status") not in STATUS_ENUM:
            problems.append(f"result.json: invalid status {result.get('status')!r}")
        scenarios = result.get("client_scenarios", [])
        if {item.get("scenario_id"): item.get("acceptance_ref") for item in scenarios} != EXPECTED:
            problems.append("result.json: AC-scenario 1:1 mismatch")
        runs = independent_verifier_runs()
        for item in scenarios:
            status = item.get("status")
            if status not in STATUS_ENUM:
                problems.append(f"{item.get('scenario_id')}: invalid status {status!r}")
            if status == "PASS" and not runs:
                problems.append(
                    f"{item.get('scenario_id')}: PASS claimed without an independent "
                    f"verifier run (evidence/verifier/round-*/run-metadata.json)"
                )
            if status == "PASS" and runs:
                proven = any(
                    any(
                        sc.get("scenario_id") == item.get("scenario_id")
                        and str(sc.get("status", "")).startswith("PASS")
                        for sc in (meta.get("scenarios") or [])
                    )
                    for meta in runs.values()
                )
                if not proven:
                    problems.append(
                        f"{item.get('scenario_id')}: PASS not back-stopped by a verifier "
                        f"run that actually executed it"
                    )
        for ref in result.get("evidence_refs", []):
            if not isinstance(ref, str) or not (ROOT / ref).exists():
                problems.append(f"result.json: evidence_ref missing: {ref!r}")
        mac = result.get("capabilities", {}).get("macos_e2e_regression", {})
        if mac.get("status") == "PASS":
            problems.append("macOS regression cannot be PASS on machine B")

    if problems:
        print(f"FAIL {TASK_ID} evidence package:", file=sys.stderr)
        for problem in problems:
            print(f" - {problem}", file=sys.stderr)
        return 1
    gate = "client gate NOT_TESTED"
    if runs:
        gate = f"client gate backed by {len(runs)} independent verifier run(s): {', '.join(sorted(runs))}"
    print(f"PASS {TASK_ID} evidence package ({gate})")
    return 0


if __name__ == "__main__":
    sys.exit(main())
