#!/usr/bin/env python3
"""M0-D9 end-to-end smoke script (real desktop client, re-runnable, exit 0 on pass).

What it does, entirely through the REAL maestro-desktop GUI (no mock, no
API-only shortcut) and a REAL logged-in CodeBuddy CN CLI over ACP:

    1. fresh isolated SQLite database (the pre-existing DB files are backed up
       and restored in a finally block, so running the smoke never pollutes
       real data);
    2. migrate through the Diagnostics page (`Create / Migrate`);
    3. insert one `cli_installations` row pointing at the real logged-in
       CodeBuddy CN CLI via a small ELECTRON_RUN_AS_NODE forwarding wrapper
       (macOS ships that CLI as Electron + cli.js; this is a launcher adapter,
       not a stub);
    4. create a Work Item through the real form (real OS keystrokes);
    5. dispatch one real prompt over ACP (`execution.dispatchPrompt`);
    6. recover the persisted output + terminal state in the UI (D7 card) and
       verify the board auto-advanced 待开始 -> 完成;
    7. fully exit and relaunch the client, then verify the Work Item, board
       column, run and recovered output all survive the restart.

Prerequisites (documented in docs/iterations/M0-session.md §4h):
    macOS with Accessibility permission for the calling terminal (same as the
    existing client_harness), a release binary for HEAD (built automatically
    when missing/stale), and a logged-in /Applications/CodeBuddy CN.app.
    Override the binary with --binary or MAESTRO_BINARY.

Exit codes: 0 all PASS / 1 verification FAIL / 2 argument or usage error /
3 environment/build error.
"""
from __future__ import annotations

import argparse
import importlib.util
import json
import os
import re
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DEFAULT_BINARY = Path.home() / ".maestro/cargo-target/release/maestro-desktop"
DB = Path.home() / "Library/Application Support/local.maestro.desktop/maestro.db"
DEFAULT_EVIDENCE = ROOT / "evidence/smoke"
CN_APP = Path("/Applications/CodeBuddy CN.app")

TITLE = "M0-E2E-SMOKE"
DESC = "created by scripts/m0_smoke.py end-to-end smoke"
PROMPT = "Reply with exactly: M0-E2E-SMOKE-OK"
EXPECT = "M0-E2E-SMOKE-OK"
CLI_ID = "cli-m0-smoke"
CLI_NAME = "CodeBuddy CN (smoke)"
SCRIPT_TIMEOUT_MS = 180_000

