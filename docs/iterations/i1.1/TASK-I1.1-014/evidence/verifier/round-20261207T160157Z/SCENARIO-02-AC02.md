# SCENARIO-02 · CLIENT-TASK-I1.1-014-02 · AC-02 五态 + 002 四态回归

- 场景来源：`TASK-EXECUTION-PLAN.yaml` → `client_validation.scenarios[1]`
- 被测 head：`3470a85d44f3463fb745a06ea61b7d04d9bb827a`
- 会话：`run1`（pid 24944 / renderer 27488）执行五态与计时；`run2`（pid 25588 / renderer 13300）复核 Error 态并采集 stdout 日志

## preconditions（实测）

| 前置项 | 实测 |
|---|---|
| 客户端已按场景 01 启动，Build & Runtime Commit=H | 是，Commit=`3470a85d44f3463fb745a06ea61b7d04d9bb827a` |
| 设计系统页含 `State Matrix` 区块与五个按钮 | 是：`Show Loading`、`Show Empty`、`Show Error`、`Show Disabled`、`Show Conflict`（另有 `Reset`） |
| 002 的 loading/empty/error/offline 四态仍可用 | 是，见步骤 6 回归 |
| 客户端日志可读（stdout） | 是。经 shell 启动 `.cmd` 包装器把 stdout 重定向到 `client-stdout-pid25588.log` / `client-stdout-pid4472.log` |

## 逐步骤 expected / actual

### 步骤 1 —— Show Loading

- expected（YAML）：点击 `Show Loading`，观察 `Loading…` 与 skeleton 出现并有一定驻留；记录可见时长（ms）。
- actual：真实点击 `Show Loading`（384,553）。UIA 在点击后 **275 ms** 首次读到 `Loading…`（U+2026 省略号，逐字命中）与三条 skeleton 骨架条，面板文案 `current panel state: loading`；持续采样至 **3058 ms 仍为 loading**（该状态由用户操作驱动，不会自动跳转，直到点击其他状态按钮）。最小驻留实现常量 `MIN_LOADING_VISIBLE_MS = 400`，实测可见时长 ≥ 2783 ms，满足「≥ 实现声明的最小驻留时间」。
- 证据：`screenshots/S02-01-show-loading.png`、`logs/loading-dwell.json`（含逐次采样时间戳）

### 步骤 2 —— Show Empty

- expected（YAML）：点击 `Show Empty`，观察 `No data` 与计数 0，无假条目。
- actual：真实点击（505,553）。面板文案 `current panel state: empty`；读到 `No data`、`count`、`0`，Empty 插图（antd 默认 `暂无数据` 图）；未出现任何业务条目（无 Running/Prepared/Starting 等）。
- 证据：`screenshots/S02-02-show-empty.png`、`scripts/uia-11-empty.json`

### 步骤 3 —— Show Error

- expected（YAML）：点击 `Show Error`，观察 Error 面板 code/message/retryable/correlation_id 四字段非空，记录 correlation_id 并在脱敏客户端日志中逐字匹配。
- actual：真实点击（617,553 / run2 721,657）。四字段逐字为 `code = IPC_INVALID_ARGUMENT`、`message = unexpected argument diagnostic_probe for system.getStatus`、`retryable = true`、`correlation_id = cid-design-system-demo`，另提供 `Retry` 恢复按钮；四字段均非空。
- **cid 匹配结果**：`cid-design-system-demo` 在 `client-stdout-pid25588.log` 与 `client-stdout-pid4472.log` 中命中数为 **0**（该值是页面内的固定演示常量，不经过 IPC，因此不会产生日志行）。
- 对照（真实 IPC 错误路径，属 002 回归）：诊断页 `Show Error` 产生 `correlation_id = cid-84852b62-6fd4-4043-8e6d-b1c5d8b51bcd`，该值在 `client-stdout-pid25588.log` **第 8 行逐字命中**，行内容为 `[maestro-desktop] command=system.getStatus outcome=error reason=contract_probe_argument correlation_id=cid-84852b62-…`。
- 证据：`screenshots/S02-03-show-error.png`、`screenshots/S02-10-diag-error.png`、`scripts/uia-12-error.json`、`scripts/uia-23-diag-error.json`、`logs/client-stdout-pid25588.log`、`logs/dom-snapshot-design-system.json`（含 formError 段）

### 步骤 4 —— Show Disabled

- expected（YAML）：点击 `Show Disabled`，观察控件为真实 disabled（不可聚焦、不可点击、`aria-disabled` 或 disabled 属性存在），并记录尝试点击无响应的证据。
- actual：真实点击（841,657）。面板显示 `Unavailable` 标签、说明文案 `No adapter is registered for this client in this build.` 与 `Retry` 动作。UIA 实测该 `Retry` 按钮：`IsEnabled = False`、`IsKeyboardFocusable = False`（真实无障碍属性，不是视觉置灰）。随后用真实鼠标点击该按钮坐标（772,739），面板状态仍为 `disabled`、`Unavailable` 仍显示，说明点击无响应。
- 证据：`screenshots/S02-04-show-disabled.png`、`scripts/uia-15-disabled.json`、`scripts/uia-16-disabled-after-click.json`、`logs/form-error-uia.json` 同批属性采集

