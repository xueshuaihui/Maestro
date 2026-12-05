# TASK-I2.0-002 — ACP 事件归一化、权限桥接与会话生命周期映射

| 属性 | 值 |
|---|---|
| 迭代 | I2.0 |
| 优先级 | P0 |
| 领域 | Adapter/Execution |
| 负责角色 | Adapter |
| 验收角色 | Security |
| 就绪度 | ready |
| 状态 | ready_for_refinement |
| 估点 | 8 SP（Kickoff 可重估，不改变范围） |
| 依赖 | TASK-I2.0-001 |
| 测试 | TC-067、TC-068、TC-069、TC-105、TC-106、TC-109 |

## 目标
将 ACP message/tool/permission/session/usage update 转换为 Maestro RuntimeEvent；实现 Prompt outcome、cancel race、断连与恢复语义。

## 写入范围（硬约束）
- `src-tauri/crates/maestro-adapters/src/acp/event_mapper.rs`
- `src-tauri/crates/maestro-adapters/src/acp/permission_bridge.rs`
- `src-tauri/crates/maestro-adapters/src/acp/session_bridge.rs`
- `src-tauri/crates/maestro-adapters/tests/acp/`

## 互斥资源
- `acp-event-mapping`

## 实施步骤
1. 定义 RuntimeEvent 枚举和稳定 event_type
2. 实现 ACP typed update 映射
3. 实现 permission request 到 Approval 的关联
4. 实现 Prompt 接受/完成状态分离
5. 实现 cancel timeout、断连和 resume capability truth table

## 验收标准
- [ ] AC-01：未知扩展可安全忽略并留摘要
- [ ] AC-02：permission 进入 Approval
- [ ] AC-03：Prompt 接受不被误判为完成
- [ ] AC-04：dispatch_unknown 不盲目重发

## 测试命令
```bash
cargo test -p maestro-adapters acp::event_mapper
cargo test -p maestro-adapters acp::session_bridge
```

## 失败场景
- 重复 Host event 幂等去重
- resume 不支持时返回 unsupported capability
- prompt outcome unknown 时不自动重复发送

## 交付证据
- 事件映射表
- 权限 E2E 记录
- cancel/resume 故障测试

## 关联文档
- `docs/06_CLI扫描与ACP适配器方案.md`
- `docs/07_会话任务分发与恢复设计.md`
- `docs/36_ACP通用客户端SDK集成与Adapter实现规范.md`
- `contracts/events.yaml`
- `contracts/ipc.schema.json`

## 强制真实客户端操作验证（V1.9.2）
- **必须执行：** `required=true`；验证角色：`client_operation_verifier`；客户端类型：`maestro_desktop_client`。
- **入口：** `Maestro Desktop Client：功能页面或开发诊断页`
- **场景清单：** `Task Execution Plan 中冻结的 client_validation.scenarios`
- **场景覆盖：** 每条 AC-xx 至少对应一个独立 scenario；Planner 必须在 Task Execution Plan 中冻结 GUI 前置条件、具体操作步骤、预期结果、失败/恢复路径和清理步骤。
- **必须由独立 Client Operation Verifier 逐条执行；禁止 Mock/API-only/CLI-only/截图审阅/Implementer 自测替代：**
- `CLIENT-TASK-I2.0-002-01` — 从真实客户端界面操作并验证：未知扩展可安全忽略并留摘要（验收引用：AC-01）
- `CLIENT-TASK-I2.0-002-02` — 从真实客户端界面操作并验证：permission 进入 Approval（验收引用：AC-02）
- `CLIENT-TASK-I2.0-002-03` — 从真实客户端界面操作并验证：Prompt 接受不被误判为完成（验收引用：AC-03）
- `CLIENT-TASK-I2.0-002-04` — 从真实客户端界面操作并验证：dispatch_unknown 不盲目重发（验收引用：AC-04）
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

