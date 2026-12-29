# I1-T01 · 四方页面映射与路由上下文冻结（关键交接 H-1 交出物）

| 项 | 值 |
|-|-|
| 任务卡 | `I1-T01`「四方页面映射与路由上下文冻结」（todo_id: `rB586w`） |
| 实例与角色 | Implementer（映射冻结清单类执行），`IMP-I1T01-01`；**非审核者**，不替实现者或审核者下结论 |
| 被测 HEAD SHA | `fe57c26bc36425558eb29783ad268edbfaa82316`（短 `fe57c26b`），仓库 `/Users/xuesh/www/Maestro`，`git status --short` 为空 |
| 上游冻结依据 | `DP-01-design.md`（已 `APPROVE`，§3.1–§3.5、§4.4、§6.1、§6.5、§9、§10）；`PCR-RULING-2026-12-29.md`（§1 PCR-01–04、§4 解锁判定）；`I0-T03-cli-six-state-mapping.md`（§2、§3、§6.2）；线上 01 总纲 rev5 §5.1/§5.2/§5.3/§7 |
| 交接点 | **H-1（`I1-T01` → `I1-T02`）**：本文件经 `REV-I1T01-01` 独立复核并由主 agent 登记会签后，`I1-T02` 解锁 |
| 静态 / 运行时标注 | 本卡为**静态映射冻结清单**，`[仅设计]`；未执行真机操作，所有运行时行为一律 `NOT_TESTED`，**本卡不产生任何真机 Client PASS** |
| 三态标注纪律 | `[已实现]`＝HEAD 有源码/契约/迁移路径可指认；`[仅设计]`＝仅文档/契约/原型/空转表；`[待定]`＝口径未决；静态清单核对 PASS ≠ 真机 PASS |

---

## 1. 裁决硬约束落地口径（PCR-01–04）

| PCR | 主 agent 裁决 | 本冻结清单兑现方式 | 标注 / 运行时 |
|-|-|-|-|
| **PCR-01** | 驳回升版，**零增量**；维持契约 `1.12.0` / `156 方法` / `62 事件` / `262 $defs` 与四载体不变 | 不要求新增命令、事件、`$defs` 或迁移；全局搜索由已注册命令组合查询真实项目/工作项/员工，项目概览由既有只读列表命令聚合，不新增 `project.updated`；`project.*`(4) 与 `notification.*`(6) 激活既有契约声明的四/全链路实现 | `[已实现]`（契约冻结基线：`contracts/commands.yaml:1`、`contracts/events.yaml:1`、`contracts/ipc.schema.json:5`、`src-tauri/desktop/src/lib.rs:3306`、`tests/test_document_contracts.py:95,167-172`）；运行时 `NOT_TESTED` |
| **PCR-02** | **批准** 8 页完全替代 14 导航组，同步改写 TC-001 与真机 AX 假设 | 14 组全部并入 8 页、无第 15 一级项；**保留 `/diagnostics` 与 `/diagnostics/design-system` 子路由及 `CLIENT-SMOKE-01` 冻结场景**；`P00–P18` 与 `I<N>-T<NN>` 只进文档/提交，**不进业务界面文案** | `[仅设计]`（替换行为未实现）；旧基线与冻结场景 `[已实现]`（`navigation.ts:48,75-88`、`navigation.test.ts:15-42`、`tests/scenarios/CLIENT-SMOKE-01.json:1-20`）；运行时 `NOT_TESTED` |
| **PCR-03** | **批准，归属 `I1-T05` 七视图容器** | V7 History 由 `I1-T05` 在 `work` 页内补第 7 tab「历史」或右侧详情抽屉承载，数据源为既有 `events`/`event.replay` 与领域查询，不新增命令或表；**`org` 与 `knowledge` 在 I1 仅作容器**，不实现 I2 组织架构/员工/角色业务与 I11 知识中心业务 | `[仅设计]`；V7 具体承载形态 `[待定]`（由 `I1-T05` 落地）；运行时 `NOT_TESTED` |
| **PCR-04** | **批准最小增量**，I1 兑现 ADR-0016 | 关窗隐藏托盘、显式 Quit 经 `system.shutdown`（graceful + 幂等键）受控停止；**仅列为 `I1-T06` 的设计/真机验收约束，不得写成已实现** | `[仅设计]`（托盘 `ExitRequested`/`tray-icon`）；`system.shutdown` 后端 `[已实现]`（`lib.rs:304-320,3066-3175`、`daemon.rs:1344-1430`）；托盘/退出真机 `NOT_TESTED` |

