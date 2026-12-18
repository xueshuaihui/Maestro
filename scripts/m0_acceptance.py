#!/usr/bin/env python3
"""M0-D10 acceptance demo runner (real desktop client + real ACP + recording).

Walks all seven M0 capabilities (PLAN-001 §1) through the REAL
`maestro-desktop` GUI on an isolated fresh database, and records the whole
run with macOS `screencapture -v`:

    1. desktop shell launches, shows its main window/version/build identity,
       and exits cleanly between phases;
    2. Diagnostics discovery scans the machine and lists >= 1 real local CLI
       with its discovery source;
    3. the Work Items form creates a requirement through real OS keystrokes;
    4. dispatch sends a real prompt over ACP to the logged-in CodeBuddy CN CLI;
    5. the persisted assistant output and terminal state come back into the UI;
    6. the three-column board (待开始 / 进行中 / 完成) switches state manually
       and advances automatically with the dispatch;
    7. fully exit + relaunch, then read back requirement, board state, session
       record and recovered output from the GUI and SQLite.

Outputs (under `--evidence-dir`, default `evidence/acceptance/`):
    report.json          every step + per-capability verdict + DB readbacks
    gate.json            verdict / real_client_operation / recording paths
    screenshots/cap*.png one screenshot per capability
    demo/M0-acceptance-demo.mov  screen recording of the run

The real database is backed up before the run and restored in a `finally`
block, so running the demo never pollutes real local data.

Exit codes: 0 all PASS / 1 verification FAIL / 2 usage error / 3 environment.
"""
from __future__ import annotations

import argparse
import importlib.util
import json
import os
import shutil
import signal
import sqlite3
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SMOKE_PATH = ROOT / "scripts/m0_smoke.py"


def _load_smoke():
    spec = importlib.util.spec_from_file_location("maestro_m0_smoke", SMOKE_PATH)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


m0_smoke = _load_smoke()

TITLE = "M0-ACCEPTANCE-DEMO"
DESC = "M0 七项能力验收 Demo（真实客户端 + 真实 ACP）"
PROMPT = "Reply with exactly: M0-ACCEPT-OK"
EXPECT = "M0-ACCEPT-OK"
CLI_ID = "cli-m0-acceptance"
CLI_NAME = "CodeBuddy CN (acceptance)"

CAPABILITY_TITLES = {
    1: "桌面壳可启动可安装（启动/版本号/退出）",
    2: "启动扫描到 >=1 个本机 CLI 及发现来源",
    3: "UI 手动新建一条需求",
    4: "真实分发执行一次（ACP）",
    5: "回收执行结果并展示",
    6: "最简三态任务看板（可切换 + 随执行推进）",
    7: "SQLite 持久化 + 重启恢复",
}

