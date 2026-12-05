# TASK-I2.0-008 — 项目资产中心、执行时间线、问题/决策/知识 UI

| 属性 | 值 |
|---|---|
| 迭代 | I2.0 |
| 优先级 | P1 |
| 领域 | Frontend |
| 负责角色 | Frontend |
| 验收角色 | Product/QA |
| 就绪度 | ready |
| 状态 | ready_for_refinement |
| 估点 | 8 SP（Kickoff 可重估，不改变范围） |
| 依赖 | TASK-I2.0-004、TASK-I2.0-005、TASK-I2.0-006、TASK-I2.0-007 |
| 测试 | TC-084、TC-085、TC-086、TC-105、TC-106、TC-109 |

## 目标
实现 Work Item 资产 Tab、Attempt/Run Timeline、Artifact Viewer/Revision Review、Issue Center、Decision Register、Knowledge Base 和 Context Pack Inspector。

## 写入范围（硬约束）
- `src/features/execution-center/`
- `src/features/artifact-center/`
- `src/features/issue-center/`
- `src/features/decision-register/`
- `src/features/knowledge-base/`
- `src/features/context-pack-inspector/`

## 互斥资源
- `project-assets-ui`

## 实施步骤
1. 实现 API hooks 和分页状态
2. 实现执行时间线与筛选
3. 实现 Artifact version/review UI
4. 实现 Issue/Decision/Knowledge CRUD/review UI
5. 实现 Context Pack inspector 与权限空态

## 验收标准
- [ ] AC-01：按项目/需求/员工/角色/Attempt 查询活动
- [ ] AC-02：版本与审核状态清晰
- [ ] AC-03：未批准知识不显示为可复用
- [ ] AC-04：大日志分页加载

## 测试命令
```bash
pnpm test -- --runInBand
pnpm lint
pnpm typecheck
```

## 失败场景
- 分页 cursor expired prompts refresh
- permission denied hides restricted content
- artifact blob missing shows integrity warning

## 交付证据
- UI tests
- accessibility report
- screenshots for primary flows

## 关联文档
- `docs/03_信息架构与页面交互规格.md`
- `docs/28_UI组件库与Maestro设计系统.md`
- `docs/37_执行日志事件溯源与角色员工活动记录设计.md`
- `docs/38_项目研发产物问题决策与知识沉淀体系.md`
- `contracts/commands.yaml`
- `contracts/events.yaml`
- `contracts/ipc.schema.json`

## 强制真实客户端操作验证（V1.9.2）
- **必须执行：** `required=true`；验证角色：`client_operation_verifier`；客户端类型：`maestro_desktop_client`。
- **入口：** `Maestro Desktop Client：功能页面或开发诊断页`
- **场景清单：** `Task Execution Plan 中冻结的 client_validation.scenarios`
- **场景覆盖：** 每条 AC-xx 至少对应一个独立 scenario；Planner 必须在 Task Execution Plan 中冻结 GUI 前置条件、具体操作步骤、预期结果、失败/恢复路径和清理步骤。
- **必须由独立 Client Operation Verifier 逐条执行；禁止 Mock/API-only/CLI-only/截图审阅/Implementer 自测替代：**
- `CLIENT-TASK-I2.0-008-01` — 从真实客户端界面操作并验证：按项目/需求/员工/角色/Attempt 查询活动（验收引用：AC-01）
- `CLIENT-TASK-I2.0-008-02` — 从真实客户端界面操作并验证：版本与审核状态清晰（验收引用：AC-02）
- `CLIENT-TASK-I2.0-008-03` — 从真实客户端界面操作并验证：未批准知识不显示为可复用（验收引用：AC-03）
- `CLIENT-TASK-I2.0-008-04` — 从真实客户端界面操作并验证：大日志分页加载（验收引用：AC-04）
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