KEYCTL_SWIFT = r'''import Cocoa

let keySource = CGEventSource(stateID: .hidSystemState)

func activateApp(_ pid: Int32) {
    if let running = NSRunningApplication(processIdentifier: pid) {
        _ = running.activate(options: [.activateAllWindows])
    }
}

func postKey(_ code: CGKeyCode, _ down: Bool) {
    guard let e = CGEvent(keyboardEventSource: keySource, virtualKey: code, keyDown: down) else { return }
    e.flags = []
    e.post(tap: .cghidEventTap)
}

let args = CommandLine.arguments
guard args.count >= 2 else { exit(2) }
switch args[1] {
case "activate":
    guard args.count >= 3, let pid = Int32(args[2]) else { exit(2) }
    activateApp(pid)
    usleep(200_000)
    print("ACTIVATED")
case "type":
    guard args.count >= 3 else { exit(2) }
    let text = args[2]
    var uni = Array(text.utf16)
    guard let down = CGEvent(keyboardEventSource: keySource, virtualKey: 0, keyDown: true),
          let up = CGEvent(keyboardEventSource: keySource, virtualKey: 0, keyDown: false) else { exit(1) }
    down.flags = []
    up.flags = []
    down.keyboardSetUnicodeString(stringLength: uni.count, unicodeString: &uni)
    up.keyboardSetUnicodeString(stringLength: uni.count, unicodeString: &uni)
    down.post(tap: .cghidEventTap)
    usleep(3_000)
    up.post(tap: .cghidEventTap)
case "key":
    let map: [String: CGKeyCode] = ["Return": 36, "Tab": 48, "Space": 49, "Escape": 53, "Down": 125, "Up": 126]
    guard args.count >= 3, let code = map[args[2]] else { exit(2) }
    postKey(code, true); usleep(3000); postKey(code, false)
case "shift-tab":
    // Shift+Tab: backward focus traversal for the dialog focus trap (REQ-V2-24).
    guard let down = CGEvent(keyboardEventSource: keySource, virtualKey: 48, keyDown: true),
          let up = CGEvent(keyboardEventSource: keySource, virtualKey: 48, keyDown: false) else { exit(1) }
    down.flags = .maskShift
    up.flags = .maskShift
    down.post(tap: .cghidEventTap)
    usleep(3000)
    up.post(tap: .cghidEventTap)
case "cmdreturn":
    // Cmd+Return: keyboard submit shortcut for the launch gate (⌘↵).
    guard let down = CGEvent(keyboardEventSource: keySource, virtualKey: 36, keyDown: true),
          let up = CGEvent(keyboardEventSource: keySource, virtualKey: 36, keyDown: false) else { exit(1) }
    down.flags = .maskCommand
    up.flags = .maskCommand
    down.post(tap: .cghidEventTap)
    usleep(3000)
    up.post(tap: .cghidEventTap)
case "selectall":
    // Cmd+A: select the focused field's current content before replacing it.
    guard let down = CGEvent(keyboardEventSource: keySource, virtualKey: 0, keyDown: true),
          let up = CGEvent(keyboardEventSource: keySource, virtualKey: 0, keyDown: false) else { exit(1) }
    down.flags = .maskCommand
    up.flags = .maskCommand
    down.post(tap: .cghidEventTap)
    usleep(3000)
    up.post(tap: .cghidEventTap)
case "clear":
    // Clear the focused multi-line field: Cmd+A then Backspace, followed by
    // extra Backspaces so a swallowed Cmd+A (IME) still erases at the caret.
    guard let down = CGEvent(keyboardEventSource: keySource, virtualKey: 0, keyDown: true),
          let up = CGEvent(keyboardEventSource: keySource, virtualKey: 0, keyDown: false) else { exit(1) }
    down.flags = .maskCommand
    up.flags = .maskCommand
    down.post(tap: .cghidEventTap)
    usleep(3000)
    up.post(tap: .cghidEventTap)
    usleep(40_000)
    for _ in 0..<120 {
        postKey(51, true); usleep(1500); postKey(51, false); usleep(1500)
    }
default:
    exit(2)
}
'''


