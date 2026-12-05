# TASK-I0.1-005 实现者证据摘要

- claim: `claim-i0.1-005-a-6efa37b5`（epoch 1）
- 结论先行：**整体 NOT_TESTED**。本摘要只固化真实探测观测与实现者自测（HARNESS_OBSERVED）；client Gate（独立 client_operation_verifier 的真实客户端操作，DOC-044 §7-8）尚未执行，因此没有任何条目被写成 PASS。
- capability matrix 聚合：**Supported=1 / Unsupported=3 / Unknown=7**（共 11 条）。

## 问题

在真实 host（codebuddy 2.189.0，stdio NDJSON，ACP v1）上探测 Session 生命周期各方法的存在性与可用性，并把观测固化为可独立验证的 capability matrix，杜绝把 auth 失败、参数校验失败或未观测事件升级为能力成功。

## 方法

- 探测环境：macOS 26.6.2 x86_64，rustc/cargo 1.98.1；host 二进制 sha256 `97534c78…56227`（沿用 004 host-profile 记录）；probe cwd=`/tmp/acp-005-probe`；权限请求策略 auto-deny，但本次从未被触发。
- DoR 阶段用一次性 python 脚本对真实 `codebuddy --acp` 进程逐条发送 JSON-RPC（脚本不入库）；两次独立进程运行。观测全部固化在 `fixtures/lifecycle-observations.json`。
- 实现阶段实现 `acp-lifecycle-probe`（`--print-evidence`），从 fixtures 加载并校验矩阵（计数聚合、诚实不变量：除 handshake 外不得有任何 Supported；cancel 不得被当作完成事件；auth 阻断路径必须保持 Unknown），输出确定性 JSON 指纹。

## 结果（矩阵 1/3/7）

| status | entries |
|---|---|
| Supported (1) | initialize_and_restart_handshake（两次真实进程 initialize 均成功，protocolVersion=1） |
| Unsupported (3) | session_cancel、session_close、session_list（均 -32601 Method not found；list 用 {} 与无 params 两种形态各一次） |
| Unknown (7) | session_new（-32000 auth；对照缺 mcpServers 得 -32602）、session_prompt（-32603 Session not found）、completion_event_session_update（NOT_OBSERVED）、permission_request（NOT_OBSERVED）、session_resume（-32602 缺 cwd → -32000 auth）、session_load（-32000 auth）、restart_continuity（auth 阻断跨进程连续性） |

实现者自测（cargo test，7 个测试全过，HARNESS_OBSERVED 而非 PASS）：TC-013、TC-027、TC-034、计数聚合、负向用例（篡改计数/越权升 Supported/空 evidence_ref 均被校验器拒绝）、evidence 确定性。

## 限制与诚实注记

1. **auth 端到端阻断**：new/load/resume 全部 -32000 Authentication required，从未取得真实 sessionId，从未向模型发送任何真实 prompt。
2. **-32601 三方法**：cancel/close/list 实测方法不存在，这是 Unsupported 的直接证据，不得降级为 Unknown，也不得补造成功路径。
3. **NOT_OBSERVED**：session/update（含 stopReason）与 session/request_permission 整个探测期间均未到达；auto-deny 策略就绪但从未触发。未伪造任何事件。
4. **实现者自测仅 HARNESS_OBSERVED**：不构成 PASS；整体 status 保持 NOT_TESTED。
5. **client gate 状态：NOT_TESTED**——10 条 CLIENT-TASK-I0.1-005-01..10 全部待独立 client_operation_verifier 在 001 Harness 上执行并归档证据（evidence/runs/<verifier>/）。Mock/API-only/CLI-only/截图审阅/实现者自测均不构成 client 操作证据。
6. authMethods 仅为 host 返回 id 列表（[iOA, external, internal, selfhosted]），不代表已登录或已授权。
7. 无录屏计划：本 spike 的实现者侧证据是机器指纹（--print-evidence）与 fixture 文件，不替代 GUI 观察；截图/日志归档属于验证者 run。
