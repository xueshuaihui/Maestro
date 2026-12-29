# DP-01 · 统一工作空间与导航替换技术方案（待独立审核）

| 项 | 值 |
|-|-|
| 门禁卡 | `DP-01`「统一工作空间与导航替换技术方案（前置门禁）」（todo_id: `rPQTFL`） |
| 覆盖任务 | `I1-T01`–`I1-T06`；`I1-T01` 四方页面映射并入本方案**一次审核冻结**（对齐稿 §8） |
| 实例与角色 | `DES-DP01-01` 初稿、`DES-DP01-02` 方案修订，Designer（技术方案设计/修订）；两实例相互独立、不复用上下文，**均不得担任同一 DP 的 Reviewer**（复审另派 `REV-DP01-02`） |
| 被测 HEAD SHA | `fe57c26bc36425558eb29783ad268edbfaa82316`（短 `fe57c26b`），仓库 `/Users/xuesh/www/Maestro`，工作区干净 |
| 输入依赖 | `I0-T03` 映射清单；`I0-T01` 真机证据 `evidence/I0-T01/gate.json`（限 `CLIENT-SMOKE-01`，`real_client_operation: PASS`）；线上 01 总纲（revision 5）、02 迭代规划 §12（revision 6）、00 现状盘点（revision 3，现状数字唯一来源）、对齐稿 §8（revision 23）；线上 03 领域模型与架构 §8（revision 3）、04 历史压缩总结 §3/§6（revision 4）；`prototype/web` 8 页；`contracts/`、`migrations/`、`src-tauri/desktop/src/` |
| 状态与边界 | **待独立 Reviewer 审核，未 `APPROVE` 前 `I1-T01`–`I1-T06` 不得开工实现**；本实例不写业务代码、不改契约/迁移/守卫/CI/规则/线上文档/看板、不提交 git，不替实现者或审核者下结论 |
| 标注纪律 | `[已实现]` 有运行时代码与路径行号可指认；`[仅设计]` 仅文档/契约/原型/空转表；`[待定]` 口径未决；静态核对不代表真机 PASS，所有未跑运行时行为标 `NOT_TESTED`；五态 `PASS / FAIL / BLOCKED / NOT_TESTED / UNSUPPORTED` |
| 真机基线 | `I0-T01` `gate.json:1-16` 仅证明 `fe57c26b` 二进制为当前 commit、真实 Tauri IPC、Mock 关闭、`Dev / Diagnostics` 路径；**不覆盖**导航替换、项目 CRUD、托盘退出、刷新恢复 → 本方案所有验收项运行时一律 `NOT_TESTED` |

---

## 1. 范围与目标 / 非目标

| 维度 | 内容 | 依据 |
|-|-|-|
| 目标 1 | 以 `prototype/web` 8 页**完全替代**现有 14 导航组；冻结总纲 P00–P18 ↔ 新原型 8 页 ↔ 现有 14 组 ↔ 七视图四方映射及逐组并入/退役结论 | 对齐稿 §2.2 `I1-R01`、§3.2 `I1-T01`、§6 第 5 项；总纲 §7 L424-444 |
| 目标 2 | 全局布局（左导航、顶工具栏、主工作区、右侧详情面板），支持折叠/尺寸调整与持久化，刷新恢复布局与工作上下文 | 对齐稿 §2.2 `I1-R02`、§3.2 `I1-T02`；原型 `App.jsx:79,602-665` |
| 目标 3 | 隐式单组织与组织总览（组织状态、项目概览、待办、最近活动均来自真实 Daemon），**不建多租户表** | 对齐稿 §2.2 `I1-R03`、§3.2 `I1-T03`；线上 00 §3 L52、§4 L75 |
| 目标 4 | 项目工作空间与 `project.*` 契约激活，绑定真实 Git 仓库（`repository.add`），项目可创建、进入、持久化 | 对齐稿 §2.2 `I1-R04`、§3.2 `I1-T04`；`contracts/commands.yaml:353-376` |
| 目标 5 | Work Item 统一工作空间与七视图容器及详情面板，切换不丢上下文 | 对齐稿 §2.2 `I1-R05`、§3.2 `I1-T05`；总纲 §5.3 L337-358 |
| 目标 6 | 全局搜索、通知中心入口与托盘/显式 Quit 策略（兑现 ADR-0016） | 对齐稿 §2.2 `I1-R06`、§3.2 `I1-T06`；线上 03 §8 L110 |
| 非目标 | 不实现 I2 组织架构/员工/CLI 六态业务，不实现 I3 Work Item/任务/Git Claim 完整后端，不实现 I4 工作流运行时与 Assignment，不实现 I5 Session、I6 Room、I7 质量闭环；**`org` 与 `knowledge` 在 I1 仅作导航与静态容器，不实现 I2 组织架构/员工业务与 I11 知识中心业务**（见 §3.2/§3.3）；不移植 `prototype/web` 的 React 18/antd 5 代码（生产基线 React 19 + antd 6，ADR-0019）；不建 Organization 多租户表；不修改已应用迁移与空转表；不移除 `/diagnostics` 与 `/diagnostics/design-system` 开发子路由 | `.rules/prototype.md:11-14`；线上 00 §4 L72-76；`src/src/features/navigation/navigation.ts:48,75-88`；`I0-T03` §6.2 |
| 页面码纪律 | `P00–P18` 与 `I<N>-T<NN>` 只出现在文档与提交，**不进业务界面文案**；当前生产界面无新页面码泄漏（历史 `P06/P07/P11/P12` 仅见注释与测试名，如 `src/src/features/workflows/workflow-library.test.tsx:578-583`） | 对齐稿 §5 第 5 项；总纲导入说明 L9 |

---

## 2. 现状差距与代码基线（HEAD `fe57c26b` 实测读数）

> 现状数字唯一来源为线上「00 现状盘点」§2（审计对象 `a35870d`，实测口径）；下表为 HEAD `fe57c26b` 的静态源码/契约核对读数，用于方案设计，不另立线上现状事实。所有运行时列 `NOT_TESTED`。

