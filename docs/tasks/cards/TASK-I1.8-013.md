# TASK-I1.8-013 — 通知投影服务、Inbox 持久化与 IPC 契约

| 属性 | 值 |
|---|---|
| 迭代 | I1.8 |
| 优先级 | P0 |
| 领域 | Daemon/Domain |
| 负责角色 | Daemon |
| 验收角色 | Tech Lead |
| 建议估点 | 5 SP（Kickoff 重新估算） |
| 状态 | ready_for_refinement |
| 依赖 | TASK-I1.1-006、TASK-I1.5-012 |
| 测试 | TC-024、TC-041、TC-046、TC-105、TC-106、TC-109 |

## 目标
通知投影服务、Inbox 持久化与 IPC 契约，使人工关注事件能够及时进入可追踪、可操作的收件箱。

## 实现范围
实现 Event 到 Notification 的事务外投影、dedupe_key 去重、通知 Inbox 查询/详情/未读数/标记已读/关闭/偏好服务；按 schema 与迁移落表，OS 投递只记录状态，不耦合领域事务。

## 交付物
通知 Repository/Projector/Service、SQLite migration、命令实现、事件 fixture、幂等与重启测试。

## 验收标准
- [ ] AC-01：同一关注级事件最多一条 Inbox 通知
- [ ] AC-02：Replay/重启不重复
- [ ] AC-03：Inbox 查询 cursor 稳定
- [ ] AC-04：标记/关闭不改业务状态
- [ ] AC-05：所有写命令幂等
- [ ] AC-06：通知路由引用经过验证

## 测试要求
实现并运行：TC-024, TC-041, TC-046。测试需附 Event ID、Notification ID、时间戳、权限条件和脱敏证据。

## 强制真实客户端操作验证（V1.9.2）
- **必须执行：** `required=true`；验证角色：`client_operation_verifier`；客户端类型：`maestro_desktop_client`。
- **入口：** `Maestro Desktop Client：功能页面或开发诊断页`
- **场景清单：** `Task Execution Plan 中冻结的 client_validation.scenarios`
- **场景覆盖：** 每条 AC-xx 至少对应一个独立 scenario；Planner 必须在 Task Execution Plan 中冻结 GUI 前置条件、具体操作步骤、预期结果、失败/恢复路径和清理步骤。
- **必须由独立 Client Operation Verifier 逐条执行；禁止 Mock/API-only/CLI-only/截图审阅/Implementer 自测替代：**
- `CLIENT-TASK-I1.8-013-01` — 从真实客户端界面操作并验证：同一关注级事件最多一条 Inbox 通知（验收引用：AC-01）
- `CLIENT-TASK-I1.8-013-02` — 从真实客户端界面操作并验证：Replay/重启不重复（验收引用：AC-02）
- `CLIENT-TASK-I1.8-013-03` — 从真实客户端界面操作并验证：Inbox 查询 cursor 稳定（验收引用：AC-03）
- `CLIENT-TASK-I1.8-013-04` — 从真实客户端界面操作并验证：标记/关闭不改业务状态（验收引用：AC-04）
- `CLIENT-TASK-I1.8-013-05` — 从真实客户端界面操作并验证：所有写命令幂等（验收引用：AC-05）
- `CLIENT-TASK-I1.8-013-06` — 从真实客户端界面操作并验证：通知路由引用经过验证（验收引用：AC-06）
- **证据：** `tested_commit_sha_equal_pr_head_sha`、`client_build_id_and_version`、`os_version_architecture_and_runtime_profile`、`tester_session_id_and_timestamp`、`scenario_steps_expected_actual_and_pass_fail`、`screenshots_or_screen_recording`、`sanitized_client_daemon_host_logs`、`evidence_artifact_refs`。
- **修复闭环：** 任一验证方式发现问题均回交 Fix Implementer；每次修复产生新 Head SHA 后，旧证据全部失效，必须在新 SHA 上重跑完整必需验证矩阵直至全部 PASS。

