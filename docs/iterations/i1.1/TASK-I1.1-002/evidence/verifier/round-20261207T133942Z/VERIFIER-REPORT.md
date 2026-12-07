# G-CLIENT 独立真实客户端验证报告

- Round: `round-20261207T133942Z`
- Task / Gate: `TASK-I1.1-002` / `G-CLIENT`（WP-003-REAL-CLIENT）
- Role: 独立 `client_operation_verifier`；本会话未参与实现、CR、QA
- Tester session: `5db8e6f4-999e-4314-beae-57a7d03db3bc`
- 时间窗（UTC）：2026-12-07T13:39:42Z — 2026-12-07T13:52:34Z
- 被测 commit：`516e3c905573f9769bdfd97061d8e8a72abf9ccf`（`git rev-parse HEAD`，见 `logs/git-snapshot.txt`），与 PR head 一致
- 被测 MSI：`src-tauri/desktop/target/release/bundle/msi/Maestro Desktop Client_0.1.0_x64_en-US.msi`
  sha256 `37eb6ca268a8e88f0dd5d923e6c3857a8dbc9ef36425d9b556ba5b1509c14a4b`、6090752 字节（安装前自校验一致）

## 结论

**02 FAIL（Error 面板 correlation_id 与 Rust 日志 0 匹配，契约外字段调用未被 Rust 拒绝）；01、03 PASS。**

| 场景 | 结论 | 一句话依据 |
|---|---|---|
| CLIENT-TASK-I1.1-002-01 / AC-01 | **PASS** | 开始菜单冷启动 9433 ms 后 14 项导航全部出现在 UIA 树（点击→可交互 430 ms）；14/14 导航点击后 `ant-menu-item-selected` 与页面标题逐项同步；`Alt+Left` 需求工作台→系统设置、`Alt+Right` 回到需求工作台；关闭后浏览器进程退出，重开后 710 ms 可交互 |
| CLIENT-TASK-I1.1-002-02 / AC-02 | **FAIL** | `Loading…`+`ant-skeleton` 实测可见 308–395 ms（loading→ready 382–467 ms）；`No data`/`No data · count 0`、`Offline / Daemon Disconnected`+`daemon_state=DISCONNECTED` 与两条 Retry 均 PASS；但 Show Error 得到 `code=IPC_ERROR`、`message=contract boundary probe unexpectedly succeeded: cid-f16fe545-…`、`correlation_id=cid-a1132c3c-…`，该 correlation_id 在 Rust stdout 日志 0 匹配，全日志 0 条 `outcome=error` |
| CLIENT-TASK-I1.1-002-03 / AC-03 | **PASS** | 进程 `maestro-desktop.exe` PID 21704 位于安装目录，命令行无 dev/prototype URL，父链 `maestro-desktop <- cmd.exe <- explorer.exe`，5 个 WebView2 子进程含 renderer；Commit=`516e3c9…`、Build ID=`6b16b664-516e3c9`、Data Source=`TAURI_IPC_REAL`、Mock Mode=`DISABLED`；`system.getStatus` correlation_id `cid-18eefcf24addaf54-22` 与日志 1 行逐字匹配；运行队列 `NO_RUN_DATA`/`active_runs=0`、无样例行 |

## 安装与身份对账

