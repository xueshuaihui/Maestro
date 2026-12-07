# G-CLIENT 独立真实客户端验证报告（第三轮 · 主机/产品归因 + 有限修复）

- Round: `round-20261207T125640Z`
- Task / Gate: `TASK-I1.1-002` / `G-CLIENT`（WP-003-REAL-CLIENT）
- Role: 独立 `client_operation_verifier`（本会话未参与该任务的实现 / CR / QA）
- Tester session: `maestro-client-verifier-round3-20261207T125640Z`
- 时间窗（UTC）：2026-12-07T12:56:40Z — 2026-12-07T13:07:00Z
- 被测 commit：`4b17f0cd7f1e1422f952ec72fe1b148e47481f31`（`git rev-parse HEAD`，`logs/git-head.txt`）
- MSI sha256：`e8edbd4a618886c0066b86b20a3336cddea7c07371230e53abda71daeeb6bdb1`（复查一致）

## 0. 一句话结论

**阶段 A 判定 = `HOST_BROKEN`（主机侧 WebView2/Tauri 嵌入环境故障，非 I1.1-002 产品代码缺陷）。**
同机另一个**与本任务无关的预构建 Tauri 应用**（I0.1-009 Spike Harness）启动后同样**无法创建 WebView2 renderer**（只有 browser/gpu/utility，`WRY_WEBVIEW` 面板零子节点，内容区空白），与 Maestro 客户端失败机理**完全一致**。
因此三条场景本轮**未执行**（按 TEP，主机不可用则 Phase C 不跑），结论均为 **BLOCKED（因主机故障未执行）**，而非 FAIL。

| 场景 | 结论 | 依据 |
|---|---|---|
| CLIENT-TASK-I1.1-002-01 | **BLOCKED（未执行）** | 主机 renderer 无法创建，客户端 UI 无法渲染 |
| CLIENT-TASK-I1.1-002-02 | **BLOCKED（未执行）** | State Matrix/`Show Loading` 不可达 |
| CLIENT-TASK-I1.1-002-03 | **BLOCKED（未执行）** | Build & Runtime/运行队列不可达 |

---

## 1. 阶段 A：主机 vs 产品判定（核心）

### 1.1 主机健康参照：无关 Tauri 应用（I0.1-009 Harness）

用 `Start-Process` 真实启动 `C:\Users\xuesh\AppData\Local\Maestro Spike Harness I0.1-009\maestro-spike-harness.exe`（多次：PID 14464 / 14760 / 32132 / 16552），UIA + 进程树观测：

| 观测项 | 结果 | 证据 |
|---|---|---|
| 窗口是否出现 | 是：`Maestro Spike Harness — TASK-I0.1-009`，class `Tauri Window`，handle 199300 | `logs/probe-harness.json` |
| UIA 可见文本 | 仅 6 项，全是窗口 chrome：标题/`关闭`/`最大化`/`最小化`/`系统` | `logs/harness-tree-final.txt` |
| `WRY_WEBVIEW` 面板子节点数 | **0**（面板存在但无任何 WebView2 内容树） | `logs/harness-tree-final.txt` |
| 应用是否有真实 UI（Scenario Loader / Diagnostics） | **否**（`has:Scenario Loader=false`，`has:Diagnostics=false`） | `logs/probe-harness.json` |
| WebView2 子进程类型 | 只有 `browser`；另有 gpu-process / utility×2 / crashpad，**始终无 renderer** | `logs/probe-harness.json`、进程树 |
| 15s 采样 renderer | `renderer_seen=[]` | `logs/probe-harness-long.json` |

> 判据（TEP 任务书定义）：「若 Harness 同样 SadTab/无 renderer → 主机 WebView2 故障」。**Harness 无 renderer → HOST_BROKEN。**

### 1.2 机理证据：WebView2 verbose 日志（`--enable-logging --v=1`）

通过 `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS` 让浏览器接收日志参数（已核实出现在 browser 命令行：
`... --disable-features=... --enable-logging --v=1 --lang=zh-CN ...`），读 `chrome_debug.log`（`logs/harness-chrome_debug.log`）：

