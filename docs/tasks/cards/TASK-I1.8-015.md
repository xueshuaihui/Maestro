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
