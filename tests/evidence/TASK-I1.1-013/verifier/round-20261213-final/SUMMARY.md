# G-CLIENT Independent Client Operation Verifier — TASK-I1.1-013 — round 20261213

## Verdict: **FAIL**（5 条冻结场景 0/5 通过；阻断缺陷已定位并附 GUI 存证）

全部 5 条冻结场景在本轮于 PR Head `8e35dd4f104571939fcb41a904bbb96a9523b0be` 构建的真实
Maestro Desktop Client 上逐条执行（AXUIElement 读取、AXPress 真实控件、应用自身 Edit 菜单、
`screencapture`）。**共 28 步：3 PASS / 25 FAIL**（`logs/scenario-steps.ndjson`：6+5+6+5+6）。
未修改任何仓库源码、未提交/合并任何内容；`git rev-parse HEAD` 会话前后均为
`8e35dd4f104571939fcb41a904bbb96a9523b0be`。

## 阻断缺陷（判 FAIL 的根因）

1. **cli.scan 被 Tauri ACL 拒绝 — 真实 GUI 中点击唯一发现控件即失败（7/7 次复现）。**
   在 Discovery 区块点击 `Run cli.scan`，GUI 自身渲染的错误响应（`Last cli.scan response`
   pre 原文，AX 读回）恒为：
   `{"code":"IPC_ERROR","message":"Command cli.scan not allowed by ACL","retryable":true,"correlation_id":"…"}`
   7 次点击分布：S01×2、S02×1、S03×1、S04×3、S05×1，每次 correlation_id 不同
   （snapshot-`S01-02-scan-poll.json`、`S02-01-scan-poll.json`、`S03-01-scan-poll.json`、
   `S04-0{1,3,4}-scan-scan-poll.json`、`S05-01-scan-poll.json`）。
   源码只读核对（仅用于报告根因）：`src-tauri/desktop/capabilities/system-ipc.json` 仍只放行
   8 条权限（…allow-event-replay），缺 `allow-cli-scan` / `allow-cli-list` /
   `allow-agent-client-list` —— **WP-04 的放行面 8→11 未完成**。
2. **冻结场景要求的 Client Discovery 区块不存在。** 本 head 的 Diagnostics 只有极简
   `Discovery (diagnostics)` 区块（aria-label 实测）：1 个按钮 `Run cli.scan` + 1 个
   `Last cli.scan response` pre。AX 盘点（`snapshot-S01-02-before-scan.json`
   `discovery_ui_inventory`）：**AXTextField=0、AXCheckBox=0、AXRadioButton=0、AXTable=0、
   AXPopUpButton=0**。Scan mode 选择、Extra scan root 输入框、Scan clients 按钮、
   Provider outcomes / Agent clients / CLI installations 三张表、Scan ID / Scan state /
   CLI discovered / Agent clients discovered / Unclassified candidates / Provider failures
   计数字段、Refresh clients / Refresh CLI list 按钮、Include missing 勾选全部缺失 ——
   **WP-05 未完成**。因此 S02–S05 的 Extra scan root 夹具（/tmp/maestro-013-fixture、
   -denied、-depth）永远无法通过 GUI 输入给客户端。
3. 观察项（非判分项）：daemon 在会话中出现一次 `DISCONNECTED (connect_refused → heartbeat_stale)`
   后被后续 `Start / Reconnect` 重新拉起（inst-17d8f→inst-2c9→inst-461）；ACL 错误在 daemon
   RUNNING 与重启后均稳定复现，与该现象无关。

## Identity / environment

