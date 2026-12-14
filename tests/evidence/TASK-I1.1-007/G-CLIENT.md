# G-CLIENT — 真实客户端操作验证证据（TASK-I1.1-007）

- 门：G-CLIENT（DOC-044）
- 角色：独立 Client Operation Verifier（client_operation_verifier）
- 本轮性质：**修复后重新验证**（旧证据基于 SHA 8396dc9e，已过期；本轮全部证据基于新 SHA dbf73df9）
- 日期 / UTC：2026-12-13
- 工作区：`/Users/xuesh/www/Maestro-worktrees/TASK-I1.1-007-feature`
- 分支：`feature/TASK-I1.1-007/feat-claim-i1.1-007-54568f38436d42b4adfcffbff191cebd`
- 被测客户端：**真实 Maestro Desktop Client**（Tauri + WKWebView），通过 AXUIElement 读取真实窗口渲染值、AXPress / 真实键盘 CGEvent 驱动真实控件。全程无 mock、无 curl / 直接 API 调用、无 CLI-only 驱动。

## 1. Commit identity 核对（evidence_required: tested_commit_sha_equal_pr_head_sha）

| 项 | 值 |
| --- | --- |
| PR Head / `git rev-parse HEAD`（逐字节） | `dbf73df93c0635d364ca98f6100c9c5183809414` |
| 客户端二进制内嵌 `MAESTRO_COMMIT`（GUI 读回） | `dbf73df93c0635d364ca98f6100c9c5183809414` |
| 是否相等 | **相等（PASS）** |
| 二进制 sha256 | `bd3ae14e75bd9b06228f382a2ee80f593431e4e177de9fe56f910b6fd549e701` |

核对方式：GUI「Dev / Diagnostics → Build & Runtime」页读取 Commit 字段，与 `git rev-parse HEAD` 逐字节比较；两者均为 `dbf73df93c0635d364ca98f6100c9c5183809414`。截图 `screenshots/P0-01-identity-r2.png` 可见该值；AX dump `logs/axdump-P0-identity-r2.txt`，快照 `logs/snapshot-P0-identity-r2.json`。

构建陷阱处理（上轮踩坑复现并修正）：首次 `cargo build --release` 因 Cargo 复用了旧的 build-script 缓存输出，二进制内嵌了过期 commit `8396dc9e`（`build.rs` 的 `git rev-parse HEAD` 未被触发重跑）。处置：仅 `touch build.rs`（只改 mtime，不改内容），再次 `cargo build --release` 强制 build script 重跑，重新读取 HEAD。重跑后内嵌 commit 变为 `dbf73df93c0635d364ca98f6100c9c5183809414`，并记录于 `logs/build-identity-round2.txt`。前端 `src/` 在 8396dc9e→dbf73df9 间字节未变（diff 仅触及 `src-tauri/crates/maestro-adapters/src/scanner/*.rs`），故复用已构建的 frontend dist。

## 2. Build identity / runtime profile

| 项 | 值 |
| --- | --- |
| App | `maestro-desktop` |
| Version | `0.1.0` |
| Build Channel | `stable` |
| Build ID | `6b1eaba3-dbf73df` |
| Contract Version | `1.6.0` |
| Data Source | `TAURI_IPC_REAL` |
| **Mock Mode** | **`DISABLED`** |

声明：本轮为真实客户端操作，**mock_mode = DISABLED**，data_source = TAURI_IPC_REAL；未使用任何 mock / API-only / CLI-only 方式驱动场景。

| 环境项 | 值 |
| --- | --- |
| OS | macOS 26.6.2（Build 25G83），`sw_vers` |
| 架构 | `x86_64`（Intel Mac），`uname -m` |
| rustc | `rustc 1.98.1 (48a229cea 2026-09-01)` |
| 隔离 HOME / runtime dir | `/tmp/maestro-007-home-r2`（全新，避免旧状态污染） |
| GUI client PID（parent） | `66513`；daemon PID `66520`（`logs/client-pid-r2.txt`） |

## 3. 测试 session 与时间戳