## 完成定义
- 真实客户端操作验证报告 PASS，且 tested_commit_sha、client_build_id 对应本次 PR Head SHA。
- CR、QA、客户端真实操作验证及适用的 E2E/安全/性能/可访问性验证全部通过。
- 修复产生新 Head SHA 后，本任务完整必需验证矩阵已重跑并全部通过。
- 契约、Schema、实现和 UI 一致。
- 迁移可从 v1.1.0 数据库安全升级，备份/恢复通过。
- 事件消费幂等，重放和重启不重复通知。
- Pull Request 引用本任务 ID，Reviewer 逐条检查验收标准。

## 关联权威文档
- `docs/02_产品需求规格说明书.md`
- `docs/03_信息架构与页面交互规格.md`
- `docs/09_持久化数据模型.md`
- `docs/10_IPC_API与事件契约.md`
- `docs/27_通知与人工干预中心设计.md`
- `docs/15_测试策略与验收计划.md`

- `docs/44_每迭代真实客户端验证与开发修复全验证闭环规范.md`（每任务验证矩阵和真实客户端闭环）

## 关联机器契约
- `contracts/schema.sql`
- `contracts/commands.yaml`
- `contracts/events.yaml`
- `contracts/ipc.schema.json`
- `contracts/traceability.csv`

## Definition of Ready
- 依赖任务已验收或有明确带入决策。
- 目标 OS 的 notification capability、权限模型及降级行为已通过 ADR/Spike 确认。
- 所有 Schema 和命令样例 fixture 已通过校验。

## 评审交付要求
- PR 引用 `TASK-I1.8-013`。
- 附迁移验证、契约测试、UI 状态截图或录屏、事件与通知对照。


## Implementation Contract（与 tasks.yaml 同步）

**Readiness:** `ready`

### Write Scopes
- `src-tauri/crates/maestro-daemon/`
- `src-tauri/crates/maestro-application/`

### Test Commands
```bash
cargo test --workspace
cargo clippy --workspace -- -D warnings
```

### Implementation Steps
1. 读取本卡引用的需求/设计/契约，并将实现目标限定为：实现 Event 到 Notification 的事务外投影、dedupe_key 去重、通知 Inbox 查询/未读数/标记已读/关闭/偏好服务；按 schema 与迁移落表，OS 投递只记录状态，不耦合领域事务。
2. 在声明的写入路径内实现：通知 Repository/Projector/Service、SQLite migration、命令实现、事件 fixture、幂等与重启测试。
3. 按验收条件逐条实现和自检：同一关注级事件最多一条 Inbox 通知；Replay/重启不重复；Inbox 查询 cursor 稳定；标记/关闭不改业务状态；所有写命令幂等；通知路由引用经过验证。
4. 为测试 ID TC-024, TC-041, TC-046 增加成功、失败、边界和恢复测试
5. 若涉及 Schema/IPC/Event/Artifact，先更新契约和 migration，再实现 Repository/Service/Handler/UI
6. 运行本卡 test_commands，记录每条命令 exit code、测试 ID 和证据引用

### Failure Cases
- 输入/状态不满足前置条件时拒绝执行并返回稳定错误码
- 重复命令/事件不得重复产生副作用（幂等）
- 权限不足、依赖未完成或资源冲突必须阻止状态推进
- 进程/Daemon 中断后保留检查点和历史记录，不覆盖已有结果

### Design References
- `docs/02_产品需求规格说明书.md`
- `docs/03_信息架构与页面交互规格.md`
- `docs/09_持久化数据模型.md`
- `docs/10_IPC_API与事件契约.md`
- `docs/27_通知与人工干预中心设计.md`
- `docs/15_测试策略与验收计划.md`

### Contract References
- `contracts/traceability.csv`
- `contracts/commands.yaml`
- `contracts/events.yaml`
- `contracts/ipc.schema.json`

