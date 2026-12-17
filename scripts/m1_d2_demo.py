#!/usr/bin/env python3
"""M1-D2 demo: ACP failure recovery on the real desktop client.

Through the real `maestro-desktop` GUI + real ACP process plumbing on an
isolated fresh database (real DB backed up and restored in `finally`):

    1. migrate via Diagnostics, create one Work Item via the real form;
    2. dispatch to a real child process that speaks ACP handshake but returns
       a JSON-RPC server error for `session/prompt` -> the run becomes a
       terminal `failed` with a readable error, the Work Item returns to
       待开始, and the failed run + `acp.prompt.failed` log are shown in the GUI;
    3. click the failed session row -> the error card renders the persisted
       readable error (not a blank result);
    4. retry the same Work Item by selecting the real logged-in CodeBuddy CN
       CLI -> new run (run_no=2) completes, round 1 failed history is kept,
       board advances to 完成;
    5. click each round row to recall failure vs success; quit cleanly,
       relaunch, verify both rounds + failure error survive the restart.

Outputs under `--evidence-dir` (default `evidence/m1-d2/`): report.json,
gate.json, screenshots/d2-*.png. Exit codes: 0 PASS / 1 FAIL / 2 usage / 3 env.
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
m1_d1 = _load(ROOT / "scripts/m1_d1_demo.py", "maestro_m1_d1_demo")

TITLE = "M1-D2-FAILURE-RECOVERY"
DESC = "M1-D2 失败/超时恢复 Demo（失败可见、回落待开始、重试成功）"
PROMPT = "Reply with exactly: M1-D2-RETRY-OK"
EXPECT = "M1-D2-RETRY-OK"
BROKEN_ID = "cli-m1-d2-1-broken"
BROKEN_NAME = "Broken ACP CLI (m1-d2)"
OK_ID = "cli-m1-d2-2-ok"
OK_NAME = "CodeBuddy CN (m1-d2 ok)"
FAIL_TOKEN = "ACP server error -32000: simulated M1-D2 ACP failure"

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
        response = {"jsonrpc": "2.0", "id": rid, "result": {"sessionId": "sess-m1-d2-broken"}}
    elif method == "session/prompt":
        response = {"jsonrpc": "2.0", "id": rid, "error": {
            "code": -32000, "message": "simulated M1-D2 ACP failure"}}
    else:
        response = {"jsonrpc": "2.0", "id": rid, "result": {}}
    print(json.dumps(response), flush=True)
    if method == "session/prompt":
        break
'''


class FailureRecoveryDemo(m0_acc.Acceptance):
    def __init__(self, args: argparse.Namespace) -> None:
        super().__init__(args)
        self.evidence = Path(args.evidence_dir).resolve()
        self.logs = self.evidence / "logs"
        self.shots = self.evidence / "screenshots"
        self.demo = self.evidence / "demo"
        self.rowctl = ""
        self.report = {
            "scenario": "M1-D2-FAILURE-RECOVERY",
            "head": "",
            "steps": [],
        }

    # ---------- tooling ----------
    def compile_tools(self) -> bool:
        if not super().compile_tools():
            return False
        swiftc = shutil.which("swiftc")
        if not swiftc:
            return False
        src = self.tools / "rowctl.swift"
        src.write_text(m1_d1.ROWCTL_SWIFT, encoding="utf-8")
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
                  offsets: tuple[int, ...] = (-900, -1000, -800, -1100, -700, -1200)
                  ) -> tuple[bool, str]:
        last = ""
        for offset in offsets:
            self.scroll_wheel(pid, 6000)
            self.scroll_wheel(pid, offset)
            r = self.sh([self.rowctl, str(pid), needle, "click"])
            last = (r.stdout or r.stderr).strip()
            if r.returncode == 0 and self.wait_for_token(pid, card_fragment, 4):
                return True, last
        return False, last

    def replace_into(self, pid: int, label: str, text: str, attempts: int = 3) -> bool:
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

    # ---------- fixtures ----------
    def prepare_broken_cli(self) -> str:
        path = self.tools / "broken-acp.py"
        path.write_text(BROKEN_ACP, encoding="utf-8")
        path.chmod(0o755)
        return str(path)

    def insert_cli_fixture(self, wrapper: str) -> None:
        broken = self.prepare_broken_cli()
        con = sqlite3.connect(str(m0_smoke.DB))
        try:
            now = time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())
            rows = [
                (BROKEN_ID, "codebuddy", BROKEN_NAME, broken, "fp-m1-d2-broken"),
                (OK_ID, "codebuddy", OK_NAME, wrapper, "fp-m1-d2-ok"),
            ]
            for installation_id, kind, name, executable, fingerprint in rows:
                con.execute(
                    """INSERT OR REPLACE INTO cli_installations
                    (installation_id, cli_kind, display_name, executable_path, normalized_version,
                     version_raw, fingerprint, protocol_versions_json, capability_snapshot_json,
                     discovery_state, health_state, auth_state, adapter_state, source, last_scan_id,
                     last_checked_at, enabled, created_at, updated_at)
                    VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,1,?,?)""",
                    (installation_id, kind, name, executable, "5.0.0", "5.0.0",
                     fingerprint, '["1"]', '{"acp":true}', "discovered", "healthy", "valid",
                     "available", "manual", "m1-d2", now, now, now),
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
            if has_table("execution_log_records"):
                out["logs_detail"] = con.execute(
                    "SELECT workflow_run_id, event_type, payload_json FROM execution_log_records "
                    "WHERE event_type IN ('acp.prompt.completed','acp.prompt.failed') "
                    "ORDER BY recorded_at, seq").fetchall()
            if has_table("events"):
                out["run_events"] = con.execute(
                    "SELECT aggregate_id, payload_json FROM events "
                    "WHERE event_type = 'workflow.run.state.changed' ORDER BY cursor").fetchall()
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

    def select_cli_next(self, pid: int, expect_label: str) -> bool:
        """Open the CLI Select and choose the currently active/first or next
        option via real keyboard events, then confirm the label is visible."""
        self.activate(pid)
        self.press(pid, "分发 CLI", 15)
        time.sleep(0.7)
        self.sh([self.keyctl, "key", "Down"])
        time.sleep(0.3)
        self.sh([self.keyctl, "key", "Return"])
        time.sleep(0.6)
        return self.wait_for_token(pid, expect_label, 10)

    # ---------- flow ----------
    def run(self) -> int:
        for directory in (self.evidence, self.logs, self.shots, self.demo):
            directory.mkdir(parents=True, exist_ok=True)
        head = self.head()
        self.report["head"] = head
        print(f"M1-D2 failure recovery demo | head={head}")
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

            # Choose requirement + the broken CLI (first in cli_kind/id order).
            self.activate(pid)
            self.press(pid, "分发需求", 15)
            time.sleep(0.7)
            self.sh([self.keyctl, "key", "Down"])
            time.sleep(0.3)
            self.sh([self.keyctl, "key", "Return"])
            time.sleep(0.6)
            broken_selected = self.select_cli_next(pid, BROKEN_NAME)
            self.step("broken_cli_selected", broken_selected)
            typed_prompt = self.replace_into(pid, "分发 prompt", PROMPT)
            self.step("prompt_typed", typed_prompt)
            if not self.press(pid, "发起分发", 20):
                raise RuntimeError("could not press 发起分发")

            # Failure path: readable error in GUI, failed terminal run, board
            # back to 待开始.
            deadline = time.time() + self.args.timeout
            failure_seen = False
            while time.time() < deadline:
                d = self.dump(pid)
                if "state=FAILED" in d and FAIL_TOKEN in d:
                    failure_seen = True
                    break
                time.sleep(1.0)
            st1 = self.wait_db(
                lambda s: len(s.get("runs_detail", [])) == 1
                and s.get("runs_detail", [])[0][2] == "failed", 25)
            runs1 = st1.get("runs_detail", [])
            logs1 = st1.get("logs_detail", [])
            failed_payload = next((json.loads(str(p)) for _, event, p in logs1
                                   if event == "acp.prompt.failed"), None)
            failed_log_ok = bool(failed_payload and FAIL_TOKEN in str(failed_payload.get("error")))
            no_completion_log = not any(event == "acp.prompt.completed" for _, event, _ in logs1)
            draft_ok = any(r[1] == TITLE and r[2] == "draft"
                           for r in st1.get("work_items", []))
            board_todo = self.wait_for_token(pid, "待开始（1）", 15)
            gui_card_fail = self.wait_for_token(pid, "执行失败：", 15)
            failed_run_id = str(runs1[0][0]) if runs1 else ""
            cap_fail = (failure_seen and len(runs1) == 1 and runs1[0][2] == "failed"
                        and int(runs1[0][3]) == 1 and failed_log_ok and no_completion_log
                        and draft_ok and board_todo and gui_card_fail)
            self.step("failure_terminal_and_board_draft", cap_fail,
                      gui_outcome_failure=failure_seen, runs=len(runs1),
                      run_state=runs1[0][2] if runs1 else None,
                      run_no=int(runs1[0][3]) if runs1 else None,
                      failed_log_ok=failed_log_ok, completion_log_absent=no_completion_log,
                      db_status_draft=draft_ok, board_todo=board_todo,
                      gui_failure_card=gui_card_fail, failed_run_id=failed_run_id)
            if not cap_fail:
                raise RuntimeError("failure path did not reach failed/draft with readable error")
            self.scroll_wheel(pid, 6000)
            self.scroll_wheel(pid, -760)
            self.screenshot(pid, "d2-failure-draft.png")

            # Recall the failed round card explicitly (click 第 1 轮).
            clicked_f, click_f_out = self.click_row(
                pid, "第 1 轮", "执行失败：")
            card_fail_ok = ("执行失败：" in self.dump(pid)
                            and FAIL_TOKEN in self.dump(pid)
                            and "第 1 轮 · 失败" in self.dump(pid))
            self.step("failed_round_card_visible", clicked_f and card_fail_ok,
                      click=click_f_out, error_visible=FAIL_TOKEN in self.dump(pid))
            self.screenshot(pid, "d2-failed-round-card.png")

            # Retry with the working CLI (second option): same Work Item, new
            # idempotency key (UI resets it after failure).
            self.scroll_wheel(pid, 6000)
            self.activate(pid)
            self.press(pid, "分发 CLI", 15)
            time.sleep(0.7)
            self.sh([self.keyctl, "key", "Down"])
            time.sleep(0.3)
            self.sh([self.keyctl, "key", "Return"])
            time.sleep(0.6)
            ok_cli_selected = self.wait_for_token(pid, OK_NAME, 10)
            self.step("working_cli_selected", ok_cli_selected)
            if not self.press(pid, "发起分发", 20):
                raise RuntimeError("could not press 发起分发 for retry")
            deadline = time.time() + self.args.timeout
            retried = failed_retry = False
            while time.time() < deadline:
                d = self.dump(pid)
                if "state=DISPATCHED" in d and "run_no=2" in d:
                    retried = True
                    break
                if "state=FAILED" in d:
                    failed_retry = True
                    break
                time.sleep(1.0)
            st2 = self.wait_db(
                lambda s: len(s.get("runs_detail", [])) == 2
                and s.get("runs_detail", [])[0][2] == "failed"
                and s.get("runs_detail", [])[1][2] == "completed", 30)
            runs2 = st2.get("runs_detail", [])
            logs2 = st2.get("logs_detail", [])
            failed_kept = any(rid == failed_run_id and event == "acp.prompt.failed"
                              and FAIL_TOKEN in str(json.loads(str(p)).get("error"))
                              for rid, event, p in logs2)
            retry_run_id = str(runs2[1][0]) if len(runs2) > 1 else ""
            retry_payload = next((json.loads(str(p)) for rid, event, p in logs2
                                  if rid == retry_run_id and event == "acp.prompt.completed"), None)
            retry_output_ok = bool(retry_payload
                                   and EXPECT in str(retry_payload.get("assistant_text"))
                                   and retry_payload.get("prompt") == PROMPT
                                   and retry_payload.get("stop_reason") == "end_turn")
            accepted_ok = any(r[1] == TITLE and r[2] == "accepted"
                              for r in st2.get("work_items", []))
            board_done = self.wait_for_token(pid, "完成（1）", 20)
            sessions_two = self.wait_for_token(pid, "会话记录（2）", 20)
            gui_retry_output = self.wait_for_token(pid, EXPECT, 15)
            cap_retry = (retried and not failed_retry and ok_cli_selected
                         and len(runs2) == 2 and int(runs2[0][3]) == 1
                         and int(runs2[1][3]) == 2 and failed_kept
                         and retry_output_ok and accepted_ok and board_done
                         and sessions_two and gui_retry_output)
            self.step("retry_with_new_key_succeeds", cap_retry,
                      gui_dispatched_run_no_2=retried, runs=len(runs2),
                      run_nos=[int(r[3]) for r in runs2],
                      run_states=[r[2] for r in runs2],
                      failed_log_kept=failed_kept, retry_output_ok=retry_output_ok,
                      db_status_accepted=accepted_ok, board_done=board_done,
                      session_rows=sessions_two, gui_output=gui_retry_output,
                      failed_run_id=failed_run_id, retry_run_id=retry_run_id)
            self.screenshot(pid, "d2-retry-success.png")
            if not cap_retry:
                raise RuntimeError("retry did not succeed with clean history")
            self.report["failed_run_id"] = failed_run_id
            self.report["retry_run_id"] = retry_run_id

            # Recall success round card explicitly (click 第 2 轮).
            clicked_s, click_s_out = self.click_row(
                pid, "第 2 轮", f"workflow_run_id={retry_run_id} stop_reason=end_turn")
            success_card_ok = (f"workflow_run_id={retry_run_id} stop_reason=end_turn"
                               in self.dump(pid) and EXPECT in self.dump(pid))
            self.step("success_round_card_visible", clicked_s and success_card_ok,
                      click=click_s_out)
            self.screenshot(pid, "d2-success-round-card.png")

            exit_clean, exit_code = self.stop_clean(proc, out, err, graceful=True)
            proc, out, err = None, None, None
            self.step("clean_exit", exit_clean and exit_code == 0, exit_code=exit_code)

            # ---------------- Phase 2: restart ----------------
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
            runs3 = st3.get("runs_detail", [])
            logs3 = st3.get("logs_detail", [])
            db_ok = (len(runs3) == 2
                     and [int(r[3]) for r in runs3] == [1, 2]
                     and [r[2] for r in runs3] == ["failed", "completed"]
                     and any(event == "acp.prompt.failed" and FAIL_TOKEN in str(p)
                             for _, event, p in logs3)
                     and any(event == "acp.prompt.completed" and EXPECT in str(p)
                             for _, event, p in logs3))
            clicked_rf, _ = self.click_row(pid2, "第 1 轮", "执行失败：")
            fail_after_restart = ("执行失败：" in self.dump(pid2)
                                  and FAIL_TOKEN in self.dump(pid2))
            clicked_rs, _ = self.click_row(
                pid2, "第 2 轮", f"workflow_run_id={retry_run_id} stop_reason=end_turn")
            success_after_restart = (f"workflow_run_id={retry_run_id} stop_reason=end_turn"
                                     in self.dump(pid2) and EXPECT in self.dump(pid2))
            self.screenshot(pid2, "d2-after-restart.png")
            restart_ok = (gui_item and gui_sess and gui_done and db_ok
                          and clicked_rf and fail_after_restart
                          and clicked_rs and success_after_restart)
            self.step("restart_failure_and_retry_persist", restart_ok,
                      gui_item=gui_item, gui_sessions=gui_sess, gui_done=gui_done,
                      db_ok=db_ok, failed_round_visible=fail_after_restart,
                      success_round_visible=success_after_restart)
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
            "d2-failure-draft.png", "d2-failed-round-card.png", "d2-retry-success.png",
            "d2-success-round-card.png", "d2-after-restart.png",
        )]
        (self.evidence / "report.json").write_text(
            json.dumps(self.report, ensure_ascii=False, indent=2), encoding="utf-8")
        (self.evidence / "gate.json").write_text(
            json.dumps({
                "scenario": "M1-D2-FAILURE-RECOVERY",
                "head": head,
                "real_client_operation": "PASS" if ok else "FAIL",
                "verdict": "PASS" if ok else "FAIL",
                "failure_visible": "PASS" if any(
                    s["action"] == "failed_round_card_visible" and s["verdict"] == "PASS"
                    for s in self.steps) else "FAIL",
                "board_fallback_draft": "PASS" if any(
                    s["action"] == "failure_terminal_and_board_draft"
                    and s["verdict"] == "PASS" for s in self.steps) else "FAIL",
                "retry_success": "PASS" if any(
                    s["action"] == "retry_with_new_key_succeeds"
                    and s["verdict"] == "PASS" for s in self.steps) else "FAIL",
                "failed_run_id": self.report.get("failed_run_id"),
                "retry_run_id": self.report.get("retry_run_id"),
                "screenshots": self.report["screenshots"],
            }, ensure_ascii=False, indent=2), encoding="utf-8")
        print(f"M1-D2 failure recovery demo: {self.report['verdict']}")
        return 0 if ok else 1


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="M1-D2 failure/timeout recovery demo")
    parser.add_argument("--binary", default=str(m0_smoke.DEFAULT_BINARY),
                        help="maestro-desktop release binary (default: shared cargo target)")
    parser.add_argument("--skip-build", action="store_true",
                        help="do not rebuild even if the binary is not stamped with HEAD")
    parser.add_argument("--cli-wrapper", default="",
                        help="executable that forwards `--acp` to a logged-in CLI")
    parser.add_argument("--evidence-dir", default=str(ROOT / "evidence/m1-d2"))
    parser.add_argument("--timeout", type=int, default=120,
                        help="seconds to wait for a dispatch outcome")
    args = parser.parse_args(argv)
    if args.timeout < 10:
        print("ERROR: --timeout must be >= 10 seconds", file=sys.stderr)
        return 2
    return FailureRecoveryDemo(args).run()


if __name__ == "__main__":
    sys.exit(main())
