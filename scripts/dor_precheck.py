#!/usr/bin/env python3
"""PROC-001 P-003 DoR preflight: five checks + write-scope conflict detection.

Authority: docs/46_任务事务成本优化与快速推进方案.md (PROC-001 v1.2)
  * section 3.6 (T6)  — five DoR checks before claim (must exit 0)
      1. landing coverage
      2. dependency existence
      3. consumer check
      4. client-gate reachability
      5. environment readiness
  * section 3.7 (T7)  — ``--conflicts`` pairwise write-scope intersection
  * section 5         — scripts/dor_precheck.py row
  * section 9         — P-003 acceptance: replay 22 completed tasks, reproduce
                        >=20 of 31 historical PCR criteria
  * AGENT_EXECUTION_GUIDE section 4 step 3 — claim requires exit 0

Local-only, no network, no installs. Exit codes:
  0 PASS, 1 BLOCKED (a check failed / conflicts found), 2 argument error,
  3 filesystem IO error.

The module is import-safe: every check is a pure-ish function over a ``spec``
dict plus a cached ``RepoIndex`` so tests can drive it with tempfile fixtures.
"""
from __future__ import annotations

import argparse
import json
import os
import platform
import re
import shutil
import sqlite3
import sys
from pathlib import Path
from typing import Any, Iterable

ROOT = Path(__file__).resolve().parents[1]
DEFAULT_TASKS_YAML = ROOT / "docs" / "tasks" / "tasks.yaml"
DEFAULT_DOCS_DIR = ROOT / "docs"

EXIT_OK = 0
EXIT_BLOCKED = 1
EXIT_ARG = 2
EXIT_IO = 3

PASS = "PASS"
FAIL = "FAIL"
BLOCKED = "BLOCKED"

CHECK_NAMES = (
    "landing_coverage",
    "dependency_existence",
    "consumer_check",
    "client_gate_reachability",
    "environment_readiness",
)

CHECK_LABELS = {
    "landing_coverage": "落点覆盖",
    "dependency_existence": "依赖存在性",
    "consumer_check": "消费者检查",
    "client_gate_reachability": "客户端门可达性",
    "environment_readiness": "环境就绪",
}


class PrecheckArgError(Exception):
    """Bad arguments / malformed spec (exit 2)."""


class PrecheckIOError(Exception):
    """Filesystem IO failure (exit 3)."""


# --------------------------------------------------------------------------- #
# result objects
# --------------------------------------------------------------------------- #
class CheckResult:
    """One DoR check verdict with a human-readable reason."""

    __slots__ = ("name", "status", "reason")

    def __init__(self, name: str, status: str, reason: str) -> None:
        if status not in (PASS, FAIL, BLOCKED):
            raise PrecheckArgError(f"invalid check status {status!r}")
        self.name = name
        self.status = status
        self.reason = reason

    @property
    def ok(self) -> bool:
        return self.status == PASS

    def as_dict(self) -> dict[str, str]:
        return {"check": self.name, "status": self.status, "reason": self.reason}

    def __repr__(self) -> str:  # pragma: no cover - debug helper
        return f"CheckResult({self.name!r}, {self.status!r}, {self.reason!r})"


# --------------------------------------------------------------------------- #
# path / scope helpers
# --------------------------------------------------------------------------- #
def normalize_scope(scope: str) -> str:
    """Canonicalize a write scope to a component-normalized relative path.

    ``../.github/workflows/`` -> ``.github/workflows``; ``./src//`` -> ``src``.
    Component boundaries are preserved so ``src`` and ``src-tauri`` never
    collide (PROC-001 3.7 requires pairwise *path* intersection, not substring).
    """
    parts: list[str] = []
    for raw in str(scope).replace("\\", "/").split("/"):
        if raw in ("", "."):
            continue
        if raw == "..":
            if parts:
                parts.pop()
            continue
        parts.append(raw)
    return "/".join(parts)


def _is_prefix(short: str, long: str) -> bool:
    """True when ``short`` is a path-component prefix of ``long`` (or equal)."""
    if not short:
        return True
    return long == short or long.startswith(short + "/")


def scopes_intersect(scope_a: str, scope_b: str) -> bool:
    """True when two normalized write scopes overlap at a directory boundary."""
    a, b = normalize_scope(scope_a), normalize_scope(scope_b)
    return _is_prefix(a, b) or _is_prefix(b, a)