---

## 2. P00–P18 ↔ 新原型 8 页 ↔ 现有 14 组 ↔ 七视图 完整冻结映射（19 行）

> 七视图缩写：`V1 Overview`、`V2 Board`、`V3 Flow`、`V4 Collaboration`、`V5 Agents`、`V6 Deliverables`、`V7 History`（总纲 rev5 §5.3 L348-356）。新原型 8 页一级标签逐字沿用 `prototype/web/src/data/index.js:206-215` 与 `App.jsx:31-55`：组织总览(`overview`)、工作与项目(`work`)、Agent 协作(`collab`)、AI 组织(`org`)、工作流中心(`workflow`)、知识中心(`knowledge`)、执行环境(`runtime`)、质量与治理(`quality`)。

| # | P 码 | 总纲页面（§7） | 新原型 8 页（一级键） | 目标子容器 / 视图 | 现有 14 组对应 | 七视图 | 冻结结论（`I1-T01`） |
|-|-|-|-|-|-|-|-|
| 1 | `P00` | 本机资源扫描 | `runtime` 执行环境 | **首屏落点 `#/runtime`**（扫描完成/跳过后 `#/overview`）；五类计数（发现/已识别/可连接/能力已验证/当前可执行）+「客户端名称、执行路径、版本、协议/Adapter、能力、认证状态、健康状态、最近检查时间」列；未知客户端保留可见标「未知/待适配」，禁把原型 `CLI_ROWS`「已验证/待验证」mock 标签映射为真实状态，缺字段显示真实缺省/`NOT_TESTED` | ① `/startup-cli` 启动与资源 | 组织级（非七视图） | **并入** runtime；①退役为重定向别名；六态判定与 `cli.healthCheck` 属 `DP-02`/`I2-R05`（`I0-T03` §6.2） |
| 2 | `P01` | 总览 | `overview` 组织总览 | 项目执行概况、关注项、组织实时动态、AI 员工工作状态（真实 Daemon） | 无直接项（原 `/work-items` 承担部分入口） | 组织级 | **并入** overview |
| 3 | `P02` | Work Center | `work` 工作与项目 | `overview` + `board` 任务看板 | ② `/work-items`；⑩ `/iterations` | V1 / V2 | **并入** work；②⑩ 退役 |
| 4 | `P03` | Work Item 创建向导 | `work` 工作与项目 | 顶栏「新建工作」→ `newWork` 弹窗（`App.jsx:639-642`），不设一级页 | ② `/work-items`（创建路径） | V1（入口） | **并入** work + 顶栏全局新建 |
| 5 | `P04` | Work Item Workspace | `work` 工作与项目 | 七视图主容器 + 右侧详情面板（V7 按 PCR-03 归 `I1-T05`） | ② `/work-items` | **V1–V7 全部** | **并入** work（核心容器）；②退役重定向 |
| 6 | `P05` | Project Workspace | `work` 工作与项目 | 项目上下文切换 + `overview` 项目卡片 + `board` 项目工作项；Git 仓库绑定走 `repository.add`/`workspace.*` | ⑨ `/projects`；⑪ `/workspaces-integrations` | V1 / V2 | **并入** work（项目上下文）；⑨⑪ 退役重定向 |
| 7 | `P06` | Team Library | `org` AI 组织 | `structure` 组织架构（团队卡） | ④ `/teams` | 组织级 | **并入** org(structure)；④退役（`org` 仅容器） |
| 8 | `P07` | Team Editor | `org` AI 组织 | `structure` 团队卡编辑弹窗 | ④ `/teams` | 组织级 | **并入** org(structure)；④退役（`org` 仅容器） |
| 9 | `P08` | Employee Directory | `org` AI 组织 | `employees` 员工目录 | ⑥ `/employees` | 组织级 | **并入** org(employees)；⑥退役（`org` 仅容器） |
| 10 | `P09` | Role Library | `org` AI 组织 | `roles` 角色库 | ⑦ `/roles` | 组织级 | **并入** org(roles)；⑦退役（`org` 仅容器） |
| 11 | `P10` | Workflow Library | `workflow` 工作流中心 | `templates` 流程模板 | ⑤ `/workflows` | 组织级资产 | **并入** workflow(templates)；⑤退役 |
| 12 | `P11` | Workflow Canvas | `workflow` 工作流中心 + `work` 工作与项目 | `workflow/designer`（组织级设计）+ `work/workflow`（工作项级执行）复用同一画布组件 | ⑤ `/workflows`（画布面板） | V3 Flow | **并入** workflow(designer) + work(workflow)；⑤退役 |
| 13 | `P12` | Assignment Panel | `work` 工作与项目 | `work/chat` 或 `work/workflow` 内执行分配弹窗（`App.jsx:405-409` `assignEmployee`）；I4-T04/T06 后端能力保留 | ② `/work-items`；③ `/execution-center` | V5 / V3 | **并入** work 弹窗；不设一级页 |
| 14 | `P13` | Execution Center | `workflow` 工作流中心 + `quality` 质量与治理 | `workflow/runs` 运行实例 + `quality` 质量门禁/审批 | ③ `/execution-center`；⑬ `/run-queue` | V3 / V7（组织级） | **并入** workflow(runs) + quality；③⑬ 退役 |
| 15 | `P14` | Employee Session Workspace | `collab` Agent 协作 + `work` 工作与项目 | `collab/sessions` 我的会话（组织级）+ `work/chat` Agent 会话（工作项级）；不创建/合并 Session（ADR-0001/0005） | ③ `/execution-center`；② `/work-items` | V5 Agents | **并入** collab(sessions) + work(chat)；③退役 |
| 16 | `P15` | Collaboration Room | `collab` Agent 协作 + `work` 工作与项目 | `collab/rooms` 团队协作室 + `work/room` 协作室 | ② `/work-items`（协作入口） | V4 Collaboration | **并入** collab(rooms) + work(room)；不设一级页 |
| 17 | `P16` | Artifacts & Quality | `quality` 质量与治理 + `work` 工作与项目 | `quality` 质量门禁/审批 + `work/artifacts` 交付成果（产物/缺陷/返工） | ⑧ `/artifacts-events`；⑫ `/defects-rework` | V6 / V7 | **并入** work(artifacts) + quality；⑧⑫ 退役 |
| 18 | `P17` | History & Audit | `quality` 质量与治理 + `work` 工作与项目 | `quality` 审计事件 + `work/history`（原型 6 tab 外补齐，PCR-03 归 `I1-T05`） | ⑧ `/artifacts-events`（事件流）；⑬ `/run-queue` | **V7 History** | **并入** quality + work(history)；⑧⑬ 退役 |
| 19 | `P18` | Runtime Settings | `runtime` 执行环境 + `quality` 质量与治理 | `runtime` CLI/设备/Daemon + `quality` 治理设置 | ⑭ `/settings`；① `/startup-cli` | 组织级 | **并入** runtime + quality；⑭退役；`/diagnostics` 保留为开发子路由 |

