#!/usr/bin/env python3
"""Tier B client gate: automated real-GUI scenario executor (P-009 / PROC-001).

Authority
---------
* docs/46 (PROC-001 v1.2) section 3.5: tier B = "harness executes scenarios
  automatically + archives screenshots; humans review only gate.json".
* docs/46 section 4.3: evidence/gate.json shape and invariants.
* docs/46 section 5 / section 9 (P-009): one tier-B task runs every scenario
  automatically and archives screenshots.
* docs/44 section 3.3: all three scenario modes must actually operate inside
  the real application window; not_applicable / screenshot-only / CLI-only /
  API-only / IPC-only / launch-only / mock are forbidden.

What this script is
-------------------
An orchestrator for the *already verified* real-machine tool chain:

    pnpm install --offline -> pnpm build -> cargo build --release -> codesign
    -> launch real maestro-desktop -> axctl dump (wait for AXWindow)
    -> axctl press / axctl dump readback -> screencapture -> kill -> gate.json

Build reuse (docs/46 section 3.5).  The desktop crate is its own workspace with
~423 packages, so a private target directory per task means paying a cold
release build every round.  Two rules keep that cost bounded without weakening
the evidence:

* one shared ``CARGO_TARGET_DIR`` for every round on this machine
  (``--cargo-target-dir`` > ``MAESTRO_CARGO_TARGET_DIR`` > ``~/.maestro/cargo-target``),
  so dependency compilation is paid once and cargo's own fingerprinting does the
  incrementality;
* ``--build`` defaults to *auto*: rebuild only when the cached binary is not
  provably the binary for this commit.  The stamp records the commit, the target
  directory and the toolchain probes; a dirty worktree, a newer commit or a
  changed rustc/node invalidates it.  The binary is *always* re-verified against
  ``--head`` via ``strings`` before launch, so a skipped build can never be used
  to test the wrong commit.

It drives the real macOS GUI through AXUIElement (``axctl``) and takes real
window screenshots. It NEVER mocks the client, NEVER calls a CLI/API/IPC in
place of a GUI action, and NEVER degrades to API-only/CLI-only mode: if the
binary or the AX driver is missing it prints a clear error and exits 3.

``axctl`` is compiled on site from the embedded Swift source below (the same
driver verified in P-001..P-012 evidence), unless --axctl points to an existing
executable. The source is embedded here so the harness needs no file outside
its own write scope.

Exit codes: 0 all PASS / 1 scenario FAIL / 2 argument or scenario error /
3 build or environment error. Offline by construction (pnpm --offline).
"""
from __future__ import annotations

import argparse
import importlib.util
import json
import os
import re
import shutil
import subprocess
import sys
import time
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[1]
GATE_RECORD = Path(__file__).resolve().with_name("gate_record.py")

EXIT_OK = 0
EXIT_SCENARIO_FAIL = 1
EXIT_ARGUMENT = 2
EXIT_ENV = 3

ALLOWED_ACTIONS = ("press", "dump_read", "screenshot")
SHA_RE = re.compile(r"^[0-9a-fA-F]{7,64}$")
WINDOW_TOKEN = "AXWindow"

# PROC-001 section 3.5 / docs/44 section 3.3: these are read back from the
# real GUI's Dev/Diagnostics panel. Mock Mode must be DISABLED and the data
# source must be the real Tauri IPC; otherwise we refuse to call it a pass.
RUNTIME_TOKENS = ("Commit", "Data Source", "TAURI_IPC_REAL", "Mock Mode", "DISABLED")
DIAGNOSTICS_BUTTON = "Dev / Diagnostics"

# The Dev/Diagnostics panel renders asynchronously after AXPress. Poll the AX
# dump until these structural labels appear before reading the runtime state.
# Value checks (commit match, Mock Mode=DISABLED) deliberately stay outside the
# readiness predicate in check_runtime_identity so a rendered-but-bad panel
# fails fast instead of being mistaken for "still loading" and polled to
# timeout.
RUNTIME_READY_TOKENS = ("Commit", "Data Source", "Mock Mode")
RUNTIME_POLL_TIMEOUT_S = 15.0
RUNTIME_POLL_INTERVAL_S = 0.5
RUNTIME_POLL_ATTEMPTS = int(RUNTIME_POLL_TIMEOUT_S / RUNTIME_POLL_INTERVAL_S)

# The Dev/Diagnostics AXButton is inserted into the AX tree asynchronously.
# AXPress before it becomes actionable returns rc=3 ELEMENT_NOT_FOUND and is
# otherwise lost, so the panel never opens (BLOCKER-1). Poll for the real
# AXButton (not the transient AXGroup with the same title) and retry AXPress
# on any non-zero return code, all within a bounded timeout.
BUTTON_READY_TIMEOUT_S = 10.0
BUTTON_READY_INTERVAL_S = 0.5
BUTTON_READY_ATTEMPTS = int(BUTTON_READY_TIMEOUT_S / BUTTON_READY_INTERVAL_S)

# docs/46 section 3.5: every round on a machine must share ONE CARGO_TARGET_DIR
# so the ~423-package desktop release build is paid once, not once per task.
CARGO_TARGET_ENV = "MAESTRO_CARGO_TARGET_DIR"
DEFAULT_CARGO_TARGET_DIR = Path.home() / ".maestro" / "cargo-target"
BUILD_STAMP_NAME = ".maestro-build-stamp.json"
# Things that change the produced bytes without changing the source tree: a
# rustc/node upgrade must invalidate a cached binary even at the same commit.
TOOLCHAIN_PROBES = (("rustc", "-vV"), ("node", "--version"))
BUILD_MODES = ("auto", "always", "never")


def _button_visible(dump_text: str) -> bool:
    """True only when the AX dump exposes an actionable AXButton titled
    DIAGNOSTICS_BUTTON. A same-titled AXGroup is not pressable and must not be
    mistaken for a ready button."""
    return any(
        "AXButton" in line and DIAGNOSTICS_BUTTON in line
        for line in dump_text.splitlines()
    )

