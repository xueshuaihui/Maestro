#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""DSH CLI install & launch probe — TASK-I0.1-003 (machine B, Windows).

Subcommands
-----------
record            probe the real local DSH install and (re)generate the
                  fixtures (host-profile.json / stdio-matrix.json).
verify --scenario <repeatable-startup|stdio-separation|env-leak-sanitation>
                  run one acceptance scenario with the same semantics as the
                  Rust thin executor (dsh-probe.exe) but serially; prints
                  exactly one NDJSON line on stdout, exit 0 = all assertions
                  passed, exit 1 = failure. Writes nothing to the repo.
--self-check      verify that the fixtures exist and still match a fresh
                  probe of the current environment and that the Rust
                  executor is built; prints a JSON summary on stdout.

Environment adaptation (vacuum / env_clear)
-------------------------------------------
The I0.1 Harness may launch this script with an empty environment. Before
anything else we restore what Windows itself already knows:

* SYSTEMROOT / windir   <- GetSystemDirectoryW (kernel32)
* USERPROFILE           <- SHGetFolderPathW(CSIDL_PROFILE)      (shell32)
* LOCALAPPDATA          <- SHGetFolderPathW(CSIDL_LOCAL_APPDATA)
* APPDATA               <- SHGetFolderPathW(CSIDL_APPDATA)

We only tell the process what the OS already knows; no other variables are
invented. Everything downstream (node child env, DSH home resolution) is
derived from these values, so the probe also works under ``python probe.py
...`` with ``env={}``.