**覆盖度核对**：19 行（P00–P18 全覆盖，无缺码/重码）；新原型 8 页全部被引用；旧 14 组全部被引用；七视图 V1–V7 全部被引用。
**容器边界声明**：`org` 页在 I1 仅作容器，只确定 P06–P09 与旧 ④⑥⑦ 的落点和重定向，**不实现 I2 组织架构/员工/角色业务**；`knowledge` 页在 I1 仅作容器，**不实现 I11 知识中心业务**（`DP-01` §1 非目标、§3.2）。

---

## 3. 现有 14 导航组逐组并入 / 退役结论（14 行）

| # | 现有路径与标签（`navigation.ts:28-43`） | 并入目标（8 页 / 子容器） | 结论 | 旧路由一次性重定向与约束 |
|-|-|-|-|-|
| 1 | `/startup-cli` 启动与资源 | `runtime` 执行环境 | **退役为一级项** | `#/runtime`；**P00 首屏落点统一 `#/runtime`**（扫描完成/跳过后 `#/overview`）；五类计数 + 认证状态/最近检查时间列，未知客户端保留可见，禁 mock 标签映射真实状态 |
| 2 | `/work-items` 需求工作台 | `work` 工作与项目 | **退役为一级项** | `#/work`，恢复上次 `workItem` 上下文 |
| 3 | `/execution-center` 执行中心 | `workflow/runs`、`quality`、`collab/sessions`、`work/chat` | **退役为一级项** | `#/workflow?tab=runs` |
| 4 | `/teams` 团队库 | `org` 组织架构 | **退役为一级项** | `#/org?tab=structure`（I1 仅容器落点，不实现 I2 业务） |
| 5 | `/workflows` 工作流库 | `workflow` 模板/设计器 + `work/workflow` | **退役为一级项** | `#/workflow?tab=templates` |
| 6 | `/employees` 员工档案 | `org` 员工目录 | **退役为一级项** | `#/org?tab=employees`（I1 仅容器落点） |
| 7 | `/roles` 岗位库 | `org` 角色库 | **退役为一级项** | `#/org?tab=roles`（I1 仅容器落点） |
| 8 | `/artifacts-events` 产物与事件 | `work/artifacts` + `quality` 审计事件 | **退役为一级项** | `#/work?tab=artifacts` |
| 9 | `/projects` 项目与仓库 | `work` 项目上下文 + `runtime` 仓库诊断 | **退役为一级项** | `#/work`，恢复上次 `project` 上下文 |
| 10 | `/iterations` 研发计划 | `work` 概览/任务看板 | **退役为一级项** | `#/work?tab=board` |
| 11 | `/workspaces-integrations` 工作区与集成 | `work` 项目上下文（Git Worktree 入口）+ `runtime` | **退役为一级项** | `#/work`；后端 `repository.*`/`workspace.*` 不删 |
| 12 | `/defects-rework` 缺陷与返工 | `work/artifacts` + `quality` | **退役为一级项** | `#/quality`；后端 `defect.*`/`rework.*` 不删 |
| 13 | `/run-queue` 运行队列 | `workflow/runs` + `quality` | **退役为一级项** | `#/workflow?tab=runs` |
| 14 | `/settings` 系统设置 | `runtime` + `quality` 治理设置 | **退役为一级项** | `#/runtime`；**`/diagnostics` 与 `/diagnostics/design-system` 保留为开发子路由，不计入一级导航** |

