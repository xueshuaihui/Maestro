# I0-T01 真机客户端验证记录（Client Verifier `CV-I0T01-01`）

## 1. 结论

- **状态：PASS**（限于冻结场景 `CLIENT-SMOKE-01` 的 Tier B `real_client_operation` 真机回归；不代表未覆盖的核心交互路径通过）
- 绑定看板：`I0-T01`「真实桌面客户端启动回归演示」（`todo_id: rUCBvB`）
- 被测 HEAD SHA：`fe57c26bc36425558eb29783ad268edbfaa82316`（短 `fe57c26b`，仓库 `/Users/xuesh/www/Maestro`，`main`，工作区干净）
- 输入指纹（`scripts/gate_record.py`）：`a5d6623a86f90dcc4bc357bbf50dbd6e82bea9dae733458c3a4ab073901c68bc`
- harness 退出码：`0`；`gate_validation: []`；`scripts/gate_record.py --check` 校验 `PASS`（exit 0）
- 等待主 agent 另派独立 Reviewer 复核；本实例未修改业务代码、契约、迁移、守卫、CI、规则文件、git 提交、线上飞书文档或看板状态。

## 2. 使用场景与执行口径

- 唯一冻结场景：`tests/scenarios/CLIENT-SMOKE-01.json`（`scenario_id: CLIENT-SMOKE-01`，`task_id: TASK-SMOKE`，`mode: diagnostics_path`），未改动任何冻结场景/守卫/CI。
- 场景说明：打开真实客户端的 `Dev / Diagnostics` 面板，读回 Commit / Data Source / Mock Mode 并截图；证明被测二进制为当前 commit 产物、数据源为真实 Tauri IPC、Mock 关闭。
- 真机链路：`pnpm install --offline --frozen-lockfile` → `pnpm build` → `cargo build --release`（`CARGO_TARGET_DIR=/Users/xuesh/.maestro/cargo-target`）→ `codesign --force --deep --sign -` → 拉起真实 `maestro-desktop` → 现场 `swiftc` 编译内嵌 `axctl`（AXUIElement 驱动）读屏/`AXPress` → `screencapture -x` → 进程回收与残留检查 → `gate.json`。
- `scripts/keyctl.swift` 已阅读；本冻结场景仅含 `dump_read` / `screenshot` / `press` 三种 `ALLOWED_ACTIONS`，无键盘注入步骤，故未调用 `keyctl.swift`（不得据此推断键盘路径已测）。

## 3. 执行命令

```bash
cd /Users/xuesh/www/Maestro
python3 scripts/client_harness.py --dry-run --scenario tests/scenarios/CLIENT-SMOKE-01.json --head fe57c26b
python3 scripts/client_harness.py --scenario tests/scenarios/CLIENT-SMOKE-01.json \
  --head fe57c26b --evidence-dir /Users/xuesh/www/Maestro/evidence/I0-T01 --json
python3 scripts/gate_record.py --check --out evidence/I0-T01/gate.json --head fe57c26b \
  --required-method real_client_operation
```

## 4. 逐场景 / 逐步实测结果

| 步骤 | 动作 | 目标 | 实测读数 | 判定 |
|---|---|---|---|---|
| 启动与身份 | `build` + `codesign` + launch | `maestro-desktop` | 4 步构建 exit 0；`strings` 二进制内嵌 `fe57c26b`；`AXWindow T=[Maestro Desktop Client]` 出现；`axctl front` 与 `Dev / Diagnostics` 按钮 `AXPress result=0`；运行态读回 `problems=[]` | PASS |
| 1 | `dump_read` | `Dev / Diagnostics` | exit 0，`missing=[]`；`expect_contains` 全部命中（Commit、Data Source、TAURI_IPC_REAL、Mock Mode、DISABLED）；`strings`/读屏关键字段 `commit=fe57c26bc36425558eb29783ad268edbfaa82316`、`data_source=TAURI_IPC_REAL`、`mock_mode=DISABLED`、`contract_version=1.12.0`、`daemon_state=RUNNING`、`db_state=READY` | PASS |
| 2 | `screenshot` | `screenshots/diagnostics.png` | exit 0，6,637,902 bytes，PNG 3584×2240（仅作为真机截图证据存在性，不作视觉审阅判定） | PASS |
| 3 | `press` | `Dev / Diagnostics` | exit 0，`PRESS[Dev / Diagnostics] result=0`（出现两次匹配按钮均成功） | PASS |
| 清理 | terminate + pgrep | `maestro-desktop` | `exit_code=-15`（SIGTERM 正常退出），`residual=false`；客户端 pid `30993`，daemon pid `31061` | PASS |

