# FE-002 UI 组件库与 Maestro Design System

| 属性 | 值 |
|---|---|
| 文档 ID | FE-002 |
| 版本 | 1.3.0 |
| 状态 | Engineering Baseline |
| 组件库 | Ant Design React v6 |
| 关联 | PRD-001、UX-001、FE-001、TEST-001 |

## 1. 选型结论
Maestro Desktop 使用 Ant Design React（`antd`）v6 作为基础 UI 组件库。React >=18；`@ant-design/icons` 与 antd 使用相同主版本；精确版本由 package lock 锁定。Ant Design 官方 v6 迁移指南明确 React 18+ 与 icons v6 配套要求。

## 2. 采用范围
基础组件统一使用 Ant Design：Layout、Menu、Breadcrumb、Button、Input、Select、Form、Table、Tree、Tabs、Modal、Drawer、Dropdown、Tooltip、Tag、Badge、Alert、Progress、Empty、Skeleton、Result、DatePicker、Notification、Message。禁止再引入另一套通用基础 UI 库。

专业组件允许单独选型：React Flow/G6 用于工作流/依赖图；终端、日志、Diff 使用专用渲染器。它们必须服从 Maestro 统一字体、间距、状态色、焦点和主题 Tokens。

## 3. Maestro 视觉基线
浅色简洁工作台：低饱和中性色为主，主色只用于主要操作和选中态；成功/警告/错误颜色仅表达状态；卡片弱边框、轻分隔、克制阴影；紧凑但可读的表格密度；统一 4px/8px 间距尺度。

通过 `ConfigProvider` 和 `theme` Token 集中配置：主色、背景、容器、边框、文本层级、圆角、控件高度、字号、阴影和动效。禁止业务页面直接修改 antd 内部 DOM 结构或依赖未公开 class。

## 4. 代码组织
- `shared/ui/antd/`：ConfigProvider、locale、主题、基础组件入口。
- `shared/ui/maestro/`：StatusTag、AgentClientCard、CapabilityMatrix、AssignmentEditor、SessionStatePanel、ArtifactList、ApprovalPanel、EventTimeline。
- `shared/theme/`：tokens、浅色主题、未来暗色主题预留。
- `features/`：只组合业务组件，不复制通用表单/表格/弹窗实现。

## 5. 质量门禁
- 组件目录由真实客户端内的诊断页承载：`/diagnostics/design-system`（由 Dev/Diagnostics → State Matrix → `Open Design System` 进入）。它是应用内的真实路由，不是独立 Storybook 服务器，因此必须能被 `client_operation_verifier` 在安装包上直接触达。
- 组件目录覆盖默认、加载、空、错误、禁用、冲突状态，并对每个状态给出文字 + 图标 + 颜色的多重表达；权限/不可用状态由 `disabled` 承载。
- CI 执行 typecheck、lint、单元测试与组件测试（`pnpm --dir src run test:components`，由 `pnpm test` 串联，随既有 `unit test` 步骤执行，不新增工作流步骤；见 PCR-I1.1-014-005）；组件测试与页面共用同一份覆盖矩阵常量，测试名可逐字比对。
- 视觉回归采用双层基线（ADR-0019）：CI 层断言 `react-dom/server` 产出的结构与无障碍标记（class、`aria-*`、`<th scope>`、label、disabled 属性）；像素层由强制真实客户端 Gate 的截图承担，不做 CI 内逐像素比对。
- antd 升级必须先处理 deprecation，执行官方迁移检查，校验 Modal/Drawer/Select/Table 等关键交互与截图。v6 中 `Alert` 的 `message` 已废弃，统一使用 `title`。
- 检查键盘导航、焦点可见、屏幕阅读器标签、表单错误和非颜色状态提示；这些在真实客户端 Gate 中由真实 Tab 序列与 UIA 属性读取验证，不以源码断言替代。

## 6. 安装基线
```bash
pnpm add antd@^6 @ant-design/icons@^6
```
实际依赖精确版本必须由 lockfile 固定，CI 使用 frozen lockfile；不得依赖运行时 CDN。

`@ant-design/icons` 必须声明为**直接依赖**：`antd` 只通过传递依赖带入它，而 pnpm 的严格隔离会让直接 `import` 报 `ERR_MODULE_NOT_FOUND`。当前锁定 `antd@6.7.2` 与 `@ant-design/icons@6.3.4`，主版本同步。