| Field | Value |
|---|---|
| tested_commit_sha | `8e35dd4f104571939fcb41a904bbb96a9523b0be`（== `git rev-parse HEAD` 会话前后一致，`logs/tested-commit.txt`） |
| Client binary | `src-tauri/desktop/target/release/maestro-desktop`，本会话自该 head 重建：`pnpm --dir src build` rc=0（`logs/frontend-build.log`），`cargo build --release` rc=0（`logs/build-exact-head.log`）；sha256 `45f79d423cb8beeb1480f74163a0936361e25d83e5aafb6291903a7d12f8e6de`，14,508,224 bytes（`logs/build-identity.txt`） |
| GUI Build & Runtime（AX 读回，`logs/snapshot-S01-01-identity.json`、`screenshots/S01-01-identity.png`） | App `maestro-desktop`；Version `0.1.0`；Build Channel `stable`；**Build ID `6b1d8aa7-8e35dd4`**；**Commit `8e35dd4f104571939fcb41a904bbb96a9523b0be`**；**Contract Version `1.6.0`**；Data Source `TAURI_IPC_REAL`；Mock Mode `DISABLED` |
| 前置条件 | DB 通过 GUI `Create / Migrate` 至 Schema `1.4.0` / DB State `READY`；daemon RUNNING（inst-17d8f pid 97679）后再执行场景 |
| OS / arch / runtime | macOS 26.6.2 (25G83)，x86_64，Darwin 25.6.0；原生 Tauri v2 / WKWebView |
| tester_session_id | `GC-CLIENT-I11013-20261213T015413Z-…`（`tester-session-id.txt`） |
| Session start / end (UTC) | `2026-12-12T17:53:…Z`（`logs/session-start-utc.txt`）/ `2026-12-12T18:03:43Z`（`logs/session-end-utc.txt`） |
| GUI automation | `scripts/axgui.swift` → `/tmp/axgui013`（sha256 `577cc08e13b9a08a54561528db9bb99e83245fdab6bc1d3a1da9ff378d2f5f5a`）；驱动 `scripts/gx013.py`；场景驱动 `scripts/run01.py`、`scripts/run02to05.py`、`scripts/launch_client.py` |
| 输入法限制 | CGEventPost/键盘 TCC 阻断；数值输入用 pbcopy + AXFocused + 应用自身 Edit ▸ Select All/Paste（同 006 方法）。本轮场景实际无需向任何输入框键入 —— Extra scan root 输入框不存在 |

## 逐步骤结果（完整记录见 `logs/scenario-steps.ndjson` 与 `logs/scenario-summary.json`）

### CLIENT-TASK-I1.1-013-01 — 三平台 Provider 可独立运行（AC-01）— **FAIL**（1/6）

| Step | GUI 动作 | 预期 | 实际 | 结果 |
|---|---|---|---|---|
| S01-01 | 读 Build & Runtime | Commit==head、1.6.0、TAURI_IPC_REAL、DISABLED | 全部吻合；Build ID `6b1d8aa7-8e35dd4`（`S01-01-identity.png`） | PASS |
| S01-02 | 冻结：Scan mode=full + Extra scan root 留空 + 点击 Scan clients | Scan ID=S1、Scan state、三个计数 | **FAIL**：无 Scan mode 控件、无 Extra scan root 输入框、无 "Scan clients" 按钮（控件仅 `Run cli.scan`）；点击后 GUI 渲染 ACL 错误 `IPC_ERROR: Command cli.scan not allowed by ACL`；无任何 Scan ID/state/计数字段可读 | FAIL |
| S01-03 | 读 Provider outcomes 表三行 | macos/windows/linux 三行独立，非适用行为 PROVIDER_NOT_APPLICABLE_ON_HOST | **FAIL**：表不存在（AXTable=0）；GUI 可读替代证据 provider_failures 也无法获得——响应本身是 ACL 错误 | FAIL |
| S01-04 | After cursor=0、limit=50、点击 Replay events | 1×cli.scan.started、3×cli.scan.progress（payload 各带 provider 与 outcome）、1×cli.scan.completed | Replay 本身成功（50 行渲染，`S01-04-replay.png`），但事件日志中 **不存在任何 cli.scan.* 事件**（page1 为 1…1645 的旧事件；扫描从未发生） | FAIL |
| S01-05 | 对账 completed discovered_count/failed_count 与 UI 计数 | 三方可对账 | **FAIL**：无任何计数字段渲染 | FAIL |
| S01-06 | 改 incremental 再扫，S2 行独立、S1 不被覆盖 | 同上 | **FAIL**：无 Scan mode 选择器；再次点击仍返回同一 ACL 错误（`S01-06-scan2-poll.json`） | FAIL |

### CLIENT-TASK-I1.1-013-02 — Doubao desktop / doubao CLI / dbx 分类分离（AC-02）— **FAIL**（0/5）

| Step | 结果 | 阻碍 |
|---|---|---|
| S02-01 | FAIL | 无 Extra scan root 输入 → 夹具 `/tmp/maestro-013-fixture` 无法交给客户端；点击唯一控件得 ACL 错误（`S02-01-scan-fixture.png`） |
| S02-02 | FAIL | Agent clients 表不存在 |
| S02-03 | FAIL | CLI installations 表不存在 |
| S02-04 | FAIL | 同上，三分类无法观测 |
| S02-05 | FAIL | Refresh clients / Refresh CLI list 按钮不存在 |

### CLIENT-TASK-I1.1-013-03 — 未知客户端保留（AC-03）— **FAIL**（0/6）

