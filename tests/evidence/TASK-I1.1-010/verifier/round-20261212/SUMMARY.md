# G-CLIENT 独立真实客户端验证报告 — TASK-I1.1-010 / PR #88

## 结论

**PASS**：仅在 macOS 原生 GUI 上对冻结的 `CLIENT-TASK-I1.1-010-01`（AC-01）与 `CLIENT-TASK-I1.1-010-02`（AC-02）逐条执行；未执行、未发明第三场景；未使用 mock / API-only / CLI-only / 截图审阅替代。14 条冻结步骤记录全部 PASS，0 FAIL。

## 身份与环境

| 项 | 值 |
|---|---|
| tested_commit_sha | `008ca114163b5dbe15d274f234ca5e067446c4be`（= PR #88 head = worktree HEAD） |
| Worktree | `/Users/xuesh/www/Maestro-worktrees/TASK-I1.1-010` |
| 被测二进制 | `src-tauri/desktop/target/release/maestro-desktop`，从上述 head 重新构建；sha256 `c7b73c46a50e6a7816d177ea37b2eb7b2dd452076b9d978b26f13c9021398625`，13,985,072 bytes；ad-hoc codesign 成功；二进制内嵌 commit 已核对 |
| 构建 | `pnpm --dir src build` exit 0；`cargo build --release --manifest-path src-tauri/desktop/Cargo.toml` exit 0；前端 asset `index-tznMPzOC.js` |
| GUI Build & Runtime（AX 逐字读取） | App `maestro-desktop`；Version `0.1.0`；Build Channel `stable`；Build ID `6b1d2324-008ca11`；Commit `008ca114163b5dbe15d274f234ca5e067446c4be`；Contract Version `1.6.0`；Data Source `TAURI_IPC_REAL`；Mock Mode `DISABLED` |
| OS / arch / runtime | macOS 26.6.2 (25G83)，x86_64；原生 Tauri v2 / WKWebView；host Darwin 25.6.0 |
| tester_session_id | `GC-CLIENT-I11010-20261212T103128Z-72a5a706` |
| 时间 | session start `2026-12-12T10:36:10Z`；client launch `10:36:12Z`；结束 `10:40:25Z`（UTC） |
| client PID | `24787`（真实 GUI 进程，stdout/stderr 捕获到日志） |
| GUI 驱动 | AXUIElement 读取 + `AXUIElementPerformAction(kAXPressAction)`；Swift helper 复用 TASK-I1.1-003 已验证方案；未用 System Events / CGEventPost；截图 `screencapture -x` |
| 日志基线 | 启动前 client stdout 0 行、daemon stdout 0 行；S010-01-01 基线 client stdout 2 行；最终 client stdout 263 行、daemon stdout 89 行 |

## 冻结场景结果（expected / actual / pass/fail）

完整逐条记录在 `logs/scenario-steps.ndjson`，AX 原始快照在 `logs/snapshot-*.json`。下表为摘要；每项均为 GUI AXPress 操作后读取真实 UI 与原始 IPC JSON。

### CLIENT-TASK-I1.1-010-01（AC-01）

| 步骤 | 操作 | Expected | Actual（摘要） | 结果 |
|---|---|---|---|---|
| S010-01-01 | AXPress `Dev / Diagnostics`，读 Build & Runtime | Commit==PR head、1.6.0、TAURI_IPC_REAL、DISABLED | 全部一致；Build ID `6b1d2324-008ca11`；截图 `S010-01-01.png` | PASS |
| S010-01-00 | AXPress `Start / Reconnect Daemon`（冻结前置） | 真实 daemon RUNNING；UI PID==唯一 OS PID | RUNNING，iid `inst-6396-960cdfaea9b06ebd`，PID `25494`，OS `[25494]` | PASS |
| S010-01-02 | AXPress `Invoke system.getStatus` | Daemon Health CID == 原始 IPC JSON CID；有 causation/log_schema | `cid-18f07b518bddc028-27` 两侧一致；`cause-command-01e5453ee9f24bee`；截图 `S010-01-02.png` | PASS |
| S010-01-03-refresh | AXPress `Refresh Health` | 新 CID；RUNNING；UI==IPC | `cid-18f07b523f3e6f78-2a`；PID `25494`；截图 `S010-01-03-refresh.png` | PASS |
| S010-01-03-reconnect | AXPress `Start / Reconnect Daemon` | 新 CID/iid/PID；UI PID==OS PID | `cid-18f07b52f8794df0-2e`，iid `inst-63db-a8428c4d37f0aa30`，PID `25563`，OS `[25563]`；截图 `S010-01-03.png` | PASS |
| S010-01-04 | 脱敏日志导出并按 cid 对账 | 每个冻结操作 cid 在 UI / 原始 JSON / client stdout / daemon stdout 出现且 causation 可追溯、无 token | 三个冻结 cid 均 4 条 client 行 + 3 条 daemon 行，causation 一致；截图 `S010-01-04.png` | PASS |
| S010-01-cleanup | AXPress `Shutdown Daemon` | STOPPED；publication stopped=true；无孤儿 daemon | STOPPED；shutdown cid `cid-18f07b53c70678a0-31`；OS `[]` | PASS |

