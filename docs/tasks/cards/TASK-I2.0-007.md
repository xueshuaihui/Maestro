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
| 依赖 | TASK-I2.0-004, TASK-I2.0-005 |
| 测试 | TC-082, TC-083 |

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
- [ ] 执行上下文关联不丢失
- [ ] 上游产物 revision 进入下游输入
- [ ] QA Defect 与 Project Issue 可互相引用
- [ ] 节点完成报告持久化。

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

## 完成定义
- PR 标题/描述引用 Task ID。
- 所有写入路径均在 write_scopes 内。
- 关联契约、迁移、测试和追踪矩阵同步更新。
- Reviewer 逐条验收；未通过项不得标记 Done。
