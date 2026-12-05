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
| 测试 | TC-076、TC-077、TC-078、TC-105、TC-106、TC-109 |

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
- [ ] AC-01：Artifact hash/版本不可覆盖
- [ ] AC-02：approved Artifact/Decision 不可原地改写
- [ ] AC-03：accepted risk/wont_fix 需要授权审批和原因
- [ ] AC-04：Blob/DB 失败可恢复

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

## 强制真实客户端操作验证（V1.9.2）
- **必须执行：** `required=true`；验证角色：`client_operation_verifier`；客户端类型：`maestro_desktop_client`。
- **入口：** `Maestro Desktop Client：功能页面或开发诊断页`
- **场景清单：** `Task Execution Plan 中冻结的 client_validation.scenarios`
- **场景覆盖：** 每条 AC-xx 至少对应一个独立 scenario；Planner 必须在 Task Execution Plan 中冻结 GUI 前置条件、具体操作步骤、预期结果、失败/恢复路径和清理步骤。
- **必须由独立 Client Operation Verifier 逐条执行；禁止 Mock/API-only/CLI-only/截图审阅/Implementer 自测替代：**
- `CLIENT-TASK-I2.0-005-01` — 从真实客户端界面操作并验证：Artifact hash/版本不可覆盖（验收引用：AC-01）
- `CLIENT-TASK-I2.0-005-02` — 从真实客户端界面操作并验证：approved Artifact/Decision 不可原地改写（验收引用：AC-02）
- `CLIENT-TASK-I2.0-005-03` — 从真实客户端界面操作并验证：accepted risk/wont_fix 需要授权审批和原因（验收引用：AC-03）
- `CLIENT-TASK-I2.0-005-04` — 从真实客户端界面操作并验证：Blob/DB 失败可恢复（验收引用：AC-04）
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