| 项 | 冻结/期望 | 实际 | 结论 |
|---|---|---|---|
| worktree HEAD | `516e3c905573f9769bdfd97061d8e8a72abf9ccf` | 同值 | PASS |
| MSI sha256 | `37eb6ca2…c14a4b` | 同值 | PASS |
| MSI 字节数 | 6090752 | 6090752 | PASS |
| 安装命令 | `msiexec /i "<msi>" /qn ALLUSERS=2 MSIINSTALLPERUSER=1` | exit 0（`logs/install-exit.txt`） | PASS |
| 安装目录 | per-user 目录 | `C:\Users\xuesh\AppData\Local\Programs\Maestro Desktop Client\` | PASS |
| 卸载注册项 | 存在 | `HKLM\…\Uninstall\{2B1E0261-F5F7-4D59-BA0A-590C0A840C54}`，0.1.0 | PASS |
| UI Commit | = PR head 全值 | `516e3c905573f9769bdfd97061d8e8a72abf9ccf` | PASS |
| UI Build ID | build.rs 规则 `{build_seconds:x}-{short_sha}` | `6b16b664-516e3c9`（短 sha 与 head 一致） | PASS |
| App / Version / Channel | `maestro-desktop` / `0.1.0` / `stable` | 逐字一致 | PASS |
| Contract Version | `1.2.0` | `1.2.0` | PASS |
| Data Source / Mock Mode | `TAURI_IPC_REAL` / `DISABLED` | 逐字一致 | PASS |
| 安装 exe vs 构建 exe | — | 同为 21353779 字节；仅 1 个 4 KiB 块不同（PE 元数据区）；安装 exe 内含 `516e3c9…` 与 `6b16b664-516e3c9` 字符串 | 观察项，不影响身份 |

## 环境与启动上下文（关键）

- OS：Windows 11 家庭版 中文版 10.0.26200，AMD64，session 1，用户 `xuesh`，最近启动 2026-12-07 21:27:10 +08:00；WebView2 运行时 `158.0.4370.61`（`logs/host-env.txt`）。
- 冷启动：开始菜单搜索 `Maestro Desktop Client` → UIA 点击应用磁贴（shell 启动），PID 14760。
- 带日志实例：Win+R 运行对话框（属 `explorer.exe` pid 10404）→ `cmd.exe /c launch-with-log.cmd`（stdout 重定向到 `logs/client-stdout.log`）→ PID 21704。
- Renderer 断言（进入场景前必须成立）：
  - 冷启动实例 `renderer#21356 <- browser#1916 <- maestro-desktop#14760`，UIA 文本 31 项 → `logs/renderer-assertion-01.json`
  - 带日志实例 `renderer#10276 <- browser#23564 <- maestro-desktop#21704`，UIA 文本 31 项 → `logs/renderer-assertion-03.json`
- 反证（排除，不参与判定）：一次由 agent 进程树用 `ShellExecuteW` 拉起 `.cmd` 的实例，UIA 文本恰为 **6**、renderer **0**（`logs/renderer-assertion-02-agent-launch.json`，进程快照 `process-snapshot-02.json`），复现了 `HOST-DIAGNOSIS.md` 的 `LAUNCH_CONTEXT_BLOCKED` 签名；该实例被强停后全部结论在 shell 启动实例上重做。

## 场景 01：冷启动可交互（PASS）

| 检查项 | Expected | Actual | 结论 |
|---|---|---|---|
| 窗口标题/类 | `Maestro Desktop Client` / Tauri 窗口 | `Maestro Desktop Client`，class `Tauri Window` | PASS |
| 冷启动可交互 | 有实测且无白屏/卡死 | 9433 ms（Win 键按下 → 14 项导航全部在 UIA 树）；窗口出现 9003 ms，点击→可交互 430 ms（`logs/scenario01-launch.json`） | PASS |
| 14 项导航逐项点击 | 14/14 标题与高亮同步 | 14/14 点击后 `ant-menu-item-selected` 与 `ant-typography` 标题均为同一标签（`logs/scenario01-nav-results.json`，`all_highlight_and_heading=true`） | PASS |
| Alt+Left / Alt+Right | 路由与高亮同步 | 需求工作台 → `Alt+Left` → 系统设置 → `Alt+Right` → 需求工作台（真实 Win32 键盘事件，前台窗口为客户端） | PASS |
| 关闭/重开 | PID 退出后重开可交互 | 点击窗口「关闭」后 PID 14760 的窗口消失（`logs/uia-observations.txt:123-126`）；经 shell 重开 PID 21704，710 ms 后 14 项导航可见；再点「需求工作台」高亮+标题同步（`logs/scenario01-reopen.json`）；该实例结束时进程与 WebView2 子进程均为 0（`logs/cleanup-check.txt`） | PASS |

- 说明：`uiautomation.SendKeys("%{LEFT}")` 在本机**未**送达 WebView2 文档（Tab 可移动焦点，但路由不变），改用 Win32 `keybd_event` 的真实 Alt+Left/Alt+Right 后路由正确切换；属测量方法问题，不计产品缺陷（`scripts/scenario01_navigation.py`）。
- 截图：`01-cold-start-ready.png`、`01-navigation-route-checked.png`、`01-reopen-ready.png`。