| # | 维度 | HEAD 实测读数 | 标注 | 证据路径与行号 | 相对目标差距 |
|-|-|-|-|-|-|
| B1 | 契约 | `contract_version=1.12.0`；156 方法 / 62 事件 / 262 `$defs` | `[已实现]` | `contracts/commands.yaml:1`；`contracts/events.yaml:1`；`contracts/ipc.schema.json:5`；`src-tauri/desktop/src/lib.rs:3306`；`tests/test_document_contracts.py:95,167-172` | 四版本载体一致且冻结；新增只读搜索/项目概览需 PCR |
| B2 | 命令注册 | `COMMANDS`/`ALIASES` 各 82 项；前端去重 `call()` 80 个 | `[已实现]` | `src-tauri/desktop/src/lib.rs:3932,4018`；`src/src/shared/api/ipc.ts:20-31` | `project.*` 4 条、`notification.*` 6 条在契约中但全链路无实现 |
| B3 | 数据库 | schema `1.8.0`；62 表 / 46 索引 / 76 触发器；迁移 `0001`–`0008`（0007 冻结、0008 一次性补齐） | `[已实现]` | `contracts/schema.sql:1605`；`migrations/`；`migrations/README.md:5` | `projects:87`、`project_repositories:98`、`notifications:720` 已具备，DP-01 零迁移 |
| B4 | 生产导航 | 14 一级导航项 + 4 视觉分组；`/diagnostics`、`/diagnostics/design-system` 2 子路由 | `[已实现]` | `src/src/features/navigation/navigation.ts:12,28-43,48,80,82-88`；`src/src/app/App.tsx:723-740` | 与 8 页 IA 冲突；`src/src/navigation.test.ts:15-42` TC-001 冻结 14 项 |
| B5 | 生产外壳 | `Layout.Sider(236)` + `Menu` + `Breadcrumb` + `Header` + `Content`；顶栏 `Input` 仅作**导航过滤**；无右侧详情面板、无折叠/宽度持久化、无全局搜索弹窗、无通知中心 | `[已实现]`（需重组） | `src/src/app/App.tsx:226,723-755,761-808,896-903`；`src/src/features/workbench/WorkbenchPage.tsx:16-39` | `I1-R02/R06` 缺口；`WorkbenchPage` 为兜底占位页 |
| B6 | 路由 | 自实现 hash 路由 `createRouteState/pushRoute/backRoute/forwardRoute/syncRouteFromHash`；仅路径，无组织/项目/工作项上下文、无布局状态 | `[已实现]` | `src/src/features/navigation/router.ts:9-55`；`src/src/features/navigation/useRoute.ts:21-48` | 需扩展路由上下文状态机与刷新恢复 |
| B7 | 启动扫描 | `StartupCliPage` + `startupScanReducer` 在 App 壳持有，单次扫描跨导航保留；空 hash `/` 与 `/startup-cli` 同为 P00 首屏 | `[已实现]` | `src/src/app/App.tsx:292,293-320,810-815`；`src/src/features/startup-cli/StartupCliPage.tsx:67-93`；`state-machine.ts:143-160`；`CHANGELOG.md:152` | 仅发现/可用/异常三类计数且隐藏 `assignable!=="yes"` 行；缺总纲 §5.1 L315-316 五类计数（发现/已识别/可连接/能力已验证/当前可执行）与「认证状态/最近检查时间」列，且未落实「未知客户端保留可见」与「禁 mock 标签映射真实状态」UI 口径（`I0-T03` §6.2，见 §3.2 P00、§4.4、§6.1） |
| B8 | 新原型 | `prototype/web` 8 页 + 12 弹窗；8 页导航分 3 组（WORKSPACE/ORGANIZATION/INFRASTRUCTURE）；`⌘K` 命令面板与通知铃铛为**纯前端 mock** | `[仅设计]`（交互基准） | `prototype/web/src/App.jsx:31-55,72-88,468-481,602-665`；`prototype/web/src/data/index.js:132-137,195-215`；`prototype/web/src/components/CommandPalette.jsx:12-15` | 交互与 IA 基准，代码不移植；`CLI_ROWS` 的「已验证/待验证」为 mock，不得映射为真实状态；新原型 104 条断言**复跑动作 `BLOCKED`、运行时 `NOT_TESTED`（无 104 条断言脚本）**（`I0-T05` §1 ③） |
| B9 | `project.*` | 契约 4 方法（`project.create/get/list/update`）+ `project.created` 事件 + `Project*` `$defs` 已存在；`lib.rs`/`daemon.rs`/`ipc.ts`/ACL 零命中 | `[仅设计]` | `contracts/commands.yaml:353-371`；`contracts/events.yaml:124-126`；`contracts/ipc.schema.json:665-708,2406-2455,2955-2966`；`src-tauri/desktop/src/lib.rs:3932-4013`；`src/src/shared/api/ipc.ts:20-31` | `I1-T04` 需从契约落地全链路 |
| B10 | `notification.*` | 契约 6 方法 + 3 事件 + `notifications`/`notification_preferences` 空转表；全链路无实现 | `[仅设计]` | `contracts/commands.yaml:318-346`；`contracts/events.yaml:106-114`；`contracts/schema.sql:720-751` | `I1-T06` 通知中心入口需激活读取链路 |
| B11 | 全局搜索 | 契约无 `search.*` 方法；生产顶栏搜索仅过滤侧栏标签 | `[仅设计]` | `contracts/commands.yaml:1-815`；`src/src/app/App.tsx:226,720-730,795-801` | 需专用只读命令或真实 Daemon 只读聚合（见 §4.6 / PCR-01） |
| B12 | 托盘与退出 | `tray` 在 `desktop/src` 零命中；`tauri.conf.json:12` `windows: []`、无 tray 配置；`Cargo.toml:25` `tauri` features 为空；`system.shutdown` 已实现（支持 `graceful`/`force_after_confirmation` + `idempotency_key`） | `[已实现]`（shutdown）/ `[仅设计]`（托盘） | `src-tauri/desktop/src/lib.rs:304-320,3066-3175`；`src-tauri/desktop/src/daemon.rs:1344-1430`；`src-tauri/desktop/tauri.conf.json:1-37`；`src-tauri/desktop/Cargo.toml:25`；线上 03 §8 L110、04 §3 L57 | ADR-0016 未兑现 → `I1-T06` |
| B13 | 隐式单组织 | 无 `organizations` 表；`projects` 无 `organization_id` 外键；原型侧栏「Maestro Studio / 本地组织」为静态展示 | `[仅设计]` | `contracts/schema.sql:87-113`；`prototype/web/src/App.jsx:516-523`；线上 00 §3 L52、§4 L75 | 按隐式单组织实现，不建表 |
| B14 | 活守卫 | 16 项全 PASS（`00` §2/§5 历史读数）；`tests/test_document_contracts.py:95,167-172` 冻结 1.12.0/156/62/262；`src/src/navigation.test.ts:32-42` 冻结 14 项 | `[已实现]` | `tests/test_document_contracts.py:95,167-172`；`src/src/navigation.test.ts:15-42`；`.github/workflows/ci.yml:132,152-156` | 契约增量与 8 页替换均需同步守卫（PCR-01/02） |

---

## 3. 最终四方页面映射与逐组并入/退役结论（`I1-T01` 冻结表）

### 3.1 新原型 8 页基线（唯一一级导航集合）

| 键 | 原型标签 | 子标签 / 容器 | 证据 |
|-|-|-|-|
| `overview` | 组织总览 | 项目执行概况、组织实时动态、需要你关注、AI 员工工作状态 | `prototype/web/src/App.jsx:35`；`pages/Overview.jsx:19-200` |
| `work` | 工作与项目 | 6 tab：`overview` 概览 / `board` 任务看板 / `workflow` 工作流 / `room` 协作室 / `chat` Agent 会话 / `artifacts` 交付成果 | `pages/Work.jsx:15-22,54-59` |
| `collab` | Agent 协作 | 3 tab：`sessions` 我的会话 / `rooms` 团队协作室 / `inbox` 待我处理 | `pages/Collab.jsx:17-28,60-64` |
| `org` | AI 组织 | 3 tab：`structure` 组织架构 / `employees` 员工目录 / `roles` 角色库 | `pages/Org.jsx:25-37` |
| `workflow` | 工作流中心 | 3 tab：`templates` 流程模板 / `designer` 设计器 / `runs` 运行实例 | `pages/WorkflowCenter.jsx:27-35` |
| `knowledge` | 知识中心 | 知识空间、最近更新（I11 范围，本阶段不激活真实后端） | `pages/Knowledge.jsx:14-68`；对齐稿 §0 第 9 项 |
| `runtime` | 执行环境 | 执行设备、Agent CLI 注册表、Daemon 状态 | `pages/Runtime.jsx:14-105` |
| `quality` | 质量与治理 | 质量门禁、待处理审批、审计事件、治理设置 | `pages/Quality.jsx:13-65` |

侧栏分组沿用原型 3 组：`WORKSPACE`（overview/work/collab）、`ORGANIZATION`（org/workflow/knowledge）、`INFRASTRUCTURE`（runtime/quality），`prototype/web/src/App.jsx:31-55`；生产侧栏分组数 4→3 属 8 页替换的既定呈现调整。

### 3.2 P00–P18 ↔ 新原型 8 页 ↔ 现有 14 导航组 ↔ 七视图（19 行冻结映射）

> 七视图缩写：`V1 Overview`、`V2 Board`、`V3 Flow`、`V4 Collaboration`、`V5 Agents`、`V6 Deliverables`、`V7 History`（总纲 §5.3 L348-356）。

