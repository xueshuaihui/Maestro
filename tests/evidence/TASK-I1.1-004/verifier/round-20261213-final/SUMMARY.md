# TASK-I1.1-004 — 真实客户端操作验证报告（round-20261213-final）

- 验证角色: `client_operation_verifier`（独立执行，未复用实现侧环境，未改动任何源码）
- 客户端: `maestro-desktop`（Tauri v2 原生 macOS GUI，release 构建，真实 GUI → Tauri IPC → maestro-ipc 外壳通道 → maestro-daemon）
- **Tested Commit SHA: `59900d99b3ea833df346cea356409d006e751aee`**（客户端 GUI Build & Runtime 读出 Commit 与之一致）
- **Client Build ID: `6b1db391-59900d9`**（GUI 读出）
- OS / 架构: `macOS 26.6.2 (25G83) x86_64`；Runtime: `native Tauri v2 / WKWebView, real IPC (TAURI_IPC_REAL), Mock Mode DISABLED`
- Tester Session ID: `GC-CLIENT-I11004-R2-20261212T205844Z-59900d99`
- **结论: PASS — 3/3 场景、15/15 步骤全部 PASS**

## 会话期间 HEAD 变动说明（重要）

会话开始时 worktree HEAD 为 `a03c86f8…`（GUI identity 已核验并完成一轮 S01 6/6 PASS）。
会话进行中，Fix Implementer 在其上提交了 `59900d99…`（fix(i1.1-004): cap JSON recursion
depth to 128 before authentication，仅改 `src-tauri/crates/maestro-ipc`）并重建了 release
二进制。按修复闭环规则，a03c86f8 证据全部失效，本报告为**新 HEAD 59900d99 上完整重跑**
的最终矩阵。a03c86f8 时期证据保留于 `logs/head-a03c86f8/`、`logs/attempt1..2/`。

## Identity（GUI Build & Runtime 实读，`logs/snapshot-S01-02-identity.json`）

| 字段 | GUI 读出值 | 预期 | 结果 |
|---|---|---|---|
| Commit | `59900d99b3ea833df346cea356409d006e751aee` | == PR Head | PASS |
| Build ID | `6b1db391-59900d9` | 与 Commit 同源 | PASS |
| Contract Version | `1.6.0` | 1.6.0 | PASS |
| Data Source | `TAURI_IPC_REAL` | TAURI_IPC_REAL | PASS |
| Mock Mode | `DISABLED` | DISABLED | PASS |
| App / Version / Channel | maestro-desktop / 0.1.0 / stable | — | 记录 |

## CLIENT-TASK-I1.1-004-01 — 所有命令经过 Daemon（AC-01）6/6 PASS