def detect_conflicts(
    active: dict[str, Iterable[str]],
) -> list[tuple[str, str, str]]:
    """Return ``(task_a, task_b, scope)`` for each intersecting pair.

    ``active`` maps task_id -> iterable of write scopes. Only *different* tasks
    are compared; within-task scopes naturally overlap and are not conflicts.
    """
    entries = [(tid, [normalize_scope(s) for s in scopes]) for tid, scopes in active.items()]
    conflicts: list[tuple[str, str, str]] = []
    for i, (tid_a, scopes_a) in enumerate(entries):
        for tid_b, scopes_b in entries[i + 1 :]:
            for sa in scopes_a:
                for sb in scopes_b:
                    if scopes_intersect(sa, sb):
                        shared = sa if _is_prefix(sa, sb) else sb
                        conflicts.append((tid_a, tid_b, shared))
                        break
                else:
                    continue
                break
    return conflicts


# --------------------------------------------------------------------------- #
# repository index (lazy, cached text search over authority files)
# --------------------------------------------------------------------------- #
class RepoIndex:
    """Read-only index of authority files used by dependency/client checks."""

    def __init__(self, root: Path | str = ROOT) -> None:
        self.root = Path(root)
        self._cache: dict[str, str] = {}
        self._crates: set[str] | None = None
        self._tables: set[str] | None = None
        self._ipc_methods: set[str] = set()
        self._migrations: set[str] | None = None
        self._acl_commands: set[str] | None = None

    def _read(self, rel: str) -> str:
        if rel in self._cache:
            return self._cache[rel]
        path = self.root / rel
        try:
            text = path.read_text(encoding="utf-8", errors="replace") if path.is_file() else ""
        except OSError as exc:  # pragma: no cover - defensive
            raise PrecheckIOError(f"cannot read {path}: {exc}") from exc
        self._cache[rel] = text
        return text

    def _all_text(self, patterns: Iterable[str]) -> str:
        blob: list[str] = []
        for pattern in patterns:
            for path in sorted(self.root.glob(pattern)):
                if path.is_file():
                    blob.append(self._read(str(path.relative_to(self.root))))
        return "\n".join(blob)

    @property
    def crates(self) -> set[str]:
        if self._crates is None:
            text = self._all_text(("Cargo.toml", "*/Cargo.toml", "*/*/Cargo.toml", "*/*/*/Cargo.toml", "*/*/*/*/Cargo.toml"))
            self._crates = set(re.findall(r'(?m)^\s*name\s*=\s*"([^" ]+)"', text))
        return self._crates

    @property
    def tables(self) -> set[str]:
        if self._tables is None:
            text = self._all_text(("contracts/*.sql", "migrations/*.sql"))
            self._tables = set(
                re.findall(r"(?i)CREATE\s+TABLE(?:\s+IF\s+NOT\s+EXISTS)?\s+([^\s(]+)", text)
            )
            self._tables = {t.strip('"`[]') for t in self._tables}
        return self._tables

    @property
    def methods(self) -> set[str]:
        if not self._ipc_methods:
            text = self._all_text(("contracts/ipc.schema.json", "contracts/commands.yaml"))
            self._ipc_methods = set(re.findall(r'"([a-z][a-z0-9_]*\.[a-z][a-z0-9_.]*)"', text))
            self._ipc_methods |= set(re.findall(r"(?m)^\s*([a-z][a-z0-9_]*\.[a-z][a-z0-9_.]*):", text))
        return self._ipc_methods

    @property
    def migrations(self) -> set[str]:
        if self._migrations is None:
            self._migrations = {p.name for p in (self.root / "migrations").glob("*.sql")}
        return self._migrations

    @property
    def acl_commands(self) -> set[str]:
        if self._acl_commands is None:
            text = self._all_text(("src-tauri/desktop/tauri.conf.json", "src-tauri/**/capabilities/*.json"))
            self._acl_commands = set(re.findall(r'"([a-z][a-z0-9_]*\.[a-z][a-z0-9_.]*)"', text))
        return self._acl_commands

    def path_exists(self, rel: str) -> bool:
        return (self.root / rel).exists()

    def referenced_elsewhere(self, module: str, own_path: str) -> bool:
        """Crude reference search: module basename appears in source text."""
        stem = Path(module).stem or Path(module).name
        if not stem:
            return False
        needle = re.compile(rf"\b{re.escape(stem)}\b")
        for pattern in ("src/**/*.ts", "src/**/*.tsx", "src-tauri/**/*.rs"):
            for path in sorted(self.root.glob(pattern)):
                if not path.is_file():
                    continue
                rel = str(path.relative_to(self.root))
                if rel == own_path or rel == module:
                    continue
                if needle.search(self._read(rel)):
                    return True
        return False