**总口径**：14 组全部并入 8 页、**0 组独立保留、0 新增第 15 一级项**；重定向仅为书签与后退历史的一次性映射，不渲染旧标签为导航项；`src/src/navigation.test.ts:15-42` TC-001 与 `navigation.ts:1-11` 注释按 PCR-02 同步改写，但 `Dev / Diagnostics` AX 标题与 `CLIENT-SMOKE-01` 冻结场景保持不变。

---

## 4. 七视图 ↔ 原型 tab ↔ 路由上下文（V7 归属 PCR-03）

| 七视图 | 原型 `work` tab（`Work.jsx:15-22`） | 生产承载 | 上下文依赖 | 归属与状态 |
|-|-|-|-|-|
| V1 Overview | `overview` 概览 | `work/overview` | `project_id`, `work_item_id` | 顶部固定标题/类型/状态/所属项目/Team&Workflow 版本/Run 进度；`[仅设计]` / `NOT_TESTED` |
| V2 Board | `board` 任务看板 | `work/board` | `project_id`, `work_item_id` | 任务拆分与状态机约束；`[仅设计]` / `NOT_TESTED` |
| V3 Flow | `workflow` 工作流 | `work/workflow` + `workflow/designer` | `work_item_id`, `node_id` | 同一画布组件两处复用；`[仅设计]` / `NOT_TESTED` |
| V4 Collaboration | `room` 协作室 | `work/room` + `collab/rooms` | `work_item_id`, `room_id` | Room 与 Session 分离；`[仅设计]` / `NOT_TESTED` |
| V5 Agents | `chat` Agent 会话 | `work/chat` + `collab/sessions` | `work_item_id`, `session_id` | 不绑定 CLI（ADR-0001/0005）；`[仅设计]` / `NOT_TESTED` |
| V6 Deliverables | `artifacts` 交付成果 | `work/artifacts` + `quality` | `work_item_id`, `artifact_id` | 产物/缺陷/返工；`[仅设计]` / `NOT_TESTED` |
| **V7 History** | **原型无独立 tab（6 tab 缺 1）** | `work/history`（第 7 tab 或右侧详情抽屉）+ `quality` 审计事件 | `work_item_id` / 组织级 | **PCR-03 批准并归属 `I1-T05` 七视图容器**；数据来自既有 `events`/`event.replay` 与领域查询，零新命令/表；具体承载形态 `[待定]`、`[仅设计]` / `NOT_TESTED` |

---

## 5. 路由与上下文约定（层级、持久化、刷新恢复与降级）