# Real AXUIElement driver (identical to /tmp/maestro-P-010-evidence/scripts/axctl.swift,
# validated by prior verifiers). Embedded so the harness is self-contained.
AXCTL_SWIFT = r'''import ApplicationServices
import Foundation

// Minimal AXUIElement driver for the real Maestro Desktop Client GUI.
// Usage:
//   axctl dump <pid> [maxDepth]
//   axctl values <pid>
//   axctl find <pid> <needle>
//   axctl press <pid> <title>
//   axctl pressdesc <pid> <description>
//   axctl actions <pid> <title>
//   axctl setvalue <pid> <needle> <value>
//   axctl front <pid>
//   axctl focused <pid>

func esc(_ s: String) -> String {
    var out = ""
    for ch in s {
        switch ch {
        case "\n": out += "\\n"
        case "\r": out += "\\r"
        case "\t": out += "\\t"
        default: out.append(ch)
        }
    }
    return out
}

func str(_ v: CFTypeRef?) -> String {
    guard let v else { return "" }
    if let s = v as? String { return s }
    if let a = v as? [String] { return a.joined(separator: "|") }
    return "\(v)"
}

func attr(_ e: AXUIElement, _ name: String) -> String {
    var v: CFTypeRef?
    let r = AXUIElementCopyAttributeValue(e, name as CFString, &v)
    return r == .success ? str(v) : ""
}

func actions(_ e: AXUIElement) -> [String] {
    var v: CFTypeRef?
    let r = AXUIElementCopyAttributeValue(e, "AXActions" as CFString, &v)
    guard r == .success, let arr = v as? [String] else { return [] }
    return arr
}

func children(_ e: AXUIElement) -> [AXUIElement] {
    var v: CFTypeRef?
    let r = AXUIElementCopyAttributeValue(e, kAXChildrenAttribute as CFString, &v)
    guard r == .success, let arr = v as? [AXUIElement] else { return [] }
    return arr
}

func walk(_ e: AXUIElement, _ depth: Int, _ max: Int, _ out: inout [String]) {
    if depth > max { return }
    let role = attr(e, kAXRoleAttribute)
    let title = attr(e, kAXTitleAttribute)
    let desc = attr(e, kAXDescriptionAttribute)
    let val = attr(e, kAXValueAttribute)
    let help = attr(e, kAXHelpAttribute)
    let ident = attr(e, kAXIdentifierAttribute)
    let acts = actions(e).joined(separator: ",")
    let pad = String(repeating: " ", count: depth * 2)
    out.append("\(pad)\(role) T=[\(esc(title))] D=[\(esc(desc))] V=[\(esc(val))] H=[\(esc(help))] ID=[\(esc(ident))] A=[\(acts)]")
    for c in children(e) { walk(c, depth + 1, max, &out) }
}

func appElement(_ pid: Int32) -> AXUIElement { AXUIElementCreateApplication(pid) }

func windows(_ pid: Int32) -> [AXUIElement] {
    let a = appElement(pid)
    var v: CFTypeRef?
    let r = AXUIElementCopyAttributeValue(a, kAXWindowsAttribute as CFString, &v)
    guard r == .success, let arr = v as? [AXUIElement] else { return [] }
    return arr
}

func allElements(_ pid: Int32, max: Int = 40) -> [AXUIElement] {
    var out: [AXUIElement] = []
    func rec(_ e: AXUIElement, _ d: Int) {
        if d > max { return }
        out.append(e)
        for c in children(e) { rec(c, d + 1) }
    }
    for w in windows(pid) { rec(w, 0) }
    return out
}

func matches(_ e: AXUIElement, _ needle: String) -> Bool {
    let fields = [attr(e, kAXTitleAttribute), attr(e, kAXDescriptionAttribute),
                  attr(e, kAXValueAttribute), attr(e, kAXHelpAttribute), attr(e, kAXIdentifierAttribute)]
    return fields.contains { $0 == needle || ($0.contains(needle) && !needle.isEmpty) }
}

let args = CommandLine.arguments
guard args.count >= 3, let pid = Int32(args[2]) else {
    print("usage: axctl <cmd> <pid> [args]"); exit(2)
}
let cmd = args[1]
switch cmd {
case "dump":
    let max = args.count >= 4 ? Int(args[3]) ?? 40 : 40
    var out: [String] = []
    for w in windows(pid) { walk(w, 0, max, &out) }
    print(out.joined(separator: "\n"))
case "values":
    for e in allElements(pid) {
        let role = attr(e, kAXRoleAttribute)
        let val = attr(e, kAXValueAttribute)
        if !val.isEmpty { print("\(role) V=[\(esc(val))] H=[\(esc(attr(e, kAXHelpAttribute)))] T=[\(esc(attr(e, kAXTitleAttribute)))] D=[\(esc(attr(e, kAXDescriptionAttribute)))]") }
    }
case "find":
    guard args.count >= 4 else { exit(2) }
    let needle = args[3]
    for e in allElements(pid) where matches(e, needle) {
        print("\(attr(e, kAXRoleAttribute)) T=[\(attr(e, kAXTitleAttribute))] D=[\(attr(e, kAXDescriptionAttribute))] V=[\(attr(e, kAXValueAttribute))] H=[\(attr(e, kAXHelpAttribute))] A=[\(actions(e).joined(separator: ","))]")
    }
case "press", "pressdesc":
    guard args.count >= 4 else { exit(2) }
    let needle = args[3]
    let attrName = cmd == "press" ? kAXTitleAttribute : kAXDescriptionAttribute
    var found = 0, ok = 0
    for e in allElements(pid) {
        let v = attr(e, attrName)
        guard v == needle else { continue }
        found += 1
        let r = AXUIElementPerformAction(e, kAXPressAction as CFString)
        if r == .success { ok += 1 }
        print("PRESS[\(needle)] result=\(r.rawValue)")
    }
    if found == 0 { print("ELEMENT_NOT_FOUND: \(needle)"); exit(3) }
    exit(ok > 0 ? 0 : 1)
case "actions":
    guard args.count >= 4 else { exit(2) }
    let needle = args[3]
    for e in allElements(pid) where attr(e, kAXTitleAttribute) == needle {
        print("T=[\(needle)] A=[\(actions(e).joined(separator: ","))]")
    }
case "setvalue":
    guard args.count >= 5 else { exit(2) }
    let needle = args[3], value = args[4]
    var found = 0, ok = 0
    for e in allElements(pid) where attr(e, kAXTitleAttribute) == needle || attr(e, kAXDescriptionAttribute) == needle {
        found += 1
        let r = AXUIElementSetAttributeValue(e, kAXValueAttribute as CFString, value as CFString)
        if r == .success { ok += 1 }
        print("SETVALUE[\(needle)]=\(value) result=\(r.rawValue)")
    }
    if found == 0 { print("ELEMENT_NOT_FOUND: \(needle)"); exit(3) }
    exit(ok > 0 ? 0 : 1)
case "front":
    let r = AXUIElementSetAttributeValue(appElement(pid), kAXFrontmostAttribute as CFString, kCFBooleanTrue)
    print("FRONT result=\(r.rawValue)")
    exit(r == .success ? 0 : 1)
case "focused":
    // AX readback of the focused UI element (used by REQ-V2-24 keyboard checks).
    var v: CFTypeRef?
    let r = AXUIElementCopyAttributeValue(appElement(pid), kAXFocusedUIElementAttribute as CFString, &v)
    guard r == .success, let raw = v, CFGetTypeID(raw) == AXUIElementGetTypeID() else {
        print("FOCUSED_ERR result=\(r.rawValue)")
        exit(1)
    }
    let el = raw as! AXUIElement
    print("\(attr(el, kAXRoleAttribute)) T=[\(esc(attr(el, kAXTitleAttribute)))] D=[\(esc(attr(el, kAXDescriptionAttribute)))] V=[\(esc(attr(el, kAXValueAttribute)))] H=[\(esc(attr(el, kAXHelpAttribute)))]")
    exit(0)
default:
    print("unknown cmd \(cmd)"); exit(2)
}
'''


