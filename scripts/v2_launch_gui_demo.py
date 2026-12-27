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

# Prototype FLOWS keyword sentences used by slice 03.2.
FLOW_INPUTS = [
    ("A", "对账页要支持差异导出", "需求驱动", "WF-001", 9, "高"),
    ("B", "补齐回归用例基线", "用例驱动", "WF-002", 6, "高"),
    ("C", "线上接口超时故障修复", "问题驱动", "WF-003", 4, "高"),
    ("D", "权限整改与合规审计", "合规与治理", "WF-002", 4, "高"),
]

ANCHOR_TOKENS = {
    "#plainInput": "一句话输入",
    "#genDraft": "生成开工方案",
    "#launchChecks": "四检（开工页同源，随本机状态变）：",
    "#draftTitle": "标题（可以改；没有一个必填项）",
    "#draftAcc": "验收（每条一行，goal 要求 ≥2 条）",
    "#nodeList": "节点 × 人 × 工具",
    "#draftReadyBadge": "未全绿",
    "#checks": "目标可执行",
    "#wizFlow-A": "需求驱动",
    "#wizFlow-B": "用例驱动",
    "#wizFlow-C": "问题驱动",
    "#wizFlow-D": "合规与治理",
    "#nodeRow-N1..N9": "节点 × 人 × 工具 9 个节点 = 8 Agent + 1 人工审批",
    "#wizFlow-A/B/C/D": "切换流程（可改建议，非结论）",
}


def stamp() -> str:
    return datetime.now(timezone.utc).isoformat()


def evidence_fields() -> dict[str, str]:
    return {"ts": stamp(), "version": VERSION, "producer": "scripts/v2_launch_gui_demo.py"}


def run(runner: harness.Runner, cmd: list[str], cwd: Path | None = None):
    return runner.run(cmd, cwd=str(cwd) if cwd else None)


@contextmanager
def builtin_ui_only():
    """Temporarily stash the active remote runtime pack pointer so the real
    release binary serves the built-in UI compiled from local src/.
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


class GuiSession:
    def __init__(self, runner: harness.Runner, axctl: str, keyctl: Path, pid: int, evidence: Path):
        self.runner = runner
        self.axctl = axctl
        self.keyctl = keyctl
        self.pid = pid
        self.evidence = evidence
        self.steps: list[dict] = []
        self.dump = ""
        self.flow_dumps: dict[str, str] = {}
        self.switch_dump = ""

    def refresh(self) -> str:
        self.dump = run(self.runner, [self.axctl, "dump", str(self.pid), "80"]).stdout
        return self.dump

    def press(self, target: str, expects: list[str]) -> None:
        result = None
        for _ in range(30):
            found = run(self.runner, [self.axctl, "find", str(self.pid), target]).stdout
            if any(
                ("AXButton" in line or "AXMenuItem" in line) and f"T=[{target}]" in line
                for line in found.splitlines()
            ):
                result = run(self.runner, [self.axctl, "press", str(self.pid), target])
                if result.returncode == 0:
                    break
            time.sleep(0.5)
        if result is None:
            result = run(self.runner, [self.axctl, "press", str(self.pid), target])
        missing = expects
        for _ in range(20):
            self.refresh()
            missing = [token for token in expects if token not in self.dump]
            if not missing:
                break
            time.sleep(0.5)
        self.steps.append({
            "action": "press", "target": target, "exit": result.returncode,
            "expect_contains": expects, "missing": missing,
            "verdict": "PASS" if result.returncode == 0 and not missing else "FAIL",
        })

    def type_into(self, target: str, value: str) -> None:
        """Focus a controlled React input via AX and type real CGEvent
        keystrokes so React's onChange actually fires."""
        run(self.runner, [str(self.keyctl), "activate", str(self.pid)])
        focused = False
        for _ in range(20):
            found = run(self.runner, [self.axctl, "find", str(self.pid), target]).stdout
            if target in found:
                r = run(self.runner, [self.axctl, "press", str(self.pid), target])
                if r.returncode == 0:
                    focused = True
                    break
            time.sleep(0.5)
        run(self.runner, [str(self.keyctl), "clear"])
        typed = run(self.runner, [str(self.keyctl), "type", value])
        time.sleep(0.5)
        self.refresh()
        self.steps.append({
            "action": "type_into", "target": target, "value": value,
            "exit": typed.returncode, "focused": focused,
            "readback": value in self.dump,
            "verdict": "PASS" if focused and typed.returncode == 0 and value in self.dump else "FAIL",
        })

    def dump_read(self, expects: list[str], label: str) -> None:
        self.refresh()
        missing = [token for token in expects if token not in self.dump]
        self.steps.append({
            "action": "dump_read", "target": label,
            "expect_contains": expects, "missing": missing,
            "verdict": "PASS" if not missing else "FAIL",
        })

    def screenshot(self, name: str) -> None:
        dest = self.evidence / "screenshots" / name
        result = run(self.runner, ["screencapture", "-x", str(dest)])
        self.steps.append({
            "action": "screenshot", "target": name, "exit": result.returncode,
            "bytes": dest.stat().st_size if dest.exists() else 0,
            "verdict": "PASS" if result.returncode == 0 and dest.exists() and dest.stat().st_size > 0 else "FAIL",
        })


