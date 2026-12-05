# TASK-I2.0-001 — 集成官方 ACP Rust SDK v1 并建立通用客户端 Adapter

| 属性 | 值 |
|---|---|
| 迭代 | I2.0 |
| 优先级 | P0 |
| 领域 | Adapter/ACP |
| 负责角色 | Adapter |
| 验收角色 | Tech Lead |
| 就绪度 | ready |
| 状态 | ready_for_refinement |
| 估点 | 8 SP（Kickoff 可重估，不改变范围） |
| 依赖 | 无 |
| 测试 | TC-064、TC-065、TC-066、TC-105、TC-106、TC-109 |

## 目标
引入 agent-client-protocol 官方 Rust SDK，固定稳定 ACP v1；建立 SDK 包装、ProcessSupervisor、typed connection、Capability Snapshot、Host adapter contract 和 Mock ACP Agent Test Harness。Mock Harness 用于验证 Maestro Adapter，不得将模拟通过标记为真实 Host 兼容。

## 写入范围（硬约束）
- `src-tauri/crates/maestro-adapters/src/acp/`
- `src-tauri/crates/maestro-adapters/tests/acp/`
- `tests/acp/mock_agent/`
- `.github/workflows/acp-adapter-compatibility.yml`
- `src-tauri/Cargo.toml`
- `src-tauri/Cargo.lock`

## 互斥资源
- `acp-sdk-dependency`
- `adapter-port-contract`

## 实施步骤
1. 核对官方 SDK v1 stable API 与许可证
2. 添加精确依赖并提交 Cargo.lock
3. 定义 Maestro AgentRuntimePort，不向 Domain 暴露 SDK 类型
4. 实现 v1 initialize 和 Host capability snapshot
5. 建立 typed message fixtures 与错误映射
6. 建立 Mock Agent 场景：正常生命周期、权限批准/拒绝、Session 复用/隔离、Resume/不支持、Prompt 响应丢失、Cancel race、崩溃、超时、重复事件、stdout 污染
7. 配置 Linux/macOS/Windows CI 执行同一套 Mock Contract Suite；归档 OS、toolchain、Cargo.lock hash 和测试报告

## 验收标准
- [ ] AC-01：Maestro 不再手写 ACP JSON-RPC framing
- [ ] AC-02：SDK 类型仅在 adapters/acp 内
- [ ] AC-03：v1 initialize/prompt/cancel/close 测试通过
- [ ] AC-04：v2 feature 默认关闭

## 测试命令
```bash
cargo test -p maestro-adapters acp::
cargo clippy -p maestro-adapters -- -D warnings
# CI 在 ubuntu-latest / macos-latest / windows-latest 运行同一测试集
cargo test -p maestro-adapters --test acp_mock_contract
```

## 失败场景
- Host 不支持 ACP 时返回 unsupported，不伪装成功
- 协商版本不匹配时 fail closed
- stdout 混入非 JSON-RPC 数据时断开并生成脱敏诊断

## 交付证据
- Cargo.lock SDK 版本
- SDK v1 contract tests
- license notice
- Mock Agent fixture 与 Adapter Contract Suite 报告
- Linux/macOS/Windows CI 报告及 Artifact
- 真实 Host profile 测试记录（由 TASK-I2.0-009 完成；不可用时明确标记 BLOCKED/NOT_TESTED）

## 关联文档
- `docs/06_CLI扫描与ACP适配器方案.md`
- `docs/36_ACP通用客户端SDK集成与Adapter实现规范.md`
- `docs/39_ACP_Host与操作系统兼容性测试规范.md`
- `contracts/schemas/`

## 强制真实客户端操作验证（V1.9.2）
- **必须执行：** `required=true`；验证角色：`client_operation_verifier`；客户端类型：`maestro_desktop_client`。
- **入口：** `Maestro Desktop Client：功能页面或开发诊断页`
- **场景清单：** `Task Execution Plan 中冻结的 client_validation.scenarios`
- **场景覆盖：** 每条 AC-xx 至少对应一个独立 scenario；Planner 必须在 Task Execution Plan 中冻结 GUI 前置条件、具体操作步骤、预期结果、失败/恢复路径和清理步骤。
- **必须由独立 Client Operation Verifier 逐条执行；禁止 Mock/API-only/CLI-only/截图审阅/Implementer 自测替代：**
- `CLIENT-TASK-I2.0-001-01` — 从真实客户端界面操作并验证：Maestro 不再手写 ACP JSON-RPC framing（验收引用：AC-01）
- `CLIENT-TASK-I2.0-001-02` — 从真实客户端界面操作并验证：SDK 类型仅在 adapters/acp 内（验收引用：AC-02）
- `CLIENT-TASK-I2.0-001-03` — 从真实客户端界面操作并验证：v1 initialize/prompt/cancel/close 测试通过（验收引用：AC-03）
- `CLIENT-TASK-I2.0-001-04` — 从真实客户端界面操作并验证：v2 feature 默认关闭（验收引用：AC-04）
- **证据：** `tested_commit_sha_equal_pr_head_sha`、`client_build_id_and_version`、`os_version_architecture_and_runtime_profile`、`tester_session_id_and_timestamp`、`scenario_steps_expected_actual_and_pass_fail`、`screenshots_or_screen_recording`、`sanitized_client_daemon_host_logs`、`evidence_artifact_refs`。
- **修复闭环：** 任一验证方式发现问题均回交 Fix Implementer；每次修复产生新 Head SHA 后，旧证据全部失效，必须在新 SHA 上重跑完整必需验证矩阵直至全部 PASS。

## 完成定义
- 真实客户端操作验证报告 PASS，且 tested_commit_sha、client_build_id 对应本次 PR Head SHA。
- CR、QA、客户端真实操作验证及适用的 E2E/安全/性能/可访问性验证全部通过。
- 修复产生新 Head SHA 后，本任务完整必需验证矩阵已重跑并全部通过。
- PR 标题/描述引用 Task ID。
- 所有写入路径均在 write_scopes 内。
- 关联契约、迁移、测试和追踪矩阵同步更新。
- Reviewer 逐条验收；未通过项不得标记 Done。

## 强制验证规范
- `docs/44_每迭代真实客户端验证与开发修复全验证闭环规范.md`（每任务验证矩阵和真实客户端闭环）