| 维度 | 冻结约定 | 依据与标注 |
|-|-|-|
| 一级路由集合 | `#/overview`、`#/work`、`#/collab`、`#/org`、`#/workflow`、`#/knowledge`、`#/runtime`、`#/quality`；侧栏 3 组：`WORKSPACE`、`ORGANIZATION`、`INFRASTRUCTURE`；开发子路由 `#/diagnostics`、`#/diagnostics/design-system` 独立保留 | `DP-01` §3.1/§3.3/§3.5；`prototype/web/src/App.jsx:31-55`；`navigation.ts:48,75-88` `[已实现]`（旧基线）/ `[仅设计]`（新集合） |
| 查询参数与上下文 | 层级与视图以查询参数表达：`#/work?projectId=<id>&workItemId=<id>&tab=<tab>&nodeId=<id>&sessionId=<id>`；沿用 `router.ts:9-55` hash 单一事实源、`pushRoute/backRoute/forwardRoute/syncRouteFromHash`，避免新路径与旧 14 路由混淆 | `router.ts:9-55` `[已实现]`；扩展上下文 `[仅设计]` / `NOT_TESTED` |
| **组织级（`S-ORG`）** | 隐式单组织、无 `organization_id`、不建 `organizations` 多租户表、不加 `projects.organization_id`；侧栏「Maestro Studio / 本地组织 · 管理员」改为**只读本地组织标识**（非可点切换器）；上下文 `{}`；工作台默认落点 `#/overview` | `DP-01` §4.5、§6.5；`contracts/schema.sql:87-113` `[已实现]`（无表）；UI 重组 `[仅设计]` |
| **项目级（`S-PROJECT`）** | 上下文 `{project_id}`，hash `?projectId=` + `localStorage.lastProjectId`；选中/创建项目后写 hash 与本地布局，后续 `repository.add` 绑定真实 Git 仓库；项目不存在 → 降级 `S-ORG` + 提示；切换项目清空 `work_item_id` | `DP-01` §6.2、§6.5、§4.3 零增量回退 `[仅设计]` / `NOT_TESTED` |
| **工作项级（`S-WORK_ITEM` / `S-VIEW`）** | `S-WORK_ITEM`＝`{project_id, work_item_id}`（hash `?projectId=&workItemId=` + `localStorage.lastWorkItemId`，须满足 `work_item.project_id === context.project_id`）；`S-VIEW`＝`S-WORK_ITEM ∪ {tab, node_id?, session_id?}`；工作项不存在或跨项目 → 降级 `S-PROJECT` + 提示；切 tab 仅改 `tab`，同一业务对象只维护一份事实数据 | `DP-01` §6.2、§6.5；总纲 §4.1 L287 `[仅设计]` / `NOT_TESTED` |
| **布局持久化** | WebView `localStorage` 键 `maestro.ui.layout.v1`：`{siderCollapsed, siderWidth, inspectorOpen, inspectorWidth, lastProjectId, lastWorkItemId}`；零新表、零迁移、不写 SQLite；刷新先恢复布局，再用真实 Daemon 数据校验 ID | `DP-01` §4.4 `[仅设计]` / `NOT_TESTED` |
| **刷新恢复与降级** | ① 层级单调 `ORG ≤ PROJECT ≤ WORK_ITEM`，子 ID 不得在父级缺失时存在；② 一切 ID 以 Daemon 返回为准，校验失败就低降级并清空失效 ID，禁止伪造/回退 mock；③ 刷新只恢复布局与 ID，业务数据从 Daemon 重取；④ `S-OFFLINE`：Daemon 不可达时保留最近有效上下文只展示离线态，不覆盖持久化 ID，重连后重校验；⑤ `back/forward` 不产生重复条目；⑥ 清空 `maestro.ui.layout.v1` 可回滚至 `#/overview` | `DP-01` §4.4、§6.5、§8 `[仅设计]` / `NOT_TESTED` |
| **P00 启动首屏与非阻塞** | App 壳 `startupScan` reducer 单次 `cli.scan` 跨 8 页保留，**首屏统一 `#/runtime`**（或上次有效 hash），扫描完成/跳过后进入 `#/overview`；五类计数与认证状态/最近检查时间列来自真实 `cli.scan`/`cli.list`/`system.getStatus`；扫描失败不阻塞主界面，未知客户端保留可见，缺字段显示真实缺省/`NOT_TESTED` | `App.tsx:292-320`、`StartupCliPage.tsx:67-93`、`state-machine.ts:143-160` `[已实现]`（现有三计数）/ `[仅设计]`（新口径）；`I0-T03` §6.2 |
| **页面码纪律** | `P00–P18`、`I<N>-T<NN>`、`DP-01` 与 `PCR-*` 仅出现在文档与提交，**不得进入业务界面文案**；一级导航文案逐字沿用原型 8 页标签；生产基线 React 19 + antd 6，不移植原型 antd 5 代码 | `DP-01` §1、§3.5； `.rules/prototype.md:11-14` `[已实现]`（现行界面无新码泄漏）/ `[仅设计]`（新组装） |

