# VERIFIER-REPORT — TASK-I0.1-002, round-20261206T024409Z

独立 Client Operation Verifier（未参与实现）。通道：Python `uiautomation` 2.0.29 直接驱动**主桌面** Harness 窗口（WebView2 无障碍树），未使用被禁通道。

## 总结论

**三场景全部 BLOCKED，AC-01..AC-03 均不可判 PASS。**

根因：Harness（build `0.1.0 (cb77792)`，com.maestro.spike.i0.1-009）在 adapter 发现阶段拒绝了 002 的 adapter.json：

```
\\?\C:\Users\xuesh\.maestro\worktrees\maestro-i0.1-002\docs\spikes\i0.1\TASK-I0.1-002\adapter.json: TASK-I0.1-002: ADAPTER_DESCRIPTOR_INVALID_HUMAN_CHECK[2]
```

Scenario Loader 显示 `Registered adapters: TASK-I0.1-001, TASK-I0.1-004, TASK-I0.1-005, TASK-I0.1-009`（002 **未注册**），manifest 加载成功但 `adapter: none`。三次 Run 均返回：

> `ADAPTER_UNAVAILABLE: TASK-I0.1-002 — no scenario adapter is registered in this Harness build for TASK-I0.1-002. The scenario was not executed.`

Harness 自身判定（与场景 spec FAILURE/RECOVERY 一致）：`ADAPTER_UNAVAILABLE → BLOCKED（先修前置条件）`。verifier 不得修复 tracked 文件（adapter.json 为 tracked 且工作树干净），故本轮如实 BLOCKED。

## 构建身份对账 — MATCH

| 项 | 值 | 结果 |
|---|---|---|
| 002 `--print-build-info` | `git_sha=93ed700633c9276a688e9485d62ec7336895cf74`, `version=0.1.0`, `built_at_utc=2026-12-06T02:19:03Z` | 与任务卡一致 **MATCH** |
| 009 Harness | `Build: 0.1.0 (cb77792)` / `com.maestro.spike.i0.1-009`，PID 13544，daemon PID 20856 RUNNING | 一致 **MATCH** |
| 安装包 sha256（声称） | `59b1e4fb…d638ab4`（installer 包）| 安装包文件本轮不在磁盘上；已记录**已安装 exe** sha256=`46ba55b0ae1bf240ee1fe8319d60bb82218509907cc105de9b6171677faac1a5`（见 logs/harness-exe-sha256.txt）|

## 逐场景结论

| 场景 | AC | 结论 | 关键观察 |
|---|---|---|---|
| CLIENT-TASK-I0.1-002-01 | AC-01 | **BLOCKED** | Run → `ADAPTER_UNAVAILABLE`，未执行；无 unauthorized_attempts/acl actual 数据；auth-matrix read 操作（属被拒 adapter）无法经 UI 执行 |
| CLIENT-TASK-I0.1-002-02 | AC-02 | **BLOCKED** | 同上，`ADAPTER_UNAVAILABLE`，未执行 |
| CLIENT-TASK-I0.1-002-03 | AC-03 | **BLOCKED** | 同上；latency-matrix read 操作同样无法执行（p50/p95 对照无从做起）|

## 已完成的真实 GUI 操作（全部经 UI Automation 通道）

1. 连接窗口 `Maestro Spike Harness — TASK-I0.1-009`（PID 13544），初始截图。
2. 点击导航 `Scenario Loader`（真实点击，页面切换成功）。
3. 点击 `Choose spike root…` → 原生 IFileDialog（HWND 15730380）→ 清空「文件夹:」编辑框并键入 `C:\Users\xuesh\.maestro\worktrees\maestro-i0.1-002\docs\spikes\i0.1` → 点击「选择文件夹」→ 页面确认：
   - `Spike root: \\?\C:\Users\xuesh\.maestro\worktrees\maestro-i0.1-002\docs\spikes\i0.1`
   - `resolution source: explicit (chosen now, saved for the next start)`
