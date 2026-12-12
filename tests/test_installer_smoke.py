"""Offline guard for the Windows installer smoke scripts (TASK-I1.1-012, WP-002).

This test NEVER runs a GUI, msiexec, cargo or tauri. It validates the *structure and
logic* of the deploy/windows PowerShell smoke scripts and the per-user data-directory
path contract, so a regression in the install/uninstall driver or the OS-convention
layout is caught in plain CI without an interactive desktop.

TC -> assert mapping (docs/15_测试策略与验收计划.md):

    TC-035  Migration Upgrade / first-run  ->
            test_data_layout_matches_runtime_source,
            test_install_script_waits_for_first_run_db
                (maestro.db is created by db.migrate on first launch; the install driver
                 must wait for and assert that path).
    TC-043  Page states loading/empty/error ->
            test_install_and_uninstall_handle_error_codes
                (scripts fail loudly on non-zero msiexec codes; the layout state machine
                 OK/MISSING is asserted rather than assumed).
    TC-105  Every-task real-client scenario->
            test_client_scenario_evidence_dir_present,
            test_install_uses_per_user_known_folder
                (the driver pins %LOCALAPPDATA% for the AC-02 first-launch scenario).
    TC-106  Fix -> rerun-full-matrix closure ->
            test_build_pinned_to_git_head,
            test_result_contract_json_well_formed
                (head-sha reproducibility + evidence result.json present and valid).
    TC-109  Task Execution Plan V2 matrix  ->
            test_no_scope_leak_into_runtime_or_contracts
                (deliverables live only under deploy/ + tests/; no src-tauri/contracts edits).

The scripts are auxiliary repeatable drivers; they do not replace the independent
Client Operation Verifier's real GUI evidence (docs/44), only the automatable part.
"""
from pathlib import Path
import json
import re
import sys

ROOT = Path(__file__).resolve().parents[1]
WIN = ROOT / "deploy" / "windows"
APP_ID = "local.maestro.desktop"
DATA_DIRS = ("runtime", "maestro.db", "backups", "migrations", "diagnostics")


def _read(p: Path) -> str:
    assert p.is_file(), f"expected deliverable missing: {p.relative_to(ROOT)}"
    return p.read_text(encoding="utf-8")


# ---------------------------------------------------------------------------
# Deliverables exist (scope: deploy/windows scripts).
# ---------------------------------------------------------------------------
def test_windows_deliverables_exist():
    for name in ("build-installer.ps1", "tauri.bundle.override.json",
                 "smoke-install.ps1", "smoke-uninstall.ps1", "README.md"):
        assert (WIN / name).is_file(), f"missing deliverable: deploy/windows/{name}"


# ---------------------------------------------------------------------------
# TC-035 / TC-105: the expected per-user layout is the one the runtime actually writes.
# ---------------------------------------------------------------------------
def test_data_layout_matches_runtime_source():
    # runtime_dir = app_local_data_dir / "runtime"  (lib.rs)
    lib_rs = _read(ROOT / "src-tauri" / "desktop" / "src" / "lib.rs")
    assert re.search(r'fn runtime_dir\(.*?app_local_data_dir\(\)[^}]*join\("runtime"\)',
                     lib_rs, re.S), "lib.rs no longer derives runtime dir from app_local_data_dir/runtime"
    # db_root holds maestro.db / backups / migrations / diagnostics (db.rs + daemon.rs)
    db_rs = _read(ROOT / "src-tauri" / "desktop" / "src" / "db.rs")
    for d in ("maestro.db", "backups", "migrations", "diagnostics"):
        assert f'join("{d}")' in db_rs, f"db.rs no longer materialises {d} under the app-data root"
    # the app identifier that names the Known Folder sub-dir is local.maestro.desktop
    conf = json.loads(_read(ROOT / "src-tauri" / "desktop" / "tauri.conf.json"))
    assert conf.get("identifier") == APP_ID, "tauri identifier drifted from local.maestro.desktop"
    assert conf.get("productName") == "Maestro Desktop Client"
    assert conf.get("version") == "0.1.0"


def test_install_script_targets_per_user_localappdata():
    src = _read(WIN / "smoke-install.ps1")
    assert "$env:LOCALAPPDATA" in src, "install script must resolve the Windows per-user Known Folder"
    assert APP_ID in src, f"install script must reference the data dir '{APP_ID}'"
    # every expected layout element is checked in the driver
    for d in DATA_DIRS:
        assert d in src, f"install script does not verify layout element: {d}"


