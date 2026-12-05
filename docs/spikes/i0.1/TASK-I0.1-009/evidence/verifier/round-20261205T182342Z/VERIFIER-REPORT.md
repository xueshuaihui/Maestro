# VERIFIER REPORT — TASK-I0.1-009（独立 Client Operation Verifier）

- run-id: `round-20261205T182342Z`
- tested commit: `fd13cc93a3381b4abdab53bd023f243d7a4f46e0`（`fd13cc9`）
- 验证者角色：独立 client_operation_verifier（未参与实现）
- 主机：Windows 11 家庭版 10.0.26200 x64（AMD64），WebView2 158.0.4370.61
- 证据目录：`docs/spikes/i0.1/TASK-I0.1-009/evidence/verifier/round-20261205T182342Z/`


> Screenshots are committed as base64 **text** (`<name>.png.b64`) because
> `docs/tests/test_doc_encoding.py` strict-decodes every file under `docs/`.
> `evidence/verifier/screenshots-manifest.json` records the byte length and
> SHA-256 of each original PNG, and `client-harness/scripts/decode_screenshots.py`
> rebuilds them byte-identically (verified: 42/42). Any `screenshots/x.png`
> reference below therefore names a file committed as `screenshots/x.png.b64`.

## 结论总览

| 场景 | AC | 结论 | 一句话 |
|---|---|---|---|
| CLIENT-TASK-I0.1-009-01 | AC-01 | **PASS（带环境 caveat）** | 真实安装 + 标题/Build/bundle id/About 全部正确；默认启动在本机白屏，需关闭 WebView2 renderer 沙箱后 UI 才可交互（环境问题，非产品改动）。 |
| CLIENT-TASK-I0.1-009-02 | AC-02 | **FAIL** | 009 自身 adapter.json 被 loader 拒绝（`operations[1].executable: NOT_ALLOWED_FOR_READ`），Run 场景 02 得到 `ADAPTER_UNAVAILABLE` 而非要求的 `HARNESS_OBSERVED` 真实 `--print-build-info` 输出；另外 Start Daemon 无法拉起。 |
| CLIENT-TASK-I0.1-009-03 | AC-03 | **FAIL** | `Refresh provenance` 与 `Refresh regression status` 均报 "Command … not found"（前后端命令名不一致），provenance/regression 显示的是前端兜底值；binding 为 MATCH；self-test parent_watchdog FAIL（环境父进程已退出）。 |
| CLIENT-TASK-I0.1-009-04 | AC-04 | **PASS** | 真实卸载：目录与 HKCU Uninstall 项均消失、无残留进程；二次运行输出 `not installed` 且 exit 0（幂等）。 |

macOS 端到端回归：**UNSUPPORTED**（本机无 macOS，机 A 未派发；`evidence/macos-regression/` 为空，未伪造 PASS）。

---

## 环境 caveat（重要，先声明）

本机默认启动该 release 版时，窗口内容区为纯白。证据：

- 默认启动后**没有 `--type=renderer` 的 msedgewebview2 子进程**（只有 browser/gpu/utility），而其它应用的 WebView2 有 renderer；
- `%LOCALAPPDATA%\com.maestro.spike.i0.1-009\EBWebView\chrome_debug.log` 仅有 `DidFinishNavigation uncommitted initial navigation`，页面未提交导航；
- CDP `--remote-debugging-port` 的 page target url 为空、`Runtime.evaluate` 全部超时。

以 `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--no-sandbox` 启动后 renderer 正常出现、UI 完整可交互，本报告所有 UI 交互即在该条件下完成（未修改产品、未重建安装包）。判断为**本机 WebView2 渲染沙箱被宿主限制**导致，而非产品缺陷；但“从开始菜单默认启动即白屏”在本机是客观事实，故 AC-01 记为带 caveat 的 PASS，供编排方定夺。

---

## 场景 01 — 安装与首次启动（AC-01）