def run_gui_scenario(session: GuiSession, slice_id: str) -> None:
    session.press("需求工作台", ["一句话开工", "生成开工方案"])
    if slice_id == "03.2":
        for key, text, name, wf, count, conf in FLOW_INPUTS:
            session.type_into("一句话输入", text)
            session.press("生成开工方案", [
                f"已生成草案：{name} · 置信 {conf}",
                f"{name} · {count} 个节点",
            ])
            session.dump_read(
                ["目标可执行", "路线可跑", "人齐", "环境就绪", "开工 ⌘↵",
                 "置信 " + conf, wf, "人工审批"],
                f"flow-{key}-nodes",
            )
            session.flow_dumps[key] = session.dump
            (session.evidence / "logs" / f"axdump-03.2-flow-{key}.txt").write_text(
                session.dump, encoding="utf-8"
            )
            session.screenshot(f"v2-03.2-flow-{key}.png")
        # Flow switch: prototype ACTIONS.wizFlow keeps keyword confidence.
        session.type_into("一句话输入", FLOW_INPUTS[0][1])
        session.press("生成开工方案", ["已生成草案：需求驱动 · 置信 高"])
        session.press("用例驱动", ["已切流程：用例驱动", "用例驱动 · 6 个节点"])
        session.switch_dump = session.dump
        session.screenshot("v2-03.2-flow-switch.png")
        return
    # Default: 03.1 contract/migration/dispatch path.
    session.type_into("一句话输入", INPUT)
    session.press("生成开工方案", ["草案与四检", "四检（开工页同源，随本机状态变）："])
    session.dump_read(
        ["标题（可以改；没有一个必填项）", "验收（每条一行，goal 要求 ≥2 条）",
         "目标可执行", "路线可跑", "人齐", "环境就绪", "开工 ⌘↵"],
        "draft-and-four-gates",
    )
    session.screenshot(f"v2-{slice_id}-draft.png")


def prototype_probe_js(slice_id: str) -> str:
    common = """  const $=s=>document.querySelector(s);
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
    const gen=(text,flowKey)=>{
      $('#nav-launch').click();
      const input=$('#plainInput');
      input.value=text; fire(input,'input'); fire(input,'change');
      $('#genDraft').click();
      const toasts=Array.from(document.querySelectorAll('#toastRoot .toast'));
      const lastToast=toasts.length?toasts[toasts.length-1].innerText.replace(/\\s+/g,' ').trim():null;
      const d=window.__v6.state().draft;
      const flowName=lastToast&&lastToast.indexOf('已生成草案：')>=0
        ? lastToast.split('已生成草案：')[1].split(' · ')[0] : null;
      return {
        input:text,
        flowKey:d.flowKey, flowName:flowName,
        conf:d.conf, nodes:d.nodes.length,
        agents:d.nodes.filter(n=>n.type==='agent').length,
        approvals:d.nodes.filter(n=>n.type==='approval').length,
        acc:d.acc.slice(),
        toast:lastToast,
        draftReadyBadge:$('#draftReadyBadge')?$('#draftReadyBadge').innerText:null,
        checks:Array.from(document.querySelectorAll('#checks .check')).map(x=>x.innerText.replace(/\\s+/g,' ')),
        launchBtn:$('#launchBtn')?{disabled:$('#launchBtn').hasAttribute('disabled'),text:$('#launchBtn').innerText}:null,
        launchChecks:$('#launchChecks')?$('#launchChecks').innerText.replace(/\\s+/g,' '):null,
        nodeList:$('#nodeList')?true:false,
      };
    };
"""
    if slice_id == "03.2":
        gen_calls = "\n".join(
            f"    R.flow{key}=gen({json.dumps(text, ensure_ascii=False)});"
            for key, text, *_ in FLOW_INPUTS
        )
        return (
            "(() => {\n" + common + gen_calls + "\n"
            "    gen('对账页要支持差异导出');\n"
            "    $('#nav-wizard').click();\n"
            "    $('#wizFlow-B').click();\n"
            "    const sw=window.__v6.state().draft;\n"
            "    const ts=Array.from(document.querySelectorAll('#toastRoot .toast'));\n"
            "    R.switch={flowKey:sw.flowKey,conf:sw.conf,nodes:sw.nodes.length,"
            "toast:ts.length?ts[ts.length-1].innerText.replace(/\\s+/g,' ').trim():null};\n"
            "  }catch(e){ R.error=e.message; }\n"
            "  return JSON.stringify(R);\n})()"
        )
    return (
        "(() => {\n" + common
        + f"    R.draft=gen({json.dumps(INPUT, ensure_ascii=False)});\n"
        + "  }catch(e){ R.error=e.message; }\n"
        + "  return JSON.stringify(R);\n})()"
    )