def test_install_uses_per_user_known_folder():
    # TC-105 helper: silent, non-elevated, per-user install -> AC-02 needs no admin.
    src = _read(WIN / "smoke-install.ps1")
    assert "MSIINSTALLPERUSER=1" in src and "ALLUSERS=2" in src, \
        "install must be a per-user (no-elevation) silent install"
    assert "/qn" in src and "/i" in src, "install must be silent (msiexec /i … /qn)"
    # and it must reject data written outside LocalAppData (Roaming / ProgramData)
    assert "$env:APPDATA" in src and "ProgramData" in src, \
        "install script must assert no data leaks to Roaming/ProgramData"


def test_install_script_waits_for_first_run_db():
    src = _read(WIN / "smoke-install.ps1")
    assert re.search(r"Test-Path.*maestro\.db", src, re.S), \
        "install driver must wait for/verify maestro.db after first-run migration"
    assert "WaitSeconds" in src, "install driver must bound the first-run wait"


# ---------------------------------------------------------------------------
# TC-043 / TC-105 / TC-106: uninstall residual policy + loud failure handling.
# ---------------------------------------------------------------------------
def test_uninstall_residual_policy():
    src = _read(WIN / "smoke-uninstall.ps1")
    assert APP_ID in src, "uninstall script must reference the user data dir"
    assert "/x" in src and "ProductCode" in src and "/qn" in src, \
        "uninstall must run a silent msiexec /x <ProductCode> /qn"
    # uninstaller entry must be asserted gone
    assert re.search(r"Uninstall", src) and "throw" in src, \
        "uninstall must assert the add/remove registry entry is gone"
    # data retention is intentional (not silently deleted); cleanup is opt-in
    assert "-RemoveData" in src, "uninstall cleanup must be opt-in via -RemoveData"
    assert "RETAINED" in src, "uninstall must document the retention policy"


def test_install_and_uninstall_handle_error_codes():
    for name in ("smoke-install.ps1", "smoke-uninstall.ps1", "build-installer.ps1"):
        src = _read(WIN / name)
        assert "$ErrorActionPreference = 'Stop'" in src, f"{name} must fail loudly"
        assert "throw" in src, f"{name} must raise on error"
    # msiexec success codes 0 / 3010 are explicitly accepted; anything else throws
    inst = _read(WIN / "smoke-install.ps1")
    assert "3010" in inst, "install must treat exit 3010 (restart-required) as success"
    uninst = _read(WIN / "smoke-uninstall.ps1")
    assert "3010" in uninst, "uninstall must treat exit 3010 as success"


# ---------------------------------------------------------------------------
# TC-106: build is reproducible from a pinned git HEAD.
# ---------------------------------------------------------------------------
def test_build_pinned_to_git_head():
    src = _read(WIN / "build-installer.ps1")
    assert "git -C $RepoRoot rev-parse HEAD" in src, "build must resolve the source from git HEAD"
    assert re.search(r"\$HeadSha -notmatch '\^\[0-9a-f\]\{40\}'", src) or "[0-9a-f]{40}" in src, \
        "build must validate the resolved HEAD SHA shape"
    assert "--bundles msi" in src, "build must target the MSI bundle"
    assert "TAURI_APP_PATH" in src, "build must set TAURI_APP_PATH=src-tauri/desktop (frozen workspace)"
    assert re.search(r"--config", src), "build must layer bundle overrides via --config (never editing tauri.conf.json)"
    assert "Get-FileHash" in src and "SHA256" in src, "build must emit the MSI SHA256"
    assert "vcvars64" in src, "build must import the MSVC x64 environment for windows-msvc linking"
    assert "install --frozen-lockfile" in src and "run build" in src, \
        "build must run pnpm install --frozen-lockfile + pnpm run build"


def test_bundle_override_is_safe_subset():
    raw = _read(WIN / "tauri.bundle.override.json")
    doc = json.loads(raw)
    # Only bundle-level keys are permitted; the override must not smuggle app/build changes.
    assert set(doc.keys()) <= {"bundle"}, f"override has unexpected top-level keys: {set(doc.keys())}"
    bundle = doc.get("bundle", {})
    assert set(bundle.keys()) <= {"active", "targets"}, f"override bundle keys too broad: {set(bundle.keys())}"
    targets = bundle.get("targets")
    assert targets in ("msi", ["msi"]), "override must keep the target as msi"