- Session ID：`gc007-20261213T143008Z`（`logs/session-id.txt`）
- 客户端启动（daemon started_at）：`2026-12-13T14:31:14Z`
- 场景执行 UTC 时间窗：`2026-12-13T14:32Z` – `2026-12-13T14:36Z`
- 分步时间线：`logs/scenario-steps-r2.json`

## 4. 场景结果表

前置：启动客户端 → GUI「Dev / Diagnostics」→「Create / Migrate」执行真实 db.migrate（`state=MIGRATED schema_version=1.4.0 applied_count=3 waived_count=1`，见 `logs/axdump-P0-after-migrate-r2.txt`），否则 `cli.scan` 返回 `DB_OPEN_FAILED`（该前置失败已如实保留在 sanitized daemon 日志中）。

| 场景 | 操作步骤 | 预期 | 实际（GUI 读回） | PASS/FAIL | 证据路径 |
| --- | --- | --- | --- | --- | --- |
| CLIENT-TASK-I1.1-007-01（AC-01 单候选失败不影响其他候选） | 在 Extra scan root 输入 `/tmp/maestro-007-fixture`（`claude`=exit 0、`dsh`=exit 2、`qwen`=sleep 30 超时）；点 Scan clients，再点 Refresh CLI list | 三个候选都被发现；单个失败候选不抑制其他候选 | `cli_discovered_count=3`；CLI 表三行：`claude_code`→`healthy`、`dsh`→`degraded`、`qwen_code`→`unhealthy`；daemon 日志 `probe_stage=ok probed=3 healthy=1 degraded=1 unhealthy=1` | **PASS** | `logs/snapshot-S01-cli-scan-r2.json`、`logs/axdump-S01-cli-table-r2.txt`、`screenshots/S01-01-cli-table-r2.png`、`screenshots/S01-02-cli-table-qwen-r2.png` |
| CLIENT-TASK-I1.1-007-02（AC-02 不运行 shell 拼接） | 在 Extra scan root 输入 `/tmp/maestro 007/spa'ced`（含空格与单引号）；点 Scan clients + Refresh CLI list | 路径作为单一 argv，不被 shell 分词/引号解释，表格中原样出现 | `cli_discovered_count=1`；CLI 表出现 `/private/tmp/maestro 007/spa'ced/claude`（空格与 `'` 逐字节保留，`healthy`）；daemon 日志 `probed=1 healthy=1` | **PASS** | `logs/snapshot-S02-cli-scan-r2.json`、`logs/axdump-S02-tables-r2.txt`、`screenshots/S02-01-intact-path-r2.png` |
| CLIENT-TASK-I1.1-007-03（AC-03 扫描异步不阻塞 UI） | Extra root 设为含 `qwen`=sleep 30 的慢夹具；点 Scan clients 后在同一脚本内立即点独立控件 `Invoke system.getStatus` | 扫描在途时 UI 仍响应；Scan clients 进入 Running/禁用态，独立控件及时返回；扫描最终 Done | 扫描启动 T0=14:36:13.618Z；T1=14:36:13.887Z 点 getStatus，T2=14:36:14.198Z 返回（约 0.31s）；此刻 GUI 显示 `cli.scan Running` 且 Scan clients 按钮禁用（截图）；扫描完成后 `cli_discovered_count=3`；daemon 日志有多条 `cli.scan.progress` 增量事件后 `cli.scan.completed` | **PASS** | `logs/snapshot-S03-async-nonblocking-r2.json`、`logs/axdump-S03-final-r2.txt`、`screenshots/S03-02-immediate-responsiveness-r2.png`、`screenshots/S03-01-during-scan-r2.png` |

## 5. fixture 清单

- `/tmp/maestro-007-fixture/claude` → `#!/bin/sh\nexit 0`（0o755）
- `/tmp/maestro-007-fixture/dsh` → `#!/bin/sh\nexit 2`（0o755）
- `/tmp/maestro-007-fixture/qwen` → `#!/bin/sh\nsleep 30`（0o755，超时候选）
- `/tmp/maestro 007/spa'ced/claude` → `#!/bin/sh\nexit 0`（0o755，含空格与单引号的路径）

## 6. 证据文件清单（本轮，-r2 后缀）

