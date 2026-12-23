"""Built-in workflow gate evaluation engine (S3-I, 2026-12-23).

Pure-standard-library + PyYAML engine that evaluates the machine-readable
built-in workflow asset (`data/builtin-workflows/v1.0.0.json`) over an item
directory (`item.yaml`, `S1..S9/`, `C/`, `D/`, `process/`, `gates/`,
`escalations/`, `log.jsonl`).
"""
__all__ = [
    "asset",
    "documents",
    "expr",
    "context",
    "engine",
    "capabilities",
    "metrics",
    "preflight_checks",
    "samples",
    "case_baseline",
]
