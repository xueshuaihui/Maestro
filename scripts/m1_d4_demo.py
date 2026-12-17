#!/usr/bin/env python3
"""M1-D4 demo: log observability + M1 full-chain acceptance on the real client.

Through the real `maestro-desktop` GUI + real ACP processes on an isolated
fresh database (real DB backed up and restored in `finally`):

    1. migrate via Diagnostics, create one Work Item via the real form;
    2. failure round against a real ACP helper that returns a server error ->
       terminal `failed`, readable error, board 待开始, result card shows
       `终态=失败（failed） 耗时=... started_at=... ended_at=...`;
    3. retry the same Work Item with the real logged-in CodeBuddy CN CLI ->
       run_no=2 `completed`, output recovered, board 完成, history retained;
    4. third round against a real slow ACP helper (8s) -> accepted `running`
       immediately, result card shows running + no duration yet, then auto
       recovers `completed` with a real measured duration (seconds);
    5. observability filters in the GUI: run state filter (仅失败/仅完成) and
       invocation-log filter (仅完成事件/仅失败事件（错误）) narrow the tables
       and restore `会话记录（N）` / `调用日志（N）` when reset;
    6. quit cleanly, relaunch -> three runs (failed/completed/completed),
       errors, outputs, timings and filters all read back from SQLite/GUI.

Outputs under `--evidence-dir` (default `evidence/m1-d4/`): report.json,
gate.json, screenshots/d4-*.png, optional demo/*.mov recording.

Exit codes: 0 all PASS / 1 verification FAIL / 2 usage / 3 environment.
"""
from __future__ import annotations

import argparse
import importlib.util
import json
import re
import shutil
import signal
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
m1_d1 = _load(ROOT / "scripts/m1_d1_demo.py", "maestro_m1_d1_demo")

TITLE = "M1-D4-OBSERVABILITY"
DESC = "M1-D4 日志可观测 + M1 全链路验收 Demo（终态/耗时/错误/筛选）"
PROMPT_FAIL = "M1-D4 failure round prompt"
PROMPT_OK = "Reply with exactly: M1-D4-RETRY-OK"
EXPECT_OK = "M1-D4-RETRY-OK"
PROMPT_SLOW = "M1-D4 slow round prompt"
EXPECT_SLOW = "M1-D4-SLOW-OK"
BROKEN_ID = "cli-m1-d4-1-broken"
BROKEN_NAME = "Broken ACP CLI (m1-d4)"
OK_ID = "cli-m1-d4-2-ok"
OK_NAME = "CodeBuddy CN (m1-d4 ok)"
SLOW_ID = "cli-m1-d4-3-slow"
SLOW_NAME = "Slow ACP CLI (m1-d4)"
FAIL_TOKEN = "ACP server error -32000: simulated M1-D4 ACP failure"
SLOW_SECONDS = 8.0

BROKEN_ACP = r'''#!/usr/bin/env python3
import json
import sys

for line in sys.stdin:
    line = line.strip()
    if not line:
        continue
    request = json.loads(line)
    rid = request.get("id")
    method = request.get("method")
    if method == "initialize":
        response = {"jsonrpc": "2.0", "id": rid, "result": {"protocolVersion": 1}}
    elif method == "session/new":
        response = {"jsonrpc": "2.0", "id": rid, "result": {"sessionId": "sess-m1-d4-broken"}}
    elif method == "session/prompt":
        response = {"jsonrpc": "2.0", "id": rid, "error": {
            "code": -32000, "message": "simulated M1-D4 ACP failure"}}
    else:
        response = {"jsonrpc": "2.0", "id": rid, "result": {}}
    print(json.dumps(response), flush=True)
    if method == "session/prompt":
        break
'''