| P 码（总纲 §7） | 总纲页面 | 新原型 8 页（一级） | 目标子容器 / 视图 | 现有 14 导航组对应 | 七视图 | 结论（`I1-T01`） |
|-|-|-|-|-|-|-|
| P00 | 本机资源扫描 | `runtime` 执行环境 | 启动首屏资源面板（§5.1 L312-320，非阻塞）+ CLI 注册表；**首屏落点统一 `#/runtime`**，五类计数（发现/已识别/可连接/能力已验证/当前可执行）+「客户端名称、执行路径、版本、协议/Adapter、能力、认证状态、健康状态、最近检查时间」列；未知客户端保留可见（「未知/待适配」），禁止把原型 `CLI_ROWS` 的「已验证/待验证」等 mock 标签映射为真实状态，缺字段显示真实缺省/`NOT_TESTED` | ① `/startup-cli` 启动与资源 | 组织级（非七视图） | **并入** runtime；`/startup-cli` 退役为重定向别名（§3.3 第 1 行、§6.1 步骤 2）；六态判定与 `cli.healthCheck` 属 `DP-02`/`I2-R05` |
| P01 | 总览 | `overview` 组织总览 | 项目执行概况、关注项、动态 | 无直接项（原 `/work-items` 承担部分入口） | 组织级 | **并入** overview |
| P02 | Work Center | `work` 工作与项目 | `overview` + `board` 任务看板 | ② `/work-items` 需求工作台；⑩ `/iterations` 研发计划 | V1 / V2 | **并入** work；旧两组退役 |
| P03 | Work Item 创建向导 | `work` 工作与项目 | 顶栏「新建工作」→ `newWork` 弹窗（`prototype/web/src/App.jsx:639-642`） | ② `/work-items` 需求工作台（创建路径） | V1（入口） | **并入** work + 顶栏全局新建；不设一级页 |
| P04 | Work Item Workspace | `work` 工作与项目 | 七视图主容器 + 右侧详情面板 | ② `/work-items` 需求工作台 | V1–V7 全部 | **并入** work（核心容器）；`/work-items` 退役重定向 |
| P05 | Project Workspace | `work` 工作与项目 | 项目上下文切换 + `overview` 项目卡片 + `board` 项目工作项 | ⑨ `/projects` 项目与仓库；⑪ `/workspaces-integrations` 工作区与集成 | V1 / V2 | **并入** work（项目上下文）；`/projects`、`/workspaces-integrations` 退役重定向，Git 仓库绑定走 `repository.add` / `workspace.*` 后端 |
| P06 | Team Library | `org` AI 组织 | `structure` 组织架构（团队卡） | ④ `/teams` 团队库 | 组织级 | **并入** org(structure)；`/teams` 退役 |
| P07 | Team Editor | `org` AI 组织 | `structure` 团队卡编辑弹窗 | ④ `/teams` 团队库 | 组织级 | **并入** org(structure)；`/teams` 退役 |
| P08 | Employee Directory | `org` AI 组织 | `employees` 员工目录 | ⑥ `/employees` 员工档案 | 组织级 | **并入** org(employees)；`/employees` 退役 |
| P09 | Role Library | `org` AI 组织 | `roles` 角色库 | ⑦ `/roles` 岗位库 | 组织级 | **并入** org(roles)；`/roles` 退役 |
| P10 | Workflow Library | `workflow` 工作流中心 | `templates` 流程模板 | ⑤ `/workflows` 工作流库 | 组织级资产 | **并入** workflow(templates)；`/workflows` 退役 |
| P11 | Workflow Canvas | `workflow` 工作流中心 + `work` 工作与项目 | `workflow/designer`（组织级设计）+ `work/workflow`（工作项级执行）复用同一画布组件 | ⑤ `/workflows` 工作流库（画布面板） | V3 Flow | **并入** workflow(designer) + work(workflow)；`/workflows` 退役 |
| P12 | Assignment Panel | `work` 工作与项目 | `work/chat` 或 `work/workflow` 内执行分配弹窗（原型 `assignEmployee` act，见 `App.jsx:405-409`） | ② `/work-items`；③ `/execution-center` | V5 / V3 | **并入** work 弹窗；I4-T04/T06 后端能力保留，不设一级页 |
| P13 | Execution Center | `workflow` 工作流中心 + `quality` 质量与治理 | `workflow/runs` 运行实例 + `quality` 质量门禁/审批 | ③ `/execution-center` 执行中心；⑬ `/run-queue` 运行队列 | V3 / V7（组织级） | **并入** workflow(runs) + quality；③⑬ 退役 |
| P14 | Employee Session Workspace | `collab` Agent 协作 + `work` 工作与项目 | `collab/sessions` 我的会话（组织级）+ `work/chat` Agent 会话（工作项级） | ③ `/execution-center`；② `/work-items` | V5 Agents | **并入** collab(sessions) + work(chat)；③ 退役 |
| P15 | Collaboration Room | `collab` Agent 协作 + `work` 工作与项目 | `collab/rooms` 团队协作室 + `work/room` 协作室 | ② `/work-items`（协作入口） | V4 Collaboration | **并入** collab(rooms) + work(room)；不设一级页 |
| P16 | Artifacts & Quality | `quality` 质量与治理 + `work` 工作与项目 | `quality` 质量门禁/审批 + `work/artifacts` 交付成果 | ⑧ `/artifacts-events` 产物与事件；⑫ `/defects-rework` 缺陷与返工 | V6 / V7 | **并入** work(artifacts) + quality；⑧⑫ 退役 |
| P17 | History & Audit | `quality` 质量与治理 + `work` 工作与项目 | `quality` 审计事件 + `work/history`（原型 6 tab 的最小补齐，见 §3.4） | ⑧ `/artifacts-events`（事件流）；⑬ `/run-queue` | V7 History | **并入** quality + work(history)；⑧⑬ 退役 |
| P18 | Runtime Settings | `runtime` 执行环境 + `quality` 质量与治理 | `runtime` CLI/设备/Daemon + `quality` 治理设置 | ⑭ `/settings` 系统设置；① `/startup-cli` | 组织级 | **并入** runtime + quality；⑭ 退役（`/diagnostics` 保留为开发子路由） |

**容器边界（对齐 §1 非目标）**：`org` 页在 I1 **仅作容器**，只承载 P06–P09 与旧 ④⑥⑦ 的落点映射和路由重定向，不实现 I2 组织架构/员工/角色业务；`knowledge` 页在 I1 同样**仅作容器**，不实现 I11 知识中心业务。

### 3.3 现有 14 导航组逐组并入 / 退役结论

| # | 现有路径与标签（`navigation.ts:29-42`） | 并入目标（8 页） | 结论 | 旧路由处置 |
|-|-|-|-|-|
| 1 | `/startup-cli` 启动与资源 | `runtime` 执行环境 | **退役为一级项** | `#/runtime` 重定向；**P00 首屏落点统一为 `#/runtime`**（依据总纲 §5.1 L312-318「优先展示本机 Agent CLI 扫描页或资源状态面板」与 §3.2 P00→runtime 映射，修正 §6.1 步骤 2 原 `#/overview` 表述）；启动首屏扫描保留于 runtime 首屏，按总纲 §5.1 L315-316 五类计数与「认证状态/最近检查时间」列展示真实 Daemon 数据，未知客户端保留可见（「未知/待适配」），禁 mock 标签映射真实状态，扫描完成/跳过后才进入 `#/overview` 工作台（`I0-T03` §6.2） |
| 2 | `/work-items` 需求工作台 | `work` 工作与项目 | **退役为一级项** | `#/work` 重定向并恢复上次 workItem 上下文 |
| 3 | `/execution-center` 执行中心 | `workflow/runs`、`quality`、`collab/sessions`、`work/chat` | **退役为一级项** | `#/workflow?tab=runs` 重定向 |
| 4 | `/teams` 团队库 | `org` 组织架构 | **退役为一级项** | `#/org?tab=structure` 重定向 |
| 5 | `/workflows` 工作流库 | `workflow` 模板/设计器 + `work/workflow` | **退役为一级项** | `#/workflow?tab=templates` 重定向 |
| 6 | `/employees` 员工档案 | `org` 员工目录 | **退役为一级项** | `#/org?tab=employees` 重定向 |
| 7 | `/roles` 岗位库 | `org` 角色库 | **退役为一级项** | `#/org?tab=roles` 重定向 |
| 8 | `/artifacts-events` 产物与事件 | `work/artifacts` + `quality` 审计事件 | **退役为一级项** | `#/work?tab=artifacts` 重定向 |
| 9 | `/projects` 项目与仓库 | `work` 项目上下文 + `runtime` 仓库诊断 | **退役为一级项** | `#/work` 重定向并恢复上次 project 上下文 |
| 10 | `/iterations` 研发计划 | `work` 概览/任务看板 | **退役为一级项** | `#/work?tab=board` 重定向 |
| 11 | `/workspaces-integrations` 工作区与集成 | `work` 项目上下文（Git Worktree 入口）+ `runtime` | **退役为一级项** | `#/work` 重定向；后端 `repository.*`/`workspace.*` 不删 |
| 12 | `/defects-rework` 缺陷与返工 | `work/artifacts` + `quality` | **退役为一级项** | `#/quality` 重定向；后端 `defect.*`/`rework.*` 不删 |
| 13 | `/run-queue` 运行队列 | `workflow/runs` + `quality` | **退役为一级项** | `#/workflow?tab=runs` 重定向 |
| 14 | `/settings` 系统设置 | `runtime` + `quality` 治理设置 | **退役为一级项** | `#/runtime` 重定向；`/diagnostics` 保留供验证 |