前置：先用 `uninstall.ps1` 真实卸载旧安装（b479bb7）——exit 0，目录消失（`logs/preclean-uninstall-old-b479bb7.log`）。

执行与观察：

- 真实安装：`install.ps1` exit 0；打印 `sha256(installer)=5c78d1fdc6d0fe966cb209cda2dcf1dd0d72da3cd2e96361a87c83a5ef1bdd22`，`bundle_id: com.maestro.spike.i0.1-009`，`build_fingerprint.git_sha=fd13cc93a3381b4abdab53bd023f243d7a4f46e0`（`logs/install.log`）。
- **SmartScreen：NOT_TRIGGERED**。`install.ps1` 用 NSIS `/S` 静默安装，未出现“Windows 已保护你的电脑”对话框，因此**未记录为“已允许”**。
- 安装后 exe：`installed_exe_sha256 = 1cdfa74c…`；`--print-build-info` 实测 `git_sha=fd13cc9`、`built_at_utc=2026-12-06T02:21:00+08:00`。
- 窗口标题：`Maestro Spike Harness — TASK-I0.1-009`；状态栏标题同文；`Build: 0.1.0 (fd13cc9)`；bundle id `com.maestro.spike.i0.1-009`（`screenshots/01-01-main-window.png.b64`）。
- About：`git_sha: fd13cc93a3381b4abdab53bd023f243d7a4f46e0`、`bundle_id: com.maestro.spike.i0.1-009`、`version: 0.1.0`、`executable_path: C:\Users\xuesh\AppData\Local\Maestro Spike Harness I0.1-009\maestro-spike-harness.exe`、`data_dir: C:\Users\xuesh\AppData\Roaming\com.maestro.spike.i0.1-009`（`screenshots/01-02-about-panel.png.b64`）。
- 设置 → 应用：**BLOCKED**——本会话 `ms-settings:appsfeatures` 未出现可附着窗口；改用注册表（设置读取的同一数据源）：当时存在 `HKCU\...\Uninstall\Maestro Spike Harness I0.1-009`，`DisplayVersion=0.1.0`、`InstallLocation="C:\Users\xuesh\AppData\Local\Maestro Spike Harness I0.1-009"`、`Publisher=maestro`（与 YAML 预期“未知/空”不同，据实记录）。

安装包/产物哈希对账见下节。

## 场景 02 — manifest 加载与场景运行（AC-02）— **FAIL**