class Smoke:
    def __init__(self, args: argparse.Namespace) -> None:
        self.args = args
        self.evidence = Path(args.evidence_dir).resolve()
        self.logs = self.evidence / "logs"
        self.shots = self.evidence / "screenshots"
        self.tools = Path(tempfile.mkdtemp(prefix="maestro-m0-smoke-"))
        self.steps: list[dict[str, object]] = []
        self.axctl = ""
        self.keyctl = ""
        self.binary = Path(args.binary).expanduser()
        self.backup: dict[str, bytes | None] = {}
        self.report: dict[str, object] = {"scenario": "M0-D9-E2E-SMOKE",
                                          "steps": [], "head": ""}

    # ---------- reporting helpers ----------
    def step(self, action: str, ok: bool, **extra: object) -> bool:
        entry: dict[str, object] = {"action": action, "verdict": "PASS" if ok else "FAIL"}
        entry.update(extra)
        self.steps.append(entry)
        print(f"  [{'PASS' if ok else 'FAIL'}] {action}"
              + "".join(f" {key}={value}" for key, value in extra.items()))
        return ok

    def sh(self, args: list[object], timeout: int = 60) -> subprocess.CompletedProcess[str]:
        return subprocess.run([str(a) for a in args], capture_output=True, text=True,
                              timeout=timeout)

    def dump(self, pid: int, depth: str = "200") -> str:
        r = self.sh([self.axctl, "dump", str(pid), depth])
        return r.stdout if r.returncode == 0 else ""

    def wait_for_token(self, pid: int, token: str, timeout_s: float = 30) -> bool:
        deadline = time.time() + timeout_s
        while time.time() < deadline:
            if token in self.dump(pid):
                return True
            time.sleep(0.5)
        return False

    def press(self, pid: int, title: str, timeout_s: float = 20) -> bool:
        deadline = time.time() + timeout_s
        while time.time() < deadline:
            d = self.dump(pid)
            if f"T=[{title}]" in d:
                r = self.sh([self.axctl, "press", str(pid), title])
                if r.returncode == 0:
                    return True
            time.sleep(0.5)
        return False

    # ---------- environment preparation ----------
    def load_ax_source(self) -> str:
        harness = ROOT / "scripts/client_harness.py"
        spec = importlib.util.spec_from_file_location("maestro_client_harness", harness)
        assert spec is not None and spec.loader is not None
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        return str(module.AXCTL_SWIFT)

    def compile_tools(self) -> bool:
        swiftc = shutil.which("swiftc")
        if not swiftc:
            print("ERROR: swiftc not found (needed for the AX/keystroke drivers)", file=sys.stderr)
            return False
        ax_src = self.tools / "axctl.swift"
        ax_src.write_text(self.load_ax_source(), encoding="utf-8")
        key_src = self.tools / "keyctl.swift"
        key_src.write_text(KEYCTL_SWIFT, encoding="utf-8")
        for src, name in ((ax_src, "axctl"), (key_src, "keyctl")):
            out = self.tools / name
            r = subprocess.run([swiftc, "-O", str(src), "-o", str(out)],
                               capture_output=True, text=True)
            if r.returncode != 0:
                print(f"ERROR: compiling {name} failed: {r.stderr[-800:]}", file=sys.stderr)
                return False
        self.axctl = str(self.tools / "axctl")
        self.keyctl = str(self.tools / "keyctl")
        return True

    def head(self) -> str:
        return subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT).decode().strip()

    def ensure_binary(self, head: str) -> bool:
        if self.args.skip_build:
            return self.binary.exists()
        embedded = ""
        if self.binary.exists():
            r = subprocess.run(["strings", str(self.binary)], capture_output=True, text=True)
            embedded = head if head in r.stdout else ""
        if embedded:
            return True
        print("building release binary for HEAD (frontend + desktop + codesign)...")
        target_dir = os.environ.get("CARGO_TARGET_DIR", str(Path.home() / ".maestro/cargo-target"))
        env = dict(os.environ, CARGO_TARGET_DIR=target_dir)
        self.binary = Path(target_dir) / "release/maestro-desktop"
        front = subprocess.run(["pnpm", "--dir", str(ROOT / "src"), "build"],
                               cwd=ROOT, capture_output=True, text=True)
        if front.returncode != 0:
            print(f"ERROR: frontend build failed: {front.stderr[-1200:]}", file=sys.stderr)
            return False
        desk = subprocess.run(["cargo", "build", "--release"], cwd=ROOT / "src-tauri/desktop",
                              env=env, capture_output=True, text=True)
        if desk.returncode != 0:
            print(f"ERROR: desktop build failed: {desk.stderr[-1200:]}", file=sys.stderr)
            return False
        sign = subprocess.run(["codesign", "--force", "--deep", "--sign", "-", str(self.binary)],
                              capture_output=True, text=True)
        if sign.returncode != 0:
            print(f"ERROR: codesign failed: {sign.stderr[-800:]}", file=sys.stderr)
            return False
        return self.binary.exists()

    def backup_db(self) -> None:
        for suffix in ("", "-wal", "-shm"):
            path = Path(str(DB) + suffix)
            self.backup[suffix] = path.read_bytes() if path.exists() else None

    def restore_db(self) -> None:
        for suffix, data in self.backup.items():
            path = Path(str(DB) + suffix)
            if data is None:
                path.unlink(missing_ok=True)
            else:
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(data)

    def clear_db(self) -> None:
        for suffix in ("", "-wal", "-shm"):
            Path(str(DB) + suffix).unlink(missing_ok=True)

    def prepare_cli_wrapper(self) -> str | None:
        wrapper = self.tools / "codebuddy-cn-acp.sh"
        if self.args.cli_wrapper:
            source = Path(self.args.cli_wrapper)
            if not source.exists():
                return None
            wrapper = source
        else:
            exe = CN_APP / "Contents/MacOS/Electron"
            cli = CN_APP / "Contents/Resources/app/out/cli.js"
            if not exe.exists() or not cli.exists():
                return None
            wrapper.write_text(
                "#!/bin/sh\n"
                "# M0-D9 smoke launcher adapter: forwards the product's `--acp` stdio\n"
                "# to the real logged-in CodeBuddy CN CLI (Electron + cli.js).\n"
                f'exec env ELECTRON_RUN_AS_NODE=1 "{exe}" "{cli}" "$@"\n',
                encoding="utf-8",
            )
            wrapper.chmod(0o755)
        return str(wrapper)

    def insert_cli_fixture(self, wrapper: str) -> None:
        con = sqlite3.connect(str(DB))
        try:
            now = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())
            con.execute(
                """INSERT OR REPLACE INTO cli_installations
                (installation_id, cli_kind, display_name, executable_path, normalized_version,
                 version_raw, fingerprint, protocol_versions_json, capability_snapshot_json,
                 discovery_state, health_state, auth_state, adapter_state, source, last_scan_id,
                 last_checked_at, enabled, created_at, updated_at)
                VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,1,?,?)""",
                (CLI_ID, "codebuddy", CLI_NAME, wrapper, "5.0.0", "5.0.0",
                 "fp-m0-smoke-cn", '["1"]', '{"acp":true}', "discovered", "healthy", "valid",
                 "available", "manual", "m0-smoke", now, now, now),
            )
            con.commit()
        finally:
            con.close()

    # ---------- SQLite readback ----------
    def db_state(self) -> dict[str, object]:
        if not DB.exists():
            return {"exists": False}
        con = sqlite3.connect(str(DB))
        try:
            def has_table(name: str) -> bool:
                return bool(con.execute(
                    "SELECT count(*) FROM sqlite_master WHERE type='table' AND name=?",
                    (name,)).fetchone()[0])

            out: dict[str, object] = {"exists": True}
            if has_table("schema_meta"):
                row = con.execute(
                    "SELECT value FROM schema_meta WHERE key = 'schema_version'").fetchone()
                out["schema_version"] = row[0] if row else None
            if has_table("work_items"):
                out["work_items"] = con.execute(
                    "SELECT work_item_id, title, status FROM work_items ORDER BY created_at").fetchall()
            if has_table("workflow_runs"):
                out["runs"] = con.execute(
                    "SELECT workflow_run_id, work_item_id, state, run_no FROM workflow_runs "
                    "ORDER BY created_at").fetchall()
            if has_table("execution_log_records"):
                out["completion_logs"] = con.execute(
                    "SELECT seq, payload_json FROM execution_log_records "
                    "WHERE event_type = 'acp.prompt.completed' ORDER BY seq").fetchall()
            if has_table("events"):
                out["status_events"] = con.execute(
                    "SELECT payload_json FROM events WHERE event_type = 'work_item.status.changed' "
                    "ORDER BY cursor").fetchall()
            return out
        finally:
            con.close()

    # ---------- GUI driving ----------
    def launch(self, tag: str) -> tuple[subprocess.Popen[bytes], object, object]:
        out = open(self.logs / f"{tag}-stdout.log", "wb")
        err = open(self.logs / f"{tag}-stderr.log", "wb")
        proc = subprocess.Popen([str(self.binary)], cwd=ROOT, stdout=out, stderr=err)
        return proc, out, err

    def stop(self, proc: subprocess.Popen[bytes] | None,
             out: object | None = None, err: object | None = None) -> None:
        if proc is not None:
            proc.terminate()
            try:
                proc.wait(timeout=8)
            except subprocess.TimeoutExpired:
                proc.kill()
        for handle in (out, err):
            if handle is not None:
                handle.close()  # type: ignore[union-attr]
        time.sleep(1.0)

    def open_diagnostics(self, pid: int) -> bool:
        ok = self.wait_for_token(pid, "AXWindow", 45)
        self.sh([self.axctl, "front", str(pid)])
        if not ok:
            return False
        if not self.press(pid, "Dev / Diagnostics", 20):
            return False
        # A prior clean shutdown leaves a STOPPED runtime publication; start or
        # reconnect the real daemon before issuing any DB/IPC command.
        self.press(pid, "Start / Reconnect Daemon", 15)
        running = self.wait_for_token(pid, "RUNNING", 25)
        self.step("open_diagnostics", running, daemon_running=running)
        return running

    def open_workbench(self, pid: int) -> bool:
        if not self.press(pid, "需求工作台", 20):
            return False
        return self.wait_for_token(pid, "任务看板（", 20)

    def screenshot(self, pid: int, name: str) -> None:
        self.sh([self.axctl, "front", str(pid)])
        time.sleep(0.4)
        shot = self.shots / name
        r = self.sh(["screencapture", "-x", str(shot)])
        self.step("screenshot", r.returncode == 0 and shot.exists() and shot.stat().st_size > 0,
                  file=name, bytes=shot.stat().st_size if shot.exists() else 0)

    def wait_db(self, predicate, timeout_s: float = 45) -> dict[str, object]:
        deadline = time.time() + timeout_s
        state = self.db_state()
        while time.time() < deadline:
            state = self.db_state()
            if predicate(state):
                return state
            time.sleep(0.5)
        return state

    # ---------- main flow ----------
    def run(self) -> int:
        for directory in (self.evidence, self.logs, self.shots):
            directory.mkdir(parents=True, exist_ok=True)
        head = self.head()
        self.report["head"] = head
        self.report["binary"] = str(self.binary)
        print(f"M0-D9 end-to-end smoke | head={head}")
        if not self.ensure_binary(head):
            print("ERROR: no usable release binary", file=sys.stderr)
            return 3
        self.report["binary"] = str(self.binary)
        if not self.compile_tools():
            return 3
        wrapper = self.prepare_cli_wrapper()
        if not wrapper:
            print("ERROR: logged-in CodeBuddy CN CLI not found and no --cli-wrapper given",
                  file=sys.stderr)
            return 3
        self.report["cli_wrapper"] = wrapper
        if not self.step("prepare_environment", True, head=head, binary=str(self.binary)):
            return 3

        self.backup_db()
        proc: subprocess.Popen[bytes] | None = None
        proc2: subprocess.Popen[bytes] | None = None
        out = err = out2 = err2 = None
        ok = False
        try:
            # Fresh isolated database.
            self.clear_db()
            self.step("fresh_database", True, db=str(DB))

            # Phase 1: migrate, seed CLI fixture, create, dispatch, recover, board.
            proc, out, err = self.launch("phase1")
            pid = proc.pid
            if not self.open_diagnostics(pid):
                raise RuntimeError("could not open Diagnostics page")
            if not self.press(pid, "Create / Migrate", 20):
                raise RuntimeError("could not press Create / Migrate")
            migrated = self.wait_db(
                lambda s: str(s.get("schema_version") or "").startswith("1.4."), 45)
            if not self.step("db_migrate_gui",
                             str(migrated.get("schema_version") or "").startswith("1.4."),
                             schema_version=migrated.get("schema_version")):
                raise RuntimeError("fresh database did not migrate")
            self.insert_cli_fixture(wrapper)
            if not self.open_workbench(pid):
                raise RuntimeError("could not open 需求工作台")
            if not self.wait_for_token(pid, "任务看板（0 条需求）", 20):
                raise RuntimeError("fresh board is not empty")
            self.step("fresh_board_empty", True)

            # Create the Work Item through the real form (real OS keystrokes).
            self.sh([self.axctl, "front", str(pid)])
            self.press(pid, "需求标题", 15)
            time.sleep(0.4)
            self.sh([self.keyctl, "type", TITLE])
            time.sleep(0.4)
            self.press(pid, "需求描述", 15)
            time.sleep(0.4)
            self.sh([self.keyctl, "type", DESC])
            time.sleep(0.4)
            created = self.press(pid, "创建需求", 20) and self.wait_for_token(pid, TITLE, 25)
            st = self.wait_db(lambda s: any(r[1] == TITLE for r in s.get("work_items", [])), 20)
            items = st.get("work_items", [])
            row = next((r for r in items if r[1] == TITLE), None)
            if not self.step("create_work_item_gui", created and row is not None,
                             work_item_id=row[0] if row else None,
                             status=row[2] if row else None):
                raise RuntimeError("work item create failed")
            if not self.wait_for_token(pid, "待开始（1）", 15):
                raise RuntimeError("board did not show the new item in 待开始")
            self.step("board_shows_todo", True)

            # Dispatch through the real form + real ACP.
            self.sh([self.axctl, "front", str(pid)])
            self.press(pid, "分发需求", 15)
            time.sleep(0.7)
            self.sh([self.keyctl, "key", "Down"])
            time.sleep(0.3)
            self.sh([self.keyctl, "key", "Return"])
            time.sleep(0.6)
            self.press(pid, "分发 CLI", 15)
            time.sleep(0.7)
            self.sh([self.keyctl, "key", "Down"])
            time.sleep(0.3)
            self.sh([self.keyctl, "key", "Return"])
            time.sleep(0.6)
            self.press(pid, "分发 prompt", 15)
            time.sleep(0.4)
            self.sh([self.keyctl, "type", PROMPT])
            time.sleep(0.4)
            if not self.press(pid, "发起分发", 20):
                raise RuntimeError("could not press 发起分发")

            deadline = time.time() + self.args.timeout
            dispatched = failed = False
            while time.time() < deadline:
                d = self.dump(pid)
                if "state=DISPATCHED" in d:
                    dispatched = True
                    break
                if "state=FAILED" in d:
                    failed = True
                    break
                time.sleep(1.0)
            if not self.step("dispatch_gui", dispatched and not failed,
                             failed=failed, wait_s=self.args.timeout):
                raise RuntimeError("real dispatch did not report DISPATCHED")
            completed = self.wait_db(
                lambda s: any(r[2] == "completed" for r in s.get("runs", [])), 30)
            logs = completed.get("completion_logs", [])
            output_ok = any(EXPECT in str(payload) for _, payload in logs)
            if not self.step("acp_completed_persisted", output_ok,
                             runs=len(completed.get("runs", [])),
                             completion_logs=len(logs)):
                raise RuntimeError("no persisted ACP completion with the expected output")

            # Recovery card in the GUI (D7) + board auto-advance to 完成 (D8).
            recovered_gui = self.wait_for_token(pid, EXPECT, 20)
            board_advanced = self.wait_for_token(pid, "完成（1）", 20)
            st2 = self.db_state()
            auto_ok = any(r[1] == TITLE and r[2] == "accepted" for r in st2.get("work_items", []))
            if not self.step("recover_output_in_gui", recovered_gui):
                raise RuntimeError("recovery card did not show the real output")
            if not self.step("board_auto_advanced_to_done", board_advanced and auto_ok,
                             db_status=next((r[2] for r in st2.get("work_items", [])
                                             if r[1] == TITLE), None)):
                raise RuntimeError("board did not auto-advance to 完成")
            self.screenshot(pid, "e2e-phase1.png")
            self.stop(proc, out, err)
            proc, out, err = None, None, None

            # Phase 2: full restart, verify everything persisted.
            proc2, out2, err2 = self.launch("phase2")
            pid2 = proc2.pid
            if not self.open_diagnostics(pid2):
                raise RuntimeError("could not open Diagnostics page after restart")
            self.press(pid2, "Start / Reconnect Daemon", 15)
            self.wait_for_token(pid2, "RUNNING", 25)
            if not self.open_workbench(pid2):
                raise RuntimeError("could not open 需求工作台 after restart")
            gui_item = self.wait_for_token(pid2, TITLE, 20)
            gui_done = self.wait_for_token(pid2, "完成（1）", 20)
            gui_session = self.wait_for_token(pid2, "会话记录（1）", 20)
            st3 = self.db_state()
            db_ok = (any(r[1] == TITLE and r[2] == "accepted" for r in st3.get("work_items", []))
                     and any(r[2] == "completed" for r in st3.get("runs", []))
                     and any(EXPECT in str(p) for _, p in st3.get("completion_logs", [])))
            if not self.step("restart_recovery", gui_item and gui_done and gui_session and db_ok,
                             gui_item=gui_item, gui_done=gui_done, gui_session=gui_session,
                             db_ok=db_ok):
                raise RuntimeError("state did not survive the restart")
            self.screenshot(pid2, "e2e-after-restart.png")
            ok = True
        except Exception as exc:  # noqa: BLE001
            self.step("smoke_aborted", False, error=repr(exc))
        finally:
            self.stop(proc, out, err)
            self.stop(proc2, out2, err2)
            self.restore_db()
            self.report["db_restored"] = True
            shutil.rmtree(self.tools, ignore_errors=True)

        self.report["steps"] = self.steps
        self.report["verdict"] = "PASS" if ok else "FAIL"
        (self.evidence / "report.json").write_text(
            json.dumps(self.report, ensure_ascii=False, indent=2), encoding="utf-8")
        (self.evidence / "gate.json").write_text(
            json.dumps({"scenario": "M0-D9-E2E-SMOKE", "head": head,
                        "real_client_operation": "PASS" if ok else "FAIL",
                        "verdict": self.report["verdict"],
                        "screenshots": ["screenshots/e2e-phase1.png",
                                        "screenshots/e2e-after-restart.png"]},
                       ensure_ascii=False, indent=2), encoding="utf-8")
        print(f"M0-D9 smoke: {self.report['verdict']}")
        return 0 if ok else 1


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="M0-D9 end-to-end real-client smoke")
    parser.add_argument("--binary", default=str(DEFAULT_BINARY),
                        help="maestro-desktop release binary (default: shared cargo target)")
    parser.add_argument("--skip-build", action="store_true",
                        help="do not rebuild even if the binary is not stamped with HEAD")
    parser.add_argument("--cli-wrapper", default="",
                        help="executable that forwards `--acp` to a logged-in CLI "
                             "(default: auto-detect /Applications/CodeBuddy CN.app)")
    parser.add_argument("--evidence-dir", default=str(DEFAULT_EVIDENCE))
    parser.add_argument("--timeout", type=int, default=SCRIPT_TIMEOUT_MS // 1000,
                        help="seconds to wait for the real ACP dispatch")
    args = parser.parse_args(argv)
    if args.timeout < 10:
        print("ERROR: --timeout must be >= 10 seconds", file=sys.stderr)
        return 2
    return Smoke(args).run()


if __name__ == "__main__":
    sys.exit(main())
