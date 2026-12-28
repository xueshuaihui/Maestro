# prototype/ — 交互事实基准（新版原型）

**2026-12-28 起唯一交互事实基准**：`web/`，导入自 `maestro_ai_organization_prototype/web`（用户拍板①：前端交互布局完全迁移到本设计）。

## 是什么

- React 18 + Ant Design 5 + Vite 的**纯前端可点原型**：8 页组织级信息架构（组织总览 / 工作与项目 / Agent 协作 / AI 组织 / 工作流中心 / 知识中心 / 运行环境 / 质量与治理）+ 12 个弹窗，全部本地 mock 状态，无后端。
- 运行方式见 `web/README.md`（`npm install && npm run dev`）。

## 边界（重要）

1. **只作交互与信息架构参照，代码不移植**：生产前端是 React 19 + TypeScript + antd **v6**（ADR-0019，`docs/03` §6/§8）；本原型的 antd 5 / React 18 / 纯 JSX 栈低于生产基线。
2. **原型能点 ≠ 代码实现了**：现状三态一律以 `docs/00_现状盘点.md` 实测为准。
3. 总纲 P00–P18 页面码与本原型 8 页、现有 14 导航组的映射随 I1 任务卡产出（`docs/02` §11.2）。
4. 旧 v6 原型（`maestro_v6_demo.html` + 49 探针）已退役：`git show baseline-reset-pre:prototype/maestro_v6_demo.html`。

## 目录

```
prototype/
├── README.md      ← 本说明
└── web/           ← 新原型源码（不含 node_modules / dist）
```