# TASK-I1.1-006 — Event Store、Outbox 与 Cursor 基础设施

| 属性 | 值 |
|---|---|
| 迭代 | I1.1 |
| 优先级 | P0 |
| 领域 | Reliability |
| 负责角色 | Daemon |
| 验收角色 | QA |
| 建议估点 | 8 SP（Kickoff 重新估算） |
| 状态 | completed |
| 依赖 | TASK-I1.1-005、TASK-I1.1-017 |
| 测试 | TC-024、TC-026、TC-041、TC-105、TC-106、TC-109 |

## 目标
Event Store、Outbox 与 Cursor 基础设施 的目标是为 Maestro V1.0 提供可验收的端到端能力，不以单纯提交代码作为完成标准。

## 实现范围
实现 append-only events、游标、outbox leases、事件去重和 command idempotency 表 Repository。

## 交付物
EventService/Outbox worker skeleton。

## 验收标准
- [x] AC-01：event cursor 单调
- [x] AC-02：相同 event_id 去重
- [x] AC-03：Outbox 重启后可恢复且未知动作不盲重发

## 测试要求
实现对应测试：TC-024, TC-026, TC-041。测试必须覆盖成功路径和至少一个关键失败/冲突路径；结果写入该迭代 session 记录。

## 强制真实客户端操作验证（V1.9.2）
- **必须执行：** `required=true`；验证角色：`client_operation_verifier`；客户端类型：`maestro_desktop_client`。
- **入口：** `Maestro Desktop Client：功能页面或开发诊断页`
- **场景清单：** `Task Execution Plan 中冻结的 client_validation.scenarios`
- **场景覆盖：** 每条 AC-xx 至少对应一个独立 scenario；Planner 必须在 Task Execution Plan 中冻结 GUI 前置条件、具体操作步骤、预期结果、失败/恢复路径和清理步骤。
- **必须由独立 Client Operation Verifier 逐条执行；禁止 Mock/API-only/CLI-only/截图审阅/Implementer 自测替代：**
- `CLIENT-TASK-I1.1-006-01` — 从真实客户端界面操作并验证：event cursor 单调（验收引用：AC-01）
- `CLIENT-TASK-I1.1-006-02` — 从真实客户端界面操作并验证：相同 event_id 去重（验收引用：AC-02）
- `CLIENT-TASK-I1.1-006-03` — 从真实客户端界面操作并验证：Outbox 重启后可恢复且未知动作不盲重发（验收引用：AC-03）
- **证据：** `tested_commit_sha_equal_pr_head_sha`、`client_build_id_and_version`、`os_version_architecture_and_runtime_profile`、`tester_session_id_and_timestamp`、`scenario_steps_expected_actual_and_pass_fail`、`screenshots_or_screen_recording`、`sanitized_client_daemon_host_logs`、`evidence_artifact_refs`。
- **修复闭环：** 任一验证方式发现问题均回交 Fix Implementer；每次修复产生新 Head SHA 后，旧证据全部失效，必须在新 SHA 上重跑完整必需验证矩阵直至全部 PASS。

## 完成定义
- 真实客户端操作验证报告 PASS，且 tested_commit_sha、client_build_id 对应本次 PR Head SHA。
- CR、QA、客户端真实操作验证及适用的 E2E/安全/性能/可访问性验证全部通过。
- 修复产生新 Head SHA 后，本任务完整必需验证矩阵已重跑并全部通过。
- 对应实现与 `contracts/` / `docs/` 契约一致。
- 需要数据库变更时提交 migration 和升级测试。
- 日志携带 correlation_id，禁止记录密钥和私有推理内容。
- PR 链接该 Task ID，责任 reviewer 通过。
- 更新任务状态、追踪矩阵和实际测试证据。

## 关联权威文档
- `docs/02_产品需求规格说明书.md`
- `docs/04_领域模型与业务规则.md`
- `docs/14_开发任务拆分与依赖.md`
- `docs/15_测试策略与验收计划.md`

- `docs/44_每迭代真实客户端验证与开发修复全验证闭环规范.md`（每任务验证矩阵和真实客户端闭环）

## 关联机器契约
- `contracts/traceability.csv`
- `contracts/commands.yaml`
- `contracts/events.yaml`
- `contracts/ipc.schema.json`

## Definition of Ready
- 依赖任务已验收，或迭代负责人记录了明确的并行/临时 Mock 决策。
- 本任务的输入、输出、边界和验收条件已由负责人与验收角色确认。
- 需修改的 JSON Schema / SQL / command / event 已有明确版本与兼容策略。
- 测试环境、fixture、测试数据和本地权限已准备。
- 如实现范围改变数据模型或行为语义，先创建 ADR/Revision，再开始代码修改。

## 评审交付要求
- Pull Request 标题或描述引用本 Task ID。
- PR 描述列出实际修改模块、迁移/契约变更、测试命令及结果、已知限制。
- Reviewer 按本卡验收条件逐条勾选；未通过项不得以“代码已合并”视为完成。


## Implementation Contract（与 tasks.yaml 同步）

**Readiness:** `ready`

### Write Scopes
- `tests/`
- `src-tauri/crates/maestro-application/tests/`
- `src-tauri/crates/maestro-application/src/events/`
- `src-tauri/crates/maestro-application/src/lib.rs`
- `src-tauri/crates/maestro-infrastructure/src/sqlite/`
- `src-tauri/desktop/`
- `src/src/features/diagnostics/`
- `src/src/shared/api/ipc.ts`
- `src/src/ipc.test.ts`
- `src/src/app/`
- `docs/`

### Test Commands
```bash
cargo test --workspace
cargo clippy --workspace -- -D warnings
pnpm --dir src test
pnpm --dir src run typecheck
cargo test --manifest-path src-tauri/desktop/Cargo.toml
python tests/test_document_contracts.py
python tests/test_client_validation_contracts.py
```

### Implementation Steps
1. 读取本卡引用的需求/设计/契约，并将实现目标限定为：实现 append-only events、游标、outbox leases、事件去重和 command idempotency 表 Repository。
2. 在声明的写入路径内实现：EventService/Outbox worker skeleton。
3. 按验收条件逐条实现和自检：event cursor 单调；相同 event_id 去重；Outbox 重启后可恢复且未知动作不盲重发。
4. 为测试 ID TC-024, TC-026, TC-041 增加成功、失败、边界和恢复测试
5. 若涉及 Schema/IPC/Event/Artifact，先更新契约和 migration，再实现 Repository/Service/Handler/UI
6. 运行本卡 test_commands，记录每条命令 exit code、测试 ID 和证据引用

### Failure Cases
- 输入/状态不满足前置条件时拒绝执行并返回稳定错误码
- 重复命令/事件不得重复产生副作用（幂等）
- 权限不足、依赖未完成或资源冲突必须阻止状态推进
- 进程/Daemon 中断后保留检查点和历史记录，不覆盖已有结果

### Design References
- `docs/02_产品需求规格说明书.md`
- `docs/04_领域模型与业务规则.md`
- `docs/14_开发任务拆分与依赖.md`
- `docs/15_测试策略与验收计划.md`

### Contract References
- `contracts/traceability.csv`
- `contracts/commands.yaml`
- `contracts/events.yaml`
- `contracts/ipc.schema.json`