# --------------------------------------------------------------------------- #
# spec normalization
# --------------------------------------------------------------------------- #
def normalize_spec(raw: dict[str, Any]) -> dict[str, Any]:
    """Coerce a raw spec (task + plan merged) into the canonical shape."""
    if not isinstance(raw, dict):
        raise PrecheckArgError("spec must be a dict")
    spec: dict[str, Any] = {
        "task_id": str(raw.get("task_id", "<unknown>")),
        "tier": str(raw.get("tier", "C")).upper()[:1],
        "write_scopes": list(raw.get("write_scopes") or []),
        "depends_on": list(raw.get("depends_on") or []),
        "acceptance_criteria": list(raw.get("acceptance_criteria") or []),
        "implementation_files": list(raw.get("implementation_files") or []),
        "ac_files": dict(raw.get("ac_files") or {}),
        "dependencies": dict(raw.get("dependencies") or {}),
        "new_modules": list(raw.get("new_modules") or []),
        "consumers": dict(raw.get("consumers") or {}),
        "wiring_tasks": list(raw.get("wiring_tasks") or []),
        "client_entries": list(raw.get("client_entries") or []),
        "client_smoke": bool(raw.get("client_smoke", False)),
    }
    if spec["tier"] not in ("A", "B", "C"):
        spec["tier"] = "C"
    deps = spec["dependencies"]
    for key in ("crates", "db_tables", "ipc_methods", "migrations", "acl_commands"):
        deps[key] = list(deps.get(key) or [])
    return spec


def spec_from_tasks_yaml(task: dict[str, Any], tier: str | None = None) -> dict[str, Any]:
    """Best-effort canonical spec from one tasks.yaml task record."""
    raw = dict(task)
    if tier:
        raw["tier"] = tier
    ac = task.get("acceptance_criteria")
    if isinstance(ac, str):
        ac = [x.strip() for x in re.split(r"[；;]", ac) if x.strip()]
    raw["acceptance_criteria"] = task.get("acceptance_criteria_items") or ac or []
    client = task.get("client_validation") or {}
    entries: list[str] = []
    if isinstance(client, dict):
        if client.get("entrypoint"):
            entries.append(str(client["entrypoint"]))
        for scen in client.get("scenarios") or []:
            if isinstance(scen, dict) and scen.get("scenario_id"):
                entries.append(str(scen["scenario_id"]))
        raw["client_smoke"] = any(
            isinstance(s, dict) and s.get("scenario_mode") == "client_regression_smoke"
            for s in (client.get("scenarios") or [])
        )
    raw["client_entries"] = entries
    return normalize_spec(raw)