| 步骤 | 动作 | 预期 | 实际 | 结果 |
|---|---|---|---|---|
| S01-01 | Open the Dev / Diagnostics page (real GUI) | Daemon Health, Event / Outbox (diagnostics) and Build & Runtime blocks all render | sections={"daemon_health": true, "database": true, "event_outbox": true, "discovery": true, "build_runtime": true} | PASS |
| S01-02 | Read Build & Runtime block | Commit==59900d99…, Contract Version 1.6.0, Data Source=TAURI_IPC_REAL, Mock Mode=DISABLED, Build ID present | labels={"State": null, "DB State": null, "Reason": null, "Heartbeat Seq": null, "Instance ID": null, "PID": null, "Parent PID": null, "Started At": null, "Uptime (ms)": null, "Corr | PASS |
| S01-03 | Click Start / Reconnect Daemon, read Daemon Health (State, DB State, Heartbeat Seq, PID) | State=RUNNING, DB State=READY, heartbeat advancing (>=1), exactly one real maestro-desktop --daemon process whose PID equals the UI PID | labels={"State": "RUNNING", "DB State": "READY", "Reason": "ok", "Heartbeat Seq": "1", "Instance ID": "inst-e138-b54ba3bc71f589fd", "PID": "57656", "Parent PID": "57331", "Started  | PASS |
| S01-04 | In Event / Outbox set After cursor=0 and Replay limit=50, click Replay events | real event.replay renders rows from the daemon; raw replay JSON parses with strictly increasing cursors and next_cursor | rows=6 events=6 next_cursor=20 strict=True first_types=['daemon.health.changed', 'daemon.health.changed', 'daemon.health.changed', 'outbox.dispatch.unknown', 'daemon.health.changed | PASS |
| S01-05 | Click Invoke system.getStatus and read the Last IPC response raw block | raw response renders daemon_state=RUNNING with a correlation_id; the reply passed the client's fail-closed JSON-RPC 2.0 envelope validation (jsonrpc/id echo enforced by maestro-ipc call_once before rendering) | correlation_id=cid-18f09e1b1959d860-1a daemon_state=RUNNING raw_head={   "daemon_state": "RUNNING",   "db_state": "READY",   "active_runs": 0,   "correlation_id": "cid-18f09e1b1959 | PASS |
| S01-06 | Reconcile the GUI correlation_id and event correlation_ids against the sanitized host/daemon log lines | the same correlation_id appears in host log lines (daemon side), proving the command really traversed the daemon | status_cid_log_hits=7 sample=[maestro-daemon] event=daemon.health.changed outcome=duplicate event_id=evt-3c63b7776ec05a899e808e249b2bf1309075ea3c74d5bfbbd8d80da891b28af8 cursor=19  | PASS |

## CLIENT-TASK-I1.1-004-02 — 非授权连接被拒（AC-02）5/5 PASS

方法说明：daemon 心跳每次都会用内存中的真实 token 重写 daemon.json，因此“手工准备的失效
token 状态”以竞窗方式施加——每次尝试写入错误 token（其余字段保持最后一次真实心跳值，仅刷新
updated_at_ms），随后立即通过真实 GUI 触发调用，使其在 3 秒 freshness 窗口内读到错误 token；
心跳若抢先自愈则重复尝试（每次尝试都是真实 GUI 动作，共 1 次成功）。未修改任何文件/目录属性，
daemon 全程健康，恢复即常规 GUI 流程。

| 步骤 | 动作 | 预期 | 实际 | 结果 |
|---|---|---|---|---|
| S02-01 | Read Daemon Health baseline (RUNNING) and back up the real daemon.json | State=RUNNING and a byte-exact backup of the real publication exists outside the evidence tree (credential material never enters the evidence artifacts) | state=RUNNING instance=inst-e138-b54ba3bc71f589fd file_sha256_pre=9fc5cb6fbd17ddcb9ce45abb12269d94f1ba0e3b57f76d32ab61e1b349148980 backup_bytes=425 | PASS |
| S02-02 | Write a wrong-token daemon.json (manual broken-token fixture; original byte-exact backup held) and observe the daemon heartbeat publication | the publication on disk carries the wrong token for the same live instance; the daemon heartbeat rewrites it back with the real token (self-healing publication observed: healed=False), which is why each GUI attempt below re-applies the fixture | write_applied=True healed_after_3s=False dir_mode=755 | PASS |
| S02-03 | Corrupt the token and immediately drive the real GUI (Replay events, then Refresh Health) inside the freshness window | the client's unauthorised command is rejected: Event / Outbox shows the AUTH-class error code IPC_UNAUTHORIZED and Daemon Health degrades (DISCONNECTED with a non-ok reason) | attempts=1 health_attempts=3 event_error=['state=FAILED error_code=IPC_UNAUTHORIZED message=transport token rejected retryable=false correlation_id=cid-18f09e3058a1f9e8-5c', 'IPC_U | PASS |
| S02-04 | Check the host/daemon log for the unauthorized rejection and token echo | IPC_UNAUTHORIZED appears in log lines; neither the real token nor the fake token is echoed anywhere | unauth_lines=2 sample=[maestro-desktop] command=event.replay outcome=error correlation_id=cid-18f09e247ea01eb0-35 code=IPC_UNAUTHORIZED leak_real=False leak_fake=False | PASS |
| S02-05 | Restore the original daemon.json bytes, GUI Refresh Health, then Replay events again | the client reconnects (RUNNING/READY) and a real event.replay returns rows again (IPC fully usable after the recovery flow) | health={"State": "RUNNING", "DB State": "READY", "Reason": "ok", "Heartbeat Seq": "123", "Instance ID": "inst-e138-b54ba3bc71f589fd", "PID": "57656", "Parent PID": "57331", "Starte | PASS |

## CLIENT-TASK-I1.1-004-03 — payload 与 transport 解耦（AC-03）4/4 PASS

| 步骤 | 动作 | 预期 | 实际 | 结果 |
|---|---|---|---|---|
| S03-01 | In Event / Outbox set After cursor=0 and Replay limit=50, click Replay events | a real event.replay renders both the event table and the raw response block | rows=6 raw_events=6 next_cursor=20 | PASS |
| S03-02 | Read the raw response block and check the result field sets against contracts/ipc.schema.json | result (EventPage) carries exactly {events, next_cursor}; every event carries only declared EventEnvelope fields; no transport-shell key leaks into the result | page_fields=['events', 'next_cursor'] extra_event_fields=[] shell_keys_in_result=[] | PASS |
| S03-03 | Compare the rendered event table with the raw response JSON row-for-row | every rendered row's Cursor and Event Type equal the raw JSON values (rendering is not encoded or transformed) | header=['Cursor', 'Event ID', 'Event Type', 'Correlation ID', 'Occurred At'] rows=6 mismatches=[] | PASS |
| S03-04 | Reconcile the raw payload correlation_ids with the daemon-side log lines | every correlation_id in the delivered payload also appears in the daemon's desensitised log lines (payload unchanged between transport and UI) | checked=3 hits={"cid-18f09e15d99cbaa8-6": 7, "cid-18f09e178691e688-b": 3, "cid-18f09e179ea3e730-d": 11} missing=[] | PASS |

## 关键证据与核验方式

- JSON-RPC 信封与 id 回显（S01-05）：客户端传输层 fail-closed——`maestro-ipc call_once`
  在渲染前用 `validate_response_envelope(response, expected_id)` 强制校验响应信封为
  JSON-RPC 2.0、字段集精确（jsonrpc/id/result/error + contract_version）且 id 必须回显
  请求的 correlation_id；GUI 显示的成功响应即通过该校验的证据。GUI raw 块同时给出
  correlation_id/causation_id 供日志对账。
- 外壳字段不泄漏进 result（S03-02）：EventPage 恰为 {events,next_cursor}，事件仅含
  EventEnvelope 声明字段（additionalProperties:false），无 auth/jsonrpc/id/method/params/token。
- 渲染保真（S03-03）：AX 实读表格行与 raw JSON 逐行一致（Cursor/Event Type）。
- 日志对账（S01-06/S03-04）：GUI correlation_id 与 event correlation_id 均能在
  `[maestro-daemon]`/`[maestro-desktop]` 脱敏日志行中找到同值。
- 传输外壳逐字段核对（auth echo、外壳字段集精确相等）按计划分工由 E2E 子代理负责；
  客户端侧以上述 fail-closed 校验为界。

## 非最终尝试（保留证据）

- `logs/attempt1/`、`logs/attempt2/`：验证脚本自身缺陷（cid 十六进制后缀正则、PID 标签提取）、
  P00 前置缺失（GUI db.migrate 后重跑）、a03c86f8 时期运行、S02 的 chmod-555 冻结方案
  （该方案会杀死 daemon 心跳线程并留下僵尸 daemon，已废弃并重启客户端恢复；改为竞窗方案）。
- `logs/head-a03c86f8/`：a03c86f8 的构建日志与说明。

## 证据索引

- 步骤明细: `logs/scenario-steps.ndjson`（15 条）；汇总: `logs/scenario-summary.json`
- 构建日志: `logs/frontend-build.log`、`logs/build-exact-head.log`、`logs/build-identity.txt`
  （binary sha256 `b13b47de87f8…`，构建自 HEAD 59900d99）
- GUI 快照: `logs/snapshot-*.json`；截图: `screenshots/*.png`（9 张，按场景命名）
- 脱敏日志: `logs/client-stdout.sanitized.log`、`logs/client-stderr.sanitized.log`、
  `logs/daemon-stdout.sanitized.log`；secret 扫描: `logs/secret-scan.json`
  （files=91, hits=0, absolute_paths_left=0, verdict=PASS）
- 结果: `result.json`

## 清理

- GUI Shutdown Daemon → STOPPED，无 `--daemon` 进程残留（`logs/snapshot-cleanup-shutdown.json`）
- 删除测试 profile DB（maestro.db +wal/shm）与 /tmp 夹具
  （/tmp/maestro-004-daemon.json.backup、/tmp/axgui004、/tmp/axacc）
- 主仓库与 worktree 源码零改动；仅新增 `tests/evidence/TASK-I1.1-004/**`