**冻结结论**：14 组全部并入 8 页，无一组独立保留；不新增第 15 一级项（`/diagnostics` 与 `/diagnostics/design-system` 沿用 `navigation.ts:48,75-88` 的子路由定位，不计入一级导航）。重定向为兼容书签/后退历史的一次性映射，不渲染旧标签为导航项。`org` 页仅作容器：第 4/6/7 行并入 `org` 只确定落点与重定向，I1 不实现 I2 组织架构/员工/角色业务；`knowledge` 页仅作容器，I1 不实现 I11 知识中心业务（对齐 §1 非目标）。

### 3.4 七视图 ↔ 原型 tab ↔ 路由上下文映射（含 History 缺口）

| 七视图（总纲 §5.3） | 原型 `work` tab | 生产承载 | 上下文依赖 | 备注 |
|-|-|-|-|-|
| V1 Overview | `overview` 概览（`Work.jsx:16`） | `work/overview` | `project_id`, `work_item_id` | 顶部固定标题/类型/状态/所属项目/Team&Workflow 版本/Run 进度（总纲 L339-346） |
| V2 Board | `board` 任务看板（`Work.jsx:17`） | `work/board` | `project_id`, `work_item_id` | 任务拆分与状态机约束 |
| V3 Flow | `workflow` 工作流（`Work.jsx:18`） | `work/workflow` + `workflow/designer` | `work_item_id`, `node_id` | 同一画布组件两处复用 |
| V4 Collaboration | `room` 协作室（`Work.jsx:19`） | `work/room` + `collab/rooms` | `work_item_id`, `room_id` | Room 与 Session 分离（总纲 §27 第 9 项） |
| V5 Agents | `chat` Agent 会话（`Work.jsx:20`） | `work/chat` + `collab/sessions` | `work_item_id`, `session_id` | 不绑定 CLI（ADR-0001/0005） |
| V6 Deliverables | `artifacts` 交付成果（`Work.jsx:21`） | `work/artifacts` + `quality` | `work_item_id`, `artifact_id` | 产物/缺陷/返工 |
| V7 History | **原型无独立 tab** | `work/history`（第 7 tab 或右侧详情抽屉）+ `quality` 审计事件 | `work_item_id` / 组织级 | 总纲 L356 要求；原型 6 tab 缺 1 项 → 列为 **PCR-03** 请裁决 |

### 3.5 路由与页面码约定

- 一级路由稳定 ID 与原型键一致：`#/overview`、`#/work`、`#/collab`、`#/org`、`#/workflow`、`#/knowledge`、`#/runtime`、`#/quality`；上下文与视图以查询参数表达，如 `#/work?projectId=<id>&workItemId=<id>&tab=board&nodeId=<id>`（沿用 `router.ts:19-27` hash 单一事实源，避免新路径与旧 14 路由混淆）。
- 一级导航文案**逐字沿用原型 8 页标签**（`prototype/web/src/data/index.js:206-215`），不得出现 `P00–P18`、`I1-T0x`、`DP-01`。
- 生产 `@maestro/ui` antd v6 + React 19 为组件基线，不引入原型 antd 5 代码或依赖（`.rules/prototype.md:13`）。

---

## 4. 架构与数据 / 契约增量

### 4.1 分层与权威边界

| 层 | 职责 | 现状证据 | 增量 |
|-|-|-|-|
| Tauri Desktop UI 壳 | 窗口/托盘/退出钩子、WebView、`COMMANDS`/`ALIASES`、ACL | `src-tauri/desktop/src/lib.rs:3066-3175,3932,4018`；`tauri.conf.json:11-18` | 新增托盘与 `ExitRequested` 钩子；新增只读命令注册与 ACL 条目 |
| 独立 Daemon（权威状态源） | 所有领域命令分发、SQLite 写、事件/Outbox 同事务 | `src-tauri/desktop/src/daemon.rs:1344-1430`；`.rules/engineering.md:17` | 激活 `project.*` / `notification.*` 读/写分发；新增只读 `search.global` / `project.overview` 分发（若 PCR-01 通过） |
| SQLite + schema 快照 | `projects`、`project_repositories`、`work_items`、`notifications`、`cli_installations` 等 62 表 | `contracts/schema.sql:21-113,249-280,720-753,1605` | **零迁移、零表新增、零列新增** |
| 前端（React 19 + antd 6） | 8 页外壳、路由上下文状态机、布局持久化、全局搜索/通知入口 | `src/src/app/App.tsx:761-908`；`router.ts:9-55` | 以 8 页替换 14 组，新增右侧详情面板与布局持久化；所有数据来自真实 `call()` |

### 4.2 契约冻结与三处同步纪律

- 现行契约四版本载体：`contracts/commands.yaml:1`（1.12.0）、`contracts/events.yaml:1`（1.12.0）、`contracts/ipc.schema.json:5`（title 1.12.0）、`src-tauri/desktop/src/lib.rs:3306`（`assert_eq!(identity.contract_version, "1.12.0")`）；守卫 `tests/test_document_contracts.py:95,167-172` 同时冻结 156/62/262 与 mutating 请求必含 `idempotency_key`。
- 三处同步：任何方法/事件增量必须同步 `commands.yaml` + `ipc.schema.json`（`$defs` 与幂等键）+ `events.yaml`（涉事件时），并同步 `lib.rs` 注册/版本断言、`daemon.rs` 分发、`permissions/system-ipc.toml` 与 `build.rs` 锚定、`src/src/shared/api/ipc.ts` 白名单；additive-only，禁止删字段/改类型/改已应用迁移。
- **当前冻结边界**：`.rules/engineering.md:9` 要求不改冻结契约计数与版本载体；发现不一致须暂停受影响实现并提出 PCR。故 §4.3 给出**首选 PCR-01 增量方案**与**零增量回退方案（PCR-01 未批时）**，由项目负责人裁决，Designer 不自行改基线。

### 4.3 `project.*` 契约增量（含三处同步与幂等键）

| 项 | 基线状态（HEAD `fe57c26b`） | 设计增量（additive-only，**需 PCR-01**） | 同步载体与幂等 |
|-|-|-|-|
| `project.create` | `[仅设计]` 契约 `commands.yaml:353-357`，`ProjectCreate` 必填 `name, workspace_root, idempotency_key`（`ipc.schema.json:665-690`）；全链路无实现 | **激活实现**（无 schema 变更）：校验 `workspace_root` 为授权根目录、写 `projects`、同事务追加 `project.created` 事件与 outbox | `lib.rs` `#[command]` + `COMMANDS/ALIASES`、`daemon.rs` 分发、ACL、`ipc.ts`；`mutating: true`、`idempotency_required: true` |
| `project.get` / `project.list` | `[仅设计]` `commands.yaml:358-367`，`Project`/`ProjectList`（`ipc.schema.json:2406-2455`）；`ListRequest` 仅 cursor/limit | **激活实现**；`ProjectList` 可 additive 追加可选 `total`（不改 required） | 只读，`mutating: false`、`idempotency_required: false` |
| `project.update` | `[仅设计]` `commands.yaml:368-371`，`ProjectUpdate` 必填 `project_id, expected_version, idempotency_key`（`ipc.schema.json:691-708`） | **激活实现**（状态 `active/archived/deleted`、乐观锁 `expected_version`）；同事务追加新增 `project.updated` 事件 | `events.yaml` 新增第 63 条 `project.updated` + `ipc.schema.json` 新增 `EventPayload_project_updated`；幂等键必填 |
| `repository.add` | `[已实现]` `commands.yaml:373`、`src-tauri/desktop/src/lib.rs:3974`（`COMMANDS` 注册项）、`1912`（`#[command(rename = "repository.add")]` 命令定义）、`4060`（`ALIASES` 中 `allow-repository-add`；原误引 `lib.rs:4009` 实为 `cli.register`）；表 `project_repositories:98-113` | **复用**，不新增契约；项目创建后绑定真实 Git 仓库（`canonical_root` + `remote_url`），失败保留项目并显示诊断 | 已幂等，无需改契约 |
| `project.overview`（新增只读） | 无 | 新增 `method: project.overview`（`mutating: false`），`ProjectOverviewRequest{project_id}` → `ProjectOverviewResult{project, repositories, work_item_counts, recent_activity}`；聚合现有表，供 `I1-T03/I1-T04` 组织/项目概览，**不返回 mock** | `commands.yaml` + `ipc.schema.json` + `lib.rs` + `daemon.rs` + ACL + `ipc.ts` 同步；无事件 |
| `search.global`（新增只读） | 无 | 新增 `method: search.global`（`mutating: false`），`SearchGlobalRequest{query, types?, limit}` → `SearchGlobalResult{projects, work_items, employees}`，仅检索真实 `projects`/`work_items`/`employee_profiles`；`limit` 有界 | 同上三处同步；无事件；无幂等键（只读） |
| `notification.*` | `[仅设计]` 6 方法 `commands.yaml:318-346`、3 事件 `events.yaml:106-114`、表 `schema.sql:720-751` | `I1-T06` 激活 `notification.list` / `notification.unreadCount` / `notification.markRead` / `notification.dismiss` 读取与已读链路，供顶栏通知中心入口；其余 `updatePreferences` 按需 | 全部 mutating 命令已有 `idempotency_required: true`；不发 OS 通知（OS 交付状态保持 `not_requested`） |

