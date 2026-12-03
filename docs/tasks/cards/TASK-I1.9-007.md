# TASK-I1.9-007 — PR 合并门禁与最新基线验证

- Iteration: I1.9
- Priority: P0/P1（以 tasks.yaml 为准）
- Area: CI/CD
- Status: ready_for_refinement
- Goal: 实现 PR Claim、任务元数据、最新基线、测试和合并门禁。

## Dependencies
- TASK-I1.9-005
- TASK-I1.9-006

## Scope
- 按 ARC-007 和 AGENT-001 实施。
- 不新增独立协调服务、数据库或任务服务器。
- 更新受影响文档、脚本、CI 和测试。

## Deliverables
CI workflows、分支保护和门禁测试。

## Acceptance Criteria
无效 Claim/旧基线/CI 失败/未审批均禁止合并。

## Required Evidence
- PR/MR URL 和关联 Commit SHA
- 执行命令、退出码和测试结果
- 目标 Git Hosting 平台及配置说明
- 变更文件清单和已知限制


## Implementation Contract（与 tasks.yaml 同步）

**Readiness:** `ready`

### Write Scopes
- `.github/workflows/`
- `.maestro/scripts/ci/`

### Test Commands
```bash
python tests/test_document_contracts.py
python tests/test_hosting_profile.py
```

### Implementation Steps
1. 读取本卡引用的需求/设计/契约，并将实现目标限定为：配置默认分支保护、PR 元数据校验、最新基线检查、CI、串行合并和完成状态回写。
2. 在声明的写入路径内实现：CI workflows、branch protection 配置、Merge Gate 测试。
3. 按验收条件逐条实现和自检：旧基线、无效 Claim、缺少测试、未审批 PR 均不能合并；main 无直接 Agent push。
4. 为测试 ID TC-060, TC-061 增加成功、失败、边界和恢复测试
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