def prototype_check(runner: harness.Runner, slice_id: str, evidence: Path) -> dict:
    if not SHOT.is_file():
        return {"status": "SKIP", "reason": f"shot.py unavailable: {SHOT}"}
    probe = evidence / "logs" / f"prototype-{slice_id}.js"
    probe.write_text(prototype_probe_js(slice_id), encoding="utf-8")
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


def compute_parity(
    slice_id: str,
    dom: dict,
    dump: str,
    steps: list[dict],
    flow_dumps: dict[str, str],
    switch_dump: str,
) -> tuple[list[dict], dict]:
    if slice_id == "03.2":
        dump = "\n".join([dump] + list(flow_dumps.values()) + [switch_dump])
    step_by_target = {(s["action"], s.get("target")): s for s in steps}
    checks = []
    for anchor in BASELINE_ANCHORS[slice_id]:
        token = ANCHOR_TOKENS.get(anchor, "")
        ok = False
        if ("type_into", token) in step_by_target:
            ok = step_by_target[("type_into", token)]["verdict"] == "PASS"
        elif ("press", token) in step_by_target:
            ok = step_by_target[("press", token)]["verdict"] == "PASS"
        elif token and token in dump:
            ok = True
        checks.append({"anchor": anchor, "status": "PASS" if ok else "DIFF", "readback": token})

    launch = dom.get("launch", {})
    draft = dom.get("draft") or dom.get("flowA") or {}
    parity: dict = {
        "launch_stripe": {
            "prototype": launch.get("stripe"),
            "real_client": "生成方案不占执行器，也不建 Run" in dump,
        },
        "launch_checks_label": {
            "prototype": "四检（开工页同源，随本机状态变）：" in (launch.get("launchChecks") or ""),
            "real_client": "四检（开工页同源，随本机状态变）：" in dump,
        },
        "launch_btn": {
            "prototype": draft.get("launchBtn"),
            "real_client_text": "开工 ⌘↵" if "开工 ⌘↵" in dump else None,
        },
        "check_names": {
            "prototype": [c.split(" ")[1] for c in draft.get("checks", []) if len(c.split(" ")) > 1],
            "real_client": [k for k in ("目标可执行", "路线可跑", "人齐", "环境就绪") if k in dump],
        },
        "draft_title": {
            "prototype": draft.get("draftTitle"),
            "real_client": "对账页要支持差异导出" in dump,
        },
        "draft_acceptance": {
            "prototype": draft.get("draftAcc"),
            "real_client": all(
                x in dump for x in ("对账差异清单可导出", "5 万行以内 3 秒出结果", "有回归用例并通过")
            ),
        },
        "dynamic_check_details": {
            "status": "DEFERRED",
            "prototype": draft.get("checks"),
            "note": "本机 CLI/岗位与原型模拟机不同；由 REQ-V2-03.2~05.4 逐条对齐",
        },
    }
    if slice_id == "03.2":
        flows = []
        for key, text, name, wf, count, conf in FLOW_INPUTS:
            proto = dom.get(f"flow{key}", {})
            step_name = f"dump_read:flow-{key}-nodes"
            step = next((s for s in steps if s["action"] + ":" + s.get("target", "") == step_name), None)
            flow_dump = flow_dumps.get(key, "")
            expected_tokens = [f"已生成草案：{name} · 置信 {conf}", f"{name} · {count} 个节点", wf]
            flows.append({
                "key": key,
                "prototype": {
                    "flowKey": proto.get("flowKey"), "flowName": proto.get("flowName"),
                    "conf": proto.get("conf"), "nodes": proto.get("nodes"),
                    "agents": proto.get("agents"), "approvals": proto.get("approvals"),
                    "toast": proto.get("toast"),
                },
                "real_client": {token: token in flow_dump for token in expected_tokens},
                "step": step["verdict"] if step else "MISSING",
                "match": (
                    proto.get("flowKey") == key
                    and proto.get("conf") == conf
                    and proto.get("nodes") == count
                    and proto.get("flowName") == name
                    and (step is not None and step["verdict"] == "PASS")
                    and all(token in flow_dump for token in expected_tokens)
                ),
            })
        sw = dom.get("switch", {})
        parity["flows"] = {"items": flows, "match": all(f["match"] for f in flows)}
        parity["flow_switch"] = {
            "prototype": {"flowKey": sw.get("flowKey"), "conf": sw.get("conf"), "toast": sw.get("toast")},
            "real_client": "已切流程：用例驱动" in switch_dump,
            "match": (
                sw.get("flowKey") == "B"
                and sw.get("toast") == "已切流程：用例驱动"
                and "已切流程：用例驱动" in switch_dump
                and "用例驱动 · 6 个节点" in switch_dump
            ),
        }
    parity["launch_stripe"]["match"] = (
        parity["launch_stripe"]["prototype"] == parity["launch_stripe"]["real_client"]
    )
    parity["launch_checks_label"]["match"] = (
        parity["launch_checks_label"]["prototype"] == parity["launch_checks_label"]["real_client"]
    )
    parity["launch_btn"]["match"] = (
        parity["launch_btn"]["prototype"] is not None
        and parity["launch_btn"]["real_client_text"] == parity["launch_btn"]["prototype"]["text"]
    )
    parity["check_names"]["match"] = (
        parity["check_names"]["prototype"] == parity["check_names"]["real_client"]
    )
    parity["draft_title"]["match"] = parity["draft_title"]["real_client"]
    parity["draft_acceptance"]["match"] = parity["draft_acceptance"]["real_client"]
    return checks, parity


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
    global BASELINE_ANCHORS
    BASELINE_ANCHORS = {slice_id: baseline["anchors"]}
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

    pack_stashed = False
    with builtin_ui_only() as pack_stashed:
        process = runner.popen(
            [str(binary)],
            cwd=str(ROOT),
            stdout_path=str(evidence / "logs" / "client-stdout.log"),
            stderr_path=str(evidence / "logs" / "client-stderr.log"),
        )
        try:
            session = GuiSession(runner, axctl, keyctl, process.pid, evidence)
            for _ in range(60):
                if "AXWindow" in session.refresh():
                    break
                time.sleep(0.5)
            if "AXWindow" not in session.dump:
                raise RuntimeError("real client AXWindow never appeared")
            run_gui_scenario(session, slice_id)
            (evidence / "logs" / f"axdump-{slice_id}.txt").write_text(session.dump, encoding="utf-8")
        finally:
            harness.cleanup_process(runner, process, binary)

    proto = prototype_check(runner, slice_id, evidence)
    checks, parity = compute_parity(
        slice_id, proto.get("dom", {}), session.dump, session.steps,
        session.flow_dumps, session.switch_dump,
    )
    parity_keys = (
        "launch_stripe", "launch_checks_label", "launch_btn",
        "check_names", "draft_title", "draft_acceptance",
    )
    if slice_id == "03.2":
        parity_keys += ("flows", "flow_switch")
    all_pass = (
        all(step["verdict"] == "PASS" for step in session.steps)
        and all(c["status"] == "PASS" for c in checks)
        and proto["status"] == "PASS"
        and all(parity[k]["match"] for k in parity_keys)
    )
    diff_lines = [
        f"# Prototype interaction parity · REQ-V2-{slice_id}",
        "",
        f"- ts: {stamp()}",
        f"- baseline task: {slice_id}",
        f"- prototype status: {proto['status']}",
        f"- built-in UI forced (stale pack stashed): {pack_stashed}",
        f"- real client steps: {len(session.steps)} / PASS {sum(s['verdict'] == 'PASS' for s in session.steps)}",
        "",
        "| Anchor | Status | AX readback |",
        "|---|---|---|",
    ]
    diff_lines += [f"| `{c['anchor']}` | {c['status']} | `{c['readback']}` |" for c in checks]
    diff_lines += ["", "## Parity detail", "", "```json",
                   json.dumps(parity, ensure_ascii=False, indent=2), "```"]
    diff_lines += ["", "## Prototype DOM", "", "```json",
                   json.dumps(proto.get("dom", {}), ensure_ascii=False, indent=2), "```"]
    (evidence / "prototype-diff.md").write_text("\n".join(diff_lines) + "\n", encoding="utf-8")

    report = {
        "evidence": evidence_fields(),
        "slice": slice_id,
        "binary": str(binary),
        "axctl_source": axctl_source,
        "builtin_ui_only": pack_stashed,
        "steps": session.steps,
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
        "steps": {s["action"] + ":" + s.get("target", ""): s["verdict"] for s in session.steps},
        "prototype_diff": str((evidence / "prototype-diff.md").relative_to(ROOT)),
    }
    (evidence / "gate.json").write_text(json.dumps(gate, ensure_ascii=False, indent=2), encoding="utf-8")
    print(json.dumps({"verdict": report["verdict"], "steps": len(session.steps), "prototype": proto["status"]}, ensure_ascii=False))
    return 0 if all_pass else 1


if __name__ == "__main__":
    sys.exit(main())
