"""B-flow case baseline readiness (TC-133.S05).

A work item may not be claimed while any scenario of its target case cluster is
still ``red``: "禁止先 claim 后补用例".  The check reads case cluster YAML files
(``cases/**/TC-*.yaml`` with ``scenarios[].status``) and reports every red
scenario id so the failure reason points at concrete scenario numbers.
"""
from __future__ import annotations

from pathlib import Path
from typing import Any, Iterable

import yaml


class CaseNotReadyError(Exception):
    def __init__(self, red: list[dict[str, Any]], message: str):
        super().__init__(message)
        self.red = red
        self.message = message


def _iter_files(case_files: Iterable[Path | str]) -> list[Path]:
    paths: list[Path] = []
    for entry in case_files:
        path = Path(entry)
        if path.is_dir():
            paths.extend(sorted(path.glob("*.yaml")))
        elif path.is_file():
            paths.append(path)
    return paths


def red_scenarios(case_files: Path | str | Iterable[Path | str]) -> list[dict[str, Any]]:
    """Return ``[{file, id, title, status}]`` for every non-green (red) scenario."""
    if isinstance(case_files, (str, Path)):
        case_files = [case_files]
    red: list[dict[str, Any]] = []
    for path in _iter_files(case_files):
        try:
            doc = yaml.safe_load(path.read_text(encoding="utf-8")) or {}
        except yaml.YAMLError:
            continue
        if not isinstance(doc, dict):
            continue
        for scenario in doc.get("scenarios") or []:
            if not isinstance(scenario, dict):
                continue
            status = str(scenario.get("status") or "").strip().lower()
            if status == "red":
                red.append(
                    {
                        "file": path.as_posix(),
                        "id": str(scenario.get("id") or "?"),
                        "title": str(scenario.get("title") or ""),
                        "status": status,
                    }
                )
    return red


def check_ready(case_files: Path | str | Iterable[Path | str]) -> dict[str, Any]:
    red = red_scenarios(case_files)
    if red:
        ids = ", ".join(item["id"] for item in red)
        message = f"目标用例场景仍为 red，禁止开工与领取: {ids}"
    else:
        message = "目标用例场景无 red，允许开工与领取"
    return {"ok": not red, "red": red, "red_ids": [item["id"] for item in red], "message": message}


def ensure_ready(case_files: Path | str | Iterable[Path | str]) -> None:
    result = check_ready(case_files)
    if not result["ok"]:
        raise CaseNotReadyError(result["red"], result["message"])


__all__ = ["CaseNotReadyError", "check_ready", "ensure_ready", "red_scenarios"]
