# VERIFIER REPORT — TASK-I0.1-009（独立 Client Operation Verifier，第 2 轮 / head `cb77792`）

- run-id: `round-20261205T191642Z`
- 被验证 head: `cb7779298a6942fe4c9fb4893aea5b214cf06b14`（`cb77792`），上一轮为 `fd13cc9`（其证据 `round-20261205T182342Z/` 原样保留、未改动）
- 验证者角色: 独立 `client_operation_verifier`，未参与实现、未重建安装包
- 主机: Windows 11 家庭版 10.0.26200 x64（AMD64），WebView2 158.0.4370.61
- 安装包: `…\client-harness\src-tauri\target\release\bundle\nsis\Maestro Spike Harness I0.1-009_0.1.0_x64-setup.exe`，sha256 `59b1e4fbff20d0b008b62368d91c1cf211d7f1301c8e55cc19279a729d638ab4`，3 373 720 B
- 证据目录: `docs/spikes/i0.1/TASK-I0.1-009/evidence/verifier/round-20261205T191642Z/`


> Screenshots are committed as base64 **text** (`<name>.png.b64`) because
> `docs/tests/test_doc_encoding.py` strict-decodes every file under `docs/`.
> `evidence/verifier/screenshots-manifest.json` records the byte length and
> SHA-256 of each original PNG, and `client-harness/scripts/decode_screenshots.py`
> rebuilds them byte-identically (verified: 42/42). Any `screenshots/x.png`
> reference below therefore names a file committed as `screenshots/x.png.b64`.

## 结论总览

