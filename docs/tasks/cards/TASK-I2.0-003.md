# TASK-I2.0-003 — 执行日志与项目资产 SQLite Schema、迁移和 IPC 契约

| 属性 | 值 |
|---|---|
| 迭代 | I2.0 |
| 优先级 | P0 |
| 领域 | Persistence/Contracts |
| 负责角色 | Database |
| 验收角色 | Tech Lead |
| 就绪度 | ready |
| 状态 | ready_for_refinement |
| 估点 | 8 SP（Kickoff 可重估，不改变范围） |
| 依赖 | 无 |
| 测试 | TC-070, TC-071, TC-072 |

## 目标
新增 execution streams/journal、artifact governance、project issues/decisions、knowledge versions、context packs 表与 JSON Schema/IPC commands/events。

## 写入范围（硬约束）
- `contracts/schema.sql`
- `contracts/commands.yaml`
- `contracts/events.yaml`
- `contracts/ipc.schema.json`
- `contracts/schemas/`
- `migrations/0004_v1_3_to_v1_4.sql`
- `tests/test_migration_v1_3_to_v1_4.py`
- `tests/test_schema_invariants.py`

## 互斥资源
- `sqlite-schema-v1_4`
- `ipc-contract-v1_4`

## 实施步骤
1. 新增表/索引/约束/触发器
2. 编写 1.3 -> 1.4 migration
3. 更新完整 schema snapshot
4. 新增 request/result/event JSON Schema
5. 更新 commands/events contract 和 traceability

## 验收标准
- [ ] 迁移原子
- [ ] 外键完整
- [ ] Journal append-only
- [ ] accepted Decision/approved Knowledge 不可覆盖
- [ ] Knowledge current pointer 只能指向同 Entry 的 approved version。

## 测试命令
```bash
python tests/test_migration_v1_3_to_v1_4.py
python tests/test_schema_invariants.py
```

## 失败场景
- 旧库存在异常时迁移整体回滚
- 无效 current knowledge pointer 被拒绝
- approved history update/delete 被拒绝

## 交付证据
- 迁移测试日志
- foreign_key_check 结果
- JSON Schema parse/validation report

## 关联文档
- `docs/09_持久化数据模型.md`
- `docs/10_IPC_API与事件契约.md`
- `docs/37_执行日志事件溯源与角色员工活动记录设计.md`
- `docs/38_项目研发产物问题决策与知识沉淀体系.md`
- `contracts/schema.sql`
- `contracts/commands.yaml`
- `contracts/events.yaml`
- `contracts/ipc.schema.json`
- `contracts/schemas/`

## 完成定义
- PR 标题/描述引用 Task ID。
- 所有写入路径均在 write_scopes 内。
- 关联契约、迁移、测试和追踪矩阵同步更新。
- Reviewer 逐条验收；未通过项不得标记 Done。