def spec_from_plan(
    task: dict[str, Any], plan: dict[str, Any], tier: str | None = None
) -> dict[str, Any]:
    """Merge an execution plan's WP data into a tasks.yaml task for replay.

    Work-package ``scope`` entries are ``"path: description"`` strings; the
    leading path is the planned landing file. ``write_scopes`` are unioned, and
    each AC is mapped to the files of WPs that declare it (PROC-001 3.6 item 1).
    """
    raw = dict(task)
    if tier:
        raw["tier"] = tier
    ac = task.get("acceptance_criteria")
    if isinstance(ac, str):
        ac = [x.strip() for x in re.split(r"[；;]", ac) if x.strip()]
    raw["acceptance_criteria"] = task.get("acceptance_criteria_items") or ac or []

    scopes: set[str] = set()
    impl_files: list[str] = []
    ac_files: dict[str, list[str]] = {}
    new_modules: list[str] = []
    for wp in plan.get("work_packages") or []:
        if not isinstance(wp, dict):
            continue
        scopes.update(str(s) for s in (wp.get("write_scopes") or []))
        wp_files: list[str] = []
        for entry in wp.get("scope") or []:
            path = str(entry).split(":", 1)[0].strip()
            if path and ("/" in path or "." in path):
                wp_files.append(path)
        impl_files.extend(wp_files)
        for ac_id in wp.get("acceptance_criteria") or []:
            ac_files.setdefault(str(ac_id), []).extend(wp_files)
        for mod in wp.get("new_modules") or []:
            new_modules.append(str(mod))
    raw["write_scopes"] = list(scopes)
    raw["implementation_files"] = impl_files
    raw["ac_files"] = ac_files
    raw["new_modules"] = new_modules

    client = dict(task.get("client_validation") or {})
    plan_client = plan.get("client_validation") or {}
    if isinstance(plan_client, dict):
        client.update({k: v for k, v in plan_client.items() if v is not None})
    entries: list[str] = []
    if client.get("entrypoint"):
        entries.append(str(client["entrypoint"]))
    scenarios = client.get("scenarios") or []
    for scen in scenarios:
        if isinstance(scen, dict) and scen.get("scenario_id"):
            entries.append(str(scen["scenario_id"]))
    raw["client_entries"] = entries
    raw["client_smoke"] = any(
        isinstance(s, dict) and s.get("scenario_mode") == "client_regression_smoke"
        for s in scenarios
    )
    raw["depends_on"] = list(task.get("depends_on") or [])
    return normalize_spec(raw)


def load_plan_for_task(task_id: str, docs_dir: Path) -> dict[str, Any] | None:
    """Load the frozen TASK-EXECUTION-PLAN.yaml for a task, if present."""
    try:
        import yaml
    except ImportError:  # pragma: no cover - env dependent
        return None
    path = Path(docs_dir) / "iterations" / task_id.split("-")[1] / task_id / "TASK-EXECUTION-PLAN.yaml"
    if not path.is_file():
        candidates = list(Path(docs_dir).glob(f"iterations/**/{task_id}/TASK-EXECUTION-PLAN.yaml"))
        if not candidates:
            return None
        path = candidates[0]
    try:
        data = yaml.safe_load(path.read_text(encoding="utf-8"))
    except Exception:
        return None
    return data if isinstance(data, dict) else None


def load_task_from_catalog(task_id: str, tasks_yaml: Path) -> dict[str, Any]:
    try:
        import yaml
    except ImportError as exc:  # pragma: no cover - env dependent
        raise PrecheckArgError(
            "PyYAML is required to read tasks.yaml; install it in the environment"
        ) from exc
    try:
        catalog = yaml.safe_load(tasks_yaml.read_text(encoding="utf-8"))
    except OSError as exc:
        raise PrecheckIOError(f"cannot read {tasks_yaml}: {exc}") from exc
    except Exception as exc:  # yaml.YAMLError
        raise PrecheckIOError(f"invalid YAML in {tasks_yaml}: {exc}") from exc
    if not isinstance(catalog, dict) or not isinstance(catalog.get("tasks"), list):
        raise PrecheckIOError(f"{tasks_yaml} has no tasks list")
    for task in catalog["tasks"]:
        if isinstance(task, dict) and task.get("task_id") == task_id:
            return task
    raise PrecheckArgError(f"task {task_id!r} not found in {tasks_yaml}")


# --------------------------------------------------------------------------- #
# the five checks
# --------------------------------------------------------------------------- #
def check_landing_coverage(spec: dict[str, Any], repo: RepoIndex) -> CheckResult:
    """落点覆盖: impl files inside write_scopes; each AC maps to a file."""
    name = "landing_coverage"
    scopes = [normalize_scope(s) for s in spec["write_scopes"]]
    files = spec["implementation_files"]
    if not scopes:
        return CheckResult(name, BLOCKED, "未声明 write_scopes，无法核对实现落点")
    if not files:
        return CheckResult(name, BLOCKED, "未声明 implementation_files，无法核对落点覆盖")
    outside = [f for f in files if not any(_is_prefix(s, normalize_scope(f)) for s in scopes)]
    if outside:
        return CheckResult(
            name, FAIL, "实现文件越出 write_scopes: " + ", ".join(outside)
        )
    ac_files = spec["ac_files"]
    unmapped = [
        ac for ac in spec["acceptance_criteria"]
        if not (ac_files.get(ac) or ac_files.get(str(ac)))
    ]
    if unmapped:
        return CheckResult(
            name, FAIL, "AC 未映射到任何实现文件: " + ", ".join(str(a) for a in unmapped)
        )
    return CheckResult(
        name, PASS,
        f"{len(files)} 个实现文件全部落在 {len(scopes)} 个 write_scopes 内，"
        f"{len(spec['acceptance_criteria'])} 条 AC 均有落点映射",
    )


