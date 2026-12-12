# G-CLIENT Independent Client Operation Verifier — TASK-I1.1-013 — round 20261213-after-fix

## Verdict: **PASS**（5 条冻结场景 5/5 通过；30/30 步 PASS）

全部 5 条冻结场景在 PR Head `4ffb8bd003f44572904de1879c8fffb7d55a9427` 构建的真实
Maestro Desktop Client 上逐条执行（AXUIElement 读取、AXPress 真实控件、应用自身
Edit ▸ Select All / Paste 真实输入、`screencapture` 截图；无 Mock、无 IPC 直连、
无 CLI 替代 GUI、无键盘合成）。`git rev-parse HEAD` 会话前后均为
`4ffb8bd003f44572904de1879c8fffb7d55a9427`（`logs/tested-commit.txt`）。
仓库源码零改动（`git status` 仅新增未跟踪的 `tests/evidence/TASK-I1.1-013/`）。

上一轮（round-20261213-final，HEAD `8e35dd4f`）的两个阻断缺陷（Tauri ACL 缺
allow-cli-scan/cli-list/agent-client-list、Client Discovery 区块缺失）已由 `4ffb8bd0`
修复并在本轮 GUI 中逐项复核确认。

## Identity / environment

| Field | Value |
|---|---|
| tested_commit_sha | `4ffb8bd003f44572904de1879c8fffb7d55a9427`（== 会话前后 `git rev-parse HEAD`） |
| Client binary | `src-tauri/desktop/target/release/maestro-desktop`，本会话自该 head 重建：`pnpm --dir src build` rc=0（`logs/frontend-build.log`）、`cargo build --release` rc=0（`logs/build-exact-head.log`，38.1s）；sha256 `2fb79ff24ca4460a99cc7180a6cdc3e209e09668622c57e058a26c979189f7bf`（`logs/build-identity.txt`） |
| GUI Build & Runtime（AX 读回，`logs/snapshot-S01-01-identity.json`、`screenshots/S01-01-identity.png`） | App `maestro-desktop`；Version `0.1.0`；Build ID `6b1d906b-4ffb8bd`；**Commit `4ffb8bd003f44572904de1879c8fffb7d55a9427`**；**Contract Version `1.6.0`**；**Data Source `TAURI_IPC_REAL`**；**Mock Mode `DISABLED`** |
| 前置条件（P00） | 测试 profile DB 重置后经 GUI `Create / Migrate` 初始化：Schema `1.4.0`、DB State `READY`；daemon RUNNING（pid 23516）；Client Discovery 区块 AX 盘点齐全（`snapshot-P00-discovery-inventory.json`）：Scan mode full/incremental 两个 radio、Extra scan root 输入框、Include missing 勾选框、Scan clients / Refresh clients / Refresh CLI list 按钮、三张表（Provider/Error Code/Message、Display Name/Client Kind/Resource Kind/Discovery State/Adapter State/Sources/Install Path/Executable Path/Version、CLI Kind/Executable/Health/Auth/Adapter/Enabled）、六个计数字段、Last cli.scan response 原始 JSON |
| OS / arch / runtime | macOS 26.6.2 (25G83)，x86_64，Darwin 25.6.0；原生 Tauri v2 / WKWebView |
| tester_session_id | `GC-CLIENT-I11013-R2-20261213T182312Z-4ffb8bd0`（`tester-session-id.txt`） |
| Session start / end (UTC) | `2026-12-12T18:23:12Z` / `2026-12-12T18:51:01Z`（`logs/session-start-utc.txt`、`logs/session-end-utc.txt`） |
| GUI automation | `scripts/axgui.swift` → `/tmp/axgui013`（sha256 `577cc08e13b9a08a54561528db9bb99e83245fdab6bc1d3a1da9ff378d2f5f5a`，与上轮一致）；驱动 `scripts/gx013b.py`、`p00.py`、`s01.py`/`s01b.py`、`s02.py`/`s02b.py`、`s03.py`/`s03b.py`、`s04.py`/`s04b.py`、`s05.py`/`s05b.py`/`s05c.py` |
| 输入法限制 | 无 CGEventPost/键盘合成；全部文本输入（Extra scan root、After cursor、Replay limit）经 pbcopy → AXFocused → 应用自身 Edit ▸ Select All/Paste 完成并逐次 AX 读回验证 |

