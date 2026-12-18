#!/usr/bin/env python3
"""M2-D2 demo: minimal team + employee libraries on the real desktop client.

Through the real `maestro-desktop` GUI on an isolated fresh database (the real
DB is backed up and restored in `finally`):

    1. migrate via Diagnostics;
    2. 员工档案: create an employee through the real form (employee.create);
    3. verify `employee_profiles` rows and direct loopback IPC;
    4. 团队库: create a team with that employee as member (team.create) and
       verify real `team_version_members` rows;
    5. publish the team through the real 发布 button (team.publish) and verify
       the frozen `asset.version.published` event;
    6. clean restart: team stays published, employee stays active;
    7. disable the employee through the real 停用员工 button
       (employee.disable) and verify the persisted status.

Outputs under `--evidence-dir` (default evidence/m2-d2/): report.json,
gate.json, screenshots/m2-d2-*.png, optional demo/*.mov recording.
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

EMP_NAME = "M2-D2 Demo Engineer"
EMP_SKILLS = "rust,typescript"
TEAM_NAME = "M2-D2 Core Team"
TEAM_DESC = "minimal delivery team"
EXPECT_EMP_CREATED = "state=EMPLOYEE_CREATED"
EXPECT_TEAM_CREATED = "state=TEAM_CREATED"
EXPECT_TEAM_PUBLISHED = "state=TEAM_PUBLISHED"
EXPECT_EMP_DISABLED = "state=EMPLOYEE_DISABLED"
RUNTIME_FILE = (Path.home() / "Library/Application Support/local.maestro.desktop"
                / "runtime/daemon.json")


def ipc(method: str, params: dict[str, object], cid: str) -> dict[str, object]:
    """One direct loopback JSON-RPC call against the real daemon."""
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


class TeamEmployeeDemo(m0_acc.Acceptance):
    def __init__(self, args: argparse.Namespace) -> None:
        super().__init__(args)
        self.report: dict[str, object] = {
            "scenario": "M2-D2-TEAM-EMPLOYEE-LIBRARY",
            "head": "",
            "steps": [],
            "screenshots": [],
        }
        self.rec_path = self.demo / "M2-D2-team-employee-demo.mov"
        self.rec_proc: subprocess.Popen[bytes] | None = None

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

    def _query(self, sql: str, params: tuple[object, ...] = ()) -> list[tuple]:
        if not m0_smoke.DB.exists():
            return []
        con = sqlite3.connect(str(m0_smoke.DB))
        try:
            return con.execute(sql, params).fetchall()
        finally:
            con.close()

    def db_employees(self) -> list[tuple[str, str, int]]:
        return [
            (row[0], row[1], int(row[2]))
            for row in self._query(
                "SELECT employee_id, display_name, enabled FROM employee_profiles ORDER BY created_at"
            )
        ]

    def db_teams(self) -> list[tuple[str, str, str]]:
        return [
            (row[0], row[1], row[2])
            for row in self._query(
                "SELECT team_id, name, status FROM team_definitions ORDER BY created_at"
            )
        ]

    def db_team_members(self, version_id: str) -> list[tuple[str, int]]:
        return [
            (row[0], int(row[1]))
            for row in self._query(
                "SELECT employee_id, priority FROM team_version_members "
                "WHERE team_version_id = ?",
                (version_id,),
            )
        ]

    def db_events(self, event_type: str) -> list[str]:
        return [
            str(row[0])
            for row in self._query(
                "SELECT payload_json FROM events WHERE event_type = ? ORDER BY cursor",
                (event_type,),
            )
        ]

    def run(self) -> int:
        for directory in (self.evidence, self.logs, self.shots, self.demo):
            directory.mkdir(parents=True, exist_ok=True)
        head = self.head()
        self.report["head"] = head
        print(f"M2-D2 team/employee library demo | head={head}")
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
            proc, out, err = self.launch("m2d2")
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

            # 员工档案: create one employee through the real form.
            if not self.press(pid, "员工档案", 20):
                raise RuntimeError("could not navigate to 员工档案")
            page_visible = self.wait_for_token(pid, "新建员工", 20)
            if not self.step("employee_page_visible", page_visible):
                raise RuntimeError("employee page did not render")
            typed_name = self.type_into(pid, "员工姓名", EMP_NAME)
            typed_skills = self.type_into(pid, "员工技能", EMP_SKILLS)
            if not self.step("employee_form_inputs_visible", typed_name and typed_skills):
                raise RuntimeError("employee form inputs missing")
            created_emp = self.press(pid, "新建员工", 20) and self.wait_for_token(
                pid, EXPECT_EMP_CREATED, 25)
            emps = self.db_employees()
            emp_row = next((r for r in emps if r[1] == EMP_NAME), None)
            if not self.step("employee_create_gui",
                             created_emp and emp_row is not None and emp_row[2] == 1,
                             employee_id=emp_row[0] if emp_row else None,
                             enabled=emp_row[2] if emp_row else None):
                raise RuntimeError("employee.create through GUI failed")
            employee_id = str(emp_row[0])
            self.report["employee_id"] = employee_id
            self.snap(pid, "m2-d2-employee-created.png")

            emp_list = ipc("employee.list", {}, "cid-m2d2-emp-list")
            emp_items = emp_list.get("result", {}).get("items", [])
            emp_got = ipc("employee.get", {"id": employee_id}, "cid-m2d2-emp-get")
            if not self.step("employee_list_get_ipc",
                             any(item.get("employee_id") == employee_id for item in emp_items)
                             and emp_got.get("result", {}).get("employee_id") == employee_id,
                             items=len(emp_items),
                             status=emp_got.get("result", {}).get("status")):
                raise RuntimeError("employee.list/get over real IPC failed")

            # 团队库: create a team referencing that real employee.
            if not self.press(pid, "团队库", 20):
                raise RuntimeError("could not navigate to 团队库")
            team_visible = self.wait_for_token(pid, "新建团队草稿", 20) and \
                self.wait_for_token(pid, "团队列表（0）", 20)
            if not self.step("team_page_visible", team_visible):
                raise RuntimeError("team page did not render or list not empty")
            typed_tname = self.type_into(pid, "团队名称", TEAM_NAME)
            typed_tdesc = self.type_into(pid, "团队描述", TEAM_DESC)
            typed_members = self.type_into(pid, "成员员工ID", employee_id)
            if not self.step("team_form_inputs_visible",
                             typed_tname and typed_tdesc and typed_members):
                raise RuntimeError("team form inputs missing")
            created_team = self.press(pid, "新建团队", 20) and self.wait_for_token(
                pid, EXPECT_TEAM_CREATED, 25)
            teams = self.db_teams()
            team_row = next((r for r in teams if r[1] == TEAM_NAME), None)
            team_id = str(team_row[0]) if team_row else ""
            versions = self._query(
                "SELECT team_version_id FROM team_versions WHERE team_id = ?", (team_id,))
            version_id = str(versions[0][0]) if versions else ""
            members = self.db_team_members(version_id) if version_id else []
            if not self.step("team_create_gui",
                             created_team and team_row is not None and team_row[2] == "draft"
                             and [m[0] for m in members] == [employee_id],
                             team_id=team_id or None,
                             status=team_row[2] if team_row else None,
                             members=[m[0] for m in members]):
                raise RuntimeError("team.create through GUI failed")
            self.report["team_id"] = team_id
            self.report["version_id"] = version_id
            self.snap(pid, "m2-d2-team-created.png")

            team_list = ipc("team.list", {}, "cid-m2d2-team-list")
            team_items = team_list.get("result", {}).get("items", [])
            team_got = ipc("team.get", {"id": team_id}, "cid-m2d2-team-get")
            if not self.step("team_list_get_ipc",
                             any(item.get("asset_id") == team_id for item in team_items)
                             and team_got.get("result", {}).get("asset_id") == team_id,
                             items=len(team_items),
                             status=team_got.get("result", {}).get("status")):
                raise RuntimeError("team.list/get over real IPC failed")

            # Publish through the real 发布 button (antd renders "发 布").
            published = self.press(pid, "发 布", 20) and self.wait_for_token(
                pid, EXPECT_TEAM_PUBLISHED, 25)
            teams2 = self.db_teams()
            team_row2 = next((r for r in teams2 if r[0] == team_id), None)
            events = self.db_events("asset.version.published")
            if not self.step("team_publish_gui",
                             published and team_row2 is not None
                             and team_row2[2] == "published",
                             status=team_row2[2] if team_row2 else None,
                             publish_events=len(events)):
                raise RuntimeError("team.publish through GUI failed")
            event_has_team = any(team_id in str(payload) for payload in events)
            if not self.step("publish_event_persisted",
                             event_has_team and len(events) >= 1, events=len(events)):
                raise RuntimeError("asset.version.published event missing")
            self.snap(pid, "m2-d2-team-published.png")

            # Clean quit; team stays published, employee stays active.
            exited, code = self.stop_clean(proc, out, err, graceful=True)
            self.step("clean_quit", exited and code == 0, exit_code=code)
            proc = out = err = None
            proc2, out2, err2 = self.launch("m2d2-restart")
            pid2 = proc2.pid
            if not self.wait_for_token(pid2, "AXWindow", 45):
                raise RuntimeError("client did not restart")
            self.sh([self.axctl, "front", str(pid2)])
            self.open_diagnostics(pid2)
            team_after = ipc("team.get", {"id": team_id}, "cid-m2d2-team-get2")
            emp_after = ipc("employee.get", {"id": employee_id}, "cid-m2d2-emp-get2")
            persisted = (team_after.get("result", {}).get("status") == "published"
                         and emp_after.get("result", {}).get("status") == "active")
            if not self.step("team_employee_persist_after_restart", persisted,
                             team_status=team_after.get("result", {}).get("status"),
                             employee_status=emp_after.get("result", {}).get("status")):
                raise RuntimeError("team/employee did not persist across restart")

            # Disable the employee through the real 停用员工 button.
            if not self.press(pid2, "员工档案", 20):
                raise RuntimeError("could not navigate to 员工档案 after restart")
            self.wait_for_token(pid2, "员工列表（1）", 20)
            disabled_gui = self.press(pid2, "停用员工", 20) and self.wait_for_token(
                pid2, EXPECT_EMP_DISABLED, 25)
            emps2 = self.db_employees()
            emp_row2 = next((r for r in emps2 if r[0] == employee_id), None)
            if not self.step("employee_disable_gui",
                             disabled_gui and emp_row2 is not None and emp_row2[2] == 0,
                             enabled=emp_row2[2] if emp_row2 else None):
                raise RuntimeError("employee.disable through GUI failed")
            emp_after2 = ipc("employee.get", {"id": employee_id}, "cid-m2d2-emp-get3")
            if not self.step("employee_disable_ipc",
                             emp_after2.get("result", {}).get("status") == "disabled",
                             status=emp_after2.get("result", {}).get("status")):
                raise RuntimeError("employee.disable not visible over IPC")
            self.snap(pid2, "m2-d2-after-restart.png")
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
                "scenario": "M2-D2-TEAM-EMPLOYEE-LIBRARY",
                "head": head,
                "real_client_operation": "PASS" if ok else "FAIL",
                "verdict": "PASS" if ok else "FAIL",
                "employee_create_gui": verdict("employee_create_gui"),
                "employee_list_get_ipc": verdict("employee_list_get_ipc"),
                "team_create_gui": verdict("team_create_gui"),
                "team_list_get_ipc": verdict("team_list_get_ipc"),
                "team_publish_gui": verdict("team_publish_gui"),
                "publish_event_persisted": verdict("publish_event_persisted"),
                "team_employee_persist_after_restart":
                    verdict("team_employee_persist_after_restart"),
                "employee_disable_gui": verdict("employee_disable_gui"),
                "employee_disable_ipc": verdict("employee_disable_ipc"),
                "employee_id": self.report.get("employee_id"),
                "team_id": self.report.get("team_id"),
                "screenshots": self.report["screenshots"],
                "recording": self.report.get("recording"),
            }, ensure_ascii=False, indent=2), encoding="utf-8")
        print(f"M2-D2 team/employee library demo: {self.report['verdict']}")
        return 0 if ok else 1


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="M2-D2 team + employee library demo")
    parser.add_argument("--binary", default=str(m0_smoke.DEFAULT_BINARY))
    parser.add_argument("--skip-build", action="store_true")
    parser.add_argument("--no-record", action="store_true")
    parser.add_argument("--evidence-dir", default=str(ROOT / "evidence/m2-d2"))
    parser.add_argument("--timeout", type=int, default=120)
    args = parser.parse_args(argv)
    return TeamEmployeeDemo(args).run()


if __name__ == "__main__":
    sys.exit(main())