def check_dependency_existence(spec: dict[str, Any], repo: RepoIndex) -> CheckResult:
    """依赖存在性: declared crate/table/IPC method/migration/ACL command exists."""
    name = "dependency_existence"
    deps = spec["dependencies"]
    missing: list[str] = []
    checks = (
        ("crate", deps["crates"], repo.crates),
        ("db table", deps["db_tables"], repo.tables),
        ("IPC method", deps["ipc_methods"], repo.methods | repo.acl_commands),
        ("migration", deps["migrations"], repo.migrations),
        ("ACL command", deps["acl_commands"], repo.acl_commands | repo.methods),
    )
    for label, wanted, available in checks:
        for item in wanted:
            key = normalize_scope(str(item)).split("/")[-1]
            if str(item) not in available and key not in available:
                missing.append(f"{label}={item}")
    if missing:
        return CheckResult(name, FAIL, "依赖不存在: " + ", ".join(missing))
    # depends_on task ids must be declared strings (wiring tasks are tracked here).
    for dep in spec["depends_on"]:
        if not isinstance(dep, str) or not dep.strip():
            return CheckResult(name, BLOCKED, "depends_on 含空依赖引用")
    return CheckResult(name, PASS, "声明的 crate/表/IPC/migration/ACL 依赖在权威文件中均可检索到")


def check_consumer_check(spec: dict[str, Any], repo: RepoIndex) -> CheckResult:
    """消费者检查: new modules need callers, else a declared wiring task."""
    name = "consumer_check"
    modules = spec["new_modules"]
    if not modules:
        return CheckResult(name, PASS, "未新增模块，无消费者要求")
    consumers = spec["consumers"]
    wiring = set(spec["wiring_tasks"])
    orphan: list[str] = []
    for module in modules:
        mapped = consumers.get(module) or consumers.get(str(module))
        has_consumer = bool(mapped) or repo.referenced_elsewhere(str(module), str(module))
        if not has_consumer and module not in wiring and not (
            set(spec["depends_on"]) & wiring
        ):
            orphan.append(str(module))
    if orphan:
        return CheckResult(
            name, BLOCKED,
            "新增模块无消费者且未在 depends_on 声明接线任务: " + ", ".join(orphan),
        )
    return CheckResult(name, PASS, f"{len(modules)} 个新增模块均有调用方或已声明接线任务")


def check_client_gate(spec: dict[str, Any], repo: RepoIndex) -> CheckResult:
    """客户端门可达性: required UI entries/commands exist or are declared upstream."""
    name = "client_gate_reachability"
    entries = spec["client_entries"]
    if not entries:
        return CheckResult(name, PASS, "本任务无需客户端入口")
    missing: list[str] = []
    for entry in entries:
        text = str(entry)
        key = text.split("：")[-1].split(":")[-1].strip()
        # A scenario id / command / UI label is reachable if any authority file
        # mentions it, or the AC is explicitly downgraded to a smoke scenario.
        found = (
            spec["client_smoke"]
            or key in repo.methods
            or key in repo.acl_commands
            or repo.referenced_elsewhere(key, "")
            or any(key in (repo._read(p)) for p in ("contracts/commands.yaml", "contracts/ipc.schema.json"))
            or any(t in (repo._read("docs/tasks/tasks.yaml")) for t in (key, text))
        )
        if not found and key not in spec["depends_on"]:
            missing.append(text)
    if missing:
        return CheckResult(
            name, BLOCKED,
            "客户端门入口不可达，需声明前置依赖或 client_regression_smoke: "
            + ", ".join(missing),
        )
    return CheckResult(name, PASS, f"{len(entries)} 个客户端入口/命令可达或已标注 smoke")