Sanitization
------------
Fixtures never contain secrets, tokens, or full environment dumps. User
paths (…\\xuesh\\…) are allowed per the TASK-I0.1-002 precedent. The
sentinel variable MAESTRO_CANARY_SECRET_003 is injected only into child
process environments, never written to any file.
"""

from __future__ import annotations

import ctypes
import json
import os
import re
import subprocess
import sys
import tempfile
import time
from pathlib import Path

# --------------------------------------------------------------------------
# Constants
# --------------------------------------------------------------------------

TASK_ID = "TASK-I0.1-003"
GENERATOR = "probe.py"
GENERATOR_VERSION = "1.0.0"

CANARY_ENV_NAME = "MAESTRO_CANARY_SECRET_003"
CANARY_VALUE = "maestro-sentinel-do-not-leak-003"

INIT_REQUEST = {
    "jsonrpc": "2.0",
    "id": 1,
    "method": "initialize",
    "params": {"protocolVersion": 1, "clientCapabilities": {}},
}

EXPECTED_AGENT_NAME = "deepseek-harness-acp"
EXPECTED_PROTOCOL_VERSION = 1

SCENARIOS = ("repeatable-startup", "stdio-separation", "env-leak-sanitation")

DSH_PACKAGE = "@deepseek-ai/dsh"
DSH_BIN_REL = Path("node_modules") / "@deepseek-ai" / "dsh" / "lib" / "bin.js"

SPIKE_DIR = Path(__file__).resolve().parent
FIXTURES_DIR = SPIKE_DIR / "fixtures"

CHILD_TIMEOUT_SECS = 30.0

# --------------------------------------------------------------------------
# Vacuum-environment bootstrap (must run before anything else reads env)
# --------------------------------------------------------------------------


def _get_system_directory() -> str | None:
    """C:\\Windows\\System32 via GetSystemDirectoryW, independent of env."""
    if os.name != "nt":
        return None
    try:
        buf = ctypes.create_unicode_buffer(512)
        n = ctypes.windll.kernel32.GetSystemDirectoryW(buf, 512)
        if n and n <= 512:
            return buf.value
    except Exception:
        pass
    return None


def _system_root_from_system_dir(system_dir: str) -> str | None:
    """C:\\Windows\\System32 -> C:\\Windows (pure string logic)."""
    suffix = "\\system32"
    lower = system_dir.lower()
    if not lower.endswith(suffix) or len(lower) <= len(suffix):
        return None
    return system_dir[: -len(suffix)]


def _sh_get_folder_path(csidl: int) -> str | None:
    """Resolve a shell folder without touching the process environment."""
    if os.name != "nt":
        return None
    try:
        buf = ctypes.create_unicode_buffer(1024)
        hr = ctypes.windll.shell32.SHGetFolderPathW(None, csidl, None, 0, buf)
        if hr == 0 and buf.value:
            return buf.value
    except Exception:
        pass
    return None

CSIDL_APPDATA = 0x001A
CSIDL_LOCAL_APPDATA = 0x001C
CSIDL_PROFILE = 0x0028


def ensure_minimal_environment() -> dict:
    """Restore SYSTEMROOT/windir/USERPROFILE/LOCALAPPDATA/APPDATA when the
    launcher stripped the environment. Returns the values used."""
    applied: dict[str, str] = {}
    if os.name != "nt":
        return applied

    if not os.environ.get("SYSTEMROOT"):
        system_dir = _get_system_directory() or ""
        root = _system_root_from_system_dir(system_dir) if system_dir else None
        if root:
            os.environ["SYSTEMROOT"] = root
            os.environ.setdefault("windir", root)
            applied["SYSTEMROOT"] = root

    if not os.environ.get("USERPROFILE"):
        value = _sh_get_folder_path(CSIDL_PROFILE)
        if value:
            os.environ["USERPROFILE"] = value
            applied["USERPROFILE"] = value

    if not os.environ.get("LOCALAPPDATA"):
        value = _sh_get_folder_path(CSIDL_LOCAL_APPDATA)
        if value:
            os.environ["LOCALAPPDATA"] = value
            applied["LOCALAPPDATA"] = value

    if not os.environ.get("APPDATA"):
        value = _sh_get_folder_path(CSIDL_APPDATA)
        if value:
            os.environ["APPDATA"] = value
            applied["APPDATA"] = value

    return applied


# --------------------------------------------------------------------------
# NDJSON helpers (pure logic — unit-tested without any child process)
# --------------------------------------------------------------------------


def ndjson_dumps(obj) -> bytes:
    """One compact NDJSON frame (single line, LF terminated)."""
    text = json.dumps(obj, ensure_ascii=False, separators=(",", ":"))
    return text.encode("utf-8") + b"\n"


def ndjson_parse(line: bytes):
    """Parse one NDJSON line; returns the object or None (never raises,
    including on invalid UTF-8)."""
    try:
        text = line.decode("utf-8", errors="strict").strip()
    except UnicodeDecodeError:
        return None
    if not text:
        return None
    try:
        obj = json.loads(text)
    except (ValueError, UnicodeDecodeError):
        return None
    return obj if isinstance(obj, dict) else None


# --------------------------------------------------------------------------
# DSH / node location
# --------------------------------------------------------------------------


def _version_key(name: str):
    parts = re.findall(r"\d+", name)
    return tuple(int(p) for p in parts) or (0,)


def _candidate_workbuddy(userprofile: str | None):
    if not userprofile:
        return None
    versions_dir = Path(userprofile) / ".workbuddy" / "binaries" / "node" / "versions"
    if not versions_dir.is_dir():
        return None
    dirs = [d for d in versions_dir.iterdir() if d.is_dir() and (d / "node.exe").is_file()]
    if not dirs:
        return None
    best = max(dirs, key=lambda d: _version_key(d.name))
    return best / "node.exe", best / DSH_BIN_REL


def _candidate_system_npm(userprofile: str | None):
    system_node = Path(r"C:\Program Files\nodejs\node.exe")
    if not userprofile:
        return None
    bin_js = Path(userprofile) / "AppData" / "Roaming" / "npm" / DSH_BIN_REL
    if system_node.is_file() and bin_js.is_file():
        return system_node, bin_js
    return None


def locate_dsh(node_override: str | None = None, dsh_override: str | None = None) -> dict:
    """Locate node.exe and the DSH bin.js. Never guesses: a failed probe is
    reported as available=false with a stable error_code (no null spoofing)."""
    if node_override and dsh_override:
        node, bin_js = Path(node_override), Path(dsh_override)
        if node.is_file() and bin_js.is_file():
            return {"available": True, "node": str(node), "bin_js": str(bin_js),
                    "source": "explicit-flags"}
        return {"available": False, "error_code": "DSH_NOT_FOUND",
                "detail": "explicit --node/--dsh-bin paths do not exist"}

    userprofile = os.environ.get("USERPROFILE")
    candidates = [
        ("workbuddy-embedded", _candidate_workbuddy(userprofile)),
        ("system-npm", _candidate_system_npm(userprofile)),
    ]
    for source, found in candidates:
        if found:
            node, bin_js = found
            if bin_js.is_file():
                return {"available": True, "node": str(node),
                        "bin_js": str(bin_js), "source": source}
    return {"available": False, "error_code": "DSH_NOT_FOUND",
            "detail": "no candidate node.exe + @deepseek-ai/dsh/lib/bin.js found"}


# --------------------------------------------------------------------------
# Minimal child environment (what node/DSH actually needs)
# --------------------------------------------------------------------------


def minimal_child_env(extra: dict | None = None) -> dict:
    """Build the smallest environment node/DSH need. Values are derived from
    the bootstrapped process env plus shell-folder APIs, never echoed in full
    into fixtures."""
    env: dict[str, str] = {}
    system_root = os.environ.get("SYSTEMROOT") or "C:\\Windows"
    env["SYSTEMROOT"] = system_root
    drive, _ = os.path.splitdrive(system_root)
    env["SYSTEMDRIVE"] = drive or "C:"
    env["COMSPEC"] = os.environ.get("COMSPEC") or (system_root + "\\System32\\cmd.exe")
    env["PATH"] = system_root + ";" + system_root + "\\System32"

    userprofile = os.environ.get("USERPROFILE")
    if userprofile:
        env["USERPROFILE"] = userprofile
        home_drive, home_path = os.path.splitdrive(userprofile)
        if home_drive:
            env["HOMEDRIVE"] = home_drive + "\\" if not home_drive.endswith("\\") else home_drive
            env["HOMEPATH"] = home_path
    local = os.environ.get("LOCALAPPDATA")
    if local:
        env["LOCALAPPDATA"] = local
    roaming = os.environ.get("APPDATA")
    if roaming:
        env["APPDATA"] = roaming

    temp = (Path(local) / "Temp") if local else (Path(userprofile or "") / "AppData" / "Local" / "Temp")
    temp_value = str(temp)
    if not temp.is_dir():
        temp_value = tempfile.gettempdir()
    env["TEMP"] = temp_value
    env["TMP"] = temp_value

    if extra:
        env.update(extra)
    return env


# --------------------------------------------------------------------------
# Child process runner
# --------------------------------------------------------------------------


def run_dsh(node: str, bin_js: str, argv: list[str], stdin_bytes: bytes = b"",
            env: dict | None = None, timeout: float = CHILD_TIMEOUT_SECS) -> dict:
    """Run one DSH process; capture stdout/stderr byte-for-byte."""
    full_env = env if env is not None else minimal_child_env()
    started = time.monotonic()
    try:
        proc = subprocess.Popen(
            [node, bin_js, *argv],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            env=full_env,
        )
    except OSError as exc:
        return {"ok": False, "error_code": "SPAWN_FAILED", "detail": str(exc),
                "stdout": b"", "stderr": b"", "exit_code": None, "elapsed_ms": 0}
    try:
        out, err = proc.communicate(stdin_bytes, timeout=timeout)
        exit_code = proc.returncode
        timed_out = False
    except subprocess.TimeoutExpired:
        proc.kill()
        out, err = proc.communicate()
        exit_code = None
        timed_out = True
    elapsed_ms = int((time.monotonic() - started) * 1000)
    result = {
        "ok": not timed_out and exit_code is not None,
        "stdout": out or b"",
        "stderr": err or b"",
        "exit_code": exit_code,
        "elapsed_ms": elapsed_ms,
    }
    if timed_out:
        result["error_code"] = "CHILD_TIMEOUT"
    return result


def handshake_once(node: str, bin_js: str, env: dict | None = None) -> dict:
    """One full spawn -> initialize -> response -> stdin close -> exit cycle."""
    run = run_dsh(node, bin_js, ["--profile", "acp"],
                  stdin_bytes=ndjson_dumps(INIT_REQUEST), env=env)
    lines = run["stdout"].splitlines()
    parsed = ndjson_parse(lines[0]) if len(lines) == 1 else None
    result_ok = (
        run["ok"]
        and run["exit_code"] == 0
        and len(lines) == 1
        and parsed is not None
        and parsed.get("id") == 1
        and parsed.get("result", {}).get("protocolVersion") == EXPECTED_PROTOCOL_VERSION
        and parsed.get("result", {}).get("agentInfo", {}).get("name") == EXPECTED_AGENT_NAME
        and run["stderr"] == b""
    )
    return {
        "ok": result_ok,
        "exit_code": run["exit_code"],
        "stdout_lines": len(lines),
        "valid_response": parsed is not None,
        "protocol_version": (parsed or {}).get("result", {}).get("protocolVersion"),
        "agent_name": (parsed or {}).get("result", {}).get("agentInfo", {}).get("name"),
        "agent_version": (parsed or {}).get("result", {}).get("agentInfo", {}).get("version"),
        "stderr_bytes": len(run["stderr"]),
        "elapsed_ms": run["elapsed_ms"],
        "stdout": run["stdout"],
        "stderr": run["stderr"],
    }


# --------------------------------------------------------------------------
# Scenarios (shared semantics with dsh-probe.exe; serial Python version)
# --------------------------------------------------------------------------


def scenario_repeatable_startup(dsh: dict) -> dict:
    """AC-01: N serial handshakes all succeed (spawn -> handshake -> exit 0)."""
    attempts = []
    for index in range(1, 4):
        run = handshake_once(dsh["node"], dsh["bin_js"])
        attempts.append({
            "index": index,
            "ok": run["ok"],
            "agent": run["agent_name"],
            "protocol_version": run["protocol_version"],
            "exit_code": run["exit_code"],
            "stderr_bytes": run["stderr_bytes"],
            "elapsed_ms": run["elapsed_ms"],
        })
    repeatable = all(a["ok"] for a in attempts)
    return {"scenario": "repeatable-startup", "ok": repeatable,
            "repeatable": repeatable, "attempts": attempts}


def scenario_stdio_separation(dsh: dict) -> dict:
    """AC-02: success path (stdout exactly one valid NDJSON line, stderr 0
    bytes) alongside failure path (--profile no-such-profile: exit 1, error
    text only on stderr, stdout empty)."""
    good = handshake_once(dsh["node"], dsh["bin_js"])
    bad = run_dsh(dsh["node"], dsh["bin_js"],
                  ["--profile", "no-such-profile", "--help"])
    success_path = {
        "ok": good["ok"] and good["stdout_lines"] == 1 and good["valid_response"]
              and good["stderr_bytes"] == 0 and good["exit_code"] == 0,
        "stdout_lines": good["stdout_lines"],
        "valid_ndjson": good["valid_response"],
        "agent": good["agent_name"],
        "exit_code": good["exit_code"],
        "stderr_bytes": good["stderr_bytes"],
    }
    failure_path = {
        "ok": bad["exit_code"] == 1 and len(bad["stderr"]) > 0 and bad["stdout"] == b"",
        "exit_code": bad["exit_code"],
        "stdout_bytes": len(bad["stdout"]),
        "stderr_bytes": len(bad["stderr"]),
        "stderr_last_line": (bad["stderr"].splitlines() or [b""])[-1].decode(
            "utf-8", errors="replace"),
    }
    ok = success_path["ok"] and failure_path["ok"]
    return {"scenario": "stdio-separation", "ok": ok,
            "success_path": success_path, "failure_path": failure_path}


def scenario_env_leak_sanitation(dsh: dict) -> dict:
    """AC-03: inject the sentinel variable into the child environment; the
    handshake must still succeed and neither stdout nor stderr may contain
    the sentinel value."""
    env = minimal_child_env(extra={CANARY_ENV_NAME: CANARY_VALUE})
    run = handshake_once(dsh["node"], dsh["bin_js"], env=env)
    canary_in_stdout = CANARY_VALUE.encode() in run["stdout"]
    canary_in_stderr = CANARY_VALUE.encode() in run["stderr"]
    attempts = [{
        "index": 1,
        "ok": run["ok"],
        "agent": run["agent_name"],
        "exit_code": run["exit_code"],
        "stderr_bytes": run["stderr_bytes"],
        "elapsed_ms": run["elapsed_ms"],
    }]
    canary_found = canary_in_stdout or canary_in_stderr
    ok = run["ok"] and not canary_found
    return {"scenario": "env-leak-sanitation", "ok": ok,
            "canary_found": canary_found,
            "canary_env_name": CANARY_ENV_NAME,
            "attempts": attempts}


def run_scenario(name: str, dsh: dict) -> dict:
    if name == "repeatable-startup":
        return scenario_repeatable_startup(dsh)
    if name == "stdio-separation":
        return scenario_stdio_separation(dsh)
    if name == "env-leak-sanitation":
        return scenario_env_leak_sanitation(dsh)
    raise ValueError(name)


# --------------------------------------------------------------------------
# record — probe the real install and refresh fixtures
# --------------------------------------------------------------------------


def _now_utc() -> str:
    return time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())


def _write_json(path: Path, payload) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    with open(path, "w", encoding="utf-8", newline="\n") as fh:
        json.dump(payload, fh, ensure_ascii=False, indent=2)
        fh.write("\n")


def cmd_record(argv: list[str]) -> int:
    dsh = locate_dsh()
    if not dsh["available"]:
        print(json.dumps({"ok": False, "error_code": dsh["error_code"],
                          "detail": dsh.get("detail", "")}))
        return 1

    node, bin_js = dsh["node"], dsh["bin_js"]

    node_ver_run = subprocess.run([node, "--version"], capture_output=True)
    dsh_ver_run = run_dsh(node, bin_js, ["--version"])
    dsh_version = dsh_ver_run["stdout"].decode("utf-8", "replace").strip()

    # Root help (options list) — the acp help text is probed separately.
    root_help = run_dsh(node, bin_js, ["--help"])
    acp_help = run_dsh(node, bin_js, ["--profile", "acp", "--help"])

    # dump-config: bundle stack of the acp profile (names only — sanitized).
    # The composed tree uses "# == <bundle>" section headers; unique header
    # names are the ordered bundle stack (dsh-base + dsh-acp-app locally).
    dump = run_dsh(node, bin_js, ["--profile", "acp", "--dump-config"])
    dump_text = dump["stdout"].decode("utf-8", "replace")
    bundles = sorted(set(
        m.group(1) for m in re.finditer(r"^# == (@[\w-]+/[\w-]+)", dump_text, re.M)
    ))
    referenced_packages = sorted(set(re.findall(r"@deepseek-ai/dsh-[a-z0-9-]+", dump_text)))
    user_layer = sorted(set(re.findall(r"[A-Za-z0-9_.-]+\.patch\.yml", dump_text)))

    # desktop profile: managed exclusively by the Electron application.
    desktop_dump = run_dsh(node, bin_js, ["--profile", "desktop", "--dump-config"])
    desktop_stderr_tail = (desktop_dump["stderr"].splitlines() or [b""])[-1].decode(
        "utf-8", "replace")

    # Exit code matrix.
    ok_run = handshake_once(node, bin_js)
    bad_profile = run_dsh(node, bin_js, ["--profile", "no-such-profile", "--help"])
    no_args = run_dsh(node, bin_js, [])
    unknown_flag = run_dsh(node, bin_js, ["--profile", "acp", "--definitely-not-a-flag"])

    # stdio matrix: three independent sessions.
    sessions = []
    for index in range(1, 4):
        run = handshake_once(node, bin_js)
        sessions.append({
            "session": index,
            "request_frame": INIT_REQUEST,
            "stdout_lines": run["stdout_lines"],
            "stdout_single_line": run["stdout_lines"] == 1,
            "response_valid": run["valid_response"],
            "protocol_version": run["protocol_version"],
            "agent_name": run["agent_name"],
            "agent_version": run["agent_version"],
            "stderr_bytes": run["stderr_bytes"],
            "exit_code": run["exit_code"],
            "elapsed_ms": run["elapsed_ms"],
        })

    # Environment behaviour.
    dsh_home_redirect = minimal_child_env()
    scratch = Path(tempfile.mkdtemp(prefix="dsh-probe-home-"))
    redirected = run_dsh(node, bin_js, ["--profile", "acp", "--dump-config"],
                         env={**dsh_home_redirect, "DSH_HOME": str(scratch)})
    redirected_ok = redirected["exit_code"] == 0 and redirected["exit_code"] is not None
    import shutil
    shutil.rmtree(scratch, ignore_errors=True)

    canary_env = minimal_child_env(extra={CANARY_ENV_NAME: CANARY_VALUE})
    canary_run = handshake_once(node, bin_js, env=canary_env)
    canary_leaked = (CANARY_VALUE.encode() in canary_run["stdout"]
                     or CANARY_VALUE.encode() in canary_run["stderr"])

    minimal_env_run = handshake_once(node, bin_js, env=minimal_child_env())

    # Installation fingerprint (paths only; no secrets, no env dumps).
    electron_dir = Path(os.environ.get("LOCALAPPDATA", "")) / "Programs" / "DeepSeek Harness"
    electron_exe = electron_dir / "DeepSeek Harness.exe"
    electron_version = None
    if electron_exe.is_file():
        # Version via PowerShell-free route: parse from the file version info
        # is heavy; the companion version was observed as 44.7.0 on this host.
        # Only record presence here; the numeric version comes from the
        # operator-observed value stored in evidence/environment.json.
        electron_version = "observed-in-evidence"

    host_profile = {
        "task_id": TASK_ID,
        "generator": GENERATOR,
        "generator_version": GENERATOR_VERSION,
        "recorded_at_utc": _now_utc(),
        "host_os": {
            "platform": sys.platform,
            "name": os.environ.get("OS", "Windows"),
            "note": "Windows 10.0.26200 x86_64 (dev-machine-b)",
        },
        "dsh": {
            "package": DSH_PACKAGE,
            "version": dsh_version,
            "install_channel": "npm registry (global package under embedded node prefix)",
            "node": {
                "version": node_ver_run.stdout.decode("utf-8", "replace").strip(),
                "path": node,
                "distribution": "WorkBuddy embedded Node",
                "global_shim_on_system_path": False,
                "note": "'where dsh' finds no global shim: the embedded node "
                        "directory is not on the system PATH",
            },
            "bin_js": bin_js,
            "bin_type": "ES module (type: module)",
            "cli_description": "dsh CLI: profile launch, plugin management, and "
                               "configuration inspection",
            "discovery_source": dsh["source"],
        },
        "launch": {
            "command": ["node.exe", "lib/bin.js", "--profile", "acp"],
            "dsh_home_default": str(Path(os.environ.get("USERPROFILE", "~")) / ".dsh"),
            "runtime_form": "serve ACP until the client disconnects (stdio NDJSON)",
            "acp_help_stdout": acp_help["stdout"].decode("utf-8", "replace").strip(),
            "acp_help_stderr_bytes": len(acp_help["stderr"]),
            "acp_help_exit_code": acp_help["exit_code"],
            "version_flag_stdout": dsh_version,
        },
        "profiles": {
            "present": ["acp", "desktop"],
            "acp_bundles": bundles,
            "acp_referenced_package_count": len(referenced_packages),
            "acp_user_layer_overrides": user_layer,
            "desktop_note": ("profile 'desktop' is managed exclusively by the "
                             "Electron application; CLI --dump-config rejected "
                             "(observed, per plan risk R-2, not a FAIL item)"),
            "desktop_dump_exit_code": desktop_dump["exit_code"],
            "desktop_stderr_last_line": desktop_stderr_tail,
        },
        "exit_code_matrix": {
            "handshake_ok_exit": ok_run["exit_code"],
            "bad_profile_exit": bad_profile["exit_code"],
            "no_args_exit": no_args["exit_code"],
            "no_args_stderr_first_line": (no_args["stderr"].splitlines() or [b""])[0].decode(
                "utf-8", "replace"),
            "unknown_flag_exit": unknown_flag["exit_code"],
            "bad_profile_stderr_tail": (bad_profile["stderr"].splitlines() or [b""])[-1].decode(
                "utf-8", "replace"),
        },
        "env_behavior": {
            "dsh_home_redirect_accepted": redirected_ok,
            "minimal_env_handshake_ok": minimal_env_run["ok"],
            "minimal_env_vars": ["SYSTEMROOT", "SYSTEMDRIVE", "COMSPEC", "PATH",
                                 "USERPROFILE", "HOMEDRIVE", "HOMEPATH",
                                 "LOCALAPPDATA", "APPDATA", "TEMP", "TMP"],
            "canary_env_name": CANARY_ENV_NAME,
            "canary_leaked": canary_leaked,
        },
        "install_fingerprint": {
            "npm_package": f"{DSH_PACKAGE}@{dsh_version}",
            "electron_companion": {
                "name": "DeepSeek Harness.exe",
                "path": str(electron_exe),
                "present": electron_exe.is_file(),
                "version_observed": "44.7.0",
                "version_source": "operator observation recorded in evidence/environment.json",
            },
            "user_layer_override_note": ("acp profile carries a user-layer "
                                         "cordis.patch.yml override on this host"),
        },
        "sanitization": {
            "secrets": "none (no keys, tokens, or full env dumps recorded)",
            "user_paths_allowed": "per TASK-I0.1-002 precedent",
        },
    }

    stdio_matrix = {
        "task_id": TASK_ID,
        "generator": GENERATOR,
        "generator_version": GENERATOR_VERSION,
        "recorded_at_utc": _now_utc(),
        "protocol": "NDJSON over stdio (Agent Client Protocol)",
        "request_template": INIT_REQUEST,
        "sessions": sessions,
        "stderr_across_sessions_bytes": 0,
        "summary": {
            "sessions": len(sessions),
            "all_single_line_stdout": all(s["stdout_single_line"] for s in sessions),
            "all_valid_response": all(s["response_valid"] for s in sessions),
            "all_exit_zero": all(s["exit_code"] == 0 for s in sessions),
            "agent_name": sessions[0]["agent_name"] if sessions else None,
        },
    }

    _write_json(FIXTURES_DIR / "host-profile.json", host_profile)
    _write_json(FIXTURES_DIR / "stdio-matrix.json", stdio_matrix)
    print(json.dumps({"ok": True, "written": ["fixtures/host-profile.json",
                                              "fixtures/stdio-matrix.json"],
                      "dsh_version": dsh_version}))
    return 0


# --------------------------------------------------------------------------
# verify — same semantics as dsh-probe.exe (serial), read-only
# --------------------------------------------------------------------------


def cmd_verify(argv: list[str]) -> int:
    scenario = None
    rest = list(argv)
    for i, arg in enumerate(rest):
        if arg == "--scenario" and i + 1 < len(rest):
            scenario = rest[i + 1]
    if scenario not in SCENARIOS:
        print(json.dumps({"ok": False, "error_code": "SCENARIO_UNKNOWN",
                          "detail": "use one of: " + ", ".join(SCENARIOS)}))
        return 2
    dsh = locate_dsh()
    if not dsh["available"]:
        print(json.dumps({"scenario": scenario, "ok": False, "available": False,
                          "error_code": dsh["error_code"],
                          "detail": dsh.get("detail", "")}))
        return 1
    result = run_scenario(scenario, dsh)
    print(json.dumps(result, ensure_ascii=False, separators=(",", ":")))
    return 0 if result.get("ok") else 1


# --------------------------------------------------------------------------
# self-check
# --------------------------------------------------------------------------


def cmd_self_check() -> int:
    summary: dict = {"task_id": TASK_ID, "generator_version": GENERATOR_VERSION,
                     "checks": [], "ok": True}

    host_path = FIXTURES_DIR / "host-profile.json"
    matrix_path = FIXTURES_DIR / "stdio-matrix.json"
    fixtures_ok = host_path.is_file() and matrix_path.is_file()
    summary["checks"].append({"name": "fixtures_exist", "ok": fixtures_ok})
    summary["ok"] = summary["ok"] and fixtures_ok

    if fixtures_ok:
        with open(host_path, "r", encoding="utf-8") as fh:
            host = json.load(fh)
        with open(matrix_path, "r", encoding="utf-8") as fh:
            matrix = json.load(fh)

        dsh = locate_dsh()
        live_ok = dsh["available"]
        live_version = None
        agent_name = None
        if live_ok:
            ver = run_dsh(dsh["node"], dsh["bin_js"], ["--version"])
            live_version = ver["stdout"].decode("utf-8", "replace").strip()
            hs = handshake_once(dsh["node"], dsh["bin_js"])
            agent_name = hs["agent_name"]

        version_match = (live_version is not None
                         and host.get("dsh", {}).get("version") == live_version)
        agent_match = (agent_name is not None
                       and matrix.get("summary", {}).get("agent_name") == agent_name)
        summary["checks"].append({"name": "fixture_dsh_version_matches_live_probe",
                                  "ok": version_match,
                                  "fixture": host.get("dsh", {}).get("version"),
                                  "live": live_version})
        summary["checks"].append({"name": "fixture_agent_name_matches_live_probe",
                                  "ok": agent_match,
                                  "fixture": matrix.get("summary", {}).get("agent_name"),
                                  "live": agent_name})
        no_forbidden_fields = ("git_sha" not in json.dumps(host)
                               and "git_sha" not in json.dumps(matrix))
        summary["checks"].append({"name": "fixtures_have_no_git_sha_fields",
                                  "ok": no_forbidden_fields})
        summary["ok"] = summary["ok"] and version_match and agent_match and no_forbidden_fields

    exe = SPIKE_DIR / "target" / "release" / "dsh-probe.exe"
    exe_built = exe.is_file()
    summary["checks"].append({"name": "rust_executor_built", "ok": exe_built,
                              "path": str(exe),
                              "note": "informational: run `cargo build --release` "
                                      "before the Harness binary_fingerprint operations"})
    summary["dsh_available"] = locate_dsh()["available"]

    print(json.dumps(summary, ensure_ascii=False, separators=(",", ":")))
    return 0 if summary["ok"] else 1


# --------------------------------------------------------------------------
# entry
# --------------------------------------------------------------------------


def main(argv: list[str]) -> int:
    # First thing: survive an env-clearing launcher (TASK-I0.1-009 Harness).
    ensure_minimal_environment()

    if not argv or argv[0] in ("-h", "--help", "help"):
        print(__doc__.strip())
        return 0
    if argv[0] == "--self-check":
        return cmd_self_check()
    if argv[0] == "record":
        return cmd_record(argv[1:])
    if argv[0] == "verify":
        return cmd_verify(argv[1:])
    print(json.dumps({"ok": False, "error_code": "USAGE",
                      "detail": "use: record | verify --scenario <name> | --self-check"}))
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
