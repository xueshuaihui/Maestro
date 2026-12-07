# G-CLIENT 独立真实客户端验证报告（修复后复验）

- Round: `round-20261207T135759Z`
- Task / Gate: `TASK-I1.1-002` / `G-CLIENT`（WP-003-REAL-CLIENT）
- Role: 独立 `client_operation_verifier`；本会话未参与实现、CR、QA
- Tester session: `f4739168-982a-437d-b02a-21ad3cedb217`
- 时间窗（UTC）：2026-12-07T13:58:00Z — 2026-12-07T14:07:00Z
- 被测 commit：`b23054fd0ef388da8cdf3ca7987d22dd361e2b14`（`git rev-parse HEAD` 自校验，见 `logs/git-snapshot.txt`），与 PR head 一致
- 被测 MSI：`src-tauri/desktop/target/release/bundle/msi/Maestro Desktop Client_0.1.0_x64_en-US.msi`
  sha256 `17fa40e28ebd9481aca5919fbe0d02de253f38b15fbb3240517e4f5037470185`、6090752 字节（**安装前自校验与期望一致**；`build-fingerprint.json.local_gate_builds[0]` 同源）
- 说明：本轮为**全新独立复验**，不沿用上一轮 `round-20261207T133942Z` 的结论；三条场景全部重新实测。

## 结论

**01 / 02 / 03 全部 PASS。** 上一轮 02 的 FAIL 修复已实测生效：`Show Error` 现返回 `code=IPC_INVALID_ARGUMENT`，`correlation_id` 与 Rust 日志逐字匹配且该行含 `outcome=error`。

| 场景 | 结论 | 一句话依据 |
|---|---|---|
| CLIENT-TASK-I1.1-002-01 / AC-01 | **PASS** | 开始菜单冷启动 9358 ms 后 14 项导航全部在 UIA 树（31 文本）；14/14 点击后 `ant-menu-item-selected` 与页面标题同步；`Alt+Left` 需求工作台→系统设置、`Alt+Right` 回退；关闭后 PID 4476 退出，经 shell 重开 698 ms 可交互 |
| CLIENT-TASK-I1.1-002-02 / AC-02 | **PASS** | `Loading…`+`ant-skeleton` 实测可见 313.5–423.7 ms 后转 `Ready`；`No data`/`No data · count 0`；`Show Error` 现 `code=IPC_INVALID_ARGUMENT`、`message=unexpected argument diagnostic_probe for system.getStatus`（不含 "unexpectedly succeeded"）、`retryable=true`、`correlation_id=cid-0cebe84d-98fb-40eb-a8db-839c53a247db` 与 `logs/client-stdout.log` 第 5 行逐字匹配且含 `outcome=error`；Error/Offline 两条 Retry 均回 `Ready` |
| CLIENT-TASK-I1.1-002-03 / AC-03 | **PASS** | 进程 `maestro-desktop.exe` PID 13876 位于安装目录，命令行无 dev/prototype URL，父链 `maestro-desktop.exe <- cmd.exe <- explorer.exe`，含 renderer；Commit=`b23054f…`、Build ID=`6b16bb15-b23054f`、Data Source=`TAURI_IPC_REAL`、Mock Mode=`DISABLED`；`system.getStatus` correlation_id `cid-18eefdc13e8f74d8-e` 与日志第 15 行逐字匹配；运行队列 `NO_RUN_DATA`/`active_runs=0`、无样例行 |

## 身份对账