| 文件 | 内容 |
| --- | --- |
| `logs/build-identity-round2.txt` | HEAD=dbf73df9、内嵌 commit、build_id、binary sha256、构建陷阱处置说明 |
| `logs/session-id.txt` | session id |
| `logs/snapshot-P0-identity-r2.json` | GUI Build & Runtime 身份（commit/version/build_id/data_source/mock_mode） |
| `logs/axdump-P0-identity-r2.txt` | 身份页 AX dump |
| `logs/axdump-P0-after-migrate-r2.txt` | 迁移后 AX dump（DB READY/MIGRATED） |
| `logs/snapshot-S01-cli-scan-r2.json` | S01 扫描响应 + 三候选行 |
| `logs/axdump-S01-cli-table-r2.txt` | S01 CLI 表 AX dump |
| `logs/snapshot-S02-cli-scan-r2.json` | S02 扫描响应 + 原样路径行 |
| `logs/axdump-S02-tables-r2.txt` | S02 表 AX dump |
| `logs/snapshot-S03-async-nonblocking-r2.json` | S03 时间戳 + 在途 Running + 独立控件返回 |
| `logs/axdump-S03-final-r2.txt` | S03 完成态 AX dump |
| `logs/scenario-steps-r2.json` | 分步操作/预期/实际/PASS 时间线 |
| `logs/client-stdout-r2.raw.log` | 真实 daemon/desktop 日志（UT-8 清洗，含 cli.scan.progress/completed） |
| `logs/client-daemon-sanitized-r2.log` | daemon 关键行摘录（cli.scan / db.migrate / getStatus） |
| `logs/client-stderr-r2.raw.log` | 客户端 stderr（空） |
| `screenshots/P0-01-identity-r2.png` | GUI 身份页截图（commit/mock_mode 可见） |
| `screenshots/S01-01-cli-table-r2.png`、`S01-02-cli-table-qwen-r2.png` | S01 CLI 表截图 |
| `screenshots/S02-01-intact-path-r2.png` | S02 原样路径截图 |
| `screenshots/S03-02-immediate-responsiveness-r2.png`、`S03-01-during-scan-r2.png` | S03 扫描在途/响应截图 |

## 7. 文本编码

本轮所有文本证据经校验为有效 UTF-8，无 U+FFFD、无非法字节；日志按 `backslashreplace` 清洗。`screenshots/` 为二进制 PNG，不参与文本校验。

## 8. NOT_TESTED / 限制声明

- 无。三个冻结场景均在真实 Maestro Desktop Client 上完成，结果均 PASS。
- 说明：S01 首次未迁移库的 `cli.scan` 返回 `DB_OPEN_FAILED`，这是正确前置拒绝（先 migrate 再 scan），已如实记入 sanitized daemon 日志；迁移后三场景正常。
- daemon 日志中 `provider.apps.windows` / `provider.apps.linux` 的 `PROVIDER_NOT_APPLICABLE_ON_HOST` 为本 macOS 主机的正常平台不适用，不影响三场景裁定。

## 9. 总裁定

| 要求 | 结论 |
| --- | --- |
| tested_commit_sha_equal_pr_head_sha | **PASS**（GUI commit = HEAD = dbf73df9…9414） |
| client_build_id_and_version | **PASS**（build_id 6b1eaba3-dbf73df，version 0.1.0） |
| os_version_architecture_and_runtime_profile | **PASS**（macOS 26.6.2 / x86_64 / rustc 1.98.1 / TAURI_IPC_REAL） |
| tester_session_id_and_timestamp | **PASS**（gc007-20261213T143008Z，时间戳齐全） |
| scenario_steps_expected_actual_and_pass_fail | **PASS**（三场景步骤/预期/实际/PASS，见第 4 节与 scenario-steps-r2.json） |
| screenshots_or_screen_recording | **PASS**（P0/S01/S02/S03 截图） |
| sanitized_client_daemon_host_logs | **PASS**（client-stdout/sanitized 摘录） |
| evidence_artifact_refs | **PASS**（第 6 节清单） |
| mock never counts as client operation evidence | **PASS**（mock_mode=DISABLED，真实 GUI 操作） |

三场景全部 PASS；无 ERROR、无 NOT_TESTED。未执行 `git commit`（由负责人统一提交证据）。