4. 点击 `Choose manifest…` → 原生打开对话框（HWND 3147092）→ 键入完整 manifest 路径 → 「打开」→ 页面确认：
   - `loaded TASK-I0.1-002 · 3 scenario(s) · C:\...TASK-I0.1-002\client-scenario.yaml`
   - `acceptance refs AC-01, AC-02, AC-03 · adapter none`
   - **表格恰 3 行**：CLIENT-TASK-I0.1-002-01/AC-01、-02/AC-02、-03/AC-03，scenario_mode 均 diagnostics_path（截图 04）。
5. 逐个点击三行的 `Run`（含滚动处理视口外按钮），读取 Result 面板 actual/error/resolution 原文（见上）。
6. Harness 日志侧证（logs/harness-log-excerpt.log）：多次 `ui scenario CLIENT-TASK-I0.1-002-0N -> ADAPTER_UNAVAILABLE`。
7. 点击 Diagnostics / Platform & Limitations 页面截图留档。

## 尝试与排除过程（重要，供下一轮复用）

- 原生对话框不在 UIA 顶层枚举中出现：需用 Win32 `EnumWindows` 按 `#32770` + 标题定位 HWND 后 `auto.ControlFromHandle(hwnd)`。
- **关键坑**：本环境写脚本时路径中的 `\` 会被宿主转为 `/`，导致对话框报「文件夹名无效」。解法：在脚本内用 `chr(92).join([...])` 构造反斜杠路径。
- `EditControl.GetValuePattern().Value` 对该对话框返回**缓存值**（IFileDialog 内部 filename），不可作输入验证；验证以截图为准。
- 键盘注入可用；`{Ctrl}a` 选择不可靠，用 `{BACK}`×N 清空。`Bitmap.FromControl` 有缓存，重截需 `GetRootControl()` 区域截屏。

## 工作树完整性

- 002 worktree `git status --porcelain`：仅 `?? docs/spikes/i0.1/TASK-I0.1-002/evidence/verifier/`（本证据目录，未跟踪）；tracked 文件零改动；fixtures sha256 已记录（run-metadata.json），未被修改。
- 主仓库 d:\WWW\Maestro 有 4 个 tracked 文件**既有**改动（AGENT_EXECUTION_GUIDE.md、CHANGELOG.md、17_ADR…、18_风险登记线.md，非本轮产生，未触碰）；`@AutomationLog.txt` 为 uiautomation 运行残留。

## 残留检查

- `residual_processes = 0`（三场景未执行，无 ipc-spike 子进程；tasklist 无 ipc-spike.exe）。
- Harness 窗口**保留运行**（PID 13544 + daemon 20856），manifest 已通过 `Clear loaded manifest` 清理。
- 未 commit 任何文件。

## 截图清单（screenshots/，22 张）

- `01-harness-initial.png` — 主窗口初始（Diagnostics 页，Daemon RUNNING pid=20856）
- `02-scenario-loader-page.png` — Scenario Loader 页（初始 spike root 指向 009）
- `03-spike-root-set.png` — spike root 已切换为 002 worktree
- `04-manifest-loaded-table.png` — manifest 加载后 3 行表格
- `05-scenario01-result-adapter-unavailable.png` — 01 Run 结果（ADAPTER_UNAVAILABLE + expected 全文）
- `06-scenario0203-all-adapter-unavailable.png` — 02/03 Run 后三行全 ADAPTER_UNAVAILABLE + `ADAPTER_DESCRIPTOR_INVALID_HUMAN_CHECK[2]` 红色横幅（核心证据）
- `08-diagnostics-page.png`、`09-platform-page.png`、`10-harness-final-state.png`
- `_debug-*` 系列 — 对话框操作过程留证（spike root 对话框、错误 TaskDialog、manifest 对话框、路径输入）

## 对下一轮的修复前置条件（不是 verifier 的修改）

1. 修正 002 adapter.json 使 009 Harness 发现校验通过（错误码 `ADAPTER_DESCRIPTOR_INVALID_HUMAN_CHECK[2]`，疑与 `human_checks` 数组第 3 项有关——该项为最长的一条，需对照 Harness 发现器校验规则），或升级 Harness 描述符校验。
2. 修复后重跑本轮流程即可；对话框操作方法见上文"尝试与排除过程"。

第三方 SID 独立裁断：见 `dacl-deviation-assessment.md`（本轮无 observed 数据，不作出安全结论）。
