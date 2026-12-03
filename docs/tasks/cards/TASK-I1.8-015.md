# TASK-I1.8-015 — 通知投影与人工关注事件端到端验收

| 属性 | 值 |
|---|---|
| 迭代 | I1.8 |
| 优先级 | P0 |
| 领域 | QA |
| 负责角色 | QA |
| 验收角色 | Product/Tech Lead |
| 建议估点 | 3 SP（Kickoff 重新估算） |
| 状态 | ready_for_refinement |
| 依赖 | TASK-I1.8-013, TASK-I1.8-014 |
| 测试 | TC-046 |

## 目标
通知投影与人工关注事件端到端验收，使人工关注事件能够及时进入可追踪、可操作的收件箱。

## 实现范围
对审批、权限、失败/中断、Dispatch Unknown、Rework Escalated 和验收待办执行真实事件到 Inbox/OS 的链路测试；覆盖重复、乱序、重放、Daemon 重启、偏好关闭和权限拒绝。

## 交付物
通知验收报告、事件/通知 ID 对照、OS 权限矩阵、脱敏检查结果。

## 验收标准
TC-046 全部通过；p95 本地 Inbox 可见时间满足 NFR；OS 不可用时 Inbox 仍可用；无敏感字段泄漏。

## 测试要求
实现并运行：TC-046。测试需附 Event ID、Notification ID、时间戳、权限条件和脱敏证据。

## 完成定义
- 契约、Schema、实现和 UI 一致。
- 迁移可从 v1.1.0 数据库安全升级，备份/恢复通过。
- 事件消费幂等，重放和重启不重复通知。
- Pull Request 引用本任务 ID，Reviewer 逐条检查验收标准。

## 关联权威文档
- `docs/02_产品需求规格说明书.md`
- `docs/03_信息架构与页面交互规格.md`
- `docs/09_持久化数据模型.md`
- `docs/10_IPC_API与事件契约.md`
- `docs/27_通知与人工干预中心设计.md`
- `docs/15_测试策略与验收计划.md`

## 关联机器契约
- `contracts/schema.sql`
- `contracts/commands.yaml`
- `contracts/events.yaml`
- `contracts/ipc.schema.json`
- `contracts/traceability.csv`

## Definition of Ready
- 依赖任务已验收或有明确带入决策。
- 目标 OS 的 notification capability、权限模型及降级行为已通过 ADR/Spike 确认。
- 所有 Schema 和命令样例 fixture 已通过校验。

## 评审交付要求
- PR 引用 `TASK-I1.8-015`。
- 附迁移验证、契约测试、UI 状态截图或录屏、事件与通知对照。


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
1. 读取本卡引用的需求/设计/契约，并将实现目标限定为：对审批、权限、失败/中断、Dispatch Unknown、Rework Escalated 和验收待办执行真实事件到 Inbox/OS 的链路测试；覆盖重复、乱序、重放、Daemon 重启、偏好关闭和权限拒绝。
2. 在声明的写入路径内实现：通知验收报告、事件/通知 ID 对照、OS 权限矩阵、脱敏检查结果。
3. 按验收条件逐条实现和自检：TC-046 全部通过；p95 本地 Inbox 可见时间满足 NFR；OS 不可用时 Inbox 仍可用；无敏感字段泄漏。
4. 为测试 ID TC-046 增加成功、失败、边界和恢复测试
5. 若涉及 Schema/IPC/Event/Artifact，先更新契约和 migration，再实现 Repository/Service/Handler/UI
6. 运行本卡 test_commands，记录每条命令 exit code、测试 ID 和证据引用

### Failure Cases
- 输入/状态不满足前置条件时拒绝执行并返回稳定错误码
- 重复命令/事件不得重复产生副作用（幂等）
- 权限不足、依赖未完成或资源冲突必须阻止状态推进
- 进程/Daemon 中断后保留检查点和历史记录，不覆盖已有结果

### Design References
- `docs/02_产品需求规格说明书.md`
- `docs/03_信息架构与页面交互规格.md`
- `docs/09_持久化数据模型.md`
- `docs/10_IPC_API与事件契约.md`
- `docs/27_通知与人工干预中心设计.md`
- `docs/15_测试策略与验收计划.md`

### Contract References
- `contracts/traceability.csv`
- `contracts/commands.yaml`
- `contracts/events.yaml`
- `contracts/ipc.schema.json`

