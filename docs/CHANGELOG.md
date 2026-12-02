# Changelog

## V1.3.0 Final
- 将启动扫描从“CLI 可执行文件列表”升级为开放式 Agent Client Discovery，覆盖 CLI、桌面应用、IDE 扩展和本地端点。
- 增加跨平台 Discovery Provider、未知客户端候选登记、发现与 Adapter/可执行能力分离。
- 增加豆包桌面端、Doubao CLI、Doubao Dev CLI（dbx）的独立发现和能力分类规则。
- 采用 Ant Design React v6 作为基础 UI 组件库，增加 Maestro Design System、主题 Tokens、组件封装和质量门禁。
- 增加 ARC-007、FE-002、任务卡 TASK-I1.1-010/011、TC-046/047/048 和 IPC Agent Client 查询契约。

# Changelog

## 1.2.0 Final — 2026-12-02

- 实质更新 PRD、领域模型、Runtime、Session/Assignment、数据模型和 IPC/事件契约。
- 增加 Project/Repository、Iteration、Development Task、Claim、Workspace、Defect/Rework Cycle 的完整业务关系。
- 采用 Workflow Node Task 与 Development Task Execution Generation 两类统一 Runtime Execution Unit；返工通过 generation + Attempt 表达，不在 Workflow DAG 中形成环。
- 定义 Work Item Context 范围的 Employee Session，默认跨 Work Item 隔离 Host 对话上下文。
- 增加 Git Worktree/Branch、Workspace Lease、Integration Task 的并行研发隔离规则。
- 补齐 115 条 IPC 命令、50 类事件及 JSON Schema 引用；补齐 JSON Schema 输出对象。
- 增加 Frontend Architecture、标准产品研发工作流和结构化产物/交接契约。
- 将 109 项开发工作拆为机器可读任务清单与独立任务卡，映射到 47 个测试用例。
- 增加逐条需求追踪 CSV、SQLite migration 基线和运行手册。
- 增加通知 Inbox/偏好/OS best-effort 机制、P23 页面、3 个 IPC 事件、6 个基础命令及通知测试。
- 将 V1.1→V1.2 迁移补齐复合唯一父键、Revision 引用完整性和跨聚合一致性触发器；预检增加旧数据冲突扫描。
- 原 V3.2 原型保留并标注其模拟边界；新增 P23 通知收件箱补充原型；全部 P17–P23 页面由补充原型和页面规格共同定义。
- 新增 Work Item/Repository、Workflow Run/Node Task、Assignment/Team Member、Workspace/Repository、Attempt/Session/Binding、Defect/Rework Attempt、Handoff/Run、Artifact/Project 等跨聚合 DDL 约束；新装库与升级库规则保持一致。
