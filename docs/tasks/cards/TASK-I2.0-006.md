# TASK-I2.0-006 — Knowledge Base、审核发布和 Context Pack Builder

| 属性 | 值 |
|---|---|
| 迭代 | I2.0 |
| 优先级 | P1 |
| 领域 | Knowledge/Context |
| 负责角色 | Backend |
| 验收角色 | Security/Tech Lead |
| 就绪度 | ready |
| 状态 | ready_for_refinement |
| 估点 | 8 SP（Kickoff 可重估，不改变范围） |
| 依赖 | TASK-I2.0-003, TASK-I2.0-005 |
| 测试 | TC-079, TC-080, TC-081 |

## 目标
实现 Knowledge Entry/Version 候选、审核、弃用、FTS5 检索、权限过滤和 Context Pack 冻结生成。

## 写入范围（硬约束）
- `src-tauri/crates/maestro-domain/src/knowledge/`
- `src-tauri/crates/maestro-application/src/use_cases/knowledge/`
- `src-tauri/crates/maestro-application/src/use_cases/context_pack/`
- `src-tauri/crates/maestro-infrastructure/src/sqlite/knowledge/`
- `src-tauri/crates/maestro-infrastructure/src/sqlite/context_pack/`

## 互斥资源
- `knowledge-search-index`
- `context-pack-builder`

## 实施步骤
1. 实现知识版本和审核状态机
2. 实现 SQLite FTS5 索引更新
3. 按 Project/Scope/State/Sensitivity 过滤
4. 实现预算排序和裁剪报告
5. 冻结 pack JSON 和内容 Hash

## 验收标准
- [ ] 只有 approved Knowledge 进入默认 pack
- [ ] 跨项目/敏感数据按权限过滤
- [ ] pack 每项记录 version/hash
- [ ] 超预算裁剪报告可解释。

## 测试命令
```bash
cargo test -p maestro-application knowledge
cargo test -p maestro-application context_pack
```

## 失败场景
- candidate 不进入默认检索
- current pointer 不是 approved 版本时 DB 拒绝
- FTS 索引丢失可从知识版本重建

## 交付证据
- knowledge approval tests
- cross-project isolation tests
- context pack reproducibility test

## 关联文档
- `docs/31_研发计划与知识资产生命周期.md`
- `docs/38_项目研发产物问题决策与知识沉淀体系.md`
- `contracts/schema.sql`
- `contracts/schemas/knowledge-version.schema.json`
- `contracts/commands.yaml`

## 完成定义
- PR 标题/描述引用 Task ID。
- 所有写入路径均在 write_scopes 内。
- 关联契约、迁移、测试和追踪矩阵同步更新。
- Reviewer 逐条验收；未通过项不得标记 Done。
