# 交互原型（prototype）

本目录**仅保留终版**：`maestro_v6_demo.html` —— 单文件、零依赖、零外链、打开即用，按 `docs/04`–`docs/07` 重建的 V2.0 **可执行规格**。设计争议以它为准；代码实现以 `docs/` 与 `contracts/` 为准。

## 它是什么

- **开工是一次提交**：一句话 → 草案（流程 / 验收 / 人 / 工具）→ 四检（`goal` / `route` / `crew` / `env`）→ 开工。**必填 0 个**；改一处用一句话说，真命中原句并留痕。
- **执行器只有本机外部 CLI**：5 条真实状态（discovery / health / auth / adapter 四列分开），**没有内置执行引擎、没有兜底**；0 个健康 CLI → `env` FAIL、开工按钮禁用、不产生 Run。
- **每个节点都解释"为什么是它"**：解析顺序 = 节点显式指定 > 草案固定 > 自动；实现类节点按 `IDE+4 / terminal+2 / resume+1 / 无文件-3` 上浮。
- **会话是两层**：员工会话（员工 × 需求）× 宿主会话（某个 CLI 的 session id）；工种间同行会话带轮次与 token 预算，三个出口：收敛成决策 / 未收敛升级 / 无结论关闭必须落 outcome。
- **知识只能提不能自批**：业务库与技能库分设，候选 → 审核（岗位 owner 必选 + 失效条件）→ 批准 → 失效；`stale` 自动剔除上下文；进上下文要过 ContextPack 的 token 预算与截断。

不连接 daemon / SQLite / ACP / git，数据全部是文件内静态模拟；每个数字与状态名都能在 `docs/04`–`docs/07` 找到依据。

## 8 页清单

| # | 页面（hash） | 讲什么 |
|---|---|---|
| 1 | `#/launch` 开工 · 对话式 | 一句话 → 草案；0 个必填，生成方案不建 Run |
| 2 | `#/draft` 开工 · 草案与四检 | 流程/验收/人/工具 + 四检 + 9 节点逐行（执行人、工具、**理由**）+ 一句话修订 + 开工成功条（会话预估 / 已审知识带入 4 条 / 候选预估）+ **10 秒撤回** |
| 3 | `#/wizard` 开工 · 表单式 | 第二式：五步向导（目标 / 路线 / 人 / 工具 / 提交），产出同一份草案 |
| 4 | `#/run` 运行监控 | 9 节点（8 Agent + 1 人工）状态与事件时间线；重派三种代价（从头执行 / 产物带过 / 会话与检查点保留） |
| 5 | `#/executors` 执行器 | 5 条本机 CLI 的四列状态、能力矩阵与权重、逐节点解析预览、全部不健康模拟、接入引导 |
| 6 | `#/sessions` 会话 | 宿主会话与同行会话、逐轮转录、封存、发起同行会话、两轮无结论升级、关闭必落 outcome、**沉淀为知识候选** |
| 7 | `#/knowledge` 知识 | 业务库/技能库分设、候选 → 审核 → 批准 → 失效、`stale` 剔除、Agent 自批被拒、ContextPack 预览（token 预算 + 截断 + `content_hash`） |
| 8 | `#/setup` 接入与设置 | 扫描本机 CLI、接入命令、执行器目录维护、"没有内置执行器"硬口径 |

## 演示路线（顶部「演示路线」8 步）

① 写一句要做什么 → ② 草案与四检 → ③ 改一处（真命中原句）→ ④ 开工 + 10 秒撤回 → ⑤ 运行监控与重派三种代价 → ⑥ 会话与知识候选 → ⑦ 知识两库 + stale + ContextPack → ⑧ 执行器与 `env` 阻断。

每步自带状态设置，可单独跳页；想自己走就按 1→8 点左侧导航。

## 自检命令

```bash
# 1) 语法 / 标签闭合 / console error / 裂图 快检（0 错即通过）
python3 <SKILL_DIR>/scripts/shot.py prototype/maestro_v6_demo.html

# 2) HTML 解析 + 逐段 node --check（文档契约守卫，顺带守住 prototype/README.md 的本地链接）
.venv/bin/python tests/test_document_contracts.py

# 3) 文档索引与哈希对账
python3 scripts/docs_lifecycle.py --verify
shasum -a 256 -c docs/SHA256SUMS.txt
```

页面暴露只读探针 `window.__v6`（`page()` / `state()` / `checksMap()` / `ready()` / `reason(nodeId)` / `tool(nodeId)` / `launched()` / `run()` / `healthy()` / `candidates()` / `errors()`），可在控制台逐条核对关键路径。

## 发布对账（终版）

- 文件：`prototype/maestro_v6_demo.html`，sha256 `7a39a8144bf1ac6a05e0c11f9b9dde7021839ed2d9c0c7e56e06149843f59965`
- 线上：app `app_17mpndhh9jr` · release `7723554829864455131`（`finished`，导出 `index.html` 与本地逐字节一致）