---

## 6. 状态标注汇总（静态 vs 运行时分离）

| 对象 | 标注 | 运行时 | 证据 / 说明 |
|-|-|-|-|
| 契约四载体 `1.12.0` / `156` / `62` / `262` | `[已实现]` | `NOT_TESTED` | `commands.yaml:1`、`events.yaml:1`、`ipc.schema.json:5`、`lib.rs:3306`、`tests/test_document_contracts.py:95,167-172` |
| 现有 14 导航组 / TC-001 冻结 / `/diagnostics` 子路由 / `CLIENT-SMOKE-01` | `[已实现]` | `NOT_TESTED`（`I0-T01` 限 `CLIENT-SMOKE-01` PASS，不覆盖本包） | `navigation.ts:28-43,48,75-88`、`navigation.test.ts:15-42`、`tests/scenarios/CLIENT-SMOKE-01.json:1-20`、`evidence/I0-T01/gate.json:1-16` |
| 现有 hash 路由与启动扫描 reducer | `[已实现]` | `NOT_TESTED` | `router.ts:9-55`、`App.tsx:292-320,810-815` |
| `system.shutdown` 后端（graceful/force_after_confirmation + 幂等键） | `[已实现]` | `NOT_TESTED` | `lib.rs:304-320`、`daemon.rs:1344-1430` |
| 新 19 行四方映射 / 14 组退役 / 8 页替换 / 上下文持久化 / V7 承载 | `[仅设计]` | `NOT_TESTED` | 本文件 §2–§5；`DP-01` §3、§4.4、§6.5 |
| 托盘与 `ExitRequested` 关窗隐藏（ADR-0016） | `[仅设计]` | `NOT_TESTED` | `tauri.conf.json:12`、`Cargo.toml:25` 无 tray；**不得写成已实现** |
| `org` / `knowledge` 的 I1 容器业务 | `[仅设计]`（容器占位） | `NOT_TESTED` | I1 不实现 I2/I11 业务 |
| V7 History 具体 UI 形态（第 7 tab vs 右侧抽屉） | `[待定]` | `NOT_TESTED` | PCR-03 归属 `I1-T05` 落地 |

---

## 7. H-1 交出物清单与 `I1-T02` 接收约束

| 项 | 内容 |
|-|-|
| **H-1 交出物 1** | 本文件 `output/phase1/I1-T01-four-way-mapping-frozen.md`：19 行四方映射（§2）、14 组逐组并入/退役结论（§3）、七视图与 V7 归属（§4）、路由与上下文约定（§5） |
| **H-1 交出物 2** | PCR-01–04 落地口径锁定表（§1）：零契约增量、8 页替 14 组且保留 `/diagnostics` 与 `CLIENT-SMOKE-01`、V7 归 `I1-T05`、ADR-0016 属 `[仅设计]` |
| **H-1 交出物 3** | 旧 14 路由 → 8 页一次性重定向表（§3）与 `#/runtime` 首屏落点口径（§5） |
| **H-1 会签路径** | 交主 agent 另派独立 Reviewer `REV-I1T01-01` 复核 → 主 agent 登记 H-1（`I1-T01`→`I1-T02`）会签 → `I1-T02` 解锁（PCR §4） |
| **`I1-T02` 接收约束 1** | 仅以本文件 §3 的 8 个一级键与 3 侧栏分组重建全局布局（左导航、顶工具栏、主工作区、右侧详情面板）；不得恢复 14 项导航，不得新增第 15 一级项；`/diagnostics` 子路由与 `Dev / Diagnostics` AX 标题原样保留 |
| **`I1-T02` 接收约束 2** | 布局折叠/尺寸与上下文持久化按 §5 的 `maestro.ui.layout.v1` 与 hash 查询参数落地；刷新恢复须经 Daemon 校验并就低降级，禁止 mock/IPC 伪造或回退原型 `data/index.js` 数据 |
| **`I1-T02` 接收约束 3** | 遵守 PCR-01 零增量：不新增命令/事件/`$defs`/迁移，四载体维持 `1.12.0/156/62/262`；顶栏原侧栏过滤 `Input` 由全局搜索入口取代时，数据来自已注册命令的真实只读组合查询 |
| **`I1-T02` 接收约束 4** | 一级导航文案逐字沿用 8 页原型标签；`P00–P18` 与 `I<N>-T<NN>` 不进业务界面文案；源数据经 `call()` 由 Daemon 返回 |
| **`I1-T02` 接收约束 5** | 触碰 `navigation.test.ts` TC-001 须按 PCR-02 同步改写且不弱化其余守卫；所有运行时项在实现后保持 `NOT_TESTED` 直至独立 Client Verifier 以新 HEAD SHA 真机验收 |