**PCR-01 增量计数与版本四载体**：+2 只读命令（156→158）、+1 事件（62→63）、+5 `$defs`（`ProjectOverviewRequest`、`ProjectOverviewResult`、`SearchGlobalRequest`、`SearchGlobalResult`、`EventPayload_project_updated`，262→267），版本 `1.12.0 → 1.13.0` 四载体同步；`COMMANDS/ALIASES` 82→84；`tests/test_document_contracts.py:95,167-172` 与 ACL 锚定同步更新；不新增任何 mutating 命令，所有既有 mutating 命令幂等键不变。

**零增量回退（若 PCR-01 被否）**：不新增命令/事件/`$defs`，版本保持 1.12.0；`project.*` 与 `notification.*` 按既有契约激活全链路；全局搜索由前端并行调用既有 `project.list`、`workItem.list`、`employee.list` 做真实 Daemon 只读聚合（有界分页、无 mock）；项目概览由 `system.getStatus` + `project.get` + `repository.list` + `workItem.list` 组合；`project.updated` 不新增，靠刷新/事件 replay 感知。此回退路径下 §4.3 的「新增只读」两行不执行。

### 4.4 布局与上下文刷新持久化

| 状态 | 存储位置 | 键 / 格式 | 恢复与校验 |
|-|-|-|-|
| 一级路由与业务上下文 | WebView hash（单一事实源，`router.ts:5-6`） | `#/work?projectId=<id>&workItemId=<id>&tab=<tab>` | `hashchange` 同步 `RouteState`；刷新后解析 ID |
| 布局状态 | WebView `localStorage`（**零新表、零迁移**） | `maestro.ui.layout.v1`：`{siderCollapsed, siderWidth, inspectorOpen, inspectorWidth, lastProjectId, lastWorkItemId}` | 刷新时先恢复布局，再用真实 Daemon 数据校验 `lastProjectId`/`lastWorkItemId`，失效则降级到最近有效层级并提示；不写入 SQLite，不建组织/用户偏好表 |
| 业务上下文快照 | Daemon（权威） | `project.get/list`、`workItem.list`、`employee.list`、`notification.unreadCount`、`system.getStatus` | 每次页面挂载/刷新从 Daemon 重取；Daemon 不可用时展示离线态，禁止回退到原型 mock 数据 |
| 启动扫描状态 | App 壳 reducer（沿用 `App.tsx:293-320`） | `startupScan`（单次启动扫描）；P00 首屏落点 `#/runtime` | 跨 8 页保留，切回 `runtime` 立即可见；不阻塞主界面（总纲 §5.1 L318-320）。UI 口径（`I0-T03` §6.2）：以真实 `cli.scan`/`cli.list`/`system.getStatus` 渲染五类计数（发现/已识别/可连接/能力已验证/当前可执行）与「认证状态/最近检查时间」列；`unclassified`/`unsupported` 等未知客户端保留可见并标「未知/待适配」，不靠白名单隐藏；字段缺失或未经探测显示真实缺省/`NOT_TESTED`，**禁止把原型 `CLI_ROWS`「已验证/待验证」等 mock 标签映射为真实状态**；六态判定与 `cli.healthCheck` 属 `DP-02`/`I2-R05` |

### 4.5 隐式单组织（不建多租户表）

- 依据线上 00 §3 L52、§4 L75 与对齐稿 §2.2 `I1-R03`：组织为**隐式单例**，无 `organization_id`、无组织切换/创建接口、无 `organizations` / `org_memberships` 多租户表。
- 原型侧栏 `org-switch`「Maestro Studio / 本地组织 · 管理员」（`prototype/web/src/App.jsx:516-523`）在生产中改为**只读本地组织标识**（非可点切换器），避免暗示多组织能力；数据范围恒为本机 Daemon 数据库。
- 组织总览的「组织状态/项目概览/待办/最近活动」全部来自 `system.getStatus`、`project.list`/`project.overview`、`workItem.list`、`notification.unreadCount`/`notification.list`；原型 `Overview.jsx`、`data/index.js` 统计数字仅作布局参照，不进生产代码。

### 4.6 全局搜索与通知中心入口

| 入口 | 原型参照 | 生产交互 | 数据来源 | 状态 |
|-|-|-|-|-|
| 全局搜索 | `App.jsx:621-625` 搜索触发 + `⌘K/Ctrl+K`（`App.jsx:468-481`）+ `CommandPalette.jsx` | 顶栏触发/快捷键打开命令面板，替换当前 `App.tsx:795-801` 的侧栏过滤 `Input`；输入有界防抖，回车跳转首个命中并携带上下文 | PCR-01 通过：`search.global`；否则并行 `project.list`/`workItem.list`/`employee.list` 真实聚合 | `[仅设计]`；运行时 `NOT_TESTED` |
| 通知中心入口 | `App.jsx:626-634` 通知铃铛 + 红点（原型 toast 为 mock） | 顶栏铃铛 + 未读计数徽标，打开通知抽屉；点击通知按 `notifications.action_route` 跳转对应 8 页上下文，支持标已读/忽略 | `notification.unreadCount`、`notification.list`、`notification.markRead`、`notification.dismiss`（`commands.yaml:318-346`）；表 `schema.sql:720-741` | `[仅设计]`（入口）；运行时 `NOT_TESTED` |

---

## 5. 迁移与空转表纪律

| 纪律 | 本方案处置 | 依据 |
|-|-|-|
| 已应用迁移不可改 | `0001`–`0008` 零改动；`0007` 冻结、`0008` 一次性补齐结论保持 | `migrations/README.md:5`；`.rules/engineering.md:9` |
| 新开迁移 | **DP-01 不开新迁移**（`schema.sql` 零变更，`schema_version=1.8.0` 不变，见 `contracts/schema.sql:1605`） | §4.1/§4.3 全部复用既有表 |
| 空转表不删 | 不删 `notifications`、`notification_preferences`、`task_assignments`、`employee_leases`、`employee_sessions`、`host_session_bindings`、`session_turns`、`peer_sessions`、`approvals`、`knowledge_entries`、`context_packs`、`node_executor_mappings`；本包仅激活 `notifications`/`notification_preferences` 的读取与状态链路 | 对齐稿 §1.2 L49；线上 00 §4 L73 |
| 不建多租户表 | 不建 `organizations` 等租户表；不向 `projects` 加 `organization_id` | 线上 00 §3 L52、§4 L75 |
| 备份与校验 | 若后续因 PCR 引入迁移，按 `migrations/README.md:5-7` 先 SQLite Backup API 备份、检查 `schema_version` 与 `PRAGMA foreign_key_check`、附 upgrade test；DP-01 不涉及 | `migrations/README.md:5-7` |

---

## 6. 关键流程时序与路由上下文状态机

### 6.1 启动扫描 → 工作台（非阻塞）

