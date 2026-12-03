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
| 依赖 | TASK-I2.0-004, TASK-I2.0-005, TASK-I2.0-006, TASK-I2.0-007 |
| 测试 | TC-087, TC-088, TC-089, TC-090 |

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
- [ ] 导出可验证
- [ ] 日志保留不误删正式资产
- [ ] 私有思维链/secret 不进入持久层
- [ ] 从 Idea 到 Retro/Knowledge 完整追溯。
- [ ] 至少一个目标真实 Host × OS 完成 Smoke；每项能力均有状态和证据。
- [ ] Mock PASS 与真实 Host PASS 分开归档；未验证能力不可分配。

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

## 完成定义
- PR 标题/描述引用 Task ID。
- 所有写入路径均在 write_scopes 内。
- 关联契约、迁移、测试和追踪矩阵同步更新。
- Reviewer 逐条验收；未通过项不得标记 Done。
