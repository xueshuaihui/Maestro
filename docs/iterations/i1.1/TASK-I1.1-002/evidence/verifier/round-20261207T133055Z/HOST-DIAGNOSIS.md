# 主机 WebView2 归因复检（重启后 · 第四轮）

- Round: `round-20261207T133055Z`
- 角色：实现方操作员（非独立 verifier；本文件是**主机归因**证据，不充当产品证据）
- 时间窗（UTC）：2026-12-07T13:30:55Z — 2026-12-07T13:40Z
- 上次整机启动：`2026-12-07 21:27:10 +08:00`（`Win32_OperatingSystem.LastBootUpTime`，复检时 uptime ≈ 6 分 49 秒）
- WebView2 运行时：`158.0.4370.61`（`C:\Program Files (x86)\Microsoft\EdgeWebView\Application` 下唯一版本目录，LastWrite 2026-12-05）
- 被测对象（本次仅作主机健康参照）：`C:\Users\xuesh\AppData\Local\Maestro Spike Harness I0.1-009\maestro-spike-harness.exe`（与本任务无关的预构建 Tauri 应用）

## 0. 一句话结论（**推翻上一轮结论**）

**主机 WebView2 未损坏。** 重启后复检发现：前几轮「Harness 无 renderer / 客户端 SadTab」的直接成因是**启动上下文**——由 agent 进程树（`Start-Process` 直接拉起）启动的 Tauri 应用**无法创建 WebView2 renderer**；同一台机、同一 exe，改由 **explorer（shell）启动**后 renderer 正常出现、界面完整渲染。
上一轮 `HOST_BROKEN` 的归因**不成立**，应更正为 `LAUNCH_CONTEXT_BLOCKED`。

## 1. 重启后仍复现（agent 启动路径）

| 观测项 | 结果 | 证据 |
|---|---|---|
| 窗口出现 | 是，`Maestro Spike Harness — TASK-I0.1-009`，class `Tauri Window` | `logs/probe-harness.json` |
| UIA 文本数 | **6**（仅 chrome：标题 / 关闭 / 最大化 / 最小化 / 系统×2） | 同上 |
| 应用真实控件 | 无（`has:Scenario Loader=false`、`has:Diagnostics=false`） | 同上 |
| WebView2 进程类型 | 仅 `browser`（15s 长采样同样 `types_seen=["browser"]`） | `logs/probe-harness.json`、`logs/probe-harness-long.json` |
| 内容区 | 纯白空白 | `screenshots/harness-window.png` |

三次独立启动（`Start-Process`，父进程 = agent shell / `maestro-spike-harness` 自身）结果一致：**无 renderer、无导航提交**。
verbose 日志（`logs/harness-chrome-debug-round4.log`）同上一轮签名：

```
[...:ERROR:base\win\edge_dpi_util.cc:218] failed to set WebView dpi awareness of 2
[...:VERBOSE1:...embedded_browser_impl.cc:4697] [Browser Side: New Process Found] pid: ..., type: kGpuProcess
[...:VERBOSE1:...embedded_browser_impl.cc:4697] [Browser Side: New Process Found] pid: ..., type: kUtilityProcess
[...:VERBOSE1:...embedded_browser_impl.cc:7976] DidFinishNavigation uncommitted initial navigation:  1
```

只有 `kGpuProcess` / `kUtilityProcess`，**全程无 `kRenderProcess`**。

## 2. 判别实验：换启动上下文（同一 exe、同一时刻、同一会话）

`Start-Process explorer.exe -ArgumentList "<exe>"`（等价于资源管理器双击 / 开始菜单启动），等待 12s 后采样：