SLOW_ACP = r'''#!/usr/bin/env python3
import json
import sys
import time

for line in sys.stdin:
    line = line.strip()
    if not line:
        continue
    request = json.loads(line)
    rid = request.get("id")
    method = request.get("method")
    if method == "initialize":
        response = {"jsonrpc": "2.0", "id": rid, "result": {"protocolVersion": 1}}
    elif method == "session/new":
        response = {"jsonrpc": "2.0", "id": rid, "result": {"sessionId": "sess-m1-d4-slow"}}
    elif method == "session/prompt":
        time.sleep(__SLOW_SECONDS__)
        update = {"jsonrpc": "2.0", "method": "session/update", "params": {
            "sessionId": "sess-m1-d4-slow",
            "update": {"sessionUpdate": "agent_message_chunk",
                       "content": {"type": "text", "text": "__EXPECT__"}}}}
        print(json.dumps(update), flush=True)
        response = {"jsonrpc": "2.0", "id": rid, "result": {"stopReason": "end_turn"}}
    else:
        response = {"jsonrpc": "2.0", "id": rid, "result": {}}
    print(json.dumps(response), flush=True)
    if method == "session/prompt":
        break
'''.replace("__SLOW_SECONDS__", str(SLOW_SECONDS)).replace("__EXPECT__", EXPECT_SLOW)

SUMMARY_RE = re.compile(
    r"终态=(失败|完成|运行中)（(failed|completed|running)） 耗时=(\S+) "
    r"started_at=([^\s\]]+) ended_at=([^\s\]]+)"
)


def duration_to_ms(text: str) -> int | None:
    if text == "—":
        return None
    if text.endswith("ms"):
        return int(text[:-2])
    if text.endswith("s") and "m " not in text:
        return round(float(text[:-1]) * 1000)
    match = re.fullmatch(r"(\d+)m (\d+)s", text)
    if match:
        return (int(match.group(1)) * 60 + int(match.group(2))) * 1000
    return None


