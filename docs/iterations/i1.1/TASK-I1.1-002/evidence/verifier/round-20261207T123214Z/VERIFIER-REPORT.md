# G-CLIENT 独立真实客户端验证报告（第二轮）

- Round: `round-20261207T123214Z`
- Task / Gate: `TASK-I1.1-002` / `G-CLIENT`（WP-003-REAL-CLIENT）
- Role: 独立 `client_operation_verifier`（本会话未参与该任务的实现 / CR / QA）
- Tester session: `maestro-client-verifier-round2-20261207T123214Z`
- 时间窗（UTC）：2026-12-07T12:32:14Z — 2026-12-07T12:50:52Z
- 被测 commit：`4b17f0cd7f1e1422f952ec72fe1b148e47481f31`（`git rev-parse HEAD` 与 PR #56 head 一致，见 `logs/git-head.txt`）

## 结论

| 场景 | 结论 | 依据（一句话） |
|---|---|---|
| CLIENT-TASK-I1.1-002-01 / AC-01 | **BLOCKED** | 窗口存在、标题与进程路径正确，但内容区只有 Chromium 渲染失败页（`SadTabView`/`此页存在问题`/`错误代码: 5`），无任何应用控件可触达，导航 / Build & Runtime / 键盘前进后退均无法观察 |
| CLIENT-TASK-I1.1-002-02 / AC-02 | **BLOCKED** | Dev / Diagnostics 与 State Matrix 从未渲染，四个 `Show *` 按钮不存在；Loading 驻留时长与 correlation_id 均无法观察 |
| CLIENT-TASK-I1.1-002-03 / AC-03 | **BLOCKED** | Build & Runtime 与运行队列页不可达；9 次启动的客户端 stdout 全为 0 字节，说明前端从未发起过任何 IPC |

> 本轮**不是** PASS，也**不是**可归因于产品的 FAIL：真实客户端在本机连一帧应用 UI 都没有渲染出来，
> 因此三条场景的断言**一条都没有在 UI 上观察到**。按 TASK-EXECUTION-PLAN 的规则（未实际观察即不得断言），
> 只能判定 BLOCKED，同时把阻塞原因完整留证（见下「阻塞根因 BLK-1」）。

## 与上一轮（round-20261206T175543Z，head 04099e1）的关系

- 上一轮：01 PASS、03 PASS、02 FAIL（`Show Loading` 未见 Loading…/skeleton；`correlation_id=PROBE-PENDING` 在 Rust stdout 0 匹配）。
- 本轮**没有**继承、复用或"洗白"上一轮任何结论；本轮在新 SHA 上从零安装、从零执行。
- 本轮**未能复核**修复点 79bdf15（真实 pending + 最小驻留 400ms；真实 uuid correlation_id 与 Rust 日志同值），
  因为应用 UI 完全没有渲染，`State Matrix` 不存在，`Loading…` 与 `correlation_id` 均无法观察。
  这两点的代码证据（`src/src/features/diagnostics/state-machine.ts` 的 `MIN_LOADING_VISIBLE_MS=400` 与
  `waitForLoadingWindow`、`src/src/shared/api/ipc.ts` 的 `newCorrelationId()`、
  `src-tauri/desktop/src/lib.rs` 的 `probe_error_log_line`）**仅作阅读参考，不作为本轮 Gate 证据**。
- 上一轮能在同一台机器上看到完整 UI 树（14 项导航、State Matrix、Build & Runtime），本轮同一台机器、
  同一台会话（Session 4）连 renderer 进程都没有创建 —— 这是本轮最重要的新信息。

## 安装 / 卸载

