#!/usr/bin/env python3
"""M1-D3 demo: long ACP dispatch does not block the client or other IPC.

Through the real `maestro-desktop` GUI on an isolated fresh database (real DB
backed up and restored in `finally`):

    1. migrate via Diagnostics, create one Work Item through the real form;
    2. insert a real ACP-speaking helper CLI that takes `SLOW_SECONDS` on
       `session/prompt` then returns `M1-D3-SLOW-DONE`;
    3. click 发起分发 -> the GUI reports `state=DISPATCHED ... state=running`
       within a fraction of a second while SQLite still shows the run
       `running` (the ACP call is in flight in the daemon background thread);
    4. WHILE the slow ACP is still running:
         - direct loopback IPC calls `system.getStatus`, `workflowRun.list`,
           `executionLog.list` each answer quickly and `workflowRun.list`
           still shows the run as `running`;
         - the GUI 刷新会话记录 button still works;
         - navigating to Dev / Diagnostics and pressing Refresh DB Status
           still works, and the run is still `running` afterwards;
    5. return to 需求工作台; the persisted poll recovers the completed run and
       output card (`stop_reason=end_turn` + `M1-D3-SLOW-DONE`), board 完成;
    6. quit cleanly.

Outputs under `--evidence-dir` (default `evidence/m1-d3/`): report.json,
gate.json, screenshots/d3-*.png, optional demo/*.mov recording.

Exit codes: 0 all PASS / 1 verification FAIL / 2 usage / 3 environment.
"""
from __future__ import annotations

import argparse
import importlib.util
import json
import shutil
import signal
import socket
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
m1_d1 = _load(ROOT / "scripts/m1_d1_demo.py", "maestro_m1_d1_demo")

TITLE = "M1-D3-NON-BLOCKING"
DESC = "M1-D3 long ACP runs in background while UI/IPC stay responsive"
PROMPT = "M1-D3 background long task"
EXPECT = "M1-D3-SLOW-DONE"
SLOW_ID = "cli-m1-d3-slow"
SLOW_NAME = "Slow ACP CLI (m1-d3)"
SLOW_SECONDS = 16.0
RUNTIME_FILE = (Path.home() / "Library/Application Support/local.maestro.desktop"
                / "runtime/daemon.json")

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
        response = {"jsonrpc": "2.0", "id": rid, "result": {"sessionId": "sess-m1-d3-slow"}}
    elif method == "session/prompt":
        time.sleep(__SLOW_SECONDS__)
        update = {"jsonrpc": "2.0", "method": "session/update", "params": {
            "sessionId": "sess-m1-d3-slow",
            "update": {"sessionUpdate": "agent_message_chunk",
                       "content": {"type": "text", "text": "__EXPECT__"}}}}
        print(json.dumps(update), flush=True)
        response = {"jsonrpc": "2.0", "id": rid, "result": {"stopReason": "end_turn"}}
    else:
        response = {"jsonrpc": "2.0", "id": rid, "result": {}}
    print(json.dumps(response), flush=True)
    if method == "session/prompt":
        break
