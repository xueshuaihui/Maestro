# TASK-I1.4-001 — Work Item/Revision 与 Project Repository Snapshot

| 属性 | 值 |
|---|---|
| 迭代 | I1.4 |
| 优先级 | P0 |
| 领域 | Work Item |
| 负责角色 | Domain/Daemon |
| 验收角色 | Product |
| 建议估点 | 5 SP（Kickoff 重新估算） |
| 状态 | ready_for_refinement |
| 依赖 | TASK-I1.3-001, TASK-I1.3-005 |
| 测试 | TC-005, TC-006 |

## 目标
Work Item/Revision 与 Project Repository Snapshot 的目标是为 Maestro V1.0 提供可验收的端到端能力，不以单纯提交代码作为完成标准。

## 实现范围
实现 Work Item create/update/revision，保存主 Repository、base commit、输入附件和验收标准。

## 交付物
WorkItemService/Repository。

## 验收标准
需求更新创建新 Revision；旧 Revision/Run 快照不可变。

## 测试要求
实现对应测试：TC-005, TC-006。测试必须覆盖成功路径和至少一个关键失败/冲突路径；结果写入该迭代 session 记录。

## 完成定义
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
- `docs/09_持久化数据模型.md`
- `contracts/schema.sql`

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