- Spike root：`\\?\C:\Users\xuesh\.maestro\worktrees\maestro-i0.1-009\docs\spikes\i0.1`，resolution source `env (MAESTRO_SPIKE_ROOT)`。
- `Choose manifest…` 走真实文件对话框，加载 `…\client-harness\client-scenario.yaml` 成功：`loaded TASK-I0.1-009 · 4 scenario(s)`，表格恰 4 行且 `AC-01..04` 一一对应（`screenshots/02-05-manifest-loaded.png.b64`）。
- **关键缺陷**：页面红条 `…TASK-I0.1-009\adapter.json: TASK-I0.1-009: operations[1].executable: NOT_ALLOWED_FOR_READ`，`Registered adapters: TASK-I0.1-001`（009 未注册）。根因：`adapter.json` 的 `manifest_snapshot`（read_text_file）写了 `"executable": null`，而 `src/lib/discovery.ts:183` 对 read_text_file 只要 `executable !== undefined` 即抛 `NOT_ALLOWED_FOR_READ`。→ 009 场景不可运行。
- Run 场景 02：`ADAPTER_UNAVAILABLE: TASK-I0.1-009 — no scenario adapter is registered…`，`error=ADAPTER_UNAVAILABLE: TASK-I0.1-009`，resolution 非 PASS（`screenshots/02-07-result-panel.png.b64`）。**未得到**要求的真实 `--print-build-info` + `exit_code=0` + `HARNESS_OBSERVED`。
- Daemon：`Kill Daemon` → `STOPPED`、reason=`process 28880 is not alive; last heartbeat at 2026-12-05T18:39:08Z`（`02-01`）。`Start Daemon` → 日志连拉 pid 22376、40768 后即退出，UI 仍 `STOPPED`、pid 仍 28880（`02-02`）。**重启失败**。
- 002 fixture：Run 后 `ADAPTER_UNAVAILABLE: TASK-I0.1-002 …`（正确，未伪造 PASS）（`02-08`）。
- 非法 manifest：`MANIFEST_INVALID at scenarios[0].ui_steps` + `scenarios[0].ui_steps must be an array with at least 1 item(s)`（`02-09`）。
- 不存在路径（I0.1-099）：**BLOCKED**——Windows 文件对话框拒绝不存在路径（`路径不存在。请检查路径是否正确，然后重试`），路径从未进入应用，故 `MANIFEST_NOT_FOUND` 无法经 GUI picker 触发（`02-10a-missing-path-typed.png`）。
- 日志：4016 字符、`correlation_id=` ×38、含 `<redacted>`、无 `C:\Users\` 明文、无 token/password/api_key、无 “redaction violation” 红条（`02-11-logs-redacted.png`）。`Clear loaded manifest`/`Hide logs` 已执行（`02-12`）。

## 场景 03 — 构建身份绑定 + macOS 回归（AC-03）— **FAIL**

- Client Gate binding：输入 `fd13cc93a3381b4abdab53bd023f243d7a4f46e0`，`Check binding` → **MATCH — build fd13cc9… vs expected fd13cc9…**（`03-05-client-gate-binding.png`）。
- `Run platform self-test`（`03-02-self-test.png`）：
  - `process_liveness: PASS` — `alive_pid=20880 alive=true; dead_pid=1272 alive=false`（含拒绝路径）
  - `parent_watchdog: FAIL` — `parent_pid=40240 alive=false`（**环境**：由一次性 PowerShell 拉起，父进程已退出；开始菜单/explorer 启动应为活父进程）
  - `data_dir: PASS` — `C:\Users\xuesh\AppData\Roaming\com.maestro.spike.i0.1-009`
  - `atomic_replace: PASS` — `seqs=[1, 2] final={"seq":2}`
- **`Refresh provenance` → `PROVENANCE_NOT_FOUND: Command porting_provenance not found`**（`03-03-provenance.png`）。`Refresh regression status` → `REGRESSION_STATUS_NOT_FOUND: Command macos_regression_status not found`（`03-05` 红条）。根因：前端 `src/lib/tauriHost.ts:97-98` invoke `porting_provenance` / `macos_regression_status`，而 Rust 注册名为 `porting_provenance_command` / `macos_regression_status_command`（`src-tauri/src/porting.rs:157,162`）。→ baseline `e48b655`、diff 退出码、001 tree sha、attestation 均**无法显示**。
- macOS regression：显示 `UNSUPPORTED — machine A has not dispatched…`，重复刷新仍 `UNSUPPORTED`（未伪造 PASS），但该文本为前端兜底常量（后端命令失败导致），不能计为后端真实结果。ADR 磁盘内容：`Status: Draft`、macOS e2e `UNSUPPORTED`、`evidence/macos-regression/` 空。
- `Open ADR` → `open_adr failed: explorer.exe exited with ExitStatus(5)`（宿主 shell 拒绝，环境）。
- 记录路径：执行路径 `…\Local\Maestro Spike Harness I0.1-009\maestro-spike-harness.exe`；数据目录 `…\Roaming\com.maestro.spike.i0.1-009`；WebView2 缓存 `…\Local\com.maestro.spike.i0.1-009\EBWebView`。

## 场景 04 — 卸载闭环（AC-04）— **PASS**

（按编排方指令，本 AC-04 客户端场景执行“真实卸载闭环”；YAML 中的 Scenario Loader “Export evidence bundle” 导出流程 **NOT_TESTED**。）

- `uninstall.ps1` 首次：exit 0；`%LOCALAPPDATA%\Maestro Spike Harness I0.1-009` 目录消失；HKCU `Uninstall\Maestro Spike Harness I0.1-009` 项消失；无残留进程（`logs/uninstall.log`）。
- 设置 → 应用列表：**BLOCKED**（同 01，Settings 窗口不可附着）；以注册表项已被删除为准（设置读取的同一来源）。
- 二次运行 `uninstall.ps1`：输出 `not installed (no HKCU Uninstall entry for Maestro Spike Harness I0.1-009)`，exit 0（幂等）（`logs/uninstall-idempotent.log`）。

---

## 构建身份对账

| 项 | 值 |
|---|---|
| PR head / tested_commit_sha | `fd13cc93a3381b4abdab53bd023f243d7a4f46e0` |
| installer sha256 | `5c78d1fdc6d0fe966cb209cda2dcf1dd0d72da3cd2e96361a87c83a5ef1bdd22`（3372339 B） |
| build release exe sha256 | `e3128504de4e8c99b5ea18d820318d6ac5ca63424b3182ff77bad561fef0a505`（4704256 B） |
| installed exe sha256（实测） | `1cdfa74c08d30234d1ab1e6388df1542d053f69ab78f03c78f08663d7fd86fad`（4704256 B） |
| installed --print-build-info git_sha | `fd13cc93a3381b4abdab53bd023f243d7a4f46e0`（== head） |
| binding | **MATCH** |

`installed_exe_sha256` 与 build 值**不相等**，但仅差 **3 字节**（offset 4432524–4432526）：build exe 内嵌的 `…TAURI_BUNDLE_TYPE_VAR_UNK` 在安装副本中被 bundler 改写为 `…TAURI_BUNDLE_TYPE_VAR_NSS`（NSIS）。文件长度一致、`--print-build-info` 的 `git_sha` 与 build 完全一致，属打包器自身的 bundle-type 标记替换，非内容/身份不一致。按 D-10 不做“等同”改写，特此据实标注。

## 未执行/受阻项

- SmartScreen：**NOT_TRIGGERED**（静默 `/S` 安装）。
- 设置 → 应用列表（安装存在性 / 卸载后消失）：**BLOCKED**（本会话无法附着 Settings 窗口）；已用注册表等价证据。
- 场景 02 `MANIFEST_NOT_FOUND`：**BLOCKED**（OS 文件对话框拒绝不存在路径）。
- `Open ADR`：FAIL/环境（explorer.exe exit 5）。
- YAML Scenario-Loader “Export evidence bundle” 导出：**NOT_TESTED**（编排方将 AC-04 定义为卸载闭环）。
- macOS e2e：**UNSUPPORTED**。

## 证据清单

- `run-metadata.json`
- `screenshots/`：`01-01-main-window.png`、`01-02-about-panel.png`、`02-01-daemon-stopped.png`、`02-02-daemon-restarted.png`、`02-03-scenario-loader-rejection.png`、`02-04-manifest-dialog-typed.png`、`02-05-manifest-loaded.png`、`02-06-run-scenario-02.png`、`02-07-result-panel.png`、`02-08-002-fixture-run.png`、`02-09-invalid-manifest.png`、`02-10-manifest-not-found.png`、`02-10a-missing-path-typed.png`、`02-11-logs-redacted.png`、`02-12-cleared.png`、`03-01-platform-page.png`、`03-02-self-test.png`、`03-03-provenance.png`、`03-04-regression-refresh.png`、`03-05-client-gate-binding.png`
- `logs/`：`install.log`、`preclean-uninstall-old-b479bb7.log`、`uninstall.log`、`uninstall-idempotent.log`、`print-build-info.log`

## 一句话

AC-01 通过（带本机 WebView2 沙箱环境 caveat）；AC-02、AC-03 **失败**（009 adapter.json 被拒 + 前端/Rust 命令名不一致）；AC-04（卸载闭环）通过；macOS 回归 UNSUPPORTED。需 Fix Implementer 修复后再以新 Head 重跑完整客户端 Gate。
