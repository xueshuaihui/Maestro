# TASK-I1.9-008 — 双机双 Agent 端到端协作验收

- Iteration: I1.9
- Priority: P0/P1（以 tasks.yaml 为准）
- Area: QA
- Status: ready_for_refinement
- Goal: 使用两台真实机器验证完整 Git-only 协作闭环。

## Dependencies
- TASK-I1.9-002
- TASK-I1.9-003
- TASK-I1.9-004
- TASK-I1.9-005
- TASK-I1.9-006
- TASK-I1.9-007

## Scope
- 按 ARC-007 和 AGENT-001 实施。
- 不新增独立协调服务、数据库或任务服务器。
- 更新受影响文档、脚本、CI 和测试。

## Deliverables
E2E 记录、Commit/PR/CI 证据和验收记录。

## Acceptance Criteria
不同 Agent 并行执行不同任务；重复领取失败；接管和基线门禁通过。

## Required Evidence
- PR/MR URL 和关联 Commit SHA
- 执行命令、退出码和测试结果
- 目标 Git Hosting 平台及配置说明
- 变更文件清单和已知限制


## Implementation Contract（与 tasks.yaml 同步）

**Readiness:** `ready`

### Write Scopes
- `tests/`
- `src-tauri/crates/maestro-application/tests/`

### Test Commands
```bash
cargo test --workspace
pytest tests/e2e
```

### Implementation Steps
1. 读取本卡引用的需求/设计/契约，并将实现目标限定为：在两台真实电脑上验证并发领取、失联接管、基线更新、冲突隔离、CI/PR/合并和文档追踪闭环。
2. 在声明的写入路径内实现：E2E 测试报告、Commit/PR/CI 证据、迭代验收记录。
3. 按验收条件逐条实现和自检：两台机器不同 Agent CLI 可并行完成不同任务；同一任务重复领取被拒；接管和最新基线门禁有效。
4. 为测试 ID TC-052, TC-063 增加成功、失败、边界和恢复测试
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
- `docs/05_系统总体架构.md`
- `docs/14_开发任务拆分与依赖.md`
- `docs/15_测试策略与验收计划.md`

### Contract References
- `contracts/traceability.csv`
- `contracts/commands.yaml`
- `contracts/events.yaml`
- `contracts/ipc.schema.json`