class ScenarioError(Exception):
    """Malformed scenario file or CLI inputs (exit 2)."""


class HarnessEnvError(Exception):
    """Missing binary/AX driver, failed build, or failed real-client identity (exit 3)."""


# --------------------------------------------------------------------------- #
# scenario parsing / validation
# --------------------------------------------------------------------------- #
def validate_scenario(data: Any) -> list[str]:
    """Return every scenario-schema violation (empty list means valid)."""
    errors: list[str] = []
    if not isinstance(data, dict):
        return ["scenario root must be a mapping"]

    scenario_id = data.get("scenario_id")
    if not isinstance(scenario_id, str) or not scenario_id.strip():
        errors.append("scenario_id must be a non-empty string")

    task_id = data.get("task_id")
    if task_id is not None and (not isinstance(task_id, str) or not task_id.strip()):
        errors.append("task_id must be a non-empty string when present")

    app_commit = data.get("app_commit")
    if app_commit is not None and (not isinstance(app_commit, str) or not SHA_RE.fullmatch(app_commit)):
        errors.append("app_commit must be a 7-64 char hex sha when present")

    mode = data.get("mode")
    if mode is not None and not isinstance(mode, str):
        errors.append("mode must be a string when present")

    steps = data.get("steps")
    if not isinstance(steps, list) or not steps:
        errors.append("steps must be a non-empty list")
    else:
        for index, step in enumerate(steps):
            prefix = f"steps[{index}]"
            if not isinstance(step, dict):
                errors.append(f"{prefix} must be a mapping")
                continue
            action = step.get("action")
            if action not in ALLOWED_ACTIONS:
                errors.append(f"{prefix}.action must be one of {', '.join(ALLOWED_ACTIONS)}")
            target = step.get("target", "")
            if not isinstance(target, str):
                errors.append(f"{prefix}.target must be a string")
            elif action in ("press", "screenshot") and not target.strip():
                errors.append(f"{prefix}.target must be non-empty for action={action!r}")
            expect = step.get("expect_contains", [])
            if not isinstance(expect, list) or any(
                not isinstance(item, str) or not item for item in expect
            ):
                errors.append(f"{prefix}.expect_contains must be a list of non-empty strings")
    return errors


def load_scenario(path: str | Path) -> dict[str, Any]:
    """Load and validate a JSON or YAML scenario. No new dependency: PyYAML is
    the repo's existing pinned test dependency; JSON always works standalone."""
    scenario_path = Path(path)
    if not scenario_path.is_file():
        raise ScenarioError(f"scenario file does not exist: {scenario_path}")
    try:
        text = scenario_path.read_text(encoding="utf-8")
    except OSError as exc:
        raise ScenarioError(f"cannot read scenario {scenario_path}: {exc}") from exc

    suffix = scenario_path.suffix.lower()
    if suffix == ".json":
        try:
            data: Any = json.loads(text)
        except json.JSONDecodeError as exc:
            raise ScenarioError(f"invalid JSON scenario {scenario_path}: {exc}") from exc
    elif suffix in (".yaml", ".yml"):
        try:
            import yaml  # existing pinned dependency (PyYAML 6.0.4)
        except ImportError as exc:
            raise ScenarioError(
                "YAML scenarios need the repo's existing PyYAML dependency; "
                "use a .json scenario instead"
            ) from exc
        try:
            data = yaml.safe_load(text)
        except Exception as exc:  # yaml.YAMLError and friends
            raise ScenarioError(f"invalid YAML scenario {scenario_path}: {exc}") from exc
    else:
        raise ScenarioError(f"unsupported scenario extension {suffix!r}; use .json or .yaml")

    problems = validate_scenario(data)
    if problems:
        raise ScenarioError("invalid scenario:\n  - " + "\n  - ".join(problems))
    return data


def sha_agree(left: str | None, right: str | None) -> bool:
    """True when two (possibly short) commit ids refer to the same build."""
    if not left or not right:
        return True
    a, b = left.lower(), right.lower()
    return a.startswith(b) or b.startswith(a)


# --------------------------------------------------------------------------- #
# runner abstraction (real subprocess vs injected FakeRunner in tests)
# --------------------------------------------------------------------------- #
class Runner:
    """Real filesystem/subprocess boundary. Every external effect goes through
    this class so tests can inject a FakeRunner and assert exact call order."""

    def run(
        self,
        cmd: list[str],
        cwd: str | None = None,
        env: dict[str, str] | None = None,
    ) -> subprocess.CompletedProcess[str]:
        merged = None
        if env:
            merged = {**os.environ, **env}
        try:
            return subprocess.run(cmd, cwd=cwd, capture_output=True, text=True, env=merged)
        except OSError as exc:
            raise HarnessEnvError(f"cannot execute {cmd[0]!r}: {exc}") from exc

    def popen(
        self,
        cmd: list[str],
        cwd: str | None = None,
        stdout_path: str | None = None,
        stderr_path: str | None = None,
    ) -> subprocess.Popen[bytes]:
        out = open(stdout_path, "ab") if stdout_path else subprocess.DEVNULL
        err = open(stderr_path, "ab") if stderr_path else subprocess.DEVNULL
        try:
            return subprocess.Popen(cmd, cwd=cwd, stdout=out, stderr=err)
        except OSError as exc:
            raise HarnessEnvError(f"cannot launch {cmd[0]!r}: {exc}") from exc

    def exists(self, path: str | Path) -> bool:
        return Path(path).exists()

    def is_executable(self, path: str | Path) -> bool:
        return os.access(path, os.X_OK)

    def which(self, name: str) -> str | None:
        return shutil.which(name)

    def makedirs(self, path: str | Path) -> None:
        Path(path).mkdir(parents=True, exist_ok=True)

    def write_text(self, path: str | Path, text: str) -> None:
        Path(path).write_text(text, encoding="utf-8")

    def read_text(self, path: str | Path) -> str | None:
        try:
            return Path(path).read_text(encoding="utf-8")
        except OSError:
            return None

    def size(self, path: str | Path) -> int:
        try:
            return Path(path).stat().st_size
        except OSError:
            return 0

    def sleep(self, seconds: float) -> None:
        time.sleep(seconds)