| 步 | 发起方 | 动作 | 真实数据源 | 失败/边界 |
|-|-|-|-|-|
| 1 | Desktop `run()` | 拉起 Daemon（`lib.rs:3144-3152`），创建主窗口（`lib.rs:3168-3172`） | 同二进制 `--daemon` | Daemon 未连接显示离线态 |
| 2 | 前端壳 | 触发单次 `cli.scan`（沿用 `App.tsx:293-320`），**P00 首屏落点统一为 `#/runtime`**（或上次有效 hash；依据总纲 §5.1 L312-318 与 §3.2 P00→runtime，扫描完成/跳过后进入 `#/overview` 工作台）；按总纲 §5.1 L315-316 展示五类计数（发现/已识别/可连接/能力已验证/当前可执行）与「认证状态/最近检查时间」列，未知客户端保留可见（「未知/待适配」），禁把原型 mock 标签映射为真实状态（`I0-T03` §6.2） | `cli.scan` / `cli.list` / `system.getStatus` | 扫描失败**不得阻塞**工作台（总纲 §5.1 L318）；缺字段显示真实缺省/`NOT_TESTED`，不渲染 mock |
| 3 | 前端壳 | 读 `localStorage` 布局与 `lastProjectId`/`lastWorkItemId`，并行调用 `project.list`/`workItem.list` 校验 | Daemon 真实数据 | 失效 ID 清空并降级，不渲染 mock |
| 4 | `overview` 页 | 展示组织状态、项目概览、待办与最近活动 | §4.4 列表命令 | 空库展示真实空态 |

### 6.2 组织 → 项目 → 工作项 → 七视图时序

| 步 | 用户动作 | 前端状态变更 | 契约调用 | 不变量 |
|-|-|-|-|-|
| 1 | 进入 `work` 页 | `page=work`，恢复 `tab` 与上下文 | `project.list`（校验 `project_id`） | `project_id` 必须存在于 Daemon |
| 2 | 选择/创建项目 | `context.project_id=id`，清空 `work_item_id`；写 hash + `localStorage` | `project.create`（幂等键）或 `project.get`；随后 `repository.add` 绑真实 Git 仓库 | 项目持久化后方可进入项目空间；`work_item_id` 不得跨项目残留 |
| 3 | 选择/创建 Work Item | `context.work_item_id=id`，清空 `node_id`/`session_id` | `workItem.list`/`get`（I3 后端能力） | `work_item.project_id === context.project_id` |
| 4 | 切换七视图 tab | 仅变更 `tab`（与 `selectedNode`/`inspectorOpen` 持久化） | 按需读取该视图真实列表 | **同一业务对象只维护一份事实数据**，切换视图不复制状态（总纲 §4.1 L287） |
| 5 | 右侧详情面板 | `inspectorOpen` / `inspectorWidth` 写入 `localStorage` | 对象详情命令 | 折叠与尺寸调整刷新后恢复 |

### 6.3 全局搜索 / 通知中心时序

- 搜索：`⌘K/Ctrl+K` 或顶栏点击 → 命令面板输入 → `search.global`（或回退聚合）→ 命中真实项目/工作项/员工 → 选中项生成目标 hash（携带 `projectId`/`workItemId`）→ `route.navigate()` → 目标页挂载时再次向 Daemon 校验上下文。
- 通知：顶栏铃铛 → `notification.unreadCount` 更新徽标 → 打开抽屉调用 `notification.list` → 点击条目按 `notifications.action_route`（`schema.sql:730`）跳转并调用 `notification.markRead`（幂等键）；忽略调用 `notification.dismiss`（幂等键）。

### 6.4 ADR-0016 托盘与显式 Quit 时序

| 事件 | 行为 | 证据/实现位置 |
|-|-|-|
| 关闭主窗口（点 ✕ / 系统关闭） | **隐藏到托盘，不退出进程**；Daemon 保持运行；点击托盘图标恢复/显示主窗口 | 待实现：Tauri v2 `tray-icon` feature + `RunEvent::ExitRequested { api, .. }`（`api.prevent_exit()`）+ `WebviewWindow::hide()`；当前 `lib.rs:3066-3175` 无相关钩子，`tauri.conf.json:12` 无配置 |
| 托盘菜单「退出 Maestro」或 `⌘Q` | 显式 Quit：先调用 `system.shutdown`（`mode="graceful"`，同一退出回合复用同一 `idempotency_key`），等待 `STOPPED` 响应；随后退出 Desktop 进程 | `lib.rs:304-320`、`daemon.rs:1344-1430`（`[已实现]` shutdown 后端）；`system.shutdown` 同事务写 `RUNNING→STOPPED` 事件与 outbox，保留 OS advisory lock 至 `process::exit(0)` |
| 异常/超时 | 显式 Quit 若 Daemon 无响应，提供二次确认后 `force_after_confirmation`（`daemon.rs:1356-1359` 已支持该 mode），不得静默强杀 | `daemon.rs:1356-1359` |
| macOS 特殊性 | `⌘Q` 默认触发应用级退出；需在 `ExitRequested` 中区分「关窗」与「显式 Quit」，避免托盘隐藏被 `⌘Q` 绕过；禁用 `tauri.conf.json` 默认退出行为以受控停止 | 待实现，真机验证（macOS） |

### 6.5 路由上下文状态机（刷新恢复）

| 状态 | 合法上下文 | 进入事件 | 退出/降级事件 | 持久化 |
|-|-|-|-|-|
| `S-ORG`（隐式单组织，无 `organization_id`） | `{}` | 启动首屏 `#/runtime`（P00）扫描完成/跳过后 / 重置上下文 | `SELECT_PROJECT` → `S-PROJECT` | hash `#/overview`（工作台默认落点） |
| `S-PROJECT` | `{project_id}` | 选中/创建项目并校验通过 | `SELECT_WORK_ITEM` → `S-WORK_ITEM`；`CLEAR_CONTEXT` → `S-ORG`；项目不存在 → `S-ORG` + 提示 | hash `?projectId=` + `localStorage.lastProjectId` |
| `S-WORK_ITEM` | `{project_id, work_item_id}` | 选中/创建 Work Item 且 `work_item.project_id === project_id` | `SWITCH_PROJECT` → `S-PROJECT`（清 `work_item_id`）；工作项不存在/跨项目 → `S-PROJECT` + 提示 | hash `?projectId=&workItemId=` + `localStorage.lastWorkItemId` |
| `S-VIEW`（七视图 + 节点/会话下钻） | `S-WORK_ITEM` ∪ `{tab, node_id?, session_id?}` | 切换 tab / 选中节点或会话 | 离开 `work` 页保留上下文，回退/刷新重新校验 | hash `?tab=&nodeId=` + `localStorage` 布局 |
| `S-OFFLINE` | 保留最近有效上下文只展示 | Daemon 不可达 | 重连成功 → 回到上述最近有效状态并重新校验 | 不写 mock，不覆盖持久化 ID |

守卫不变量：① 上下文单调递增层级 `ORG ≤ PROJECT ≤ WORK_ITEM`，子 ID 不得在父级缺失时存在；② 任何 ID 以 Daemon 返回为准，校验失败就低降级，禁止伪造；③ 刷新只恢复布局与 ID，业务数据必须重取；④ `back/forward` 沿用 `router.ts:29-55`，不得产生重复条目。

---

## 7. ADR 影响

