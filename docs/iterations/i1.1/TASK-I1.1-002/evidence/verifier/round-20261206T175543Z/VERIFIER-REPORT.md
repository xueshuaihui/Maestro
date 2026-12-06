# G-CLIENT 独立真实客户端验证报告

- Round: `round-20261206T175543Z`
- Task / Gate: `TASK-I1.1-002` / `G-CLIENT`（WP-003-REAL-CLIENT）
- Role: 独立 `client_operation_verifier`；本会话未参与实现、CR、QA
- Tester session: `914f3579-bf9d-4c64-baee-8603d2286a4c`
- 时间窗：2026-12-06T17:55:43Z — 2026-12-06T18:20:18Z
- 被测 commit：`04099e15eebadd9d1523d73bd9ad8b5c0d36e299`，与 PR #56 head 一致（`git rev-parse HEAD` 见 `logs/git-snapshot.txt`）

## 结论

| 场景 | 结论 | 一句话依据 |
|---|---|---|
| CLIENT-TASK-I1.1-002-01 / AC-01 | **PASS** | 真实 MSI 安装版从开始菜单冷启动 9633 ms 可交互；14/14 导航可点击且标题/高亮同步；Alt+Left/Right 同步；关闭后重开仍可交互 |
| CLIENT-TASK-I1.1-002-02 / AC-02 | **FAIL** | `Show Loading` 未观察到 `Loading…`/skeleton；`Error` 面板 `correlation_id=PROBE-PENDING` 在 Rust stdout 日志 0 匹配。Empty/Offline 与两条恢复路径 PASS |
| CLIENT-TASK-I1.1-002-03 / AC-03 | **PASS** | 进程来自安装目录；Commit/Build ID/Data Source/Mock Mode 对齐；`system.getStatus` correlation 与日志 1 匹配；运行队列 `NO_RUN_DATA` / `active_runs=0`；无 mock/原型进程 |

## 安装与构建身份对账

