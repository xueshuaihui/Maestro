#!/usr/bin/env python3
"""M1-D1 demo: multi-round dispatch on one Work Item (real GUI + real ACP).

Two consecutive dispatches of the SAME Work Item through the real
`maestro-desktop` GUI + real logged-in CodeBuddy CN CLI over ACP:

    1. fresh isolated SQLite database (real DB backed up and restored in a
       `finally` block, so the demo never pollutes real data);
    2. migrate via Diagnostics (`Create / Migrate`), create one Work Item via
       the real form (real OS keystrokes);
    3. round 1: type a real prompt and dispatch -> run_no=1 completed, output
       persisted and shown in the GUI;
    4. round 2: replace the prompt and dispatch the SAME item again ->
       run_no=2 with its own run id / stream, round 1 history untouched;
    5. click each session row to recover that round's own output in the UI;
    6. quit cleanly, relaunch, and verify both rounds + both outputs survive
       from the GUI and from SQLite.

Outputs (under `--evidence-dir`, default `evidence/m1-d1/`):
    report.json + gate.json + screenshots/d1-*.png

Exit codes: 0 all PASS / 1 verification FAIL / 2 usage error / 3 environment.
"""
from __future__ import annotations

import argparse
import importlib.util
import json
import shutil
import sqlite3
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def _load(path: Path, name: str):
    spec = importlib.util.spec_from_file_location(name, path)
    assert spec is not None and spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


m0_smoke = _load(ROOT / "scripts/m0_smoke.py", "maestro_m0_smoke")
m0_acc = _load(ROOT / "scripts/m0_acceptance.py", "maestro_m0_acceptance")

TITLE = "M1-D1-MULTI-ROUND"
DESC = "M1-D1 多轮执行底座 Demo（同一需求连续两轮分发）"
PROMPT1 = "Reply with exactly: M1-ROUND-1-OK"
PROMPT2 = "Reply with exactly: M1-ROUND-2-OK"
EXPECT1 = "M1-ROUND-1-OK"
EXPECT2 = "M1-ROUND-2-OK"
CLI_ID = "cli-m1-d1"
CLI_NAME = "CodeBuddy CN (m1-d1)"

# Click helper that picks the TOPMOST visible AX element containing the
# needle, so a session-table row wins over the recovered-output card (which
# also repeats the selected workflow_run_id lower on the page).
ROWCTL_SWIFT = r'''import Cocoa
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
func frame(_ el: AXUIElement) -> (CGPoint, CGSize)? {
    guard let pv = attr(el, kAXPositionAttribute as String),
          let sv = attr(el, kAXSizeAttribute as String) else { return nil }
    var pt = CGPoint.zero
    var sz = CGSize.zero
    AXValueGetValue(pv as! AXValue, .cgPoint, &pt)
    AXValueGetValue(sv as! AXValue, .cgSize, &sz)
    return (pt, sz)
}
func collect(_ e: AXUIElement, _ needle: String, _ depth: Int, _ out: inout [AXUIElement]) {
    if depth > 120 { return }
    let fields = [kAXTitleAttribute, kAXValueAttribute, kAXDescriptionAttribute, kAXHelpAttribute]
    for f in fields {
        if strVal(e, f as String).contains(needle) { out.append(e); break }
    }
    for c in children(e) { collect(c, needle, depth + 1, &out) }
}
func activate(_ pid: Int32) {
    if let r = NSRunningApplication(processIdentifier: pid) { _ = r.activate(options: [.activateAllWindows]) }
}
let args = CommandLine.arguments
guard args.count >= 4, let pid = Int32(args[1]) else { exit(2) }
let needle = args[2]
if args[3] == "scroll" {
    let dy = Int32(args[2]) ?? 0
    activate(pid)
    usleep(200_000)
    var center = CGPoint(x: 640, y: 400)
    if let app = AXUIElementCreateApplication(pid) as AXUIElement?,
       let v = attr(app, kAXWindowsAttribute as String), let ws = v as? [AXUIElement],
       let w = ws.first, let (pt, sz) = frame(w) {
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
    exit(0)
}
guard args[3] == "click" else { exit(2) }
let app = AXUIElementCreateApplication(pid)
guard let v = attr(app, kAXWindowsAttribute as String), let windows = v as? [AXUIElement] else { exit(3) }
var hits: [AXUIElement] = []
for w in windows {
    guard let (wp, ws) = frame(w) else { continue }
    var local: [AXUIElement] = []
    collect(w, needle, 0, &local)
    for el in local {
        guard let (pt, sz) = frame(el), sz.width > 0, sz.height > 0 else { continue }
        let cx = pt.x + sz.width / 2.0
        let cy = pt.y + sz.height / 2.0
        if cx >= wp.x && cx <= wp.x + ws.width && cy >= wp.y && cy <= wp.y + ws.height {
            hits.append(el)
        }
    }
}
guard !hits.isEmpty else { print("NOT_FOUND"); exit(3) }
hits.sort { a, b in
    guard let fa = frame(a), let fb = frame(b) else { return false }
    if fa.0.y != fb.0.y { return fa.0.y < fb.0.y }
    return fa.0.x < fb.0.x
}
let el = hits[0]
guard let (pt, sz) = frame(el) else { exit(3) }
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
'''