_AUTO = object()  # sentinel: auto-load gate_record.py unless explicitly injected


def load_gate_module() -> Any | None:
    """Import scripts/gate_record.py in-process (no subprocess/network)."""
    if not GATE_RECORD.is_file():
        return None
    spec = importlib.util.spec_from_file_location("client_harness_gate_record", GATE_RECORD)
    if spec is None or spec.loader is None:
        return None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


# --------------------------------------------------------------------------- #
# plan (used by --dry-run; must not touch filesystem or processes)
# --------------------------------------------------------------------------- #
def normalise_target_dir(target_dir: Path | str | None) -> Path:
    base = Path(target_dir) if target_dir else DEFAULT_CARGO_TARGET_DIR
    return base.expanduser()


def resolve_cargo_target_dir(args: argparse.Namespace) -> Path:
    """One shared target dir per machine (docs/46 section 3.5).

    Precedence: ``--cargo-target-dir`` > ``$MAESTRO_CARGO_TARGET_DIR`` >
    ``~/.maestro/cargo-target``. A per-task directory is what caused a cold
    ~423-package release build on every verification round.
    """
    explicit = getattr(args, "cargo_target_dir", None)
    if explicit:
        return normalise_target_dir(explicit)
    env = os.environ.get(CARGO_TARGET_ENV)
    if env:
        return normalise_target_dir(env)
    return normalise_target_dir(None)


def binary_path(target_dir: Path | str | None = None) -> Path:
    return normalise_target_dir(target_dir) / "release" / "maestro-desktop"


def build_stamp_path(target_dir: Path | str | None = None) -> Path:
    return normalise_target_dir(target_dir) / "release" / BUILD_STAMP_NAME


def toolchain_fingerprint(runner: Runner) -> dict[str, str]:
    """Versions that change the produced bytes without touching the source tree."""
    fingerprint: dict[str, str] = {}
    for probe in TOOLCHAIN_PROBES:
        result = runner.run(list(probe))
        lines = [line.strip() for line in (result.stdout or "").splitlines() if line.strip()]
        fingerprint[probe[0]] = lines[0] if lines else f"unavailable(exit {result.returncode})"
    return fingerprint


def _status_path(line: str) -> str:
    """Path portion of one ``git status --porcelain`` line."""
    body = line[3:] if len(line) > 3 else ""
    if " -> " in body:  # renames read "R  old -> new"
        body = body.split(" -> ", 1)[1]
    return body.strip().strip('"')


def dirty_paths(
    status_stdout: str,
    root: Path,
    ignore_paths: Any = (),
) -> list[str]:
    """Dirty paths that are *not* this round's own output.

    The harness writes gate.json / screenshots / logs into its evidence dir, so a
    plain "is the worktree clean?" test would make ``--build auto`` rebuild on
    every round forever — the exact cost this switch exists to remove. Paths
    under ``ignore_paths`` are outputs of the run, not edits to the source.
    """
    ignored: list[str] = []
    for entry in ignore_paths:
        candidate = Path(entry)
        try:
            relative = candidate.resolve().relative_to(root.resolve())
        except (ValueError, OSError):
            continue  # output outside the repo cannot dirty it
        text = relative.as_posix()
        if text not in ("", "."):
            ignored.append(text)

    dirty: list[str] = []
    for line in (status_stdout or "").splitlines():
        if not line.strip():
            continue
        path = _status_path(line).rstrip("/")
        if any(
            path == entry or path.startswith(entry + "/") or entry.startswith(path + "/")
            for entry in ignored
        ):
            continue
        dirty.append(path)
    return dirty


def build_freshness(
    runner: Runner,
    root: Path,
    head: str,
    target_dir: Path | str | None = None,
    ignore_paths: Any = (),
) -> tuple[bool, list[str], dict[str, Any] | None]:
    """Can the cached binary be proven to be the build of ``head``?

    Returns ``(fresh, reasons, stamp)``. Anything short of provable freshness is
    a rebuild: a wrong binary silently reused would poison the evidence chain.
    """
    reasons: list[str] = []
    binary = binary_path(target_dir)
    if not runner.exists(str(binary)):
        reasons.append(f"binary missing: {binary}")

    stamp: dict[str, Any] | None = None
    stamp_path = build_stamp_path(target_dir)
    stamp_text = runner.read_text(str(stamp_path))
    if not stamp_text:
        reasons.append(f"build stamp missing: {stamp_path}")
    else:
        try:
            stamp = json.loads(stamp_text)
        except json.JSONDecodeError:
            reasons.append(f"build stamp is not valid JSON: {stamp_path}")

    if stamp is not None:
        stamped = stamp.get("commit")
        if not stamped or not sha_agree(stamped, head):
            reasons.append(f"stamp commit {stamped!r} does not match head {head}")
        if stamp.get("cargo_target_dir") != str(normalise_target_dir(target_dir)):
            reasons.append("stamp was produced with a different CARGO_TARGET_DIR")
        if stamp.get("toolchain") != toolchain_fingerprint(runner):
            reasons.append("rustc/node changed since the cached build")

    status = runner.run(["git", "status", "--porcelain", "--untracked-files=all"], cwd=str(root))
    if status.returncode != 0:
        reasons.append("cannot read git status; refusing to trust the cached binary")
    else:
        dirty = dirty_paths(status.stdout, root, ignore_paths)
        if dirty:
            shown = ", ".join(dirty[:5]) + (f" (+{len(dirty) - 5})" if len(dirty) > 5 else "")
            reasons.append(f"worktree has uncommitted changes: {shown}")

    return (not reasons, reasons, stamp)


def build_commands(root: Path, target_dir: Path | str | None = None) -> list[dict[str, Any]]:
    binary = binary_path(target_dir)
    target = normalise_target_dir(target_dir)
    return [
        {
            "name": "frontend-install",
            "cmd": ["pnpm", "install", "--offline", "--frozen-lockfile"],
            "cwd": str(root / "src"),
            "env": {},
        },
        {"name": "frontend-build", "cmd": ["pnpm", "build"], "cwd": str(root / "src"), "env": {}},
        {
            "name": "desktop-build",
            "cmd": [
                "cargo", "build", "--release", "--manifest-path",
                "src-tauri/desktop/Cargo.toml",
            ],
            "cwd": str(root),
            "env": {"CARGO_TARGET_DIR": str(target)},
        },
        {
            "name": "codesign",
            "cmd": ["codesign", "--force", "--deep", "--sign", "-", str(binary)],
            "cwd": str(root),
            "env": {},
        },
    ]


