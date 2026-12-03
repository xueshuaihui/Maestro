# TASK-I1.1-014 — Ant Design v6 集成与 Maestro Design System

| 属性 | 值 |
|---|---|
| 迭代 | I1.1 |
| 优先级 | P0 |
| 领域 | Desktop |
| 负责角色 | Desktop |
| 验收角色 | Product |
| 建议估点 | 5 SP（Kickoff 重新估算） |
| 状态 | ready_for_refinement |
| 依赖 | TASK-I1.1-002 |
| 测试 | TC-051 |

## 目标
建立统一、成熟、可维护的 React UI 组件体系，保证 Maestro 页面风格和交互一致。

## 实现范围
集成 antd v6 与 `@ant-design/icons` v6；React >=18；使用 ConfigProvider、Maestro Design Tokens 和 `@maestro/ui` 封装。基础表单、表格、导航、弹窗、抽屉、反馈统一使用 antd；专业图形/终端/Diff 使用专用组件。

## 交付物
主题 Tokens、基础组件入口、业务组件样例、组件展示页、lockfile 和视觉回归基线。

## 验收标准
- 基础控件无第二套通用 UI 库。
- 关键页面状态覆盖 loading/empty/error/disabled/conflict/offline。
- 键盘导航、焦点可见和表单错误可访问。
- CI 执行 typecheck、lint、组件单测和关键页面视觉回归。

## 完成定义
同步 FE-001/FE-002、PRD、任务追踪和测试用例；antd 升级策略有 ADR。


## Implementation Contract（与 tasks.yaml 同步）

**Readiness:** `ready`

### Write Scopes
- `src/features/`

### Test Commands
```bash
pnpm test -- --runInBand
pnpm lint
pnpm typecheck
```

### Implementation Steps
1. 读取本卡引用的需求/设计/契约，并将实现目标限定为：集成 antd v6 与匹配版本 icons，建立 ConfigProvider、Maestro Tokens、@maestro/ui 基础封装、组件状态展示和视觉回归基线。
2. 在声明的写入路径内实现：可复用 UI 组件层、浅色工作台主题、组件展示页和锁定依赖。
3. 按验收条件逐条实现和自检：所有基础控件使用统一组件库；关键页面覆盖 loading/empty/error/disabled/conflict；键盘焦点和无障碍检查通过；CI 运行组件测试。
4. 为测试 ID TC-051 增加成功、失败、边界和恢复测试
5. 若涉及 Schema/IPC/Event/Artifact，先更新契约和 migration，再实现 Repository/Service/Handler/UI
6. 运行本卡 test_commands，记录每条命令 exit code、测试 ID 和证据引用

### Failure Cases
- 输入/状态不满足前置条件时拒绝执行并返回稳定错误码
- 重复命令/事件不得重复产生副作用（幂等）
- 权限不足、依赖未完成或资源冲突必须阻止状态推进
- 进程/Daemon 中断后保留检查点和历史记录，不覆盖已有结果

### Design References
- `docs/02_产品需求规格说明书.md`
- `docs/04_领域模型与业务规则.md`
- `docs/05_系统总体架构.md`
- `docs/14_开发任务拆分与依赖.md`
- `docs/15_测试策略与验收计划.md`

### Contract References
- `contracts/traceability.csv`
- `contracts/commands.yaml`
- `contracts/events.yaml`
- `contracts/ipc.schema.json`