def _tool_present(name: str) -> bool:
    return shutil.which(name) is not None


def check_environment(spec: dict[str, Any], repo: RepoIndex) -> CheckResult:
    """环境就绪: read-only probe of toolchain / tauri-cli / SQLite / target OS."""
    name = "environment_readiness"
    probe: dict[str, Any] = spec.get("_env_probe") or {}
    problems: list[str] = []
    if probe.get("python_too_old", sys.version_info < (3, 10)):
        problems.append(f"python {platform.python_version()} < 3.10")
        problems.append(f"python {platform.python_version()} < 3.10")
    try:
        sqlite3.connect(":memory:").close()
    except Exception as exc:  # pragma: no cover - defensive
        problems.append(f"SQLite 不可用: {exc}")
    if not probe.get("rust_ok", _tool_present("rustc") or _tool_present("cargo")):
        problems.append("rustc/cargo 不在 PATH（工具链未就绪）")
    tauri_ok = (
        probe.get("tauri_ok",
                  _tool_present("tauri")
                  or (repo.root / "src-tauri" / "node_modules" / ".bin" / "tauri").exists())
    )
    if not tauri_ok:
        problems.append("tauri-cli 未在 PATH 或本地 node_modules（只读探测，未安装）")
    if problems:
        return CheckResult(name, BLOCKED, "环境未就绪: " + "; ".join(problems))
    return CheckResult(
        name, PASS,
        f"python={platform.python_version()} os={platform.system()} "
        f"sqlite={sqlite3.sqlite_version} toolchain/tauri-cli 探测通过",
    )


CHECK_FUNCS = {
    "landing_coverage": check_landing_coverage,
    "dependency_existence": check_dependency_existence,
    "consumer_check": check_consumer_check,
    "client_gate_reachability": check_client_gate,
    "environment_readiness": check_environment,
}


def run_five_checks(spec: dict[str, Any], repo: RepoIndex) -> list[CheckResult]:
    spec = normalize_spec(spec)
    return [CHECK_FUNCS[key](spec, repo) for key in CHECK_NAMES]


# --------------------------------------------------------------------------- #
# PCR replay
# --------------------------------------------------------------------------- #
PCR_CATEGORY_KEYWORDS = {
    "landing_coverage": ("写范围", "write.scope", "落点", "scope", "扩容"),
    "dependency_existence": ("依赖", "dependency", "crate", "depends_on", "反转", "migration"),
    "consumer_check": ("消费者", "consumer", "调用方"),
    "client_gate_reachability": ("客户端", "client", "平台", "platform", "scenario", "可达", "ui"),
    "environment_readiness": ("工具链", "toolchain", "环境", "tauri", "版本固定", "rust-toolchain"),
}


def classify_pcr(text: str) -> set[str]:
    """Map a PCR document's text to the DoR checks whose criteria it evidences."""
    low = text.lower()
    hits: set[str] = set()
    for check, keywords in PCR_CATEGORY_KEYWORDS.items():
        if any(kw.lower() in low for kw in keywords):
            hits.add(check)
    return hits or {"landing_coverage"}


def parse_pcr_index(docs_dir: Path) -> dict[str, list[tuple[str, set[str]]]]:
    """Return {task_id: [(pcr_id, {check categories}), ...]} from PCR docs."""
    index: dict[str, list[tuple[str, set[str]]]] = {}
    docs = Path(docs_dir)
    if not docs.exists():
        return index
    pcr_docs = sorted(docs.glob("iterations/**/PCR-*.md"))
    if not pcr_docs:
        # 2026-12-26: docs/iterations/** was archived out of the work tree.
        # The replay sample is then empty instead of silently scoring 0/0.
        print(
            "ARCHIVED: no PCR docs in docs/iterations/** "
            "(conclusions in docs/54; originals via `git show f932132b:<path>`)",
            file=sys.stderr,
        )
    for path in pcr_docs:
        try:
            text = path.read_text(encoding="utf-8", errors="replace")
        except OSError as exc:  # pragma: no cover - defensive
            raise PrecheckIOError(f"cannot read PCR {path}: {exc}") from exc
        match = re.search(r"(TASK-[A-Za-z0-9.]+-\d{3})", path.name) or \
            re.search(r"(TASK-[A-Za-z0-9.]+-\d{3})", text)
        if not match:
            continue
        task_id = match.group(1)
        index.setdefault(task_id, []).append((path.stem, classify_pcr(text)))
    return index