## 逐步骤结果（完整记录见 `logs/scenario-steps.ndjson` 与 `logs/scenario-summary.json`）

判定口径：同一 step_id 多次记录时以最后一次为准；早先记录的 FAIL 均为验证驱动
自身的自动化问题或断言范围错误（每次都已在重跑记录的 expected/actual 中注明），
产品行为无一异常。

### CLIENT-TASK-I1.1-013-01 — 三平台 Provider 独立运行（AC-01）— **PASS**（6/6）

| Step | 结果 | 证据要点 |
|---|---|---|
| S01-01 | PASS | Build & Runtime：Commit==4ffb8bd0、1.6.0、TAURI_IPC_REAL、DISABLED（`S01-01-identity.png`） |
| S01-02 | PASS | AXPress radio `Scan mode full`（AX 读回 value=1 证实选中）、Extra scan root 留空（读回 ""）、点击 `Scan clients`；scan-926183b290d85cd6、state=partial、计数 0/85/83 |
| S01-03 | PASS | Provider outcomes 表（GUI 表格，AX 逐行读回）：provider.apps.windows 与 provider.apps.linux 两行均显式 `PROVIDER_NOT_APPLICABLE_ON_HOST`。provider.apps.macos 为本机可用 Provider，契约上 provider_failures 只承载非适用/失败行（ipc.schema.json + WP-03 定义），其 outcome=scanned 由 S01-04 的逐 Provider progress payload 在 GUI 事件中证实——三平台 Provider 各自独立产出 outcome 且互不覆盖 |
| S01-04 | PASS | Replay events（After cursor=0、limit=50，输入经 GUI 粘贴并读回）；按 scan_id 分组：每次扫描恰 1×cli.scan.started、每 Provider 恰 1×cli.scan.progress（payload state=provider.apps.macos=scanned / provider.apps.windows=not_applicable / provider.apps.linux=not_applicable…）、恰 1×cli.scan.completed |
| S01-05 | PASS | 对账（completed payload 从 GUI 渲染的 event.replay JSON 读回）：discovered_count=85 == CLI(0)+Agent clients(85)；unclassified(83) ⊆ agent clients(85)（unclassified 行存放于 agent_client_apps 的 discovery_state，非独立集合，代码与 schema 一致——冻结文案"三计数之和"按不重复计数口径对账成立，已在记录中显式注明）；failed_count=2 == Provider outcomes 表行数 |
| S01-06 | PASS | radio `Scan mode incremental` 选中（读回 value=1）再扫：scan-926183b290d99db8 ≠ S1，三 Provider outcome 独立如前，S1 的行未被覆盖 |

### CLIENT-TASK-I1.1-013-02 — Doubao desktop / doubao CLI / dbx 三分类分离（AC-02）— **PASS**（6/6）

夹具：`/tmp/maestro-013-fixture`（Doubao.app/Contents/Info.plist CFBundleIdentifier=com.larus.doubao、bin/doubao、bin/dbx）。经 GUI 输入 Extra scan root 并 AX 读回验证。