'''.replace("__SLOW_SECONDS__", str(SLOW_SECONDS)).replace("__EXPECT__", EXPECT)


class NonBlockingDemo(m1_d1.MultiRoundDemo):
    def __init__(self, args: argparse.Namespace) -> None:
        super().__init__(args)
        self.report = {
            "scenario": "M1-D3-NON-BLOCKING",
            "head": "",
            "steps": [],
            "probes": [],
        }
        self.rec_path = self.demo / "M1-D3-non-blocking-demo.mov"
        self.rec_proc: subprocess.Popen[bytes] | None = None
        self.probes: list[dict[str, object]] = []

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

    # ---------- fixture ----------
    def prepare_slow_cli(self) -> str:
        path = self.tools / "slow-acp.py"
        path.write_text(SLOW_ACP, encoding="utf-8")
        path.chmod(0o755)
        return str(path)

    def insert_slow_fixture(self, executable: str) -> None:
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
                (SLOW_ID, "codebuddy", SLOW_NAME, executable, "5.0.0", "5.0.0",
                 "fp-m1-d3-slow", '["1"]', '{"acp":true}', "discovered", "healthy", "valid",
                 "available", "manual", "m1-d3", now, now, now),
            )
            con.commit()
        finally:
            con.close()

    # ---------- direct loopback IPC probe ----------
    def ipc_probe(self, method: str, params: dict[str, object],
                  cid: str) -> dict[str, object]:
        runtime = json.loads(RUNTIME_FILE.read_text(encoding="utf-8"))
        request = {"jsonrpc": "2.0", "id": cid, "method": method, "params": params}
        payload = json.dumps({"auth": runtime["token"], "request": request},
                             separators=(",", ":")) + "\n"
        started = time.perf_counter()
        with socket.create_connection(("127.0.0.1", int(runtime["port"])), timeout=5) as sock:
            sock.sendall(payload.encode("utf-8"))
            line = sock.makefile("r", encoding="utf-8").readline()
        latency_ms = round((time.perf_counter() - started) * 1000.0, 1)
        shell = json.loads(line)
        response = shell.get("response", {})
        ok = isinstance(response, dict) and "result" in response and "error" not in response
        entry: dict[str, object] = {
            "method": method,
            "ok": ok,
            "latency_ms": latency_ms,
            "result": response.get("result") if ok else None,
            "error": response.get("error") if not ok else None,
        }
        self.probes.append(entry)
        return entry

    def select_cli_first(self, pid: int, expect_label: str) -> bool:
        self.activate(pid)
        self.press(pid, "分发 CLI", 15)
        time.sleep(0.7)
        self.sh([self.keyctl, "key", "Return"])
        time.sleep(0.6)
        return self.wait_for_token(pid, expect_label, 10)

    # ---------- flow ----------
    def run(self) -> int:
        for directory in (self.evidence, self.logs, self.shots, self.demo):
            directory.mkdir(parents=True, exist_ok=True)
        head = self.head()
        self.report["head"] = head
        print(f"M1-D3 non-blocking demo | head={head}")
        if not self.ensure_binary(head):
            print("ERROR: no usable release binary", file=sys.stderr)
            return 3
        self.report["binary"] = str(self.binary)
        if not self.compile_tools():
            return 3
        self.step("prepare_environment", True, head=head, binary=str(self.binary))
        self.start_recording()

        self.backup_db()
        self.clear_db()
        proc: subprocess.Popen[bytes] | None = None
        out = err = None
        ok = False
        try:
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

            slow_cli = self.prepare_slow_cli()
            self.insert_slow_fixture(slow_cli)
            if not self.step("slow_acp_fixture_ready", Path(slow_cli).exists(),
                             cli_id=SLOW_ID, slow_seconds=SLOW_SECONDS):
                raise RuntimeError("slow ACP fixture missing")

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

            # Select the requirement (only one option) and the slow CLI.
            self.activate(pid)
            self.press(pid, "分发需求", 15)
            time.sleep(0.7)
            self.sh([self.keyctl, "key", "Down"])
            time.sleep(0.3)
            self.sh([self.keyctl, "key", "Return"])
            time.sleep(0.6)
            self.step("slow_cli_selected", self.select_cli_first(pid, SLOW_NAME))
            if not self.replace_into(pid, "分发 prompt", PROMPT):
                raise RuntimeError("could not type prompt")
            self.step("prompt_typed", True)

            # ---- dispatch (async) and measure accept latency ----
            self.activate(pid)
            started = time.monotonic()
            if not self.press(pid, "发起分发", 20):
                raise RuntimeError("could not press 发起分发")
            accepted = False
            deadline = time.time() + 10
            while time.time() < deadline:
                d = self.dump(pid)
                if "state=DISPATCHED" in d and "state=running" in d:
                    accepted = True
                    break
                time.sleep(0.2)
            accept_elapsed = round(time.monotonic() - started, 2)
            st_run = self.db_state()
            runs = st_run.get("runs_detail", [])
            running_now = len(runs) == 1 and runs[0][2] == "running"
            run_id = str(runs[0][0]) if runs else ""
            self.report["run_id"] = run_id
            async_ok = accepted and running_now and accept_elapsed < 8.0
            self.step("async_dispatch_accepted_while_acp_running", async_ok,
                      gui_accepted=accepted, accept_elapsed_s=accept_elapsed,
                      run_id=run_id, db_run_state=runs[0][2] if runs else None,
                      slow_acp_seconds=SLOW_SECONDS)
            if not async_ok:
                raise RuntimeError("async dispatch did not return running promptly")
            self.sh([self.axctl, "front", str(pid)])
            self.screenshot(pid, "d3-running-accepted.png")

            # ---- direct loopback IPC calls while ACP is in flight ----
            status_probe = self.ipc_probe("system.getStatus", {}, "cid-m1-d3-status")
            runs_probe = self.ipc_probe(
                "workflowRun.list",
                {"work_item_id": work_item_id, "page_size": 50},
                "cid-m1-d3-runs",
            )
            log_probe = self.ipc_probe(
                "executionLog.list",
                {"stream_id": f"workflow-run:{run_id}", "limit": 50},
                "cid-m1-d3-log",
            )
            self.report["probes"] = self.probes
            probe_items = ((runs_probe.get("result") or {}).get("items") or [])
            probe_state = probe_items[0].get("state") if probe_items else None
            probes_ok = (
                bool(status_probe.get("ok") and runs_probe.get("ok") and log_probe.get("ok"))
                and float(status_probe["latency_ms"] or 0) < 1500
                and float(runs_probe["latency_ms"] or 0) < 1500
                and float(log_probe["latency_ms"] or 0) < 1500
                and probe_state == "running"
            )
            self.step("ipc_reads_responsive_during_long_acp", probes_ok,
                      status_ok=status_probe.get("ok"),
                      status_ms=status_probe.get("latency_ms"),
                      runs_ok=runs_probe.get("ok"),
                      runs_ms=runs_probe.get("latency_ms"),
                      runs_state=probe_state,
                      log_ok=log_probe.get("ok"),
                      log_ms=log_probe.get("latency_ms"))
            if not probes_ok:
                raise RuntimeError("other IPC reads were not responsive during the long ACP call")

            # ---- GUI actions while the slow ACP is still running ----
            t_refresh = time.monotonic()
            refresh_ok = self.press(pid, "刷新会话记录", 10)
            time.sleep(0.3)
            refresh_elapsed = round(time.monotonic() - t_refresh, 2)

            self.activate(pid)
            nav_ok = self.press(pid, "Dev / Diagnostics", 15)
            diag_ok = self.wait_for_token(pid, "Database (diagnostics)", 10)
            t_db = time.monotonic()
            db_refresh_ok = self.press(pid, "Refresh DB Status", 10)
            time.sleep(0.4)
            db_refresh_elapsed = round(time.monotonic() - t_db, 2)
            st_diag = self.db_state()
            runs_diag = st_diag.get("runs_detail", [])
            diag_state = runs_diag[0][2] if runs_diag else None
            self.scroll_wheel(pid, 6000)
            self.sh([self.axctl, "front", str(pid)])
            self.screenshot(pid, "d3-diagnostics-during-run.png")
            gui_ok = (refresh_ok and refresh_elapsed < 6
                      and nav_ok and diag_ok and db_refresh_ok and db_refresh_elapsed < 6
                      and diag_state == "running")
            self.step("gui_other_actions_responsive_during_long_acp", gui_ok,
                      refresh_sessions_ok=refresh_ok,
                      refresh_sessions_s=refresh_elapsed,
                      diagnostics_nav=nav_ok and diag_ok,
                      refresh_db_status_ok=db_refresh_ok,
                      refresh_db_s=db_refresh_elapsed,
                      db_run_state_after_actions=diag_state)
            if not gui_ok:
                raise RuntimeError("GUI actions were not responsive during the long ACP call")

            # Return to the workbench; the still-running row resumes polling
            # and the completed output card is recovered automatically.
            self.activate(pid)
            back_ok = self.press(pid, "需求工作台", 15)
            board_back = self.wait_for_token(pid, "任务看板（", 15)
            self.step("return_to_workbench", back_ok and board_back)

            st_done = self.wait_db(
                lambda s: len(s.get("runs_detail", [])) == 1
                and s.get("runs_detail", [])[0][2] == "completed", 45)
            runs_done = st_done.get("runs_detail", [])
            done_run_id = str(runs_done[0][0]) if runs_done else ""
            done_no = int(runs_done[0][3]) if runs_done else 0
            payloads = [
                json.loads(str(p)) for rid, p in st_done.get("completion_logs_detail", [])
                if str(rid) == run_id
            ]
            done_payload = payloads[0] if payloads else {}
            db_completed = (
                len(runs_done) == 1 and done_run_id == run_id and done_no == 1
                and done_payload.get("prompt") == PROMPT
                and EXPECT in str(done_payload.get("assistant_text", ""))
                and done_payload.get("stop_reason") == "end_turn"
            )
            gui_card = (
                self.wait_for_token(pid, f"workflow_run_id={run_id}", 25)
                and self.wait_for_token(pid, "stop_reason=end_turn", 15)
                and self.wait_for_token(pid, EXPECT, 15)
                and self.wait_for_token(pid, "完成（1）", 20)
                and self.wait_for_token(pid, "会话记录（1）", 15)
                and self.wait_for_token(pid, "state=completed", 15)
            )
            self.scroll_wheel(pid, 6000)
            self.scroll_wheel(pid, -1400)
            self.screenshot(pid, "d3-completed.png")
            self.step("long_acp_completed_and_output_recovered", db_completed and gui_card,
                      db_completed=db_completed, gui_card=gui_card,
                      run_id=run_id, run_no=done_no,
                      stop_reason=done_payload.get("stop_reason"),
                      output_visible=EXPECT in self.dump(pid))
            if not (db_completed and gui_card):
                raise RuntimeError("completed run output was not recovered in the GUI")

            exit_clean, exit_code = self.stop_clean(proc, out, err, graceful=True)
            proc, out, err = None, None, None
            self.step("clean_exit", exit_clean and exit_code == 0, exit_code=exit_code)
            ok = exit_clean and exit_code == 0
        except Exception as exc:  # noqa: BLE001
            self.step("demo_aborted", False, error=repr(exc))
            ok = False
        finally:
            self.stop_clean(proc, out, err)
            recorded = self.stop_recording()
            self.restore_db()
            self.report["db_restored"] = True
            self.report["recording_ok"] = recorded
            shutil.rmtree(self.tools, ignore_errors=True)

        self.report["steps"] = self.steps
        self.report["verdict"] = "PASS" if ok else "FAIL"
        self.report["screenshots"] = [f"screenshots/{name}" for name in (
            "d3-running-accepted.png", "d3-diagnostics-during-run.png",
            "d3-completed.png",
        )]
        if self.rec_path.exists() and self.rec_path.stat().st_size > 0:
            self.report["recording"] = f"demo/{self.rec_path.name}"

        def verdict(action: str) -> str:
            return "PASS" if any(
                s["action"] == action and s["verdict"] == "PASS" for s in self.steps
            ) else "FAIL"

        (self.evidence / "report.json").write_text(
            json.dumps(self.report, ensure_ascii=False, indent=2), encoding="utf-8")
        (self.evidence / "gate.json").write_text(
            json.dumps({
                "scenario": "M1-D3-NON-BLOCKING",
                "head": head,
                "real_client_operation": "PASS" if ok else "FAIL",
                "verdict": "PASS" if ok else "FAIL",
                "async_accept_before_acp_finishes": verdict(
                    "async_dispatch_accepted_while_acp_running"),
                "ipc_responsive_during_long_acp": verdict(
                    "ipc_reads_responsive_during_long_acp"),
                "gui_responsive_during_long_acp": verdict(
                    "gui_other_actions_responsive_during_long_acp"),
                "output_recovered": verdict(
                    "long_acp_completed_and_output_recovered"),
                "slow_acp_seconds": SLOW_SECONDS,
                "run_id": self.report.get("run_id"),
                "probe_latencies_ms": {
                    p["method"]: p["latency_ms"] for p in self.probes
                },
                "screenshots": self.report["screenshots"],
                "recording": self.report.get("recording"),
            }, ensure_ascii=False, indent=2), encoding="utf-8")
        print(f"M1-D3 non-blocking demo: {self.report['verdict']}")
        return 0 if ok else 1


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="M1-D3 long task non-blocking demo")
    parser.add_argument("--binary", default=str(m0_smoke.DEFAULT_BINARY),
                        help="maestro-desktop release binary (default: shared cargo target)")
    parser.add_argument("--skip-build", action="store_true",
                        help="do not rebuild even if the binary is not stamped with HEAD")
    parser.add_argument("--cli-wrapper", default="",
                        help="unused placeholder accepted for harness symmetry")
    parser.add_argument("--no-record", action="store_true",
                        help="skip the screen recording (screenshots still produced)")
    parser.add_argument("--evidence-dir", default=str(ROOT / "evidence/m1-d3"))
    parser.add_argument("--timeout", type=int, default=120,
                        help="seconds to wait for dispatch outcomes")
    args = parser.parse_args(argv)
    if args.timeout < 10:
        print("ERROR: --timeout must be >= 10 seconds", file=sys.stderr)
        return 2
    return NonBlockingDemo(args).run()


if __name__ == "__main__":
    sys.exit(main())