| ADR | 决策要点 | 本方案影响 | 状态（HEAD `fe57c26b`） | 证据 |
|-|-|-|-|-|
| **0016 应用退出** | 关窗默认隐藏到托盘；显式 Quit 才受控停止 | **直接兑现**：新增托盘图标与菜单、拦截关窗转隐藏、显式 Quit 走 `system.shutdown` 幂等受控停止；需同步更新线上 03 §8 L110 的「托盘未实现」标注（由主 agent 在 DoD 回填，本实例不改线上文档） | `[仅设计]` → 待 `I1-T06` 实现与真机验证；运行时 `NOT_TESTED` | 线上 03 §8 L110；线上 04 §3 L57；`lib.rs:3066-3175`；`daemon.rs:1344-1430` |
| 0001 产品对象模型 | Employee 不绑 Team/CLI/Session；CLI 在 Assignment 选 | `org/employees` 与 `runtime` 分属 8 页不同一级入口；工作项 V5 Agents 仅展示员工与会话，不在员工目录选择 CLI | `[已实现]`（后端）/ `[仅设计]`（UI 重组） | 线上 03 §8 L95；`contracts/schema.sql:21-48` |
| 0005 会话身份 | Employee Session 与 Host Session Binding 分离 | `collab/sessions` 与 `work/chat` 仅作入口投影，不创建或合并 Session；协议与表留给 I5 | `[仅设计]` | 线上 03 §8 L98；`contracts/schema.sql:483-495,533-551` |
| 0013 员工执行并发 | 全局前台写 Lease；Claim ≠ Lease | V5 Agents 只展示租约/占用状态投影（若已有真实字段），不改变释放规则 | `[仅设计]`（表空转） | 线上 03 §8 L101；`contracts/schema.sql` `employee_leases` |
| 0014 WorkItem 修订 | 资产版本变化 → 新 Revision；已运行 Run 固定旧 Revision | V1 Overview 顶部显示当前 Team/Workflow 版本（`Work.jsx:32-42` 为原型占位，生产取真实修订快照）；本方案不修改修订状态机 | `[已实现]`（后端）/ `[仅设计]`（UI 投影） | 线上 03 §8 L102；`contracts/schema.sql:249-280` |
| 0019 组件基线 | antd v6 唯一基础库 | 8 页在 React 19 + antd 6 下重建，不移植原型 antd 5 代码 | `[已实现]` | `.rules/prototype.md:13`；`src/package.json` |
| 0006 / 0020 | Daemon 权威；loopback TCP 过渡 | 所有 8 页数据经 `call()` 由 Daemon 返回，UI 只是投影；不触碰 IPC 通道 | `[已实现]` | `.rules/engineering.md:17`；`src/src/shared/api/ipc.ts` |

---

## 8. 风险与回滚

| 风险 | 影响 | 缓解 | 回滚 |
|-|-|-|-|
| 14 导航组冻结测试与真机 AX 标题失效 | `src/src/navigation.test.ts:15-42` TC-001 失败；`CLIENT-SMOKE-01` 侧栏按钮假设不符 | PCR-02 批准同步改写测试/场景；`/diagnostics` 与其 AX 标题保持不变，确保 `CLIENT-SMOKE-01` 可继续跑 | 恢复 `navigation.ts:28-43` 与 `App.tsx` 14 组渲染、还原测试（git revert 切片） |
| 契约版本/计数冻结冲突 | 新增 `search.global`/`project.overview`/`project.updated` 触发 `tests/test_document_contracts.py:95,167-172` 红 | PCR-01 批准四载体与守卫同步，或采用 §4.3 零增量回退 | 回滚契约四件套至 1.12.0 与 156/62/262，启用零增量回退 |
| 原型 6 tab 与总纲七视图缺口 | V7 History 无原型对应，可能被判 IA 偏移 | PCR-03 裁决「work 内第 7 tab」或「右侧详情抽屉/quality 审计承载」 | 保持 6 tab，History 由 `quality` 审计事件承载 |
| 托盘依赖/打包与 `⌘Q` 行为 | Tauri v2 需启用 `tray-icon` feature、更新 `Cargo.toml`/`tauri.conf.json`，macOS 打包权限差异 | PCR-04 批准依赖与配置增量；真机覆盖关窗隐藏、托盘恢复、显式 Quit 三条路径 | 关闭托盘 feature，恢复默认关窗退出，并显式标注 ADR-0016 仍 `[仅设计]` |
| 刷新恢复读到失效/跨项目 ID | 上下文错配或展示旧数据 | §6.5 状态机以 Daemon 校验为准，失效就低降级；`localStorage` 仅存布局与 ID | 清空 `maestro.ui.layout.v1`，回到 `#/overview` |
| 启动扫描阻塞工作台 | 违反总纲 §5.1 L318 | 异步触发 + 非阻塞渲染，扫描失败写诊断不拦主界面 | 沿用 `App.tsx:293-320` 既有非阻塞路径 |
| `project.*` 与真实 Git 仓库绑定失败 | 项目可创建但仓库不可用 | 校验 `workspace_root`/`canonical_root` 授权根目录；失败保留项目并展示 `repository.list` 诊断，不伪造成功 | 回退到未绑定仓库状态，保持项目数据 |
| 已知外部 CI 红项 | `scripts/check_toolchain.py:74` `KeyError: 'workspace_members'`（见 `I0-T05` §2.2），非 DP-01 引入 | 不在本方案修复；由主 agent 另走评审/PCR，不静默改断言 | 不适用 |

---

## 9. 任务级验收映射（`I1-T01`–`I1-T06` 逐卡）

> 依赖顺序与交接点来自对齐稿 §3.2、§7：`I1-T01` →（交接 H-1）→ `I1-T02` → `I1-T03` → `I1-T04` → `I1-T05`；`I1-T06` 依赖 `I1-T02`。全部卡片须在 DP-01 `APPROVE` 后按切片闭环执行，并以真机证据绑定被测 HEAD SHA。

| 卡号 | 方案章节 | 交付与验收映射 | 前置 / 交接 | 静态标注 | 真机验收要点（运行时 `NOT_TESTED`，待 Client Verifier） |
|-|-|-|-|-|-|
| `I1-T01` | §3.1–§3.5 | 冻结 P00–P18 ↔ 8 页 ↔ 14 组 ↔ 七视图四方映射与逐组并入/退役结论（§3.2 19 行、§3.3 14 行）；页面码不进业务界面文案 | `I0-T03`；**H-1 交出**至 `I1-T02` | `[仅设计]` | 审核通过即冻结；真机核对 8 个一级导航标签与旧 14 项重定向、无页面码文案 |
| `I1-T02` | §4.4、§6.5 | 左导航/顶栏/主区/右侧详情面板；折叠与尺寸调整；刷新恢复布局与工作上下文 | `I1-T01`（H-1 会签） | `[已实现]`（需重组）/`[仅设计]`（右侧面板与持久化） | 调整侧栏宽度、折叠、打开详情面板 → 刷新 → 布局与 `projectId`/`workItemId`/`tab` 恢复；无 mock |
| `I1-T03` | §4.4、§4.5、§6.1 | 隐式单组织（无多租户表）；组织状态/项目概览/待办/最近活动来自真实 Daemon | `I1-T02` | `[仅设计]` | 空库与有库两种真实数据下读数与 Daemon 一致；侧栏组织标识只读不可切换 |
| `I1-T04` | §4.2、§4.3、§6.2 | `project.*` 三处同步 + 四载体一致 + additive-only + 幂等键；项目 CRUD 与真实 Git 仓库绑定，可创建并进入项目空间 | `I1-T03`；PCR-01 裁决 | `[仅设计]` | 重复同幂等键 `project.create` 不重复建项目；创建/进入/刷新后项目持久化；`repository.add` 绑定真实仓库 |
| `I1-T05` | §3.4、§6.2、§6.5 | V1–V7 七视图容器与详情面板；切换视图不丢上下文；`work_item.project_id` 一致性守卫；**V7 History 承载方式按 §3.4 L128 由 PCR-03 裁决后落地** | `I1-T04`、`I3-T02`（`I3-T02` 未完成时仅允许容器与上下文验收，不预判业务数据 PASS）；**PCR-03 裁决** | `[仅设计]` | 从组织总览走到工作项详情，连续切换 7 视图与刷新，上下文与 Daemon 读数一致 |
| `I1-T06` | §4.6、§6.3、§6.4、§7 | 全局搜索命中真实项目/工作项/员工；通知中心入口读取真实 `notifications`；ADR-0016 关窗隐藏托盘、显式 Quit 受控停止 | `I1-T02`；**PCR-04 裁决** | `[仅设计]`（`system.shutdown` `[已实现]`） | `⌘K` 搜索命中真实对象并跳转；通知徽标/已读与库一致；关窗后进程与 Daemon 仍在、托盘可恢复；显式 Quit 后 `system.shutdown` 达 `STOPPED` 且无残留进程 |

---

## 10. 真机验证方式（绑定 HEAD SHA，禁止 mock/IPC 替代）

