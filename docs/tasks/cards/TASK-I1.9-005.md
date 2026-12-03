# TASK-I1.9-005 — Git Preflight、分支和 Worktree 标准化

- Iteration: I1.9
- Priority: P0/P1（以 tasks.yaml 为准）
- Area: Developer Experience
- Status: ready_for_refinement
- Goal: 实现开工/恢复/提交前的 Git 版本和任务快照检查。

## Dependencies
- TASK-I1.9-001

## Scope
- 按 ARC-007 和 AGENT-001 实施。
- 不新增独立协调服务、数据库或任务服务器。
- 更新受影响文档、脚本、CI 和测试。

## Deliverables
Preflight 脚本、分支/Worktree 模板。

## Acceptance Criteria
过期 Claim、任务变化、依赖未合并、dirty 工作区阻断开工。

## Required Evidence
- PR/MR URL 和关联 Commit SHA
- 执行命令、退出码和测试结果
- 目标 Git Hosting 平台及配置说明
- 变更文件清单和已知限制


## Implementation Contract（与 tasks.yaml 同步）

**Readiness:** `ready`

### Write Scopes
- `docs/`
- `templates/`
- `tests/`

### Test Commands
```bash
python tests/test_document_contracts.py
python tests/test_doc_encoding.py
```

### Implementation Steps
1. 读取本卡引用的需求/设计/契约，并将实现目标限定为：实现开工/恢复/PR 前远程同步、任务快照校验、分支和 Worktree 隔离脚本。
2. 在声明的写入路径内实现：preflight 脚本、分支模板、工作区清单。
3. 按验收条件逐条实现和自检：过期 Claim、任务规格变化、依赖未合并、dirty worktree 均阻止开工。
4. 为测试 ID TC-056, TC-057 增加成功、失败、边界和恢复测试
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