def compute_replay(
    tasks: list[dict[str, Any]],
    pcr_index: dict[str, list[tuple[str, set[str]]]],
    repo: RepoIndex,
    tier: str = "C",
    docs_dir: Path | None = None,
) -> dict[str, Any]:
    """Replay five checks over completed tasks; count reproduced PCR criteria.

    A PCR criterion is "reproduced" when at least one check it implicates also
    returns FAIL/BLOCKED for that task under the five-check battery. Tasks with
    a frozen execution plan are replayed against the plan-derived spec (real AC
    to file mappings, write scopes and client scenarios), otherwise the
    tasks.yaml record is used. The six-read-only environment probe is reported
    but excluded from the reproduction match because it is host-dependent and
    not a task-authoring defect (PROC-001 3.6 lists it as readiness, not PCR).
    """
    reproduced = 0
    total = 0
    details: list[dict[str, Any]] = []
    by_check = {name: 0 for name in CHECK_NAMES}
    replayable_checks = set(CHECK_NAMES) - {"environment_readiness"}
    for task in tasks:
        task_id = str(task.get("task_id", ""))
        pcrs = pcr_index.get(task_id, [])
        if not pcrs:
            continue
        plan = load_plan_for_task(task_id, docs_dir) if docs_dir else None
        spec = spec_from_plan(task, plan, tier) if plan else spec_from_tasks_yaml(task, tier)
        results = run_five_checks(spec, repo)
        failing = {r.name for r in results if not r.ok} & replayable_checks
        for pcr_id, categories in pcrs:
            total += 1
            matched = categories & failing
            if matched:
                reproduced += 1
                for check in matched:
                    by_check[check] += 1
            details.append({
                "task_id": task_id,
                "pcr": pcr_id,
                "categories": sorted(categories),
                "reproduced_by": sorted(matched),
            })
    return {
        "completed_tasks_replayed": len({t.get("task_id") for t in tasks if t.get("task_id") in pcr_index}),
        "pcr_criteria_total": total,
        "pcr_criteria_reproduced": reproduced,
        "reproduce_rate": round(reproduced / total, 3) if total else 0.0,
        "by_check": by_check,
        "details": details,
    }


# --------------------------------------------------------------------------- #
# CLI / modes
# --------------------------------------------------------------------------- #
def _load_active_scopes(args: argparse.Namespace) -> dict[str, list[str]]:
    """Active workstations from --active JSON (file or literal) or tasks.yaml."""
    active: dict[str, list[str]] = {}
    if args.active:
        raw = args.active
        path = Path(raw)
        try:
            if path.is_file():
                data = json.loads(path.read_text(encoding="utf-8"))
            else:
                data = json.loads(raw)
        except (OSError, json.JSONDecodeError) as exc:
            raise PrecheckArgError(f"--active is not valid JSON/file: {exc}") from exc
        if isinstance(data, dict):
            data = [data]
        if not isinstance(data, list):
            raise PrecheckArgError("--active must be a JSON list of {task_id, write_scopes}")
        for item in data:
            if isinstance(item, dict) and item.get("task_id"):
                active[str(item["task_id"])] = list(item.get("write_scopes") or [])
        return active
    # Fallback: tasks.yaml tasks in an active state.
    try:
        import yaml
    except ImportError as exc:  # pragma: no cover - env dependent
        raise PrecheckArgError("PyYAML is required for default --conflicts source") from exc
    tasks_yaml = Path(args.tasks_yaml)
    try:
        catalog = yaml.safe_load(tasks_yaml.read_text(encoding="utf-8"))
    except OSError as exc:
        raise PrecheckIOError(f"cannot read {tasks_yaml}: {exc}") from exc
    except Exception as exc:
        raise PrecheckIOError(f"invalid YAML in {tasks_yaml}: {exc}") from exc
    active_states = {"claimed", "in_progress", "blocked"}
    for task in (catalog or {}).get("tasks", []):
        if isinstance(task, dict) and task.get("status") in active_states:
            active[str(task["task_id"])] = list(task.get("write_scopes") or [])
    return active


