# FIX-LOG — TASK-I1.1-015

修复闭环记录（WP-005）。每次修复都产生新的 Head SHA，旧 SHA 上的证据按 D-10 全部失效，
必须在 new head 上重跑完整必需矩阵。

| 轮次 | 触发 | 被审/被测 head | 结论 | 修复后 head |
|---|---|---|---|---|
| 1 | G-CR `CR-I1.1-015-20261208T133421Z`；G-AUTO/QA `QA-TASK-I1.1-015-20261208T133313Z` | `2ffb2df0bd8476b122cd6011a3e37ffd55d1a78b` | FAIL（1 blocker / 2 minor / 1 nit） | `81778627c268310d1525112896c446e8e35c2aa9` |
| 2 | G-SEC 静态复核 `SEC-STATIC-20261208T134840Z` + 真实客户端首轮日志 | `81778627c268310d1525112896c446e8e35c2aa9` | FAIL（Daemon 回包未包传输外壳，健康状态恒为 `probe_protocol_error`） | `192b9c9dfac1b6f35261e2fe3ebe1da8dec322c4` |
| 3 | 最终静态安全复核 `SEC-FINAL-20261208T135801Z` | `192b9c9dfac1b6f35261e2fe3ebe1da8dec322c4` | FAIL（错误回包外壳回显真 token） | `ec829f2d3ac26fc02aa3afc0ce1409d5c595fea9` |

## 轮次 1：G-CR findings 的修复

来源：`evidence/reviews/REVIEW-CR-I1.1-015-20261208T133421Z.md`。所有修复均落在 PCR 批准的
write_scopes 内，未改 `contracts/`、`migrations/`、`.github/workflows/` 或 `docs/tasks/tasks.yaml`。

| ID | 级别 | 问题 | 修复 | 验证方式 |
|---|---|---|---|---|
| F-1 | **blocker** | `system.shutdown` 的 correlation_id 只写入 Desktop/Daemon stdout，未进入 `OperationResult`，UI 的 “Correlation ID” 仍绑定 getStatus 的 cid；冻结场景 03 的三方对账在 UI 侧无法执行（AC-03） | `lib.rs` 给 `OperationResult` 增加契约允许的 `correlation_id` 并由 `shutdown_result()` 填入同一个 cid；`ipc.ts` 的 `OperationResultView`/`asOperationResult` 接受并校验该字段（8..=128）；`DiagnosticsPage.tsx` 新增 `Shutdown Correlation ID` 只读字段；Rust 与前端各加守护测试 | `cargo test` 的 `tc106_shutdown_result_carries_the_id_used_in_both_logs`；`pnpm --dir src test` 的 `TC-109 shutdown: the OperationResult correlation id survives to the UI contract`；真实客户端场景 03 三方逐字对账 |
| F-2 | minor | 800ms 探活预算被 connect/read/write 三个独立超时放大，理论最坏接近 2.4s | `client.rs::call()` 改为单一绝对 deadline，写入前后与读取前都用剩余时间重设 socket 超时并断言未耗尽 | `tc109_probe_budget_and_stale_threshold_are_the_frozen_values` + 真实探活路径 |
| F-3 | minor | 超长帧回了 `IPC_FRAME_TOO_LARGE` 但未按 PCR-002 断开连接 | `daemon.rs::serve()` 在写出并 flush 错误回包后直接 `return` | Rust 测试全集 + CR2 复审 |
| F-4 | nit | 客户端未严格校验入站 response 信封 | `client.rs::call()` 校验 shell/response 为对象、仅含契约字段、`jsonrpc == "2.0"`、`id` 与请求一致、`contract_version` 为字符串、result/error 恰有其一，并对 error 对象做同样白名单检查 | Rust 测试全集（真实 daemon 回包必须通过）+ CR2 复审 |

## 轮次 2：真实 IPC 回包外壳缺失的修复

来源：`evidence/security/SEC-STATIC-20261208T134840Z.md` 的越界观察，以及
`evidence/verifier/round-20261208T134230Z/logs/client-stdout.log`：Daemon 的
`[maestro-daemon] command=system.getStatus outcome=ok` 与 Desktop 的
`reason=probe_protocol_error` 成对出现，说明 Daemon 真的回了包，但 Desktop 的严格外壳解析器看不到它。

| ID | 级别 | 问题 | 修复 | 验证方式 |
|---|---|---|---|---|
| F-5 | **blocker** | `daemon.rs::serve()` 直接写裸 JSON-RPC 回包，违反 PCR-002 §3.1 的 `{"auth":…,"response":…}` 传输外壳；真实客户端健康状态恒为 `DISCONNECTED/probe_protocol_error`，AC-01/02/03 全部不可验收 | `serve()` 以 `json!({"auth": node.token, "response": response})` 写出；新增 `tc105_response_envelope_travels_inside_the_transport_shell` 以真实 loopback socket 同时断言外壳、信封与 64 KiB 断连路径相邻代码未回归 | `cargo test` 28/28；真实客户端场景 01 必须显示 `RUNNING/ok` 且 cid 与两条 `outcome=ok` 日志逐字一致 |

## 轮次 3：错误回包回显 token 的修复

来源：`evidence/security/SEC-FINAL-20261208T135801Z.md`。`192b9c9` 把所有回包都写成
`{"auth": node.token, "response": …}`，包括 `IPC_UNAUTHORIZED`；任何本机进程用错误 token 连接
都能从拒绝回包读到真 token，违反 PCR-002 R-2。

| ID | 级别 | 问题 | 修复 | 验证方式 |
|---|---|---|---|---|
| F-6 | **blocker** | 错误回包回显 runtime token | `daemon.rs::serve()` 仅在成功回包中写 `auth`，错误回包只写 `response`；新增 `tc105_unauthorized_reply_does_not_leak_the_token_through_the_shell` 用真实 loopback 断言拒绝帧既无 `auth` 也不含 token 字面量 | `cargo test` 29/29；最终 G-SEC 静态复核 + 真实客户端日志脱敏 |

另外，QA3 的 `test_doc_encoding.py` 因首轮 verifier 的 `kill-blocked-launch.txt` 为 GBK 编码而退出 1；
该文件已按 GBK→UTF-8 原样归一化（内容不变），编码守护重跑 exit 0。这是证据文件编码问题，不是产品缺陷。

## 重验要求

最终 Head `ec829f2d3ac26fc02aa3afc0ce1409d5c595fea9` 上必须重跑：G-CR（独立复审）、
G-AUTO（五条命令）、G-INT（文档/客户端契约守护、ACL、导航状态机、vite build、锁文件零漂移）、
G-CLIENT（三条冻结 GUI 场景）、G-E2E、G-SEC。旧 SHA `2ffb2df…`、`8177862…`、`192b9c9…` 上的一切证据
仅用于定位问题，不计入最终 Gate；首轮真实客户端轮次 `round-20261208T134230Z` 保留为 F-5 的发现证据。