def build_plan(scenario: dict[str, Any], args: argparse.Namespace) -> dict[str, Any]:
    """Describe exactly what a non-dry run would do. Pure function."""
    root = Path(args.root)
    evidence = Path(args.evidence_dir) if args.evidence_dir else root / "evidence" / "client_harness" / scenario["scenario_id"]
    steps: list[dict[str, Any]] = []
    for index, step in enumerate(scenario["steps"], 1):
        action = step["action"]
        target = step.get("target", "")
        entry: dict[str, Any] = {"index": index, "action": action, "target": target}
        if action == "press":
            entry["command"] = ["axctl", "press", "<pid>", target]
        elif action == "dump_read":
            entry["command"] = ["axctl", "dump", "<pid>", "50"]
        else:
            entry["command"] = ["screencapture", "-x", str(evidence / "screenshots" / Path(target).name)]
        entry["expect_contains"] = step.get("expect_contains", [])
        steps.append(entry)
    return {
        "scenario_id": scenario["scenario_id"],
        "task_id": scenario.get("task_id") or "TASK-P009-HARNESS",
        "app_commit": scenario.get("app_commit"),
        "mode": scenario.get("mode"),
        "head": args.head or scenario.get("app_commit") or "<git rev-parse HEAD>",
        "root": str(root),
        "evidence_dir": str(evidence),
        "build": {
            "enabled": build_mode(args) != "never",
            "mode": build_mode(args),
            "cargo_target_dir": str(resolve_cargo_target_dir(args)),
            "commands": build_commands(root, resolve_cargo_target_dir(args))
            if build_mode(args) != "never"
            else [],
        },
        "axctl": {"source": args.axctl or "embedded Swift compiled on site via swiftc"},
        "launch": {"binary": str(binary_path(resolve_cargo_target_dir(args))), "wait_for": WINDOW_TOKEN},
        "runtime_checks": {
            "tokens": list(RUNTIME_TOKENS),
            "press": DIAGNOSTICS_BUTTON,
            "commit_must_match_head": True,
        },
        "steps": steps,
        "cleanup": {"terminate": True, "pgrep_residual_check": "maestro-desktop"},
        "gate": {
            "path": str(evidence / "gate.json"),
            "method": "real_client_operation",
            "fields": ["verdict", "scenarios", "screenshots"],
            "validation": "gate_record.py when available",
        },
        "guarantee": "real GUI only; no mock / API-only / CLI-only fallback; missing tool => exit 3",
    }


def print_plan(plan: dict[str, Any]) -> None:
    lines = [
        "Tier B client harness plan (dry-run; no build, no process, no files written)",
        f"  scenario: {plan['scenario_id']}  task={plan['task_id']}  mode={plan['mode']}",
        f"  head: {plan['head']}  app_commit={plan['app_commit']}",
        f"  root: {plan['root']}",
        f"  evidence_dir: {plan['evidence_dir']}",
        f"  build: mode={plan['build']['mode']} "
        f"cargo_target_dir={plan['build']['cargo_target_dir']}",
    ]
    for command in plan["build"]["commands"]:
        env = command.get("env") or {}
        suffix = ("  env=" + " ".join(f"{k}={v}" for k, v in env.items())) if env else ""
        lines.append(f"    - {' '.join(command['cmd'])}  (cwd={command['cwd']}){suffix}")
    if plan["build"]["mode"] == "auto":
        lines.append("    * auto: rebuild only if the cached binary is not provably this commit")
    lines.append(f"  axctl: {plan['axctl']['source']}")
    lines.append(f"  launch: {plan['launch']['binary']} (wait for {plan['launch']['wait_for']})")
    lines.append(
        f"  runtime checks: press '{plan['runtime_checks']['press']}', "
        + ", ".join(plan["runtime_checks"]["tokens"])
        + "; commit must match head"
    )
    lines.append("  steps:")
    for step in plan["steps"]:
        lines.append(
            f"    {step['index']}. {step['action']} target={step['target']!r} "
            f"expect={step['expect_contains']} via {' '.join(step['command'])}"
        )
    lines.append("  cleanup: terminate process + pgrep residual check")
    lines.append(f"  gate: {plan['gate']['path']} ({plan['gate']['method']}: verdict/scenarios/screenshots)")
    lines.append(f"  guarantee: {plan['guarantee']}")
    print("\n".join(lines))


# --------------------------------------------------------------------------- #
# orchestration
# --------------------------------------------------------------------------- #
def prepare_axctl(runner: Runner, args: argparse.Namespace, evidence: Path) -> tuple[str, str]:
    """Return (axctl path, source description). Refuse to invent a mock driver."""
    if args.axctl:
        if not runner.exists(args.axctl) or not runner.is_executable(args.axctl):
            raise HarnessEnvError(
                f"--axctl {args.axctl!r} is missing or not executable; "
                "harness will not degrade to a mock/API-only driver"
            )
        return str(args.axctl), "external (--axctl)"

    swiftc = runner.which("swiftc")
    if not swiftc:
        raise HarnessEnvError(
            "swiftc not found; cannot compile the embedded AXUIElement driver; "
            "harness will not degrade to a mock/API-only/CLI-only client"
        )
    tools = evidence / "tools"
    runner.makedirs(tools)
    source = tools / "axctl.swift"
    target = tools / "axctl"
    runner.write_text(source, AXCTL_SWIFT)
    result = runner.run([swiftc, "-O", str(source), "-o", str(target)])
    if result.returncode != 0:
        raise HarnessEnvError(f"axctl compile failed (exit {result.returncode}): {result.stderr[-2000:]}")
    if not runner.exists(target) or not runner.is_executable(target):
        raise HarnessEnvError(f"compiled axctl is missing or not executable: {target}")
    return str(target), "embedded Swift compiled on site via swiftc"


def resolve_head(runner: Runner, scenario: dict[str, Any], args: argparse.Namespace) -> str:
    head = args.head or scenario.get("app_commit")
    if head:
        return head
    result = runner.run(["git", "rev-parse", "HEAD"], cwd=str(args.root))
    resolved = result.stdout.strip()
    if result.returncode != 0 or not SHA_RE.fullmatch(resolved):
        raise HarnessEnvError("cannot resolve pr head sha; pass --head or scenario.app_commit")
    return resolved


def verify_embedded_commit(runner: Runner, binary: Path, head: str) -> None:
    """The binary embeds its build commit via build.rs; it must match --head."""
    result = runner.run(["strings", str(binary)])
    if head.lower() not in result.stdout.lower():
        raise HarnessEnvError(
            f"binary {binary} does not embed commit {head}; refusing to test a mismatched build"
        )


