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
| 测试 | TC-067, TC-068, TC-069 |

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
- [ ] 未知扩展可安全忽略并留摘要
- [ ] permission 进入 Approval
- [ ] Prompt 接受不被误判为完成
- [ ] dispatch_unknown 不盲目重发。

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

## 完成定义
- PR 标题/描述引用 Task ID。
- 所有写入路径均在 write_scopes 内。
- 关联契约、迁移、测试和追踪矩阵同步更新。
- Reviewer 逐条验收；未通过项不得标记 Done。