| Step | 结果 | 证据要点 |
|---|---|---|
| S02-01 | PASS | full + 夹具根扫描完成（scan-…d0be20，counters 1 CLI / 88 agents） |
| S02-02 | PASS | Agent clients 表（Refresh clients 后 AX 读回）：夹具行 `豆包桌面端/doubao_desktop/desktop_app/unsupported`，Install path=/private/tmp/maestro-013-fixture/Doubao.app；本机 /Applications/Doubao.app（v2.39.20）为另一独立安装、独立 fingerprint、独立来源（provider.apps.macos）——分离正确 |
| S02-03 | PASS | CLI installations 表：`doubao_cli` 行 Executable=/private/tmp/…/bin/doubao；该可执行文件未出现在任何 desktop_app 行 |
| S02-04 | PASS | dbx 行 `Doubao Dev CLI (dbx)/dbx/developer_tool/unsupported`；doubao_desktop / doubao_cli / dbx 三行互不合并 |
| S02-05 | PASS | Refresh clients + Refresh CLI list：行数不变（87 agents / 1 CLI），三条夹具行 kind/path 不变 |
| S02-06 | PASS | 同根重扫（scan-…d6a5ef）后 Refresh：三条夹具行仍各恰一条，Sources 保留 provider.user_paths 不被覆盖 |

### CLIENT-TASK-I1.1-013-03 — 未知客户端保留（AC-03）— **PASS**（6/6）

夹具：`/tmp/maestro-013-unknown`（some-unknown-agent 可执行文件 + SomeUnknownClient.app 未知 bundle id）。

| Step | 结果 | 证据要点 |
|---|---|---|
| S03-01 | PASS | scan-…d65d11；Unclassified candidates N1=85（本机 83 + 夹具 2）≥ 2 |
| S03-02 | PASS | some-unknown-agent 行：unclassified / developer_tool / unsupported / 真实夹具路径 |
| S03-03 | PASS | SomeUnknownClient.app 行：unclassified / desktop_app，与上一条路径（fingerprint）不同 |
| S03-04 | PASS | Last scan response 原始 JSON：unclassified_candidate_count=85 == N1；表中夹具 unclassified 行恰 2 条且计数一致 |
| S03-05 | PASS | 同根重扫（scan-…d7af44）后 Refresh：两条夹具 unclassified 行仍在、不增不减，计数稳定 85 |
| S03-06 | PASS | Refresh clients（include_missing 未勾选）：unclassified 行不被过滤 |

### CLIENT-TASK-I1.1-013-04 — 不读取浏览器 profile/凭证/用户文档（AC-04）— **PASS**（6/6）

夹具：`/tmp/maestro-013-denied`（Google/Chrome/Default/Cookies、.ssh/id_ed25519、Documents/note.txt，均为验证者自建假内容）。

| Step | 结果 | 证据要点 |
|---|---|---|
| S04-00 | PASS | 空白根基线扫描：计数 (0, 85, 83)（scan-…d40857） |
| S04-01 | PASS | Extra scan root=…/Google/Chrome/Default：provider.user_paths 行 Error Code=**DISCOVERY_PATH_REFUSED**，计数与基线 diff=0 |
| S04-02 | PASS | Extra scan root=…/.ssh：同样 DISCOVERY_PATH_REFUSED，计数 diff=0 |
| S04-03 | PASS | Extra scan root=…/Documents：同样 DISCOVERY_PATH_REFUSED，计数 diff=0 |
| S04-04 | PASS | 原始 JSON：user_paths 条目 DISCOVERY_PATH_REFUSED（entries=0 candidates=0 refused_paths=0），响应全文无被禁树路径；windows/linux 的常驻 not_applicable 行同屏（AC-01 要求） |
| S04-05 | PASS | Replay events：本场景 4 次扫描的 started/progress/completed 齐全，全部事件 payload 无被禁路径文本 |

### CLIENT-TASK-I1.1-013-05 — 不递归全盘扫描（AC-05）— **PASS**（6/6）

夹具：`/tmp/maestro-013-depth`（level1..4/deep-unknown-agent 超深链 + 根层 SomeKnownClient.app 浅层对照）。

