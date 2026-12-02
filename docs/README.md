# Maestro 研发交付文档体系 V1.3.0

**产品设计基线：** Maestro V3.2（需求驱动团队与工作流）  
**研发目标：** V1.0 可用桌面客户端，真实完成一个软件需求闭环  
**包版本：** V1.3.0 Final  
**基线日期：** 2026-12-02

> 本目录为交付研发团队使用的正式文档体系。它包含产品需求、原型/页面规格、领域模型、技术架构、机器可读契约、迭代章程、任务卡、测试验收、发布与运行手册。所有实现以这里的权威文档和契约为准。

## 1. 快速阅读顺序
1. [产品概述与范围](docs/01_产品概述与范围.md)
2. [产品需求规格说明书](docs/02_产品需求规格说明书.md)
3. [信息架构与页面交互规格](docs/03_信息架构与页面交互规格.md)
4. [标准产品研发工作流与阶段门禁](docs/25_标准产品研发工作流与阶段门禁.md)
5. [领域模型与业务规则](docs/04_领域模型与业务规则.md)
6. [系统总体架构](docs/05_系统总体架构.md)
7. [Agent 客户端发现与 ACP Adapter](docs/06_CLI扫描与ACP适配器方案.md) + [客户端发现目录](docs/27_Agent客户端发现目录与兼容策略.md)
8. [会话、任务分发与恢复](docs/07_会话任务分发与恢复设计.md)
9. [工作流引擎](docs/08_工作流引擎设计.md)
10. [持久化数据模型](docs/09_持久化数据模型.md) + [SQLite DDL](contracts/schema.sql)
11. [IPC/API 事件契约](docs/10_IPC_API与事件契约.md) + `contracts/*.yaml` + `ipc.schema.json`
12. [安全与本地权限](docs/11_安全与本地权限设计.md)
13. [前端技术架构](docs/24_前端技术架构与实现规范.md) + [Ant Design 组件库与设计系统](docs/28_UI组件库与Maestro设计系统.md)
14. [结构化产物和交接](docs/26_结构化产物与交接契约.md)
15. [迭代路线图](docs/12_迭代路线图与里程碑.md)
16. [开发任务目录](docs/14_开发任务拆分与依赖.md) → `tasks/cards/`
17. [测试策略与验收计划](docs/15_测试策略与验收计划.md)
18. [构建发布与运行维护](docs/16_构建发布与运行维护.md) + [故障运行手册](docs/23_运行手册与故障处理.md)
19. [开发验证脚本](tests/README.md)（文档契约、数据库不变量、升级迁移）

## 2. 目录结构
```text
README.md / MANIFEST.md / CHANGELOG.md
prototype/                  V3.2 主原型 + V3.3 P17–P23 补充原型（均为模拟数据）
docs/                       产品、UX、领域、架构、迭代、测试和运维文档
contracts/                  SQLite DDL、IPC JSON Schema、Commands/Events YAML、追踪 CSV
iterations/                 I0.1–I1.8 迭代章程和空白会话记录模板
tasks/tasks.yaml            109 项机器可读任务清单
tasks/cards/                111 张独立可领取任务卡
templates/                  ADR、Task、测试、缺陷、迭代会话模板
tests/                      文档契约校验、SQLite 跨聚合不变量与 V1.1→V1.2 迁移验证脚本/fixture
references/                 ACP/DSH/Tauri/SQLite 官方技术来源
```

## 3. 基线数量
| 项目 | 数量 |
|---|---:|
| PRD/NFR 可追踪需求 | 66 |
| IPC 命令 | 117 |
| 事件类型 | 52 |
| SQLite 表 | 48 |
| 开发任务卡 | 111 |
| 测试用例 | 50 |
| 页面规格 | P00–P23（24 个页面/入口） |
| 新增技术基线 | 多平台 Agent Client Discovery、Ant Design v6 Design System |

## 4. 权威文档关系
| 主题 | 权威来源 |
|---|---|
| 需求目标、范围、验收 | `docs/02_产品需求规格说明书.md` |
| 页面/交互 | `docs/03_信息架构与页面交互规格.md` + `prototype/` |
| 标准研发协作流程 | `docs/25_标准产品研发工作流与阶段门禁.md` |
| 领域关系与不变量 | `docs/04_领域模型与业务规则.md` |
| 架构和模块边界 | `docs/05` 至 `docs/08` |
| 数据库 | `contracts/schema.sql`（当前 Snapshot）；`migrations/`（升级历史） |
| IPC 命令、事件、类型 | `contracts/commands.yaml`、`events.yaml`、`ipc.schema.json` |
| 结构化产物 | `docs/26_结构化产物与交接契约.md` |
| 研发任务 | `tasks/tasks.yaml` 和每项 `tasks/cards/TASK-*.md` |
| 测试和发布 | `docs/15`、`docs/16`、`docs/23` |
| 追踪 | `contracts/traceability.csv` + `docs/19_需求追踪矩阵.md` |

任何设计变化必须同步更新受影响的 PRD、UX、Domain、Schema、API/Event、Task、TC 和追踪映射；影响已发布/运行快照时，必须新增 Version/Revision，不得原地改写历史。

## 5. 关键产品不变量
- Work Item 是业务入口；Workflow 定义怎么做，Team 定义谁来做，两者是独立资产。
- Employee Profile 不绑定 CLI、Team 或 Session；Team Member 才表达员工在某团队的资格。
- Node Executor Plan 属于本次 Work Item Revision；Task Assignment 在节点 Ready 后确定本次 Employee + CLI + Workspace + Permission Snapshot。
- 保存 Prepared 不创建 Session；实际 Start 时按需创建/唤醒 Employee Session 与 Host Session Binding。
- Employee Session 默认按 Employee + Project + Work Item Context 隔离；不同 Work Item 默认不共享 Host 对话历史。
- Workflow DAG 和 Development Task DAG 均必须无环；Defect Rework 使用独立有界 Rework Cycle，不回写环边。
- 前后端并行写代码必须使用隔离 Worktree；冲突通过 Integration Task/人工决策处理。
- Maestro 是 Agent 客户端控制平面，不实现模型能力，不控制 ChatGPT 网页版或网页 DOM。
- Agent 私有推理和凭证不得进入 Event/Log/Artifact。

## 6. V1.0 版本范围
I0.1 验证 Tauri、Daemon、ACP/DSH、Worktree、权限边界和目标 OS 原生通知能力；I1.1–I1.8 交付客户端、真实 Host、领域资产、需求计划、Runtime 分发、Artifact/Worktree、研发任务/QA/Rework、恢复/安全/发布。V1.0 验收必须通过真实 DSH + 本地 Git 测试仓库的 PRD→架构→迭代任务→前后端→集成→QA→返工→验收闭环。

## 7. 原型边界
`prototype/maestro_v3_2_prototype.html` 是 V3.2 主原型，`prototype/maestro_v3_3_supplemental_pages.html` 是 P17–P23 研发协作补充原型；两者都使用模拟数据，不能连接真实 Daemon/ACP/Git。实施以页面规格和命令契约为准。原型中模拟的 CLI 扫描、会话和执行不代表真实能力。

## 8. 开发启动顺序
先执行 I0.1 技术验证；通过后按迭代章程领取任务卡。任务初始估点为建议值，Kickoff 后按真实容量重估。任务卡的负责人/日期/实际估点由研发团队填写，不在文档中伪造。
