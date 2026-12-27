#!/usr/bin/env python3
"""V2.0 real-client GUI verification with prototype interaction parity.

Uses the same real macOS AXUIElement driver and real release binary as
scripts/client_harness.py; never mocks, never calls IPC/API in place of GUI.
For each slice it writes evidence/REQ-V2-<slice>/{report.json,gate.json,
prototype-diff.md,screenshots/*,logs/*}.
"""
from __future__ import annotations

import argparse
import json
import shutil
import subprocess
import sys
import time
from contextlib import contextmanager
from datetime import datetime, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))
import client_harness as harness  # noqa: E402
import m0_smoke  # noqa: E402

BASELINE = Path("/Users/xuesh/WorkBuddy/2026-12-22-21-55-14/V2.0-原型交互对照基线.json")
SHOT = Path(
    "/Users/xuesh/Library/Application Support/Doubao/Default/.doubao/agent_mode/"
    "workspace/.skills/html/scripts/shot.py"
)
VERSION = "V2.0.0"
INPUT = "对账页要支持差异导出，5 万行以内 3 秒出结果"
UPDATES_STATE = (
    Path.home() / "Library/Application Support/local.maestro.desktop/runtime/updates/state"
)
PACK_POINTERS = ("active.json", "boot.json")


@contextmanager
def builtin_ui_only():
    """Temporarily stash the active remote runtime pack pointer so the real
    release binary serves the built-in UI compiled from local src/.

    The updater's active.json points at a stale remote pack (rt-e2e-2) that
    shadows the freshly built UI. Stashing only those two pointer files leaves
    the real DB, CLI pool and daemon untouched; they are always restored.
    """
    stash = Path("/tmp") / f"maestro-v2-pack-{time.time_ns()}"
    stash.mkdir(parents=True, exist_ok=True)
    moved: list[tuple[Path, Path]] = []
    for name in PACK_POINTERS:
        src = UPDATES_STATE / name
        if src.is_file():
            dst = stash / name
            shutil.move(str(src), str(dst))
            moved.append((src, dst))
    try:
        yield bool(moved)
    finally:
        for src, dst in moved:
            shutil.move(str(dst), str(src))
        shutil.rmtree(stash, ignore_errors=True)


def stamp() -> str:
    return datetime.now(timezone.utc).isoformat()


def evidence_fields() -> dict[str, str]:
    return {"ts": stamp(), "version": VERSION, "producer": "scripts/v2_launch_gui_demo.py"}


def run(runner: harness.Runner, cmd: list[str], cwd: Path | None = None):
    return runner.run(cmd, cwd=str(cwd) if cwd else None)


