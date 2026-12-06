# TASK-I0.1-006 — 多会话并发与事件路由隔离实验摘要

整体状态：**PASS（验证闭环完成）**。独立 client Gate 已运行：verifier run `VERIF006-20261206T024828Z-bc0e` 在真实 001 Harness GUI 逐条执行三条冻结场景，3/3 PASS（`VERIFIER VERDICT: PASS`）。能力结论保持诚实：矩阵三条 entry 仍为 Unknown（counts 0/0/3），PASS 指验证执行闭环完成，不改变能力状态。

## 问题

验证三个独立 AC：

- AC-01/SC-01：会话事件能否按 Host Session 正确路由。
- AC-02/SC-02：一个请求/会话的异常是否会污染其他 Session。
- AC-03/SC-03：能否限制写入 Profile。

## 方法

在机 A 的真实 `codebuddy --acp` 2.189.0（stdio NDJSON、ACP v1、cwd=`/tmp/acp-006-probe`）上批量并发发送 JSON-RPC 请求，观测被冻结到 `fixtures/concurrency-observations.json`：

- Scenario A：id=10/11/12 三个不同 cwd 的 `session/new`。
- Scenario B：id=20/21/22/23 混合 auth 错误、缺 `mcpServers` 的 `-32602`、`session/list` 的 `-32601`、另一个 auth 错误。
- Scenario C：id=30/31/32 混合 `session/cancel` 的 `-32601`、`session/new` 的 `-32000`、不存在 sessionId 的 `session/prompt` `-32603`。
- Scenario D：round2 id=60/61/62、round3 id=70/71/72 重复验证 id 关联稳定性。
- Phase F：kill 后新进程再次 `initialize`。
- 自发事件：`session_update=[]`、`session_request_permission=[]`，计数均为 0。

防伪造规则：不写 token/密钥；不伪造 sessionId、session/update、stopReason、request_permission/grant/deny、Profile 写入事件；不向模型发送真实 prompt；auth 失败、参数校验失败、方法不存在、`NOT_OBSERVED` 均不升格为成功。

## 结果

`fixtures/isolation-matrix.json` 恰含三条 entry，聚合为 `supported=0 / unsupported=0 / unknown=3`：

| Entry | 冻结结论 | 可观测事实 |
| --- | --- | --- |
| SC-01 / AC-01 | **Unknown** | 代理层 JSON-RPC id 关联 `OBSERVED`；`session_update=NOT_OBSERVED`。四批 ids_returned 与 request_ids 精确匹配，但 auth 阻断真实 session 建立，不能声称真实 Host Session 事件路由已验证。 |
| SC-02 / AC-02 | **Unknown** | `request_level_isolation=OBSERVED`，`session_level_isolation=Unknown`。`-32602/-32601/-32603` 未污染同批其他请求且 ids 精确匹配；无真实 session，不能升级为真实 Session 间无污染。 |
| SC-03 / AC-03 | **Unknown / NOT_OBSERVED** | `permission_events=NOT_OBSERVED`。auto-deny 策略就绪但从未被调用，无权限请求、grant/deny 或 Profile 写入事件可引用。 |

`cargo test --manifest-path spikes/i0.1/TASK-I0.1-006/Cargo.toml` 全部通过（TC-014、TC-041、计数聚合、负向拒绝、ids 精确匹配、确定性与坏输入）；`cargo clippy --all-targets -- -D warnings` 与 `cargo build` 均 exit 0。`--print-evidence` 输出确定性 JSON：protocolVersion=1、两份 fixture sha256、0/0/3 counts、每条 entry 的 id/status/关键字段、evidence_digest。

## 限制与结论

- `session/new` 全程 `-32000 Authentication required`，没有真实 sessionId，也没有真实 prompt。
- `session/list`、`session/cancel` 返回 `-32601 Method not found`；缺 `mcpServers` 返回 `-32602 Invalid params`；不存在 sessionId 的 `session/prompt` 返回 `-32603 Internal error`。这些都是失败观测，不是能力成功。
- 自发事件全程未观测；没有重复事件可用来声称 TC-041 成功，只验证“不伪造”路径。
- Phase F 重启后 `initialize` 恢复 protocolVersion=1，但 `session/new` 仍 `-32000`，无残留可用 session。
- 无录屏计划；二进制指纹和本机自测只报告适配器操作结果，不能替代 GUI 操作证据。
- 三条 client 场景已由独立 verifier 于 2026-12-06T02:43–02:46Z 在真实 001 Harness（Build 0.1.0 (b542feb)）逐条执行并归档（`evidence/runs/VERIF006-20261206T024828Z-bc0e/`：11 张截图 sha256/bytes 复核一致 + obs/result-01..03.txt + VERIFIER-REPORT.md），verdict 全 PASS。honest gaps：AX/CGEvent 模拟输入无人工操作、NSOpenPanel 键盘乱码改用文件浏览器导航、006 adapter 经 Rescan 注册（快照过期恢复）、009 adapter discovery 拒绝仅记录。
