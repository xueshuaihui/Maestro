# TASK-I1.9-006 — Git Claim 租约、心跳和接管工具

- Iteration: I1.9
- Priority: P0/P1（以 tasks.yaml 为准）
- Area: Git Collaboration
- Status: ready_for_refinement
- Goal: 实现 Claim 心跳、租约到期、epoch 和接管记录。

## Dependencies
- TASK-I1.9-003

## Scope
- 按 ARC-007 和 AGENT-001 实施。
- 不新增独立协调服务、数据库或任务服务器。
- 更新受影响文档、脚本、CI 和测试。

## Deliverables
心跳/接管脚本、故障演练。

## Acceptance Criteria
旧 epoch 不能合并；租约过期不被误判为进程停止。

## Required Evidence
- PR/MR URL 和关联 Commit SHA
- 执行命令、退出码和测试结果
- 目标 Git Hosting 平台及配置说明
- 变更文件清单和已知限制


## Implementation Contract（与 tasks.yaml 同步）

**Readiness:** `ready`

### Write Scopes
- `.maestro/`
- `tests/git_collaboration/`

### Test Commands
```bash
python tests/test_git_ref_cas.py
python tests/test_git_collaboration_contract.py
```

### Implementation Steps
1. 读取本卡引用的需求/设计/契约，并将实现目标限定为：实现 Claim 心跳、过期判定、Epoch 递增、旧 Worker 恢复保护和接管记录。
2. 在声明的写入路径内实现：lease/heartbeat/takeover 脚本及故障演练记录。
3. 按验收条件逐条实现和自检：过期 Claim 可接管；新 Epoch 生效后旧 Worker 的 PR 被拒；不能把租约过期等同进程已停止。
4. 为测试 ID TC-058, TC-059 增加成功、失败、边界和恢复测试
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