## 场景 02：四态（FAIL）

| 状态/步骤 | Expected | Actual | 结论 |
|---|---|---|---|
| Show Loading | 出现 `Loading…` 与 skeleton，IPC 返回后 `Ready`，且有可观测驻留 | 3 次真实鼠标点击实测：首次可见延迟 166–184 ms，**可见 308/331/395 ms**，`loading→ready` 382/402/467 ms；容器子控件含 `ant-skeleton ant-skeleton-active`（`logs/scenario02-loading-measurement.json`、`02-loading.png`） | PASS |
| Show Empty | `No data`、`No data · count 0`，无样例业务条目 | 逐字读到两项；`Running/Prepared/Starting/Waiting Input` 均未出现 | PASS |
| Show Error | `Error` 面板 `code`/`message`/`retryable`/`correlation_id` 非空，`Retry` 可用，且 correlation_id 与脱敏 Rust 日志逐字一致 | 四字段非空：`code=IPC_ERROR`、`message=contract boundary probe unexpectedly succeeded: cid-f16fe545-e262-4934-a19c-c76cb2b6ca92`、`retryable=true`、`correlation_id=cid-a1132c3c-1a15-421f-b527-bfbfb15a6f1f`；`Retry` 在（`02-error.png`、`logs/scenario02-tree-error.txt`）。但该 correlation_id 在 `logs/client-stdout.log` **0 匹配**，全日志 **0 条** `outcome=error`，探测参数 cid 亦 0 匹配（`logs/correlation-reconciliation.txt`） | **FAIL** |
| Error → Retry | 返回 `product_version`/`contract_version` 非空 | 回到 `Ready`，`product_version=0.1.0`、`contract_version=1.2.0` | PASS |
| Show Offline | `Offline / Daemon Disconnected`、`daemon_state=DISCONNECTED`、`Retry` | 三项逐字读到 | PASS |
| Offline → Retry | 恢复或明确记录仍离线 | 点击后回到 `Ready` | PASS |

**FAIL 的最小复现**：安装本轮 MSI → 经 shell 启动 → 左侧 `Dev / Diagnostics` → 点 `Show Error`。面板 `message` 自身写明 `contract boundary probe unexpectedly succeeded: cid-…`，即诊断页发出的 `diagnostic_probe` 参数被 Rust `system.getStatus` **当作未知参数忽略**并返回成功（`src-tauri/desktop/src/lib.rs:111` 的错误分支未命中）；前端 `createIpcClient.checkContractBoundary` 因此走 `throw IpcContractError` 兜底，用前端自造的 `cid-<uuid>` 填 `correlation_id`（`src/src/shared/api/ipc.ts`），Rust 侧无任何对应的 `outcome=error` 日志行。判据「correlation_id 与脱敏 Rust 日志一致」不成立 → FAIL（非环境问题，不降级 BLOCKED）。

## 场景 03：无模拟运行状态（PASS）

| 检查项 | Expected | Actual | 结论 |
|---|---|---|---|
| 进程与命令行 | 安装目录 exe；无 dev/prototype URL | PID 21704，`C:\Users\xuesh\AppData\Local\Programs\Maestro Desktop Client\maestro-desktop.exe`；命令行仅该路径；祖先前 `cmd.exe`（launch-with-log.cmd）→ `explorer.exe`；`client_dev_url_or_prototype_in_cmdline=True`（`logs/process-identity.txt`） | PASS |
| WebView2 子进程 | 真实 renderer | `browser, gpu-process, utility, utility, renderer` | PASS |
| Build & Runtime | Commit=H、Build ID 规则一致、Data Source/Mock Mode | `516e3c905573f9769bdfd97061d8e8a72abf9ccf`、`6b16b664-516e3c9`、`TAURI_IPC_REAL`、`DISABLED`（`logs/scenario03-tree-build-runtime.txt`、`03-build-runtime.png`） | PASS |
| `Invoke system.getVersion` | product/contract 非空 | `product_version=0.1.0`、`contract_version=1.2.0`、`db_schema_version=v1.3.to.v1.4` | PASS |
| `Invoke system.getStatus` | daemon/db/active_runs 可观察 | `daemon_state=DISCONNECTED`、`db_state=NOT_CONFIGURED`、`active_runs=0` | PASS |
| correlation_id 对账 | UI 与脱敏日志逐字一致 | `cid-18eefcf24addaf54-22`，日志第 34 行同值且 `daemon_state=DISCONNECTED active_runs=0`（`logs/correlation-reconciliation.txt`） | PASS |
| 运行队列 | `NO_RUN_DATA`、`active_runs=0`、无样例行 | 逐字读到；`Running/Prepared/Starting/Waiting Input/Ready` 均未出现（`logs/scenario03-tree-run-queue.txt`、`03-run-queue.png`） | PASS |