def check_runtime_identity(dump_text: str, head: str) -> list[str]:
    """Read back the real GUI's Dev/Diagnostics panel; no mock is acceptable."""
    problems = [f"missing runtime token {token!r}" for token in RUNTIME_TOKENS if token not in dump_text]
    if head.lower() not in dump_text.lower():
        problems.append(f"GUI Commit does not match head {head}")
    if "Mock Mode" in dump_text and "ENABLED" in dump_text and "DISABLED" not in dump_text:
        problems.append("GUI reports Mock Mode=ENABLED (mock forbidden for Tier B gate)")
    return problems


def run_build(
    runner: Runner,
    root: Path,
    evidence: Path,
    report: dict[str, Any],
    target_dir: Path | str | None = None,
) -> None:
    logs = evidence / "logs"
    runner.makedirs(logs)
    for command in build_commands(root, target_dir):
        result = runner.run(command["cmd"], cwd=command["cwd"], env=command.get("env"))
        entry = {
            "name": command["name"],
            "cmd": command["cmd"],
            "env": command.get("env") or {},
            "exit": result.returncode,
            "stdout_tail": result.stdout[-4000:],
            "stderr_tail": result.stderr[-4000:],
        }
        report["build"].append(entry)
        runner.write_text(logs / f"{command['name']}.log", result.stdout + result.stderr)
        if result.returncode != 0:
            raise HarnessEnvError(
                f"build step {command['name']} failed (exit {result.returncode})"
            )
    # Written only after every step succeeded: a failed build must never leave a
    # stamp behind, or the next round would skip building and test a stale binary.
    stamp = {
        "commit": report.get("head"),
        "cargo_target_dir": str(normalise_target_dir(target_dir)),
        "toolchain": toolchain_fingerprint(runner),
    }
    runner.write_text(build_stamp_path(target_dir), json.dumps(stamp, ensure_ascii=False, indent=2) + "\n")
    report["build_stamp"] = stamp


def launch_client(
    runner: Runner,
    binary: Path,
    axctl: str,
    root: Path,
    evidence: Path,
    head: str,
    report: dict[str, Any],
    process_holder: dict[str, Any] | None = None,
) -> Any:
    logs = evidence / "logs"
    runner.makedirs(logs)
    stdout_log = logs / "client-stdout.log"
    stderr_log = logs / "client-stderr.log"
    process = runner.popen(
        [str(binary)],
        cwd=str(root),
        stdout_path=str(stdout_log),
        stderr_path=str(stderr_log),
    )
    # Register the live process with the caller *before* any later failure
    # (window wait / runtime readback) can raise, so run_harness's finally can
    # always reap it. Without this the handle is lost on the exception path.
    if process_holder is not None:
        process_holder["process"] = process
    report["launch"] = {"pid": process.pid, "binary": str(binary), "stdout_log": str(stdout_log), "stderr_log": str(stderr_log)}
    runner.write_text(logs / "client-pid.txt", f"{process.pid}\n")

    window_dump = ""
    for _ in range(90):  # 90 * 0.5s = 45s
        result = runner.run([axctl, "dump", str(process.pid)])
        if result.returncode == 0 and WINDOW_TOKEN in result.stdout:
            window_dump = result.stdout
            break
        runner.sleep(0.5)
    if not window_dump:
        raise HarnessEnvError("real client window did not appear within 45s (axctl dump)")
    report["launch"]["window_dump_head"] = window_dump[:2000]

    # Bring the real window to front first.
    runner.run([axctl, "front", str(process.pid)])

    # BLOCKER-1: the Dev/Diagnostics AXButton appears in the AX tree late.
    # Pressing it before it is actionable returns rc=3 ELEMENT_NOT_FOUND and is
    # silently lost, so the panel never opens. Poll the AX dump (no fixed
    # sleep) until the real AXButton is visible, then AXPress it; any non-zero
    # press rc is retried after re-confirming the button is still visible, and
    # continuous failure is raised instead of being ignored.
    button_ready = False
    last_button_dump = ""
    last_press_rc: int | None = None
    for attempt in range(BUTTON_READY_ATTEMPTS):
        dump = runner.run([axctl, "dump", str(process.pid), "50"])
        last_button_dump = dump.stdout
        if dump.returncode == 0 and _button_visible(dump.stdout):
            press = runner.run([axctl, "press", str(process.pid), DIAGNOSTICS_BUTTON])
            if press.returncode == 0:
                button_ready = True
                break
            last_press_rc = press.returncode
        if attempt + 1 < BUTTON_READY_ATTEMPTS:
            runner.sleep(BUTTON_READY_INTERVAL_S)
    if not button_ready:
        tail = last_button_dump[-2000:]
        report["diagnostics_button"] = {
            "title": DIAGNOSTICS_BUTTON,
            "last_press_rc": last_press_rc,
            "last_dump_tail": tail,
        }
        raise HarnessEnvError(
            f"diagnostics button {DIAGNOSTICS_BUTTON!r} not pressable within "
            f"{BUTTON_READY_TIMEOUT_S:g}s (last press rc={last_press_rc}); "
            f"last dump: {tail!r}"
        )

    # The panel renders asynchronously after AXPress. Poll the dump (no fixed
    # sleep) until the runtime labels are actually present before judging the
    # readback.
    runtime: Any = None
    rendered = False
    for attempt in range(RUNTIME_POLL_ATTEMPTS):
        runtime = runner.run([axctl, "dump", str(process.pid), "50"])
        rendered = (
            runtime.returncode == 0
            and all(token in runtime.stdout for token in RUNTIME_READY_TOKENS)
        )
        if rendered:
            break
        if attempt + 1 < RUNTIME_POLL_ATTEMPTS:
            runner.sleep(RUNTIME_POLL_INTERVAL_S)
    if not rendered:
        last = runtime.stdout[-2000:] if runtime is not None else ""
        report["runtime_readback"] = {
            "exit": runtime.returncode if runtime is not None else None,
            "problems": ["runtime readback timed out waiting for Dev/Diagnostics panel"],
            "dump_tail": last,
        }
        raise HarnessEnvError(
            f"runtime readback timed out after {RUNTIME_POLL_TIMEOUT_S:g}s waiting for "
            f"tokens {', '.join(RUNTIME_READY_TOKENS)}; last dump: {last!r}"
        )
    report["runtime_readback"] = {
        "exit": runtime.returncode,
        "problems": [],
        "dump_tail": runtime.stdout[-4000:],
    }
    problems = check_runtime_identity(runtime.stdout, head)
    if problems:
        report["runtime_readback"]["problems"] = problems
        raise HarnessEnvError("real-client identity check failed: " + "; ".join(problems))
    return process


