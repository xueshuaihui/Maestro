# TASK-I2.0-009 — 日志保留/导出、隐私脱敏与项目资产端到端验收

| 属性 | 值 |
|---|---|
| 迭代 | I2.0 |
| 优先级 | P0 |
| 领域 | QA/Security |
| 负责角色 | QA |
| 验收角色 | Security |
| 就绪度 | ready |
| 状态 | ready_for_refinement |
| 估点 | 8 SP（Kickoff 可重估，不改变范围） |
| 依赖 | TASK-I2.0-004、TASK-I2.0-005、TASK-I2.0-006、TASK-I2.0-007 |
| 测试 | TC-087、TC-088、TC-089、TC-090、TC-105、TC-106、TC-109 |

## 目标
实现 JSONL/Markdown/manifest 导出、保留策略、诊断日志脱敏、Artifact hash 验证、项目全链路 E2E 和数据恢复测试；执行至少一个目标真实 ACP Host × OS 的兼容性 Smoke，并维护 Host capability evidence。

## 写入范围（硬约束）
- `src-tauri/crates/maestro-application/src/use_cases/export/`
- `src-tauri/crates/maestro-infrastructure/src/retention/`
- `tests/e2e/project_lifecycle/`
- `tests/privacy/`

## 互斥资源
- `project-export-format`
- `retention-policy`

## 实施步骤
1. 实现 manifest + SHA256 导出
2. 实现 retention classifier 与 dry-run
3. 实现 secret/private reasoning negative fixtures
4. 跑通需求到 Knowledge 的 E2E
5. 执行 DB backup/restore 和 blob orphan recovery
6. 按 DOC-039 执行真实 Host Smoke：initialize、Session、Prompt、Permission（含拒绝）、Cancel、Resume/Load、断连/崩溃、Session isolation
7. 生成 Host × OS 兼容性报告；不可测试的能力明确标记 BLOCKED/NOT_TESTED/UNSUPPORTED，不得伪造 PASS

## 验收标准
- [ ] AC-01：导出可验证
- [ ] AC-02：日志保留不误删正式资产
- [ ] AC-03：私有思维链/secret 不进入持久层
- [ ] AC-04：从 Idea 到 Retro/Knowledge 完整追溯

## 测试命令
```bash
cargo test -p maestro-application export
pytest tests/privacy tests/e2e/project_lifecycle
# 真实 Host Profile E2E 按 docs/39_ACP_Host与操作系统兼容性测试规范.md 执行
```

## 失败场景
- export hash mismatch fails import
- retention never deletes approved artifacts/decisions
- secret fixture must be redacted/quarantined

## 交付证据
- E2E project asset bundle
- privacy test report
- retention dry-run report
- backup restore report

## 关联文档
- `docs/31_研发计划与知识资产生命周期.md`
- `docs/37_执行日志事件溯源与角色员工活动记录设计.md`
- `docs/38_项目研发产物问题决策与知识沉淀体系.md`
- `docs/39_ACP_Host与操作系统兼容性测试规范.md`
- `docs/11_安全与本地权限设计.md`
- `contracts/schemas/`
- `contracts/schema.sql`

## 强制真实客户端操作验证（V1.9.2）
- **必须执行：** `required=true`；验证角色：`client_operation_verifier`；客户端类型：`maestro_desktop_client`。
- **入口：** `Maestro Desktop Client：功能页面或开发诊断页`
- **场景清单：** `Task Execution Plan 中冻结的 client_validation.scenarios`
- **场景覆盖：** 每条 AC-xx 至少对应一个独立 scenario；Planner 必须在 Task Execution Plan 中冻结 GUI 前置条件、具体操作步骤、预期结果、失败/恢复路径和清理步骤。
- **必须由独立 Client Operation Verifier 逐条执行；禁止 Mock/API-only/CLI-only/截图审阅/Implementer 自测替代：**
- `CLIENT-TASK-I2.0-009-01` — 从真实客户端界面操作并验证：导出可验证（验收引用：AC-01）
- `CLIENT-TASK-I2.0-009-02` — 从真实客户端界面操作并验证：日志保留不误删正式资产（验收引用：AC-02）
- `CLIENT-TASK-I2.0-009-03` — 从真实客户端界面操作并验证：私有思维链/secret 不进入持久层（验收引用：AC-03）
- `CLIENT-TASK-I2.0-009-04` — 从真实客户端界面操作并验证：从 Idea 到 Retro/Knowledge 完整追溯（验收引用：AC-04）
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