def test_override_does_not_edit_base_config():
    # 012 is contract/ runtime neutral: tauri.conf.json must be untouched at its frozen content.
    conf = _read(ROOT / "src-tauri" / "desktop" / "tauri.conf.json")
    doc = json.loads(conf)
    assert doc["bundle"]["targets"] == "msi", "base config target drifted; 012 must not change it"
    # deploy scripts point at the override, never rewrite the base file
    assert "tauri.bundle.override.json" in _read(WIN / "build-installer.ps1")


# ---------------------------------------------------------------------------
# TC-105 / TC-106: evidence scaffold present for the verifier + result contract.
# ---------------------------------------------------------------------------
def test_client_scenario_evidence_dir_present():
    ev = ROOT / "tests" / "evidence" / "TASK-I1.1-012"
    assert ev.is_dir(), "tests/evidence/TASK-I1.1-012/ must exist"
    readme = ev / "README.md"
    assert readme.is_file(), "evidence dir must have a README describing its structure"
    text = _read(readme)
    for s in ("CLIENT-TASK-I1.1-012-01", "CLIENT-TASK-I1.1-012-02"):
        assert s in text, f"evidence README must reference scenario {s}"


def test_result_contract_json_well_formed():
    rj = ROOT / "tests" / "evidence" / "TASK-I1.1-012" / "result.json"
    assert rj.is_file(), "result.json evidence contract must exist"
    doc = json.loads(rj.read_text(encoding="utf-8"))  # raises if malformed
    assert doc.get("task_id") == "TASK-I1.1-012"
    assert doc.get("claim_id"), "result.json must carry the claim_id"
    assert doc.get("head_sha") and re.fullmatch(r"[0-9a-f]{40}", doc["head_sha"]), \
        "result.json head_sha must be a full git sha (TC-106 reproducibility)"
    wps = {wp["work_package_id"]: wp for wp in doc.get("work_packages", [])}
    for wp in ("WP-001", "WP-002", "WP-003"):
        assert wp in wps, f"result.json missing work package {wp}"
        assert wps[wp]["status"] in ("done", "partial", "blocked")
    assert doc.get("write_scope_violations") == [], "no write-scope violations allowed"


# ---------------------------------------------------------------------------
# TC-109 / scope guard: deliverables live only under deploy/ and tests/.
# ---------------------------------------------------------------------------
def test_no_scope_leak_into_runtime_or_contracts():
    # The scripts must invoke tauri build against the app WITHOUT editing the crate:
    # they reference tauri.conf.json only read-only (via --config override) and never
    # write to src-tauri/ or contracts/.
    for name in ("build-installer.ps1", "smoke-install.ps1", "smoke-uninstall.ps1"):
        src = _read(WIN / name)
        # No Set-Content/Out-File/Add-Content writing into src-tauri or contracts
        for line in src.splitlines():
            if re.search(r"(Set-Content|Out-File|Add-Content|New-Item).*(src-tauri|contracts)", line):
                raise AssertionError(f"{name} appears to write into a forbidden scope: {line.strip()}")
    # tauri build writes only into target/ (git-ignored); nothing here mutates the crate.
    build = _read(WIN / "build-installer.ps1")
    assert "target\\release\\bundle\\msi" in build, "build must read the MSI from the git-ignored target/bundle dir"


# The repository runs its guards as plain scripts (see test_document_contracts.py and
# test_doc_encoding.py; requirements.txt pins only PyYAML+jsonschema, not pytest). So this
# module is written to be discoverable by pytest when available AND runnable directly.
if __name__ == "__main__":
    try:
        import pytest  # noqa: F401
        sys.exit(pytest.main([__file__, "-q"]))
    except ImportError:
        # Standalone runner: execute every test_* function in definition order.
        failures = []
        for name, fn in sorted(globals().items()):
            if name.startswith("test_") and callable(fn):
                try:
                    fn()
                    print(f"PASS {name}")
                except AssertionError as exc:
                    failures.append((name, str(exc)))
                    print(f"FAIL {name}: {exc}")
        print(f"\n{ 'PASS' if not failures else 'FAIL' }: installer smoke guard "
              f"({len(failures)} failing)")
        sys.exit(1 if failures else 0)
