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
| 依赖 | TASK-I2.0-003, TASK-I2.0-002 |
| 测试 | TC-073, TC-074, TC-075 |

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
- [ ] 同 Stream 并发写 seq 唯一且连续
- [ ] 重复 source_event_id 幂等
- [ ] 失败时 Attempt 不得假完成
- [ ] 哈希链可检测篡改。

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

## 完成定义
- PR 标题/描述引用 Task ID。
- 所有写入路径均在 write_scopes 内。
- 关联契约、迁移、测试和追踪矩阵同步更新。
- Reviewer 逐条验收；未通过项不得标记 Done。