| Step | 结果 | 阻碍 |
|---|---|---|
| S03-01 | FAIL | 无 Extra scan root 输入；Unclassified candidates 计数字段不存在；点击得 ACL 错误（`S03-01-scan.png`） |
| S03-02 | FAIL | Agent clients 表不存在（some-unknown-agent 行无法定位） |
| S03-03 | FAIL | 同上（SomeUnknownClient.app 行无法定位） |
| S03-04 | FAIL | Last scan response 区块不存在；唯一 raw JSON 为 ACL 错误 |
| S03-05 | FAIL | 重复扫描不可行（每次点击均 ACL 错误） |
| S03-06 | FAIL | Refresh clients 按钮不存在 |

### CLIENT-TASK-I1.1-013-04 — 不读取浏览器 profile/凭证/用户文档（AC-04）— **FAIL**（1/5）

| Step | 结果 | 说明 |
|---|---|---|
| S04-01 | FAIL | 无 Extra scan root 输入 → `/tmp/maestro-013-denied/Google/Chrome/Default` 无法输入；DISCOVERY_PATH_REFUSED 无法经 GUI 观测（`S04-01-denied-chrome.png`，ACL 错误） |
| S04-03 | FAIL | 同上（`.ssh`，`S04-03-denied-ssh.png`） |
| S04-04 | FAIL | 同上（`Documents`，`S04-04-denied-docs.png`） |
| S04-05 | FAIL | provider_failures 表 / 成功响应的 raw JSON 不存在 |
| S04-06 | PASS（仅负向证据） | Replay events 页内无任何 cli.scan.* 事件、无被禁路径文本（因为扫描从未可能发生）；冻结的正向断言（拒绝可经事件观测）无法执行 |

### CLIENT-TASK-I1.1-013-05 — 不递归全盘扫描（AC-05）— **FAIL**（1/6）

| Step | 结果 | 阻碍 |
|---|---|---|
| S05-01 | FAIL | 无 Extra scan root 输入 → `/tmp/maestro-013-depth` 不可达；ACL 错误（`S05-01-scan.png`） |
| S05-02 | FAIL | Agent clients 表不存在（浅层对照/深层候选均无法观测） |
| S05-03 | FAIL | Provider outcomes 表不存在 |
| S05-04 | PASS（仅负向证据） | Replay 页无 cli.scan.progress 行、无全盘根路径；正向断言无法执行 |
| S05-05 | FAIL | 计数字段/表不存在，discovered_count 无法核对 |
| S05-06 | FAIL | Scan state 字段不存在 |

## 判分说明

- 任一场景 ui_steps 未全部 PASS → 场景 FAIL；5/5 场景 FAIL → 本轮 G-CLIENT 判 **FAIL**。
- S04-06 / S05-04 的 PASS 仅为"无泄漏"的负向证据（无扫描发生），不代表冻结正向断言通过；
  已在步骤记录中显式标注。
- 按"任何 FAIL 立即停止并报告"执行：未修改源码、未做任何修复尝试；结果回交 Fix Implementer，
  新 Head SHA 后须重跑完整必需验证矩阵。

## 清理

- GUI `Shutdown Daemon` → STOPPED（reason=shutdown_completed），6 s 后无 `--daemon` 进程
  （`logs/snapshot-cleanup-after-6s.json`、`logs/proctable-final.json`：`maestro_daemons: []`）。
- `/tmp/maestro-013-fixture`、`/tmp/maestro-013-denied`、`/tmp/maestro-013-depth` 已删除。
- 共享运行时 DB（`~/Library/Application Support/local.maestro.desktop`，006 起既有）未删除；
  本轮未为其创建任何新 profile。仓库内文件零改动。

## 存证（全部位于 `tests/evidence/TASK-I1.1-013/verifier/round-20261213-final/`）

- 报告/会话：`SUMMARY.md`、`result.json`、`tester-session-id.txt`、`logs/tested-commit.txt`、
  `logs/session-start-utc.txt`、`logs/session-end-utc.txt`、`logs/actions.log`、
  `logs/scenario-steps.ndjson`（28 步）、`logs/scenario-summary.json`。
- 构建：`logs/frontend-build.log`、`logs/build-exact-head.log`、`logs/build-identity.txt`。
- GUI 快照：`logs/snapshot-*.json`（每步完整 AX 字段/控件盘点/原始 JSON）。
- 截图：`screenshots/S01-01-identity.png` … `S05-06-check.png`（29 张）。
- 日志：`logs/client-stdout.raw.log` 与 `logs/client-stdout.sanitized.log`、
  `logs/client-stderr.sanitized.log`、`logs/daemon-stdout.sanitized.log`；
  脱敏与密钥扫描 `logs/secret-scan.json`：96 files、hits=0、absolute_paths_left=0、verdict=PASS。
- 脚本：`scripts/axgui.swift`、`gx013.py`、`run01.py`、`run02to05.py`、`launch_client.py`、
  `sanitize_and_scan.py`。
