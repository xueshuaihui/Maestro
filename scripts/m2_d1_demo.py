#!/usr/bin/env python3
"""M2-D1 demo: minimal role library on the real desktop client.

Through the real `maestro-desktop` GUI on an isolated fresh database (the real
DB is backed up and restored in `finally`):

    1. migrate via Diagnostics;
    2. navigate to 角色库 (the frozen /roles route);
    3. create a role draft through the real form (role.create -> SQLite);
    4. verify the role row through direct loopback IPC (role.list / role.get);
    5. publish the draft through the real 发布 button (role.publish);
    6. verify the frozen `asset.version.published` event and published status;
    7. quit cleanly.

Outputs under `--evidence-dir` (default evidence/m2-d1/): report.json,
gate.json, screenshots/m2-d1-*.png, optional demo/*.mov recording.

Exit codes: 0 all PASS / 1 verification FAIL / 2 usage / 3 environment.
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

TITLE = "M2-D1 Demo Reviewer"
RESP = "review generated code"
SKILLS = "rust,typescript"
EXPECT_DRAFT = "state=ROLE_CREATED"
EXPECT_PUBLISHED = "state=ROLE_PUBLISHED"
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


class RoleDemo(m0_acc.Acceptance):
    def __init__(self, args: argparse.Namespace) -> None:
        super().__init__(args)
        self.report: dict[str, object] = {
            "scenario": "M2-D1-ROLE-LIBRARY",
            "head": "",
            "steps": [],
            "screenshots": [],
        }
        self.rec_path = self.demo / "M2-D1-role-library-demo.mov"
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

    def db_roles(self) -> list[tuple[str, str, str]]:
        if not m0_smoke.DB.exists():
            return []
        con = sqlite3.connect(str(m0_smoke.DB))
        try:
            return con.execute(
                "SELECT role_id, name, status FROM role_definitions ORDER BY created_at"
            ).fetchall()
        finally:
            con.close()

    def db_events(self, event_type: str) -> list[str]:
        if not m0_smoke.DB.exists():
            return []
        con = sqlite3.connect(str(m0_smoke.DB))
        try:
            return [row[0] for row in con.execute(
                "SELECT payload_json FROM events WHERE event_type = ? ORDER BY cursor",
                (event_type,),
            ).fetchall()]
        finally:
            con.close()

    def run(self) -> int:
        for directory in (self.evidence, self.logs, self.shots, self.demo):
            directory.mkdir(parents=True, exist_ok=True)
        head = self.head()
        self.report["head"] = head
        print(f"M2-D1 role library demo | head={head}")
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
            proc, out, err = self.launch("m2d1")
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

            # Navigate to the 角色库 route through the real left-menu.
            if not self.press(pid, "角色库", 20):
                raise RuntimeError("could not navigate to 角色库")
            page_visible = self.wait_for_token(pid, "角色库", 20) and self.wait_for_token(
                pid, "新建角色草稿", 20)
            if not self.step("role_page_visible", page_visible):
                raise RuntimeError("role library page did not render")
            self.snap(pid, "m2-d1-role-page.png")

            # Create a role draft through the real form.
            typed_name = self.type_into(pid, "角色名称", TITLE)
            typed_resp = self.type_into(pid, "角色职责", RESP)
            typed_skills = self.type_into(pid, "角色技能", SKILLS)
            if not self.step("role_form_inputs_visible",
                             typed_name and typed_resp and typed_skills):
                raise RuntimeError("role form inputs missing")
            created = self.press(pid, "新建角色", 20) and self.wait_for_token(
                pid, EXPECT_DRAFT, 25)
            rows = self.db_roles()
            row = next((r for r in rows if r[1] == TITLE), None)
            if not self.step("role_create_gui", created and row is not None and row[2] == "draft",
                             role_id=row[0] if row else None,
                             status=row[2] if row else None):
                raise RuntimeError("role.create through GUI failed")
            role_id = str(row[0])
            self.report["role_id"] = role_id
            self.snap(pid, "m2-d1-role-created.png")

            # Verify through the real daemon IPC (role.list / role.get).
            listed = ipc("role.list", {}, "cid-m2d1-list")
            items = listed.get("result", {}).get("items", [])
            ipc_ok = any(item.get("asset_id") == role_id for item in items)
            got = ipc("role.get", {"id": role_id}, "cid-m2d1-get")
            ipc_get_ok = got.get("result", {}).get("asset_id") == role_id
            if not self.step("role_list_get_ipc", ipc_ok and ipc_get_ok,
                             items=len(items), ipc_status=got.get("result", {}).get("status")):
                raise RuntimeError("role.list/get over real IPC failed")

            # Publish the draft through the real 发布 button. antd renders a
            # two-character button as "发 布" in the AX tree, so use the
            # pressable title with that separator.
            # antd renders a two-character button as "发 布" in the AX tree.
            # axctl press fires every element with the exact title, so both
            # the real button and antd's duplicate are covered.
            published = self.press(pid, "发 布", 20) and self.wait_for_token(
                pid, EXPECT_PUBLISHED, 25)
            rows2 = self.db_roles()
            row2 = next((r for r in rows2 if r[0] == role_id), None)
            events = self.db_events("asset.version.published")
            if not self.step("role_publish_gui", published and row2 is not None and row2[2] == "published",
                             status=row2[2] if row2 else None, publish_events=len(events)):
                raise RuntimeError("role.publish through GUI failed")
            event_has_role = any(role_id in str(payload) for payload in events)
            if not self.step("publish_event_persisted", event_has_role and len(events) >= 1,
                             events=len(events)):
                raise RuntimeError("asset.version.published event missing")
            self.snap(pid, "m2-d1-role-published.png")

            # Clean quit; the role must survive a restart (verified via IPC after relaunch).
            exited, code = self.stop_clean(proc, out, err, graceful=True)
            self.step("clean_quit", exited and code == 0, exit_code=code)
            proc = out = err = None
            proc2, out2, err2 = self.launch("m2d1-restart")
            pid2 = proc2.pid
            restart_ok = self.wait_for_token(pid2, "AXWindow", 45)
            if not restart_ok:
                raise RuntimeError("client did not restart")
            self.sh([self.axctl, "front", str(pid2)])
            self.open_diagnostics(pid2)
            got2 = ipc("role.get", {"id": role_id}, "cid-m2d1-get2")
            persisted = got2.get("result", {}).get("status") == "published"
            if not self.step("role_persists_after_restart", persisted,
                             status=got2.get("result", {}).get("status")):
                raise RuntimeError("role did not persist across restart")
            self.press(pid2, "角色库", 20)
            self.wait_for_token(pid2, "角色库", 20)
            self.snap(pid2, "m2-d1-role-after-restart.png")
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
                "scenario": "M2-D1-ROLE-LIBRARY",
                "head": head,
                "real_client_operation": "PASS" if ok else "FAIL",
                "verdict": "PASS" if ok else "FAIL",
                "role_create_gui": verdict("role_create_gui"),
                "role_list_get_ipc": verdict("role_list_get_ipc"),
                "role_publish_gui": verdict("role_publish_gui"),
                "publish_event_persisted": verdict("publish_event_persisted"),
                "role_persists_after_restart": verdict("role_persists_after_restart"),
                "role_id": self.report.get("role_id"),
                "screenshots": self.report["screenshots"],
                "recording": self.report.get("recording"),
            }, ensure_ascii=False, indent=2), encoding="utf-8")
        print(f"M2-D1 role library demo: {self.report['verdict']}")
        return 0 if ok else 1


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="M2-D1 role library demo")
    parser.add_argument("--binary", default=str(m0_smoke.DEFAULT_BINARY))
    parser.add_argument("--skip-build", action="store_true")
    parser.add_argument("--no-record", action="store_true")
    parser.add_argument("--evidence-dir", default=str(ROOT / "evidence/m2-d1"))
    parser.add_argument("--timeout", type=int, default=120)
    args = parser.parse_args(argv)
    return RoleDemo(args).run()


if __name__ == "__main__":
    sys.exit(main())
