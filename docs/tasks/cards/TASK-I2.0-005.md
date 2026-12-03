# TASK-I2.0-005 — 项目 Artifact 版本治理、Issue 与 Decision 服务

| 属性 | 值 |
|---|---|
| 迭代 | I2.0 |
| 优先级 | P0 |
| 领域 | Project Assets |
| 负责角色 | Backend |
| 验收角色 | Product/Tech Lead |
| 就绪度 | ready |
| 状态 | ready_for_refinement |
| 估点 | 8 SP（Kickoff 可重估，不改变范围） |
| 依赖 | TASK-I2.0-003 |
| 测试 | TC-076, TC-077, TC-078 |

## 目标
实现 BlobStore 原子写入、Artifact revision/review lifecycle、来源关系、Project Issue 状态机、Decision/ADR 审批与 supersede。

## 写入范围（硬约束）
- `src-tauri/crates/maestro-domain/src/artifact/`
- `src-tauri/crates/maestro-domain/src/issue/`
- `src-tauri/crates/maestro-domain/src/decision/`
- `src-tauri/crates/maestro-application/src/use_cases/project_assets/`
- `src-tauri/crates/maestro-infrastructure/src/filesystem/blob_store/`
- `src-tauri/crates/maestro-infrastructure/src/sqlite/project_assets/`

## 互斥资源
- `project-asset-service`
- `blob-store-contract`

## 实施步骤
1. 定义 Artifact lifecycle/domain invariants
2. 实现临时 Blob -> hash -> DB -> atomic rename
3. 实现 Artifact revision 和 link provenance
4. 实现 Issue state transition / approval
5. 实现 Decision accept/reject/supersede

## 验收标准
- [ ] Artifact hash/版本不可覆盖
- [ ] approved Artifact/Decision 不可原地改写
- [ ] accepted risk/wont_fix 需要授权审批和原因
- [ ] Blob/DB 失败可恢复。

## 测试命令
```bash
cargo test -p maestro-application project_assets
cargo test -p maestro-infrastructure blob_store
```

## 失败场景
- Blob rename fail triggers retry and orphan tracking
- accepted decision update denied
- issue accepted_risk without approver denied

## 交付证据
- Blob crash consistency test
- Artifact revision audit
- Issue/Decision transition test

## 关联文档
- `docs/31_研发计划与知识资产生命周期.md`
- `docs/38_项目研发产物问题决策与知识沉淀体系.md`
- `contracts/schema.sql`
- `contracts/schemas/project-artifact.schema.json`
- `contracts/commands.yaml`

## 完成定义
- PR 标题/描述引用 Task ID。
- 所有写入路径均在 write_scopes 内。
- 关联契约、迁移、测试和追踪矩阵同步更新。
- Reviewer 逐条验收；未通过项不得标记 Done。