| 场景 | AC | 结论 | 关键观察 |
|---|---|---|---|
| CLIENT-TASK-I0.1-009-01 | AC-01 | **PASS（带本机环境 caveat）** | 先真实卸载旧装（目录/HKCU 清零）再装 `59b1e4fb…`；`Build: 0.1.0 (cb77792)`、bundle id、About `git_sha=cb7779…` 全部正确；SmartScreen **NOT_TRIGGERED**（`/S` 静默）。本机默认启动仍白屏（无 renderer 进程），UI 交互在 `--no-sandbox` 变通下完成。 |
| CLIENT-TASK-I0.1-009-02 | AC-02 | **PASS（1 个 BLOCKED 子项）** | 009 adapter 注册成功（rejected:0）；Run 02 = `HARNESS_OBSERVED` + 真实 `--print-build-info` JSON + `exit=0`；002 fixture=`ADAPTER_UNAVAILABLE`；非法 manifest=`MANIFEST_INVALID at scenarios[0].ui_steps`；Daemon Kill→STOPPED、Start→新 pid RUNNING；日志 200 行全含 `correlation_id=`、无 `C:\Users\` 明文。**⑥ MANIFEST_NOT_FOUND BLOCKED**：OS 文件对话框自行拒绝不存在文件。 |
| CLIENT-TASK-I0.1-009-03 | AC-03 | **PASS** | 自检四项全 PASS 且带真实值（含 `dead_pid alive=false`、`state=PARENT_ALIVE`）；provenance `baseline=e48b655…`、`diff exit 0 (files: 0)`、tree sha、attestation 全真实；regression 由后端返回真实 `UNSUPPORTED`；binding **MATCH**。 |
| CLIENT-TASK-I0.1-009-04 | AC-04 | **PASS** | 真实卸载 exit 0：目录、HKCU Uninstall 项、开始菜单快捷方式均消失，0 残留进程；二次运行输出 `not installed …` exit 0（幂等）。 |

macOS 端到端回归：**UNSUPPORTED**（本机无 macOS；`evidence/macos-regression/` 为空，未伪造 PASS）。

## 环境 caveat（必须先声明）

本机默认启动（不加任何 WebView2 参数）窗口内容区为**纯白**：WebView2 进程树只有 `crashpad-handler / gpu-process / utility`，**没有 `--type=renderer`**（`screenshots/01-04-default-launch-blank.png.b64`，`logs/default-launch-chrome-debug.log`）。以宿主级环境变量

```
WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = "--no-sandbox --remote-debugging-port=9222"
```

启动后 UI 完整渲染且可交互，本报告**所有** UI 交互均在该变通下完成。**安装包未被改动**（校验 sha256 = `59b1e4fb…` 后再安装），属本机 WebView2 渲染沙箱限制，不是产品改动；与上一轮 `fd13cc9` 记录的 caveat 相同。

## 场景 01 — 安装与首次启动（AC-01）

前置：先 `uninstall.ps1` 真实卸载机器上的旧安装 → exit 0、`%LOCALAPPDATA%\Maestro Spike Harness I0.1-009` 消失、HKCU 项消失、0 残留进程（`logs/preclean-uninstall.log`），使"首次安装"语义成立。

- 真实安装：`install.ps1` exit 0；打印 `sha256(installer)=59b1e4fbff20d0b008b62368d91c1cf211d7f1301c8e55cc19279a729d638ab4`、`bundle_id: com.maestro.spike.i0.1-009`、`build_fingerprint.git_sha=cb7779298a6942fe4c9fb4893aea5b214cf06b14`（`logs/install.log`；复装一次 `logs/install-run2.log` 结果一致）。
- **SmartScreen：NOT_TRIGGERED**——`install.ps1` 用 NSIS `/S` 静默安装，未出现"Windows 已保护你的电脑"，故**不记为"已允许"**。
- 窗口标题：`Maestro Spike Harness — TASK-I0.1-009`（`Get-Process MainWindowTitle` 与状态条同文）。
- Build 徽标：`Build: 0.1.0 (cb77792)`；bundle id `com.maestro.spike.i0.1-009`（`screenshots/01-01-main-window.png.b64`）。
- About：`version 0.1.0` / `git_sha cb7779298a6942fe4c9fb4893aea5b214cf06b14` / `bundle_id com.maestro.spike.i0.1-009` / `built_at_utc 2026-12-06T03:09:43+08:00` / `executable_path …\Local\Maestro Spike Harness I0.1-009\maestro-spike-harness.exe` / `data_dir …\Roaming\com.maestro.spike.i0.1-009`（`screenshots/01-02-about-panel.png.b64`，`logs/about-panel.txt`）。
- 安装目录 exe 版本信息：`ProductName=Maestro Spike Harness I0.1-009`、`FileVersion=0.1.0`、`ProductVersion=0.1.0`、`CompanyName=maestro`。
- 开始菜单：`%APPDATA%\Microsoft\Windows\Start Menu\Programs\Maestro Spike Harness I0.1-009.lnk` 存在（卸载后消失）。
- 设置 → 应用：**PARTIAL/BLOCKED**——`设置` 窗口能打开（ApplicationFrameHost，标题"设置"），但其内容在本会话无法程序化读取；以设置读取的同一数据源（HKCU Uninstall 项 + 开始菜单快捷方式）确认存在/消失。`Publisher=maestro`（YAML 期望"未知/空"，据实记录，非 FAIL 依据）。
- 默认启动：白屏（见 caveat）。

## 场景 02 — Manifest 加载与场景运行（AC-02）

- Daemon（Diagnostics 五字段）：`state=RUNNING`、`pid=17020`、`started_at_utc=2026-12-05T19:33:49Z`、`heartbeat age=964 ms`、`reason=heartbeat fresh (964 ms old)`、`heartbeat.json=%APPDATA%\com.maestro.spike.i0.1-009\heartbeat.json`（`logs/daemon-before-kill.txt`）。
- `Kill Daemon` → `STOPPED`，保留最后心跳与 `reason=process 17020 is not alive; last heartbeat at …`（`screenshots/02-01-daemon-stopped.png.b64`）。
- `Start Daemon` → `RUNNING`，**新 pid**（pass A `27876→36328`，pass B `17020→6004`），心跳持续前进（日志 `heartbeat seq=581…606`）。→ **Start 不再"拉起即死"**。
- Spike root：pass A 经真实文件夹对话框选择 `\\?\C:\…\docs\spikes\i0.1`，`resolution source: explicit (chosen now, saved for the next start)`（`screenshots/02-04-spike-root-set.png.b64`）；pass B 自动 `saved (last choice, app config dir)`（`screenshots/02-03-loader-initial.png.b64`）。
- `Choose manifest…` 走真实文件对话框加载 `…\client-harness\client-scenario.yaml`：`loaded TASK-I0.1-009 · 4 scenario(s)`，表格恰 4 行 `AC-01..AC-04` 一一对应（`screenshots/02-05-manifest-loaded.png.b64`）。
- 适配器注册：`Registered adapters: TASK-I0.1-001, TASK-I0.1-009`、`Discovery: TASK-I0.1-009 registered · rejected: 0 · skipped dirs: 1`，**无红色拒绝条**。
- **Run 场景 02**：状态 `HARNESS_OBSERVED+HUMAN`，Result 面板四段齐全
  - `actual`: `kind=binary_fingerprint | command=\\?\C:\…\client-harness\src-tauri\target\release\maestro-spike-harness.exe --print-build-info | exit=0 | bytes=185 | truncated=false | stdout={"built_at_utc":"2026-12-06T03:09:43+08:00","git_sha":"cb7779298a6942fe4c9fb4893aea5b214cf06b14","git_sha_short":"cb77792","product":"Maestro Spike Harness I0.1-009","version":"0.1.0"}`
  - `error: —`；`resolution: HARNESS_OBSERVED — not a client PASS; the client report owns PASS.`（非绿色徽标）
  - （`screenshots/02-06-run-scenario-02.png.b64`，`logs/ui-08-run-02.txt`）
- 002 fixture Run：`ADAPTER_UNAVAILABLE — … TASK-I0.1-002 … The scenario was not executed.`（`screenshots/02-08-002-fixture-run.png.b64`）。
- 非法 manifest：`MANIFEST_INVALID at scenarios[0].ui_steps: scenarios[0].ui_steps must be an array with at least 1 item(s)`，红色错误条（`screenshots/02-09-invalid-manifest.png.b64`）。
- **MANIFEST_NOT_FOUND：BLOCKED**。按修复说明在**已存在目录** `…\TASK-I0.1-009\client-harness` 的文件名框输入 `no-such-manifest.yaml` 并点"打开"，**Windows 文件对话框自己**弹出：`no-such-manifest.yaml 找不到文件。请检查文件名是否正确，然后重试。`（`screenshots/02-10a-missing-path-typed.png.b64`、`02-10b-os-refuses-nonexistent-file.png`）。路径从未进入应用，应用未崩溃；该步在本机无法经 GUI picker 触发（OS 层限制，非产品缺陷 —— 但修复点 4 声明的行为**未实现**）。
- 日志：200 行，**200 行全含 `correlation_id=`**，`C:\Users\` 明文 0 处，`<redacted>` 6 处，无 token/password/api_key，无 "redaction violation" 红条（`screenshots/02-11-logs-redacted.png.b64`，`logs/02-logs-panel.txt`）。
- `Hide logs` → `Log panel hidden.`；`Clear loaded manifest` → 表格/结果清空（`screenshots/02-12-cleared.png.b64`）。

## 场景 03 — 单测/平台抽象与 macOS 回归（AC-03）

- `Run platform self-test`（`screenshots/03-02-self-test.png.b64`）：
  - `process_liveness: PASS` — `alive_pid=41832 alive=true; dead_pid=10356 alive=false`（含拒绝路径；pass A：28920 / 36736）
  - `parent_watchdog: PASS` — `parent_pid=8752 alive=true state=PARENT_ALIVE`（pass A：`20656 PARENT_ALIVE`）
  - `data_dir: PASS` — `C:\Users\xuesh\AppData\Roaming\com.maestro.spike.i0.1-009`
  - `atomic_replace: PASS` — `seqs=[1, 2] final={"seq":2}`
- `Refresh provenance`（`screenshots/03-03-provenance.png.b64`）：
  - `baseline = e48b655d0e1896ac1a230d44e3c332c6b0d24a1d`
  - `001 git diff exit = 0 (files: 0)`
  - `001 tree sha = f1042d8e387456b3e3201bcb265101594e527333`
  - `attestation = docs/spikes/i0.1/TASK-I0.1-009/evidence/zero-diff-attestation.txt`
  - 无 `PROVENANCE_NOT_FOUND` 红条 → 前后端命令名已一致
- `Refresh regression status`（`screenshots/03-04-regression-refresh.png.b64`）：仍为 `UNSUPPORTED — machine A has not dispatched an independent Client Operation Verifier on this PR head SHA; maintainer approval required (card AC-03)`，并带 `Dispatcher: machine A Orchestrator → … evidence/macos-regression/<run-id>/index.json`；该文案为**后端**返回（旧前端兜底为 "independent verifier on this PR head SHA"），重复刷新无红条、未变 PASS。
- `Client Gate binding`：输入 `cb7779298a6942fe4c9fb4893aea5b214cf06b14` → `Check binding` = **MATCH — build cb7779… vs expected cb7779…**（`screenshots/03-05-client-gate-binding.png.b64`）。
- `Open ADR`：成功，`opened: \\?\C:\…\Local\Maestro Spike Harness I0.1-009\adr\ADR-009-cross-platform-harness.md`，无红条（上一轮的 `explorer.exe exit 5` 未复现）。
- ADR 磁盘一致：`ADR-009 Status: Draft`；矩阵 `adr/platform-behavior-matrix-windows.yaml` 的 `parent_watchdog_pid_reuse / argv_identity / code_signing / machine_level_install / macos_e2e_regression` 均为 `UNSUPPORTED`，与页面一致；`evidence/macos-regression/` 为空。
- 辅助证据：`git diff --name-only e48b655d0e1896ac1a230d44e3c332c6b0d24a1d -- docs/spikes/i0.1/TASK-I0.1-001` 输出 0 个文件、退出码 0，与 UI 的 `diff exit 0 (files: 0)` 吻合。

## 场景 04 — 卸载闭环（AC-04）

（依编排方定义，AC-04 客户端场景按"真实卸载闭环"执行；YAML 的 Scenario-Loader "Export evidence bundle" 导出流程 **NOT_TESTED**。）

- 退出：经应用自身 `quit_app` IPC 退出（无活动任务，等价托盘 → Quit），0 残留进程。
- `uninstall.ps1` 首次：exit 0；`%LOCALAPPDATA%\Maestro Spike Harness I0.1-009` 目录消失；HKCU `Uninstall\Maestro Spike Harness I0.1-009` 消失；开始菜单 `.lnk` 消失；0 残留进程（`logs/uninstall.log`）。
- 二次运行：`not installed (no HKCU Uninstall entry for Maestro Spike Harness I0.1-009)`，exit 0（幂等）（`logs/uninstall-idempotent.log`）。
- `%APPDATA%\com.maestro.spike.i0.1-009` 内 `harness.log` / `heartbeat.json` 的**脱敏副本**已保存到 `logs/harness-log-redacted.txt` / `logs/heartbeat-redacted.json`；该目录本身**未删除**（位于工作区外，未获明确授权不做删除，交由维护者清理）。

## 构建身份对账

| 项 | 值 | 判定 |
|---|---|---|
| PR head / tested_commit_sha | `cb7779298a6942fe4c9fb4893aea5b214cf06b14` | — |
| installer sha256 | `59b1e4fbff20d0b008b62368d91c1cf211d7f1301c8e55cc19279a729d638ab4`（3 373 720 B） | == 委派值 ✓ |
| build release exe sha256 | `31257e3c3f9f5964379565db3177974d0147eb2ef55bf627fc3c99662d5ae096`（4 706 816 B） | == 委派值 ✓ |
| installed exe sha256（实测） | `46ba55b0ae1bf240ee1fe8319d60bb82218509907cc105de9b6171677faac1a5`（4 706 816 B） | 与 build 差 **3 字节** |
| installed `--print-build-info` git_sha | `cb7779298a6942fe4c9fb4893aea5b214cf06b14` | == head ✓ |
| installed exe 差异说明 | 仅 offset 4434747–4434749 三字节：`TAURI_BUNDLE_TYPE_VAR_UNK` → `_NSS`（NSIS 打包器替换），长度一致，身份由 `--print-build-info` 证明 | 非身份不一致 |
| Git SHA 与 build 绑定 | `build.git_sha` = `installed.git_sha` = `About.git_sha` = PR head | ✓ |
| Client Gate binding | **MATCH**（build `cb7779…` vs expected `cb7779…`） | ✓ |

## 五个修复点逐条判定

| # | 修复内容 | 判定 | 证据 |
|---|---|---|---|
| 1 | `adapter.json` 的 `manifest_snapshot` `executable:null` 视为省略；**AC-02 改绑 `harness_fingerprint`** | **已验证生效** | `Registered adapters: TASK-I0.1-001, TASK-I0.1-009`、`rejected: 0`；Run 02 → `HARNESS_OBSERVED` + 真实 `--print-build-info` JSON + `exit=0`（`screenshots/02-06-run-scenario-02.png.b64`、`logs/ui-08-run-02.txt`） |
| 2 | 前端 `porting_provenance` / `macos_regression_status` 与 Rust 注册名对齐 | **已验证生效** | `Refresh provenance` 显示 `baseline e48b655…`、`diff exit 0 (files: 0)`、`tree sha f1042d8e…`、attestation 路径；`Refresh regression status` 返回后端 `UNSUPPORTED` 文案；二者均无红条（`screenshots/03-03/03-04`、`logs/ui-16/17`） |
| 3 | `Start Daemon` 拉起即死 | **已验证生效** | Kill→STOPPED 保留心跳/reason；Start→RUNNING 且 **pid 变化**（27876→36328、17020→6004），心跳持续（`screenshots/02-01/02-02`） |
| 4 | `MANIFEST_NOT_FOUND` 改为"已存在目录 + 不存在文件名" | **未生效（本机 OS 层限制）** | 文件对话框自行拒绝：`no-such-manifest.yaml 找不到文件。…`，路径未进入应用（`screenshots/02-10a`、`02-10b`）→ 该步仍 **BLOCKED** |
| 5 | `parent_watchdog` 在正常 PowerShell 启动下报 `PARENT_ALIVE` | **已验证生效** | `parent_watchdog: PASS — parent_pid=8752 alive=true state=PARENT_ALIVE`（pass A 为 `20656 PARENT_ALIVE`）（`logs/ui-15-self-test.txt`） |

## 未执行 / 受阻项

- SmartScreen：**NOT_TRIGGERED**（静默 `/S`，未记为已允许）。
- 设置 → 应用 列表的直接视觉核对：**BLOCKED**（`设置` 窗口不可程序化读取），以 HKCU/开始菜单等价证据代替。
- 场景 02 ⑥ `MANIFEST_NOT_FOUND`：**BLOCKED**（OS 文件对话框拒绝不存在文件，含"已存在目录 + 不存在文件名"这一新写法）。
- 场景 04 的 Scenario-Loader "Export evidence bundle" 导出：**NOT_TESTED**（编排方将 AC-04 定义为卸载闭环）。
- 默认（开始菜单等价）启动白屏：**环境 caveat**，`--no-sandbox` 变通下完成全部交互。
- macOS 端到端回归：**UNSUPPORTED**。

## 证据文件清单

- `run-metadata.json`
- `screenshots/`（22 个）：`01-01-main-window.png`、`01-02-about-panel.png`、`01-04-default-launch-blank.png`、`02-01-daemon-stopped.png`、`02-02-daemon-restarted.png`、`02-03-loader-initial.png`、`02-04-spike-root-set.png`、`02-05-manifest-loaded.png`、`02-06-run-scenario-02.png`、`02-08-002-fixture-run.png`、`02-09-invalid-manifest.png`、`02-10-manifest-not-found.png`（页面在 BLOCKED 时未变）、`02-10a-missing-path-typed.png`、`02-10b-os-refuses-nonexistent-file.png`、`02-11-logs-redacted.png`、`02-12-cleared.png`、`03-01-platform-page.png`、`03-02-self-test.png`、`03-03-provenance.png`、`03-04-regression-refresh.png`、`03-05-client-gate-binding.png`、`03-06-platform-full.png`
- `logs/`（26 个）：`preclean-uninstall.log`、`install.log`、`install-run2.log`、`uninstall.log`、`uninstall-idempotent.log`、`harness-log-redacted.txt`、`heartbeat-redacted.json`、`default-launch-chrome-debug.log`、`about-panel.txt`、`daemon-before-kill.txt`、`02-logs-panel.txt`、`ui-01…ui-19` 各步页面文本快照

## 一句话

**AC-01 通过（带本机 WebView2 白屏 caveat，安装包未改动）；AC-02 实质通过但 ⑥ MANIFEST_NOT_FOUND 因 OS 文件对话框拒绝不存在文件而 BLOCKED（修复点 4 未生效）；AC-03 通过（自检四项真实 PASS、provenance/diff/tree/attestation 真值、regression 后端 UNSUPPORTED、binding MATCH）；AC-04 卸载闭环通过；macOS 回归 UNSUPPORTED。**