| 项 | 冻结/期望 | 实际 | 结论 |
|---|---|---|---|
| worktree HEAD | `b23054fd0ef388da8cdf3ca7987d22dd361e2b14` | 同值 | PASS |
| MSI sha256 | `17fa40e2…0185` | 同值 | PASS |
| MSI 字节数 | 6090752 | 6090752 | PASS |
| 卸载旧版（per-user） | — | `msiexec /x {2B1E0261-…}` exit 0，卸载后 exe/目录消失（`logs/uninstall*.txt`） | PASS |
| 全新安装 | `msiexec /i "<msi>" /qn ALLUSERS=2 MSIINSTALLPERUSER=1` | exit 0（`logs/install-exit.txt`） | PASS |
| 安装目录 | per-user 目录 | `C:\Users\xuesh\AppData\Local\Programs\Maestro Desktop Client\` | PASS |
| 安装 exe 内嵌 commit | = head 全值 | `b23054f…` 命中 1 次；旧 `516e3c9…` 命中 0（`logs/installed-exe-identity.txt`） | PASS |
| UI Commit | = PR head 全值 | `b23054fd0ef388da8cdf3ca7987d22dd361e2b14` | PASS |
| UI Build ID | build.rs 规则 `{build_seconds:x}-{short_sha}` | `6b16bb15-b23054f`（短 sha 与 head 一致） | PASS |
| App / Version / Channel | `maestro-desktop` / `0.1.0` / `stable` | 逐字一致 | PASS |
| Contract Version | `1.2.0` | `1.2.0` | PASS |
| Data Source / Mock Mode | `TAURI_IPC_REAL` / `DISABLED` | 逐字一致 | PASS |

## 环境与启动上下文（关键）

- OS：Windows 11 家庭版 中文版 10.0.26200，AMD64，session 1，用户 `xuesh`，最近启动 2026-12-07 21:27:10 +08:00；WebView2 运行时 `158.0.4370.61`（`logs/host-env.txt`）。
- 冷启动：开始菜单搜索 `Maestro Desktop Client` → UIA 点击应用磁贴（shell 启动），PID 4476。
- 带日志实例：Win+R 运行对话框（属 `explorer.exe#10404`）→ `cmd.exe /c launch-with-log.cmd` → PID 13876，stdout 重定向到 `logs/client-stdout.log`。
- Renderer 断言（**进入场景前必须成立**，两实例均满足）：
  - 冷启动实例 `renderer#24316 <- browser#1012 <- maestro-desktop#4476`，UIA 文本 **31** → `logs/renderer-assertion-01.json`
  - 带日志实例 `renderer#13032 <- browser#9812 <- maestro-desktop#13876`，UIA 文本 **31** → `logs/renderer-assertion-02.json`
  - 均 ≫ 6，且 `--type=renderer` 在，满足入场门槛后才执行三场景。

## 场景 01：冷启动可交互（PASS）

| 检查项 | Expected | Actual | 结论 |
|---|---|---|---|
| 窗口标题/类 | `Maestro Desktop Client` / Tauri 窗口 | 逐字；class `Tauri Window` | PASS |
| 冷启动可交互 | 无白屏/卡死 | 9358 ms 后 14 项导航全部在 UIA 树（`logs/scenario01-launch.json`） | PASS |
| 14 项导航点击 | 14/14 标题与高亮同步 | 14/14 `ant-menu-item-selected` 与标题同标签，`all_highlight_and_heading=true`（`logs/scenario01-nav-results.json`） | PASS |
| Alt+Left / Alt+Right | 路由与高亮同步 | 需求工作台→系统设置→需求工作台（真实 Win32 keybd_event，前台窗口为客户端） | PASS |
| 关闭/重开 | PID 退出后重开可交互 | 关闭 PID 4476（`logs/scenario01-close.json`）；经 shell 重开 PID 13876，698 ms 后 14 项导航在；点「需求工作台」高亮+标题同步（`logs/scenario01-reopen.json`） | PASS |

- 截图：`01-cold-start-ready.png`、`01-navigation-route-checked.png`、`01-reopen-ready.png`。

## 场景 02：四态（PASS）

| 状态/步骤 | Expected | Actual | 结论 |
|---|---|---|---|
| Show Loading | `Loading…` + skeleton，IPC 返回后 `Ready` | 3 次实测：可见 423.7 / 337.8 / 313.5 ms，`loading→ready` 486.3 / 404.0 / 390.2 ms，每次容器子控件含 `ant-skeleton ant-skeleton-active`（`logs/scenario02-loading-measurement.json`、`02-loading.png`） | PASS |
| Show Empty | `No data`、`No data · count 0`，无样例业务条目 | 逐字读到；`Running/Prepared/Starting/Waiting Input` 均未出现（`logs/scenario02-results.json`） | PASS |
| Show Error | 四字段非空，`code=IPC_INVALID_ARGUMENT`，`message` 不含 "unexpectedly succeeded"，`correlation_id` 与脱敏 Rust 日志逐字一致且该行含 `outcome=error` | `code=IPC_INVALID_ARGUMENT`、`message=unexpected argument diagnostic_probe for system.getStatus`、`retryable=true`、`correlation_id=cid-0cebe84d-98fb-40eb-a8db-839c53a247db`；该 cid 在 `logs/client-stdout.log` **第 5 行逐字匹配**，行内容 `command=system.getStatus outcome=error reason=contract_probe_argument correlation_id=cid-0cebe84d-…`（`logs/correlation-reconciliation.txt`、`02-error.png`） | PASS |
| Error → Retry | 返回 `product_version`/`contract_version` 非空 | 回到 `Ready`，`product_version=0.1.0`、`contract_version=1.2.0` | PASS |
| Show Offline | `Offline / Daemon Disconnected`、`daemon_state=DISCONNECTED`、`Retry` | 三项逐字读到 | PASS |
| Offline → Retry | 恢复或明确记录仍离线 | 点击后回到 `Ready` | PASS |