### CLIENT-TASK-I1.1-010-02（AC-02）

| 步骤 | 操作 | Expected | Actual（摘要） | 结果 |
|---|---|---|---|---|
| S010-02-00 | AXPress `Start / Reconnect Daemon`（承接前置） | 同 head、Mock DISABLED、真实 daemon RUNNING | RUNNING，PID `26348`，OS `[26348]` | PASS |
| S010-02-01 | AXPress `Invoke system.getStatus` + `Refresh Health` | CID 在 Daemon Health 与原始 IPC 一致 | `cid-18f07b67fc215de8-70` 两侧一致；截图 `S010-02-01.png` | PASS |
| S010-02-02 | AXPress `Inject Failing Migration` + `Run Injected Migrate` | 真实失败码；目标为 scratch DB | `Last Injection Code=DB_MIGRATION_FAILED`；Target `.../diagnostics/failure-injection.db`；截图 `S010-02-02.png` | PASS |
| S010-02-03 | AXPress `Refresh Injection Status` + 只读 DB 探针 | 失败来自真实 scratch DB；主 DB 未变 | marker `.../diagnostics/failure-injection.db.unstartable` 含 `code=DB_MIGRATION_FAILED`；scratch sha256 `89a2318c...38362`；main DB 不存在；截图 `S010-02-03.png` | PASS |
| S010-02-04 | 导出脱敏 client/daemon/host 日志与 Last IPC response，运行确定性 secret scan | 命中数 0；无明文 token/secret/私有推理 | `total_hits=0`、`verdict=PASS`；截图 `S010-02-04.png` | PASS |
| S010-02-05 | AXPress `Start / Reconnect Daemon`（恢复） | 新 CID，RUNNING，UI==IPC | `cid-18f07b6ac61b6d80-7d`，PID `26433`；截图 `S010-02-05.png` | PASS |
| S010-02-cleanup | AXPress `Shutdown Daemon` + 最终扫描/DB 探针 | STOPPED、无孤儿、main DB 未变、扫描 0 命中 | STOPPED、OS `[]`、main DB 仍不存在、最终扫描 `total_hits=0` | PASS |

## cid / causation 对账

- `logs/cid-reconciliation.json`：19 个 UI 观测 cid；其中 15 个在 daemon RUNNING 期间观测，全部同时出现在 client stdout 与 daemon stdout；每个 cid 的 client/daemon 行内 `causation_id` 集合一致（`causation_stable_across_logs=true`）。基线 STOPPED cid `cid-18f07b41ef4856b0-1` 只在 client stdout 出现，符合“当时无 daemon 进程”。
- 冻结操作 cid 明细：`cid-18f07b518bddc028-27`、`cid-18f07b523f3e6f78-2a`、`cid-18f07b52f8794df0-2e` 各 4 条 client 行、3 条 daemon 行，causation 分别为 `cause-command-01e5453ee9f24bee`、`cause-command-fd0b2cb6cc4de59c`、`cause-command-a417724dda80bd66`，并与 UI/原始 IPC JSON 一致。
- 脱敏副本：`logs/client-stdout.sanitized.log`、`logs/client-stderr.sanitized.log`、`logs/daemon-stdout.sanitized.log`（daemon/Host/Attempt 行为 client stdout 中 `[maestro-daemon]` 行）。