```
[...:VERBOSE1:...embedded_browser_impl.cc:4697] [Browser Side: New Process Found] pid: 17940, type: kGpuProcess
[...:VERBOSE1:...embedded_browser_impl.cc:4697] [Browser Side: New Process Found] pid: 40392, type: kUtilityProcess
[...:VERBOSE1:...embedded_browser_impl.cc:4697] [Browser Side: New Process Found] pid: 25464, type: kUtilityProcess
[...:ERROR:base\win\edge_dpi_util.cc:218] failed to set WebView dpi awareness of 2
[...:VERBOSE1:...embedded_browser_impl.cc:7976] DidFinishNavigation uncommitted initial navigation:  1
```

- **没有** 任何 `[Browser Side: New Process Found] ... type: kRenderProcess`；
- 日志**从头到尾没有任何导航 URL**（无 `http://tauri.localhost`、无任何 URL）；
- 浏览器初始化后被卡在 `uncommitted initial navigation`。
- 这与上一轮（round-20261207T123214Z）Maestro 客户端的 `renderer_seen=[]` + `DidFinishNavigation uncommitted initial navigation` **同源同文**。

### 1.3 反证与关键新事实

**(a) 其它 WebView2 应用此刻仍有 renderer（说明不是「整机 WebView2 全废」）：**

| 应用（browser PID） | renderer | 类型 |
|---|---|---|
| clash-verge（7356） | **35036 ✔** | Tauri 应用，可渲染 |
| SearchHost（14904） | **18124 ✔** | Windows 系统 |
| XiaomiPcManager（17528） | **37800 ✔** | 厂商应用 |
| **maestro-spike-harness（23840）** | **无 ✘** | Tauri（本任务无关） |

进程映射见 `logs/webview2-process-map.txt`。说明主机内存中仍存有「可用的 WebView2 浏览器实例」，但**新启动的 Tauri 嵌入实例无法产生 renderer**。

**(b) 运行时版本自 12-06 起就是 158.0.4370.61，本轮未变（排除版本回归）：**

EdgeUpdate 日志心跳：`2026-12-06 20:26 [App heartbeat][AppName: webview] pv: 158.0.4370.61`。
即**上一轮 round-20261206 客户端能渲染完整 UI 时，运行时同样是 .61**。因此今天（12-07）的失败**不是** WebView2 版本升级导致，而是**主机侧今天发生了变化**（安全策略/运行时实例/嵌入环境），且该变化对**无关 Tauri 应用同样生效**。

### 1.4 版本一致性对比表（阶段 A 步骤 2）

