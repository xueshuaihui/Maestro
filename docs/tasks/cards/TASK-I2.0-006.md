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
| 依赖 | TASK-I2.0-003、TASK-I2.0-005 |
| 测试 | TC-079、TC-080、TC-081、TC-105、TC-106、TC-109 |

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
- [ ] AC-01：只有 approved Knowledge 进入默认 pack
- [ ] AC-02：跨项目/敏感数据按权限过滤
- [ ] AC-03：pack 每项记录 version/hash
- [ ] AC-04：超预算裁剪报告可解释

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

## 强制真实客户端操作验证（V1.9.2）
- **必须执行：** `required=true`；验证角色：`client_operation_verifier`；客户端类型：`maestro_desktop_client`。
- **入口：** `Maestro Desktop Client：功能页面或开发诊断页`
- **场景清单：** `Task Execution Plan 中冻结的 client_validation.scenarios`
- **场景覆盖：** 每条 AC-xx 至少对应一个独立 scenario；Planner 必须在 Task Execution Plan 中冻结 GUI 前置条件、具体操作步骤、预期结果、失败/恢复路径和清理步骤。
- **必须由独立 Client Operation Verifier 逐条执行；禁止 Mock/API-only/CLI-only/截图审阅/Implementer 自测替代：**
- `CLIENT-TASK-I2.0-006-01` — 从真实客户端界面操作并验证：只有 approved Knowledge 进入默认 pack（验收引用：AC-01）
- `CLIENT-TASK-I2.0-006-02` — 从真实客户端界面操作并验证：跨项目/敏感数据按权限过滤（验收引用：AC-02）
- `CLIENT-TASK-I2.0-006-03` — 从真实客户端界面操作并验证：pack 每项记录 version/hash（验收引用：AC-03）
- `CLIENT-TASK-I2.0-006-04` — 从真实客户端界面操作并验证：超预算裁剪报告可解释（验收引用：AC-04）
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

