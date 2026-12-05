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
| 测试 | TC-070、TC-071、TC-072、TC-105、TC-106、TC-109 |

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
- [ ] AC-01：迁移原子
- [ ] AC-02：外键完整
- [ ] AC-03：Journal append-only
- [ ] AC-04：accepted Decision/approved Knowledge 不可覆盖
- [ ] AC-05：Knowledge current pointer 只能指向同 Entry 的 approved version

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

## 强制真实客户端操作验证（V1.9.2）
- **必须执行：** `required=true`；验证角色：`client_operation_verifier`；客户端类型：`maestro_desktop_client`。
- **入口：** `Maestro Desktop Client：功能页面或开发诊断页`
- **场景清单：** `Task Execution Plan 中冻结的 client_validation.scenarios`
- **场景覆盖：** 每条 AC-xx 至少对应一个独立 scenario；Planner 必须在 Task Execution Plan 中冻结 GUI 前置条件、具体操作步骤、预期结果、失败/恢复路径和清理步骤。
- **必须由独立 Client Operation Verifier 逐条执行；禁止 Mock/API-only/CLI-only/截图审阅/Implementer 自测替代：**
- `CLIENT-TASK-I2.0-003-01` — 从真实客户端界面操作并验证：迁移原子（验收引用：AC-01）
- `CLIENT-TASK-I2.0-003-02` — 从真实客户端界面操作并验证：外键完整（验收引用：AC-02）
- `CLIENT-TASK-I2.0-003-03` — 从真实客户端界面操作并验证：Journal append-only（验收引用：AC-03）
- `CLIENT-TASK-I2.0-003-04` — 从真实客户端界面操作并验证：accepted Decision/approved Knowledge 不可覆盖（验收引用：AC-04）
- `CLIENT-TASK-I2.0-003-05` — 从真实客户端界面操作并验证：Knowledge current pointer 只能指向同 Entry 的 approved version（验收引用：AC-05）
- **证据：** `tested_commit_sha_equal_pr_head_sha`、`client_build_id_and_version`、`os_version_architecture_and_runtime_profile`、`tester_session_id_and_timestamp`、`scenario_steps_expected_actual_and_pass_fail`、`screenshots_or_screen_recording`、`sanitized_client_daemon_host_logs`、`evidence_artifact_refs`。
- **修复闭环：** 任一验证方式发现问题均回交 Fix Implementer；每次修复产生新 Head SHA 后，旧证据全部失效，必须在新 SHA 上重跑完整必需验证矩阵直至全部 PASS。

## 完成定义
- 真实客户端操作验证报告 PASS，且 tested_commit_sha、client_build_id 对应本次 PR Head SHA。
- CR、QA、客户端真实操作验证及适用的 E2E/安全/性能/可访问性验证全部通过。
- 修复产生新 Head SHA 后，本任务完整必需验证矩阵已重跑并全部通过。
- PR 标题/描述引用 Task ID。
- 所有写入路径均在 write_scopes 内。
- 关联契约、迁移、测试和追踪矩阵同步更新。
- Reviewer 逐条验收；未通过项不得标记 Done。

## 强制验证规范
- `docs/44_每迭代真实客户端验证与开发修复全验证闭环规范.md`（每任务验证矩阵和真实客户端闭环）