- 截图：`03-build-runtime.png`、`03-run-queue.png`。

## 证据通道与合规声明

- 截图全部经 `uiautomation.Bitmap.FromControl(control).ToFile(path)`（GDI）产出，11 张 PNG 存 `screenshots/`，`screenshots/screenshots-manifest.json` 记录 filename/bytes/sha256/channel；未使用其他截图通道，也未以「看图」替代判定（判定来自 UIA 控件树、进程数据与日志）。
- 未打开 `docs/prototype/*.html`，未使用 mock fixture/dev server；未用 API-only/CLI-only 替代 GUI 操作。
- 日志脱敏：`logs/client-stdout.sanitized.log` 与原始 stdout 内容一致，`secret|token|password|api_key` 命中 0。
- 仅新增本证据目录；未修改产品代码/tracked 文件、未 git commit/push。

## 清理

- 应用经窗口关闭按钮（先 `SetActive` 再真实鼠标点击）优雅关闭；关闭后实测 `maestro-desktop.exe` 0 个、客户端 WebView2 子进程 0 个、启动用 `cmd.exe` 0 个（`logs/cleanup-check.txt`、`logs/cleanup-close.json`）。
- 首次关闭点击因窗口未置前而落到了上层窗口（未生效），置前后一次点击即退出；属操作细节，已如实记录。
- 未执行卸载：安装保留在 `C:\Users\xuesh\AppData\Local\Programs\Maestro Desktop Client\`（卸载入口 `HKLM\…\Uninstall\{2B1E0261-…}`），供后续 Gate 使用；如需卸载：`msiexec /x "{2B1E0261-F5F7-4D59-BA0A-590C0A840C54}" /qn`。
- WebView2 profile 目录 `C:\Users\xuesh\AppData\Local\local.maestro.desktop` 沿用历史轮次，未删除（未按「fresh profile」删除，属本次未做项）。

## 未做的部分

- 未录屏（仅按要求提供截图 + UIA 控件树快照）；`Loading…` 以 UIA 轮询时序代替视频。
- 未删除 WebView2 profile，故「fresh profile」不是严格全新目录（应用无本地业务持久化，不影响四态与运行队列判定）。
- 未做卸载流程验证（G-E2E 职责），仅记录当前安装状态。
- 未对 `02-error` 修复后的新 SHA 重跑（本轮无修复）。

## 证据清单

- `run-metadata.json`、`VERIFIER-REPORT.md`
- `logs/install.cmd`、`install.log`、`install-exit.txt`、`install-verify.txt`、`launch-with-log.cmd`
- `logs/host-env.txt`、`git-snapshot.txt`、`process-identity.txt`
- `logs/process-snapshot-01/02/03.json`、`renderer-assertion-01/02-agent-launch/03.json`
- `logs/scenario01-launch.json`、`scenario01-nav-results.json`、`scenario01-relaunch.json`、`scenario01-reopen.json`
- `logs/scenario02-loading-measurement.json`、`scenario02-results.json`、`scenario02-tree-*.txt`
- `logs/scenario03-results.json`、`scenario03-tree-build-runtime.txt`、`scenario03-tree-run-queue.txt`
- `logs/client-stdout.log`、`client-stdout.sanitized.log`、`correlation-reconciliation.txt`
- `logs/uia-observations.txt`、`logs/cleanup-check.txt`、`logs/cleanup-close.json`
- `screenshots/*.png`、`screenshots/screenshots-manifest.json`
- `scripts/*.py`（本轮实际使用的启动、导航、四态、读数、对账脚本）