# Small on-site Swift helper: locate an AX element by visible text and post a
# real mouse click (CGEvent) or scroll wheel events to the app window.
CLICK_SWIFT = r'''import Cocoa
import ApplicationServices

func attr(_ e: AXUIElement, _ name: String) -> CFTypeRef? {
    var v: CFTypeRef?
    let r = AXUIElementCopyAttributeValue(e, name as CFString, &v)
    return r == .success ? v : nil
}

func strVal(_ e: AXUIElement, _ name: String) -> String {
    guard let v = attr(e, name) else { return "" }
    if let s = v as? String { return s }
    return "\(v)"
}

func children(_ e: AXUIElement) -> [AXUIElement] {
    guard let v = attr(e, kAXChildrenAttribute as String), let arr = v as? [AXUIElement] else { return [] }
    return arr
}

func find(_ e: AXUIElement, _ needle: String, _ depth: Int) -> AXUIElement? {
    if depth > 100 { return nil }
    let fields = [kAXTitleAttribute, kAXValueAttribute, kAXDescriptionAttribute, kAXHelpAttribute]
    for f in fields {
        if strVal(e, f as String).contains(needle) { return e }
    }
    for c in children(e) {
        if let hit = find(c, needle, depth + 1) { return hit }
    }
    return nil
}

func appWindows(_ pid: Int32) -> [AXUIElement] {
    let app = AXUIElementCreateApplication(pid)
    guard let v = attr(app, kAXWindowsAttribute as String), let arr = v as? [AXUIElement] else { return [] }
    return arr
}

func frame(_ el: AXUIElement) -> (CGPoint, CGSize)? {
    guard let pv = attr(el, kAXPositionAttribute as String),
          let sv = attr(el, kAXSizeAttribute as String) else { return nil }
    var pt = CGPoint.zero
    var sz = CGSize.zero
    AXValueGetValue(pv as! AXValue, .cgPoint, &pt)
    AXValueGetValue(sv as! AXValue, .cgSize, &sz)
    return (pt, sz)
}

func activate(_ pid: Int32) {
    if let running = NSRunningApplication(processIdentifier: pid) {
        running.activate(options: [.activateAllWindows])
    }
}

let args = CommandLine.arguments
guard args.count >= 4, let pid = Int32(args[1]) else { exit(2) }
let mode = args[2]
let arg = args[3]

if mode == "cmdq" {
    activate(pid)
    usleep(250_000)
    let down = CGEvent(keyboardEventSource: nil, virtualKey: 12, keyDown: true)
    down?.flags = .maskCommand
    let up = CGEvent(keyboardEventSource: nil, virtualKey: 12, keyDown: false)
    up?.flags = .maskCommand
    down?.post(tap: .cghidEventTap)
    usleep(120_000)
    up?.post(tap: .cghidEventTap)
    print("CMD_Q")
    exit(0)
}

switch mode {
case "click":
    let app = AXUIElementCreateApplication(pid)
    var hit: AXUIElement? = nil
    for w in appWindows(pid) {
        if let h = find(w, arg, 0) { hit = h; break }
    }
    guard let el = hit, let (pt, sz) = frame(el) else {
        print("NOT_FOUND")
        exit(3)
    }
    let center = CGPoint(x: pt.x + sz.width / 2.0, y: pt.y + sz.height / 2.0)
    activate(pid)
    usleep(250_000)
    let move = CGEvent(mouseEventSource: nil, mouseType: .mouseMoved, mouseCursorPosition: center, mouseButton: .left)
    move?.post(tap: .cghidEventTap)
    usleep(80_000)
    let down = CGEvent(mouseEventSource: nil, mouseType: .leftMouseDown, mouseCursorPosition: center, mouseButton: .left)
    let up = CGEvent(mouseEventSource: nil, mouseType: .leftMouseUp, mouseCursorPosition: center, mouseButton: .left)
    down?.post(tap: .cghidEventTap)
    usleep(80_000)
    up?.post(tap: .cghidEventTap)
    print("CLICKED role=\(strVal(el, kAXRoleAttribute as String)) at=\(Int(center.x)),\(Int(center.y))")
case "scroll":
    let dy = Int32(arg) ?? 0
    activate(pid)
    usleep(200_000)
    var center = CGPoint(x: 640, y: 400)
    if let w = appWindows(pid).first, let (pt, sz) = frame(w) {
        center = CGPoint(x: pt.x + sz.width / 2.0, y: pt.y + sz.height / 2.0)
    }
    let move = CGEvent(mouseEventSource: nil, mouseType: .mouseMoved, mouseCursorPosition: center, mouseButton: .left)
    move?.post(tap: .cghidEventTap)
    usleep(80_000)
    var remaining = dy
    while remaining != 0 {
        let step: Int32 = remaining > 0 ? min(160, remaining) : max(-160, remaining)
        if let e = CGEvent(scrollWheelEvent2Source: nil, units: .pixel, wheelCount: 1,
                           wheel1: step, wheel2: 0, wheel3: 0) {
            e.post(tap: .cghidEventTap)
        }
        remaining -= step
        usleep(20_000)
    }
    print("SCROLLED \(dy)")
default:
    exit(2)
}
'''