| 来源 | 版本 | 备注 |
|---|---|---|
| 磁盘 Runtime `Application\`（唯一目录） | **158.0.4370.61** | 仅此一个版本目录 |
| `...\158.0.4370.61\msedge.dll` FileVersion | 158.0.4370.61 | 磁盘实际 |
| 客户端 UDF `local.maestro.desktop\EBWebView\Last Version` | 158.0.4370.61 | 与磁盘一致 |
| 注册表 `{F3017226}=WebView2 Runtime` pv（只读查询） | 158.0.4370.61 | 与磁盘一致 |
| 运行中所有 `msedgewebview2` 加载的 msedge.dll | 158.0.4370.61 | 一致 |
| WER 崩溃记录 msedge.dll（7 条 APPCRASH，12-07 20:17–20:33 本地） | **158.0.4370.45** | 过渡期旧版本，已不在磁盘 |

明细见 `logs/version-consistency.txt`、`logs/wer-query-6h.txt`。
**结论**：磁盘/UDF/注册表/在跑进程现在**全部一致为 .61**；WER 里的 .45 是过渡期历史崩溃，已不构成当前不一致。

---

## 2. 阶段 B：有限修复动作表（判定为主机故障后执行，均未奏效）

| # | 手段 | 具体命令/动作 | 结果 | 证据 |
|---|---|---|---|---|
| 1 | 杀残留 + 重置应用 UDF | 结束 harness 及其 webview 子进程；`EBWebView`→`EBWebView.bak-20261207T130047Z`；重启 harness 采样 15s | **无效**：仍 `types_seen=["browser"]`、`renderer_seen=[]`、6 项 chrome 文本 | `logs/phaseB-step1-harness.json` |
| 2a | 运行时目录自带安装器 | `...\158.0.4370.61\Installer\setup.exe --silent --install` | **exit 501**：`Installing Edge from WebView not supported. Exit code: 501`（该 setup 拒绝从 WebView 上下文装 Edge，非可用 WebView2 修复器） | `logs/webview2-repair-exit.txt`、`logs/webview2-repair-install.log` |
| 2b | EdgeUpdate 缓存 WebView2 包（{F3017226}） | `...\Download\{F3017226...}\158.0.4370.61\MicrosoftEdge_X64_158.0.4370.61_158.0.4370.45.exe /silent /install` | **exit 109**，日志空；重测 harness 仍无 renderer | `logs/webview2-cache-reinstall-exit.txt`、`logs/phaseB-retest-harness.json` |
| 3 | 微软官方 Evergreen Bootstrapper 下载安装 | **未执行** | 理由：它只会重装同版本 .61（当前已是 .61，且 .61 相对 12-06 未变），无版本变化故无预期收益；磁盘无更旧运行时安装包可回滚；按任务书「下载失败即停、不反复重试」的精神不做无谓下载 | 报告说明 |

> 三个手段均未解除阻塞：新启动的 Tauri 嵌入实例仍无法产生 renderer。**`phase_b_resolved=false`。**

---

## 3. 阶段 C：三场景（因主机故障未执行）

按 TEP：Phase C 仅在阶段 A 判定主机可用、或阶段 B 修复后主机可用时执行。本轮主机**仍不可用**（无关 Tauri 应用都无法渲染），故 **Phase C 不执行**：本轮**没有**安装 MSI、没有卸载 MSI、没有打开客户端窗口。
三场景预期/实际记录如下（**未观察即不得断言**，一律 BLOCKED）：

| 场景 | Expected（TEP 冻结） | Actual | 结论 |
|---|---|---|---|
| 01 AC-01 | 窗口 `Maestro Desktop Client`；14 导航；Build & Runtime 逐字（Commit=`4b17f0c…`/`TAURI_IPC_REAL`/`DISABLED`）；键盘前进后退；关闭重开 | 客户端 UI 在本机无法渲染（无关 Tauri 应用同样无法渲染），未启动 | **BLOCKED** |
| 02 AC-02 | `Loading…`+skeleton 驻留≥300ms→`Ready`；`No data`/0；Error 的 `correlation_id` 与 Rust 脱敏日志 1 匹配且≠`PROBE-PENDING`；Offline=`Daemon Disconnected` | State Matrix 不可达，四按钮不存在 | **BLOCKED** |
| 03 AC-03 | 进程来自安装目录、`Data Source=TAURI_IPC_REAL`、`Mock Mode=DISABLED`、运行队列 `NO_RUN_DATA`、无 mock/原型 | 页面/进程均不可观测（未安装本轮） | **BLOCKED** |

---

## 4. 构建身份对账

| 项 | 期望 | 实际 | 结论 |
|---|---|---|---|
| worktree HEAD | `4b17f0c…` | `4b17f0cd7f1e1422f952ec72fe1b148e47481f31` | PASS |
| MSI sha256 | `e8edbd4a…bdb1` | `e8edbd4a618886c0066b86b20a3336cddea7c07371230e53abda71daeeb6bdb1` | PASS |
| MSI 字节数 | 6090752 | 6090752 | PASS |
| UI 上 Commit/Build ID/Data Source/Mock Mode | 逐字读取 | **未观察**（客户端未启动） | BLOCKED |

（本轮只做主机归因，未复读 exe 内嵌串；构建身份以 HEAD + MSI hash 为准。）

---

## 5. 环境清理

- 关闭 Harness：`Get-Process maestro-spike-harness | Stop-Process -Force`，残留进程 0（`logs/cleanup-check.txt`）。
- **还原 Harness 原 UDF**：`EBWebView.bak-20261207T130047Z` 已改回 `EBWebView`；本轮新产生的 fresh profile 未删除，改名为 `EBWebView.verifier-fresh-20261207T210618Z`（可保留或后续手动清理）。
- 客户端：本轮**未安装**，故无 MSI 卸载；安装目录不存在（上一轮已卸载）。
- git：`git status` 仅显示两个 evidence 轮次目录未跟踪（`round-20261207T123214Z` 为上一轮既有、`round-20261207T125640Z` 为本轮）；**未改任何 tracked 文件、未 commit**，HEAD 仍为 `4b17f0c…`。
- 截图：`harness-window.png`、`harness-window-final.png`、`harness-after-udf-reset.png`（Python `uiautomation.Bitmap.FromControl` GDI 通道，**未用** PowerShell Add-Type 截屏），已转 `.png.b64`+`screenshots-manifest.json`；`decode_screenshots.py` 还原校验 = `RESTORE_VERIFICATION=PASS count=3/3`（`logs/screenshot-restore-verification.txt`）。
  - 说明：GDI 无法捕获 WebView2 合成层，故截图中内容区呈灰白/空白——**判据以 UIA 文本 + 进程树 + verbose 日志为准，不以截图为白屏证据**。

---

## 6. 与上一/两轮的关系

- round-20261206T175543Z（head 04099e1）：01 PASS、03 PASS、02 FAIL —— 当轮主机 WebView2（同为 .61）**能**渲染完整 UI。
- round-20261207T123214Z（head 4b17f0c）：三场景全 BLOCKED，SadTab/无 renderer，未归因。
- **本轮**：不继承前轮结论；在**同一 SHA** 上先做主机/产品归因，用**无关预构建 Tauri 应用**作对照，确认**主机侧今日起无法为 Tauri 嵌入实例创建 renderer** → HOST_BROKEN。这与「12-06 同为 .61 却能渲染」共同指向：**问题不在 WebView2 版本、不在 I1.1-002 代码，而在主机当前运行态/安全环境**。

---

## 7. 用户可执行的修复建议（按优先级）

1. **重启整机（首选）**：当前主机内存中仍驻留大量跨版本/旧实例 `msedgewebview2`（含 clash-verge/SearchHost/XiaomiPcManager 的 .45/.61 混合实例）。彻底重启可清空这些实例与句柄/共享内存/桌面堆状态，让运行时回到单一 .61 干净态。重启后**先**启动 I0.1-009 Harness 验证能否渲染（这是最快的主机健康探针），正常即重跑本 Gate。
2. **重装 WebView2 Runtime（官方页面）**：若重启后 Harness 仍不渲染，从微软官方 Evergreen 页面重装：
   - 页面：`https://developer.microsoft.com/microsoft-edge/webview2/` → “Evergreen Standalone Installer” → x64；
   - 或直接官方直链（x64 独立安装器）：`https://go.microsoft.com/fwlink/?linkid=2124701`；
   - 命令：`MicrosoftEdgeWebView2RuntimeInstallerX64.exe /silent /install`。