def _print_results(results: list[CheckResult], spec: dict[str, Any]) -> bool:
    ok = all(r.ok for r in results)
    verdict = PASS if ok else BLOCKED
    print(f"dor_precheck: {verdict} task={spec['task_id']} tier={spec['tier']}")
    for result in results:
        print(f"  [{result.status}] {CHECK_LABELS[result.name]} ({result.name}): {result.reason}")
    return ok


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        description="PROC-001 DoR five checks, write-scope conflict detection and PCR replay."
    )
    parser.add_argument("--task", help="TASK-ID under precheck")
    parser.add_argument("--tier", choices=("A", "B", "C"), help="task tier (A/B/C)")
    parser.add_argument("--conflicts", action="store_true", help="detect pairwise write-scope intersections")
    parser.add_argument("--replay", action="store_true", help="replay five checks over completed tasks + PCR criteria")
    parser.add_argument("--state-dir", default=None, help="state root (accepted for parity; read-only)")
    parser.add_argument("--dry-run", action="store_true", help="report without any writes (precheck is read-only)")
    parser.add_argument("--tasks-yaml", default=str(DEFAULT_TASKS_YAML), help="tasks.yaml path")
    parser.add_argument("--docs-dir", default=str(DEFAULT_DOCS_DIR), help="docs/ root for PCR replay")
    parser.add_argument("--spec", help="inline JSON spec (overrides tasks.yaml lookup)")
    parser.add_argument("--active", help="inline JSON or file: [{task_id, write_scopes}] for --conflicts")
    parser.add_argument("--repo-root", default=str(ROOT), help="repository root for authority-file search")
    return parser


def main(argv: list[str] | None = None) -> int:
    args = build_parser().parse_args(argv)
    try:
        repo = RepoIndex(Path(args.repo_root))

        if args.replay:
            try:
                import yaml
            except ImportError as exc:  # pragma: no cover
                raise PrecheckArgError("PyYAML is required for --replay") from exc
            try:
                catalog = yaml.safe_load(Path(args.tasks_yaml).read_text(encoding="utf-8"))
            except OSError as exc:
                raise PrecheckIOError(f"cannot read {args.tasks_yaml}: {exc}") from exc
            tasks = [t for t in (catalog or {}).get("tasks", []) if t.get("status") in ("completed", "done")]
            pcr_index = parse_pcr_index(Path(args.docs_dir))
            report = compute_replay(
                tasks, pcr_index, repo, tier=args.tier or "C",
                docs_dir=Path(args.docs_dir),
            )
            print("dor_precheck: REPLAY " + json.dumps(
                {k: v for k, v in report.items() if k != "details"}, ensure_ascii=False
            ))
            if not args.dry_run:
                for detail in report["details"]:
                    print("  " + json.dumps(detail, ensure_ascii=False))
            return EXIT_OK

        if args.conflicts:
            active = _load_active_scopes(args)
            # Include the candidate itself only when it is an active workstation.
            conflicts = detect_conflicts(active)
            if conflicts:
                print("dor_precheck: BLOCKED conflicts=" + str(len(conflicts)))
                for a, b, scope in conflicts:
                    print(f"  - {a} <-> {b}: 写范围相交于 {scope!r}")
                return EXIT_BLOCKED
            print(f"dor_precheck: PASS conflicts=0 active={sorted(active)}")
            return EXIT_OK

        if not args.task:
            raise PrecheckArgError("--task, --conflicts or --replay is required")

        if args.spec:
            try:
                spec = normalize_spec(json.loads(args.spec))
            except json.JSONDecodeError as exc:
                raise PrecheckArgError(f"--spec is not valid JSON: {exc}") from exc
        else:
            task = load_task_from_catalog(args.task, Path(args.tasks_yaml))
            spec = spec_from_tasks_yaml(task, args.tier)

        results = run_five_checks(spec, repo)
        ok = _print_results(results, spec)
        return EXIT_OK if ok else EXIT_BLOCKED

    except PrecheckArgError as exc:
        print(f"ERROR: {exc}", file=sys.stderr)
        return EXIT_ARG
    except PrecheckIOError as exc:
        print(f"IO ERROR: {exc}", file=sys.stderr)
        return EXIT_IO


if __name__ == "__main__":
    sys.exit(main())