| 步骤 | 命令 | exit code | 备注 |
|---|---|---|---|
| 安装（第 1 次，Git Bash 直接调 msiexec） | `msiexec /i "<msi>" /qn ALLUSERS=2 MSIINSTALLPERUSER=1` | **103** | Git Bash 路径转义把参数破坏成 `C://Users//...`，实际未安装；非产品问题 |
| 安装（第 2 次，`scripts/install.cmd`） | 同上 | **0** | MSI 日志 `Installation completed successfully.`；装到 `C:\Users\xuesh\AppData\Local\Programs\Maestro Desktop Client\` |
| 卸载 | `msiexec /x {8EBBA8A4-2A2B-40E3-BA5D-52118C0ECDFF} /qn` | **0** | 安装目录已消失 |

安装前机器上**无**旧版（安装目录不存在、`maestro-desktop.exe` 进程 0），因此没有卸载旧版这一步。

## 构建身份对账

| 项 | 冻结 / 期望 | 实际 | 结论 |
|---|---|---|---|
| PR head / worktree HEAD | `4b17f0c…` | `4b17f0cd7f1e1422f952ec72fe1b148e47481f31` | PASS |
| MSI sha256 | `e8edbd4a…bdb1` | `e8edbd4a618886c0066b86b20a3336cddea7c07371230e53abda71daeeb6bdb1` | PASS |
| MSI 字节数 | 6090752 | 6090752 | PASS |
| 安装版 exe 路径 | 安装目录 | `…\Programs\Maestro Desktop Client\maestro-desktop.exe`（PID 16596 等 9 个） | PASS |
| 进程命令行 | 无 dev server / prototype URL | `"…\maestro-desktop.exe"`（无任何附加参数） | PASS |
| 可执行文件内嵌 commit | `4b17f0c…` | 文件内字符串 `4b17f0cd7f1e1422f952ec72fe1b148e47481f316b16a6f3` | PASS |
| 内嵌 build_id | 来自 build.rs | `6b16a6f3-4b17f0c` | PASS |
| 前端 bundle 是否内嵌 | 需内嵌 | exe 内可见 `index-C9nn0K2X.js` 引用 | PASS |
| UI 上的 Commit / Build ID / Data Source / Mock Mode | 逐字读取 | **未观察到**（UI 未渲染） | BLOCKED |
| 安装版 vs target/release exe | — | 同尺寸 21353779 B、内嵌 commit/build_id 一致，但 sha256 不同（`c92ba7bb…` vs `f373ce31…`） | 记录，未判定 |

> 说明：`build-id` / `commit` 是从二进制里读出的字符串，**不是**从 UI 读出的；
> 场景 01/03 要求的「Build & Runtime 逐字读取」未能完成。

## 场景 01（AC-01 冷启动可交互）— BLOCKED

Preconditions：MSI 安装成功（exit 0）；fresh WebView2 profile；未打开 `docs/prototype/*.html`；无 dev server；主桌面 UIA。

| 检查项 | Expected | Actual（逐字） | 结论 |
|---|---|---|---|
| 窗口标题 | `Maestro Desktop Client` | `Maestro Desktop Client`，class `Tauri Window`（PID 16596，12:41:37Z） | PASS |
| 冷启动到可交互 | 可交互 | 窗口 12:41:37Z 出现，但内容区始终只有 `SadTabView`；无可交互控件 | **BLOCKED** |
| 进程来源 | 安装目录 exe | `C:\Users\xuesh\AppData\Local\Programs\Maestro Desktop Client\maestro-desktop.exe` | PASS |
| 14 个一级导航 | 14/14 可见可点击、标题/高亮同步 | UIA 树中不存在 `启动与资源`…`系统设置` 任何一项 | **BLOCKED** |
| Build & Runtime 字段 | App/Version/Build Channel/Commit/Build ID/Data Source/Mock Mode | 页面不存在 | **BLOCKED** |
| 键盘 Alt+Left/Right | 路由同步 | 无可切换路由 | **BLOCKED** |
| 关闭后重开 | 可交互 | 重开 8 次，每次同一天失败页 | **BLOCKED** |

实际看到的内容区（`logs/tree-01-webview.txt` 逐字）：

```
PaneControl ' - Web 内容' (RootView)
  … > DocumentControl('ContentsWebView')
    > WindowControl('SadTabView')
      TextControl '此页存在问题'
      TextControl '请稍后再尝试访问。'
      TextControl '你还可以:'
      TextControl '打开新标签页' / '刷新此页面'
      TextControl '错误代码: 5'
      ButtonControl '刷新' (MdTextButton)
```

点击该页 `刷新` 后 5 秒，仍是同一 `SadTabView`（`logs/tree-02-after-reload.txt`）。

## 场景 02（AC-02 四态）— BLOCKED

| 状态/步骤 | Expected | Actual | 结论 |
|---|---|---|---|
| 进入 Dev / Diagnostics → State Matrix | 页面可见、四个按钮 | 页面未渲染，`State Matrix` 不存在 | **BLOCKED** |
| Show Loading | 出现 `Loading…` + skeleton，记录可见驻留时长 | 按钮不存在；**驻留时长无数据** | **BLOCKED** |
| Show Empty | `No data`、count 0 | 无法触发 | **BLOCKED** |
| Show Error | code/message/retryable/correlation_id 非空，且与 Rust 脱敏日志 1 匹配 | 无法触发；**correlation_id 对账无数据**（客户端 stdout 0 字节，无日志可比对） | **BLOCKED** |
| Retry 后 product_version/contract_version | 非空 | 无法触发 | **BLOCKED** |
| Show Offline | `Offline / Daemon Disconnected` 与 `daemon_state=DISCONNECTED` | 无法触发 | **BLOCKED** |

> 明确声明：本轮**没有**把 79bdf15 的修复声明当作已通过；`Loading…` 与 `correlation_id` 的真实性在本轮**未验证**。

## 场景 03（AC-03 无模拟运行状态）— BLOCKED

| 检查项 | Expected | Actual | 结论 |
|---|---|---|---|
| 进程与命令行 | 安装目录、无 prototype/dev URL | 9 次启动均为安装目录 exe，命令行只有 exe 路径 | PASS |
| Build & Runtime Commit/Data Source/Mock Mode | `4b17f0c` / `TAURI_IPC_REAL` / `DISABLED` | 页面不可达 | **BLOCKED** |
| `system.getVersion` / `system.getStatus` | 真实 IPC 返回 | 9 次启动 stdout 全 0 字节 → 从未调用 | **BLOCKED** |
| correlation_id 与脱敏日志 | 1 匹配 | 无 IPC、无日志 | **BLOCKED** |
| 运行队列 `NO_RUN_DATA` / `active_runs=0` | 逐字 | 页面不可达 | **BLOCKED** |
| mock server / 原型进程 | 无 | 除本机既有的其它应用 WebView2 外，未见 mock server 或原型页承载 UI | PASS |

## 阻塞根因 BLK-1（本轮核心发现）

**现象**：真实安装版客户端每次启动都只显示 Chromium 的渲染失败占位页（`SadTabView` / `此页存在问题` / `错误代码: 5`），
内容区没有一帧应用 UI，UIA 也没有任何应用控件。

**过程证据（9 次启动，全部同样结果）**：bash 重定向启动、沙箱外 `Start-Process` 启动、fresh profile、
`--no-proxy-server`、`--disable-gpu --disable-gpu-compositing`、安装目录为工作目录、`--enable-logging --v=1/--v=2`、
以及 10 秒逐 0.5s 采样 —— 全部失败。

**机理性证据**：

1. `logs/renderer-lifetime-sample.json`：`renderer_seen=[]`、`types_seen=["browser"]`
   —— 应用进程只有 **browser / crashpad / gpu / utility**，**从未创建 renderer 进程**（不是"创建后崩溃"）。
2. `logs/webview2-debug-v2.log`：`DidFinishNavigation uncommitted initial navigation: 1`，
   全程**没有任何导航 URL**，也**没有任何 kRenderProcess**。
3. `logs/wer-msedgewebview2-crashes.txt`：本机在 2026-12-07 20:24:13 / 20:25:21 / 20:25:40 / 20:25:59 / 20:32:32 / 20:33:23
   共 7 条 `msedgewebview2.exe` APPCRASH（`msedge.dll`，版本 **158.0.4370.45**，`c0000005` offset `000000000ea7807f`）。
   注意版本号 `158.0.4370.45` 与磁盘上安装的 Runtime 目录 **158.0.4370.61** 不一致。
4. 反证：本机其它应用的 WebView2 浏览器进程（20:16–20:17 启动）各自仍持有 renderer 子进程（18124 / 35036 / 37800），
   说明"这台机器完全不能起 renderer"并不成立。
5. 反证：`src/dist/web` 的前端包用 Edge 158 headless 加载可正常返回带 antd 样式的 DOM（诊断用，未作为 Gate 证据）。

**归因**：本轮无法在该机器上判定为"产品代码缺陷"或"主机 WebView2 故障"中的哪一种。两种可能都存在：
- 主机侧：WebView2 Runtime 今天 20:16 有更新动作（`SetupMetrics`），随后 20:24–20:33 出现 7 次 renderer 崩溃，
  版本号与磁盘目录不一致，属于典型的运行时版本迁移/残留问题；
- 产品侧：应用侧从未发起导航（无 URL、无 renderer），也可能是 WRY/WebView2 自定义协议注册在该 Runtime 版本上失败。

**建议（回交编排层）**：在**同一 SHA** 上先修复主机 WebView2 环境（重装/修复 WebView2 Runtime 至单一版本，
确认 `msedgewebview2.exe` 版本与 `Application\<ver>\` 一致），然后原样重跑本 Gate；
若环境修复后仍出现 `SadTabView`/无 renderer，则升级为产品缺陷并交 Fix Implementer。

## 截图通道与仓库编码契约

- 截图通道：Python `uiautomation.Bitmap.FromControl(control).ToFile(path)`（GDI）。**未使用** PowerShell Add-Type 截屏。
- 已知限制并如实记录：GDI 无法捕获 WebView2 的合成层，因此 `diag-window.png` 只拍到标题栏 + 纯白内容区；
  该截图**不作为**"白屏"或"渲染失败"的判据 —— 判据是 UIA 逐字读到的 `SadTabView` 文本与进程树。
- 仓库编码契约：PNG 已转 `screenshots/diag-window.png.b64`；`screenshots/screenshots-manifest.json` 记录
  filename / bytes / sha256；`scripts/decode_screenshots.py` 可还原。
- 还原校验：`logs/screenshot-restore-verification.txt` = `RESTORE_VERIFICATION=PASS count=1/1`；二进制 PNG 未入库。

## 清理合规

- 关闭应用：`taskkill /IM maestro-desktop.exe /F`（`logs/kill-app.txt`），随后进程 0。
- 卸载：`msiexec /x {8EBBA8A4-2A2B-40E3-BA5D-52118C0ECDFF} /qn`，**exit 0**，安装目录已消失。
- 残留检查（`logs/cleanup-check.txt`）：`maestro-desktop` 进程 0；安装目录不存在；无 `Maestro Desktop Client` 开始菜单快捷方式；
  其它任务的 `Maestro.lnk`、`Maestro Spike Harness I0.1-009.lnk` **未被触碰**；本轮诊断用 HTTP 服务已停止（8731 监听 0）。
- WebView2 profile：本轮为满足 fresh profile 新建的 `EBWebView` 已删除，原 `EBWebView`（8.5M）已恢复，机器回到测试前状态。
- 注册表项检查：**NOT_RUN** —— 宿主安全策略直接拦禁 `reg.exe`，不做任何替代性规避；以 MSI 卸载 exit 0 + 目录消失作为残留判据。
- 未改任何 tracked 文件、未 `git commit`、未写 `D:/WWW/Maestro`（临时文件误建后立即删除，已核实不存在）。

## 合规声明（禁止编造）

- 三条场景的每一条断言，凡未在 UI 实际观察到的，一律记为 **BLOCKED**，没有用"代码看起来对"或上一轮结果替代。
- 未使用 Mock / API-only / CLI-only / 原型 HTML / 截图审阅替代真实 GUI；未打开
  `maestro_v3_2_prototype.html` / `maestro_v3_3_supplemental_pages.html`。
- 安装、启动、点击、`刷新` 按钮点击、键盘 ESC 等均为真实 UI 操作；`Show Loading` 等按钮**因不存在**而未点击，已如实记录。
- Commit 与 PR head 相等；未把不等 SHA 写成 PASS。

## 证据清单

- `run-metadata.json`、`VERIFIER-REPORT.md`
- `logs/uia-observations.txt`（9 次启动的逐步原始观察）、`logs/git-head.txt`、`logs/git-status-before.txt`、`logs/host-info.txt`
- `logs/install-exit.txt`、`logs/install-msi.log`、`logs/install-msi.utf8.log`、`logs/uninstall-exit.txt`、`logs/uninstall-msi.log`、`logs/uninstall-msi.utf8.log`
- `logs/step0-launch.json`、`logs/process-snapshot-launch.txt`
- `logs/tree-00-launch.txt`、`logs/tree-01-webview.txt`、`logs/tree-02-after-reload.txt`、`logs/tree-03-installdir-cwd.txt`
- `logs/webview2-debug.log`、`logs/webview2-debug-v2.log`、`logs/wer-msedgewebview2-crashes.txt`
- `logs/renderer-lifetime-sample.json`、`logs/env-webview2-probe.json`、`logs/build-identity-strings.txt`
- `logs/cleanup-check.txt`、`logs/kill-app.txt`、`logs/screenshot-restore-verification.txt`
- `screenshots/diag-window.png.b64`、`screenshots/screenshots-manifest.json`
- `scripts/`：`uia_common.py`、`step0_launch.py`、`probe_webview_uia.py`、`sample_renderer_lifetime.py`、
  `probe_env_webview2.py`、`install.cmd`、`uninstall.cmd`、`encode_screenshots.py`、`decode_screenshots.py`
