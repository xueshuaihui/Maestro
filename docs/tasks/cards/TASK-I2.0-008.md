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
| 依赖 | TASK-I2.0-004, TASK-I2.0-005, TASK-I2.0-006, TASK-I2.0-007 |
| 测试 | TC-084, TC-085, TC-086 |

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
- [ ] 按项目/需求/员工/角色/Attempt 查询活动
- [ ] 版本与审核状态清晰
- [ ] 未批准知识不显示为可复用
- [ ] 大日志分页加载。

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

## 完成定义
- PR 标题/描述引用 Task ID。
- 所有写入路径均在 write_scopes 内。
- 关联契约、迁移、测试和追踪矩阵同步更新。
- Reviewer 逐条验收；未通过项不得标记 Done。
