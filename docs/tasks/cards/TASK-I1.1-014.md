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