---

## 8. 真机验证方式（绑定 HEAD SHA，禁止 mock/IPC 替代）

| 项 | 要求 |
|-|-|
| 绑定 HEAD | 本静态清单绑定 `fe57c26bc36425558eb29783ad268edbfaa82316`（`fe57c26b`）；任何实现改动后须以**新 HEAD SHA** 复跑受影响真机验证，旧 SHA 证据不得顶替 |
| 驱动与证据 | 由独立 Client Verifier 用 `scripts/client_harness.py` 驱动真实 release 客户端，键盘/读屏用 `scripts/keyctl.swift` 与 `axctl`，产出 `gate.json`（`method=real_client_operation`）；harness 校验内嵌 commit 与 `--head` 一致、`Mock Mode=DISABLED` |
| 冻结场景保护 | `tests/scenarios/CLIENT-SMOKE-01.json`（`mode: diagnostics_path`）冻结不动，`I0-T01` 在 `fe57c26b` 的 PASS 仅覆盖该场景；新增场景须经主 agent 冻结后另派 Verifier，不得改旧场景冒充新验收 |
| 禁止替代 | `call()`/IPC 直调、API 测试、mock 数据、截图视觉审阅、实现者自测、活守卫 PASS 均**不构成 Client PASS** |
| 本卡对应真机核对项（待冻结场景） | ① 8 个一级导航标签与旧 14 路由重定向、无页面码文案；② `#/runtime` 首屏五类计数/认证状态/最近检查时间列与未知客户端可见；③ `org`/`knowledge` 仅容器无 I2/I11 业务；④ `/diagnostics` 与 `CLIENT-SMOKE-01` 在新 HEAD 可复跑。以上均 `NOT_TESTED`，本卡**不产生 Client PASS** |
| 五态纪律 | `PASS / FAIL / BLOCKED / NOT_TESTED / UNSUPPORTED`；静态核对与运行时行为分列标注 |

---

## 9. 需主 agent 裁决 / 登记事项

| # | 事项 | 性质 |
|-|-|-|
| 1 | 独立复核 `REV-I1T01-01` 指派与 H-1（`I1-T01`→`I1-T02`）会签登记 | **H-1 解锁必需**（PCR §4） |
| 2 | 本卡 §8 新增真机核对场景是否冻结及命名（本卡不创建场景文件） | 需主 agent 冻结后另派 Client Verifier |
| 3 | 实际代码改动与本地提交授权（不推送远程） | PCR §4 已列为「待项目负责人确认事项」，不由本卡代决 |
| 4 | 旧 14 路由一次性重定向的兼容保留期限（本冻结默认仅作书签/后退一次性映射，不渲染旧标签） | 若需延长兼容期或改口径，需主 agent 裁决 |

> **诚实性声明**：本文为 HEAD `fe57c26bc36425558eb29783ad268edbfaa82316` 的静态映射冻结清单，所有结论仅来自已 APPROVE 的 `DP-01`、主 agent PCR 裁决、`I0-T03` 与仓库静态核对及线上 01 总纲 rev5；未执行任何真机或运行时操作，运行时行为一律 `NOT_TESTED`，不产生真机 Client PASS；本实例未修改业务代码、契约、迁移、守卫、CI、规则、线上文档或看板，未提交 git，不代替 Reviewer 下复核结论。
