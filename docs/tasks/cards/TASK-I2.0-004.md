# TASK-I2.0-004 — Execution Journal 写入、查询、流序号和哈希链服务

| 属性 | 值 |
|---|---|
| 迭代 | I2.0 |
| 优先级 | P0 |
| 领域 | Domain/Persistence |
| 负责角色 | Daemon |
| 验收角色 | QA |
| 就绪度 | ready |
| 状态 | ready_for_refinement |
| 估点 | 8 SP（Kickoff 可重估，不改变范围） |
| 依赖 | TASK-I2.0-003、TASK-I2.0-002 |
| 测试 | TC-073、TC-074、TC-075、TC-105、TC-106、TC-109 |

## 目标
实现 Stream lifecycle、append-only Journal Repository、per-stream seq、source event 幂等、canonical JSON hash chain、分页查询和 Event projection。

## 写入范围（硬约束）
- `src-tauri/crates/maestro-domain/src/execution_log/`
- `src-tauri/crates/maestro-application/src/use_cases/execution_log/`
- `src-tauri/crates/maestro-infrastructure/src/sqlite/execution_log/`
- `src-tauri/crates/maestro-ipc/src/commands/execution_log/`
- `src-tauri/crates/maestro-infrastructure/tests/sqlite/`

## 互斥资源
- `execution-journal-service`

## 实施步骤
1. 实现 stream open/close 与快照
2. BEGIN IMMEDIATE 下分配 seq 并插入 record
3. canonical JSON 与 SHA-256 previous_hash
4. source_event_id 去重
5. cursor pagination 与 run/project projection

## 验收标准
- [ ] AC-01：同 Stream 并发写 seq 唯一且连续
- [ ] AC-02：重复 source_event_id 幂等
- [ ] AC-03：失败时 Attempt 不得假完成
- [ ] AC-04：哈希链可检测篡改

## 测试命令
```bash
cargo test -p maestro-domain execution_log
cargo test -p maestro-infrastructure execution_log
```

## 失败场景
- DB busy 使用 bounded retry
- hash mismatch 标记 integrity warning
- record insert failure blocks attempt completion

## 交付证据
- 并发 100 writer 测试
- 崩溃恢复测试
- hash tamper test

## 关联文档
- `docs/37_执行日志事件溯源与角色员工活动记录设计.md`
- `contracts/schema.sql`
- `contracts/commands.yaml`
- `contracts/events.yaml`
- `contracts/schemas/execution-log-record.schema.json`

## 强制真实客户端操作验证（V1.9.2）
- **必须执行：** `required=true`；验证角色：`client_operation_verifier`；客户端类型：`maestro_desktop_client`。
- **入口：** `Maestro Desktop Client：功能页面或开发诊断页`
- **场景清单：** `Task Execution Plan 中冻结的 client_validation.scenarios`
- **场景覆盖：** 每条 AC-xx 至少对应一个独立 scenario；Planner 必须在 Task Execution Plan 中冻结 GUI 前置条件、具体操作步骤、预期结果、失败/恢复路径和清理步骤。
- **必须由独立 Client Operation Verifier 逐条执行；禁止 Mock/API-only/CLI-only/截图审阅/Implementer 自测替代：**
- `CLIENT-TASK-I2.0-004-01` — 从真实客户端界面操作并验证：同 Stream 并发写 seq 唯一且连续（验收引用：AC-01）
- `CLIENT-TASK-I2.0-004-02` — 从真实客户端界面操作并验证：重复 source_event_id 幂等（验收引用：AC-02）
- `CLIENT-TASK-I2.0-004-03` — 从真实客户端界面操作并验证：失败时 Attempt 不得假完成（验收引用：AC-03）
- `CLIENT-TASK-I2.0-004-04` — 从真实客户端界面操作并验证：哈希链可检测篡改（验收引用：AC-04）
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