## secret scan（AC-02）

- 最终 `scan_id=SCAN-TASK-I1.1-010-20261212T104021Z`，`at_utc=2026-12-12T10:40:21Z`。
- 范围：上述三个脱敏日志 + `logs/ui-last-ipc-responses.ndjson` + `logs/ui-visible-text.txt`。
- 规则：R1 精确匹配当前 runtime token；R2 32+ 位十六进制凭证（允许表仅含公开 PR head commit SHA 与 token 的非凭证 SHA-256 摘要）；R3 token/secret/password/api_key/credential/authorization/bearer/private_reasoning 键值；R4 PEM 私钥块；R5 私有推理标记。
- 结果：`total_hits=0`、`verdict=PASS`、0 条 findings。`daemon.json` token 字段存在，长度 32；最终 token SHA-256 `98c7a7650a1d567fc9b09a732e26800c94c3077b631bbfdb56de6328822f9df7`。token 值仅以 `[REDACTED]` 副本进入证据（`logs/daemon-json-redacted.txt`），未写入任何日志/UI 证据。

## 偏差与限制（透明披露）

1. 仅覆盖本轮可用 macOS 原生 GUI；Windows WebView2 不属于本次 G-CLIENT 场景执行范围，未以 macOS 结果替代。
2. 同一机器上存在并发 e2e 任务的 debug daemon（PID 24111，显式 `--runtime-dir /tmp/...`）；S010-01-01 原始快照保留其记录，后续“唯一 daemon”断言按与 003 相同规则排除该无关进程。本次 client 的最终 daemon 进程为 0。
3. `S010-01-01.png` 视窗内显示 Dev/Diagnostics 与 Daemon Health；Build & Runtime 值因窗口高度未同屏显示，但已由 AX 逐字枚举并保存在 `logs/snapshot-S010-01-01-build-runtime.json`（含全部字段）与原始 AX dump。辅助截图 `S010-01-01b-build-runtime-visible.png` 仅作补充，不作为 Build 身份依据。
4. runtime token 会随 daemon 重启轮换；每轮扫描均使用当时 token 做精确匹配，最终记录为上述 SHA-256，明文从未归档。
5. 未修改源码、未 commit、未 merge；工作树源码保持 head 状态，仅新增 `tests/evidence/TASK-I1.1-010/verifier/` 与并发角色产生的证据目录。

## 证据引用（均相对本目录）

- 报告与会话：`SUMMARY.md`、`logs/tester-session-id.txt`、`logs/session-metadata.txt`、`logs/actions.log`、`logs/run01.log`、`logs/run02.log`。
- 构建身份：`logs/frontend-build.log`、`logs/build-exact-head.log`。
- 逐条步骤/快照：`logs/scenario-steps.ndjson`、`logs/snapshot-*.json`、`logs/ax-dump-initial.txt`。
- 日志与对账：`logs/client-stdout.raw.log`、`logs/client-stderr.raw.log`、`logs/client-stdout.sanitized.log`、`logs/client-stderr.sanitized.log`、`logs/daemon-stdout.sanitized.log`、`logs/cid-reconciliation.json`。
- 安全与 DB：`logs/secret-scan.txt`、`logs/secret-scan.json`、`logs/daemon-json-redacted.txt`、`logs/ui-last-ipc-responses.ndjson`、`logs/ui-visible-text.txt`、`logs/db-probe-before-injection.json`、`logs/db-probe-after-failure.json`、`logs/db-probe-final.json`。
- 截图：`screenshots/S010-01-01.png`、`S010-01-02.png`、`S010-01-03-refresh.png`、`S010-01-03.png`、`S010-01-04.png`、`S010-02-01.png`、`S010-02-02.png`、`S010-02-03.png`、`S010-02-04.png`、`S010-02-05.png`、`S010-01-01b-build-runtime-visible.png`。
- 复用/可复现脚本：`scripts/axctl.swift`、`scripts/axctl`、`scripts/gcx.py`、`scripts/run01.py`、`scripts/run02.py`、`scripts/sanitize_and_reconcile.py`、`scripts/export_ui_text.py`、`scripts/secret_scan.py`、`scripts/db_probe.py`、`scripts/launch_client.py`。