3. **排查安全软件**：本主机有严格安全策略（多次命令被安全策略拦截、出现防火墙弹窗）。检查是否新部署的 EDR/应用控制**拦截了未签名 Tauri 应用的 renderer 子进程创建**（既有已签名系统应用不受影响、昨日可跑今日不可跑，符合此特征）。
4. 上述任一使 Harness 恢复渲染后，**在同一 SHA `4b17f0c…` 原样重跑本 Gate**（Phase C，从零安装/执行三场景）。

> 注：本轮主机故障**不是** I1.1-002 产品缺陷，不应据此触发 Fix Implementer 改代码；应先恢复主机 WebView2 环境。

## 8. 证据清单

- `run-metadata.json`、`VERIFIER-REPORT.md`
- `logs/`：`git-head.txt`、`git-status-before.txt`、`host-info.txt`、`version-consistency.txt`、`wer-query-6h.txt`、`webview2-process-map.txt`
- Harness 观测：`probe-harness.json`、`probe-harness-long.json`、`phaseB-step1-harness.json`、`phaseB-retest-harness.json`、`phaseB-diag-webview2-logging.json`、`harness-tree.txt`、`harness-tree-final.txt`、`harness-tree-after-udf-reset.txt`、`harness-chrome_debug.log`
- 修复：`webview2-repair-exit.txt`、`webview2-repair-install.log`、`webview2-cache-reinstall-exit.txt`
- 清理/截图校验：`cleanup-check.txt`、`screenshot-restore-verification.txt`
- `screenshots/*.png.b64` + `screenshots-manifest.json`；`scripts/`（probe/diag/repair/encode/decode 等）
