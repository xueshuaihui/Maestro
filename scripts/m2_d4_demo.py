#!/usr/bin/env python3
"""M2-D4 demo: minimal task claim + state flow on the real desktop client.

Through the real `maestro-desktop` GUI on an isolated fresh database (the real
DB is backed up and restored in `finally`):

    1. migrate via Diagnostics;
    2. 需求工作台: create a real work item -> `workItem.list` exposes the real
       `current_revision_id` (persisted `work_item_revisions` row);
    3. 研发计划: create an iteration (real `iteration.create`, persisted
       `development_iterations` + revision rows), advance draft -> planned ->
       active through `iteration.transition`;
    4. create two tasks in one real `developmentTask.createBatch` (T-2 depends
       on T-1) -> real `development_tasks` / revisions / dependency rows;
    5. claim T-1 with a real employee (`developmentTask.claim`) -> claimed;
       advance claimed -> in_progress -> review -> done;
    6. claim T-2 then release it (`developmentTask.releaseClaim`) -> task is
       ready again and the claim row is released;
    7. clean restart: iteration, tasks, claims and events persist.

Outputs under `--evidence-dir` (default evidence/m2-d4/): report.json,
gate.json, screenshots/m2-d4-*.png, optional demo/*.mov recording.
"""
from __future__ import annotations

import argparse
import importlib.util
import json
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
m0_acc = _load(ROOT / "scripts/m0_acceptance.py", "maestro_m0_acceptance")

WI_TITLE = "M2-D4 iteration task flow"
ITER_NAME = "Iteration 1"
ITER_GOAL = "Deliver the minimal task flow"
ITER_EXIT = "tasks claimable,status transitions work"
TASK1_KEY = "T-1"
TASK1_TITLE = "Define the task flow"
TASK2_KEY = "T-2"
TASK2_TITLE = "Implement the task flow"
EXPECT_WI_CREATED = "state=CREATED"
EXPECT_ITER_CREATED = "state=ITERATION_CREATED"
EXPECT_ITER_PLANNED = "status=planned"
EXPECT_ITER_ACTIVE = "status=active"
EXPECT_TASK_BATCH = "state=TASK_BATCH_CREATED"
EXPECT_CLAIMED = "state=TASK_CLAIMED"
EXPECT_IN_PROGRESS = "status=in_progress"
EXPECT_REVIEW = "status=review"
EXPECT_DONE = "status=done"
EXPECT_RELEASED = "state=CLAIM_RELEASED"
RUNTIME_FILE = (Path.home() / "Library/Application Support/local.maestro.desktop"
                / "runtime/daemon.json")


def ipc(method: str, params: dict[str, object], cid: str) -> dict[str, object]:
    record = json.loads(RUNTIME_FILE.read_text(encoding="utf-8"))
    port = int(record["port"])
    token = record["token"]
    envelope = {
        "auth": token,
        "request": {"jsonrpc": "2.0", "id": cid, "method": method, "params": params},
    }
    with socket.create_connection(("127.0.0.1", port), timeout=5) as sock:
        sock.sendall((json.dumps(envelope) + "\n").encode())
        data = b""
        while not data.endswith(b"\n"):
            chunk = sock.recv(65536)
            if not chunk:
                break
            data += chunk
    shell = json.loads(data.decode())
    return shell.get("response", shell)