| 项 | 要求 | 依据 |
|-|-|-|
| 驱动与证据 | 由独立 Client Verifier 使用 `scripts/client_harness.py` 驱动真实 release 客户端，键盘/读屏用 `scripts/keyctl.swift` 与 `axctl`，产出 `gate.json`；`method=real_client_operation`，证据绑定被测 HEAD SHA（修复后以新 SHA 重跑受影响验证，旧 SHA 不得顶替） | 对齐稿 §5 第 2 项、§8；`.rules/engineering.md:22`；`scripts/client_harness.py:73,692,774-793` |
| 冻结场景基线 | 既有 `tests/scenarios/CLIENT-SMOKE-01.json:1-20`（`mode: diagnostics_path`）已由 `I0-T01` 在 `fe57c26b` 上 PASS；本包新增场景须经主 agent 冻结后另派 Verifier 执行，不得改旧场景冒充新验收 | `evidence/I0-T01/gate.json:1-16`；`I0-T01-client-verification.md` §4 |
| 禁止替代 | `call()`/IPC 直调、API 测试、mock 数据、截图视觉审阅、实现者自测、活守卫 PASS 均**不构成 Client PASS**；harness 检查二进制内嵌 commit 与 `--head` 一致、`Mock Mode=DISABLED` | `scripts/client_harness.py:779-793`；`.rules/engineering.md:22-25` |
| 建议新增场景（待主 agent 冻结，本方案不创建） | ① `CLIENT-NAV-8`：8 一级导航 + 旧 14 路由重定向 + 页面码文案检查；② `CLIENT-LAYOUT-RESTORE`：布局调整/刷新恢复；③ `CLIENT-PROJECT-CRUD`：真实项目创建/幂等/仓库绑定/刷新持久化；④ `CLIENT-VIEW-CTX`：七视图切换不丢上下文；⑤ `CLIENT-SEARCH-NOTIFY`：全局搜索真实命中与通知中心已读；⑥ `CLIENT-TRAY-QUIT`：关窗隐藏托盘、托盘恢复、显式 Quit 受控停止（macOS 真机） | §9 逐卡验收要点 |
| 状态标注 | 每卡分别标注静态清单与运行时行为；本方案时点全部运行时项 `NOT_TESTED`；`I0-T01` 的 PASS 仅限 `CLIENT-SMOKE-01` | 对齐稿 §5 第 3 项；`.rules/engineering.md:23` |

---

## 11. 独立审核检查表自查与 Plan Change Request 清单

### 11.1 独立审核检查表自查（Designer 自述，不代替 Reviewer 结论）

| 检查项 | 自查结论 | 证据 / 待审核点 |
|-|-|-|
| 目标与非目标是否越界 | 对齐稿 §2.2 `I1-R01`–`R06` 全量覆盖；不越界实现 I2–I7 业务、不移植原型代码 | §1；对齐稿 §2.2/§3.2 |
| 契约三处同步与 additive-only | 已定义 `commands.yaml` + `ipc.schema.json` + `events.yaml` 三处同步、四版本载体一致、mutating 幂等键、零删字段/零改类型；**全部增量需 PCR-01 批准**，附零增量回退 | §4.2–§4.3；`tests/test_document_contracts.py:95,167-172` |
| ADR-0016 兑现 | 关窗隐藏托盘、显式 Quit 受控停止 `system.shutdown`，给出 `ExitRequested` 路径与三条真机场景；当前实现为 `[仅设计]` | §6.4、§7；`lib.rs:304-320,3066-3175`；线上 03 §8 L110 |
| 不新建多租户表 | 零迁移、零新表、零新列；隐式单组织，不建 `organizations`、不加 `organization_id`；空转表不删 | §4.5、§5；`contracts/schema.sql:87-113` |
| UI 上下文刷新恢复可真机验证 | hash + `localStorage` 布局/ID + Daemon 校验降级状态机；已给 `CLIENT-LAYOUT-RESTORE` 与 `CLIENT-VIEW-CTX` 场景雏形 | §4.4、§6.5、§9、§10 |
| 与总纲/原型无偏移 | P00–P18 全覆盖、8 页一级集合与原型逐字一致、七视图 6+1（History 缺口显式列 PCR-03）；页面码不进业务文案 | §3.1–§3.5、§1；`prototype/web/src/App.jsx:31-55` |
| 依赖与关键交接点闭合 | H-1 `I1-T01→I1-T02` 明确；`I1-T05` 前置 `I3-T02` 与 `I1-T06` 依赖已区分；未 APPROVE 不得开工 | §9；对齐稿 §7 |
| 真机证据可复现 | 绑定 `fe57c26b`；明示禁止 mock/IPC 替代与五态纪律 | §10 |
| 三态口径与线上「00」一致 | 现状数字仅引用线上 00 §2；逐项标 `[已实现]`/`[仅设计]`/`[待定]` 与 `NOT_TESTED` | §2、§9 |

### 11.2 需项目负责人裁决的 Plan Change Request 项

| PCR | 触发的冻结冲突 | 请求裁决内容 | 不批准的回退 |
|-|-|-|-|
| **PCR-01** | `.rules/engineering.md:9` 冻结契约计数与版本载体；`tests/test_document_contracts.py:95,167-172` 冻结 1.12.0 / 156 / 62 / 262；`lib.rs:3306` 四载体之一 | 批准 additive-only 契约增量至 **1.13.0**：+2 只读命令（`search.global`、`project.overview`）、+1 事件（`project.updated`）、+5 `$defs`（158/63/267）；同步四版本载体、`COMMANDS/ALIASES` 82→84、ACL、`ipc.ts` 与活守卫断言 | 采用 §4.3「零增量回退」：版本保持 1.12.0，全局搜索与概览由既有只读列表命令真实聚合，不新增 `project.updated` |
| **PCR-02** | `src/src/navigation.test.ts:15-42` TC-001 冻结 14 项标签/路径；`navigation.ts:1-11` 注释与 `CLIENT-SMOKE-01` 真机 AX 按钮假设 | 批准随 8 页替换同步改写 TC-001、导航测试与新增真机场景；保留 `/diagnostics` 与 `Dev / Diagnostics` 按钮标题不变以不破坏 `CLIENT-SMOKE-01` | 无法完成 8 页完全替代，需回到对齐稿 §6 第 5 项重审 |
| **PCR-03** | 总纲 §5.3 L356 要求七视图 History，但 `prototype/web/src/pages/Work.jsx:15-22` 仅 6 tab | 裁决 V7 History 以 `work` 页内新增第 7 tab「历史」承载（推荐），或仅以右侧详情抽屉/`quality` 审计事件承载而不改原型 tab 数 | 保持原型 6 tab，V7 由 `quality` 审计事件承载，须在 H-1 会签中标注差异 |
| **PCR-04** | `src-tauri/desktop/Cargo.toml:25` `tauri` features `[]`、`tauri.conf.json:12` `windows: []` 无托盘；`.rules/engineering.md:9` 冻结边界 | 批准为兑现 ADR-0016 启用 Tauri v2 `tray-icon` feature、新增托盘图标资源与 `ExitRequested` 钩子，并允许更新 desktop crate `Cargo.toml`/`tauri.conf.json` 与相关打包配置 | 不实现托盘，ADR-0016 继续标 `[仅设计]`，`I1-T06` 托盘验收项标 `UNSUPPORTED` |

> **PCR 执行门禁**：**PCR-01–04 须项目负责人裁决，获批前不得执行**（不得改动冻结契约/版本载体/守卫/导航测试/托盘配置，不得擅自定 V7 History 承载方式；仅可在获批后按对应裁决实施，未获批时采用表内回退路径）。其中 `PCR-03` 归属 `I1-T05`（§3.4 L128 七视图容器），`PCR-04` 归属 `I1-T06`（§9）。
>
> **审核待办**：本方案仅为 Designer 交付的待审设计稿；独立 Reviewer 应按对齐稿 §8 检查表给出 `APPROVE / REVISE / BLOCK`，主 agent 裁决冻结后，上述 PCR 由项目负责人决定。`REVISE` 退回本 Designer 修订复审，`BLOCK` 上报项目负责人，不自行改基线；本修订稿交主 agent 另派新 Reviewer `REV-DP01-02` 复审，本实例不担任同一 DP 的 Reviewer、不自行下 `APPROVE` 结论。

---

**诚实性声明**：本文所有现状结论均基于 HEAD `fe57c26bc36425558eb29783ad268edbfaa82316` 的静态源码/契约/迁移/线上文档核对与 `I0-T01` 限 `CLIENT-SMOKE-01` 的真机证据；未执行任何本方案覆盖功能的真机操作，所有对应运行时行为均标 `NOT_TESTED`。本实例未修改业务代码、契约、迁移、守卫、CI、规则、线上文档或看板，未提交 git。