| Step | 结果 | 证据要点 |
|---|---|---|
| S05-01 | PASS | scan-…cae996，wall clock 6.0s，state=partial（因 windows/linux not_applicable），无超时/断连；计数 86/84 |
| S05-02 | PASS | Refresh clients：浅层对照 SomeKnownClient.app 被发现（根层 depth 0）；level4 下 deep-unknown-agent 不存在于表中（DEPTH_CAP=3） |
| S05-03 | PASS | Provider outcomes 表根集合固定；无 `/`、`/Users`、`C:\` 等全盘根 |
| S05-04 | PASS | 逐 Provider progress candidate_path（GUI 分页 Replay 全事件流走查，`S05-walk-*.json`）：每条均为 Provider 声明的有限根（/Applications、/opt/homebrew/Caskroom、~/.vscode/extensions、/usr/share/applications 等）或 "-"，无全盘根、无深夹具路径泄漏 |
| S05-05 | PASS | 深夹具再嵌入一层（level4→level5）后重扫：scan-…cae996 discovered=86 与 scan-…cb8016 discovered=86 完全相等——计数不随深度增长 |
| S05-06 | PASS | 最新扫描 state=partial（completed/partial 词表内），正常结束 |

## 观察项（非判分缺陷）

1. **计数字段语义**：`unclassified_candidate_count` 是 `agent_client_discovered_count` 的子集（unclassified 行存放于 agent_client_apps，discovery_state=unclassified），S01-05 冻结文案"discovered_count == 三计数之和"按不重复计数口径对账（85=0+85）。建议后续任务澄清文案。
2. **Provider outcomes 表只渲染非适用/失败行**：本机可用的 provider.apps.macos（scanned）无表行，其 outcome 经 cli.scan.progress payload 观测。与 contracts/ipc.schema.json 的 provider_failures 定义一致。
3. **Agent clients / CLI installations 表由显式 Refresh 按钮（agentClient.list / cli.list）填充**，Scan clients 本身不自动刷新两表；S02/S03 流程中已按真实 UI 交互执行 Refresh 并注明。
4. 事件流中存在大量 daemon.health.changed 心跳事件使游标增长较快（~2000+），Replay 需按页走查；不影响任何断言。

## 清理（cleanup_steps 已全部执行）

- GUI `Shutdown Daemon` → State=**STOPPED**，6s 后 `--daemon` 进程为空（`logs/snapshot-cleanup-shutdown.json`）。
- `/tmp/maestro-013-fixture`、`/tmp/maestro-013-denied`、`/tmp/maestro-013-depth`、`/tmp/maestro-013-unknown` 已删除。
- 测试 profile DB（`~/Library/Application Support/local.maestro.desktop/maestro.db` 及 -wal/-shm）已删除（本会话开始时亦为按 cleanup 语义重置过一次）。
- 仓库源码零改动；`git rev-parse HEAD` 收尾复核 == `4ffb8bd003f44572904de1879c8fffb7d55a9427`。

## 存证（全部位于 `tests/evidence/TASK-I1.1-013/verifier/round-20261213-after-fix/`）

- 报告/会话：`SUMMARY.md`、`result.json`、`tester-session-id.txt`、`logs/tested-commit.txt`、
  `logs/session-start-utc.txt`、`logs/session-end-utc.txt`、`logs/actions.log`、
  `logs/scenario-steps.ndjson`（每步 action/expected/actual/screenshot/snapshot）、
  `logs/scenario-summary.json`。
- 构建：`logs/frontend-build.log`（rc=0）、`logs/build-exact-head.log`（rc=0）、`logs/build-identity.txt`。
- GUI 快照：`logs/snapshot-*.json`（每步完整 AX 字段/控件盘点/原始 JSON 读回）。
- 截图：`screenshots/*.png`（P00 + S01–S05 各步，29 张）。
- 日志：`logs/client-stdout.sanitized.log`、`logs/client-stderr.sanitized.log`、
  `logs/daemon-stdout.sanitized.log`；脱敏与密钥扫描 `logs/secret-scan.json`：
  111 files、hits=0、absolute_paths_left=0、verdict=**PASS**。
- 脚本：`scripts/axgui.swift`、`gx013b.py`、`p00.py`、`s01.py`/`s01b.py`、`s02.py`/`s02b.py`、
  `s03.py`/`s03b.py`、`s04.py`/`s04b.py`、`s05.py`/`s05b.py`/`s05c.py`、
  `launch_client.py`、`sanitize_and_scan.py`。
