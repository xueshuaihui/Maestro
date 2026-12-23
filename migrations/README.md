# SQLite 迁移管理

- `contracts/schema.sql` 是当前完整 schema snapshot。
- `migrations/0001_initial.sql` 是空库的初始迁移，必须与 snapshot 在初始版本保持一致。
- 后续改动只新增编号递增迁移，不得修改已发布迁移；每次升级前备份，迁移后执行 `PRAGMA foreign_key_check`、schema version 和核心读写 Smoke。
- migration runner 在事务可用时执行原子迁移；涉及 `PRAGMA journal_mode` 等非事务设置必须在迁移事务外处理并记录。
- 每个 migration 必须有 upgrade test；如需要数据回填，迁移应可重入或具有明确的失败恢复策略。

初始库中 Employee Session 创建必须显式提供 `scope_type`、`work_item_id`（如适用）和 `logical_context_key`；不允许依赖默认值。DDL 使用 CHECK 防止缺少上下文边界。


## V1.1.0 → V1.2.0
`0002_v1_1_to_v1_2.sql` 将迭代/开发任务依赖边转为 Revision-to-Revision，补齐任务 Revision 快照，重建 Workflow Edge 复合外键与 Artifact Attempt provenance，并增加通知 Inbox/偏好表。升级前必须通过 SQLite Backup API 备份；迁移前执行 `preflight_v1_2.sql`，确认旧数据库不存在员工 `concurrency_limit != 1`、活动 Claim/Assignment/Host Binding/Rework Cycle 冲突、跨 Revision 依赖、Work Item/Project/Repository 不一致、Run 与资产快照不一致、Executor Mapping 不满足团队角色资格、Node Task 快照不匹配、Session/Assignment/Host Binding 上下文错配、Workspace 仓库错配、Defect/Rework Attempt 错配、跨 Run Handoff、跨 Project Artifact 和无效 Workflow Edge。迁移不会使用 `INSERT OR IGNORE` 静默丢弃依赖边；不符合新约束时整次迁移失败，需先人工修复源库并重新备份。

迁移必须使用 SQLite Backup API 创建备份；迁移事务提交后，Runner 必须检查 `schema_meta.schema_version=1.2.0`、`PRAGMA foreign_key_check`、原依赖边映射数量/ID、Artifact/Attempt provenance 数量、复合索引与触发器。任何检查失败都要将数据库标记不可启动并从备份恢复，不允许带病继续启动。该脚本只运行一次，执行由 migration ledger 管理。

- `0003_v1_2_to_v1_3.sql`: 增加跨平台 Agent Client Discovery 资源分类与桌面/IDE 客户端注册表。


## V1.3.0 → V1.4.0
`0004_v1_3_to_v1_4.sql` 新增 Execution Journal、Artifact Governance、Project Issue、Project Decision、Knowledge Entry/Version、Context Pack。迁移以单一 `BEGIN IMMEDIATE` 事务执行；升级前 SQLite Backup API 备份；升级后检查 `schema_meta=1.4.0`、`PRAGMA foreign_key_check`、Journal append-only triggers、approved Decision/Knowledge 不变量、索引和 FTS rebuild（如启用）。迁移失败必须整体回滚，不允许部分启动。执行日志正文 Blob 不在迁移中回填；历史 events/artifacts 保留原样，新增查询层按需关联。

## V1.5.0 → V1.6.0
`0006_v1_5_to_v1_6.sql` 在 `workflow_versions` 上新增可空列 `builtin_key`、`deprecated_at`、`deprecated_by`、`superseded_by_version_id` 及索引 `idx_workflow_versions_builtin_key`（additive-only，表数不变）；配合 `db.migrate` 后事务内幂等 seed 4 条内置工作流与 `builtinWorkflow.list` / `builtinWorkflow.adopt` 契约 1.12.0。