class MultiRoundDemo(m0_acc.Acceptance):
    def __init__(self, args: argparse.Namespace) -> None:
        super().__init__(args)
        self.evidence = Path(args.evidence_dir).resolve()
        self.logs = self.evidence / "logs"
        self.shots = self.evidence / "screenshots"
        self.demo = self.evidence / "demo"
        self.rowctl = ""
        self.report = {
            "scenario": "M1-D1-MULTI-ROUND",
            "head": "",
            "steps": [],
            "rounds": [],
        }

    # ---------- tooling ----------
    def compile_tools(self) -> bool:
        if not super().compile_tools():
            return False
        swiftc = shutil.which("swiftc")
        if not swiftc:
            return False
        src = self.tools / "rowctl.swift"
        src.write_text(ROWCTL_SWIFT, encoding="utf-8")
        out = self.tools / "rowctl"
        r = subprocess.run([swiftc, "-O", str(src), "-o", str(out)],
                           capture_output=True, text=True)
        if r.returncode != 0:
            print(f"ERROR: compiling rowctl failed: {r.stderr[-800:]}", file=sys.stderr)
            return False
        self.rowctl = str(out)
        return True

    def scroll_wheel(self, pid: int, dy: int) -> None:
        self.sh([self.rowctl, str(pid), str(dy), "scroll"])
        time.sleep(0.4)

    def click_row(self, pid: int, needle: str, card_fragment: str,
                  offsets: tuple[int, ...] = (-900, -1000, -800, -1100, -700, -1200)) -> tuple[bool, str]:
        """Scroll back to the top, then try a few vertical offsets until a
        topmost visible click on `run_id` switches the recovered-output card
        to that exact round."""
        last = ""
        for offset in offsets:
            self.scroll_wheel(pid, 6000)
            self.scroll_wheel(pid, offset)
            r = self.sh([self.rowctl, str(pid), needle, "click"])
            last = (r.stdout or r.stderr).strip()
            if r.returncode == 0 and self.wait_for_token(pid, card_fragment, 4):
                return True, last
        return False, last

    # ---------- fixture ----------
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
                 "fp-m1-d1-cn", '["1"]', '{"acp":true}', "discovered", "healthy", "valid",
                 "available", "manual", "m1-d1", now, now, now),
            )
            con.commit()
        finally:
            con.close()

    # ---------- DB readback ----------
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

            if has_table("workflow_runs"):
                out["runs_detail"] = con.execute(
                    "SELECT workflow_run_id, work_item_id, state, run_no FROM workflow_runs "
                    "ORDER BY run_no ASC").fetchall()
            if has_table("execution_streams"):
                out["streams"] = con.execute(
                    "SELECT workflow_run_id, stream_id FROM execution_streams "
                    "ORDER BY workflow_run_id").fetchall()
            if has_table("execution_log_records"):
                out["completion_logs_detail"] = con.execute(
                    "SELECT workflow_run_id, payload_json FROM execution_log_records "
                    "WHERE event_type = 'acp.prompt.completed' ORDER BY recorded_at, seq").fetchall()
            if has_table("events"):
                out["run_events"] = con.execute(
                    "SELECT aggregate_id, payload_json FROM events "
                    "WHERE event_type = 'workflow.run.state.changed' ORDER BY cursor").fetchall()
            return out
        finally:
            con.close()

    # ---------- typing helpers ----------
    def replace_into(self, pid: int, label: str, text: str, attempts: int = 3) -> bool:
        """Focus a controlled textarea and replace its content: Cmd+A then
        type the whole string with real CGEvent keystrokes."""
        for attempt in range(attempts):
            self.activate(pid)
            if attempt > 0:
                self.click_text(pid, label)
                time.sleep(0.3)
            self.press(pid, label, 15)
            time.sleep(0.5)
            self.sh([self.keyctl, "clear"])
            time.sleep(0.3)
            kt = self.sh([self.keyctl, "type", text])
            time.sleep(0.5)
            if text in self.dump(pid):
                return True
            print(f"  [debug] replace_into label={label!r} attempt={attempt} "
                  f"keyctl_rc={kt.returncode} err={kt.stderr.strip()!r}", flush=True)
        return False

    # ---------- flow helpers ----------
    def select_combo(self, pid: int, label: str) -> bool:
        self.activate(pid)
        self.press(pid, label, 15)
        time.sleep(0.7)
        self.sh([self.keyctl, "key", "Down"])
        time.sleep(0.3)
        self.sh([self.keyctl, "key", "Return"])
        time.sleep(0.6)
        return True

    def wait_db(self, predicate, timeout_s: float = 45) -> dict[str, object]:
        deadline = time.time() + timeout_s
        state = self.db_state()
        while time.time() < deadline:
            state = self.db_state()
            if predicate(state):
                return state
            time.sleep(0.5)
        return state

    def dispatch_round(self, pid: int, prompt: str, expect: str, round_no: int,
                       timeout_s: int) -> bool:
        if not self.replace_into(pid, "分发 prompt", prompt):
            self.step(f"round{round_no}_prompt_typed", False)
            return False
        self.step(f"round{round_no}_prompt_typed", True)
        if not self.press(pid, "发起分发", 20):
            self.step(f"round{round_no}_dispatch_pressed", False)
            return False
        deadline = time.time() + timeout_s
        dispatched = failed = False
        while time.time() < deadline:
            d = self.dump(pid)
            if "state=DISPATCHED" in d and f"run_no={round_no}" in d:
                dispatched = True
                break
            if "state=FAILED" in d:
                failed = True
                break
            time.sleep(1.0)
        return self.step(f"round{round_no}_dispatched_gui", dispatched and not failed,
                         failed=failed, run_no=round_no)

    def find_run(self, state: dict[str, object], run_no: int) -> tuple[str, str, int] | None:
        for row in state.get("runs_detail", []):
            if int(row[3]) == run_no:
                return str(row[0]), str(row[2]), int(row[3])
        return None

    # ---------- main flow ----------
    def run(self) -> int:
        for directory in (self.evidence, self.logs, self.shots, self.demo):
            directory.mkdir(parents=True, exist_ok=True)
        head = self.head()
        self.report["head"] = head
        print(f"M1-D1 multi-round demo | head={head}")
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
        proc: subprocess.Popen[bytes] | None = None
        proc2: subprocess.Popen[bytes] | None = None
        out = err = out2 = err2 = None
        ok = False
        try:
            # ---------------- Phase 1 ----------------
            proc, out, err = self.launch("phase1")
            pid = proc.pid
            if not self.wait_for_token(pid, "AXWindow", 45):
                raise RuntimeError("real client window did not appear")
            self.sh([self.axctl, "front", str(pid)])
            if not self.open_diagnostics(pid):
                raise RuntimeError("could not open Diagnostics / daemon RUNNING")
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
            self.sh([self.axctl, "front", str(pid)])
            typed_title = self.type_into(pid, "需求标题", TITLE)
            typed_desc = self.type_into(pid, "需求描述", DESC)
            self.step("create_form_inputs_visible", typed_title and typed_desc)
            created = self.press(pid, "创建需求", 20) and self.wait_for_token(pid, TITLE, 25)
            st = self.wait_db(lambda s: any(r[1] == TITLE for r in s.get("work_items", [])), 20)
            row = next((r for r in st.get("work_items", []) if r[1] == TITLE), None)
            if not self.step("create_work_item_gui", created and row is not None,
                             work_item_id=row[0] if row else None,
                             status=row[2] if row else None):
                raise RuntimeError("work item create failed")
            work_item_id = str(row[0])
            self.report["work_item_id"] = work_item_id

            # Choose the requirement + discovered CLI for both rounds.
            self.select_combo(pid, "分发需求")
            self.select_combo(pid, "分发 CLI")
            self.wait_for_token(pid, TITLE, 10)

            # Round 1 ----------------------------------------------------
            if not self.dispatch_round(pid, PROMPT1, EXPECT1, 1, self.args.timeout):
                raise RuntimeError("round 1 dispatch did not report DISPATCHED run_no=1")
            st1 = self.wait_db(
                lambda s: bool(self.find_run(s, 1) and self.find_run(s, 1)[1] == "completed"), 30)
            run1 = self.find_run(st1, 1)
            run1_id = run1[0] if run1 else ""
            logs1 = [(str(rid), json.loads(str(payload)))
                     for rid, payload in st1.get("completion_logs_detail", [])]
            # The real CLI's assistant_text may include its visible preamble, so
            # require this round's exact prompt + expected token, and that the
            # other round's token is absent (rounds stay isolated).
            out1_ok = any(rid == run1_id
                          and EXPECT1 in str(data.get("assistant_text", ""))
                          and EXPECT2 not in str(data.get("assistant_text", ""))
                          and data.get("prompt") == PROMPT1
                          and data.get("stop_reason") == "end_turn"
                          for rid, data in logs1)
            # The prompt textarea itself contains EXPECT1, so require the D7
            # recovery card to show this exact run id + terminal reason too.
            gui1 = (bool(run1_id)
                    and self.wait_for_token(pid, f"workflow_run_id={run1_id}", 20)
                    and self.wait_for_token(pid, "stop_reason=end_turn", 10)
                    and self.wait_for_token(pid, EXPECT1, 10))
            sess1 = self.wait_for_token(pid, "会话记录（1）", 20)
            self.step("round1_acp_completed", out1_ok and gui1 and sess1,
                      output_persisted=out1_ok, gui_output=gui1, session_row=sess1,
                      debug=[[rid, data.get("assistant_text"), data.get("prompt"),
                              data.get("stop_reason")] for rid, data in logs1])
            self.screenshot(pid, "d1-round1-done.png")
            if not (run1 and out1_ok and gui1):
                raise RuntimeError("round 1 did not complete with persisted output")

            # Round 2 (same Work Item) -----------------------------------
            if not self.dispatch_round(pid, PROMPT2, EXPECT2, 2, self.args.timeout):
                raise RuntimeError("round 2 dispatch did not report DISPATCHED run_no=2")
            # The recovered card echoes round 1's prompt in its output, so the
            # textarea replacement is checked against round 2's exact persisted
            # prompt below instead of the whole AX dump.
            st2 = self.wait_db(
                lambda s: len(s.get("runs_detail", [])) == 2
                and all(r[2] == "completed" for r in s.get("runs_detail", [])), 30)
            runs2 = st2.get("runs_detail", [])
            run1_id, _, _, run1_no = runs2[0] if len(runs2) > 0 else ("", "", "", 0)
            run2_id, _, _, run2_no = runs2[1] if len(runs2) > 1 else ("", "", "", 0)
            logs2 = [(str(rid), json.loads(str(payload)))
                     for rid, payload in st2.get("completion_logs_detail", [])]
            out1_still = (any(rid == run1_id
                              and EXPECT1 in str(data.get("assistant_text", ""))
                              and EXPECT2 not in str(data.get("assistant_text", ""))
                              and data.get("prompt") == PROMPT1
                              for rid, data in logs2)
                          and len({rid for rid, _ in logs2}) == 2)
            out2_ok = any(rid == run2_id
                          and EXPECT2 in str(data.get("assistant_text", ""))
                          and EXPECT1 not in str(data.get("assistant_text", ""))
                          and data.get("prompt") == PROMPT2
                          and data.get("stop_reason") == "end_turn"
                          for rid, data in logs2)
            distinct_ids = bool(run1_id and run2_id and run1_id != run2_id)
            gui2 = (bool(run2_id)
                    and self.wait_for_token(pid, f"workflow_run_id={run2_id}", 20)
                    and self.wait_for_token(pid, "stop_reason=end_turn", 10)
                    and self.wait_for_token(pid, EXPECT2, 10))
            sess2 = self.wait_for_token(pid, "会话记录（2）", 20)
            cap2_ok = (len(runs2) == 2 and int(run1_no) == 1 and int(run2_no) == 2
                       and distinct_ids and out1_still and out2_ok and gui2 and sess2)
            self.step("round2_same_item_run_no_2_history_kept", cap2_ok,
                      runs=len(runs2), run_nos=[int(r[3]) for r in runs2],
                      distinct_run_ids=distinct_ids, round1_output_kept=out1_still,
                      round2_output_persisted=out2_ok, gui_output=gui2, session_rows=sess2,
                      debug=[[rid, data.get("assistant_text"), data.get("prompt"),
                              data.get("stop_reason")] for rid, data in logs2])
            self.screenshot(pid, "d1-round2-done.png")
            self.report["rounds"] = [
                {"run_no": 1, "workflow_run_id": run1_id, "state": "completed",
                 "expect": EXPECT1, "persisted": out1_still},
                {"run_no": 2, "workflow_run_id": run2_id, "state": "completed",
                 "expect": EXPECT2, "persisted": out2_ok},
            ]
            if not cap2_ok:
                raise RuntimeError("second round did not preserve multi-round history")

            # Recall each round's own output by clicking its session row.
            clicked1, click1_out = self.click_row(
                pid, "第 1 轮", f"workflow_run_id={run1_id} stop_reason=end_turn")
            recall1 = self.wait_for_token(pid, EXPECT1, 10)
            round1_label = self.wait_for_token(pid, f"第 1 轮", 10)
            card1_ok = f"workflow_run_id={run1_id} stop_reason=end_turn" in self.dump(pid)
            self.step("round1_recall_in_gui", clicked1 and card1_ok and recall1 and round1_label,
                      click=click1_out, card_round1=card1_ok, output=recall1,
                      round_label=round1_label)
            self.screenshot(pid, "d1-round1-recall.png")
            clicked2, click2_out = self.click_row(
                pid, "第 2 轮", f"workflow_run_id={run2_id} stop_reason=end_turn")
            recall2 = self.wait_for_token(pid, EXPECT2, 10)
            gone1 = f"workflow_run_id={run1_id} stop_reason" not in self.dump(pid)
            card2_ok = f"workflow_run_id={run2_id} stop_reason=end_turn" in self.dump(pid)
            self.step("round2_recall_in_gui", clicked2 and card2_ok and recall2 and gone1,
                      click=click2_out, card_round2=card2_ok, output=recall2,
                      previous_output_replaced=gone1)
            self.screenshot(pid, "d1-round2-recall.png")

            # Clean exit between phases.
            exit_clean, exit_code = self.stop_clean(proc, out, err, graceful=True)
            proc, out, err = None, None, None
            self.step("clean_exit", exit_clean and exit_code == 0, exit_code=exit_code)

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
            gui_sess = self.wait_for_token(pid2, "会话记录（2）", 20)
            gui_done = self.wait_for_token(pid2, "完成（1）", 20)
            st3 = self.db_state()
            db_runs = st3.get("runs_detail", [])
            logs3 = [(str(rid), json.loads(str(payload)))
                     for rid, payload in st3.get("completion_logs_detail", [])]
            db_ok = (len(db_runs) == 2
                     and [int(r[3]) for r in db_runs] == [1, 2]
                     and all(r[2] == "completed" for r in db_runs)
                     and any(rid == run1_id and EXPECT1 in str(data.get("assistant_text", ""))
                             for rid, data in logs3)
                     and any(rid == run2_id and EXPECT2 in str(data.get("assistant_text", ""))
                             for rid, data in logs3))
            clicked_r1, _ = self.click_row(
                pid2, "第 1 轮", f"workflow_run_id={run1_id} stop_reason=end_turn")
            card_r1 = f"workflow_run_id={run1_id} stop_reason=end_turn" in self.dump(pid2)
            recall_r1 = self.wait_for_token(pid2, EXPECT1, 10)
            clicked_r2, _ = self.click_row(
                pid2, "第 2 轮", f"workflow_run_id={run2_id} stop_reason=end_turn")
            card_r2 = f"workflow_run_id={run2_id} stop_reason=end_turn" in self.dump(pid2)
            recall_r2 = self.wait_for_token(pid2, EXPECT2, 10)
            gone_r1 = f"workflow_run_id={run1_id} stop_reason" not in self.dump(pid2)
            self.screenshot(pid2, "d1-after-restart.png")
            restart_ok = (gui_item and gui_sess and gui_done and db_ok
                          and clicked_r1 and card_r1 and recall_r1
                          and clicked_r2 and card_r2 and recall_r2 and gone_r1)
            self.step("restart_multi_round_recovery", restart_ok,
                      gui_item=gui_item, gui_sessions=gui_sess, gui_done=gui_done,
                      db_ok=db_ok, recall_round1=recall_r1, recall_round2=recall_r2,
                      card_switched=gone_r1)
            ok = restart_ok
        except Exception as exc:  # noqa: BLE001
            self.step("demo_aborted", False, error=repr(exc))
            ok = False
        finally:
            self.stop_clean(proc, out, err)
            self.stop_clean(proc2, out2, err2)
            self.restore_db()
            self.report["db_restored"] = True
            shutil.rmtree(self.tools, ignore_errors=True)

        self.report["steps"] = self.steps
        self.report["verdict"] = "PASS" if ok else "FAIL"
        self.report["screenshots"] = [f"screenshots/{name}" for name in (
            "d1-round1-done.png", "d1-round2-done.png", "d1-round1-recall.png",
            "d1-round2-recall.png", "d1-after-restart.png",
        )]
        (self.evidence / "report.json").write_text(
            json.dumps(self.report, ensure_ascii=False, indent=2), encoding="utf-8")
        (self.evidence / "gate.json").write_text(
            json.dumps({
                "scenario": "M1-D1-MULTI-ROUND",
                "head": head,
                "real_client_operation": "PASS" if ok else "FAIL",
                "verdict": "PASS" if ok else "FAIL",
                "rounds": self.report.get("rounds", []),
                "screenshots": self.report["screenshots"],
            }, ensure_ascii=False, indent=2), encoding="utf-8")
        print(f"M1-D1 multi-round demo: {self.report['verdict']}")
        return 0 if ok else 1


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="M1-D1 multi-round real-client demo")
    parser.add_argument("--binary", default=str(m0_smoke.DEFAULT_BINARY),
                        help="maestro-desktop release binary (default: shared cargo target)")
    parser.add_argument("--skip-build", action="store_true",
                        help="do not rebuild even if the binary is not stamped with HEAD")
    parser.add_argument("--cli-wrapper", default="",
                        help="executable that forwards `--acp` to a logged-in CLI")
    parser.add_argument("--evidence-dir", default=str(ROOT / "evidence/m1-d1"))
    parser.add_argument("--timeout", type=int, default=180,
                        help="seconds to wait for each real ACP dispatch")
    args = parser.parse_args(argv)
    if args.timeout < 10:
        print("ERROR: --timeout must be >= 10 seconds", file=sys.stderr)
        return 2
    return MultiRoundDemo(args).run()


if __name__ == "__main__":
    sys.exit(main())
