# TASK-I2.0-007 — Workflow/Handoff 与执行日志、产物和问题流转集成

| 属性 | 值 |
|---|---|
| 迭代 | I2.0 |
| 优先级 | P1 |
| 领域 | Workflow Integration |
| 负责角色 | Workflow |
| 验收角色 | Tech Lead |
| 就绪度 | ready |
| 状态 | ready_for_refinement |
| 估点 | 5 SP（Kickoff 可重估，不改变范围） |
| 依赖 | TASK-I2.0-004、TASK-I2.0-005 |
| 测试 | TC-082、TC-083、TC-105、TC-106、TC-109 |

## 目标
在节点开始/完成/失败/等待、Handoff 创建/消费、QA/返工时自动追加 Journal 并关联 Artifact/Issue/Decision。

## 写入范围（硬约束）
- `src-tauri/crates/maestro-application/src/use_cases/workflow/`
- `src-tauri/crates/maestro-domain/src/workflow/`
- `src-tauri/crates/maestro-application/src/use_cases/handoff/`
- `src-tauri/crates/maestro-application/tests/workflow/`

## 互斥资源
- `workflow-journal-integration`

## 实施步骤
1. 在 workflow transition use case 内追加 domain event
2. Attempt stream 与 Run stream 建立关联
3. Handoff payload 仅传 Artifact refs/summary/hash
4. QA Defect 创建时关联测试 Commit 和 Issue
5. Task completion report 自动登记 Artifact

## 验收标准
- [ ] AC-01：执行上下文关联不丢失
- [ ] AC-02：上游产物 revision 进入下游输入
- [ ] AC-03：QA Defect 与 Project Issue 可互相引用
- [ ] AC-04：节点完成报告持久化

## 测试命令
```bash
cargo test -p maestro-application workflow
cargo test -p maestro-application handoff
```

## 失败场景
- Journal persistence failure blocks state completion
- Handoff references missing artifact rejected
- stale artifact revision detected

## 交付证据
- workflow full trace test
- handoff provenance test
- qa defect linkage test

## 关联文档
- `docs/08_工作流引擎设计.md`
- `docs/26_结构化产物与交接契约.md`
- `docs/37_执行日志事件溯源与角色员工活动记录设计.md`
- `docs/38_项目研发产物问题决策与知识沉淀体系.md`
- `contracts/events.yaml`
- `contracts/schema.sql`

## 强制真实客户端操作验证（V1.9.2）
- **必须执行：** `required=true`；验证角色：`client_operation_verifier`；客户端类型：`maestro_desktop_client`。
- **入口：** `Maestro Desktop Client：功能页面或开发诊断页`
- **场景清单：** `Task Execution Plan 中冻结的 client_validation.scenarios`
- **场景覆盖：** 每条 AC-xx 至少对应一个独立 scenario；Planner 必须在 Task Execution Plan 中冻结 GUI 前置条件、具体操作步骤、预期结果、失败/恢复路径和清理步骤。
- **必须由独立 Client Operation Verifier 逐条执行；禁止 Mock/API-only/CLI-only/截图审阅/Implementer 自测替代：**
- `CLIENT-TASK-I2.0-007-01` — 从真实客户端界面操作并验证：执行上下文关联不丢失（验收引用：AC-01）
- `CLIENT-TASK-I2.0-007-02` — 从真实客户端界面操作并验证：上游产物 revision 进入下游输入（验收引用：AC-02）
- `CLIENT-TASK-I2.0-007-03` — 从真实客户端界面操作并验证：QA Defect 与 Project Issue 可互相引用（验收引用：AC-03）
- `CLIENT-TASK-I2.0-007-04` — 从真实客户端界面操作并验证：节点完成报告持久化（验收引用：AC-04）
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

