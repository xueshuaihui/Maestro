# TASK-I1.2-010 — Adapter Contract Harness 与 CLI 详情 UI

| 属性 | 值 |
|---|---|
| 迭代 | I1.2 |
| 优先级 | P0 |
| 领域 | Adapter/UI |
| 负责角色 | QA |
| 验收角色 | Desktop |
| 建议估点 | 5 SP（Kickoff 重新估算） |
| 状态 | ready_for_refinement |
| 依赖 | TASK-I1.2-007, TASK-I1.2-008, TASK-I1.2-009 |
| 测试 | TC-015, TC-027, TC-043 |

## 目标
Adapter Contract Harness 与 CLI 详情 UI 的目标是为 Maestro V1.0 提供可验收的端到端能力，不以单纯提交代码作为完成标准。

## 实现范围
为 mock/real Host 建立相同合同测试；实现 CLI 详情、能力、健康、错误和重检页面。

## 交付物
Contract Harness、P00 detail drawer。

## 验收标准
所有声明支持能力有测试；不支持项显示原因；不同 Host fixture 共用接口。

## 测试要求
实现对应测试：TC-015, TC-027, TC-043。测试必须覆盖成功路径和至少一个关键失败/冲突路径；结果写入该迭代 session 记录。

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
- `docs/06_CLI扫描与ACP适配器方案.md`
- `docs/03_信息架构与页面交互规格.md`
- `docs/24_前端技术架构与实现规范.md`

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