class ObservabilityDemo(m1_d1.MultiRoundDemo):
    def __init__(self, args: argparse.Namespace) -> None:
        super().__init__(args)
        self.evidence = Path(args.evidence_dir).resolve()
        self.logs = self.evidence / "logs"
        self.shots = self.evidence / "screenshots"
        self.demo = self.evidence / "demo"
        self.report = {
            "scenario": "M1-D4-OBSERVABILITY",
            "head": "",
            "steps": [],
        }
        self.rec_path = self.demo / "M1-D4-full-chain-demo.mov"
        self.rec_proc: subprocess.Popen[bytes] | None = None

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
        time.sleep(0.8)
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

    # ---------- fixtures ----------
    def prepare_fixtures(self, wrapper: str) -> None:
        broken = self.tools / "broken-acp.py"
        broken.write_text(BROKEN_ACP, encoding="utf-8")
        broken.chmod(0o755)
        slow = self.tools / "slow-acp.py"
        slow.write_text(SLOW_ACP, encoding="utf-8")
        slow.chmod(0o755)
        con = sqlite3.connect(str(m0_smoke.DB))
        try:
            now = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())
            rows = [
                (BROKEN_ID, BROKEN_NAME, str(broken), "fp-m1-d4-broken"),
                (OK_ID, OK_NAME, wrapper, "fp-m1-d4-ok"),
                (SLOW_ID, SLOW_NAME, str(slow), "fp-m1-d4-slow"),
            ]
            for installation_id, name, executable, fingerprint in rows:
                con.execute(
                    """INSERT OR REPLACE INTO cli_installations
                    (installation_id, cli_kind, display_name, executable_path, normalized_version,
                     version_raw, fingerprint, protocol_versions_json, capability_snapshot_json,
                     discovery_state, health_state, auth_state, adapter_state, source, last_scan_id,
                     last_checked_at, enabled, created_at, updated_at)
                    VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,1,?,?)""",
                    (installation_id, "codebuddy", name, executable, "5.0.0", "5.0.0",
                     fingerprint, '["1"]', '{"acp":true}', "discovered", "healthy", "valid",
                     "available", "manual", "m1-d4", now, now, now),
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
                    "SELECT workflow_run_id, work_item_id, state, run_no, started_at, ended_at "
                    "FROM workflow_runs ORDER BY run_no ASC").fetchall()
            if has_table("execution_log_records"):
                out["logs_detail"] = con.execute(
                    "SELECT workflow_run_id, event_type, payload_json, occurred_at, seq "
                    "FROM execution_log_records "
                    "WHERE event_type IN ('acp.prompt.completed','acp.prompt.failed') "
                    "ORDER BY seq").fetchall()
            return out
        finally:
            con.close()

    def wait_db(self, predicate, timeout_s: float = 45) -> dict[str, object]:
        deadline = time.time() + timeout_s
        state = self.db_state()
        while time.time() < deadline:
            state = self.db_state()
            if predicate(state):
                return state
            time.sleep(0.5)
        return state

    # ---------- GUI helpers ----------
    def choose_option(self, pid: int, select_label: str, option_label: str,
                      option_index: int = 0) -> bool:
        """Open one antd Select by its aria-label and click the visible option
        text through rowctl (used for the CLI selectors)."""
        del option_index
        for _ in range(3):
            self.activate(pid)
            if not self.press(pid, select_label, 15):
                time.sleep(0.5)
                continue
            time.sleep(0.8)
            r = self.sh([self.rowctl, str(pid), option_label, "click"])
            time.sleep(0.6)
            if r.returncode == 0 and self.wait_for_token(pid, option_label, 4):
                return True
            self.sh([self.keyctl, "key", "Escape"])
            time.sleep(0.4)
        return False

    def selected_summary(self, pid: int) -> tuple[str, str, str, str, str] | None:
        match = SUMMARY_RE.search(self.dump(pid))
        if not match:
            return None
        return match.groups()  # label, state, duration, started_at, ended_at

    def snapshot_scroll(self, pid: int, offset: int) -> None:
        self.scroll_wheel(pid, 6000)
        if offset != 0:
            self.scroll_wheel(pid, offset)

    # ---------- flow ----------
    def run(self) -> int:
        for directory in (self.evidence, self.logs, self.shots, self.demo):
            directory.mkdir(parents=True, exist_ok=True)
        head = self.head()
        self.report["head"] = head
        print(f"M1-D4 observability + full-chain demo | head={head}")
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
        self.start_recording()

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

            self.prepare_fixtures(wrapper)
            if not self.step("acp_fixtures_ready",
                             Path(wrapper).exists()
                             and (self.tools / "broken-acp.py").exists()
                             and (self.tools / "slow-acp.py").exists(),
                             broken_cli=BROKEN_NAME, ok_cli=OK_NAME, slow_cli=SLOW_NAME,
                             slow_seconds=SLOW_SECONDS):
                raise RuntimeError("ACP fixtures missing")

            if not self.open_workbench(pid):
                raise RuntimeError("could not open 需求工作台")
            if not self.wait_for_token(pid, "任务看板（0 条需求）", 20):
                raise RuntimeError("fresh board is not empty")
            self.sh([self.axctl, "front", str(pid)])
            typed_title = self.type_into(pid, "需求标题", TITLE)
            typed_desc = self.type_into(pid, "需求描述", DESC)
            self.step("create_form_inputs_visible", typed_title and typed_desc)
            created = self.press(pid, "创建需求", 20) and self.wait_for_token(pid, TITLE, 25)
            st = self.wait_db(
                lambda s: any(r[1] == TITLE for r in s.get("work_items", [])), 20)
            row = next((r for r in st.get("work_items", []) if r[1] == TITLE), None)
            if not self.step("create_work_item_gui", created and row is not None,
                             work_item_id=row[0] if row else None,
                             status=row[2] if row else None):
                raise RuntimeError("work item create failed")
            work_item_id = str(row[0])
            self.report["work_item_id"] = work_item_id

            # Choose requirement (only one option).
            self.activate(pid)
            self.press(pid, "分发需求", 15)
            time.sleep(0.7)
            self.sh([self.keyctl, "key", "Down"])
            time.sleep(0.3)
            self.sh([self.keyctl, "key", "Return"])
            time.sleep(0.6)

            # ---------------- Round 1: failure (terminal + error + timing) ----
            if not self.choose_option(pid, "分发 CLI", BROKEN_NAME, 0):
                raise RuntimeError("could not select broken CLI")
            if not self.replace_into(pid, "分发 prompt", PROMPT_FAIL):
                raise RuntimeError("could not type failure prompt")
            if not self.press(pid, "发起分发", 20):
                raise RuntimeError("could not press 发起分发 (failure round)")
            deadline = time.time() + self.args.timeout
            failure_seen = False
            while time.time() < deadline:
                d = self.dump(pid)
                if "state=FAILED" in d and FAIL_TOKEN in d:
                    failure_seen = True
                    break
                time.sleep(0.8)
            st1 = self.wait_db(
                lambda s: len(s.get("runs_detail", [])) == 1
                and s.get("runs_detail", [])[0][2] == "failed", 30)
            runs1 = st1.get("runs_detail", [])
            logs1 = st1.get("logs_detail", [])
            failed_run_id = str(runs1[0][0]) if runs1 else ""
            failed_payload = next(
                (json.loads(str(p)) for _, event, p, _, _ in logs1
                 if event == "acp.prompt.failed"), None)
            failed_log_ok = bool(failed_payload and FAIL_TOKEN in str(failed_payload.get("error")))
            no_completion_log = not any(event == "acp.prompt.completed"
                                        for _, event, _, _, _ in logs1)
            draft_ok = any(r[1] == TITLE and r[2] == "draft"
                           for r in st1.get("work_items", []))
            board_todo = self.wait_for_token(pid, "待开始（1）", 15)
            gui_fail_card = (self.wait_for_token(pid, "执行失败：", 15)
                             and self.wait_for_token(pid, "终态=失败（failed）", 15))
            summary1 = self.selected_summary(pid)
            dur1_ms = duration_to_ms(summary1[2]) if summary1 else None
            timing1_ok = bool(
                summary1 and summary1[0] == "失败" and summary1[1] == "failed"
                and dur1_ms is not None
                and summary1[3] not in ("—", "null")
                and summary1[4] not in ("—", "null")
                and str(runs1[0][4]) not in ("None", "") and str(runs1[0][5]) not in ("None", "")
            )
            fail_ok = (failure_seen and len(runs1) == 1 and runs1[0][2] == "failed"
                       and int(runs1[0][3]) == 1 and failed_log_ok and no_completion_log
                       and draft_ok and board_todo and gui_fail_card and timing1_ok)
            self.step("failure_round_terminal_error_and_timing", fail_ok,
                      gui_outcome_failure=failure_seen, runs=len(runs1),
                      run_state=runs1[0][2] if runs1 else None,
                      run_no=int(runs1[0][3]) if runs1 else None,
                      failed_log_ok=failed_log_ok, completion_log_absent=no_completion_log,
                      db_status_draft=draft_ok, board_todo=board_todo,
                      gui_failure_card=gui_fail_card,
                      summary=summary1, duration_ms=dur1_ms,
                      db_started_at=runs1[0][4] if runs1 else None,
                      db_ended_at=runs1[0][5] if runs1 else None,
                      failed_run_id=failed_run_id)
            if not fail_ok:
                raise RuntimeError("failure round observability did not verify")
            self.report["failed_run_id"] = failed_run_id
            self.snapshot_scroll(pid, -1250)
            self.screenshot(pid, "d4-failure-observability.png")

            # ---------------- observability filters (failure state) ----------
            fail_filter = (self.press(pid, "仅失败", 10)
                           and self.wait_for_token(pid, "会话记录（1/1）", 8))
            c_opt = self.press(pid, "仅完成", 10)
            c_title = self.wait_for_token(pid, "会话记录（0/1）", 8)
            c_empty = self.wait_for_token(pid, "当前会话状态筛选下无匹配记录", 8)
            completed_filter_empty = c_opt and c_title and c_empty
            r_opt = self.press(pid, "全部状态", 10)
            r_title = self.wait_for_token(pid, "会话记录（1）", 8)
            reset_runs = r_opt and r_title
            # Bring the invocation-log card into view before opening its
            # Select so the popup options are clickable inside the window.
            self.snapshot_scroll(pid, 0)
            log_completed_empty = (self.press(pid, "仅完成事件", 10)
                                   and self.wait_for_token(pid, "调用日志（0/1）", 8)
                                   and self.wait_for_token(pid, "当前日志筛选下无匹配日志", 8))
            log_failed_opt = self.press(pid, "仅失败事件", 10)
            log_failed_title = self.wait_for_token(pid, "调用日志（1/1）", 8)
            log_failed_error = self.wait_for_token(pid, FAIL_TOKEN, 8)
            log_failed = log_failed_opt and log_failed_title and log_failed_error
            filtered_ok = (fail_filter and completed_filter_empty and reset_runs
                           and log_completed_empty and log_failed)
            self.step("observability_filters_narrow_tables", filtered_ok,
                      run_filter_failed=fail_filter,
                      run_filter_completed_empty=completed_filter_empty,
                      run_filter_reset=reset_runs,
                      c_opt=c_opt, c_title=c_title, c_empty=c_empty,
                      r_opt=r_opt, r_title=r_title,
                      log_filter_completed_empty=log_completed_empty,
                      log_filter_failed_error=log_failed,
                      log_failed_opt=log_failed_opt,
                      log_failed_title=log_failed_title,
                      log_failed_error=log_failed_error)
            if not filtered_ok:
                raise RuntimeError("observability filters did not narrow the tables")
            self.snapshot_scroll(pid, -1500)
            self.screenshot(pid, "d4-filters-failed.png")
            reset_logs = (self.press(pid, "全部日志", 10)
                          and self.wait_for_token(pid, "调用日志（1）", 8))
            self.step("observability_log_filter_reset", reset_logs)

            # ---------------- Round 2: retry succeeds (multi-round history) ---
            if not self.choose_option(pid, "分发 CLI", OK_NAME, 1):
                raise RuntimeError("could not select working CLI")
            if not self.replace_into(pid, "分发 prompt", PROMPT_OK):
                raise RuntimeError("could not type retry prompt")
            if not self.press(pid, "发起分发", 20):
                raise RuntimeError("could not press 发起分发 (retry)")
            deadline = time.time() + self.args.timeout
            retried = False
            while time.time() < deadline:
                d = self.dump(pid)
                if "state=DISPATCHED" in d and "run_no=2" in d:
                    retried = True
                    break
                time.sleep(0.8)
            st2 = self.wait_db(
                lambda s: len(s.get("runs_detail", [])) == 2
                and s.get("runs_detail", [])[0][2] == "failed"
                and s.get("runs_detail", [])[1][2] == "completed", 60)
            runs2 = st2.get("runs_detail", [])
            logs2 = st2.get("logs_detail", [])
            retry_run_id = str(runs2[1][0]) if len(runs2) > 1 else ""
            failed_kept = any(
                rid == failed_run_id and event == "acp.prompt.failed"
                and FAIL_TOKEN in str(json.loads(str(p)).get("error"))
                for rid, event, p, _, _ in logs2)
            retry_payload = next(
                (json.loads(str(p)) for rid, event, p, _, _ in logs2
                 if rid == retry_run_id and event == "acp.prompt.completed"), None)
            retry_output_ok = bool(
                retry_payload and EXPECT_OK in str(retry_payload.get("assistant_text"))
                and retry_payload.get("prompt") == PROMPT_OK
                and retry_payload.get("stop_reason") == "end_turn")
            accepted_ok = any(r[1] == TITLE and r[2] == "accepted"
                              for r in st2.get("work_items", []))
            board_done = self.wait_for_token(pid, "完成（1）", 20)
            sessions_two = self.wait_for_token(pid, "会话记录（2）", 20)
            gui_output = (self.wait_for_token(pid, EXPECT_OK, 25)
                          and self.wait_for_token(pid, f"workflow_run_id={retry_run_id}", 15)
                          and self.wait_for_token(pid, "终态=完成（completed）", 15))
            summary2 = self.selected_summary(pid)
            dur2_ms = duration_to_ms(summary2[2]) if summary2 else None
            timing2_ok = bool(summary2 and summary2[0] == "完成" and dur2_ms is not None)
            retry_ok = (retried and len(runs2) == 2 and int(runs2[0][3]) == 1
                        and int(runs2[1][3]) == 2 and failed_kept and retry_output_ok
                        and accepted_ok and board_done and sessions_two and gui_output
                        and timing2_ok)
            self.step("retry_round_completed_with_timing_and_history", retry_ok,
                      gui_dispatched_run_no_2=retried, runs=len(runs2),
                      run_nos=[int(r[3]) for r in runs2],
                      run_states=[r[2] for r in runs2],
                      failed_log_kept=failed_kept, retry_output_ok=retry_output_ok,
                      db_status_accepted=accepted_ok, board_done=board_done,
                      session_rows=sessions_two, gui_output=gui_output,
                      summary=summary2, duration_ms=dur2_ms,
                      failed_run_id=failed_run_id, retry_run_id=retry_run_id)
            if not retry_ok:
                raise RuntimeError("retry round observability did not verify")
            self.report["retry_run_id"] = retry_run_id
            self.snapshot_scroll(pid, -1300)
            self.screenshot(pid, "d4-success-observability.png")

            # Recall failed round 1 explicitly to confirm history stays visible.
            clicked_f, _ = self.click_row(pid, "第 1 轮", "执行失败：")
            round1_recall = (clicked_f and FAIL_TOKEN in self.dump(pid)
                             and "终态=失败（failed）" in self.dump(pid))
            self.step("round1_failure_still_recallable", round1_recall)

            # ---------------- Round 3: slow async round while polling -------
            if not self.choose_option(pid, "分发 CLI", SLOW_NAME, 2):
                raise RuntimeError("could not select slow CLI")
            if not self.replace_into(pid, "分发 prompt", PROMPT_SLOW):
                raise RuntimeError("could not type slow prompt")
            t0 = time.monotonic()
            if not self.press(pid, "发起分发", 20):
                raise RuntimeError("could not press 发起分发 (slow round)")
            accepted = False
            run3_running_summary = None
            deadline = time.time() + 8
            while time.time() < deadline:
                d = self.dump(pid)
                if "state=DISPATCHED" in d and "run_no=3" in d and "state=running" in d:
                    accepted = True
                    run3_running_summary = self.selected_summary(pid)
                    break
                time.sleep(0.2)
            accept_elapsed = round(time.monotonic() - t0, 2)
            st3_running = self.wait_db(
                lambda s: len(s.get("runs_detail", [])) == 3
                and s.get("runs_detail", [])[2][2] == "running", 8)
            running_ok = bool(
                accepted and accept_elapsed < 6.0 and len(st3_running.get("runs_detail", [])) == 3
                and st3_running["runs_detail"][2][2] == "running"
                and run3_running_summary is not None
                and run3_running_summary[0] == "运行中"
                and run3_running_summary[1] == "running"
                and run3_running_summary[2] == "—"
                and "终态=运行中（running）" in self.dump(pid)
            )
            self.step("slow_round_accepted_running_without_duration", running_ok,
                      accepted=accepted, accept_elapsed_s=accept_elapsed,
                      running_summary=run3_running_summary)
            if not running_ok:
                raise RuntimeError("slow async round was not accepted as running")
            st3 = self.wait_db(
                lambda s: len(s.get("runs_detail", [])) == 3
                and s.get("runs_detail", [])[2][2] == "completed", 40)
            runs3 = st3.get("runs_detail", [])
            logs3 = st3.get("logs_detail", [])
            slow_run_id = str(runs3[2][0]) if len(runs3) == 3 else ""
            slow_payload = next(
                (json.loads(str(p)) for rid, event, p, _, _ in logs3
                 if rid == slow_run_id and event == "acp.prompt.completed"), None)
            slow_output_ok = bool(
                slow_payload and EXPECT_SLOW in str(slow_payload.get("assistant_text"))
                and slow_payload.get("prompt") == PROMPT_SLOW
                and slow_payload.get("stop_reason") == "end_turn")
            gui_slow = (self.wait_for_token(pid, EXPECT_SLOW, 30)
                        and self.wait_for_token(pid, f"workflow_run_id={slow_run_id}", 20)
                        and self.wait_for_token(pid, "会话记录（3）", 15)
                        and self.wait_for_token(pid, "完成（1）", 15)
                        and self.wait_for_token(pid, "终态=完成（completed）", 15))
            summary3 = self.selected_summary(pid)
            dur3_ms = duration_to_ms(summary3[2]) if summary3 else None
            slow_timing_ok = bool(summary3 and dur3_ms is not None and dur3_ms >= 6000)
            slow_ok = (len(runs3) == 3 and int(runs3[2][3]) == 3
                       and slow_output_ok and gui_slow and slow_timing_ok
                       and str(runs3[2][4]) not in ("None", "")
                       and str(runs3[2][5]) not in ("None", ""))
            self.step("slow_round_completed_with_measured_duration", slow_ok,
                      run_id=slow_run_id, run_no=int(runs3[2][3]) if len(runs3) == 3 else None,
                      slow_output_ok=slow_output_ok, gui_slow_recovered=gui_slow,
                      summary=summary3, duration_ms=dur3_ms,
                      db_started_at=runs3[2][4] if len(runs3) == 3 else None,
                      db_ended_at=runs3[2][5] if len(runs3) == 3 else None)
            if not slow_ok:
                raise RuntimeError("slow round observability did not verify")
            self.report["slow_run_id"] = slow_run_id
            self.report["durations_ms"] = {
                "failed_round": dur1_ms, "retry_round": dur2_ms, "slow_round": dur3_ms,
            }
            self.snapshot_scroll(pid, -1250)
            self.screenshot(pid, "d4-slow-duration.png")

            exit_clean, exit_code = self.stop_clean(proc, out, err, graceful=True)
            proc, out, err = None, None, None
            self.step("clean_exit", exit_clean and exit_code == 0, exit_code=exit_code)
            if not (exit_clean and exit_code == 0):
                raise RuntimeError("clean exit failed")

            # ---------------- Phase 2: restart persistence -------------------
            proc2, out2, err2 = self.launch("phase2")
            pid2 = proc2.pid
            if not self.open_diagnostics(pid2):
                raise RuntimeError("could not open Diagnostics after restart")
            self.press(pid2, "Start / Reconnect Daemon", 15)
            self.wait_for_token(pid2, "RUNNING", 25)
            if not self.open_workbench(pid2):
                raise RuntimeError("could not open 需求工作台 after restart")
            gui_item = self.wait_for_token(pid2, TITLE, 20)
            gui_sess = self.wait_for_token(pid2, "会话记录（3）", 20)
            gui_done = self.wait_for_token(pid2, "完成（1）", 20)
            st4 = self.db_state()
            runs4 = st4.get("runs_detail", [])
            logs4 = st4.get("logs_detail", [])
            db_ok = (len(runs4) == 3
                     and [int(r[3]) for r in runs4] == [1, 2, 3]
                     and [r[2] for r in runs4] == ["failed", "completed", "completed"]
                     and all(r[4] not in ("None", "") and r[5] not in ("None", "")
                             for r in runs4)
                     and any(event == "acp.prompt.failed" and FAIL_TOKEN in str(p)
                             for _, event, p, _, _ in logs4)
                     and any(event == "acp.prompt.completed" and EXPECT_OK in str(p)
                             for _, event, p, _, _ in logs4)
                     and any(event == "acp.prompt.completed" and EXPECT_SLOW in str(p)
                             for _, event, p, _, _ in logs4))
            clicked_r1, _ = self.click_row(pid2, "第 1 轮", "执行失败：")
            r1_after = (clicked_r1 and FAIL_TOKEN in self.dump(pid2)
                        and "终态=失败（failed）" in self.dump(pid2))
            clicked_r2, _ = self.click_row(
                pid2, "第 2 轮", f"workflow_run_id={retry_run_id} stop_reason=end_turn")
            r2_after = (clicked_r2 and EXPECT_OK in self.dump(pid2)
                        and "终态=完成（completed）" in self.dump(pid2))
            clicked_r3, _ = self.click_row(
                pid2, "第 3 轮", f"workflow_run_id={slow_run_id} stop_reason=end_turn")
            r3_after = (clicked_r3 and EXPECT_SLOW in self.dump(pid2)
                        and "终态=完成（completed）" in self.dump(pid2))
            self.snapshot_scroll(pid2, -900)
            filter_after = (self.press(pid2, "仅失败", 10)
                            and self.wait_for_token(pid2, "会话记录（1/3）", 8))
            reset_after = (self.press(pid2, "全部状态", 10)
                           and self.wait_for_token(pid2, "会话记录（3）", 8))
            restart_ok = (gui_item and gui_sess and gui_done and db_ok
                          and r1_after and r2_after and r3_after
                          and filter_after and reset_after)
            self.step("restart_three_rounds_errors_outputs_timings_persist", restart_ok,
                      gui_item=gui_item, gui_sessions=gui_sess, gui_done=gui_done,
                      db_ok=db_ok, round1_failure_visible=r1_after,
                      round2_output_visible=r2_after, round3_output_visible=r3_after,
                      filter_after_restart=filter_after, filter_reset=reset_after,
                      run_states=[r[2] for r in runs4])
            self.snapshot_scroll(pid2, -1200)
            self.screenshot(pid2, "d4-after-restart.png")
            ok = restart_ok
        except Exception as exc:  # noqa: BLE001
            self.step("demo_aborted", False, error=repr(exc))
            ok = False
        finally:
            self.stop_clean(proc, out, err)
            self.stop_clean(proc2, out2, err2)
            recorded = self.stop_recording()
            self.restore_db()
            self.report["db_restored"] = True
            self.report["recording_ok"] = recorded
            shutil.rmtree(self.tools, ignore_errors=True)

        self.report["steps"] = self.steps
        self.report["verdict"] = "PASS" if ok else "FAIL"
        self.report["screenshots"] = [f"screenshots/{name}" for name in (
            "d4-failure-observability.png", "d4-filters-failed.png",
            "d4-success-observability.png", "d4-slow-duration.png",
            "d4-after-restart.png",
        )]
        if self.rec_path.exists() and self.rec_path.stat().st_size > 0:
            self.report["recording"] = f"demo/{self.rec_path.name}"

        def verdict(action: str) -> str:
            return "PASS" if any(
                s["action"] == action and s["verdict"] == "PASS" for s in self.steps
            ) else "FAIL"

        gate = {
            "scenario": "M1-D4-OBSERVABILITY",
            "head": head,
            "real_client_operation": "PASS" if ok else "FAIL",
            "verdict": "PASS" if ok else "FAIL",
            "terminal_error_timing_visible": verdict(
                "failure_round_terminal_error_and_timing"),
            "observability_filters": verdict("observability_filters_narrow_tables"),
            "full_chain_multi_round": verdict(
                "retry_round_completed_with_timing_and_history"),
            "slow_round_duration": verdict("slow_round_completed_with_measured_duration"),
            "restart_persistence": verdict(
                "restart_three_rounds_errors_outputs_timings_persist"),
            "failed_run_id": self.report.get("failed_run_id"),
            "retry_run_id": self.report.get("retry_run_id"),
            "slow_run_id": self.report.get("slow_run_id"),
            "durations_ms": self.report.get("durations_ms"),
            "slow_acp_seconds": SLOW_SECONDS,
            "screenshots": self.report["screenshots"],
            "recording": self.report.get("recording"),
        }
        (self.evidence / "report.json").write_text(
            json.dumps(self.report, ensure_ascii=False, indent=2), encoding="utf-8")
        (self.evidence / "gate.json").write_text(
            json.dumps(gate, ensure_ascii=False, indent=2), encoding="utf-8")
        print(f"M1-D4 observability demo: {self.report['verdict']}")
        return 0 if ok else 1


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="M1-D4 log observability + full-chain demo")
    parser.add_argument("--binary", default=str(m0_smoke.DEFAULT_BINARY),
                        help="maestro-desktop release binary (default: shared cargo target)")
    parser.add_argument("--skip-build", action="store_true",
                        help="do not rebuild even if the binary is not stamped with HEAD")
    parser.add_argument("--cli-wrapper", default="",
                        help="executable that forwards `--acp` to a logged-in CLI")
    parser.add_argument("--no-record", action="store_true",
                        help="skip the screen recording (screenshots still produced)")
    parser.add_argument("--evidence-dir", default=str(ROOT / "evidence/m1-d4"))
    parser.add_argument("--timeout", type=int, default=180,
                        help="seconds to wait for each real ACP round")
    args = parser.parse_args(argv)
    if args.timeout < 10:
        print("ERROR: --timeout must be >= 10 seconds", file=sys.stderr)
        return 2
    return ObservabilityDemo(args).run()


if __name__ == "__main__":
    sys.exit(main())