| 项 | 冻结/期望 | 实际 | 结论 |
|---|---|---|---|
| PR head / worktree HEAD | `04099e15eebadd9d1523d73bd9ad8b5c0d36e299` | `04099e15eebadd9d1523d73bd9ad8b5c0d36e299` | PASS |
| MSI sha256 | `f6d1695d522e6c2039734157fc37986bae5e03062e69b4140749fa6f35e273f8` | 同值 | PASS |
| MSI 字节数 | 6090752 | 6090752 | PASS |
| 构建日志 | `C:/Users/xuesh/.maestro/logs/tauri-build-04099e1-r2.log` exit 0 | 日志尾部 `exit=0` | PASS |
| 第一次安装 | `msiexec /i "<msi>" /qn` | exit 1603，Error 1925：非管理员无权 all-users 安装；见 `logs/install-exit.txt`、`logs/install.txt` | 环境限制，已改 per-user 重试 |
| 最终安装 | `msiexec /i "<msi>" /qn ALLUSERS=2 MSIINSTALLPERUSER=1` | exit 0；安装到 `C:\Users\xuesh\AppData\Local\Programs\Maestro Desktop Client\` | PASS |
| 进程路径 | 安装目录真实 exe | `maestro-desktop.exe`，PID 6068，命令行 `"C:\Users\xuesh\AppData\Local\Programs\Maestro Desktop Client\maestro-desktop.exe"`；无 prototype/dev URL | PASS |
| UI Commit | 完整 PR head | `04099e15eebadd9d1523d73bd9ad8b5c0d36e299` | PASS |
| UI Build ID | 来自 build.rs | `6b15a136-04099e1` | PASS |
| UI Version / Contract Version | `0.1.0` / `1.2.0` | `0.1.0` / `1.2.0` | PASS |
| Data Source / Mock Mode | `TAURI_IPC_REAL` / `DISABLED` | `TAURI_IPC_REAL` / `DISABLED` | PASS |

## 场景 01：冷启动可交互（PASS）

- Preconditions：Windows 11 10.0.26200 x86_64；MSI 安装成功；fresh WebView2 profile；未打开原型；未启动 dev server；screen channel 为主桌面 UIA。
- UI steps：开始菜单搜索 `Maestro Desktop Client` → 点击应用磁贴 → 等待 `Tauri Window` 与 14 项导航 → 逐项点击 14 个导航 → 回到 `需求工作台` → `Alt+Left` / `Alt+Right` → UIA 点击窗口关闭 → 再次从开始菜单打开。
- Expected/actual 逐项：

| 检查项 | Expected | Actual | 结论 |
|---|---|---|---|
| 窗口标题 | `Maestro Desktop Client` | `Maestro Desktop Client`，class `Tauri Window` | PASS |
| 冷启动到可交互 | 有记录且无卡死 | 9633 ms；从 Win 键开始到 14 项导航全部出现在 UIA 树，UIA 树无 `Loading…` 阻塞态 | PASS |
| 14 项导航 | 14 项逐字一致、可见可点击、标题/高亮同步 | 14/14 点击成功；`selected_menu_item=true`、`content_heading=true`；标签依次为启动与资源、需求工作台、执行中心、团队库、工作流库、员工档案、角色库、产物与事件、项目与仓库、研发计划、工作区与集成、缺陷与返工、运行队列、系统设置 | PASS |
| 当前路由/键盘前进后退 | 高亮与标题同步 | `需求工作台` → `Alt+Left` = `系统设置` → `Alt+Right` = `需求工作台`（`logs/uia-observations.txt`） | PASS |
| 关闭/重开 | PID 退出后重开可交互 | PID 15664 关闭后窗口消失；重开 PID 42628，10269 ms 后 `Ready` 可见且无 `Loading…` | PASS |
| 进程来源 | 安装目录 exe | 见 `logs/process-snapshot-01.txt` / `logs/process-snapshot-02.txt` | PASS |

- 时间戳：`launch_started_utc=2026-12-06T18:07:21.731Z`，`click_utc=2026-12-06T18:07:29.184Z`，可交互 `2026-12-06T18:07:31.364Z`；详见 `logs/cold-start-timing.json`。
- 截图：`screenshots/01-cold-start-ready.png.b64`、`screenshots/01-navigation-route-checked.png.b64`、`screenshots/01-reopen-ready.png.b64`。

## 场景 02：State Matrix 四态（FAIL）

- Preconditions：真实客户端已安装启动；Build & Runtime Commit=H；State Matrix 四按钮存在；无 mock fixture。
- UI steps：点击 `Dev / Diagnostics` → 依次点击 `Show Loading`、`Show Empty`、`Show Error`、`Retry`、`Show Offline`、`Retry`；每步读取 UIA 文本并保存树快照。
- Expected/actual 逐项：

| 状态/步骤 | Expected | Actual | 结论 |
|---|---|---|---|
| Show Loading | 出现 `Loading…` 与 skeleton，IPC 返回后 `Ready` | 6 次完整树轮询 + 5 次快速 `TextControl(Name="Loading…")` 轮询均未捕获 `Loading…`；skeleton 未观察到；IPC 后 `Ready` 可见。补拍 `02-loading-attempt.png` 仅记录点击动作，**不作为 Loading 文案证据** | **FAIL** |
| Show Empty | `No data`、`No data · count 0`，无样例业务条目 | UIA 逐字读到 `No data`、`No data · count 0`；未出现 Running/Prepared/Starting/Waiting Input | PASS |
| Show Error | `Error` 面板含 `code`/`message`/`retryable`/`correlation_id`，`Retry` 可用；correlation_id 与脱敏 Rust 日志一致 | 四字段均非空：`code=IPC_ERROR`、`message=contract boundary probe unexpectedly succeeded`、`retryable=true`、`correlation_id=PROBE-PENDING`；`Retry` 可见。但 `PROBE-PENDING` 在 `logs/client-stdout.log` 中 0 匹配（`logs/correlation-reconciliation.txt`） | **FAIL** |
| Error → Retry | 返回 `product_version`/`contract_version` 非空 | UIA 读到 `product_version=0.1.0`、`contract_version=1.2.0`，面板回到 `Ready` | PASS |
| Show Offline | `Offline / Daemon Disconnected`、`daemon_state=DISCONNECTED`、`Retry` | 三项逐字读到；`daemon_state=DISCONNECTED` 与真实 IPC 一致 | PASS |
| Offline → Retry | 恢复或明确记录仍离线 | 点击后 UI 回到 `Ready`；底层 `daemon_state` 仍为 `DISCONNECTED`（真实 IPC 状态） | PASS |

- 时间戳：Empty `2026-12-06T18:12:09.913Z`；Error `2026-12-06T18:12:11.053Z`；Error Retry `2026-12-06T18:12:12.255Z`；Offline `2026-12-06T18:12:13.477Z`；Offline Retry `2026-12-06T18:12:14.706Z`。详见 `logs/scenario02-results.json` 与 `logs/uia-observations.txt`。
- 截图：`screenshots/02-loading-attempt.png.b64`（非证明性）、`02-empty.png.b64`、`02-error.png.b64`、`02-error-retry.png.b64`、`02-offline.png.b64`、`02-offline-retry.png.b64`。
- 脱敏日志：`logs/client-stdout.sanitized.log`、`logs/correlation-reconciliation.txt`。

## 场景 03：无模拟运行状态（PASS）

- Preconditions：真实安装包；无 dev server、原型 URL、mock flag；可查看进程管理器与安装目录。
- UI steps：进程快照 → `Dev / Diagnostics` → `Invoke system.getVersion` → `Invoke system.getStatus` → UIA 读取 Build & Runtime 与 Last IPC response → 点击 `运行队列`。
- Expected/actual 逐项：

| 检查项 | Expected | Actual | 结论 |
|---|---|---|---|
| 进程与命令行 | `maestro-desktop.exe` 位于安装目录；无浏览器/Node/原型承载 UI | PID 6068 路径 `...\AppData\Local\Programs\Maestro Desktop Client\maestro-desktop.exe`；命令行无 prototype/dev URL；可疑命令行扫描 `NO_MATCHING_PROCESS`（排除 verifier shell） | PASS |
| `system.getVersion` | `product_version`/`contract_version` 非空 | `0.1.0` / `1.2.0`；UIA field 与 raw response 一致 | PASS |
| `system.getStatus` | `daemon_state`/`db_state`/`active_runs` 可观察 | `DISCONNECTED` / `NOT_CONFIGURED` / `0` | PASS |
| correlation_id | UI 与脱敏日志逐字一致 | UI `cid-18eebce59373881c-1b`；`logs/client-stdout.log:27` 同值，1 匹配 | PASS |
| Build & Runtime | Commit=H，Build ID 可见，Data Source/Mock Mode 正确 | `04099e15eebadd9d1523d73bd9ad8b5c0d36e299`、`6b15a136-04099e1`、`TAURI_IPC_REAL`、`DISABLED` | PASS |
| 运行队列 | `NO_RUN_DATA`、`active_runs=0`，无样例行 | `NO_RUN_DATA`、`active_runs=0`；`sample_rows_present=[]` | PASS |
| 模拟/原型 | 无 mock server / simulated flag / 原型页 | 进程扫描无匹配；UI 全部来自 Tauri WebView；未打开 `docs/prototype/*.html` | PASS |

- 时间戳：`2026-12-06T18:16:33.966Z`；详见 `logs/scenario03-results.json`、`logs/scenario03-tree-build-runtime.txt`、`logs/scenario03-tree-run-queue.txt`。
- 截图：`screenshots/03-build-runtime.png.b64`、`screenshots/03-run-queue.png.b64`。

## 截图通道与仓库编码契约

- 截图通道：全部使用 Python `uiautomation.Bitmap.FromControl(control).ToFile(path)`，未使用 PowerShell Add-Type 截屏。
- 截图未作为“看图审阅”替代：expected/actual 全部来自 UIA 控件文本、控件类名与树快照；截图仅作归档证据。
- 11 张 PNG 已转为 `screenshots/*.png.b64` 文本入库；`screenshots/screenshots-manifest.json` 记录 filename/bytes/sha256；`scripts/decode_screenshots.py` 可还原并校验。
- 还原校验：`logs/screenshot-restore-verification.txt` = `RESTORE_VERIFICATION=PASS count=11`；PNG 二进制仅保留在临时目录，未入库。

## human 核对与合规声明

- 真实 GUI：主桌面 Windows Start menu 应用磁贴点击、真实菜单/按钮点击、真实 `Alt+Left`/`Alt+Right` 键盘操作；未用 dev server、`cargo run`、API-only、CLI-only、Mock 或原型 HTML。
- 原型边界：`docs/prototype/README.md` 已核对；本轮未打开 `maestro_v3_2_prototype.html` / `maestro_v3_3_supplemental_pages.html`。
- 场景 02 FAIL 不降级为 BLOCKED：GUI 已实际执行且观察到具体缺陷（Loading 未见、correlation_id 不匹配）。
- 构建身份 commit 与 PR head 相等；无把不等 SHA 误写为 PASS。
- 所有文本 UTF-8；未改任何 tracked 文件；未 git commit；未写 D:/WWW/Maestro 的其他任务目录。`logs/git-snapshot.txt` 仅显示未跟踪证据目录。

## 清理

- 关闭应用：最终 PID 6068 已通过 UIA 关闭，`window_gone=true`。
- 卸载：`msiexec /x {30B3B6C9-AEDF-42A1-B63E-C49E18A5728F} /qn`，exit 0（`logs/uninstall-exit.txt`）。
- 残留检查（`logs/cleanup-check.txt`）：注册表项 0、`maestro-desktop` 进程 0、安装目录不存在、开始菜单快捷方式目录不存在；WebView2 profile 目录 `C:\Users\xuesh\AppData\Local\local.maestro.desktop` 仍存在，按 host 安全约束未删除，报告中如实保留。

## 证据清单

- `run-metadata.json`
- `VERIFIER-REPORT.md`
- `logs/install*.txt`、`logs/install*.cmd`、`logs/uninstall*.txt`、`logs/uninstall.cmd`
- `logs/cold-start-timing.json`、`logs/scenario01-nav-results.json`、`logs/scenario02-results.json`、`logs/scenario03-results.json`
- `logs/uia-observations.txt`、`logs/scenario02-tree-*.txt`、`logs/scenario03-tree-*.txt`
- `logs/client-stdout.log`、`logs/client-stdout.sanitized.log`、`logs/correlation-reconciliation.txt`
- `logs/process-snapshot-01.txt`、`logs/process-snapshot-02.txt`、`logs/process-snapshot-03.txt`
- `logs/git-snapshot.txt`、`logs/cleanup-check.txt`、`logs/screenshot-restore-verification.txt`
- `screenshots/*.png.b64`、`screenshots/screenshots-manifest.json`
- `scripts/*.py`、`scripts/*.cmd`（本轮 UIA/安装/卸载/还原脚本）
