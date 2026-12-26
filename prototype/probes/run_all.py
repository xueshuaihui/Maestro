#!/usr/bin/env python3
"""跑 prototype/probes/*.js 全部探针，汇总 PASS/FAIL。

用法：
    python3 prototype/probes/run_all.py                 # 跑全部
    python3 prototype/probes/run_all.py a g             # 只跑 a、g

依赖豆包 html skill 的自检器 shot.py（Playwright CLI）。路径按顺序取：
    1. --shot 参数
    2. 环境变量 DOUBAO_SHOT
    3. 默认 skill 路径（见 DEFAULT_SHOT）

退出码：0 全绿；1 有失败或读不出结果。
"""
import json
import os
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
PROTO = HERE.parent
HTML = PROTO / "maestro_v6_demo.html"
DEFAULT_SHOT = Path(
    "/Users/xuesh/Library/Application Support/Doubao/Default/.doubao/agent_mode/"
    "workspace/.skills/html/scripts/shot.py"
)
SCENES = ["a", "b", "c", "d", "e", "f", "g"]


def resolve_shot(argv):
    if "--shot" in argv:
        return Path(argv[argv.index("--shot") + 1])
    if os.environ.get("DOUBAO_SHOT"):
        return Path(os.environ["DOUBAO_SHOT"])
    return DEFAULT_SHOT


def run_one(shot, name):
    proc = subprocess.run(
        [sys.executable, str(shot), HTML.name, "--eval-file", str(HERE / f"{name}.js"), "--json", "json"],
        cwd=str(PROTO),
        capture_output=True,
        text=True,
    )
    if proc.returncode != 0 and not proc.stdout.strip():
        return None, f"shot.py 失败（exit {proc.returncode}）: {proc.stderr.strip()[:300]}"
    try:
        payload = json.loads(proc.stdout)
        raw = payload["views"]["desktop"]["eval"]["result"]
        if isinstance(raw, str):
            raw = json.loads(raw)
        console = payload["views"]["desktop"].get("consoleErrors") or []
        return {"results": raw, "console": console}, None
    except Exception as exc:  # noqa: BLE001
        return None, f"结果解析失败: {exc}"


def main(argv):
    shot = resolve_shot(argv)
    if not shot.is_file():
        print(f"FAIL: 找不到 shot.py（{shot}）；用 --shot 或 DOUBAO_SHOT 指定")
        return 1
    want = [a for a in argv[1:] if a in SCENES] or SCENES
    total = passed = 0
    failed = []
    console_total = 0
    for name in want:
        got, err = run_one(shot, name)
        if err:
            print(f"[{name}] FAIL {err}")
            failed.append(f"{name}: {err}")
            continue
        rows = got["results"]
        bad = [r for r in rows if not r.get("ok")]
        total += len(rows)
        passed += len(rows) - len(bad)
        console_total += len(got["console"])
        print(f"[{name}] {len(rows) - len(bad)}/{len(rows)} PASS · console {len(got['console'])}")
        for r in bad:
            print(f"   FAIL {r['tag']} :: {json.dumps(r.get('detail'), ensure_ascii=False)[:240]}")
            failed.append(f"{name}:{r['tag']}")
    print(f"\n合计 {passed}/{total} PASS · console 错误 {console_total} · 场景 {len(want)}")
    if failed or console_total:
        print("FAIL 项：" + "; ".join(failed) if failed else "FAIL：有 console 错误")
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