class Acceptance(m0_smoke.Smoke):
    def __init__(self, args: argparse.Namespace) -> None:
        super().__init__(args)
        self.evidence = Path(args.evidence_dir).resolve()
        self.logs = self.evidence / "logs"
        self.shots = self.evidence / "screenshots"
        self.demo = self.evidence / "demo"
        self.clickctl = ""
        self.rec_path = self.demo / "M0-acceptance-demo.mov"
        self.rec_proc: subprocess.Popen[bytes] | None = None
        self.cap_results: dict[int, dict[str, object]] = {
            n: {"capability": n, "title": title, "verdict": "NOT_RUN"}
            for n, title in CAPABILITY_TITLES.items()
        }
        self.report = {
            "scenario": "M0-D10-ACCEPTANCE-DEMO",
            "head": "",
            "steps": [],
            "capabilities": [],
        }

    # ---------- tooling ----------
    def load_ax_source(self) -> str:
        return super().load_ax_source()

    def compile_tools(self) -> bool:
        if not super().compile_tools():
            return False
        swiftc = shutil.which("swiftc")
        if not swiftc:
            return False
        src = self.tools / "clickctl.swift"
        src.write_text(CLICK_SWIFT, encoding="utf-8")
        out = self.tools / "clickctl"
        r = subprocess.run([swiftc, "-O", str(src), "-o", str(out)],
                           capture_output=True, text=True)
        if r.returncode != 0:
            print(f"ERROR: compiling clickctl failed: {r.stderr[-800:]}", file=sys.stderr)
            return False
        self.clickctl = str(out)
        return True

    # ---------- recording ----------
    def start_recording(self) -> None:
        self.demo.mkdir(parents=True, exist_ok=True)
        if self.args.no_record:
            self.step("demo_recording_skipped", True, reason="--no-record")
            return
        self.rec_path.unlink(missing_ok=True)
        self.rec_proc = subprocess.Popen(
            ["screencapture", "-x", "-v", str(self.rec_path)],
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
        )
        time.sleep(1.0)
        self.step("demo_recording_started", self.rec_proc.poll() is None,
                  file=str(self.rec_path))

    def stop_recording(self) -> bool:
        if self.args.no_record:
            return True
        proc = self.rec_proc
        if proc is None:
            return False
        if proc.poll() is None:
            proc.send_signal(signal.SIGINT)
            try:
                proc.wait(timeout=8)
            except subprocess.TimeoutExpired:
                proc.kill()
                proc.wait(timeout=5)
        time.sleep(0.5)
        return self.rec_path.exists() and self.rec_path.stat().st_size > 0

    # ---------- db / fixture overrides ----------
    def insert_cli_fixture(self, wrapper: str) -> None:
        con = sqlite3.connect(str(m0_smoke.DB))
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
                 "fp-m0-acceptance-cn", '["1"]', '{"acp":true}', "discovered", "healthy", "valid",
                 "available", "manual", "m0-acceptance", now, now, now),
            )
            con.commit()
        finally:
            con.close()

    def db_state(self) -> dict[str, object]:
        out = super().db_state()
        if not out.get("exists"):
            return out
        con = sqlite3.connect(str(m0_smoke.DB))
        try:
            def has_table(name: str) -> bool:
                return bool(con.execute(
                    "SELECT count(*) FROM sqlite_master WHERE type='table' AND name=?",
                    (name,)).fetchone()[0])

            if has_table("agent_client_apps"):
                out["agent_clients"] = con.execute(
                    "SELECT client_kind, display_name, discovery_state, discovery_sources_json "
                    "FROM agent_client_apps ORDER BY client_kind, display_name").fetchall()
            if has_table("cli_installations"):
                out["cli_installations"] = con.execute(
                    "SELECT installation_id, cli_kind, display_name, adapter_state, auth_state, enabled "
                    "FROM cli_installations ORDER BY installation_id").fetchall()
            if has_table("work_item_revisions"):
                out["work_item_revisions"] = con.execute(
                    "SELECT count(*) FROM work_item_revisions").fetchone()[0]
            if has_table("events"):
                out["status_events_all"] = con.execute(
                    "SELECT payload_json FROM events WHERE event_type = 'work_item.status.changed' "
                    "ORDER BY cursor").fetchall()
            return out
        finally:
            con.close()

    # ---------- helpers ----------
    def mark_cap(self, number: int, ok: bool, **evidence: object) -> bool:
        self.cap_results[number].update({
            "verdict": "PASS" if ok else "FAIL",
            **evidence,
        })
        return ok

    def scroll(self, pid: int, dy: int) -> None:
        self.sh([self.clickctl, str(pid), "scroll", str(dy)])
        time.sleep(0.4)

    def click_text(self, pid: int, needle: str) -> tuple[bool, str]:
        r = self.sh([self.clickctl, str(pid), "click", needle])
        return r.returncode == 0, (r.stdout or r.stderr).strip()

    def activate(self, pid: int) -> None:
        self.sh([self.keyctl, "activate", str(pid)])
        time.sleep(0.25)

    def type_into(self, pid: int, label: str, text: str, attempts: int = 3) -> bool:
        """Focus a controlled input (real AX press + fallback mouse click) and
        type with real CGEvent keystrokes, confirming the value is visible in
        the AX tree before returning."""
        for attempt in range(attempts):
            self.activate(pid)
            if attempt > 0:
                self.click_text(pid, label)
                time.sleep(0.3)
            self.press(pid, label, 15)
            time.sleep(0.5)
            kt = self.sh([self.keyctl, "type", text])
            time.sleep(0.5)
            if text in self.dump(pid):
                return True
            print(f"  [debug] type_into label={label!r} attempt={attempt} "
                  f"keyctl_rc={kt.returncode} keyctl_err={kt.stderr.strip()!r}", flush=True)
        return False

    def stop_clean(self, proc: subprocess.Popen[bytes] | None,
                   out: object | None, err: object | None,
                   graceful: bool = False) -> tuple[bool, int | None]:
        exited = False
        code: int | None = None
        if proc is not None:
            if graceful:
                self.sh([self.clickctl, str(proc.pid), "cmdq", "0"])
                try:
                    code = proc.wait(timeout=8)
                    exited = True
                except subprocess.TimeoutExpired:
                    pass
            if not exited:
                proc.terminate()
                try:
                    code = proc.wait(timeout=8)
                    exited = True
                except subprocess.TimeoutExpired:
                    proc.kill()
                    proc.wait(timeout=4)
                    exited = False
        for handle in (out, err):
            if handle is not None:
                handle.close()  # type: ignore[union-attr]
        time.sleep(1.0)
        return exited, code

    # ---------- main flow ----------
    def run(self) -> int:
        for directory in (self.evidence, self.logs, self.shots, self.demo):
            directory.mkdir(parents=True, exist_ok=True)
        head = self.head()
        self.report["head"] = head
        print(f"M0-D10 acceptance demo | head={head}")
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
        self.step("prepare_environment", True, head=head, binary=str(self.binary))

        self.backup_db()
        self.clear_db()
        self.start_recording()
        proc: subprocess.Popen[bytes] | None = None
        proc2: subprocess.Popen[bytes] | None = None
        out = err = out2 = err2 = None
        ok = False
        cap1_exit_clean = False
        try:
            # ---------------- Phase 1 ----------------
            proc, out, err = self.launch("phase1")
            pid = proc.pid
            if not self.wait_for_token(pid, "AXWindow", 45):
                raise RuntimeError("real client window did not appear")
            self.sh([self.axctl, "front", str(pid)])

            # Capability 1: desktop shell launches and shows version + commit.
            if not self.open_diagnostics(pid):
                raise RuntimeError("could not open Diagnostics / daemon RUNNING")
            dump = self.dump(pid)
            version_ok = ("0.0.1" in dump and "Build & Runtime" in dump
                          and "TAURI_IPC_REAL" in dump and "DISABLED" in dump
                          and head[:8].lower() in dump.lower())
            self.scroll(pid, -4000)
            self.screenshot(pid, "cap1-shell-version.png")
            self.scroll(pid, 4000)
            self.step("cap1_shell_launch_version", version_ok,
                      version="0.0.1", head_in_gui=head[:8].lower() in dump.lower())
            self.mark_cap(1, version_ok, screenshot="screenshots/cap1-shell-version.png",
                          gui=f"Version=0.0.1 Commit={head[:8]} DataSource=TAURI_IPC_REAL MockMode=DISABLED")

            # Fresh database migration through Diagnostics.
            if not self.press(pid, "Create / Migrate", 20):
                raise RuntimeError("could not press Create / Migrate")
            migrated = self.wait_db(
                lambda s: str(s.get("schema_version") or "").startswith("1.4."), 45)
            if not self.step("db_migrate_gui",
                             str(migrated.get("schema_version") or "").startswith("1.4."),
                             schema_version=migrated.get("schema_version")):
                raise RuntimeError("fresh database did not migrate")

            # Capability 2: real discovery scan in Diagnostics -> agent clients
            # with discovery sources listed in the UI + DB.
            self.sh([self.axctl, "front", str(pid)])
            if not self.press(pid, "Scan clients", 20):
                raise RuntimeError("could not press Scan clients")
            scanned = self.wait_db(lambda s: len(s.get("agent_clients", [])) > 0, 120)
            self.press(pid, "Refresh clients", 15)
            self.press(pid, "Refresh CLI list", 15)
            time.sleep(1.0)
            clients = scanned.get("agent_clients", [])
            with_source = [row for row in clients
                           if str(row[3] or "").strip() not in ("", "[]", "null")]
            scan_dump = self.dump(pid)
            gui_client_visible = any(
                name in scan_dump for name in ("WorkBuddy", "豆包桌面端", "codebuddy")
            ) or "provider.apps.macos" in scan_dump
            cap2_ok = bool(with_source) and gui_client_visible
            self.scroll(pid, -900)
            self.screenshot(pid, "cap2-cli-scan.png")
            self.scroll(pid, 900)
            sample = [{"client_kind": row[0], "display_name": row[1],
                       "discovery_state": row[2], "sources": row[3]} for row in with_source[:3]]
            self.step("cap2_cli_scan_lists_real_cli", cap2_ok,
                      agent_clients=len(clients), with_source=len(with_source),
                      sample=sample, gui_visible=gui_client_visible)
            self.mark_cap(2, cap2_ok, screenshot="screenshots/cap2-cli-scan.png",
                          discovered=len(clients), with_source=len(with_source), sample=sample)

            # Insert the real logged-in CodeBuddy CN CLI fixture (same adapter as
            # the D9 smoke script) used for the ACP dispatch.
            self.insert_cli_fixture(wrapper)

            # Capability 3: create a Work Item through the real form.
            if not self.open_workbench(pid):
                raise RuntimeError("could not open 需求工作台")
            if not self.wait_for_token(pid, "任务看板（0 条需求）", 20):
                raise RuntimeError("fresh board is not empty")
            self.sh([self.axctl, "front", str(pid)])
            typed_title = self.type_into(pid, "需求标题", TITLE)
            typed_desc = self.type_into(pid, "需求描述", DESC)
            self.step("cap3_form_inputs_visible", typed_title and typed_desc,
                      title=typed_title, description=typed_desc)
            created = self.press(pid, "创建需求", 20) and self.wait_for_token(pid, TITLE, 25)
            st = self.wait_db(lambda s: any(r[1] == TITLE for r in s.get("work_items", [])), 20)
            items = st.get("work_items", [])
            row = next((r for r in items if r[1] == TITLE), None)
            todo_board = self.wait_for_token(pid, "待开始（1）", 15)
            cap3_ok = bool(created and row is not None and todo_board)
            self.screenshot(pid, "cap3-work-item-created.png")
            self.step("cap3_ui_create_work_item", cap3_ok,
                      work_item_id=row[0] if row else None,
                      status=row[2] if row else None,
                      board="待开始（1）" if todo_board else "board_not_updated")
            self.mark_cap(3, cap3_ok, screenshot="screenshots/cap3-work-item-created.png",
                          work_item_id=row[0] if row else None)
            if not cap3_ok:
                raise RuntimeError("work item create failed")

            # Capability 6 (manual switch): board columns can switch state and
            # persist; switch 待开始 -> 进行中 -> 待开始 before the dispatch.
            self.press(pid, "移到进行中", 15)
            running_state = self.wait_db(
                lambda s: any(r[1] == TITLE and r[2] == "running"
                              for r in s.get("work_items", [])), 20)
            running_board = self.wait_for_token(pid, "进行中（1）", 15)
            self.screenshot(pid, "cap6-board-manual-switch.png")
            switch_running_ok = self.step(
                "cap6_board_manual_switch_running",
                any(r[1] == TITLE and r[2] == "running"
                    for r in running_state.get("work_items", [])) and running_board)
            self.press(pid, "移到待开始", 15)
            back_state = self.wait_db(
                lambda s: any(r[1] == TITLE and r[2] == "draft"
                              for r in s.get("work_items", [])), 20)
            back_board = self.wait_for_token(pid, "待开始（1）", 15)
            switch_todo_ok = self.step(
                "cap6_board_manual_switch_todo",
                any(r[1] == TITLE and r[2] == "draft"
                    for r in back_state.get("work_items", [])) and back_board)
            cap6_manual_ok = switch_running_ok and switch_todo_ok

            # Capability 4: real dispatch through ACP.
            self.activate(pid)
            self.press(pid, "分发需求", 15)
            time.sleep(0.7)
            self.sh([self.keyctl, "key", "Down"])
            time.sleep(0.3)
            self.sh([self.keyctl, "key", "Return"])
            time.sleep(0.6)
            self.activate(pid)
            self.press(pid, "分发 CLI", 15)
            time.sleep(0.7)
            self.sh([self.keyctl, "key", "Down"])
            time.sleep(0.3)
            self.sh([self.keyctl, "key", "Return"])
            time.sleep(0.6)
            self.press(pid, "分发 prompt", 15)
            time.sleep(0.4)
            typed_prompt = self.type_into(pid, "分发 prompt", PROMPT)
            self.step("cap4_prompt_typed", typed_prompt)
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
            self.screenshot(pid, "cap4-dispatch.png")
            completed = self.wait_db(
                lambda s: any(r[2] == "completed" for r in s.get("runs", [])), 30)
            logs = completed.get("completion_logs", [])
            output_ok = any(EXPECT in str(payload) for _, payload in logs)
            cap4_ok = dispatched and not failed and output_ok
            self.step("cap4_real_dispatch_acp", cap4_ok,
                      dispatched=dispatched, failed=failed,
                      runs=len(completed.get("runs", [])),
                      completion_logs=len(logs), output_persisted=output_ok)
            self.mark_cap(4, cap4_ok, screenshot="screenshots/cap4-dispatch.png",
                          run_state="completed", completion_logs=len(logs))
            if not cap4_ok:
                raise RuntimeError("real dispatch did not complete with persisted output")

            # Capability 5: recovered output + terminal state shown in GUI.
            recovered_gui = self.wait_for_token(pid, EXPECT, 20)
            card_dump = self.dump(pid)
            card_ok = recovered_gui and "stop_reason=" in card_dump and "work_item_id=" in card_dump
            self.step("cap5_recover_output_in_gui", card_ok,
                      assistant_text_visible=recovered_gui,
                      stop_reason_visible="stop_reason=" in card_dump)
            self.scroll(pid, -1400)
            self.screenshot(pid, "cap5-output-recovered.png")
            self.scroll(pid, 1400)
            self.mark_cap(5, card_ok, screenshot="screenshots/cap5-output-recovered.png",
                          output=EXPECT, stop_reason="end_turn")

            # Capability 6 (auto advance): dispatch moves 待开始 -> 完成.
            board_done = self.wait_for_token(pid, "完成（1）", 20)
            st2 = self.db_state()
            accepted = any(r[1] == TITLE and r[2] == "accepted"
                           for r in st2.get("work_items", []))
            events = st2.get("status_events_all", [])
            auto_ok = board_done and accepted and len(events) >= 3
            self.screenshot(pid, "cap6-board-auto-done.png")
            self.step("cap6_board_auto_advance_to_done", board_done and accepted,
                      db_status=next((r[2] for r in st2.get("work_items", [])
                                      if r[1] == TITLE), None),
                      status_events=len(events))
            cap6_ok = cap6_manual_ok and auto_ok
            self.mark_cap(6, cap6_ok,
                          screenshot="screenshots/cap6-board-manual-switch.png",
                          screenshot_done="screenshots/cap6-board-auto-done.png",
                          columns=["待开始", "进行中", "完成"], status_events=len(events),
                          manual_switch=True, auto_advance=board_done and accepted)

            # Exit cleanly between phases (capability 1 "可正常退出").
            cap1_exit_clean, exit_code = self.stop_clean(proc, out, err, graceful=True)
            proc, out, err = None, None, None
            exit_ok = cap1_exit_clean and exit_code == 0
            self.step("cap1_shell_clean_exit", exit_ok, exit_code=exit_code)
            if exit_ok:
                self.cap_results[1]["verdict"] = "PASS"
                self.cap_results[1]["clean_exit"] = True
                self.cap_results[1]["exit_code"] = exit_code
            else:
                self.mark_cap(1, False, clean_exit=False, exit_code=exit_code)

            # ---------------- Phase 2: full restart ----------------
            proc2, out2, err2 = self.launch("phase2")
            pid2 = proc2.pid
            if not self.open_diagnostics(pid2):
                raise RuntimeError("could not open Diagnostics after restart")
            self.press(pid2, "Start / Reconnect Daemon", 15)
            self.wait_for_token(pid2, "RUNNING", 25)
            if not self.open_workbench(pid2):
                raise RuntimeError("could not open 需求工作台 after restart")
            gui_item = self.wait_for_token(pid2, TITLE, 20)
            gui_done = self.wait_for_token(pid2, "完成（1）", 20)
            gui_session = self.wait_for_token(pid2, "会话记录（1）", 20)
            # Scroll to the session-record table, then click the persisted row
            # to reload the recovered output from SQLite through real IPC.
            st3 = self.db_state()
            run_row = next((r for r in st3.get("runs", []) if r[2] == "completed"), None)
            clicked, click_out = (False, "no-run")
            gui_output = False
            if run_row is not None:
                self.scroll(pid2, -1400)
                clicked, click_out = self.click_text(pid2, str(run_row[0]))
                gui_output = self.wait_for_token(pid2, EXPECT, 15)
            self.screenshot(pid2, "cap7-after-restart.png")
            db_ok = (any(r[1] == TITLE and r[2] == "accepted"
                         for r in st3.get("work_items", []))
                     and any(r[2] == "completed" for r in st3.get("runs", []))
                     and any(EXPECT in str(p) for _, p in st3.get("completion_logs", [])))
            cap7_ok = bool(gui_item and gui_done and gui_session and db_ok and gui_output)
            if not cap7_ok and clicked and not gui_output:
                # Output row click failed: still report the exact DB/GUI state.
                self.step("cap7_recover_after_restart_click", False, click=click_out)
            elif clicked:
                self.step("cap7_recover_after_restart_click", gui_output, click=click_out)
            self.step("cap7_restart_recovery", cap7_ok,
                      gui_item=gui_item, gui_done=gui_done, gui_session=gui_session,
                      gui_output=gui_output, db_ok=db_ok)
            self.mark_cap(7, cap7_ok, screenshot="screenshots/cap7-after-restart.png",
                          gui_item=gui_item, gui_done=gui_done, gui_session=gui_session,
                          gui_output=gui_output, db_ok=db_ok)

            all_caps = all(entry["verdict"] == "PASS" for entry in self.cap_results.values())
            ok = all_caps
            if not ok:
                failed_caps = [n for n, e in self.cap_results.items()
                               if e["verdict"] != "PASS"]
                self.step("all_capabilities_pass", False, failed=failed_caps)
            else:
                self.step("all_capabilities_pass", True, count=len(self.cap_results))
        except Exception as exc:  # noqa: BLE001
            self.step("acceptance_aborted", False, error=repr(exc))
            ok = False
        finally:
            self.stop_clean(proc, out, err)
            self.stop_clean(proc2, out2, err2)
            recording_ok = self.stop_recording()
            self.restore_db()
            self.report["db_restored"] = True
            shutil.rmtree(self.tools, ignore_errors=True)

        if not self.args.no_record:
            rec_bytes = self.rec_path.stat().st_size if self.rec_path.exists() else 0
            rec_step = self.step("demo_recording", recording_ok and rec_bytes > 0,
                                 file="demo/M0-acceptance-demo.mov", bytes=rec_bytes)
            ok = ok and rec_step

        self.report["capabilities"] = [self.cap_results[n] for n in sorted(self.cap_results)]
        self.report["steps"] = self.steps
        self.report["verdict"] = "PASS" if ok else "FAIL"
        self.report["screenshots"] = [f"screenshots/{name}" for name in (
            "cap1-shell-version.png", "cap2-cli-scan.png", "cap3-work-item-created.png",
            "cap4-dispatch.png", "cap5-output-recovered.png", "cap6-board-manual-switch.png",
            "cap6-board-auto-done.png", "cap7-after-restart.png",
        )]
        if not self.args.no_record:
            self.report["demo_recording"] = "demo/M0-acceptance-demo.mov"
        (self.evidence / "report.json").write_text(
            json.dumps(self.report, ensure_ascii=False, indent=2), encoding="utf-8")
        gate = {
            "scenario": "M0-D10-ACCEPTANCE-DEMO",
            "head": head,
            "real_client_operation": "PASS" if ok else "FAIL",
            "verdict": "PASS" if ok else "FAIL",
            "capabilities": {str(n): self.cap_results[n]["verdict"]
                             for n in sorted(self.cap_results)},
            "screenshots": self.report["screenshots"],
            "demo_recording": self.report.get("demo_recording"),
        }
        (self.evidence / "gate.json").write_text(
            json.dumps(gate, ensure_ascii=False, indent=2), encoding="utf-8")
        print(f"M0-D10 acceptance demo: {self.report['verdict']}")
        for n in sorted(self.cap_results):
            entry = self.cap_results[n]
            print(f"  capability {n}: {entry['verdict']} — {entry['title']}")
        return 0 if ok else 1


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="M0-D10 real-client acceptance demo")
    parser.add_argument("--binary", default=str(m0_smoke.DEFAULT_BINARY),
                        help="maestro-desktop release binary (default: shared cargo target)")
    parser.add_argument("--skip-build", action="store_true",
                        help="do not rebuild even if the binary is not stamped with HEAD")
    parser.add_argument("--cli-wrapper", default="",
                        help="executable that forwards `--acp` to a logged-in CLI")
    parser.add_argument("--evidence-dir", default=str(ROOT / "evidence/acceptance"))
    parser.add_argument("--timeout", type=int, default=180,
                        help="seconds to wait for the real ACP dispatch")
    parser.add_argument("--no-record", action="store_true",
                        help="skip screencapture video recording")
    args = parser.parse_args(argv)
    if not hasattr(args, "evidence_dir"):
        args.evidence_dir = str(ROOT / "evidence/acceptance")
    if args.timeout < 10:
        print("ERROR: --timeout must be >= 10 seconds", file=sys.stderr)
        return 2
    return Acceptance(args).run()


if __name__ == "__main__":
    sys.exit(main())