def prototype_check(runner: harness.Runner, slice_id: str, evidence: Path) -> dict:
    """Run the exact same path on the frozen prototype and capture its DOM."""
    if not SHOT.is_file():
        return {"status": "SKIP", "reason": f"shot.py unavailable: {SHOT}"}
    probe = evidence / "logs" / f"prototype-{slice_id}.js"
    probe.write_text(
        """(() => {
  const $=s=>document.querySelector(s);
  const fire=(el,t)=>el.dispatchEvent(new Event(t,{bubbles:true}));
  const R={};
  try{
    $('#nav-launch').click();
    R.launch={
      launchChecks:$('#launchChecks')?$('#launchChecks').innerText.replace(/\\s+/g,' '):null,
      plainInput:$('#plainInput')?$('#plainInput').id:null,
      genDraft:$('#genDraft')?$('#genDraft').innerText:null,
      stripe:document.body.innerText.indexOf('生成方案不占执行器，也不建 Run')>=0,
    };
    const input=$('#plainInput');
    input.value='对账页要支持差异导出，5 万行以内 3 秒出结果';
    fire(input,'input'); fire(input,'change');
    $('#genDraft').click();
    R.draft={
      draftReadyBadge:$('#draftReadyBadge')?$('#draftReadyBadge').innerText:null,
      draftTitle:$('#draftTitle')?$('#draftTitle').value:null,
      draftAcc:$('#draftAcc')?$('#draftAcc').value:null,
      launchChecks:$('#launchChecks')?$('#launchChecks').innerText.replace(/\\s+/g,' '):null,
      checks:Array.from(document.querySelectorAll('#checks .check')).map(x=>x.innerText.replace(/\\s+/g,' ')),
      launchBtn:$('#launchBtn')?{disabled:$('#launchBtn').hasAttribute('disabled'),text:$('#launchBtn').innerText}:null,
      nodeList:$('#nodeList')?true:false,
    };
  }catch(e){ R.error=e.message; }
  return JSON.stringify(R);
})()""",
        encoding="utf-8",
    )
    proc = run(
        runner,
        [sys.executable, str(SHOT), "maestro_v6_demo.html", "--eval-file", str(probe), "--json", "json"],
        ROOT / "prototype",
    )
    if proc.returncode != 0:
        return {"status": "FAIL", "reason": proc.stderr[-500:]}
    payload = json.loads(proc.stdout)
    raw = payload["views"]["desktop"]["eval"]["result"]
    dom = json.loads(raw) if isinstance(raw, str) else raw
    shot_dest = evidence / "screenshots" / f"prototype-{slice_id}.png"
    run(runner, ["screencapture", "-x", str(shot_dest)])
    return {"status": "PASS", "dom": dom, "screenshot": str(shot_dest.relative_to(ROOT))}


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--slice", default="03.1")
    parser.add_argument("--evidence-dir")
    args = parser.parse_args()

    slice_id = args.slice
    evidence = Path(args.evidence_dir) if args.evidence_dir else ROOT / "evidence" / f"REQ-V2-{slice_id}"
    (evidence / "logs").mkdir(parents=True, exist_ok=True)
    (evidence / "screenshots").mkdir(parents=True, exist_ok=True)
    baseline = json.loads(BASELINE.read_text(encoding="utf-8"))["tasks"][slice_id]
    runner = harness.Runner()
    simple_args = argparse.Namespace(axctl=None)
    axctl, axctl_source = harness.prepare_axctl(runner, simple_args, evidence)
    key_src = evidence / "tools" / "keyctl.swift"
    keyctl = evidence / "tools" / "keyctl"
    key_src.write_text(m0_smoke.KEYCTL_SWIFT, encoding="utf-8")
    if not keyctl.is_file():
        compiled = run(runner, ["swiftc", "-O", str(key_src), "-o", str(keyctl)])
        if compiled.returncode != 0:
            raise RuntimeError(f"keyctl compile failed: {compiled.stderr[-500:]}")
    binary = harness.binary_path("/Users/xuesh/.maestro/cargo-target")
    if not binary.is_file():
        raise SystemExit(f"release client missing: {binary}")

    steps: list[dict] = []
    dump = ""
    pack_stashed = False
    with builtin_ui_only() as pack_stashed:
        process = runner.popen(
            [str(binary)],
            cwd=str(ROOT),
            stdout_path=str(evidence / "logs" / "client-stdout.log"),
            stderr_path=str(evidence / "logs" / "client-stderr.log"),
        )
        try:
            # Wait for the real AXWindow to appear.
            for _ in range(60):
                dump = run(runner, [axctl, "dump", str(process.pid), "80"]).stdout
                if "AXWindow" in dump:
                    break
                time.sleep(0.5)
            if "AXWindow" not in dump:
                raise RuntimeError("real client AXWindow never appeared")

            def press(target: str, expects: list[str]) -> None:
                """Poll until the AX control is actionable, then press and read back."""
                nonlocal dump
                result = None
                for _ in range(30):
                    found = run(runner, [axctl, "find", str(process.pid), target]).stdout
                    if any(
                        ("AXButton" in line or "AXMenuItem" in line) and f"T=[{target}]" in line
                        for line in found.splitlines()
                    ):
                        result = run(runner, [axctl, "press", str(process.pid), target])
                        if result.returncode == 0:
                            break
                    time.sleep(0.5)
                if result is None:
                    result = run(runner, [axctl, "press", str(process.pid), target])
                missing = expects
                for _ in range(20):
                    dump = run(runner, [axctl, "dump", str(process.pid), "80"]).stdout
                    missing = [token for token in expects if token not in dump]
                    if not missing:
                        break
                    time.sleep(0.5)
                steps.append({
                    "action": "press", "target": target, "exit": result.returncode,
                    "expect_contains": expects, "missing": missing,
                    "verdict": "PASS" if result.returncode == 0 and not missing else "FAIL",
                })

            def type_into(target: str, value: str) -> None:
                """Focus a controlled React input via AX and type real CGEvent
                keystrokes so React's onChange actually fires."""
                nonlocal dump
                run(runner, [keyctl, "activate", str(process.pid)])
                focused = False
                for _ in range(20):
                    found = run(runner, [axctl, "find", str(process.pid), target]).stdout
                    if target in found:
                        r = run(runner, [axctl, "press", str(process.pid), target])
                        if r.returncode == 0:
                            focused = True
                            break
                    time.sleep(0.5)
                run(runner, [keyctl, "clear"])
                typed = run(runner, [keyctl, "type", value])
                time.sleep(0.5)
                dump = run(runner, [axctl, "dump", str(process.pid), "80"]).stdout
                steps.append({
                    "action": "type_into", "target": target, "value": value,
                    "exit": typed.returncode, "focused": focused,
                    "readback": value in dump,
                    "verdict": "PASS" if focused and typed.returncode == 0 and value in dump else "FAIL",
                })

            def screenshot(name: str) -> None:
                dest = evidence / "screenshots" / name
                result = run(runner, ["screencapture", "-x", str(dest)])
                steps.append({
                    "action": "screenshot", "target": name, "exit": result.returncode,
                    "bytes": dest.stat().st_size if dest.exists() else 0,
                    "verdict": "PASS" if result.returncode == 0 and dest.exists() and dest.stat().st_size > 0 else "FAIL",
                })

            def dump_read(expects: list[str], label: str) -> None:
                nonlocal dump
                dump = run(runner, [axctl, "dump", str(process.pid), "80"]).stdout
                missing = [token for token in expects if token not in dump]
                steps.append({
                    "action": "dump_read", "target": label,
                    "expect_contains": expects, "missing": missing,
                    "verdict": "PASS" if not missing else "FAIL",
                })

            press("需求工作台", ["一句话开工", "生成开工方案"])
            type_into("一句话输入", INPUT)
            press("生成开工方案", ["草案与四检", "四检（开工页同源，随本机状态变）："])
            dump_read(
                ["标题（可以改；没有一个必填项）", "验收（每条一行，goal 要求 ≥2 条）",
                 "目标可执行", "路线可跑", "人齐", "环境就绪", "开工 ⌘↵"],
                "draft-and-four-gates",
            )
            screenshot(f"v2-{slice_id}-draft.png")
            (evidence / "logs" / f"axdump-{slice_id}.txt").write_text(dump, encoding="utf-8")
        finally:
            harness.cleanup_process(runner, process, binary)

    proto = prototype_check(runner, slice_id, evidence)
    # Real AX readback against every baseline anchor, not a nominal membership test.
    anchor_tokens = {
        "#plainInput": "一句话输入",
        "#genDraft": "生成开工方案",
        "#launchChecks": "四检（开工页同源，随本机状态变）：",
        "#draftTitle": "标题（可以改；没有一个必填项）",
        "#draftAcc": "验收（每条一行，goal 要求 ≥2 条）",
        "#nodeList": "节点 × 人 × 工具",
    }
    step_by_target = {(s["action"], s.get("target")): s for s in steps}
    checks = []
    for anchor in baseline["anchors"]:
        token = anchor_tokens.get(anchor, "")
        ok = False
        if ("type_into", token) in step_by_target:
            ok = step_by_target[("type_into", token)]["verdict"] == "PASS"
        elif ("press", token) in step_by_target:
            ok = step_by_target[("press", token)]["verdict"] == "PASS"
        elif token and token in dump:
            ok = True
        checks.append({"anchor": anchor, "status": "PASS" if ok else "DIFF", "readback": token})

    dom = proto.get("dom", {})
    launch_dom = dom.get("launch", {})
    draft_dom = dom.get("draft", {})
    parity = {
        "launch_stripe": {
            "prototype": launch_dom.get("stripe"),
            "real_client": "生成方案不占执行器，也不建 Run" in dump,
        },
        "launch_checks_label": {
            "prototype": "四检（开工页同源，随本机状态变）：" in (launch_dom.get("launchChecks") or ""),
            "real_client": "四检（开工页同源，随本机状态变）：" in dump,
        },
        "launch_btn": {
            "prototype": draft_dom.get("launchBtn"),
            "real_client_text": "开工 ⌘↵" if "开工 ⌘↵" in dump else None,
        },
        "check_names": {
            "prototype": [
                c.split(" ")[1] for c in draft_dom.get("checks", [])
                if len(c.split(" ")) > 1
            ],
            "real_client": [k for k in ("目标可执行", "路线可跑", "人齐", "环境就绪") if k in dump],
        },
        "draft_title": {
            "prototype": draft_dom.get("draftTitle"),
            "real_client": "对账页要支持差异导出" in dump,
        },
        "draft_acceptance": {
            "prototype": draft_dom.get("draftAcc"),
            "real_client": all(
                x in dump for x in ("对账差异清单可导出", "5 万行以内 3 秒出结果", "有回归用例并通过")
            ),
        },
        "dynamic_check_details": {
            "status": "DEFERRED",
            "prototype": draft_dom.get("checks"),
            "note": "本机 CLI/岗位与原型模拟机不同；由 REQ-V2-03.2~05.4 逐条对齐",
        },
    }
    parity["launch_stripe"]["match"] = (
        parity["launch_stripe"]["prototype"] == parity["launch_stripe"]["real_client"]
    )
    parity["launch_checks_label"]["match"] = (
        parity["launch_checks_label"]["prototype"] == parity["launch_checks_label"]["real_client"]
    )
    parity["launch_btn"]["match"] = parity["launch_btn"]["prototype"] is not None and (
        parity["launch_btn"]["real_client_text"] == parity["launch_btn"]["prototype"]["text"]
    )
    parity["check_names"]["match"] = (
        parity["check_names"]["prototype"] == parity["check_names"]["real_client"]
    )
    parity["draft_title"]["match"] = parity["draft_title"]["real_client"]
    parity["draft_acceptance"]["match"] = parity["draft_acceptance"]["real_client"]

    diff_lines = [
        f"# Prototype interaction parity · REQ-V2-{slice_id}",
        "",
        f"- ts: {stamp()}",
        f"- baseline task: {slice_id}",
        f"- prototype status: {proto['status']}",
        f"- built-in UI forced (stale pack stashed): {pack_stashed}",
        f"- real client steps: {len(steps)} / PASS {sum(s['verdict'] == 'PASS' for s in steps)}",
        "",
        "| Anchor | Status | AX readback |",
        "|---|---|---|",
    ]
    diff_lines += [f"| `{c['anchor']}` | {c['status']} | `{c['readback']}` |" for c in checks]
    diff_lines += ["", "## Parity detail", "", "```json",
                   json.dumps(parity, ensure_ascii=False, indent=2), "```"]
    diff_lines += ["", "## Prototype DOM", "", "```json",
                   json.dumps(dom, ensure_ascii=False, indent=2), "```"]
    (evidence / "prototype-diff.md").write_text("\n".join(diff_lines) + "\n", encoding="utf-8")

    parity_keys = (
        "launch_stripe", "launch_checks_label", "launch_btn",
        "check_names", "draft_title", "draft_acceptance",
    )
    all_pass = (
        all(step["verdict"] == "PASS" for step in steps)
        and all(c["status"] == "PASS" for c in checks)
        and proto["status"] == "PASS"
        and all(parity[k]["match"] for k in parity_keys)
    )
    report = {
        "evidence": evidence_fields(),
        "slice": slice_id,
        "binary": str(binary),
        "axctl_source": axctl_source,
        "builtin_ui_only": pack_stashed,
        "steps": steps,
        "prototype": proto,
        "anchors": checks,
        "parity": parity,
        "verdict": "PASS" if all_pass else "FAIL",
    }
    (evidence / "report.json").write_text(json.dumps(report, ensure_ascii=False, indent=2), encoding="utf-8")
    gate = {
        "evidence": evidence_fields(),
        "scenario": f"V2-{slice_id}-gui-parity",
        "verdict": "PASS" if all_pass else "FAIL",
        "steps": {s["action"] + ":" + s.get("target", ""): s["verdict"] for s in steps},
        "prototype_diff": str((evidence / "prototype-diff.md").relative_to(ROOT)),
    }
    (evidence / "gate.json").write_text(json.dumps(gate, ensure_ascii=False, indent=2), encoding="utf-8")
    print(json.dumps({"verdict": report["verdict"], "steps": len(steps), "prototype": proto["status"]}, ensure_ascii=False))
    return 0 if all_pass else 1


if __name__ == "__main__":
    sys.exit(main())