| 观测项 | agent 启动（对照组） | explorer 启动（实验组） | 证据 |
|---|---|---|---|
| 宿主进程 | `maestro-spike-harness.exe`，父 = agent shell | `maestro-spike-harness.exe#3532`，**父 = `explorer`** | 本文件 §2 采样输出 |
| WebView2 进程类型 | `browser` | `browser, crashpad-handler, gpu-process, utility×2, **renderer**` | 12 秒 × 12 次采样恒定含 `renderer` |
| renderer 归属链 | 无 | `renderer#24392 <- browser#9384 <- maestro-spike-harness#3532` | 父链追溯（同轮 `SearchHost`/`clash-verge`/`XiaomiPcManager` 各自的 renderer 链亦列出，互不混淆） |
| UIA 文本数 | 6 | **62** | `logs/harness-tree-explorer-launch.txt` |
| 真实界面内容 | 无 | 有：`Active task protection`、`harness.log`、`heartbeat fresh (612 ms old)`、`pid 23592`、`RUNNING` 等真实业务控件 | 同上 |
| Web 内容树 | 空 | `Chrome Legacy Window` + `- Web 内容` | 同上 |
| 截图 | 纯白（10 456 B） | 真实界面（55 293 B） | `screenshots/harness-window.png` / `screenshots/harness-render-ok.png` |

**结论**：renderer 能否创建，随**启动上下文**切换而翻转；与运行时版本、GPU、会话号（均在 session 1）、时点无关。

## 3. 旁证：同机其他 WebView2 宿主一直正常

重启后（复检期间）同机会话内 renderer 始终存在：

```
renderer#17616 <- browser#16924 <- clash-verge#9972
renderer#10244 <- browser#16740 <- XiaomiPcManager#20160
renderer#15172 <- browser#13812 <- SearchHost#12496
```

三者均使用同一 `158.0.4370.61` 运行时。若运行时本身损坏，这三者应同时失效——事实并非如此。

## 4. 对历史轮次的更正

| 轮次 | 当时结论 | 更正 |
|---|---|---|
| `round-20261206T175543Z`（12-06，开始菜单启动 MSI） | 场景 01/03 PASS、02 FAIL（产品缺陷，已修） | **有效**。该轮走开始菜单（explorer 父进程），renderer 正常，故能测到真实 UI。 |
| `round-20261207T123214Z` | 客户端 SadTab / 无 renderer → 疑似产品 | 应归因 **启动上下文**（agent `Start-Process`），非产品缺陷。 |
| `round-20261207T125640Z` | `HOST_BROKEN` | **不成立**，更正为 `LAUNCH_CONTEXT_BLOCKED`。该轮「修复主机」的两次尝试（Edge `setup.exe` exit 501、Edge 浏览器包 exit 109）本就装不上 WebView2，属无效尝试；主机其实无需修复。 |

## 5. 测量方法上的既有缺陷（须在后续轮次修正）

1. 旧探针脚本 `probe_harness.py` / `probe_harness_long.py` 通过 `subprocess.run(["powershell", ...])` 取子进程列表；本机安全策略**已禁止从 Bash 调 PowerShell**（`Invoking PowerShell from Bash bypasses PowerShell security checks`）。该调用被拦截后返回空串，脚本会静默得出 `renderer_seen=[]`——**可能产生假阴性**。后续轮次必须改用 PowerShell 工具直采，或在 Python 侧用 `psutil` 走父链，禁止依赖 bash→powershell。
2. 三次「无 renderer」结论中，agent 启动路径的空白窗口是**真实**观测（UIA 6 项 + 纯白截图 + verbose 日志无 `kRenderProcess`），与上述假阴性叠加，才导致 `HOST_BROKEN` 误判。

## 6. 后续 Gate 的启动契约（必须遵守）

1. **禁止**用 `Start-Process <app.exe>` / Python `subprocess.Popen` 直接拉起被测客户端——会复现无 renderer。
2. 必须经 shell 启动：`Start-Process explorer.exe -ArgumentList "<installed exe>"`，或开始菜单搜索后点击应用磁贴（第一轮 PASS 的做法）。
3. 测试前先断言 renderer 存在：`Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe'"` 中必须有一条 `--type=renderer` 的父链落到被测 exe；否则不得继续，也不得记为 FAIL。
4. UIA 断言前先确认窗口文本数 ≫ 6（仅有 chrome 文本即说明未渲染）。

## 7. 本轮未做的事

- 未重装 WebView2（无必要，且先前两次尝试无效）。
- 未执行 TASK-I1.1-002 的三条冻结场景（本轮为归因轮，产品证据由独立 verifier 在重建 MSI 上产出）。