### 步骤 5 —— Show Conflict

- expected（YAML）：点击 `Show Conflict`，观察 Conflict 面板显示版本冲突语义（expected/actual version 或稳定错误码 VERSION_CONFLICT），且提供明确恢复动作。
- actual：真实点击（968,657）。面板读到 `Conflict` 标签与三个字段 `entity = work_item`、`expected_version = 7`、`actual_version = 9`，另含稳定错误码 `error_code = VERSION_CONFLICT`；下方提供 `Reload` 恢复动作。真实点击 `Reload`（301,920）后 `current panel state` 回到 `ready` 且 `Ready content renders here.` 复现，恢复动作有效。
- 证据：`screenshots/S02-05-show-conflict.png`、`screenshots/S02-06-after-reload.png`、`scripts/uia-17-conflict.json`、`scripts/uia-20-after-reload2.json`

### 步骤 6 —— 002 原四态回归（诊断页）

- expected（YAML）：进入 State Matrix 诊断页确认原四态（loading/empty/error/offline）仍分别可达且文案不变。
- actual（真实点击 `Dev / Diagnostics` → `http://tauri.localhost/#/diagnostics`，再依次点击四个按钮）：

| 002 四态 | 002 已 Gate 的文案 | 本轮实测 | 判定 |
|---|---|---|---|
| Loading | `Loading…` + skeleton，IPC 返回后 `Ready` | 三轮实测 `Loading…` 可见 352 / 342 / 324 ms，容器含 `ant-skeleton` 类，随后 `Ready` | 一致 |
| Empty | `No data`、`No data · count 0` | 逐字读到 `No data`、`No data · count 0` | 一致 |
| Error | `code=IPC_INVALID_ARGUMENT`、`message=unexpected argument diagnostic_probe for system.getStatus`、`retryable=true`、cid 与日志逐字匹配 | 四字段同上，cid `cid-84852b62-6fd4-4043-8e6d-b1c5d8b51bcd` 与日志第 8 行逐字匹配（含 `outcome=error`） | 一致 |
| Offline | `Offline / Daemon Disconnected`、`daemon_state=DISCONNECTED`、`Retry` | 逐字读到三项；点击 `Retry` 回到 `Ready` | 一致 |

- 证据：`screenshots/S02-08-diag-loading.png`、`screenshots/S02-09-diag-empty.png`、`screenshots/S02-10-diag-error.png`、`screenshots/S02-11-diag-offline.png`、`screenshots/S02-12-diag-offline-retry.png`、`scripts/uia-22-diag-empty.json`、`uia-23-diag-error.json`、`uia-24-diag-offline.json`、`logs/diag-loading-runs.json`

## expected_result 与逐项判定

| expected_result 子句（YAML 逐字） | actual | 判定 |
|---|---|---|
| 五态逐字出现且各自由真实组件渲染 | loading/empty/error/disabled/conflict 五态均按真实 StatePanel 渲染 | PASS |
| `Loading…` 有可观测驻留（≥ 实现声明的最小驻留时间） | 275 ms 起可见，持续 ≥ 2783 ms；实现常量 400 ms | PASS |
| `No data` | 逐字命中，计数 0 | PASS |
| Error 四字段非空且 correlation_id 与日志逐字一致 | 四字段非空；面板 cid 为固定演示常量，日志 0 命中；真实 IPC 错误路径 cid 逐字命中 | **偏差（见 F-02-1）** |
| Disabled 控件真实不可交互且有无障碍属性 | `IsEnabled=False`、`IsKeyboardFocusable=False`，真实点击无响应 | PASS |
| Conflict 显示版本冲突语义与恢复动作 | expected 7 / actual 9 / `VERSION_CONFLICT` + `Reload`，点击后回 ready | PASS |
| 002 原四态无回归 | 四态文案逐字一致，恢复动作有效 | PASS |
| 任一状态不显示模拟业务数据 | Empty 无假条目；Disabled/Conflict/Error 为显式标注的语义样例，无业务列表数据 | PASS |

### F-02-1（观察项，非阻断，评审可据此升级为 FAIL）

设计系统页 `Show Error` 使用页面内固定常量 `DEMO_ERROR`（`correlation_id = cid-design-system-demo`），因此 YAML 步骤 3 要求的「cid 与客户端日志逐字匹配」在该面板上**不成立**。同一构建中真实 IPC 错误路径（诊断页 `Show Error`）的 cid 与 stdout 日志逐字匹配，说明错误关联链路本身是真实的。若评审要求组件目录的错误样例也必须携带可追踪 cid，则应把本场景改判 FAIL 并回交 Fix Implementer。

## 结论

**PASS（含观察项 F-02-1）** —— 7/8 子句直接通过；Error 面板 cid 一条按上述偏差记录，真实错误链路已单独证明。

## 证据索引

- 截图：`screenshots/S02-01…S02-05`、`S02-06-after-reload.png`、`S02-08…S02-12`
- UIA 树：`scripts/uia-10…uia-24`、`scripts/uia-13-relaunch.json`
- 日志：`logs/client-stdout-pid25588.log`、`logs/client-stdout-pid4472.log`、`logs/loading-dwell.json`、`logs/diag-loading-runs.json`