**修复确认（对照上一轮 FAIL）**：上一轮 `Show Error` 得到 `code=IPC_ERROR`、`message` 含 `contract boundary probe unexpectedly succeeded`、`correlation_id` 为前端自造且日志 0 匹配。本轮 `lib.rs` 的 `rename_all = "snake_case"` 使前端 `diagnostic_probe` 参数真实到达 Rust 并命中 `IPC_INVALID_ARGUMENT` 错误分支，`outcome=error` 日志真实写出；`ipc.ts` 不再覆盖错误里的 `correlation_id`，UI 与日志两值完全一致。判据全部满足 → PASS。

## 场景 03：无模拟运行状态（PASS）

| 检查项 | Expected | Actual | 结论 |
|---|---|---|---|
| 进程与命令行 | 安装目录 exe；无 dev/prototype URL | PID 13876，安装目录路径；命令行仅该路径；父链 `maestro-desktop.exe <- cmd.exe <- explorer.exe`；`cmdline_has_dev_or_prototype_url=False`（`logs/process-identity.txt`） | PASS |
| WebView2 子进程 | 真实 renderer | 含 `renderer`、`gpu-process`、`utility` 等；无 node/chrome 承载 UI | PASS |
| Build & Runtime | Commit=H、Build ID 规则一致、Data Source/Mock Mode | `b23054f…`、`6b16bb15-b23054f`、`TAURI_IPC_REAL`、`DISABLED`（`logs/scenario03-tree-build-runtime.txt`、`03-build-runtime.png`） | PASS |
| `Invoke system.getVersion` | product/contract 非空 | `product_version=0.1.0`、`contract_version=1.2.0` | PASS |
| `Invoke system.getStatus` | daemon/db/active_runs 可观察 | `daemon_state=DISCONNECTED`、`db_state=NOT_CONFIGURED`、`active_runs=0` | PASS |
| correlation_id 对账 | UI 与脱敏日志逐字一致 | `cid-18eefdc13e8f74d8-e`，日志第 15 行同值且 `daemon_state=DISCONNECTED active_runs=0`（`logs/correlation-reconciliation.txt`） | PASS |
| 运行队列 | `NO_RUN_DATA`、`active_runs=0`、无样例行 | 逐字读到；`Running/Prepared/Starting/Waiting Input/Ready` 均未出现（`logs/scenario03-tree-run-queue.txt`、`03-run-queue.png`） | PASS |

- 截图：`03-build-runtime.png`、`03-run-queue.png`。

## 证据通道与合规声明

- 截图全部经 `uiautomation.Bitmap.FromControl(control).ToFile(path)`（GDI）产出，11 张 PNG 存 `screenshots/`，`screenshots/screenshots-manifest.json` 记录 filename/bytes/sha256/channel；未以「看图」替代判定（判定来自 UIA 控件树、进程数据与日志）。
- 未打开 `docs/prototype/*.html`，未使用 mock fixture/dev server；未用 API-only/CLI-only 替代 GUI 操作。
- 日志脱敏：`logs/client-stdout.sanitized.log` 与原始 stdout 内容一致，`secret|token|password|api_key` 命中 0。
- 仅新增本证据目录；未修改产品代码/tracked 文件、未 git commit/push。

## 清理

- 应用经置前后真实鼠标点击标题栏关闭按钮关闭（首次 UIA 点击落空已如实记录于 `logs/cleanup-close.json`）；关闭后实测 `maestro-desktop.exe` **0**、客户端 WebView2 子进程 **0**、启动用 `cmd.exe` **0**（`logs/cleanup-check.txt`、`process-snapshot-04-after-close.json`）。宿主上其它应用的 `msedgewebview2.exe`（18 个）与客户端无关。
- 未执行卸载：安装保留在 `C:\Users\xuesh\AppData\Local\Programs\Maestro Desktop Client\`（卸载入口 `HKLM\…\Uninstall\{2B1E0261-…}`），供后续 Gate 使用；如需卸载：`msiexec /x "{2B1E0261-F5F7-4D59-BA0A-590C0A840C54}" /qn`。

## 未做的部分

- 未录屏（仅截图 + UIA 控件树快照 + 时序轮询）；`Loading…` 以 UIA 时序代替视频。
- WebView2 profile 目录 `C:\Users\xuesh\AppData\Local\local.maestro.desktop` 未按「严格全新」删除（沿用历史轮次；应用无本地业务持久化，不影响四态与运行队列判定）。
- 未做卸载流程验证（G-E2E 职责），仅记录当前安装状态。

## 证据清单

- `run-metadata.json`、`VERIFIER-REPORT.md`
- `logs/`：install/uninstall 日志与 exit、git-snapshot、host-env、installed-exe-identity、process-identity、process-snapshot-01..04、renderer-assertion-01/02、scenario01/02/03 结果与 UIA 树、client-stdout(.sanitized).log、correlation-reconciliation、cleanup-check、cleanup-close、uia-observations
- `screenshots/*.png`、`screenshots/screenshots-manifest.json`
- `scripts/*.py`（本轮实际使用的启动、导航、四态、读数、对账、清理脚本）
