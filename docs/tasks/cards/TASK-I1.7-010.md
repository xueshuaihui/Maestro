# TASK-I1.7-010 — Integration Task 集成基线与 QA 测试入口

| 属性 | 值 |
|---|---|
| 迭代 | I1.7 |
| 优先级 | P0 |
| 领域 | QA/Integration |
| 负责角色 | QA |
| 验收角色 | Tech Lead |
| 建议估点 | 8 SP（Kickoff 重新估算） |
| 状态 | ready_for_refinement |
| 依赖 | TASK-I1.6-010, TASK-I1.7-009 |
| 测试 | TC-022, TC-044 |

## 目标
Integration Task 集成基线与 QA 测试入口 的目标是为 Maestro V1.0 提供可验收的端到端能力，不以单纯提交代码作为完成标准。

## 实现范围
开发分支集成并生成 QA baseline commit；QA 节点按明确 commit/Artifact 执行测试。

## 交付物
Integrated branch/QA input contract。

## 验收标准
QA 报告记录 commit；没有集成基线不得进入最终 QA；冲突等待人工。

## 测试要求
实现对应测试：TC-022, TC-044。测试必须覆盖成功路径和至少一个关键失败/冲突路径；结果写入该迭代 session 记录。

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
- `docs/22_项目研发任务与代码工作区方案.md`
- `docs/11_安全与本地权限设计.md`
- `docs/26_结构化产物与交接契约.md`
- `docs/25_标准产品研发工作流与阶段门禁.md`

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

### Test Commands
```bash
cargo test --workspace
pytest tests/e2e
```

### Implementation Steps
1. 读取本卡引用的需求/设计/契约，并将实现目标限定为：开发分支集成并生成 QA baseline commit；QA 节点按明确 commit/Artifact 执行测试。
2. 在声明的写入路径内实现：Integrated branch/QA input contract。
3. 按验收条件逐条实现和自检：QA 报告记录 commit；没有集成基线不得进入最终 QA；冲突等待人工。
4. 为测试 ID TC-022, TC-044 增加成功、失败、边界和恢复测试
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
- `docs/09_持久化数据模型.md`
- `docs/22_项目研发任务与代码工作区方案.md`
- `docs/11_安全与本地权限设计.md`
- `docs/26_结构化产物与交接契约.md`
- `docs/25_标准产品研发工作流与阶段门禁.md`

### Contract References
- `contracts/traceability.csv`
- `contracts/commands.yaml`
- `contracts/events.yaml`
- `contracts/ipc.schema.json`

