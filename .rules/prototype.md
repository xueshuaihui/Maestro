# 原型本地维护规则

> 新版产品原型保留在本地仓库 `prototype/`，**不同步到飞书知识库**。

## 1. 为什么留本地

`prototype/web` 是可运行的 React + Vite 源码工程（多文件组件、状态与样式），属于工程资产而非文档；飞书知识库承载产品设计与交互口径的文字说明，不适合作为源码的单一事实来源。源码继续由 Git 管理，线上文档中仅以文字引用其交互基准地位。

## 2. 定位与边界

- **唯一交互事实基准**：`prototype/web`——8 页组织级信息架构（组织总览 / 工作与项目 / Agent 协作 / AI 组织 / 工作流中心 / 知识中心 / 运行环境 / 质量与治理）+ 12 个弹窗，纯前端 mock 状态，无后端。
- 技术栈：React 18.3 + Ant Design 5.22 + Vite 5，纯 JSX；运行方式见 `prototype/web/README.md`（`npm install && npm run dev`）。
- **代码不移植**：生产前端为 React 19 + TypeScript + antd 6（ADR-0019），原型栈低于生产基线，只作交互与信息架构参照。
- **原型能点 ≠ 代码实现了**：现状三态以线上 `00 现状盘点` 实测为准；第一阶段按线上对齐稿 §7–§9 推进，原型只是交互与信息架构基准，不代表代码已实现范围。
- 历史 v6 原型已退役，取回：`git show baseline-reset-pre:prototype/maestro_v6_demo.html`。

## 3. 本地维护口径

1. `prototype/README.md` 与 `prototype/web/README.md` 保持与本规则一致，说明基准地位、运行方式与边界。
2. 结构守卫：`tests/test_document_contracts.py` 仍校验 `prototype/README.md`、`web/index.html`、`web/package.json`、`web/src` 存在以及 HTML/JS 语法；改动原型时须保持该守卫通过。
3. 若原型交互口径发生变更，先更新原型与 `prototype/README.md`，再同步修订线上 `01 产品总纲` 相应交互章节，并保留「以原型为交互口径、以 `00` 为现状事实」的判据。
4. 不在 `prototype/` 下引入后端服务或生产构建产物；`node_modules/`、`dist/` 由 `.gitignore` 排除。