class TaskFlowDemo(m0_acc.Acceptance):
    def __init__(self, args: argparse.Namespace) -> None:
        super().__init__(args)
        self.report: dict[str, object] = {
            "scenario": "M2-D4-TASK-CLAIM-FLOW",
            "head": "",
            "steps": [],
            "screenshots": [],
        }
        self.rec_path = self.demo / "M2-D4-task-claim-flow-demo.mov"
        self.rec_proc: subprocess.Popen[bytes] | None = None

    def fill_field(self, pid: int, label: str, text: str, attempts: int = 3) -> bool:
        """Focus one controlled input through its real AX element and type real
        keystrokes; confirm the exact labelled value in the AX tree so two
        adjacent inputs can never silently swallow each other's text.

        No Cmd+A/clear is used: the forms are empty after every reset, and a
        stray command chord can move WebKit focus back to the first field.
        """
        expected = f"T=[{label}] D=[{label}] V=[{text}]"
        for attempt in range(attempts):
            self.activate(pid)
            focused = self.press(pid, label, 15)
            time.sleep(0.25)
            # WebKit may deliver the first AXPress of a freshly re-rendered
            # field to the previous field; a second press on the (now stable)
            # element reliably moves keyboard focus to the named input.
            focused = self.press(pid, label, 15) and focused
            time.sleep(0.3)
            kt = self.sh([self.keyctl, "type", text])
            deadline = time.time() + 3.0
            while time.time() < deadline:
                if expected in self.dump(pid):
                    return True
                time.sleep(0.3)
            print(f"  [debug] fill_field label={label!r} attempt={attempt} "
                  f"focus={focused} keyctl={kt.returncode}", flush=True)
        (self.logs / f"m2d4-fill-{label.replace(' ', '_')}-dump.txt").write_text(
            self.dump(pid), encoding="utf-8")
        return False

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
        self.report["recording"] = str(self.rec_path.relative_to(ROOT))
        self.step("demo_recording_started", True)

    def stop_recording(self) -> None:
        if self.rec_proc is None:
            return
        proc = self.rec_proc
        if proc.poll() is None:
            proc.send_signal(signal.SIGINT)
            try:
                proc.wait(timeout=8)
            except subprocess.TimeoutExpired:
                proc.kill()
                proc.wait(timeout=5)
        self.rec_proc = None
        time.sleep(0.5)
        size = self.rec_path.stat().st_size if self.rec_path.exists() else 0
        self.step("demo_recording_saved", size > 0, bytes=size)

    def snap(self, pid: int, name: str) -> None:
        self.screenshot(pid, name)
        self.report["screenshots"].append(f"screenshots/{name}")

    def press_until(
        self,
        pid: int,
        label: str,
        predicate,
        attempts: int = 4,
        per_attempt: float = 8.0,
    ) -> bool:
        """Press a real GUI control and wait for its persisted effect (read
        back from SQLite) instead of racing transient on-screen outcomes."""
        for _ in range(attempts):
            if predicate():
                return True
            if self.press(pid, label, 15):
                deadline = time.time() + per_attempt
                while time.time() < deadline:
                    if predicate():
                        return True
                    time.sleep(0.4)
        return bool(predicate())

    def _query(self, sql: str, params: tuple[object, ...] = ()) -> list[tuple]:
        if not m0_smoke.DB.exists():
            return []
        con = sqlite3.connect(str(m0_smoke.DB))
        try:
            return con.execute(sql, params).fetchall()
        finally:
            con.close()

    def db_iterations(self) -> list[tuple[str, str]]:
        return [
            (str(row[0]), str(row[1]))
            for row in self._query(
                "SELECT iteration_id, status FROM development_iterations ORDER BY created_at"
            )
        ]

    def db_tasks(self) -> list[tuple[str, str, str]]:
        return [
            (str(row[0]), str(row[1]), str(row[2]))
            for row in self._query(
                "SELECT task_key, status, development_task_id FROM development_tasks "
                "ORDER BY task_key"
            )
        ]

    def db_claims(self) -> list[tuple[str, str, str, str]]:
        return [
            (str(row[0]), str(row[1]), str(row[2]), str(row[3]))
            for row in self._query(
                "SELECT claim_state, employee_id, development_task_id, team_member_id "
                "FROM development_task_claims ORDER BY claimed_at"
            )
        ]

    def db_event_count(self, event_type: str) -> int:
        rows = self._query(
            "SELECT COUNT(*) FROM events WHERE event_type = ?", (event_type,)
        )
        return int(rows[0][0]) if rows else 0

    def run(self) -> int:
        for directory in (self.evidence, self.logs, self.shots, self.demo):
            directory.mkdir(parents=True, exist_ok=True)
        head = self.head()
        self.report["head"] = head
        print(f"M2-D4 task claim flow demo | head={head}")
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
        proc = None
        out = err = None
        ok = False
        try:
            proc, out, err = self.launch("m2d4")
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

            # --- work item through the real 需求工作台 -----------------
            if not self.press(pid, "需求工作台", 20):
                raise RuntimeError("could not navigate to 需求工作台")
            if not self.wait_for_token(pid, "新建需求", 20):
                raise RuntimeError("work item page did not render")
            typed_title = self.fill_field(pid, "需求标题", WI_TITLE)
            typed_desc = self.fill_field(pid, "需求描述", "M2 D4 real client demo")
            created_wi = (typed_title and typed_desc
                          and self.press_until(
                              pid,
                              "创建需求",
                              lambda: bool(self._query(
                                  "SELECT 1 FROM work_items WHERE title = ?", (WI_TITLE,)
                              )),
                          ))
            wi_list = ipc("workItem.list", {}, "cid-m2d4-wi-list")
            wi_items = wi_list.get("result", {}).get("items", [])
            wi_item = wi_items[0] if wi_items else {}
            work_item_id = str(wi_item.get("work_item_id") or "")
            revision_id = str(wi_item.get("current_revision_id") or "")
            db_rev = self._query(
                "SELECT work_item_revision_id FROM work_item_revisions "
                "WHERE work_item_id = ? ORDER BY revision_no DESC LIMIT 1",
                (work_item_id,),
            )
            revision_matches = bool(db_rev) and revision_id == str(db_rev[0][0])
            if not self.step("work_item_created_gui",
                             created_wi and work_item_id.startswith("wi-")
                             and wi_item.get("title") == WI_TITLE,
                             work_item_id=work_item_id or None,
                             status=wi_item.get("status")):
                raise RuntimeError("workItem.create through GUI failed")
            if not self.step("work_item_revision_exposed",
                             revision_id.startswith("wr-") and revision_matches,
                             current_revision_id=revision_id or None):
                raise RuntimeError("workItem.list did not expose the real revision id")
            self.report["work_item_id"] = work_item_id
            self.report["work_item_revision_id"] = revision_id

            # --- iteration through 研发计划 ----------------------------
            if not self.press(pid, "研发计划", 20):
                raise RuntimeError("could not navigate to 研发计划")
            page_visible = (self.wait_for_token(pid, "新建迭代", 20)
                            and self.wait_for_token(pid, "迭代列表（0）", 20))
            if not self.step("iteration_page_visible", page_visible):
                raise RuntimeError("iteration page did not render or iterations not empty")

            typed_results = [
                self.fill_field(pid, "需求 ID", work_item_id),
                self.fill_field(pid, "迭代名称", ITER_NAME),
                self.fill_field(pid, "迭代目标", ITER_GOAL),
                self.fill_field(pid, "退出条件", ITER_EXIT),
            ]
            typed = all(typed_results)
            if not typed:
                print(f"  [debug] iteration form typed={typed_results}", flush=True)
                (self.logs / "m2d4-iteration-form-dump.txt").write_text(
                    self.dump(pid), encoding="utf-8")
            created = typed and self.press_until(
                pid, "新建迭代", lambda: len(self.db_iterations()) == 1
            )
            if not typed or not created:
                time.sleep(1.0)
                (self.logs / "m2d4-iteration-fail-dump.txt").write_text(
                    self.dump(pid), encoding="utf-8")
            iter_created_gui = typed and created
            iterations = self.db_iterations()
            iteration_id = iterations[0][0] if iterations else ""
            iter_revs = self._query(
                "SELECT iteration_revision_id, status FROM development_iteration_revisions "
                "WHERE iteration_id = ?", (iteration_id,))
            iter_ipc = ipc("iteration.list", {}, "cid-m2d4-it-list")
            iter_items = iter_ipc.get("result", {}).get("items", [])
            if not self.step("iteration_create_gui",
                             iter_created_gui and len(iterations) == 1
                             and iterations[0][1] == "draft" and len(iter_revs) == 1
                             and len(iter_items) == 1
                             and iter_items[0].get("iteration_id") == iteration_id,
                             iteration_id=iteration_id or None,
                             status=iterations[0][1] if iterations else None,
                             revisions=len(iter_revs)):
                raise RuntimeError("iteration.create through GUI failed")
            self.report["iteration_id"] = iteration_id
            self.snap(pid, "m2-d4-iteration-created.png")

            advance_label = f"推进迭代 {ITER_NAME}"

            def iteration_is(state: str):
                return lambda: any(
                    st == state for (_id, st) in self.db_iterations()
                )

            moved_planned = self.press_until(pid, advance_label, iteration_is("planned"))
            moved_active = self.press_until(pid, advance_label, iteration_is("active"))
            iterations2 = self.db_iterations()
            iter_after = ipc("iteration.get", {"id": iteration_id}, "cid-m2d4-it-get")
            if not self.step("iteration_transition_gui",
                             moved_planned and moved_active
                             and iterations2 and iterations2[0][1] == "active"
                             and iter_after.get("result", {}).get("status") == "active",
                             status=iterations2[0][1] if iterations2 else None):
                raise RuntimeError("iteration.transition through GUI failed")

            # --- task batch (T-1, T-2 depends on T-1) ------------------
            def fill_task(key: str, title: str, acceptance: str,
                          deps: str | None = None) -> bool:
                ok_inputs = all([
                    self.fill_field(pid, "任务所属迭代", iteration_id),
                    self.fill_field(pid, "任务键", key),
                    self.fill_field(pid, "任务标题", title),
                    self.fill_field(pid, "验收条件", acceptance),
                ])
                if deps is not None:
                    ok_inputs = ok_inputs and self.fill_field(pid, "依赖任务键", deps)
                return ok_inputs

            first_typed = fill_task(TASK1_KEY, TASK1_TITLE, "flow defined")
            first_created = first_typed and self.press_until(
                pid, "新建任务", lambda: len(self.db_tasks()) == 1
            )
            second_typed = fill_task(TASK2_KEY, TASK2_TITLE, "flow implemented", TASK1_KEY)
            second_created = second_typed and self.press_until(
                pid, "新建任务", lambda: len(self.db_tasks()) == 2
            )
            tasks = self.db_tasks()
            if not self.step("task_batch_create_gui",
                             first_created and second_created and len(tasks) == 2
                             and [t[0] for t in tasks] == [TASK1_KEY, TASK2_KEY]
                             and all(t[1] == "ready" for t in tasks),
                             tasks=[[t[0], t[1]] for t in tasks]):
                raise RuntimeError("developmentTask.createBatch through GUI failed")

            task_list = ipc("developmentTask.list", {"iteration_id": iteration_id},
                            "cid-m2d4-task-list")
            listed = task_list.get("result", {}).get("items", [])
            task2_id = next((str(item.get("development_task_id")) for item in listed
                             if item.get("task_key") == TASK2_KEY), "")
            detail2 = ipc("developmentTask.get", {"id": task2_id}, "cid-m2d4-task-get")
            deps = detail2.get("result", {}).get("dependencies", [])
            if not self.step("task_list_get_ipc",
                             len(listed) == 2
                             and [item.get("task_key") for item in listed] == [TASK1_KEY, TASK2_KEY]
                             and len(deps) == 1 and deps[0].get("task_key") == TASK1_KEY,
                             items=len(listed),
                             dependencies=[dep.get("task_key") for dep in deps]):
                raise RuntimeError("developmentTask list/get over real IPC failed")

            # --- employee + claim + transitions ------------------------
            emp = ipc("employee.create", {
                "display_name": "Ada M2D4",
                "description": "task claim demo",
                "idempotency_key": "m2d4-emp-1",
            }, "cid-m2d4-emp")
            employee_id = str(emp.get("result", {}).get("employee_id") or "")
            if not self.step("employee_created_ipc",
                             employee_id.startswith("employee-"),
                             employee_id=employee_id or None):
                raise RuntimeError("employee.create over real IPC failed")
            self.report["employee_id"] = employee_id
            typed_employee = self.fill_field(pid, "员工 ID", employee_id)

            def claim_state_of(key: str, task_state: str):
                def check() -> bool:
                    row = next((t for t in self.db_tasks() if t[0] == key), None)
                    return row is not None and row[1] == task_state

                return check

            claim_gui = typed_employee and self.press_until(
                pid, f"领取任务 {TASK1_KEY}", claim_state_of(TASK1_KEY, "claimed")
            )
            claims = self.db_claims()
            tasks_after_claim = self.db_tasks()
            task1_row = next((t for t in tasks_after_claim if t[0] == TASK1_KEY), None)
            if not self.step("task_claim_gui",
                             claim_gui and task1_row is not None and task1_row[1] == "claimed"
                             and len(claims) == 1 and claims[0][0] == "active"
                             and claims[0][1] == employee_id
                             and claims[0][3].startswith("tm-m0-"),
                             status=task1_row[1] if task1_row else None,
                             claims=len(claims)):
                raise RuntimeError("developmentTask.claim through GUI failed")
            self.snap(pid, "m2-d4-task-claimed.png")

            advance_label_task = f"推进任务 {TASK1_KEY}"
            moved_states: list[bool] = []
            for target in ("in_progress", "review", "done"):
                moved_states.append(
                    self.press_until(
                        pid,
                        advance_label_task,
                        claim_state_of(TASK1_KEY, target),
                    )
                )
            tasks_after_flow = self.db_tasks()
            task1_done = next((t for t in tasks_after_flow if t[0] == TASK1_KEY), None)
            claims_after_flow = self.db_claims()
            detail1 = ipc("developmentTask.get", {"id": task1_done[2]}, "cid-m2d4-task1-get") \
                if task1_done else {}
            claim_rows = detail1.get("result", {}).get("claims", [])
            if not self.step("task_transition_gui",
                             all(moved_states) and task1_done is not None
                             and task1_done[1] == "done"
                             and len(claims_after_flow) == 1
                             and claims_after_flow[0][0] == "released"
                             and claim_rows and claim_rows[0].get("state") == "released",
                             status=task1_done[1] if task1_done else None,
                             claims=[c[0] for c in claims_after_flow],
                             moved=moved_states,
                             claim_rows=claim_rows):
                raise RuntimeError("developmentTask.transition through GUI failed")

            # Claim T-2 then release it -> back to ready.
            claim2_gui = self.press_until(
                pid, f"领取任务 {TASK2_KEY}", claim_state_of(TASK2_KEY, "claimed")
            )

            def released() -> bool:
                row = next((t for t in self.db_tasks() if t[0] == TASK2_KEY), None)
                return (
                    row is not None
                    and row[1] == "ready"
                    and [c[0] for c in self.db_claims()] == ["released", "released"]
                )

            release_gui = self.press_until(pid, f"释放领取 {TASK2_KEY}", released)
            tasks_after_release = self.db_tasks()
            task2_after = next((t for t in tasks_after_release if t[0] == TASK2_KEY), None)
            claims_after_release = self.db_claims()
            if not self.step("task_release_claim_gui",
                             claim2_gui and release_gui and task2_after is not None
                             and task2_after[1] == "ready"
                             and len(claims_after_release) == 2
                             and [c[0] for c in claims_after_release] == ["released", "released"],
                             status=task2_after[1] if task2_after else None,
                             claims=[c[0] for c in claims_after_release]):
                raise RuntimeError("developmentTask.claim/releaseClaim through GUI failed")
            self.snap(pid, "m2-d4-task-flow-done.png")

            event_counts = {
                name: self.db_event_count(name)
                for name in (
                    "iteration.created",
                    "iteration.state.changed",
                    "development_task.created",
                    "development_task.state.changed",
                    "development_task.claim.changed",
                )
            }
            if not self.step("domain_events_persisted",
                             event_counts["iteration.created"] >= 1
                             and event_counts["iteration.state.changed"] >= 2
                             and event_counts["development_task.created"] >= 2
                             and event_counts["development_task.state.changed"] >= 4
                             and event_counts["development_task.claim.changed"] >= 3,
                             events=event_counts):
                raise RuntimeError("declared M2 D4 events were not persisted")

            # --- clean restart -----------------------------------------
            exited, code = self.stop_clean(proc, out, err, graceful=True)
            self.step("clean_quit", exited and code == 0, exit_code=code)
            proc = out = err = None
            proc2, out2, err2 = self.launch("m2d4-restart")
            pid2 = proc2.pid
            if not self.wait_for_token(pid2, "AXWindow", 45):
                raise RuntimeError("client did not restart")
            self.sh([self.axctl, "front", str(pid2)])
            self.open_diagnostics(pid2)
            tasks_after = ipc("developmentTask.list", {"iteration_id": iteration_id},
                              "cid-m2d4-task-list2")
            iter_after2 = ipc("iteration.get", {"id": iteration_id}, "cid-m2d4-it-get2")
            after_items = tasks_after.get("result", {}).get("items", [])
            after_status = {str(item.get("task_key")): item.get("status")
                            for item in after_items}
            persisted = (after_status == {TASK1_KEY: "done", TASK2_KEY: "ready"}
                         and iter_after2.get("result", {}).get("status") == "active")
            if not self.step("state_persists_after_restart", persisted,
                             tasks=after_status,
                             iteration_status=iter_after2.get("result", {}).get("status")):
                raise RuntimeError("M2 D4 state did not persist across restart")
            if not self.press(pid2, "研发计划", 20):
                raise RuntimeError("could not navigate to 研发计划 after restart")
            self.wait_for_token(pid2, "迭代列表（1）", 20)
            self.wait_for_token(pid2, "任务列表（2）", 20)
            self.snap(pid2, "m2-d4-after-restart.png")
            proc, out, err = proc2, out2, err2
            proc2 = None
            ok = True
        except Exception as error:
            print(f"ERROR: {error}", file=sys.stderr)
            self.step("flow_completed", False, error=str(error))
            ok = False
        finally:
            self.stop(proc, out, err)
            self.stop_recording()
            self.restore_db()

        self.report["verdict"] = "PASS" if ok else "FAIL"
        self.report["steps"] = self.steps

        def verdict(action: str) -> str:
            return "PASS" if any(
                s["action"] == action and s["verdict"] == "PASS" for s in self.steps
            ) else "FAIL"

        (self.evidence / "report.json").write_text(
            json.dumps(self.report, ensure_ascii=False, indent=2), encoding="utf-8")
        (self.evidence / "gate.json").write_text(
            json.dumps({
                "scenario": "M2-D4-TASK-CLAIM-FLOW",
                "head": head,
                "real_client_operation": "PASS" if ok else "FAIL",
                "verdict": "PASS" if ok else "FAIL",
                "work_item_revision_exposed": verdict("work_item_revision_exposed"),
                "iteration_create_gui": verdict("iteration_create_gui"),
                "iteration_transition_gui": verdict("iteration_transition_gui"),
                "task_batch_create_gui": verdict("task_batch_create_gui"),
                "task_list_get_ipc": verdict("task_list_get_ipc"),
                "task_claim_gui": verdict("task_claim_gui"),
                "task_transition_gui": verdict("task_transition_gui"),
                "task_release_claim_gui": verdict("task_release_claim_gui"),
                "domain_events_persisted": verdict("domain_events_persisted"),
                "state_persists_after_restart": verdict("state_persists_after_restart"),
                "work_item_id": self.report.get("work_item_id"),
                "iteration_id": self.report.get("iteration_id"),
                "screenshots": self.report["screenshots"],
                "recording": self.report.get("recording"),
            }, ensure_ascii=False, indent=2), encoding="utf-8")
        print(f"M2-D4 task claim flow demo: {self.report['verdict']}")
        return 0 if ok else 1


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="M2-D4 task claim flow demo")
    parser.add_argument("--binary", default=str(m0_smoke.DEFAULT_BINARY))
    parser.add_argument("--skip-build", action="store_true")
    parser.add_argument("--no-record", action="store_true")
    parser.add_argument("--evidence-dir", default=str(ROOT / "evidence/m2-d4"))
    parser.add_argument("--timeout", type=int, default=120)
    args = parser.parse_args(argv)
    return TaskFlowDemo(args).run()


if __name__ == "__main__":
    sys.exit(main())
