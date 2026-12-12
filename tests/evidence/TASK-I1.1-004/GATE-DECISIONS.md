# GATE-DECISIONS — TASK-I1.1-004（本地 IPC Gateway 与调用方鉴权）

| 属性 | 值 |
|---|---|
| 任务 | TASK-I1.1-004 |
| PR | #101 |
| 验证 Head SHA | 59900d99b3ea833df346cea356409d006e751aee |
| 基线（claim） | 4e8ac21c（PR #99 合并） |
| 裁定日期 | 2026-12-13T10:40:00Z + 8 时区 |

## 1. 身份

- 验证基于 PR Head `59900d99`（含修复提交；初版 `a03c86f8` 时期的证据保留在 `verifier/round-20261213-final/logs/head-a03c86f8/`，按修复闭环规范由新 SHA 轮次全面重跑并取代）。
- 真实客户端构建：`cargo build --release`，二进制 sha256 `b13b47de…`，嵌入 Commit 命中 `59900d99`，Build ID `6b1db391-59900d9`（E2E 与 G-CLIENT 双侧一致）。

## 2. 六门决策

| 门 | 结论 | 证据 |
|---|---|---|
| G-AUTO / CI | PASS | CI 6/6（69024550528 于 59900d99）；cargo test --workspace 全绿（含 maestro-ipc 35 单测 + 11 集成）；clippy -D warnings 干净；fmt 干净 |
| G-CR | 批准 | 初评发现 1 MAJOR（JSON 递归无深度限制）→ 已修复 → 修复增量复核 APPROVED（7/7 检查点 PASS）；逐文件评级通过 |
| G-SEC | 通过（无未修复残留） | 初评发现 MAJOR-1 → 已修复；鉴权（定长比较无短路、token 零回显线上验证）、帧封顶、拒绝路径、写范围合规全部 PASS；修复增量复核 APPROVED |
| G-CLIENT | PASS（3/3 场景、15/15 步骤） | S01 AC-01 6/6：GUI 启动 daemon 到 RUNNING/READY/心跳递增/PID 对账，event.replay 与 system.getStatus 信封 fail-closed + correlation_id 对账；S02 AC-02 5/5：失效 token 竞窗夹具，GUI 显示 IPC_UNAUTHORIZED/DISCONNECTED，日志零回显（真/伪造 token 双验证），恢复后 IPC 正常；S03 AC-03 4/4：EventPage 字段集精确、无外壳键泄漏、渲染行与 raw JSON 一致。证据：verifier/round-20261213-final/（15 张截图、scenario-steps.ndjson、secret-scan files=93 hits=0） |
| G-E2E | PASS（33/33 断言） | 真实 daemon 链路；外壳字段集证明（请求 {auth,request}、响应 {auth,response}，response 信封 {jsonrpc,id,result,contract_version}）；错误 token IPC_UNAUTHORIZED；64 KiB 边界精确（65537 拒 / 65536 过）；无效 UTF-8 拒绝连接存活；db/event 业务对账 drift=0（013 基线）；证据 e2e/E2E-I1.1-004-20261213.md |
| G-INTEGRATION | PASS | desktop 78 lib + 4 集成测试（含 supervisor_live 真实 daemon 回归）保持全绿；重复协议实现删除后 015 接线不受影响 |

## 3. 修复闭环记录

1. `a03c86f8` 初版实现 → CI 6/6 → 初评发现 MAJOR（栈溢出 DoS：63 KiB 深嵌套帧穿过 64 KiB 帧帽在解析阶段溢出，且解析在鉴权之前）
2. `59900d99` 修复（MAX_DEPTH=128，实测 127 层通过 / 128 层拒绝；O(1) 重复键；UNKNOWN_METHOD 回显截断；3 个新测试含服务器生存验证）→ CI 6/6 → 修复增量复核 APPROVED → G-CLIENT / G-E2E 全部在新 SHA 重跑

## 4. 非阻塞残留（登记备案）

- `json.rs` 重复键检测存在一次冗余 `key.clone()`（纯性能，无正确性影响）
- G-CR 备案：两处 Protocol 文案微变（无测试依赖旧文案）；`auth.rs` 空串边界实际不可达（真实 token 为 32 位 hex）
- G-CR 备案：desktop 派发按 PCR-001-004 限定未迁移（宽 dispatch + maestro-ipc 外壳复用已在 ADR 收敛路径声明）
- Windows 真实主机验证 NOT_TESTED（`not_tested_declaration_when_host_missing`，两轮均已声明）；Windows/Linux 下 E2E 主机缺失不影响本机核心逻辑（跨平台 std loopback）

## 5. 结论

TASK-I1.1-004 所有 AC（AC-01 所有命令经过 Daemon / AC-02 非授权连接被拒 / AC-03 协议 payload 与 transport 解耦）与三条冻结客户端场景全部验证通过，具备合并条件。