def execute_steps(
    runner: Runner,
    scenario: dict[str, Any],
    axctl: str,
    pid: int,
    evidence: Path,
) -> tuple[list[dict[str, Any]], list[str]]:
    screenshots_dir = evidence / "screenshots"
    results: list[dict[str, Any]] = []
    screenshots: list[str] = []
    for index, step in enumerate(scenario["steps"], 1):
        action = step["action"]
        target = step.get("target", "")
        expect = step.get("expect_contains", [])
        record: dict[str, Any] = {
            "index": index,
            "action": action,
            "target": target,
            "expect_contains": expect,
        }
        if action == "press":
            result = runner.run([axctl, "press", str(pid), target])
            record["exit"] = result.returncode
            record["stdout_tail"] = result.stdout[-2000:]
            record["verdict"] = "PASS" if result.returncode == 0 else "FAIL"
        elif action == "dump_read":
            result = runner.run([axctl, "dump", str(pid), "50"])
            missing = [token for token in expect if token not in result.stdout]
            if target and target not in result.stdout:
                missing.append(target)
            record["exit"] = result.returncode
            record["missing"] = missing
            record["dump_tail"] = result.stdout[-2000:]
            record["verdict"] = "PASS" if result.returncode == 0 and not missing else "FAIL"
        else:  # screenshot — real screencapture of the live window/desktop
            runner.makedirs(screenshots_dir)
            name = Path(target).name
            destination = screenshots_dir / name
            result = runner.run(["screencapture", "-x", str(destination)])
            relative = f"screenshots/{name}"
            record["exit"] = result.returncode
            record["screenshot"] = relative
            record["bytes"] = runner.size(destination)
            record["verdict"] = (
                "PASS" if result.returncode == 0 and record["bytes"] > 0 else "FAIL"
            )
            if record["verdict"] == "PASS":
                screenshots.append(relative)
        results.append(record)
    return results, screenshots


def cleanup_process(runner: Runner, process: Any, binary: Path) -> dict[str, Any]:
    info: dict[str, Any] = {"started": process is not None, "residual": False}
    if process is not None:
        if process.poll() is None:
            process.terminate()
            for _ in range(10):
                if process.poll() is not None:
                    break
                runner.sleep(0.2)
            if process.poll() is None:
                process.kill()
                process.wait()
        info["exit_code"] = process.poll()
    check = runner.run(["pgrep", "-fl", "maestro-desktop"])
    residue = [
        line for line in check.stdout.splitlines()
        if str(binary) in line or (process is not None and str(process.pid) in line)
    ]
    info["residual"] = bool(residue)
    info["residual_lines"] = residue
    return info


def archive_gate(
    runner: Runner,
    scenario: dict[str, Any],
    head: str,
    fingerprint: str,
    steps: list[dict[str, Any]],
    screenshots: list[str],
    verdict: str,
    evidence: Path,
    gate_module: Any | None,
) -> tuple[dict[str, Any], list[str] | None]:
    record: dict[str, Any] = {
        "task_id": scenario.get("task_id") or "TASK-P009-HARNESS",
        "pr_head_sha": head,
        "fingerprint": fingerprint,
        "gates": [
            {
                "method": "real_client_operation",
                "verdict": verdict,
                "scenarios": [scenario["scenario_id"]],
                "screenshots": screenshots,
            }
        ],
    }
    validation: list[str] | None = None
    if gate_module is not None:
        try:
            validation = gate_module.validate_record(
                record,
                current_fp=fingerprint,
                required_methods=("real_client_operation",),
                expected_head=head,
            )
        except Exception as exc:  # defensive: gate_record.py changed shape
            validation = [f"gate_record validation raised {type(exc).__name__}: {exc}"]
    runner.write_text(evidence / "gate.json", json.dumps(record, ensure_ascii=False, indent=2) + "\n")
    return record, validation


def build_mode(args: argparse.Namespace) -> str:
    """``--build`` -> always, ``--no-build`` -> never, absent -> auto."""
    explicit = getattr(args, "build", None)
    if explicit is True:
        return "always"
    if explicit is False:
        return "never"
    return "auto"