时序：build 111.77s、launch 6.93s、steps 2.32s、total 126.50s。构建触发原因（预期）：缓存 stamp 的 commit 为 `a9c7f0b51245efaba97b6a4fc3d0ede1ea114ca3`，与被测 `fe57c26b` 不符，`--build auto` 因此执行增量重建；重建后 stamp 已更新为 `fe57c26b`。前端构建存在 antd `use client` 忽略告警，desktop 构建存在 4 条 `dead_code` 告警，均非阻塞且 exit 0。客户端 stderr 仅 `[maestro-update] serving rt-e2e-2 1.4.5`。

## 5. `gate.json` 路径与关键字段

路径：`/Users/xuesh/www/Maestro/evidence/I0-T01/gate.json`

```json
{
  "task_id": "TASK-SMOKE",
  "pr_head_sha": "fe57c26b",
  "fingerprint": "a5d6623a86f90dcc4bc357bbf50dbd6e82bea9dae733458c3a4ab073901c68bc",
  "gates": [{
    "method": "real_client_operation",
    "verdict": "PASS",
    "scenarios": ["CLIENT-SMOKE-01"],
    "screenshots": ["screenshots/diagnostics.png"]
  }]
}
```

同目录其他 harness 产物：`harness-report.json`、`screenshots/diagnostics.png`、`tools/axctl`、`tools/axctl.swift`、`logs/{frontend-install,frontend-build,desktop-build,codesign,client-stdout,client-stderr}.log`、`logs/client-pid.txt`。目录 `/evidence/` 已被仓库 `.gitignore` 忽略，`git status --short` 为空。

## 6. 失败 / 阻塞原因

无。构建、签名、拉起、AX 读屏/按键、截图、进程清理、`gate_record` 校验全部成功；`environment_error: null`。

## 7. 五态标注

| 状态 | 本项目记录 |
|---|---|
| PASS | `CLIENT-SMOKE-01` 真机启动与 Dev/Diagnostics 路径（`real_client_operation: PASS`，绑定 `fe57c26b`）；构建/签名/AX 读屏/按键/截图/清理链路 |
| FAIL | 无 |
| BLOCKED | 无 |
| NOT_TESTED | 冻结场景未覆盖的其他核心功能交互路径；`keyctl.swift` 键盘注入路径；登录态、安装器/升级、Windows 端；独立 Reviewer 复核与合并后三态回填 |
| UNSUPPORTED | 无（本场景内无不支持项） |

说明：`gate.json` 中 `task_id: TASK-SMOKE` 由冻结场景定义，非看板 `rUCBvB`；绑定关系以证据目录 `evidence/I0-T01/`、`--head fe57c26b` 及本报告为准，待 Reviewer 复核确认。

## 8. 对线上「00」三态回填建议（仅建议，不执行线上写入）

建议在主 agent 收到独立 Reviewer 复核通过后，将线上 `00 现状盘点` 中 `I0-T01`「真实桌面客户端启动回归演示」由 `NOT_TESTED` 回填为 `PASS`，并附：`HEAD fe57c26b`、`method=real_client_operation`、`scenario=CLIENT-SMOKE-01`、`gate.json` 路径与指纹 `a5d6623a…c68bc`；同时注明覆盖范围仅为 release 客户端启动 + Dev/Diagnostics 真实 IPC 读回 + 截图 + AXPress，其余核心交互路径与 `keyctl.swift` 键盘路径仍保持 `NOT_TESTED`，不得以本条 PASS 顶替。本实例未对线上文档或看板做任何写入。