def run_harness(
    args: argparse.Namespace,
    *,
    runner: Runner | None = None,
    scenario: dict[str, Any] | None = None,
    gate_module: Any = _AUTO,
    fingerprint: str | None = None,
) -> dict[str, Any]:
    """Execute the full pipeline and return a machine-readable report."""
    active_runner = runner or Runner()
    active_scenario = scenario if scenario is not None else load_scenario(args.scenario)
    root = Path(args.root)
    evidence = Path(args.evidence_dir)
    started_at = time.perf_counter()
    report: dict[str, Any] = {
        "scenario_id": active_scenario["scenario_id"],
        "task_id": active_scenario.get("task_id") or "TASK-P009-HARNESS",
        "head": None,
        "build": [],
        "build_decision": {},
        "cargo_target_dir": None,
        "timings": {},
        "launch": {},
        "runtime_readback": {},
        "steps": [],
        "screenshots": [],
        "cleanup": {},
        "gate": {},
        "gate_validation": None,
        "environment_error": None,
        "exit_code": EXIT_OK,
    }
    module = load_gate_module() if gate_module is _AUTO else gate_module
    # launch_client registers the Popen here *immediately* after popen, so the
    # finally block can reap it even when launch/identity checks raise.
    process_holder: dict[str, Any] = {"process": None}

    try:
        if module is None:
            raise HarnessEnvError(
                "scripts/gate_record.py is unavailable; cannot compute the PROC-001 input fingerprint"
            )
        head = resolve_head(active_runner, active_scenario, args)
        report["head"] = head

        mode = build_mode(args)
        target_dir = resolve_cargo_target_dir(args)
        report["cargo_target_dir"] = str(target_dir)
        decision: dict[str, Any] = {
            "mode": mode,
            "cargo_target_dir": str(target_dir),
            "ran": False,
            "fresh": None,
            "reasons": [],
        }
        if mode == "never":
            decision["reasons"] = ["--no-build: cached binary used as-is"]
        else:
            fresh, reasons, stamp = build_freshness(
                active_runner, root, head, target_dir, ignore_paths=(evidence,)
            )
            decision["fresh"] = fresh
            decision["reasons"] = reasons
            decision["stamp"] = stamp
            if mode == "always" or not fresh:
                build_started = time.perf_counter()
                run_build(active_runner, root, evidence, report, target_dir)
                report["timings"]["build_seconds"] = round(time.perf_counter() - build_started, 2)
                decision["ran"] = True
        report["build_decision"] = decision

        binary = binary_path(target_dir)
        if not active_runner.exists(str(binary)):
            raise HarnessEnvError(f"real client binary not found: {binary} (build may have failed)")
        # Even when the build was skipped, the binary must embed this commit.
        verify_embedded_commit(active_runner, binary, head)

        axctl, axctl_source = prepare_axctl(active_runner, args, evidence)
        report["axctl"] = axctl_source

        launch_started = time.perf_counter()
        launch_client(
            active_runner, binary, axctl, root, evidence, head, report,
            process_holder=process_holder,
        )
        report["timings"]["launch_seconds"] = round(time.perf_counter() - launch_started, 2)
        process = process_holder["process"]
        steps_started = time.perf_counter()
        steps, screenshots = execute_steps(active_runner, active_scenario, axctl, process.pid, evidence)
        report["timings"]["steps_seconds"] = round(time.perf_counter() - steps_started, 2)
        report["steps"] = steps
        report["screenshots"] = screenshots
    except HarnessEnvError as exc:
        report["environment_error"] = str(exc)
    except Exception as exc:  # any unexpected failure still reaches finally and reaps the process
        report["environment_error"] = f"{type(exc).__name__}: {exc}"
    finally:
        try:
            report["cleanup"] = cleanup_process(
                active_runner, process_holder["process"], binary_path(report.get("cargo_target_dir"))
            )
            if report["cleanup"]["residual"]:
                residual_error = (
                    "client process residue after cleanup: "
                    + ", ".join(report["cleanup"]["residual_lines"])
                )
                if report["environment_error"]:
                    report["environment_error"] += "; " + residual_error
                else:
                    report["environment_error"] = residual_error
        except Exception as exc:  # cleanup must never mask the real result
            report["cleanup"] = {"error": f"{type(exc).__name__}: {exc}"}

    if report["environment_error"]:
        report["exit_code"] = EXIT_ENV
    elif any(step["verdict"] != "PASS" for step in report["steps"]):
        report["exit_code"] = EXIT_SCENARIO_FAIL

    report["timings"]["total_seconds"] = round(time.perf_counter() - started_at, 2)

    # Gate archive is meaningful only after a real client operation was attempted.
    if report["exit_code"] in (EXIT_OK, EXIT_SCENARIO_FAIL):
        try:
            fp = fingerprint or module.compute_fingerprint(root)
            verdict = "PASS" if report["exit_code"] == EXIT_OK else "FAIL"
            record, validation = archive_gate(
                active_runner,
                active_scenario,
                report["head"],
                fp,
                report["steps"],
                report["screenshots"],
                verdict,
                evidence,
                module,
            )
            report["gate"] = record
            report["gate_validation"] = validation
            if validation:
                report["environment_error"] = "gate_record validation failed: " + "; ".join(validation)
                report["exit_code"] = EXIT_ENV
            report["harness_report_path"] = str(evidence / "harness-report.json")
            active_runner.write_text(
                evidence / "harness-report.json",
                json.dumps(report, ensure_ascii=False, indent=2) + "\n",
            )
        except Exception as exc:
            report["environment_error"] = f"gate archive failed: {type(exc).__name__}: {exc}"
            report["exit_code"] = EXIT_ENV

    return report


def print_report(report: dict[str, Any]) -> None:
    print(f"Tier B client harness: scenario={report['scenario_id']} head={report['head']}")
    for step in report["steps"]:
        print(f"  [{step['verdict']}] {step['index']}. {step['action']} target={step['target']!r}")
        if step.get("missing"):
            print(f"         missing={step['missing']}")
    if report.get("gate"):
        gate = report["gate"]["gates"][0]
        print(f"  gate: {gate['method']}={gate['verdict']} scenarios={gate['scenarios']} screenshots={gate['screenshots']}")
    if report.get("gate_validation"):
        print(f"  gate_record validation: {report['gate_validation']}")
    if report.get("environment_error"):
        print(f"  ERROR: {report['environment_error']}", file=sys.stderr)
    print(f"  exit_code={report['exit_code']}")


# --------------------------------------------------------------------------- #
# CLI
# --------------------------------------------------------------------------- #
def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        description="P-009 Tier B client harness: build, drive the real GUI via AXPress, "
        "archive screenshots and write evidence/gate.json. No mock fallback."
    )
    parser.add_argument("--scenario", required=True, help="frozen scenario (.json or .yaml)")
    parser.add_argument("--head", help="optional commit sha; must match binary and GUI Commit")
    parser.add_argument("--evidence-dir", help="output directory for gate.json / screenshots / logs")
    parser.add_argument(
        "--build",
        action=argparse.BooleanOptionalAction,
        default=None,
        help=(
            "build the real client: --build always rebuilds, --no-build never builds, "
            "omitted = auto (rebuild only when the cached binary is not provably this commit)"
        ),
    )
    parser.add_argument(
        "--cargo-target-dir",
        default=None,
        help=(
            "shared CARGO_TARGET_DIR for every round on this machine "
            "(default: $MAESTRO_CARGO_TARGET_DIR or ~/.maestro/cargo-target)"
        ),
    )
    parser.add_argument(
        "--dry-run",
        action="store_true",
        help="parse + validate scenario and print the plan; no build, no process, no files",
    )
    parser.add_argument("--json", dest="json_output", action="store_true", help="machine-readable output")
    parser.add_argument("--root", default=str(ROOT), help="repo root (default: this worktree)")
    parser.add_argument("--axctl", help="path to an existing executable axctl (otherwise compiled on site)")
    return parser


def main(argv: list[str] | None = None) -> int:
    args = build_parser().parse_args(argv)
    if args.head and not SHA_RE.fullmatch(args.head):
        print("ERROR: --head must be a 7-64 char hex sha", file=sys.stderr)
        return EXIT_ARGUMENT
    try:
        scenario = load_scenario(args.scenario)
    except ScenarioError as exc:
        print(f"ERROR: {exc}", file=sys.stderr)
        return EXIT_ARGUMENT
    if not sha_agree(args.head, scenario.get("app_commit")):
        print("ERROR: --head disagrees with scenario.app_commit", file=sys.stderr)
        return EXIT_ARGUMENT

    plan = build_plan(scenario, args)
    if args.dry_run:
        print(json.dumps(plan, ensure_ascii=False, indent=2) if args.json_output else "")
        if not args.json_output:
            print_plan(plan)
        return EXIT_OK

    if not args.evidence_dir:
        print("ERROR: --evidence-dir is required unless --dry-run", file=sys.stderr)
        return EXIT_ARGUMENT
    try:
        Path(args.evidence_dir).mkdir(parents=True, exist_ok=True)
    except OSError as exc:
        print(f"ERROR: cannot create evidence dir: {exc}", file=sys.stderr)
        return EXIT_ENV

    report = run_harness(args, scenario=scenario)
    if args.json_output:
        print(json.dumps(report, ensure_ascii=False, indent=2))
    else:
        print_report(report)
    return report["exit_code"]


if __name__ == "__main__":
    sys.exit(main())
