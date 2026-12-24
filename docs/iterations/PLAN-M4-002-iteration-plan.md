# PLAN-M4-002 迭代优化规划（定稿 v0.6.0，自包含）

| 属性 | 值 |
|---|---|
| 文档 ID | PLAN-M4-002 |
| 文档版本 | 0.6.0（v0.4.0 定稿 + 第五轮合并：上游规划并入附录 4、三轮评审压缩为附录 5，全文自包含） |
| 状态 | 待产品与技术负责人签署（v0.6.0 定稿；三轮评审均「有条件通过」，签署前必改 3 条已闭合，见附录 5） |
| 适用产品版本 | `0.0.1-beat.1` → `1.0.0`（M3→V1.0 段；工程主干承接见附录 4） |
| 最后更新日期 | 2026-12-25 |
| 基线提交 | `5006b3fb`（main == origin/main，2026-12-24） |
| 规划窗口 | 2026-12-24（周四）之后 5–6 周；主干窗口 12-24 ~ 01-27（5 周），第 6 周（01-28 ~ 02-03）仅作 spillover 缓冲 |
| 上游沿革 | 草稿 PLAN-M4-001（v1.0.0，2026-12-23，720 行 / 90 KB，SHA-256 `11c2aeb3f6620c2ab211ea901905974d2492fe27f5efa4f80814f89c4e0170ab`）合并入附录 4 并退役；评审记录 REVIEW-M4-003（376 行，SHA-256 `976114c254e1393462eb9a73c90e95a57540da93951a509c3a6d6dfca2eb980e`）压缩为附录 5 并退役；`docs/iterations/` 仅余本稿 |
| 关联文档 | PRD-001（`docs/02_产品需求规格说明书.md`）、IA-001（`docs/03`）、原型 `docs/prototype/maestro_v3_2_prototype.html`、`docs/prototype/maestro_v3_3_supplemental_pages.html`、NOT-001（`docs/27_通知与人工干预中心设计.md`）、UPD-001（`docs/48`/`docs/49`）、用例库 `cases/`、需求台账 `contracts/traceability.csv`；评审结论与闭合状态见附录 5（原审核报告已并入并退役） |

> 阅读约定：本稿在承接的工程主干（附录 4）之上新增两条并重主线——**(A) 能力完整度矩阵**（§3、附录 1/2/3）与 **(B) 用户操作便捷性规划**（§4）。上游工程纪律（附录 4 承接）已三轮评审收敛（契约 additive-only 与六处同步、迁移与回滚、真实客户端验收与 `evidence/gate.json`、容量台账与切片阈值、红灯前置、风险/技术债/度量）一律沿用，不回退、不降标。现状判定四档定义见 §1.3；凡未在仓库核实的实现度，标「待核实」，不臆造命令名、事件名、数字或用例编号。

---

## 一页速览（签署人 60 秒版）

- **本轮要交付的用户可见能力（一句话）**：在既有 M3 最小闭环之上，打通「需求五步向导 → 执行中心/运行态 → 节点分配 → 中断恢复 → 缺陷返工闭环 → 通知收件箱与审批/权限 → 项目仓库与更新链路」的 V1.0 主流程，使各 PRD 能力在真实客户端可观察、可验收。
- **能力完整度记分卡**（首轮判定基线，口径与计数规则见 §3.13）：

  | 已交付 | 部分 / 待核实 | 仅后端 / 未入面 | 未开始（本轮范围） | 后置 N2/N3 | 合计 |
  |---|---|---|---|---|---|
  | 1 | 33 | 1 | 20 | 2 | 57 |

  另列 3 行纯约束/壳侧项（扫描边界、并行租约约束、`ui.ready` 上报通道），不计入四档计数。
- **五个迭代一句话主题与日期窗口**：
  - **E1**（12-24 ~ 12-30，6 切片）：需求闭环前端 + 资产底座 + CLI 详情；
  - **E2**（12-31 ~ 01-06，5 切片；01-01 元旦、01-02/03 周末；工作日为 12-31、01-04、01-05、01-06）：执行视图 + 分配 + 中断恢复 + QA/返工闭环；
  - **E3**（01-07 ~ 01-13，5 切片；01-10/11 周末）：通知收件箱 + 审批/权限 + 会话活动；
  - **E4**（01-14 ~ 01-20，5 切片；01-17/18 周末）：项目/仓库页 + 更新链路 + 发布准备；
  - **E5**（01-21 ~ 01-27，5 切片）：V1.0 Release Gate 收口加固；W6（01-28 ~ 02-03）仅 spillover 缓冲。
- **开放决策数量**：9 项（O1–O9；O1–O5 沿用上游结论（附录 4.7），O6 命令面板范围、O7 步数基线口径、O8 执行视图/分配次序、O9 v0.0.1 首发日期待核实），清单见 §12。

---


## 0. 修订说明（相对承接的工程主干）

### 0.1 增补（本稿新增，均有仓库依据）

| # | 增补项 | 理由 / 依据 | 落点 |
|---|---|---|---|
| A1 | 新增能力完整度矩阵：需求基准以 `contracts/traceability.csv` 99 行为权威，配合 `docs/02` PRD-/FR-/NFR- 编号、`docs/03` P00–P29 页面规格与「页面→命令」映射表、`docs/01..49` 其余规范，逐域给出「用户可见能力 → 承载页面 → 命令/事件 → 现状 → 归属迭代 → 验证场景」 | 上游盘点（现附录 3）只覆盖 78 个未入面方法的命令级分类，缺一条从 PRD 能力到页面/命令/现状的可复核链路；评审与验收需要能回答「哪些 PRD 能力只有后端没有界面、哪些连后端都没有」 | §3；附录 1/2/3 |
| A2 | 新增用户操作便捷性规划：以两个原型 HTML 为体验基准，逐页面给出可度量易用性目标、具体改造项、切片落点与验收方式 | 工程主干 §6 仅有性能/AX/隐私等质量门禁，缺面向用户操作步数、默认值、批量、快捷键、搜索/命令面板、空态/表单守卫、深链与徽标的显式规划；原型中已有全局搜索框、五步向导、批量已读等体验线索（`maestro_v3_2_prototype.html:26,114–131`；`maestro_v3_3_supplemental_pages.html:12`）需落成可验收切片 | §4 |
| A3 | 新增 P00–P29 页面缺口表与 78 个未入面方法处置表的复核口径 | 页面维度（哪个页面无真实实现）在工程主干中散见各迭代切片，未成表；附录 3 复用附录 3 的 ①43 / ②23 / ③12 分类，本轮重新跑 `comm` 差值核对为 78，分类结论无新证据不改动 | 附录 2、附录 3 |
| A4 | 新增便捷性度量（操作步数、状态覆盖、键盘可达、批量占比）与对应验收口径 | §11 在工程主干质量/价值度量之外补用户体验维度；步数基线本轮先实测留痕，不预设历史基线 | §4.1、§11.3 |

### 0.2 不变（沿用工程主干，无新证据不回退）

| # | 沿用项 | 依据 |
|---|---|---|
| K1 | 工程主干 E1–E5 主题、切片排序与缺口账驱动选题机制 | 附录 4.1、4.3；§6.1；`cases/gap-report.md`（READY 91、NEED_TASK 8） |
| K2 | 契约 additive-only：只增不删、新字段 Option 后向兼容；六处同步动作清单（yaml / ipc.schema.json / schema.sql / 守卫计数 / Tauri 代理与 ACL / 前端 allowlist 与 `generate_handler!`） | §5.3；`docs/12` §5.2.1；`docs/10` |
| K3 | 迁移幂等、可回滚、带 schema 版本；0007 空闲留给更新三表 | §6.2 E4-D2；`migrations/0006_v1_5_to_v1_6.sql`；`src-tauri/crates/maestro-infrastructure/src/sqlite/migrations.rs:89` |
| K4 | 真实客户端验收 + `evidence/<iter>/`（`gate.json` + 截图/录屏）；轻量 3 步（构建通过 / 真机演示 / 冒烟回归）；每切片当天可演示增量 | 附录 4.1、4.2；`docs/13` §5；`docs/46` §4.3 |
| K5 | 容量阈值：单切片新注册方法 ≤ 8 个、直接挂载场景 ≤ 6 个（E5 复核类 ≤ 8）；spillover 规则与顺延口径 | 附录 4.2；上游两轮评审容量约束 |
| K6 | 既有红灯 D1–D6 前置搬移表；T1–T15 技术债；U1–U5 未做项；C1–C10 内置工作流/用例承接 | §9.1–§9.4 |
| K7 | 风险 NR-01 ~ NR-08 与既有 RISK-001 ~ RISK-015 缓解动作；外部 Host 不可用时降级为后端真机脚本断言并标注 | 附录 4.4；`docs/18`；RISK-010 |
| K8 | 非目标 N1–N9：多机 Git-only、I2.0 沉淀族、完整 DAG/Lease/Outbox、多 Host/Web/云端、灰度吊销、业务逻辑热更、旧 backlog 整体复活、原型第 3 层真交互整体承诺、i18n | §2.2；`docs/12` §0.3；`docs/29`/`docs/32`；`docs/36`/`docs/37`/`docs/38` |
| K9 | 里程碑切点建议（`0.0.1-beat.2`/`0.0.2`/`0.1.0`/`1.0.0-rc.N`）与 Release Gate 判据 G1–G7 | §7.1/§7.3；`docs/16` §8 |
| K10 | 开放项 O1–O5 推荐结论与待决策口径 | §12.1；本轮仅新增便捷性相关开放项（§12 O6/O7），不改动 O1–O5 |

### 0.3 删除 / 降级

| # | 项 | 处理 | 理由 |
|---|---|---|---|
| R1 | 无删除项 | — | 上游三轮评审闭合条目（附录 4.7 P0-1…Q10）无新证据推翻，本稿不回退其结论；附录 3 ③类 12 个待评估方法的最终归类仍按 附录 4.3 的 E1-D5、E2-D4a/E2-D4b、E3-D4/D5 决策时点收口 |
| R2 | 不把原型第 3 层真交互（五步向导、DAG 图、节点映射、事件时间线）整体承诺为本轮交付 | 沿用 §2.2 N8 | 真交互需对应 IPC 与真实数据支撑；按矩阵缺口逐项进切片，原型静态 mock 不作为验收依据（`docs/03:933`、`:938`） |

### 0.4 第 2 轮更正与结构调整（吸收首轮审核意见）

| # | 更正 / 调整 | 处置 | 依据 / 落点 |
|---|---|---|---|
| V2-1 | Rust 用例基线更正：desktop `cargo test --lib` 159 passed（非 146）；infrastructure 78 通过；本轮未重跑，以 12-24 CHANGELOG 为准，E1-D1 复跑留证 | 已改正文；未重跑的守卫不写实测结论 | `CHANGELOG.md:7`、`:42`；§1.1 B7b |
| V2-2 | 用例状态更正：red 262 / green 48，非「全 red」 | §1.1 B6 已写明 | `cases/coverage.json` `by_status` |
| V2-3 | Checkbox 表述更正：仅诊断页 3 处开关式 Checkbox（`:276/351/684`），业务列表页无多选；不写成「全前端无 Checkbox」 | §1.1 B13、§4.2 B-C3 已改正 | `DiagnosticsPage.tsx:276,351,684` |
| V2-4 | v0.0.1 首发日期 2026-12-19 无仓库证据，标「待核实」；beat.1 tag `9bed7a8c` 2026-12-22 有记录 | 本稿不引用 12-19 首发日期；版本历史开放项登记 | 首轮审核 §4.8 结论；§12 O9 |
| V2-5 | 需求覆盖基准改为 `contracts/traceability.csv` 99 行权威；`docs/02` 正文仅出现 87 个唯一 ID，12 个缺/异名 ID 在 §3.0 定位并补入矩阵 | §1.1 B7c、§3.0；矩阵补行 | `contracts/traceability.csv`；`grep -oE` 去重统计 `docs/02` |
| V2-6 | **结构性**：切片由「只注册命令」改为「页面 + 所需命令 + 验收」成对交付；11 条 P0 逐条指到切片（§6.2、§13.1）；页面增量进当天可演示项 | §6.2 重排；附录 2 切片号同步 | 首轮审核 P0 清单（附录 5） |
| V2-7 | 每迭代收口补「能力完整度增量」计数；§3 矩阵末尾填四档计数与计数规则 | §6.1、§3.13 | 本稿 |
| V2-8 | 便捷性项与切片容量对齐：当天可演示的进切片增量；不可当天演示的降级为「迭代收口检查项」 | §4.4、§6.2 B 标注 | 本稿 |

### 0.5 第 3 轮更正与结构调整（吸收第 2 轮审核 R2-1…R2-12）

| # | 更正 / 调整 | 处置 | 依据 / 落点 |
|---|---|---|---|
| V3-1 | 切片归属三处对齐：`iteration.update`/`developmentTask.update` 落 E1-D1 命令列与增量；`assignment.get` 归①类、落 E2-D3；§3 矩阵、§4.3、附录 3、§6.2 逐处一致 | §3.8、§3.5、附录 3 A.3.1/A.3.2、§6.2 E1-D1/E2-D3、§9.1 T14 | 第 2 轮 R2-1/2/6（附录 5） |
| V3-2 | 矩阵计数按实际行数重算：57 行（已交付 1 / 部分含待核实 33 / 仅后端 1 / 未开始 20 / 后置 2）；3 行纯约束/壳侧项单列不计档 | §3.13、附录 1 | 第 2 轮 R2-3、F2-9、N1（附录 5） |
| V3-3 | 容量超载切片拆分：E1-D4 拆为 E1-D4（P05/P06）+ E1-D4b（P08/P09）；E2-D4 拆为 E2-D4a（P15 恢复）+ E2-D4b（P21 返工闭环）；§6.1 切片数、容量台账、里程碑判据同步 | §6.1、§6.2、§5.2、§7.1 | 第 2 轮 R2-4/R2-5（附录 5） |
| V3-4 | ③类命令「先决策后注册」时序写死：决策收口（E1-D5/E2-D3/E3-D5）先于注册动作（恢复类 task.* 注册 E2-D4a）；切片命令列注明决策确认后注册 | §5.2、§6.2、附录 3 A.3.6 | 第 2 轮 R2-8（附录 5） |
| V3-5 | QA/Attempt/Assignment 创建不暗示新契约命令：复用现有 `developmentTask.createBatch`/`task.prepareAssignment`；契约无对应创建 method | §3.7、§9.1 T9、附录 3 注 | 第 2 轮 R2-9（附录 5）；`contracts/commands.yaml` 全量清单 |
| V3-6 | E1-D1 后置族场景 TC-076 换为 TC-117；收口检查项逐行补后置原因与承接切片；导航行号与 ID 计数订正 | §6.2 E1-D1、§4.2、§1.1 B8/B7c | 第 2 轮 R2-10/11/12、F2-10/11（附录 5） |

### 0.6 第四轮签署前订正（N1–N5，明细见附录 5）

| # | 更正 / 调整 | 处置 | 依据 / 落点 |
|---|---|---|---|
| V4-1 | 四档计数复核回填：已交付 1 / 部分·待核实 33 / 仅后端 1 / 未开始 20 / 后置 2（约束壳侧 3 行单列）；速览、§3.13、附录 1 三处一致。注：审核回执给出的 31/19 与逐行清点不符，已按「部分 29 + 待核实 4 = 33、未开始 20」订正（清点过程见 §3.13 注） | 已回填 | 第 4 轮 N1、F3-9（附录 5）；§3.13、附录 1、一页速览 |
| V4-2 | 日历口径按真实星期逐条复核（2026-12-24 为周四起算）：元旦 01-01（周五）休，01-02/03 为周末；周末表订正为 12-26/27、01-02/03、01-09/10、01-16/17、01-23/24、01-30/31；E2-D2 落 01-04（周一，正常工作日）。2027 官方调休安排未公布，开工前如公布以一次口径为准 | §5.2、§6.1、§6.2、一页速览 | 第 4 轮 N2（附录 5）；日历实测（2026-12-24 周四起算，逐日核对） |
| V4-3 | 附录 1 `iteration?` 占位回填为 `iteration.update`（D8/E1-D1）；红灯 D4 承接切片对齐 E4-D3 | 已回填 | 第 4 轮 N3（附录 5）；附录 1、§9.3 |
| V4-4 | `permission.resolve` 落点统一：注册 E3-D4，P13 面板与 P22 队列页复用、不重复注册；矩阵/附录 2/附录 3 一致 | 已对齐 | 第 4 轮 N4（附录 5）；§3.4、§3.10、附录 2、附录 3 |
| V4-5 | 上游历史引用（原 E2-D4）括注 v3 拆分后落点 E2-D4a/E2-D4b | 已括注 | 第 4 轮 N5（附录 5）；§0.3 R1 |

---

## 1. 基线与现状

### 1.1 基线实测值（2026-12-24，HEAD `5006b3fb`，逐项可核）

| # | 基线项 | 当前值 | 仓库依据 / 可复现命令 |
|---|---|---|---|
| B1 | 契约版本 | **1.12.0**（commands / events 同版） | `contracts/commands.yaml:1` `contract_version`；`contracts/events.yaml:1` |
| B2 | 命令 / 事件 / `$defs` 计数 | **156 命令 / 62 事件 / 262 `$defs`** | `grep -c '^- method:' contracts/commands.yaml`（156）；`grep -c '^- event_type:' contracts/events.yaml`（62）；`contracts/ipc.schema.json` `$defs` 计数（262）；守卫 `tests/test_document_contracts.py` |
| B3 | Schema 版本与迁移 | **1.6.0**，迁移 `0001…0006`；0007 空闲 | `migrations/0006_v1_5_to_v1_6.sql`；`src-tauri/crates/maestro-infrastructure/src/sqlite/migrations.rs:89`；`contracts/schema.sql` 快照 |
| B4 | Tauri 命令表面 / 前端 allowlist | **78 / 78** | `src-tauri/desktop/src/lib.rs:3799` `const COMMANDS: [&str; 78]`；`src/src/shared/api/ipc.ts:18` `ALLOWED_COMMANDS` |
| B5 | 未入 Tauri 面方法 | **78**（156 − 78，注册侧无多出项） | `comm -23 <(grep '^- method:' contracts/commands.yaml | sed 's/.*: //' | sort) <(sed -n '3799,3890p' src-tauri/desktop/src/lib.rs | grep -oE '"[a-zA-Z.]+"' | tr -d '"' | sort)`；全量分类见附录 3 |
| B6 | 用例库规模 | 69 簇 / **310 场景**；需求覆盖 99/99；**red 262 / green 48**（非「全 red」） | `cases/coverage.json` `by_status`；`cases/INDEX.md` 头部；分层 integration 211 / contract 48 / client 32 / manual 13 / e2e 4 / unit 2 |
| B7 | 缺口账 | READY 91、NEED_TASK 8（TC-132…139 ↔ PRD-WFW-001…008）、NEED_CASE 0、BACKLOG 0 | `cases/gap-report.md`（`scripts/case_map.py --write` 生成，不得手改） |
| B7b | Rust 用例基线 | desktop `cargo test --lib` **159 passed**；maestro-infrastructure **78 通过**（均为 CHANGELOG 记录值，本轮未重跑；以 12-24 CHANGELOG 为准，E1-D1 复跑留证） | `CHANGELOG.md:7`（159 passed）；`CHANGELOG.md:42`（infra 78 / desktop 146 为更早记录，以最新 159 为准） |
| B7c | 需求台账权威 | **99 行**（含表头共 100 行），矩阵覆盖基准以 `contracts/traceability.csv` 为准，不以 `docs/02` 正文出现的 ID 文本为准 | `contracts/traceability.csv`（99 条 `requirement_id`）；`cases/coverage.json` `requirements_covered=99 / uncovered=0` |
| B8 | 前端一级导航 | **14** 项：startup-cli、work-items、execution-center、teams、workflows、employees、roles、projects、iterations、workspaces-integrations、defects-rework、artifacts-events、run-queue、settings | `src/src/features/navigation/navigation.ts:29–42` `NAV_ITEMS`（14 个 `item(...)` 调用） |
| B9 | 已渲染真实页面 | StartupCliPage(P00)、WorkItemsPage(P01；P02/P03 未实现)、TeamLibraryPage(P04/05)、WorkflowLibraryPage(P06/07)、EmployeeLibraryPage(P08)、RoleLibraryPage(P09)、IterationPlanPage(P18/19)、WorkspacesPage(P17/P20 部分)、ArtifactsEventsPage(P16)、DefectsReworkPage(P21)、DiagnosticsPage、DesignSystemPage | `src/src/app/App.tsx:808–893` 条件渲染；`src/src/features/` 目录清单；旁证：首轮审核页面缺口实测 |
| B10 | 兜底路由 | `execution-center`(P10/P11)、`run-queue`(P22)、`projects`(P17)、`settings`(P24/更新设置) 落到 `WorkbenchPage` 兜底 | `src/src/app/App.tsx:894–900`；`src/src/features/workbench/WorkbenchPage.tsx` |
| B11 | 最近提交增量 | 内置工作流库/门禁工作台 UI、S4-A 真机验收、FINAL 48/48 场景验收、@xyflow/react 交互式 DAG 画布(P12 画布)、门禁判定引擎 `scripts/workflow_engine/`、运行时包更新器 CLI（`update.rs` + build/verify 脚本） | `git log --oneline -5`：5006b3fb、ac449cb7、7d5c7c4f、d8bcc17d、c933a624、0dc489cd |
| B12 | 既有红灯 | 上游基线 B16 记录：supervisor_live 3 项 lock 用例；root workspace Windows `std::os::unix` 编译；`test_ci_plan_sync_guard` cargo-lock 失配；`test_installer_smoke` 2 项；maestro-adapters unused import；`docs/SHA256SUMS.txt` tasks.yaml 1 项失配 | §1.1 B12；§9.3 搬移表 |
| B13 | 前端便捷性现状（源码实测） | 业务列表表格 `pagination={false}`；**仅诊断页有 3 处开关式 Checkbox**（`DiagnosticsPage.tsx:276/351/684`），业务列表页无多选 Checkbox；键盘仅 `Alt+←/→` 前进后退；顶栏搜索仅过滤侧栏导航；部分表单外键手填裸 ID、缺陷严重度自由文本、`projectId` 硬编码 `project-m0` | `WorkItemsPage.tsx:174,699,797`；`IterationPlanPage.tsx:482,570`；`TeamLibraryPage.tsx:385`；`App.tsx:634–644`；`DiagnosticsPage.tsx:276,351,684`；旁证：首轮审核便捷性实测 |

### 1.2 规划依据（方法与纪律）

| 依据 | 内容 | 仓库依据 |
|---|---|---|
| 路线兼容性 | 本轮落在 `PROJECT_BOOTSTRAP → I0.1 → M0 → M1 → M2 → M3 → **V1.0** → I1.9 → I2.0` 的 M3→V1.0 段；不改阶段顺序 | `docs/12:28` §0.3 |
| 验收流程 | 轻量 3 步；每天/每切片一个可演示增量，当天真机验收留证（截图/录屏 + `gate.json`） | `docs/13` §5；`docs/12` §6 |
| 选题机制 | 缺口账是下一轮选题唯一依据；新增能力同步挂七要素场景 | `docs/47` §3.2/§9；`cases/gap-report.md` 头部 |
| 体验基准 | 两个原型为静态 mock，不连真实 Daemon/ACP/Git；PRD、契约与页面规格是实现权威 | `docs/03:933`、`:938`；`maestro_v3_2_prototype.html` 末尾、`maestro_v3_3_supplemental_pages.html:3` 脚注 |

### 1.3 现状判定四档（矩阵与附录统一口径）

| 档位 | 判定标准（第三方可复核） |
|---|---|
| **已交付** | 命令已在 Tauri 面（B4 78 项内）且前端有真实页面渲染该能力；可在真机打开对应页面 / 调用对应命令复核 |
| **部分** | 有真实页面或已注册命令，但能力不全：缺命令、缺状态、缺校验或仅后端探针；缺项在矩阵「缺口」列写明 |
| **仅后端 / 未入面** | 契约已声明但不在 B4 78 注册面内（附录 3 ①/③类）；后端运行时是否已落地，除有代码依据外一律标「待核实」，不以命令已声明视为后端已完成 |
| **未开始** | 无对应注册命令、无真实页面（兜底 `WorkbenchPage`），或整体后置（N1/N2/N3） |

> 复核方法：① 打开 B9 所列页面核对可见能力；② `comm` 差值核对命令是否在面；③ `src/src/shared/api/ipc.ts:18` allowlist 核对前端可达性；④ 用例簇 `cases/INDEX.md` 核对验证场景编号。

---

## 2. 目标与非目标

### 2.1 本轮目标

在 M3 最小闭环之上，沿两条并重主线补齐走向 V1.0 Release Gate 的可演示能力：

- **工程主干（沿用 §2.1）**：资产/CLI/查询命令闭环、QA/返工真实闭环、通知与人工干预收件箱、更新链路与发布准备、发布验收域（备份恢复/诊断导出/许可证 SBOM）。
- **主线 A（能力完整度）**：以矩阵逐域暴露缺口，使「PRD 能力 → 页面 → 命令/事件 → 现状 → 迭代 → 场景」可被第三方复核；V1.0 范围内的「只有后端没有界面」「连后端都没有」两类缺口分别落入对应切片或后置登记。
- **主线 B（操作便捷性）**：把原型中的体验线索落成可度量、可勾选的改造项；关键链路操作步数、状态齐备度、表单守卫、批量操作、键盘可达、搜索/命令面板、深链与徽标均有切片落点与验收方式。

V1.0 权威范围（`docs/02:14` §1）：本机 Agent 客户端与 CLI 全量发现、单宿主执行接入、Work Item、Project/Repository、Role/Employee/Team/Workflow 资产、Node Executor Plan、Workflow Runtime、Project Iteration、Development Task、Task Assignment、Employee/Host Session、Git Worktree、Artifact/Handoff、Defect/Rework Cycle、人工审批、执行监控、持久化通知收件箱、恢复和发布。

### 2.2 本轮明确不做（非目标,N1–N9）

N1 多机 Git-only 协作；N2 I2.0 沉淀族（Journal 三层、项目产物/Issue/Decision/Knowledge/Context Pack，对应 P24–P29 与 `executionLog.append/get`、`projectArtifact.*`、`projectIssue.*`、`projectDecision.*`、`knowledge.*`、`contextPack.*`）；N3 完整 DAG Runtime / Lease 引擎 / Outbox / 集成合并；N4 多 Host、Web 入口、云端部署；N5 灰度发布与服务端吊销；N6 业务逻辑（daemon）热更；N7 旧 I1.1–I1.8 backlog 整体复活；N8 原型第 3 层真交互整体承诺；N9 i18n/多语言本地化。依据与边界见 §2.2，本稿不展开。

补充两条便捷性边界：

| # | 非目标 | 边界说明 |
|---|---|---|
| N10 | 不做自定义快捷键体系 / 命令插件化 | 本轮仅覆盖固定快捷键与命令面板内置项；用户可改键位、外部命令注册后置 |
| N11 | 不做移动端 / 窄屏重排 | 沿用桌面工作台布局；响应式断点以原型媒体查询为参考，不承诺移动端体验（`docs/03` 未要求） |

---

## 3. 能力完整度矩阵（主线 A）

> 列说明：**能力**（用户可见）｜**需求编号**（以 `contracts/traceability.csv` 99 行为准）｜**页面**（`docs/03` P 编号）｜**命令 / 事件**（精确方法名，映射自 `docs/03:905–928`、`:986–991`）｜**现状**（§1.3 四档；后端落地度未核实处标「待核实」）｜**归属迭代**（E1–E5 或后置）｜**验证场景**（`cases/INDEX.md` 簇号；场景号以 `cases/<域>/TC-nnn.yaml` 原文为准）。
> 命令面口径：在面 = B4 78 注册项内；未入面 = 附录 3。事件名以 `contracts/events.yaml` 为准。

### 3.0 需求覆盖基准与 12 个缺/异名 ID 定位

矩阵覆盖基准为 **`contracts/traceability.csv` 99 行**（B7c）；`docs/02` 正文文本只出现 87 个唯一 ID（`grep -oE` 去重），下列 12 个未在 `docs/02` 成段定义，按 traceability `design_reference` 定位并补入对应矩阵行：

| 需求 ID | 定义来源（design_reference） | 关联场景 | 矩阵域 / 处置 |
|---|---|---|---|
| PRD-WFW-001 | docs/03 + docs/08 + docs/25（内置工作流资产规范；`cases/workflow`） | TC-132 | D3 内置流程与门禁；NEED_TASK，E1-D5 离线脚本固化、E5-D5 复核 |
| PRD-WFW-002 | 同上 | TC-133 | D3；同上 |
| PRD-WFW-003 | 同上 | TC-134 | D3；同上 |
| PRD-WFW-004 | 同上 | TC-135 | D3；同上 |
| PRD-WFW-005 | 同上 | TC-136 | D3 内置流程采纳/发布；E1-D4 |
| PRD-WFW-006 | 同上 | TC-137 | D3 岗位-工作流联动；E1-D4 |
| PRD-WFW-007 | 同上 | TC-138 | D3 门禁人工签署；E1-D5 |
| PRD-WFW-008 | 同上 | TC-139 | D3 并发/断连恢复；E1-D4/E5-D5 |
| FR-ASSET-002 | docs/08 + docs/26 + docs/37 + docs/38 | TC-082、TC-083 | 后置 N2（I2.0 资产沉淀）；本轮不建页面/命令 |
| FR-UI-ASSET-001 | docs/03 + docs/28 + docs/37 + docs/38 | TC-084、TC-085、TC-086 | 后置 N2（I2.0 资产查看 UI）；本轮不建 |
| FR-UI-LOG-001 | docs/03 + docs/37 | TC-084、TC-086 | P24 执行时间线；后置 N2（I2.0）；本轮不建独立时间线页 |
| NFR-PRIVACY-001 | docs/11 + docs/31 + docs/37（`docs/02:141` 作异名 `NFR-PRIV-001`「不采集 Agent 私有推理链」） | TC-087…090 | D4/D12 隐私 allowlist；E5-D4 安全回归复核 |

> 计数规则（§3.13 回填用）：同一用户可见能力跨多页面只计一次；后置 N2/N3 项不计入本轮四档，单列附录 2；「仅后端/未入面」与「未开始」的区分见 §1.3；后端落地度除有代码/评审旁证外一律待核实。

### 3.1 D1 本机 CLI 发现与健康

| 能力 | 需求编号 | 页面 | 命令 / 事件 | 现状 | 归属迭代 | 验证场景 |
|---|---|---|---|---|---|---|
| 启动自动扫描、增量扫描，扫描不阻塞主窗口 | PRD-CLI-001；NFR-PERF-001/002 | P00 | `cli.scan`、`system.getStatus`；事件 `cli.scan.started/progress/completed`、`daemon.health.changed` | 部分：StartupCliPage 已渲染，`cli.scan`/`system.getStatus` 在面；冷启动不阻塞交互的量化基线待实测（§11.3） | E1 复核；E5-D4 性能回归 | TC-001 |
| 多来源开放发现、四类资源分类、候选登记 | PRD-CLI-002/003/004 | P00 | `cli.scan`、`agentClient.list`；事件 `agent_client.discovered` | 部分：列表可见；`unclassified_candidate` 与四类资源（`cli_executable`/`desktop_app`/`ide_extension`/`local_endpoint`）展示完备度待核实 | E1 | TC-002 |
| Registry 字段：路径/Bundle ID、版本、fingerprint、来源、Adapter、协议版本、能力快照、健康/认证 | PRD-CLI-005 | P00 | `cli.list`；事件 `cli.installation.changed` | 部分：列表与卡片字段待逐项对照 PRD-CLI-005 核实 | E1 | TC-004 |
| 重扫 / 全量扫描 / 手动加路径 / 启用停用 / 健康检查 / 忽略重识别 | PRD-CLI-006 | P00 | `cli.get`、`cli.healthCheck`、`cli.enable`、`cli.addPath`（均未入面，附录 3 ①-E1-D5） | 未入面：后端落地度待核实；UI 无对应入口 | E1-D5 | TC-004 |
| 五层状态分离；不可执行 GUI 客户端如实呈现「已发现 / 暂不可执行」 | PRD-CLI-009/010 | P00 | `cli.get`（未入面）；状态由后端能力测试判定 | 部分：状态标签存在；五层（`discovered`/`adapter_supported`/`authenticated`/`healthy`/`assignable`）分离与不可执行原因展示待核实 | E1 | TC-003 |
| 扫描批次/候选记录；重复合并保留来源；失效标 Missing 不删历史绑定 | PRD-CLI-007 | P00 | `cli.list`；事件 `agent_client.changed` | 待核实：批次/候选历史与 Missing 保留路径在 UI 与后端的可见性 | E1 | TC-004 |
| 扫描不创建 Employee/Team/Session/Assignment/Run | PRD-CLI-008 | P00 | —（边界约束） | **约束项（不计入四档计数）**：需用例断言扫描后资产/会话表无新增 | E1 | TC-001 |

### 3.2 D2 需求 / 任务工作台

| 能力 | 需求编号 | 页面 | 命令 / 事件 | 现状 | 归属迭代 | 验证场景 |
|---|---|---|---|---|---|---|
| 工作台计数（全部/执行中/待人工/待验收）、列表、入口 | PRD-WI-001；PRD-PROJ-001 | P01 | `workItem.list`、`workflowRun.list`；事件 `work_item.created`、`workflow.run.created/state.changed` | 部分：WorkItemsPage 有列表/筛选/状态流转；`projectId` 硬编码 `project-m0`（`WorkItemsPage.tsx:174`）；四类计数卡与待人工计数待核实；无详情快照入口 | E1 | TC-110 |
| 五步向导：信息 → 工作流 → 团队 → 节点映射 → 预检；四种已有/新建组合 | PRD-WI-003；PRD-WF-001；PRD-TEAM-001 | P02 | `workItem.create`；`execution.createPlan`、`execution.validatePlan`、`execution.createRun`（未入面）；事件 `execution.plan.validated` | 未开始：前端仅单表单（标题/描述/优先级），五步向导未实现（`docs/03` P02）；Plan 创建/校验/Run 启动命令未入面；原型五步为 mock（`maestro_v3_2_prototype.html:119–131`） | E1-D3；E1-D5 决策 `execution.createRun` | TC-005、TC-009、TC-010 |
| 需求详情：内容、Workflow/Team 快照、Executor Plan、当前与历史 Run、产物事件 | PRD-WI-002 | P03 | `workItem.get`、`workItem.updateDraft`、`workItem.createRevision`、`workflowRun.get`（未入面）；事件 `work_item.revision.created` | 未开始：无详情路由/快照视图；详情命令未入面 | E1-D2 | TC-128、TC-006 |
| Revision 不覆盖历史；Run 锁定原 Revision 快照 | PRD-WI-001；`docs/02:107–109` | P03 | `workItem.createRevision`（未入面） | 待核实：快照不可变有回归用例 TC-006；UI 历史 Revision 链路待核实 | E1-D3 | TC-006、TC-128 |

### 3.3 D3 资产（团队 / 岗位 / 员工 / 工作流 / 内置流程与门禁）

| 能力 | 需求编号 | 页面 | 命令 / 事件 | 现状 | 归属迭代 | 验证场景 |
|---|---|---|---|---|---|---|
| 团队库：名称/版本/说明、成员数、岗位覆盖、成员与岗位、最近 Work Item；不显示适用工作流、不配 CLI | PRD-TEAM-001/002 | P04 | `team.list`、`team.get`、`team.create`；事件 `asset.version.published/deprecated` | 部分：TeamLibraryPage 已渲染；最近 Work Item 关联与边界展示待核实 | E1-D4 | TC-008 |
| 团队编辑器：成员、团队内岗位资格、主备与优先级、保存出新版本 | PRD-TEAM-001 | P05 | `team.updateDraft`、`team.publish`、`employee.list`、`role.list`；事件 `asset.version.published` | 部分：编辑器在团队库面板内；`team.updateDraft` 未入面；主备优先级 UI 待核实 | E1-D4 | TC-121 |
| 岗位库：职责、技能、I/O 契约、能力要求、验收规则；三方引用一致性 | PRD-ROLE-001 | P09 | `role.list`、`role.get`、`role.create`、`role.publish`；`role.updateDraft`（未入面） | 部分：RoleLibraryPage 已渲染；草稿编辑与契约字段待核实 | E1-D4b | TC-115 |
| 员工档案：身份、说明、技能、全局岗位资格、启用；不存 CLI/Team/Session；团队归属只读汇总 | PRD-EMP-001 | P08 | `employee.list`、`employee.get`、`employee.create`、`employee.disable`；`employee.update`（未入面）；事件 `employee.lease.changed` | 部分：EmployeeLibraryPage 已渲染；运行态（当前任务/会话）汇总待核实 | E1-D4b | TC-007、TC-114 |
| 工作流库：名称/版本/用途、节点数、Agent/人工节点数、阶段与并行、内置/草稿/发布态 | PRD-WF-001 | P06 | `workflow.list`、`workflow.get`、`workflow.create`、`workflow.deprecate`；事件 `asset.version.published/deprecated` | 已交付（主链路在面：内置只读/采纳、草稿校验/发布/详情在面，`docs/03` P06；缺项：卡片统计字段待核实，单列缺口） | E1-D4 | TC-112 |
| 工作流编辑器：DAG 节点、Role 要求、依赖/并行/汇合/条件、输入输出/验收/失败超时；不指定 Employee/Team/CLI | PRD-WF-002/003 | P07 | `workflow.updateDraft`、`workflow.validate`、`workflow.setNodeRole`、`role.list`；事件 `asset.version.published` | 部分：@xyflow/react 画布已接入（5006b3fb），但编辑交互完备度待核实；节点/边当前有逗号文本解析路径（`WorkflowLibraryPage.tsx:53/67/289–290`，旁证 `docs/03` P07）；节点类型与发布校验（起点/终点/不可达/循环/条件/Schema）完备度待核实 | E1-D4 | TC-113、TC-016 |
| 内置工作流目录、采纳、草稿编辑、发布/废弃；内置模板只读边界 | PRD-WFW-005 | P06 | `builtinWorkflow.list`、`builtinWorkflow.adopt`；`workflow.updateDraft/publish/deprecate` | 部分：目录与采纳已入面；编辑/发布/废弃全流程 UI 验收在 E1-D4 | E1-D4 | TC-136 |
| 门禁判定引擎与四类内置流程（需求/用例/问题/合规技术债驱动）；H1–H17 接管点 | PRD-WFW-001/002/003/004/007 | P06/P11 | 引擎 `scripts/workflow_engine/`；场景离线脚本固化 | 部分：引擎后端脚本与离线场景已具备；UI 门禁状态展示与人工签署入口待核实 | E1-D5（脚本固化）；E5-D5（client 自动化复核） | TC-132、TC-133、TC-134、TC-135、TC-138 |
| 内置岗位与工作流联动：节点-岗位版本匹配 | PRD-WFW-006 | P07 | `workflow.setNodeRole`；岗位/工作流版本联动 | 待核实：联动复核在 E1-D4 切片 | E1-D4 | TC-137 |
| 工作流并发与断连恢复 | PRD-WFW-008 | P06 | — | 部分：后端真机脚本留证；client 自动化 E5 固化 | E1-D4 / E5-D5 | TC-139 |
| 资产版本 deprecated 与替代链 | PRD-TEAM-001；PRD-WF-001 | P04 | `team.deprecate`、`workflow.deprecate`（`workflow.deprecate` 在面；`team.deprecate` 未入面）；事件 `asset.version.deprecated` | 部分：替代链 UI 与审计待核实 | E1-D4 | TC-130 |

### 3.4 D4 执行（Run / 节点 / Attempt / Employee Session / Host Session）

| 能力 | 需求编号 | 页面 | 命令 / 事件 | 现状 | 归属迭代 | 验证场景 |
|---|---|---|---|---|---|---|
| 执行中心：Run 列表、关联 WI/Workflow/Team 版本、状态、完成率、Ready/执行中/中断/待人工计数 | PRD-RUN-001；PRD-OBS-001 | P10 | `workflowRun.list`（在面）；`workflowRun.get`、`task.list`、`scheduler.queue`（未入面）；事件 `workflow.run.state.changed`、`task.state.changed`、`attempt.state.changed` | 未开始：`execution-center` 路由兜底 WorkbenchPage（B10） | E2-D1；E3-D5（队列） | TC-122 |
| 工作流执行视图：节点名/Role 要求/团队成员/实际员工/任务状态/CLI/会话状态/最近活动；任务表格 + 事件时间线 | PRD-OBS-001 | P11 | `workflowRun.get`、`task.list`、`task.get`、`event.replay`（在面）、`event.subscribe`（未入面）；事件 `agent.activity`、`artifact.created`、`approval.requested/decided` | 未开始：无独立运行态视图（门禁工作台仅散见面板，`docs/03` P11）；`event.subscribe` 待 E3-D4 决策（附录 3 ③） | E2-D2 | TC-016、TC-131 |
| Attempt 历史与详情 | PRD-DEV-003 | P14 | `attempt.get`、`attempt.list`（未入面）；事件 `attempt.state.changed` | 未开始：命令未入面，无详情页 | E3-D3 | TC-013 |
| Employee Session：按 Employee+Project+WI 隔离、按需创建/复用、受控共享白名单 | PRD-SES-001/003 | P13/P14 | `employeeSession.get`、`employeeSession.list`（未入面）；事件 `employee_session.state.changed` | 未开始：命令未入面 | E3-D3 | TC-013 |
| Host Session Binding：CLI fingerprint、Adapter/协议版本、Host Session ID、cwd、能力快照；Host ID 不跨 CLI 复用 | PRD-SES-002 | P13/P14 | `hostSessionBinding.get`、`hostSessionBinding.list`（未入面）；事件 `host_session.binding.changed` | 未开始：命令未入面 | E3-D3 | TC-013 |
| 员工活动面板：公开状态/工具/文件/命令事件与产物摘要；不展示私有推理 | PRD-OBS-002；NFR-PRIV-001 | P13 | `employeeSession.list/get`、`hostSessionBinding.list`、`attempt.list`（未入面）；`permission.resolve` 注册落点 E3-D4（本面板复用，不重复注册）；事件 `agent.activity`、`employee.lease.changed` | 未开始：无面板；隐私 allowlist 边界随 TC-038 复核 | E3-D3；E5-D4 隐私回归 | TC-124、TC-038 |

### 3.5 D5 任务分配与分发

| 能力 | 需求编号 | 页面 | 命令 / 事件 | 现状 | 归属迭代 | 验证场景 |
|---|---|---|---|---|---|---|
| Ready 节点/任务才可建 Prepared Assignment；Prepared 可改 Employee/CLI/工作区/权限；不建会话 | PRD-ASG-001；PRD-SES-003 | P12 | `task.prepareAssignment`（未入面，附录 3 ③ 待 E1-D5 决策）、`assignment.get`（未入面，附录 3 ①-E2-D3）；`cli.list`（在面）；事件 `assignment.prepared` | 未开始：分配面板无真实页；Prepared 创建命令归属待 E1-D5 决策，`assignment.get` 随面板落地 | E1-D5 决策；E2-D3 落地 | TC-011、TC-123 |
| Preflight/Start 锁定后不可原地覆盖；锁定同事务建 Attempt、租约、Outbox | PRD-ASG-002 | P12 | `task.preflight`、`task.start`（未入面，附录 3 ③）；事件 `assignment.locked`、`attempt.started` | 未开始 | E1-D5 决策；E2-D3 | TC-012 |
| 任务输入封装（目标/摘要/Artifact refs/限制/验收/输出 Schema/Workspace）；幂等键；结果未知 `dispatch_unknown` 不盲重发 | PRD-DSP-001/002；NFR-REL-002 | P12/P14 | `execution.dispatchPrompt`（在面）；事件 `outbox.dispatch.unknown` | 部分：派发命令在面；输入封装完备度与 unknown 路径 UI 待核实 | E2-D3 | TC-026 |
| 并行节点同员工提示队列化；调度租约阻止同时前台写 | PRD-PLAN-002 | P02/P12 | —（租约后端约束） | **约束项（不计入四档计数）**：提示与租约拦截在向导/分配面板的可见性待核实 | E1-D3 / E2-D3 | TC-010 |

### 3.6 D6 产物与交接

| 能力 | 需求编号 | 页面 | 命令 / 事件 | 现状 | 归属迭代 | 验证场景 |
|---|---|---|---|---|---|---|
| Artifact：URI、SHA-256、内容类型、大小、版本、来源、访问/保留策略；溯源到 WI/Run/Task/Employee/CLI/Attempt/Handoff | PRD-ART-001 | P16 | `artifact.list`、`artifact.get`、`artifact.register`、`artifact.open`（在面）；事件 `artifact.created` | 部分：ArtifactsEventsPage 已渲染；`artifact.open` 跨平台唤起与三态错误（hash_mismatch/missing/external）在 E1 修复；溯源链路字段待核实 | E1 | TC-018 |
| Handoff：摘要、决策、待确认问题、行动项、Artifact refs、目标执行单元、有效期；接受/消费 | PRD-HO-001 | P16 | `handoff.list`、`handoff.get`、`handoff.accept`、`handoff.consume`（在面）；`handoff.create`（契约未声明，E2-D4b additive 新增；不在当前 78 差值内）；事件 `handoff.created/state.changed` | 部分：列表/接受/消费在面；创建命令随 E2-D4b 新增 | E2-D4b | TC-018 |

### 3.7 D7 缺陷与返工

| 能力 | 需求编号 | 页面 | 命令 / 事件 | 现状 | 归属迭代 | 验证场景 |
|---|---|---|---|---|---|---|
| QA 以 commit/Artifact 基线测试，输出报告与结构化缺陷；缺陷关联 QA Node Task、基线、证据、严重级、目标 Dev Task | PRD-QA-001/002 | P21 | `defect.create`、`defect.get`、`defect.list`、`defect.triage`（在面）；`defect.update`（契约未声明，E2-D4b additive 新增；不在当前 78 差值内）；事件 `defect.created/state.changed` | 部分：DefectsReworkPage 已渲染；严重度当前为自由文本录入（`DefectsReworkPage.tsx:354–367`，旁证 `docs/03` P21）；**QA Node Task 由现有 `developmentTask.createBatch` 复用、Attempt/Assignment 由 `task.prepareAssignment` 复用，契约无 `attempt.create`/`assignment.create`/QA 节点创建命令，本轮不暗示新增创建命令**；缺陷编辑在 E2-D4b 闭环 | E2-D4b | TC-019 |
| Rework Cycle 状态机：不回写/删除原始 Attempt；每轮新 Node Task 与 Attempt | PRD-REWORK-001 | P21 | `rework.createCycle`、`rework.list`、`rework.get`、`rework.transition`（在面）；事件 `rework.cycle.created/state.changed` | 部分：最小闭环在面；指派/修复 attempt/自动 QA 重测在 E2-D4b 落地（复用现有命令，无新创建 method） | E2-D4b | TC-020 |
| 多轮与超限：`max_rework_rounds`（默认 3）超限 Escalated；修复后 QA 对新 commit 重测，不复用旧通过结果 | PRD-REWORK-002/003 | P21 | `rework.transition`（在面）；超限人工动作（继续返工/接受风险/关闭为非缺陷） | 部分：`closed` 需 fix/retest 同 commit 证据路径在 E2-D4b 打通；超限升级 UI 待核实 | E2-D4b | TC-021、TC-119 |

### 3.8 D8 研发迭代与开发任务

| 能力 | 需求编号 | 页面 | 命令 / 事件 | 现状 | 归属迭代 | 验证场景 |
|---|---|---|---|---|---|---|
| Project Iteration：目标、范围、起止时间、退出标准、状态；编辑产生版本；运行中 Task 用锁定快照 | PRD-DEV-001 | P18 | `iteration.list`、`iteration.get`、`iteration.create`、`iteration.transition`（在面）；`iteration.update`（未入面，附录 3 ①-E1）；事件 `iteration.created/state.changed` | 部分：IterationPlanPage 已渲染；编辑命令与退出条件检查（未关闭 Task/未处理 Defect/未完成 QA/未过集成）待核实 | E1-D1 | TC-116 |
| Development Task 拆分：描述/范围/非目标/优先级/岗位要求/依赖/验收/估点/Artifact 输入；独立 ID、Revision、状态、依赖、建议执行者、Assignment/Attempt 历史 | PRD-DEV-002/003 | P19 | `developmentTask.list`、`developmentTask.get`、`developmentTask.createBatch`（在面）；`developmentTask.update`（未入面，附录 3 ①-E1）；事件 `development_task.created/state.changed` | 部分：看板在 IterationPlanPage 内；任务详情字段（依赖图/输入输出 Artifact/分配历史/Commit/测试结果）待核实 | E1-D1 | TC-117 |
| 领取/认领只产生 Claim；实际 Employee/CLI 在 Prepared 确定，不写回员工档案 | PRD-DEV-004 | P19 | `developmentTask.claim`、`developmentTask.releaseClaim`、`developmentTask.transition`（在面）；事件 `development_task.claim.changed` | 部分：Claim 状态机在面；任务 ID/迭代 ID/员工 ID 当前手填裸 ID（`IterationPlanPage.tsx:79–90`，旁证 `docs/03` P19）；改派不改变历史 Claim/Assignment/Attempt 的边界 UI 待核实 | E1-D1 | TC-117 |
| 任务完成提交代码/文档 Artifact、commit hash、实现摘要、自测结果、未解决问题 | PRD-DEV-005 | P19 | —（完成证据绑定） | 待核实：完成证据字段在任务详情的呈现与校验 | E1-D1 | TC-017 |

### 3.9 D9 项目与仓库 / 工作区

| 能力 | 需求编号 | 页面 | 命令 / 事件 | 现状 | 归属迭代 | 验证场景 |
|---|---|---|---|---|---|---|
| Project 创建/编辑：名称、根目录、默认分支、状态、授权根目录；归档不删历史/Artifact/Session | PRD-PROJ-001 | P17 | `project.create`、`project.get`、`project.list`、`project.update`（未入面，附录 3 ①-E4-D1）；事件 `project.created` | 未开始：`projects` 路由兜底 WorkbenchPage（B10） | E4-D1 | TC-111 |
| Repository 关联：规范路径、默认分支、远端 URL（可选）、Git 状态、最近扫描 Commit；路径合法性/越权拦截 | PRD-PROJ-002 | P17 | `repository.add`、`repository.list`、`repository.get`（在面）；`repository.scan`（未入面，附录 3 ①-E4-D1）；事件 `repository.changed/scanned` | 部分：仓库登记在 WorkspacesPage；扫描命令与详情状态待核实 | E4-D1 | TC-111 |
| 并行写任务独立 Worktree + Branch；不支持 Worktree 时阻止并行写或显式串行共享锁；Worktree 创建失败显式原因 | PRD-DEV-006；`docs/03:867–871` | P20 | `workspace.list`、`workspace.get`、`workspace.create`、`workspace.capture`、`workspace.remove`（在面但页面未调用，`docs/03` P20）；事件 `workspace.created/state.changed/operation.changed` | 部分：WorkspacesPage 已渲染；命令在面但页面未接入；失败原因展示与串行锁边界待核实 | E1-D1（游标/过滤） | TC-017、TC-118 |
| 集成任务：分支/冲突/合并策略/集成测试预览；默认不自动 push；Push/部署单独确认 | PRD-DEV-007 | P20 | `integration.preview`、`integration.execute`、`integration.get`（未入面，附录 3 ②-N3） | 未开始（后置 N3）：本轮不做，登记 backlog | 本轮不做（V1.0 后候选） | TC-118 |

### 3.10 D10 通知与人工干预（审批 / 权限）

| 能力 | 需求编号 | 页面 | 命令 / 事件 | 现状 | 归属迭代 | 验证场景 |
|---|---|---|---|---|---|---|
| 持久化应用内通知：权限请求/审批待办/执行失败中断/Dispatch Unknown/返工升级/等待人工/最终验收；源必须是已提交领域事件 | PRD-NOT-001 | P23 | `notification.list`、`notification.get`、`notification.unreadCount`（未入面，附录 3 ①-E3）；事件 `notification.created` | 未开始：无收件箱页；投影器与后端落地度待 E3-D1 核实 | E3-D1/D2 | TC-046 |
| 稳定 dedupe_key；重复事件/补拉/重启不重复建条目；列表/未读数/已读/关闭归档/类别过滤；操作不改业务状态 | PRD-NOT-002；NFR-OBS-003 | P23 | `notification.markRead`、`notification.dismiss`、`notification.updatePreferences`（未入面，附录 3 ①-E3）；事件 `notification.state.changed/preferences.changed` | 未开始；p95 ≤1s 时效按 NOT-001 §7 本机实测 | E3-D1/D2 | TC-046、TC-127 |
| 类别级应用内 / OS 偏好；OS 尽力投递；权限拒绝/不支持/Desktop 未运行时保留应用内并显示投递状态 | PRD-NOT-003 | P23 | `notification.updatePreferences`（未入面）；OS 适配器后置（O3） | 未开始：偏好本地存盘 E3-D2；OS 投递后置 | E3-D2 | TC-046 |
| 人工审批：Human Task/Approval 不分配 CLI、不建 Employee Session；通过/拒绝 | PRD-APR-001 | P22/P23 | `approval.list`、`approval.get`、`approval.decide`（未入面，附录 3 ①-E3）；事件 `approval.requested/decided/state.changed` | 未开始 | E3-D4 | TC-023 |
| 权限请求 resolve | PRD-ASG 边界；FR-ACP-004 | P13/P22 | `permission.resolve`（未入面，附录 3 ①-E3）；事件 `permission.requested/resolved` | 未开始 | E3-D4 | TC-023 |
| 运行队列七态：Ready/Busy/Workspace Busy/Waiting Input/Approval Pending/Interrupted/Dispatch Unknown；阻塞原因与可选动作；未确认停止不释放 Lease；人工操作留审计 | `docs/03:881–885`；PRD-DSP-002 | P22 | `scheduler.queue`、`task.cancel`、`workflowRun.cancel`、`approval.list/get/decide`、`permission.resolve`（未入面；`scheduler.queue` 附录 3 ③ 待 E3-D5 决策）；事件 `employee.lease.changed`、`outbox.dispatch.unknown` | 未开始：`run-queue` 路由兜底 WorkbenchPage（B10） | E3-D4/D5 | TC-125、TC-129 |
| 崩溃恢复：重启重建 Runtime、重探 Host、Running/Interrupted/DispatchUnknown 区分；Cancel 是请求非事实 | PRD-REC-001/002/003/004 | P15 | `task.resume`、`task.retry`、`task.reassign`（未入面，附录 3 ③ 待 E2-D4a 决策）；`attempt.get`、`employeeSession.get`、`hostSessionBinding.list`（未入面，附录 3 ①-E3-D3，回读随活动/详情面板）；事件 `attempt.interrupted`、`recovery.completed` | 未开始；恢复边界书面化在 E2-D4a，故障注入复核 E5-D1 | E2-D4a（恢复动作）；E3-D3（Session/Attempt 回读）；E5-D1 | TC-025 |

### 3.11 D11 更新与设置

| 能力 | 需求编号 | 页面 | 命令 / 事件 | 现状 | 归属迭代 | 验证场景 |
|---|---|---|---|---|---|---|
| 更新状态/检查/下载/取消/应用/回滚/策略；更新事件（检查/可用/进度/就绪/阻断/激活/回滚/错误） | UPD-001（`docs/48` §6.1/6.2） | 设置页（原型 `maestro_v3_2_prototype.html:170`） | `update.getStatus/check/download/cancelDownload/apply/rollback/setPolicy`、`content.reload`（契约未声明，E4 additive 新增；不在当前 78 差值内） | 未开始：更新器 CLI 与本机源/校验器已就绪（c933a624、0dc489cd），IPC/设置页/事件未接入 | E4-D2/D3 | 随 U1；新场景按七要素补挂 |
| `ui.ready` 首帧上报；看门狗判定 JS 崩溃白屏 | `docs/48` §10.8.8/§11 | 设置页 / 壳 | 壳侧上报通道 | **约束项（不计入四档计数）**：壳侧上报通道，非用户可见业务能力 | E4-D2 | 随 U3 |
| 扫描策略、执行与会话策略设置项 | 原型 settings 页 | 设置页 | —（本地偏好） | 未开始：`settings` 路由兜底 WorkbenchPage（B10） | E4-D3 | 待核实 |

### 3.12 D12 诊断与发布

| 能力 | 需求编号 | 页面 | 命令 / 事件 | 现状 | 归属迭代 | 验证场景 |
|---|---|---|---|---|---|---|
| 诊断导出：版本/daemon 状态/CLI 脱敏/Adapter 版本/Run-Node-Attempt IDs/错误码/脱敏事件；不含 Token/密钥/私有推理/未授权源码 | FR-EXPORT-001；`docs/16:35` §6 | 诊断页 | `diagnostics.export`（未入面，附录 3 ①-E5） | 部分：DiagnosticsPage 有 DB/事件探针；导出命令未入面 | E5-D3 | TC-087 |
| 备份与恢复；Artifact/Checkpoint 入备份 manifest；恢复先 DB 后 hash；Worktree 缺失标 `workspace_missing` | NFR-REL-001；`docs/16:32` §5 | 诊断/发布域 | `db.backup`、`db.restore`、`db.getStatus`、`db.migrate`（在面） | 部分：命令在面；真机演练与 manifest/hash 校验在 E5-D2 | E5-D2 | TC-035 |
| SBOM / 许可证 / NOTICE；依赖白名单复核 | NFR-MAINT-001；`docs/16:38` §7 | 发布域 | `scripts/check_licenses.py` | 部分：NOTICE 表述待订正；E5-D4 复核 | E5-D4 | TC-045 |
| 事件追加持久化、游标补拉、去重、correlation/causation 链 | PRD-EVT-001；NFR-OBS-001 | P16 | `event.replay`（在面）；`event.subscribe`（未入面，附录 3 ③） | 部分：`event.replay` 在面；补拉/重复/一致性断言随 TC-024 | E3-D1 | TC-024 |
| 执行 Journal 三层与项目沉淀族（P24–P29） | FR-LOG-001/002、FR-ASSET-001、FR-ISSUE-001、FR-DECISION-001、FR-KNOWLEDGE-001、FR-CONTEXT-001、FR-UI-LOG-001 | P24/P25/P26/P27/P28/P29 | `executionLog.append/get`、`projectArtifact.*`、`projectIssue.*`、`projectDecision.*`、`knowledge.*`、`contextPack.*`（未入面，附录 3 ②-N2） | 未开始（后置 N2/I2.0）：本轮不建页面与命令 | 本轮不做 | TC-070、TC-076、TC-078、TC-079、TC-081、TC-120、TC-126、TC-082、TC-084 |

### 3.13 矩阵计数（首轮判定基线，E1-D5 / E5-D5 回填复核）

| 档位 | 行数 | 口径 |
|---|---|---|
| 已交付 | 1 | 命令在面且真实页面承载（P06 工作流库，§3.3） |
| 部分 / 待核实 | 33 | 有真实页面或在面命令但能力不全；其中 29 条直接判为部分、4 条标「待核实」并入本档（§3.1 扫描批次、§3.2 Revision、§3.3 岗位-工作流联动、§3.8 完成证据字段），复核后上调/下调 |
| 仅后端 / 未入面 | 1 | 契约已声明未入面，后端落地度待核实（§3.1 CLI 详情族） |
| 未开始（本轮） | 20 | 无命令无真实页面（兜底 WorkbenchPage）或命令未入面且无面板 |
| 后置 N2/N3（不计入本轮） | 2 | §3.9 集成任务、§3.12 沉淀族 P24–P29；单列附录 2 |
| **合计** | **57** | 同一用户可见能力跨页面只计一次；后置项不计入本轮四档 |
| 约束 / 壳侧项（单列不计档） | 3 | 纯边界约束或壳侧上报通道、无用户可见业务能力与命令承载：§3.1 扫描不创建资产、§3.5 并行租约约束、§3.11 `ui.ready` 上报通道 |

> 计数规则：① 按能力行计，以 §3.1–3.12 表格行为单位，同一能力跨页面只计一次，不重复计；② 「待核实」行暂并入部分/待核实，不默认已交付；③ 后置 N2/N3 项不计入本轮缺口；④ 约束/壳侧项（上表 3 行）单列，不进入四档计数；⑤ 每迭代收口按 §6.1 回填「未开始/仅后端 → 部分/已交付」的实际增量与行号；E5-D5 复核后本表为最终基线。计数为 2026-12-24 签署前逐行复核值：以 §3.1–3.12 表格行逐行清点为 60 行 = 已交付 1 + 部分 29 + 待核实 4 + 仅后端 1 + 未开始 20 + 后置 2 + 约束 3，按规则②把 4 条待核实并入后得 33/20；后续轮次按实际改动重数。

---

## 4. 用户操作便捷性规划（主线 B）

> 体验基准：`maestro_v3_2_prototype.html`（P00–P16，含五步向导、全局搜索框、导航计数徽标、Modal/Toast、表格与卡片）与 `maestro_v3_3_supplemental_pages.html`（P17–P29，含统计卡、筛选标签、批量已读/关闭、偏好表、游标时间线、Context Pack 检查器）。原型为静态 mock，改造项必须落到真实切片并由真机验收；步数基线在 E1 切片内录屏实测留痕，未实测前不写历史基线数值。

### 4.1 度量口径（可判定）

| 指标 | 定义 | 本轮目标 | 测量方式 |
|---|---|---|---|
| 关键链路操作步数 | 从进入页面到完成目标动作的点击/按键次数（不含等待加载） | 新建需求 ≤ 5 步（对齐向导 5 步，`docs/03:585–591`）；领取任务 ≤ 3 步；审批/权限处理 ≤ 2 步；分配节点 ≤ 4 步 | E1 起在真机录屏逐链路计数；基线值记入 `evidence/`，超限进风险台账 |
| 状态齐备度 | 页面/弹窗具备九态（Initial Loading / Refreshing / Empty / Error-Retry / Permission Denied / Conflict-Version Mismatch / Offline-Daemon Disconnected / Partial Data / Disabled-Unsupported）的比例（`docs/03:897`） | 本轮新增/改造页面 100% 具备九态；既有页面在对应切片内补齐缺失态 | 切片验收按状态清单逐项勾选；AX/探针场景留证 |
| 表单即时校验 | 必填/格式/冲突字段在失焦或提交前给出可读错误，不直出底层 DB 文案 | 向导与资产编辑器字段级即时校验；版本冲突返回 `VERSION_CONFLICT` 可读提示 | 真机正负两条路径；错误文案不暴露 FK constraint（TD-09，附录 4.5） |
| 键盘可达 | 焦点顺序合理、Tab 可达、弹窗 Esc 关闭、图标 aria-hidden | 新组件过键盘导航与 AX dump 复核（`docs/24:102`、`docs/28:36`） | harness keystroke + AX 属性读取 |
| 批量操作占比 | 列表类页面支持多选批量动作的比例 | 通知收件箱支持批量已读/关闭/归档；其余列表本轮至少支持批量选择与刷新 | 真机多选动作留证 |
| 搜索覆盖 | 全局搜索/命令面板可命中的实体类别 | 覆盖 Work Item / Team / Workflow / Employee / Project / Task / Artifact 七类；回车深链到详情 | 真机逐类关键字命中验证 |

### 4.2 跨切面改造项（B-C）

| ID | 改造项 | 现状证据 | 可度量目标 | 切片落点 | 验收方式（可勾选） |
|---|---|---|---|---|---|
| B-C1 | 全局搜索 / 命令面板 | 顶栏已有搜索框（`src/src/app/App.tsx:795–801`，占位「搜索需求、团队、工作流、员工…」），当前仅导航过滤；原型 `#search` 同占位（`maestro_v3_2_prototype.html:26,171`） | 命令面板（`⌘K` / `Ctrl-K` 唤起）：七类实体检索 + 常用动作（新建需求、刷新、打开收件箱、诊断）；回车深链；无结果有空态 | **切片增量**：E1-D1 打通实体检索数据源；**收口检查项**：E3-D5 面板骨架。**后置原因**：面板骨架依赖 P13/P14/P23 等多页面路由与命令面先就绪，骨架不能在骨架页面上演示 | 真机输入关键字命中 ≥3 类实体；回车进入正确详情页；`⌘K` 可唤起/关闭；空结果有空态文案 |
| B-C2 | 通知徽标与最近访问 | 导航无未读徽标；原型导航 `<small>` 计数（`maestro_v3_2_prototype.html:13–14`）；v3.3 收件箱未读统计（`maestro_v3_3_supplemental_pages.html:12`） | 导航「运行队列/收件箱」入口显示未读徽标，随 `notification.unreadCount` 更新；最近访问列表保留最近打开的 WI/Run/Task | **切片增量**：E3-D2 徽标；**收口检查项**：最近访问 E5-D4。**后置原因**：最近访问索引依赖各详情页深链与返回栈（B-C8）先落地，页面未成型前无可记录的访问入口 | 真机制造未读通知后徽标出现；已读/归档后徽标消除；最近访问顺序正确 |
| B-C3 | 表格密度 / 分页 / 批量选择 | 业务列表 `pagination={false}`（`WorkItemsPage.tsx:699,797`、`IterationPlanPage.tsx:482,570`、`TeamLibraryPage.tsx:385`）；仅诊断页 3 处开关式 Checkbox（`DiagnosticsPage.tsx:276/351/684`），业务列表无多选；部分列表分页游标固定 null（T3/T6/T11） | 列表统一 cursor 分页 + 页大小可选；密度切换（紧凑/默认）；多选框支持批量动作；长列表不在浏览器端一次加载（`docs/24:109`） | **切片增量**：E1-D1 分页/密度骨架；E3-D2 通知批量 | 真机翻页返回正确条数；多选后批量动作生效；大列表不分页一次性加载的反例不出现 |
| B-C4 | 九态齐备（空/错/载/离线/权限/冲突/部分/禁用） | `docs/03:897` 规定九态；既有页面空态多为空白表格，错误以 `message.error` 弹条呈现、无字段级错误与重试入口，无骨架屏（首轮审核实测）；诊断页有探针 | 每个新页面/弹窗齐备九态；错误态落到对应卡片/字段并可重试；离线/daemon 断开有独立提示；版本冲突有可读提示；异步区块有加载占位、按钮禁用防重复提交 | **随业务切片落地**；**收口检查项**：E5-D4 复核。**后置原因**：九态无独立后端依赖，但必须逐页在页面成型后核对；无法在命令注册阶段演示 | 按 §4.1 状态清单逐态勾选；断线/权限拒绝/冲突各有一条真机或探针留证 |
| B-C5 | 表单即时校验 + 未保存离开守卫 | 当前仅提交时校验标题非空；ID/JSON/成员/角色提交前不校验；无脏状态与路由离开拦截（首轮审核实测）；原型向导 `readWizardStep` 抛错拦截（`maestro_v3_2_prototype.html:127,128`） | 字段失焦/输入即校验必填、格式、引用存在性；草稿有未保存修改时离开/切换路由弹确认且可恢复；资产草稿版本冲突提示乐观并发错误 | **切片增量**：E1-D3 向导、E1-D4 团队/工作流编辑器、E1-D4b 员工/岗位表单 | 真机：必填留空即时报错；未保存离开被拦截；陈旧版本提交被拒并提示冲突；已填内容可恢复 |
| B-C6 | 键盘可达与固定快捷键 | 现状仅 `Alt+←/→` 前进后退（`App.tsx:634–644`），页面无 `onKeyDown`、无命令面板；`docs/24:102` 键盘可操作/焦点可见；`docs/28:36` 真实 Tab 序列与 UIA 验证 | 列表↑↓选择、回车打开、Esc 关弹窗/抽屉；`⌘K` 面板；焦点顺序符合视觉顺序；图标 aria-hidden | **随业务切片补焦点/Esc**；**收口检查项**：E5-D4 AX/键盘回归。**后置原因**：AX/键盘 harness 需在多页面成型后统一跑 Tab 序列与 UIA dump，单页切片内回归口径不全 | harness Tab 序列遍历；Esc 关闭弹窗；AX dump 无缺 name 的可点控件 |
| B-C7 | 默认值与智能填充 | 原型分配面板默认选中 `candidates[0]`（`maestro_v3_2_prototype.html:123,155`）；向导可继承上次选择 | 向导：工作流/团队默认上次选择；节点执行人默认 Plan 成员或合格首名；项目/目录默认填充；不可执行 CLI 不出现在候选 | **切片增量**：E1-D3 向导、E2-D3 分配面板 | 真机新建需求时默认值正确；并行冲突/不合格成员被拦截提示 |
| B-C8 | 深链 / 返回栈 / 面包屑 | 路由仅一级，列表行/详情无可分享链接，返回栈依赖浏览器历史（首轮审核实测）；顶栏面包屑 `#crumb`（`maestro_v3_2_prototype.html:26`）；前端为自研路由 `useRoute`（`navigation/router.ts`） | 详情/面板可深链（路由携带对象 ID）；返回不丢失列表筛选与滚动位置；面包屑可回上级 | **切片增量**：E2-D2、E3-D3 | 真机复制详情路由可直达；返回后筛选/滚动保留；面包屑层级正确 |
| B-C10 | 引用选择器（替代手填裸 ID） | 迭代/团队/缺陷等页面手填需求 ID、迭代 ID、员工 ID、任务 ID（`IterationPlanPage.tsx:79–90`、`TeamLibraryPage.tsx:175–176`；首轮审核实测）；原型分配/向导均为下拉选合格候选（`maestro_v3_2_prototype.html:123,155`） | 所有外键为可搜索选择器，只列出合格候选；不允许手填裸 ID；选择器回显名称而非 ID | **切片增量**：E1-D3 向导、E1-D4 团队/工作流表单、E1-D4b 员工/岗位表单 | 真机逐表单核对无裸 ID 输入；候选仅含合格对象；非法引用即时校验拦截 |
| B-C9 | 步数基线与走查 | 无历史步数记录（待实测） | 五条关键链路基线在 E1 录屏计数；目标值见 §4.1；超限链路进切片改造 | **收口检查项**：E1-D1 起每迭代收口记录。**后置原因**：步数必须在主流程页面可演示后实测录屏，骨架阶段无可计步的完整链路，基线值不预设 | 每迭代 `evidence/` 留存步数记录；收口对照目标值 |

### 4.3 逐页面改造项（B-P）

| 页面 | 现状（B9/B10） | 可度量目标 | 改造项 | 切片落点 | 验收方式 |
|---|---|---|---|---|---|
| P00 启动与资源 | StartupCliPage 真实页 | 扫描中不阻塞交互（NFR-PERF-001）；筛选「全部/可执行/仅发现/待识别/不健康」（`docs/03:359`） | 筛选器；健康/启用/加路径入口（随 E1-D5 命令）；空态/扫描中态 | E1-D5 | 真机筛选结果正确；不可执行客户端不显示为可分配；扫描中可操作主窗口 |
| P01 需求工作台 | WorkItemsPage 部分 | 计数卡四类可见；列表分页/密度；最近访问 | 计数卡；分页密度（B-C3）；最近访问（B-C2 收口检查项） | E1-D1 | 真机计数与列表一致；翻页正确 |
| P02 新建需求向导 | 未实现（仅单表单） | ≤5 步；字段即时校验；默认值；离开守卫；第四步缺角色成员即时阻断 | 五步向导贯通；即时校验/守卫（B-C5）；默认值（B-C7）；外键选择器（B-C10）；预检阻断提前到配置阶段（`docs/03:593`） | E1-D3 | 真机五步走通；缺成员在第四步前阻断；未保存离开被拦截；无裸 ID 输入 |
| P03 需求详情 | 无路由，未开始 | 快照/历史 Run/产物事件可见；深链返回 | 详情命令接入；深链返回栈（B-C8） | E1-D2 | 真机详情可见快照与历史 Run；返回保留列表状态 |
| P04/P05 团队库/编辑器 | TeamLibraryPage 部分 | 编辑器主备优先级可配；成员-资格子集校验；草稿冲突提示 | 编辑器面板；即时校验（B-C5）；`team.updateDraft` 接入 | E1-D4 | 真机保存出新版本；资格越界被拒；陈旧版本冲突提示 |
| P06/P07 工作流库/编辑器 | WorkflowLibraryPage + DAG 画布 | 卡片统计字段齐全；画布节点/依赖/校验可操作；内置模板只读拦截 | 画布交互完善；发布校验错误定位到节点；内置模板编辑拦截 | E1-D4 + B-C6 | 真机采纳→编辑→发布→废弃；非法 DAG 校验失败并定位 |
| P08 员工档案 | EmployeeLibraryPage 部分 | 运行态汇总（当前任务/会话）只读可见；档案字段隔离 | 运行态字段接入；详情抽屉 | E1-D4b | 真机档案不出现 CLI/Team/Session 绑定编辑入口 |
| P09 岗位库 | RoleLibraryPage 部分 | 三方引用（工作流节点/员工资格/团队成员）一致性可见 | 引用计数与引用跳转 | E1-D4b | 真机可从岗位跳转到引用它的工作流/员工/团队 |
| P10 执行中心 | 兜底 WorkbenchPage | Run 列表 + 四类节点计数；状态筛选 | 页面新建（随 E2-D1 命令）；九态（B-C4） | E2-D1 | 真机 Run 列表与计数正确；中断/等待人工有独立标签 |
| P11 工作流执行视图 | 未开始 | 节点表 + 事件时间线；CLI/会话状态按创建后才显示 | 视图页新建（随 E2-D2 命令）；时间线游标加载 | E2-D2 | 真机节点状态/成员/CLI/会话与原型字段一致；时间线游标分页 |
| P12 节点分配面板 | 未开始 | 合格成员默认选中；CLI 候选仅可执行；Prepared/启动两态区分；锁定后不可改 | 面板新建（随 E2-D3 三步命令）；默认值（B-C7） | E2-D3 | 真机保存待启动可改；启动后锁定；不合格/占用成员被拦截 |
| P13 员工活动面板 | 未开始 | 公开事件 allowlist；不展示私有推理 | 面板新建（E3-D3 会话/绑定查询）；隐私字段复核 | E3-D3；E5-D4 | 真机事件类型与 TC-124 五类一致；无私有推理/凭证 |
| P14 任务/会话详情 | 未开始 | Assignment/Attempt/Binding 历史 + 产物/Handoff/错误证据 | 详情页新建；深链（B-C8） | E3-D3 | 真机历史不被新轮次覆盖 |
| P15 中断恢复 | 未开始 | 区分原宿主恢复 / 检查点重建；原 CLI/Host ID/能力/最后活动/检查点可见 | 面板新建（随 E2-D4a 恢复命令） | E2-D4a | 真机两条恢复路径选择正确；跨 CLI 建新 Binding/Attempt |
| P16 产物与事件 | ArtifactsEventsPage 部分 | 溯源链路可见；事件时间线游标 | 溯源字段补全；分页（B-C3） | E1-D1 | 真机 Artifact 可追溯到 WI/Run/Task/Employee/CLI/Attempt |
| P17 项目/仓库 | WorkspacesPage 部分；`projects` 兜底 | 项目列表/详情/仓库 Git 状态；路径越权拦截 | 项目页新建（E4-D1 命令）；路径合法性校验 | E4-D1 | 真机项目 CRUD；越权路径禁止保存 |
| P18 研发迭代 | IterationPlanPage 部分 | 退出条件检查可见；迭代编辑版本 | 看板完善；`iteration.update` 接入 | E1-D1 | 真机迭代任务完成率与退出条件提示正确 |
| P19 开发任务看板 | IterationPlanPage 部分；外键手填裸 ID | 七列看板（Draft/Ready/Claimed/In Progress/Review/Done/Blocked）；失败/取消/废弃走过滤器；任务详情全字段 | 看板列与详情；领取 ≤3 步；外键选择器替代手填 ID（B-C10） | E1-D1 | 真机 Claim 只产生 Claim；历史 Claim/Assignment/Attempt 不被改派覆盖；无裸 ID 输入 |
| P20 工作区/集成 | WorkspacesPage 部分 | Worktree/Branch/Base/Head/Dirty/Lease 可见；失败原因显式；安全操作二次确认 | 面板完善；集成预览后置（N3） | E1-D1 | 真机 Worktree 状态正确；创建失败显示原因；不静默回退共享目录 |
| P21 缺陷/返工 | DefectsReworkPage 部分；严重度自由文本 | 缺陷证据链；返工时间线；超限人工动作；严重度受控选择 | 随 E2-D4b 闭环；严重度下拉受控；时间线展示；外键选择器（B-C10）；QA/Attempt/Assignment 复用现有创建命令，不新增创建 method | E2-D4b | 真机一轮含真实 commit 的修复/重测/关闭；证据不足关闭被拒；严重度不可自由录入 |
| P22 运行队列 | 兜底 WorkbenchPage | 七态分组；阻塞原因；建议动作；操作留审计 | 队列页新建（E3-D5）；批量/刷新 | E3-D5 | 真机七态可见；未确认停止不释放 Lease；动作留事件 |
| P23 通知收件箱 | 未开始 | 未读/全部、类别/级别/项目过滤；单条/批量已读/关闭/归档；偏好表；跳转来源对象 | 收件箱新建；批量（B-C3）；徽标（B-C2） | E3-D1/D2 | 真机批量已读生效；关闭不改业务状态；跳转正确；偏好重启读回 |
| P24–P29 沉淀族 | 未开始（后置 N2） | 本轮不建页面；原型字段作为 I2.0 输入 | 仅在附录 2 登记缺口，不排切片 | 本轮不做 | 验收随 I2.0（N2）；本轮不要求演示 |
| 设置 / 更新页 | 兜底 WorkbenchPage | 更新状态机可见；策略开关；扫描/会话策略 | 随 E4-D3 设置页新建 | E4-D3 | 真机可见当前版本/更新状态/最近激活；策略重启读回 |
| 诊断页 | DiagnosticsPage 真实页 | 诊断导出入口；脱敏边界可见 | 随 E5-D3 导出命令 | E5-D3 | 真机导出包清单与边界一致；无敏感泄漏 |

### 4.4 便捷性切片与业务切片的挂载规则

- **切片增量**：当切片当天可演示、可留证的 B 项（标注「切片增量」），挂到对应业务切片内完成，不单独占命令/场景阈值；单切片 B 类改造 ≤ 2 项。
- **收口检查项**：当天无业务承载、依赖后续页面或后端就绪的 B 项（标注「收口检查项」），不进当天增量，列入对应迭代收口清单（E5-D4 统一复核），验收方式不变。
- 每个便捷性改造项必须在任务卡「完成定义」写清可勾选验收（§4.2/§4.3 验收方式列）；无后端证据的纯前端拟态不进入验收。
- 体验目标不降级业务门禁：步数/状态齐备度未达标不阻塞业务闭环演示，但须在迭代收口台账记录缺口与顺延切片（W6 承接）。

---

## 5. 优先级方法与容量假设

### 5.1 选题排序（评分判据与缺口驱动见附录 4.1）

三维打分（价值 V / 风险 R / 成本 C），顺序：先补阻断 V1.0 演示的闭环缺口 → 再补已声明未注册契约命令 → 再补体验与覆盖率。缺口账驱动：NEED_TASK 8 簇第一优先；READY 91 按 V1.0 范围命中度挑选。主线 A 矩阵缺口与主线 B 改造项进入同一选题池，按 V/R/C 排序，不另设优先级通道。

### 5.2 容量假设与台账规则（校准依据见附录 4.2）

| 参数 | 规则 | 依据 |
|---|---|---|
| 日产出 | 1–3 切片/天；单人单机假设 | M1–M3 与 12-23 加速记录；附录 4.2 |
| 命令注册阈值 | 单切片新注册方法 ≤ 8 个（含六处同步）；超出按附录 3 ①类顺序顺延下一可用工作日 | 附录 4.2（Q4 阈值） |
| 场景上限 | 单切片直接挂载场景 ≤ 6 个；E5 复核类 ≤ 8 个 | 上游评审 P0-2（附录 4.7） |
| 估点 | 每切片记 SP（1/2/3）；迭代收口记计划/实际 SP、顺延切片数；偏差 >30% 进风险台账 | `docs/46` §4.1；`scripts/velocity_report.py --week` |
| Spillover | 单切片超 1 天未演示记风险；超容量 Unknown 上报，不静默缩范围、不并入下一切片 | RISK-008；`docs/18` |
| 日历 | 仅计工作日：12-24、25、28、29、30、31；01-04~08；01-11~15；01-18~22；01-25~27。周末 12-26/27、01-02/03、01-09/10、01-16/17、01-23/24、01-30/31；元旦 01-01（周五）休；第 6 周 01-28~02-03 为缓冲。星期以 2026-12-24 周四起算逐日核对 | `docs/12` §6；日历实测 |
| 便捷性容量 | 单切片内 B 类改造 ≤ 2 项；超出顺延；体验项不挤占命令注册与场景阈值 | 本稿 §4.4 |
| ③类时序 | 附录 3 ③类 12 项必须先在 E1-D5 / E2-D3 / E3-D5 决策收口，决策确认后才进入对应切片注册（恢复类 task.* 注册于 E2-D4a）；决策未完成前不在切片承诺注册，可后置 N2/N3 | 本稿 R2-8；附录 4.1/4.3 |
| 外部依赖 | Host（CodeBuddy CN）不可用时，依赖真实分发的切片以 fixture 后端断言兜底并标注未真机 | M3 §12.7 AC-1；RISK-010 |

### 5.3 契约增量标准动作（七步）

1. `contracts/commands.yaml` / `events.yaml` 新增 method/event_type 并记录计数；2. `ipc.schema.json` 新增/复用 `$defs` 并同步 request/result；3. `schema.sql` 快照同步；4. 守卫计数更新 + 负向注入被拒；5. Tauri 六处同步（daemon 分发、Tauri 代理、`build.rs` manifest、`permissions/capabilities`、前端 allowlist、`generate_handler!`）；6. 版本号守卫递增，不手工指定大版本；7. 禁删/改名既有 method/event，新字段一律 Option 后向兼容。

---

## 6. 迭代序列

> E1–E5 主干主题与排序沿用 §6.1，本稿不重排；下表在主干切片上标注主线 A 矩阵缺口与主线 B 便捷性挂载。日期为计划值并标注星期；遇假期/周末顺延。命令名凡契约未定稿者标「待契约定稿」。每个切片当天可演示增量 + 真机验收动作，证据落 `evidence/<iter>/`（`gate.json` + 截图/录屏）。

### 6.1 迭代总览

> 交付原则（V2-6）：每个 P0/P1 页面切片按「**页面 + 其所需命令（≤8）+ 真机验收**」成对交付，命令注册不再单独占切片；同日多切片为**串行**（前一切片 `gate.json` 留证后再启动下一切片），B 类改造挂载在主干切片内、不单独占用命令/场景阈值。工作日口径：周末 12-26/27、01-02/03、01-09/10、01-16/17、01-23/24、01-30/31 不计，元旦 01-01（周五）不计；容量 1–3 切片/天。

| 迭代 | 主题 | 工作日窗口 | 核心交付（页面 + 命令 + 验收） | 主线 A 承接 | 主线 B 挂载 | 计划能力完整度增量（收口回填实际值） |
|---|---|---|---|---|---|---|
| E1 | 需求闭环前端 + 资产底座 + CLI 详情 | 周四 12-24 ~ 周三 12-30（6 切片；E1-D4/D4b 同日串行） | P01/P03 工作台与详情、P02 五步向导、P05/P06 团队与内置流程、P08/P09 员工与岗位、P00 CLI 详情；列表分页骨架；域内红灯前置 | §3.2 工作台/详情/向导；§3.3 资产；§3.1 CLI | B-C3 分页密度、B-C5 校验守卫、B-C7 默认值、B-C10 选择器、B-C9 步数基线 | 计划 5 项：§3.2 P01/P03、§3.2 P02 向导、§3.3 团队/岗位/员工草稿、§3.1 CLI 详情（未开始/部分 → 部分/已交付；实际行数 E1-D5 回填） |
| E2 | 执行视图 + 分配 + 中断恢复 + QA/返工闭环 | 周四 12-31 ~ 周二 01-06（5 切片；01-01 元旦、01-02/03 为周末；E2-D4a/D4b 同日串行） | P10 执行中心、P11 运行态视图、P12 分配面板、P15 中断恢复；P21 返工证据链 | §3.4 执行；§3.5 分配；§3.7 缺陷返工；§3.6 Handoff | B-C8 深链返回栈、B-P14 详情 | 计划 5 项：§3.4 P10/P11、§3.5 P12、§3.4 P15、§3.7 返工闭环（未开始 → 部分；回填） |
| E3 | 通知收件箱 + 审批/权限 + 会话活动 | 周三 01-07 ~ 周二 01-13（5 切片；01-09/10 周末） | P23 收件箱 + 徽标、P22 运行队列、P13 活动面板、P14 详情抽屉、审批/权限落地 | §3.10 通知/干预；§3.4 会话活动；§3.12 事件补拉 | B-C2 徽标、B-C3 批量、B-C1 面板骨架（收口检查项） | 计划 4 项：§3.10 P23/P22、§3.4 P13/P14（未开始 → 部分；回填） |
| E4 | 项目/仓库页 + 更新链路 + 发布准备 | 周三 01-14 ~ 周二 01-20（5 切片；01-16/17 周末） | P17 项目/仓库页；`update.*` 契约 + 迁移 0007 + 设置页 + `ui.ready` + release-runtime CI + 真机演练 | §3.9 P17；§3.11 更新与设置 | B-P 设置页、表单偏好存盘 | 计划 1 项：§3.9 P17（未开始 → 部分；回填）；更新域按 U1 另计 |
| E5 | V1.0 Release Gate 收口加固 | 周三 01-21 ~ 周二 01-27（5 切片；01-23/24 周末） | 发布文档/runbook、备份恢复、诊断导出、SBOM/许可证、隐私/性能/并发/AX 复核、RC 验收 | §3.12 诊断/备份/许可证/事件溯源 | B-C6 AX/键盘回归、B-C4 状态齐备度收口 | 复核类：不改矩阵档位；确认 E1–E4 增量已留证，回填 §3.13 最终计数 |
| 缓冲 W6 | spillover 承接 | 周三 01-28 ~ 周二 02-03（5 工作日） | 仅承接顺延切片；不新增范围；顺延依据在台账写明（容量/外部 Host/红灯） | 台账刷新遗留 | 顺延体验项 | 不产生新计划增量；顺延项在 W6 切片逐条标注来源 |

### 6.2 一日级切片表（页面 + 命令 + 验收成对交付）

> 命令列：括号内标注在面 / 未入面（附录 3）/ additive（契约未声明，按 §5.3 新增）。每切片新注册方法 ≤ 8、挂载场景 ≤ 6；同日切片串行。

| 切片 | 日期（星期） | 页面交付（P 编号） | 命令 / 事件（注册或复用） | 当天可演示增量 | 当天真机验收动作 | 挂载用例（候选） | 状态 |
|---|---|---|---|---|---|---|---|
| E1-D1 | 12-24 周四 | P01/P16/P19/P20 既有页完善；P18 迭代/P19 任务草稿编辑 | 注册 `iteration.update`、`developmentTask.update`（未入面，2）；复用在面 `workItem.list`、`artifact.list`、`developmentTask.list`、`workspace.list`；红灯 D2（root workspace `std::os::unix`）、D5（adapters unused import）清理 | 列表游标 + 过滤骨架；迭代/任务草稿编辑入口接入；B-C3 分页/密度骨架落地到既有页；红灯转绿 | 隔离空库装配多条产物/工作区/交接/返工记录，真机翻页与过滤返回正确条数；迭代/任务草稿保存回读；重启后仍在；守卫转绿 | TC-017、TC-118、TC-018、TC-117 | 待启动 |
| E1-D2 | 12-25 周五 | **P01 工作台 + P03 需求详情**（详情抽屉） | 注册 `workItem.get`、`workItem.updateDraft`、`workflowRun.get`（未入面，3）；复用 `workItem.list`、`workflowRun.list` | 工作台列表行可打开详情抽屉：内容、Workflow/Team 快照、关联 Run、最近活动；B-C8 详情返回栈 | 真机点列表行打开详情；快照与历史 Run 回读；返回不丢列表筛选；未保存草稿不丢；`projectId` 暂为硬编码（P17 前，见 E4-D1） | TC-128、TC-006、TC-110 | 待启动 |
| E1-D3 | 12-28 周一 | **P02 五步新建需求向导** | 注册 `execution.createPlan`、`execution.validatePlan`、`workItem.createRevision`（未入面，3）；复用 `role.list`、`team.list`、`workflow.list` | 五步向导（信息→工作流→团队→节点映射→预检）贯通；B-C5 即时校验/离开守卫、B-C7 默认值、B-C10 外键选择器 | 真机五步走通；缺工作流/团队/成员在对应步阻断；未保存离开被拦截且内容可恢复；无裸 ID 输入；末步固化版本与映射快照 | TC-005、TC-009、TC-010 | 待启动 |
| E1-D4 | 12-29 周二 | **P05 团队编辑器 + P06 内置流程闭环** | 注册 `team.updateDraft`、`team.deprecate`（未入面，2）；复用 `team.create`、`role.list`、`workflow.list` | 团队草稿成员/资格/主备优先级可编辑并发布新版本；内置流程采纳→编辑→发布→废弃全流程；TC-137 联动复核 | 真机改团队草稿 → 发布 v2，v1 保留；资格越界被拒；4 条内置流程采纳/发布/废弃路径正确；内置模板编辑被拒；骨架团队不出现在下拉 | TC-008、TC-121、TC-136.S05、TC-137 | 待启动 |
| E1-D4b | 12-29 周二（E1-D4 后串行） | **P08 员工档案 + P09 岗位库** | 注册 `role.updateDraft`、`employee.update`（未入面，2）；复用 `role.create`、`employee.create` | 岗位草稿编辑与三方引用跳转；员工档案草稿/启用编辑；运行态（当前任务/会话）只读汇总接入 | 真机岗位草稿保存新版本、可跳转引用它的工作流/员工/团队；员工档案不出现 CLI/Team/Session 绑定编辑入口；档案字段隔离正确 | TC-115、TC-114 | 待启动 |
| E1-D5 | 12-30 周三 | **P00 CLI 详情/健康入口**；E1 收口 | 注册 `cli.get`、`cli.healthCheck`、`cli.enable`、`cli.addPath`、`agentClient.get`（未入面，5）；③类命令 ASG/Run/集成/队列收口决策 | CLI 卡片详情（版本/健康/启用/加路径）；门禁引擎离线脚本固化；case_lint warning 归属；矩阵台账与 §3.13 计数回填 | 真机 CLI 详情/健康/启用/加路径可用；`m0_smoke.py --skip-build` exit 0；离线脚本断言 PASS（不宣称真机通过）；待评估命令决策不留空到 E5 | TC-004、TC-132…135、TC-138 | 待启动 |
| E2-D1 | 12-31 周四 | **P10 执行中心** | 注册 `workflowRun.cancel`（未入面，1）；复用 `workflowRun.list`、`workflowRun.get`（E1-D2 已注册） | Run 列表：关联 WI/Workflow/Team 版本、状态、完成率、四类计数；可打开执行详情、可取消运行 | 真机 Run 列表与计数正确；中断/等待人工有独立标签；取消动作留事件；拒绝路径明确错误 | TC-122、TC-016 | 待启动 |
| E2-D2 | 01-04 周一 | **P11 工作流执行视图（运行态 DAG/节点表）** | 注册 `task.list`、`task.get`（未入面，2）；复用 `event.replay` | 运行态节点表：节点名/Role/成员/CLI/会话状态/最近活动；事件时间线游标加载；点节点进 P14 详情 | 真机节点状态/执行者/CLI/会话与原型字段一致；时间线可翻页；中断态可见；数据来自真实命令响应 | TC-131、TC-016 | 待启动 |
| E2-D3 | 01-05 周二（E2-D2 后串行） | **P12 节点分配面板** | 注册 `task.prepareAssignment`、`task.preflight`、`task.start`（未入面，3；③类，E1-D5 决策确认后注册）、`assignment.get`（未入面，1，①类）；复用 `cli.list`、`execution.dispatchPrompt` | Ready 节点可选手动成员 + 节点级 CLI；保存待启动（Prepared 可改）/直接启动；资格不符与占用成员拦截；B-C7 候选默认值 | 真机保存待启动后仍可改；启动后锁定不可覆盖；不合格/并行占用成员被拦截提示；分配不产生 Session | TC-011、TC-012、TC-123 | 待启动 |
| E2-D4a | 01-06 周三（E2-D3 后串行） | **P15 中断恢复面板** | 注册 `task.cancel`、`task.skip`、`task.retry`、`task.resume`、`task.reassign`（未入面，5；③类，决策收口确认后注册）；复用 `workflowRun.list` | 中断/失败/DispatchUnknown 任务列表与恢复入口；区分原宿主恢复 / 检查点重建；原 CLI/Host ID/能力/最后活动/检查点可见；恢复边界书面化 | 真机重试/恢复/改派后状态与证据回读；两条恢复路径选择正确；跨 CLI 建新 Binding/Attempt；Cancel 是请求非事实 | TC-025 | 待启动 |
| E2-D4b | 01-06 周三（E2-D4a 后串行） | **P21 缺陷 / 返工闭环** | additive `handoff.create`、`defect.update`（契约未声明，2，不计入 78 差值；按 §5.3 七步新增）；复用 `defect.create/get/list/triage`、`rework.createCycle/list/get/transition`；QA Node Task 复用 `developmentTask.createBatch`、Attempt/Assignment 复用 `task.prepareAssignment`，不新增创建 method | 返工指派→修复 attempt→QA 重测→`closed` 证据校验；超限 escalated；缺陷证据链与返工时间线；严重度受控选择 | 真机缺陷分诊→返工→修复 commit→QA 新 commit 重测，两 commit 一致方可 closed；证据不足关闭被拒；严重度不可自由录入；`rework.list` 翻页正确 | TC-021、TC-119、TC-019、TC-020 | 待启动 |
| E3-D1 | 01-07 周四 | **P23 收件箱（后端 + 投影器）** | 注册 `notification.list`、`notification.get`、`notification.unreadCount`、`notification.markRead`、`notification.dismiss`、`notification.updatePreferences`（未入面，6）；事件 `notification.created/state.changed` | 投影器 + 通知表写入与双去重；保留/归档规则落库（90 天/10,000 条）；补拉/重复/一致性断言 | 真机制造失败/升级事件 → 收件箱出现；重启 daemon 不重复；重复事件 dedupe 后 1 条；超阈值归档路径后端断言 | TC-046、TC-024、TC-127 | 待启动 |
| E3-D2 | 01-08 周五 | **P23 收件箱 UI + 未读徽标** | 复用 E3-D1 已注册命令（无新注册）；B-C2 徽标、B-C3 批量已读/关闭/归档 | 收件箱列表/未读数/类别级别项目过滤；单条/批量已读/关闭/归档；偏好本地存盘；导航未读徽标 | 真机过滤正确；已读/归档不改业务状态；离线/空态正确；偏好重启读回；批量动作生效；徽标随未读更新；无多选反例 | TC-127、TC-046 | 待启动 |
| E3-D3 | 01-12 周二 | **P13 员工活动面板 + P14 任务/会话详情抽屉** | 注册 `employeeSession.get/list`、`hostSessionBinding.get/list`、`attempt.get/list`（未入面，6） | 活动面板：执行中/中断员工、当前活动、Employee/Host Session ID；详情抽屉：所属 WI/工作流/团队、成员、CLI、会话、Attempt、活动与历史 | 真机面板事件类型与 TC-124 五类一致；详情历史不被新轮次覆盖；无私有推理/凭证；跨 CLI 不复用 Host ID | TC-124、TC-013、TC-038 | 待启动 |
| E3-D4 | 01-12 周二（E3-D3 后串行） | 审批 / 权限落地（P22 跳转入口） | 注册 `approval.list`、`approval.get`、`approval.decide`、`permission.resolve`（未入面，4）；事件 `approval.requested/decided`、`permission.requested/resolved` | 审批通过/拒绝、权限请求 resolve；通知跳转处理；崩溃恢复状态核对 | 真机审批通过/拒绝后节点状态正确；权限拒绝保留 in-app 记录；Assignment 视图不产生 Session；重启后恢复/Unknown 与 TC-025 一致 | TC-023、TC-011、TC-012、TC-025 | 待启动 |
| E3-D5 | 01-13 周三 | **P22 运行队列**；E3 收口 | `scheduler.queue`（③类决策后注册或后置）；复用 `task.cancel`、`workflowRun.cancel` | 队列七态分组 + 阻塞原因 + 建议动作；通知/审批/权限全链路 Demo；`event.subscribe` 决策收口 | 真机七态可见；未确认停止不释放 Lease；动作留审计事件；冒烟 exit 0；TC-046/127 留证归档 | TC-125、TC-129、TC-023 | 待启动 |
| E4-D1 | 01-14 周四 | **P17 项目与仓库（P1）** | 注册 `project.create`、`project.get`、`project.list`、`project.update`、`repository.scan`（未入面，5）；复用 `repository.add/list/get` | 项目列表/新建/详情/归档；仓库 Git 状态与最近扫描 Commit；授权根目录可见；路径合法性/越权拦截；P01 项目选择器接入 `project.list` | 真机项目 CRUD 与回读；越权路径禁止保存；扫描状态可见；P01 不再硬编码 `project-m0` | TC-111 | 待启动 |
| E4-D2 | 01-15 周五 | 设置/更新域骨架（无独立页面） | additive `update.getStatus`、`update.check`、`update.download`（契约未声明，method 名以定稿为准）；迁移 0007 落库 | 更新状态查询命令骨架 + 事件落库；DB 迁移 0007 幂等/可回滚 | 真机 IPC 查询当前/待激活/历史；检查返回可用版本或 `up_to_date`；下载进度走事件；迁移可回滚预检 | 随 U1；新场景按七要素补挂 | 待启动 |
| E4-D3 | 01-19 周二 | **设置 / 更新页** | additive `update.apply`、`update.rollback`、`update.setPolicy`、`content.reload`；`ui.ready` 首帧上报接入看门狗 | 设置页状态机：检查/进度/就绪/重启激活/回滚入口/策略开关；红灯 D4 installer smoke 2 项 | 真机设置页可见当前版本/更新状态/最近激活；有活动 Attempt 时立即 apply 被拒；连续失败回滚 + 黑名单；JS 白屏被计失败；smoke 转绿 | 随 U1/U3 | 待启动 |
| E4-D4 | 01-19 周二（E4-D3 后串行） | 发布准备（无用户页） | —（CI/脚本域） | `release-runtime` CI job + 打包/索引/签名脚本联调 + 三类负向测试；治理资产同步（ADR-0021、docs/11 §9、docs/16 runbook、docs/23 故障处理） | CI 矩阵三平台 success；篡改包/索引/manifest 均被拒；draft 期间 `latest` 不动；四处治理文档 diff 留证 | 随 U2 | 待启动 |
| E4-D5 | 01-20 周三 | 发布准备（真机演练） | — | GH draft→publish 一版只改 UI 包；坏包自动回滚拉黑；修复版恢复提示 | 双路径判据（正式签名 / ad-hoc 未签名）各自记录；旧包→检查→下载→重启新 UI 生效；坏包回滚拉黑；修复版重新提示；记录回滚/拉黑信号 | 随 U1 | 待启动 |
| E5-D1 | 01-21 周四 | 发布文档/runbook 收口；恢复故障注入复核 | — | 文档清单逐项齐备；崩溃/生命周期恢复故障注入 | 恢复场景故障注入后状态与 E3-D4 边界一致；编码守卫通过 | TC-025 | 待启动 |
| E5-D2 | 01-26 周二 | 备份/恢复（诊断页既有） | 复用 `db.backup`、`db.restore`、`db.getStatus` | Artifact/Checkpoint 入 manifest；恢复 hash 校验；Worktree 缺失路径标记 | 干净库与脏库各备份/恢复一次成功；恢复后 hash 与 Worktree path 校验通过；TC-035.S01–S04 留证 | TC-035 | 待启动 |
| E5-D3 | 01-26 周二（E5-D2 后串行） | 诊断页导出增量 | 注册 `diagnostics.export`（未入面，1） | 脱敏诊断包导出；TC-122/124 观测性复核 | 导出包清单与 `docs/16:35` 边界一致，无 Token/密钥/私有推理；Run 列表/节点计数、活动面板数据正确；TC-087.S01–S03 留证 | TC-087、TC-122、TC-124 | 待启动 |
| E5-D4 | 01-27 周三 | 全页面体验/安全收口（检查项） | — | SBOM/许可证/NOTICE 复核；隐私宽口径回归；错误码/日志可读性；性能/并发/AX 阈值；B-C6 键盘/AX 回归；B-C4 状态齐备度收口 | `check_licenses.py` exit 0；NOTICE 与 SBOM 齐备；隐私抽样无泄漏；性能计时与 AX dump 留证；Tab 序列可达；越界/注入正负向通过 | TC-045、TC-036、TC-038 | 待启动 |
| E5-D5 | 01-27 周三（E5-D4 后串行） | V1.0 RC 验收 | — | RC Demo；门禁引擎/并发恢复 client·e2e 自动化复核迁移；全守卫回归；缺口账最终刷新；G7 判据核对；§3.13 最终计数归档 | 按 §7.3 判据逐条真机核对；主流程全链路录屏；离线脚本与 client 自动化复核留证；冒烟与全守卫回归 exit 0；缺口账归档 | TC-035、TC-087、TC-045、TC-122、TC-124 | 待启动 |

**退出条件（各迭代退出条件见 §6；补充主线 B 口径）**：主干退出条件不变；每迭代收口另核——B 类挂载项验收方式逐项勾选；步数基线/状态齐备度记录入台账；未达标项登记缺口与顺延切片（W6 承接），不静默缩范围。**能力完整度增量**：每迭代收口在 §6.1 回填「实际 N 项 + 矩阵行号」，未回填不得进入下一迭代收口演示。

---

## 7. 里程碑与版本节奏

### 7.1 版本切点与判据

| 里程碑 | 切点 | 版本建议 | 进入判据 | 主要内容 |
|---|---|---|---|---|
| 内部候选 1 | E1+E2 收口 | `0.0.2`（前置可先切 `0.0.1-beat.2`，O1 决策） | 轻量 3 步全绿；真机演示留证；冒烟 exit 0；契约计数守卫通过 | 资产/CLI/查询闭环、QA/返工闭环 |
| 内部候选 2 | E3+E4 收口 | `0.1.0` | 通知收件箱真机闭环；更新三路径通过；CI 三平台 success；治理资产同步 | 通知中心、审批/权限/分配、更新链路与打包 |
| V1.0 RC | E5 收口 | `1.0.0-rc.N` → `1.0.0` | §7.3 Gate 判据全过；安全/迁移/备份/诊断/许可证/红灯治理完成；物料齐备 | V1.0 全范围可演示闭环 |

版本号纪律：semver 预发布段纯数字；MSI `ProductVersion` 映射沿用 `deploy/windows/tauri.bundle.override.json`；最终切点由负责人按 O1 确认。

> 容量与切点解耦（R2-5）：E1、E2 内部已拆为 E1-D4/D4b、E2-D4a/D4b 同日串行切片；任一候选切点的进入判据不绑定某一个装不下的切片。E2-D4b（返工闭环）若 slip，可顺延 W6 缓冲，不阻断 `0.0.2` 切点——该切点以 E2-D4a（中断恢复）+ E1/E2 其余闭环留证为准；E2-D4b 顺延须在容量台账写明来源（§5.2 Spillover）。

### 7.2 发布链路

安装包流水线 `release.yml` 维持；运行时包流水线 E4-D4 建 `release-runtime` job；更新器联动 E4 补 IPC/事件/设置页/`ui.ready`；发布策略全量 + 本地黑名单 + fix-forward；产物校验每切点复跑并入 `evidence/`。

### 7.3 V1.0 Release Gate 判据（G1–G7，补 B 口径）

| # | 判据 | 验证方式 |
|---|---|---|
| G1 | `docs/02:14` §1 V1.0 能力在真实客户端逐条可观察（本轮范围内已实现部分） | E5-D5 真机主流程 Demo + 录屏；矩阵 §3 逐域复核 |
| G2 | 关注级事件有持久化收件箱；去重/重启不重复；保留归档策略生效 | E3 真机留证；E5-D1 复核 |
| G3 | 缺陷/返工闭环可追溯：新 generation/Attempt/新 commit，旧轮次证据不覆盖 | E2 真机留证 |
| G4 | 迁移可升级、可回滚预检；旧客户端显式拒绝不崩溃 | E5-D2 兼容矩阵 |
| G5 | 更新链路端到端演练（正常/回滚/修复）；CI 三平台打包成功 | E4-D5 演练记录 |
| G6 | 无未解释阻断性缺陷；既有红灯归零或显式标注 | E1–E4 前置修复记录；E5-D5 清单核对 |
| G7 | 发布物料齐备：安装包 + runtime 包 + SHA256 + 签名说明 + Release Notes + 已知限制 + DB migration notes + 备份恢复说明(TC-035) + 诊断包导出与脱敏边界(TC-087) + SBOM/NOTICE/许可证白名单(TC-045) + Quick Start + 故障排查 + 真实 E2E 报告 | E5-D1/D2/D3/D4 逐项核对 |
| G8（B 补充） | 本轮新增/改造页面九态齐备；关键链路步数达 §4.1 目标；键盘可达与 AX dump 复核通过；批量/搜索/徽标改造项验收勾选 | E5-D4 复核记录；§11.3 体验度量台账 |

---

## 8. 质量门禁与验收

| 维度 | 基线 | 本轮演进 | 门禁动作 | 依据 |
|---|---|---|---|---|
| 自动化客户端用例 | client 层 32 场景未固化；演示脚本 + harness AX/keystroke | 演示脚本沉淀可重跑 client 场景；门禁离线场景 E1-D5 固化，其余 E5-D5 分批迁移；新能力挂七要素场景 | 切片验收含 harness 步骤；迭代收口跑 client 回归 | `docs/47` §3.2/§3.4；`docs/15` §1 |
| 契约守卫 | additive-only 计数守卫 | 按 §5.3 七步同步；禁删/改名；版本号守卫递增 | 每次升版跑契约 + schema + 编码三守卫 | §5.3 |
| 性能 | 扫描不阻塞主窗口；查询 p95<200ms（NFR-PERF-002）；无量化基线记录 | 冷启动首屏、查询 p95、长任务 UI 响应留计时基线；超限进风险登记 | E5-D4 性能回归留证 | TC-001；`docs/02:137–138` |
| 可访问性 | AX name 纯文本、图标 aria-hidden 既有教训 | 新页面/组件过 AX dump 与键盘导航复核 | E5-D4；新增组件测试锁定 | M3 §8.3；`docs/28`；`docs/24:102` |
| 签名与更新通道 | macOS ad-hoc / Windows 未签名；更新器本机源验证 | 推进正式签名采购；https + loopback 明文白名单；黑名单/fix-forward 保留；ad-hoc 仅内部分发标注 | 未签名包发布说明显式标注；更新包负向测试必过 | `docs/48` §8/§10.2/§15 |
| 迁移兼容 | 0001–0006 幂等；后置 FK 检查改基线对比；单向升级 | expand-contract；回滚前 schema 预检；旧客户端显式只读拒绝；脏库升级用例保留；备份/恢复真机演练 | E5-D2 兼容矩阵；新迁移幂等/可回滚/带版本 | `docs/48` §9 |
| 安全与隐私 | 路径/命令/越界、秘密脱敏、allowlist 有需求与用例 | 切片级复核 TC-036/038；更新 notes/通知 payload/诊断包/Artifact 元数据统一隐私审查；凭证不落 DB/日志 | E5-D4 安全回归；秘密进入日志即阻断 | `docs/11` §3/§4/§7/§8；TC-036/038 |
| 文档与知识沉淀 | 三处更新（PLAN-001/CHANGELOG/迭代记录）；MANIFEST schema 漂移待订正 | 每迭代收口刷新缺口账；E5 订正 MANIFEST/09/校验和；I2.0 沉淀体系本轮不建 | 编码守卫 `test_doc_encoding.py`；SHA256SUMS 全匹配 | `docs/13` §3；`docs/48` §15；`docs/38`（后置） |
| 体验门禁（B 补充） | 无显式体验验收口径 | 九态清单、步数记录、键盘/AX、批量/搜索验收随切片勾选 | 未达标项进台账顺延；G8 收口核对 | §4；`docs/03:897` |

---

## 9. 技术债与遗留承接

### 9.1 M3 §5 遗留逐条承接（T1–T15）

T1 `handoff.create` 未声明/未注册 → E2-D4b；T2 `artifact.open` 不调 OS 打开 → E1 行为修复；T3 `artifact.list` 无分页/范围过滤 → E1-D1；T4 工作区仅 `git_worktree` → 本轮不做（N3）；T5 集成/合并未实现 → 本轮不做（N3）；T6 `workspace.list` 游标固定 null → E1-D1；T7 租约最小流转 → 本轮不做（N3）；T8 `repository.scan` 未注册 → E4-D1；T9 QA Node Task 复用 `developmentTask.createBatch`、Attempt/Assignment 复用 `task.prepareAssignment`，契约无对应创建 method；`defect.update`（additive）→ E2-D4b；T10 `closed` 同 commit 证据路径 → E2-D4b；T11 `rework.list` 分页/过滤 → E1-D1；T12 返工指派/修复 attempt/自动 QA 重测 → E2-D4b；T13 lease 超期自动回收 → 本轮不做（N3）；T14 `developmentTask.update`/`iteration.update` 未注册 → E1-D1；T15 `task_artifacts` 绑定命令待评估 → E1-D5 按判据决策。

### 9.2 Unreleased 未做项（U1–U5）

U1 `update.*` IPC 与事件 → E4-D2/D3；U2 `release-runtime` CI job → E4-D4；U3 `ui.ready` 白屏判定 → E4-D2；U4 正式签名 → E4 决策/E5 落地（O2）；U5 迁移 0006 占用已消解，更新三表改 0007。

### 9.3 既有红灯前置搬移（D1–D6；承接见下表）

D1 supervisor_live 3 项 lock → E2-D3；D2 root workspace Windows 编译 → E1-D1；D3 cargo-lock 失配 → E1-D3；D4 installer smoke 2 项 → E4-D3；D5 adapters unused import → E1-D1；D6 SHA256SUMS tasks.yaml 失配 → E1-D3。E5 仅残留核对与发布说明标注。

### 9.4 内置工作流未接 UI 与用例承接（C1–C10）

C1 `builtinWorkflow.list/adopt` UI 闭环 → E1-D4；C2–C5 TC-132/133/134/135 离线脚本 E1-D5、自动化 E5-D5；C6 TC-136.S05 → E1-D4；C7 TC-139.S04/S05 → E1-D4/E5-D5；C8 TC-137 → E1-D4；C9 TC-138 → E1-D5（第 3 轮前移）；C10 其余 7 条 case_lint 页面映射 warning → E1-D5 逐项归属。

### 9.5 矩阵新识别遗留（本稿补充）

| # | 遗留项 | 来源 | 承接 | 处置 |
|---|---|---|---|---|
| M1 | P10/P11/P12/P13/P14/P15/P22/P23 无真实页面（兜底 WorkbenchPage） | B10；§3.4/3.5/3.10 | 随 §6.2 切片「页面 + 命令 + 验收」成对交付；无命令承载的面板随对应迭代收口 | 页面新建任务卡按七要素挂场景；不在兜底页补拟态数据 |
| M2 | 全局搜索当前仅导航过滤，无跨实体检索 | `App.tsx:795–801`；§4.2 B-C1 | E1-D1 数据源；E3-D5 面板（收口检查项） | 检索结果必须来自真实命令响应，不使用原型 mock |
| M3 | 列表分页/密度/批量选择无统一组件口径 | §4.2 B-C3；`docs/24:109` | E1-D1 骨架；各列表切片接入 | 统一 cursor 分页；长列表禁止浏览器端全量加载 |
| M4 | 页面九态未逐页核对齐备 | `docs/03:897`；§4.1 | 随业务切片；E5-D4 收口 | 缺态页面列入附录 2 缺口表 |
| M5 | 操作步数无历史基线 | §4.1；§11.3 | E1-D1 实测起留痕 | 基线缺失不编造；首轮记录实测值 |

---

## 10. 风险

### 10.1 既有未关闭风险（RISK-001 ~ RISK-015；完整缓解动作见附录 4.4）

ACP 语义不一致、Host 会话不可恢复、Host 活动事件不足、外部派发结果无法判断、Session 上下文混用、并行写目录冲突、QA 轮次追踪丢失、任务超容量、Desktop/Daemon 生命周期不一致、CLI path/version/auth 变化、Host 权限边界弱、原型被误当真实功能、Worktree 清理失败、Artifact 引用失效、本地凭证泄漏——缓解动作与承接迭代见附录 4.4，本稿不回退。

### 10.2 本轮既有新增风险（NR-01 ~ NR-08；完整缓解动作见附录 4.4）

更新器供应链、容量高估 Slip、外部 Host 不可用、契约 additive 膨胀、新旧客户端/数据目录不兼容、签名证书不到位、通知投影器一致性单点、发布验收域遗漏——缓解动作见附录 4.4。

### 10.3 本稿新增风险

| 风险 ID | 风险 | 触发条件 / 信号 | 缓解动作 | 承接迭代 |
|---|---|---|---|---|
| NR-09 | 便捷性改造挤占业务闭环容量 | B 类项切片内超 2 项；业务演示顺延 | §5.2 容量规则；体验项挂业务切片；超量顺延不缩业务范围 | 全程 |
| NR-10 | 矩阵现状判定与实际后端实现不符 | 评审复核发现「仅后端」项后端未落地，或「已交付」项 UI 不可达 | 矩阵每域复核留命令/页面证据；后端落地度未核实标「待核实」；E1-D5、E5-D5 两次台账刷新 | E1-D5；E5-D5 |
| NR-11 | 原型字段被当作交付承诺 | 切片验收引用原型 mock 数据而非真实命令响应 | 验收以契约命令 + 真机响应为准；原型仅作体验基准（`docs/03:933/938`） | 全程 |
| NR-12 | 命令面板/全局搜索引入跨实体越权读取 | 检索返回无权限范围对象 | 检索结果经后端权限过滤；UI 隐藏不作为唯一安全措施（`docs/24:109`） | E3-D5 |

---

## 11. 度量

### 11.1 进度度量（基线明细见附录 4.6）

切片完成率（每迭代 ≥80%）；迭代退出条件逐条核对；缺口账迁移（NEED_TASK 8 → 0）；演示留证覆盖 100%；估点偏差（>30% 进风险台账）。

### 11.2 质量度量（基线明细见附录 4.6）

守卫绿数；client 场景 PASS 明确通过/未覆盖账；缺陷逃逸（缺数据返回 null 不伪造）；更新质量信号（激活率/回滚/拉黑/失败码分布）；内置工作流 M-01~M-08 指标（`scripts/workflow_engine/metrics.py` 只读计算，缺数据 null）。

### 11.3 产品价值与体验度量（本稿补充 B 口径）

| 指标 | 定义 / 来源 | 目标基线 |
|---|---|---|
| 真机端到端闭环数 | 真实客户端走通「需求→分发→产物/交接→缺陷/返工→通知」场景数 | E5 主流程至少 1 条完整留证 |
| 通知时效 | 关注级事件提交后收件箱可查 p95（NOT-001 §7） | p95 ≤ 1 秒（本机实测） |
| 资产闭环可用数 | 可在 UI 完成全生命周期的资产类计数 | 对照 E1/E2 范围逐条计数 |
| 外部 Host 可用性与成本 | 分发拿到模型回答比例；stop_reason 分布；配额耗尽次数；成本记录（若 Host 提供口径） | 记录真实值；refusal/失败单列；缺数据 null 不估算 |
| 关键链路步数 | §4.1 五条链路真机录屏计数 | 基线 E1 实测留痕；目标：新建需求 ≤5、领任务 ≤3、审批 ≤2、分配 ≤4 |
| 状态齐备率 | 具备九态的页面 / 本轮新增改造页面总数 | E5 收口 100% |
| 键盘/AX 通过率 | AX dump 复核通过组件数 / 本轮新增组件数 | E5-D4 留证；不可达项登记 |
| 搜索覆盖率 | 全局检索可命中实体类别数 | 七类；逐类真机验证 |
| 矩阵覆盖率 | §3 矩阵已判定现状的能力条目 / PRD 全量条目 | E1 完成首轮判定；E5 复核全量；「待核实」条目数单列 |

---

## 12. 待决策开放项

### 12.1 既有开放项 O1–O5（结论不变）

O1 下一发布版本号（推荐 A：先 beat.2 回归通道）；O2 正式代码签名采购时点（推荐 B：E5 前到位）；O3 OS 通知适配器范围（推荐 A：本轮 in-app + 偏好存盘，OS 投递后置）；O4 旧 backlog 进入候选池边界（推荐 A：仅 V1.0 直接命中簇）；O5 离线包导入/企业内网镜像（推荐 A：V1.0 后 P4）。

### 12.2 本稿新增开放项

| # | 决策点 | 选项 | 推荐 | 依据 / 备注 |
|---|---|---|---|---|
| O6 | 命令面板范围：本轮是否纳入固定动作（新建/刷新/收件箱/诊断）与跨实体检索，还是仅做导航过滤增强 | A. E3-D5 做面板骨架（收口检查项）+ 七类检索；B. 仅增强顶部搜索，面板后置 | **A**：面板骨架成本低，检索数据源随 E1-D1 打通；跨实体越权按 NR-12 后端过滤 | §4.2 B-C1；`docs/24:109` |
| O7 | 步数基线测量口径：是否在 E1-D1 对五条链路强制录屏计步并作为后续改进基准 | A. 强制留痕，超限进台账；B. 仅记录不设目标 | **A**：无基线则便捷性目标不可判定；目标值见 §4.1 | §4.1；NR-05 |
| O8 | P10/P11 执行视图与 P12 分配面板的新建次序：先执行中心只读视图，还是先分配面板闭环 | A. 先 P10 只读列表/计数，再 P12 分配；B. 并行 | **A**：只读视图依赖命令少，可先行演示；分配面板依赖 ③类命令决策（E1-D5） | §3.4/3.5；附录 3 ③ |
| O9 | v0.0.1 首发日期：仓库记录仅核实 beat.1 tag `9bed7a8c`（2026-12-22 21:27）与 `760945f1`（12-21 00:11）；「2026-12-19 首发」无证据 | A. 标待核实，发布说明不写 12-19；B. 负责人补提供发布记录后回填 | **A**：无证据不写日期；版本历史以 git tag/CHANGELOG 为准 | 首轮审核 §4.8 结论；V2-4 |

### 12.3 假设与不确定项（补充）

1. 容量为假设值；单人单机下新契约 + 多端同步可能偏慢，以每日演示为准。
2. 新命令 method 名待契约定稿；E2 QA 命令、E4 `update.*` 签名以契约 additive 修订为准。
3. 外部 Host 可用性不可控；拒答/配额/沙箱问题按 F4/F5 先例定界。
4. 手册原文缺失；内置工作流基准为 expected-manifest + TC-132~139（D8）。
5. 既有红灯能否全部归零未保证；无法修复则显式登记已知限制，不改守卫基线。
6. 附录 3 ③类 12 方法最终归类以 E1/E2/E3 收口决策为准。
7. 矩阵「仅后端」档的后端落地度除代码依据外均为待核实；首轮判定可能随后端复核修正（NR-10）。

---

## 13. 评审吸收对照

### 13.0 三轮评审记录

| 轮次 | 规划者动作 | 审核者结论 | 主要修订 |
|---|---|---|---|
| 第 1 轮（v0.1.0） | 成稿 14 章：能力矩阵 + 便捷性规划 + E1–E5/W6 切片 + 附录 | 有条件通过：11 条 P0、17 条 P1/P2、18 条断言抽查（2 FAIL、3 待核实） | 切片改为页面+命令+验收成对交付；11 条 P0 逐条指切片；矩阵以 traceability 99 行为基准；见 §13.1 |
| 第 2 轮（v0.2.0） | 吸收第 1 轮审核，原地修订为 v2 | 有条件通过：11 条 P0 闭环成立；R2-1…R2-12（P1×6 / P2×6，必改 8 条）；F2-9/F2-10/F2-11 FAIL | 事实更正（159/78、262/48、Checkbox、87 ID）；§3 矩阵口径与计数；见 §0.4 |
| 第 3 轮（v0.3.0） | 吸收第 2 轮 R2-1…R2-12，原地修订为定稿 v3 | 有条件通过：R2 已改 10、部分改 2；事实抽查 10 条 PASS 8 / FAIL 2；签署前必改 3 条 | 切片归属三处对齐；超载切片拆分（E1-D4/D4b、E2-D4a/D4b）；矩阵计数重算；③类先决策后注册；见 §13.2 |
| 第 4 轮（v0.4.0） | 签署前订正 N1–N5，原地修订 | 订正已闭合（附录 5）；待产品与技术负责人签署 | 四档计数 1/33/1/20/2 三处回填（审核实测 31/19 与逐行清点不符，已订正）；日历口径按 2026 放假安排复核；`permission.resolve` 落点统一；附录 1 占位回填；见 §13.5 |

### 13.1 第 1 轮吸收对照表（首轮审核条目）

> 处置：**已改** = 本轮切片/矩阵/口径已落实；**部分改** = 方向采纳，部分项后置或待实测；**不采纳** = 附理由。P0 条目逐条指到切片；P1/P2 归并到对应主线项。

| # | 审核条目（报告 § / 页面 / 严重度） | 处置 | 落点（节 / 切片） | 一句话说明 |
|---|---|---|---|---|
| 1 | §2.1 P01 需求工作台：绑定快照/详情入口缺失（P0） | 已改 | §3.2；E1-D2 | 工作台列表行打开 P03 详情抽屉，回读快照与历史 Run |
| 2 | §2.1 P02 五步向导未实现（P0） | 已改 | §3.2；E1-D3 | 五步向导贯通，含校验/守卫/默认值/选择器 |
| 3 | §2.1 PRD-WI/PLAN 需求-方案绑定链：`workItem.createRevision/updateDraft`、`execution.createPlan/validatePlan` 未入面（P0） | 已改 | §3.2；E1-D2/D3 | 修订与 Plan 创建/校验命令随向导切片成对注册；`execution.createRun` 留 E1-D5 决策 |
| 4 | §2.3 P10 执行中心兜底不可用（P0） | 已改 | §3.4；E2-D1 | Run 列表 + 状态计数 + 取消，`workflowRun.get/cancel` 成对注册 |
| 5 | §2.3 P11 运行态 DAG/节点视图缺失（P0） | 已改 | §3.4；E2-D2 | 节点表 + 事件时间线，`task.list/get` 成对注册 |
| 6 | §2.3 P12 节点分配面板未开始（P0） | 已改 | §3.5；E2-D3 | Prepared/Preflight/Start 三步命令 + 面板；③类决策 E1-D5 收口 |
| 7 | §2.3 P15 中断恢复无入口（P0） | 已改 | §3.10；E2-D4a | 中断/失败/Unknown 列表 + 重试/恢复/改派；`task.*` 决策后注册 |
| 8 | §2.5 P23 通知收件箱与未读徽标缺失（P0） | 已改 | §3.10；E3-D1/D2 | 投影器 + 收件箱 UI + 徽标 + 批量已读/关闭/归档 |
| 9 | §2.7 workItem 方案绑定链（P0，同 #3） | 已改 | §3.2；E1-D2/D3 | 与 #3 同一链路，不重复排切片 |
| 10 | §2.7 `task.*` 分配/恢复链（P0，同 #6/#7） | 已改 | §3.5/3.10；E2-D3/D4a/D4b | 与 #6/#7 同一命令族 |
| 11 | §2.7 `notification.*`/`approval.list`/`permission.resolve` 无入口（P0，同 #8） | 已改 | §3.10；E3-D1/D2/D4 | 与 #8 同一链路；审批/权限 E3-D4 |
| 12 | §2.1 P03 需求详情无快照视图（报告标 P1，本稿按 P0-6 跟踪） | 已改 | §3.2；E1-D2 | 详情抽屉随 #1 交付 |
| 13 | §2.4 P17 项目/仓库：`project.*`、`repository.scan` 未入面（P1） | 已改 | §3.9；E4-D1 | 项目列表/详情/扫描状态成对交付；项目选择随 E4-D1，P01 项目过滤暂留硬编码 `project-m0` |
| 14 | §2.3 P13 员工活动面板未开始（P1） | 已改 | §3.4；E3-D3 | Session/Binding/Attempt 查询 + 活动面板 |
| 15 | §2.3 P14 任务/会话详情抽屉缺失（P1） | 已改 | §3.4；E3-D3 | 详情抽屉随活动面板交付，深链/返回栈 B-C8 |
| 16 | §2.2 P04/P05 团队库/编辑器：成员裸 ID、`team.updateDraft/deprecate` 未入面（P1） | 部分改 | §3.3；E1-D4 | 编辑器草稿与选择器本轮落地；主备优先级 UI 字段按现状核实后补齐 |
| 17 | §2.2 P07 画布编辑/草稿版本可作废（P1） | 部分改 | §3.3；E1-D4 | 画布交互完备度待核实；节点/边文本解析路径本轮不承诺改画布 |
| 18 | §2.2 P08/P09 员工详情、岗位反查（P2） | 部分改 | §3.3；E1-D4b | `employee.update`/`role.updateDraft` 入面；详情视图与资格反查随 E1 复核 |
| 19 | §2.4 P18/P19 迭代/任务看板列、详情、裸 ID（P1） | 部分改 | §3.8；E1-D1 | 看板列/选择器随既有页完善；任务详情全字段待 E1 复核 |
| 20 | §2.4 P20 工作区命令在面但页面未调用（P1） | 已改 | §3.9；E1-D1 | 既有工作区页接入在面 `workspace.*`；集成预览后置 N3 |
| 21 | §2.4 P21 缺陷严重度自由文本、返工派生/重测闭环（P1） | 已改 | §3.7；E2-D4b | 严重度受控选择 + 返工证据链闭环；QA/Attempt/Assignment 复用现有创建命令 |
| 22 | §2.5 P16 产物版本链/哈希校验态/事件回放（P1） | 部分改 | §3.6；E1-D1 | 溯源字段复核；版本链/预览完备度待核实 |
| 23 | §2.5 P22 运行队列兜底不可用（P1） | 已改 | §3.10；E3-D5 | 七态队列页随收口切片交付；`scheduler.queue` 决策后注册或后置 |
| 24 | §2.7 详情类数据源：`cli.get/healthCheck`、`workItem.get`、`task.list/get`、`attempt.*`、`employeeSession.*`、`hostSessionBinding.*`、`agentClient.get`（P1） | 已改 | §3.1/3.4；E1-D5、E2-D2、E3-D3 | 按页面归属分批注册，不单独占切片 |
| 25 | §2.7 `workflowRun.get/cancel`、`employee.update`、`role.updateDraft`、`team.updateDraft/deprecate`、`workflow.updateDraft/deprecate`（P1） | 部分改 | §3.3；E1-D4/D4b | 命令随资产页注册；`workflow.updateDraft/deprecate` 客户端方法与入口待 E1 复核 |
| 26 | §3.1 空态 / §3.3 加载态（P2） | 已改 | §4.2 B-C4；E5-D4 收口 | 九态齐备列为收口检查项，不单独占切片 |
| 27 | §3.2 错误态字段级重试 / §3.4 即时校验 / §3.5 离开守卫（P1） | 已改 | §4.2 B-C5；E1-D3/E1-D4/D4b | 随向导/编辑器切片落地 |
| 28 | §3.6 批量操作（P2） | 已改 | §4.2 B-C3；E3-D2 | 业务列表多选 + 批量已读/关闭/归档；诊断页既有 3 处开关 Checkbox 不改 |
| 29 | §3.7 键盘可达/快捷键（P2） | 部分改 | §4.2 B-C6；E5-D4 | 本轮补 Esc/焦点/`⌘K` 骨架；自定义快捷键体系后置（N10） |
| 30 | §3.8 全局搜索/命令面板（P2） | 部分改 | §4.2 B-C1；E3-D5（收口检查项） | 面板骨架随 E3-D5 收口；跨实体检索数据源 E1-D1 先打通 |
| 31 | §3.9 表格分页/密度（P2） | 已改 | §4.2 B-C3；E1-D1 | 游标分页/密度骨架落地既有列表 |
| 32 | §3.10 深链/返回栈（P2） | 已改 | §4.2 B-C8；E2-D2/E3-D3 | 详情可深链，返回保留筛选/滚动 |
| 33 | §3.11 通知徽标/最近访问（P1） | 部分改 | §4.2 B-C2；E3-D2 | 未读徽标本轮落地；最近访问列表随 E5-D4 收口检查项 |
| 34 | §3.12 引用选择器替代裸 ID（P1） | 已改 | §4.2 B-C10；E1-D3/D4/D4b | 外键可搜索选择器，只列合格候选 |
| 35 | §4.6 Rust 用例 146 / infra 78 计数 FAIL | 已改 | §1.1 B7b；V2-1 | desktop 159 / infra 78（CHANGELOG）；未重跑，E1-D1 复跑留证 |
| 36 | §4.10 「状态全 red」表述 FAIL | 已改 | §1.1 B6；V2-2 | red 262 / green 48，非全 red |
| 37 | §4.8 v0.0.1 首发 12-19 部分待核实 | 已改 | §12 O9；V2-4 | 不写 12-19；待负责人补记录 |
| 38 | §5.2 后端未入面命令 Rust 实现完备性未抽查 | 部分改 | §1.3；§3 各档 | 本稿标「待核实」，不默认后端已完成；E1-D5/E5-D5 分批复核 |

### 13.2 第 2 轮吸收对照表（R2-1…R2-12）

> 处置口径同 §13.1；本轮 12 条全部已改，无「部分改」或「不采纳」项。

| # | 审核条目（严重度） | 处置 | 落点（节 / 切片） | 一句话说明 |
|---|---|---|---|---|
| R2-1 | `iteration.update`/`developmentTask.update` 归属 E1-D1 但切片命令列/增量未承载（P1） | 已改 | §3.8；附录 3 A.3.1；§4.3 P18/P19；§9.1 T14；E1-D1 | 两命令进 E1-D1 命令列（注册 2）与当天增量，矩阵/附录 3/切片表/技术债四处一致 |
| R2-2 | `assignment.get` 归属三方冲突、①/③分类矛盾（P1） | 已改 | §3.5；附录 3 A.3.1/A.3.2；E2-D3 | 定为①类、落 E2-D3；由 A.3.2 移至 A.3.1，矩阵与切片表同步 |
| R2-3 | §3.13 计数 60 与矩阵实际行数不符（P1） | 已改 | §3.13；附录 1 | 逐行重数 57：已交付 1 / 部分待核实 33 / 仅后端 1 / 未开始 20 / 后置 2；3 行约束/壳侧项单列不计档（第 4 轮 N1 复核回填，2026-12-24 逐行清点订正为 33/20，见 §3.13 注） |
| R2-4 | E2-D4 超载：P15 + P21 两闭环 + 5 命令 + 2 additive 压在同一日切片（P1） | 已改 | §6.2；E2-D4a / E2-D4b | 拆为恢复面板（5 注册、1 场景）与返工闭环（2 additive、4 场景），各满足命令 ≤8、场景 ≤6 |
| R2-5 | E1-D4 超载：P05/P08/P09 + P06 四页面叠压（P1） | 已改 | §6.2；E1-D4 / E1-D4b | 拆为团队+内置流程（2 注册、4 场景）与员工+岗位（2 注册、2 场景），单切片页面 ≤2 |
| R2-6 | ①类 43 中 3 项未在切片命令列落地（P1） | 已改 | 随 R2-1/R2-2；附录 3 计数 | 43 项逐项可追溯：32（E1/E2/E4）+ 10（E3）+ 1（E5）；无缺挂切片的①类方法 |
| R2-7 | `attempt.get`/`employeeSession.get`/`hostSessionBinding.list` 误归 E2-D4（P2） | 已改 | §3.10；E3-D3 | 恢复矩阵行拆为 E2-D4a（task 恢复动作）+ E3-D3（Session/Attempt 回读），与附录 3 一致 |
| R2-8 | ③类 12 项决策时点晚于切片注册承诺（P2） | 已改 | §5.2；§6.2；附录 3 A.3.6 | 切片命令列注明「决策确认后注册」；决策收口 E1-D5 / E2-D3 / E3-D5，先于对应注册（恢复类 task.* 注册 E2-D4a） |
| R2-9 | QA/Attempt/Assignment 创建无对应契约 method，表述暗示新增创建命令（P2） | 已改 | §3.7；§9.1 T9；附录 2 P21 | 写明 QA Node Task 复用 `developmentTask.createBatch`、Attempt/Assignment 复用 `task.prepareAssignment`，契约无 `attempt.create`/`assignment.create`，本轮不新增 |
| R2-10 | E1-D1 挂后置族场景 TC-076（P25/I2.0）（P2） | 已改 | §6.2 E1-D1；附录 2 | 换挂 TC-117（P19 看板）；TC-076 留 I2.0 后置，不进 E1 切片 |
| R2-11 | 降级收口检查项的 B 项未写后置理由与承接切片（P2） | 已改 | §4.2 B-C1/C2/C4/C6/C9 | 逐项补依赖页面/后端就绪原因与承接切片（E3-D5 / E5-D4 / 随业务切片） |
| R2-12 | 导航行号 `:22–37`、docs/02 ID 计数 88 小误（P2） | 已改 | §1.1 B8/B7c | 导航 14 项订正为 `navigation.ts:29–42`；docs/02 唯一 ID 订正为 87（`grep -oE` 去重） |

### 13.3 未采纳条目及理由

| 审核线索 | 处置 | 理由 |
|---|---|---|
| 原型第 3 层（五步向导真交互、DAG 图、节点映射、事件时间线）整体作为本轮交付 | 不采纳 | 沿用 §2.2 N8 与 §0.3 R2：真交互需对应 IPC 与真实数据；按矩阵缺口逐项进切片，原型静态 mock 不作验收依据 |
| P24–P29 沉淀族页面本轮补齐 | 不采纳 | 后置 N2/I2.0（`docs/12` §0.3）；本轮仅在附录 2 登记缺口 |
| 集成预览/合并执行（`integration.preview/execute/get`）本轮落地 | 不采纳 | 后置 N3；完整 DAG/Lease/Outbox 不在 V1.0 范围 |
| （无其他未采纳条目；后续轮次评审新增线索在此回填） | — | — | — |

### 13.4 执行入口（签署后当天开工，不依赖开放项结论）

> 三个动作均为开工准备与首日留痕，不含实现细节；命令与产出路径可复现。证据结构沿用 `docs/46:245–263` §4.3，落 `evidence/E1/E1-D1/`。

**动作 1：建 E1-D1 任务卡（当天上午）**

- 卡片编号 `TASK-M4-E1-D1`；领域：研发迭代/开发任务看板；领卡角色：实现者（前端优先，后端配合）。
- 按任务卡九项模板填写（`docs/46:209–216` §4.1）：
  1. **目标**：P18/P19 迭代/任务草稿编辑入口接入 + P01/P16/P19/P20 既有页分页/过滤骨架，当日可真机演示；
  2. **实现范围**：`src/src/features/iterations/`、`src/src/features/work-items/`、`src/src/features/artifacts-events/`、`src/src/features/workspaces-integrations/`；新注册 `iteration.update`、`developmentTask.update`（按 §5.3 七步同步）；
  3. **挂载用例**：候选 `TC-017`、`TC-118`、`TC-018`、`TC-117`（场景号以 `cases/<域>/TC-nnn.yaml` 原文为准；领卡时按七要素确认，缺要素补挂）；
  4. **完成定义**：列表分页/过滤真机演示 PASS；两命令草稿保存回读；D2/D5 红灯关闭或显式登记；`gate.json` 齐备；`state_project.py --check` 通过。
- 产出路径：`evidence/E1/E1-D1/gate.json`，截图/录屏同目录。

**动作 2：跑守卫命令留基线（当天上午，与动作 1 并行）**

- 依次执行并记录退出码与输出：
  - `.venv/bin/python scripts/case_lint.py --strict`（记录 warning 基线：2 条 C1、7 条 C10）；
  - `cargo test -p maestro-infrastructure`（daemon/contract 基线，infra 78，以 12-24 CHANGELOG 记录为准，当日复跑留证）；
  - desktop 侧 `cargo test --lib`（基线 159 passed，CHANGELOG 记录值；本轮未重跑，在 E1-D1 复跑并把实测结果写入基线，不以记录值代替实测）；
  - `.venv/bin/python scripts/state_project.py --check`。
- 产出路径：`evidence/E1/E1-D1/baseline.json`（基线绿数、warning 清单、复跑实测值）；后续每日切片对照，不回退基线。

**动作 3：首日验收脚本与状态留痕（当天下班前）**

- 验收脚本：`.venv/bin/python scripts/m0_smoke.py --skip-build`，exit 0 为准；
- 状态留痕：领卡/推进/完成用 `scripts/state_append.py --op claim|pcr|complete` 写状态；`scripts/gate_record.py --check` 核对证据结构；
- 真机演示留证：既有页分页/过滤与两命令草稿编辑在真实安装客户端走一遍，截图/录屏入 `evidence/E1/E1-D1/`。

### 13.5 签署前订正记录（N1–N5，v0.4.0）

| 订正项 | 位置 | 结果 |
|---|---|---|
| N1 四档计数与矩阵实际行数对齐（实测 1/31/1/19/2，约束 3 行单列） | 一页速览、§3.13、附录 1 | 已改：三处回填同一组数字 1 / 33 / 1 / 20 / 2 = 57（部分 29 + 待核实 4 并入为 33；审核实测 31/19 与逐行清点不符，见 §3.13 注）；计数规则写明「按能力行计、同能力跨页只计一次、约束/壳侧项单列」 |
| N2 日历星期标签与周末表 | §5.2 日历、§6.1 总览、§6.2 切片表、一页速览 | 已改：按实际星期逐条复核（2026-12-24 为周四起算），全文日期标签与真实日历一致；周末表订正为 12-26/27、01-02/03、01-09/10、01-16/17、01-23/24、01-30/31；元旦 01-01（周五）休；E2-D2 落 01-04（周一，正常工作日）。2027 官方调休安排未公布，开工前公布则以一次口径为准 |
| N3 附录 1 `iteration?` 占位；红灯 D4 承接切片对齐 | 附录 1 D3、§9.3 D4 | 已改：占位回填为 `iteration.update`（D8/E1-D1）；D4 installer smoke 对齐 E4-D3 |
| N4 `permission.resolve` 落点冲突 | §3.4 P13、§3.10 P22、附录 2 P13/P22、附录 3 A.3.2 | 已改：注册落点统一 E3-D4；P13 面板与 P22 队列页标注复用、不重复注册 |
| N5 上游历史引用（原 E2-D4）未随拆分更新 | §0.3 R1 | 已改：括注 v3 拆分后落点 E2-D4a/E2-D4b |

> 日历备注：审核回执所附星期表（01-04 周一、01-05 周二…）与系统日历及国务院 2026 安排存在一日偏差；本稿星期标签以 `date -j` / Python `datetime` 与国务院通知为准，未按回执表改写。该分歧留待签署人确认。

---

## 14. 附录

### 附录 1 能力缺口全表（按域汇总，明细见 §3）

> 首轮状态计数口径与基线见 §3.13；待 E1-D5 / E5-D5 台账刷新后回填复核。本表先列缺口类型与所在域。

| 域 | 已交付 | 部分 | 仅后端/未入面（待核实后端落地度） | 未开始 | 后置（N2/N3，本轮不做） |
|---|---|---|---|---|---|
| D1 CLI 发现与健康 | 无 | P00 扫描/列表/Registry 展示 | cli.get/healthCheck/enable/addPath | 无 | 无 |
| D2 需求/工作台 | 无 | P01 列表；P02 向导；P03 详情 | workItem.get/updateDraft/createRevision、workflowRun.get、execution.createPlan/validatePlan/createRun | 无 | 无 |
| D3 资产 | 无 | P04/P05/P06/P07/P08/P09 各页；内置流程目录采纳 | team.updateDraft/deprecate、role.updateDraft、employee.update、`iteration.update`（D8/E1-D1） | 岗位-工作流联动 UI 待核实 | 无 |
| D4 执行 | 无 | 无 | workflowRun.get、task.list/get、attempt.get/list、employeeSession.get/list、hostSessionBinding.get/list、event.subscribe | P10/P11/P13/P14 页面；执行视图/活动面板 | 无 |
| D5 分配与分发 | 无 | execution.dispatchPrompt 在面 | task.prepareAssignment/preflight/start、assignment.get（①） | P12 分配面板 | 无 |
| D6 产物与交接 | artifact.list/get/register/open 在面 | P16 溯源字段 | handoff.create（additive） | 无 | 无 |
| D7 缺陷与返工 | defect.* / rework.* 最小闭环在面 | P21 证据链/时间线 | defect.update（additive）；QA Node Task 复用 `developmentTask.createBatch`、Attempt/Assignment 复用 `task.prepareAssignment`，契约无新增创建 method | 无 | 无 |
| D8 迭代与开发任务 | iteration.create/list/get/transition、developmentTask.list/get/createBatch/claim/releaseClaim/transition 在面 | P18/P19 看板详情字段 | iteration.update、developmentTask.update | 无 | 无 |
| D9 项目/仓库/工作区 | repository.add/list/get、workspace.* 在面 | P17 仓库状态；P20 Worktree 面板 | project.create/get/list/update、repository.scan | P17 项目页 | integration.preview/execute/get（N3） |
| D10 通知/干预 | 无 | 无 | notification.* 6、approval.* 3、permission.resolve、scheduler.queue、task.cancel、workflowRun.cancel、task.resume/retry/reassign | P22/P23/P15 页面 | 无 |
| D11 更新与设置 | 更新器 CLI/本机源/校验器就绪 | 无 | update.* 7 + content.reload + 8 事件（E4 契约 additive） | 设置/更新页 | 无 |
| D12 诊断与发布 | db.backup/restore/getStatus/migrate、event.replay 在面 | 诊断页探针；NOTICE 待订正 | diagnostics.export、event.subscribe | 无 | executionLog.append/get、projectArtifact.*、projectIssue.*、projectDecision.*、knowledge.*、contextPack.*（N2） |

> 本表计数与 §3.13 一致：已交付 1 / 部分·待核实 33 / 仅后端·未入面 1 / 未开始 20 / 后置 N2/N3 2；另有 3 行约束/壳侧项单列不计档（合计 57 能力行，含约束行共 60 行）。逐行档位在 E1-D5 / E5-D5 台账复核后回填。

### 附录 2 P00–P29 页面缺口表

| 页面 | 规格依据 | 现有前端页 | 现状 | 缺口命令/能力 | 关联场景 | 目标切片 |
|---|---|---|---|---|---|---|
| P00 本机 Agent CLI 扫描 | `docs/03:568–574`；映射 `:905` | StartupCliPage | 部分 | cli.get/healthCheck/enable/addPath；四类资源与五层状态展示；筛选器 | TC-001…004 | E1-D5 |
| P01 需求/任务工作台 | `docs/03:576–581`；`:906` | WorkItemsPage | 部分 | 四类计数卡；分页密度；最近访问（收口检查项） | TC-110 | E1-D1 |
| P02 新建需求向导 | `docs/03:583–593`；`:907` | WorkItemsPage 内嵌（仅单表单） | 未开始 | execution.createPlan/validatePlan/createRun；即时校验/守卫/默认值/选择器 | TC-005、TC-009、TC-010 | E1-D3 |
| P03 需求详情 | `docs/03:595–605`；`:908` | 无路由 | 未开始 | workItem.get/updateDraft/createRevision、workflowRun.get；历史 Revision 链路 | TC-128、TC-006 | E1-D2 |
| P04 团队库 | `docs/03:607–616`；`:909` | TeamLibraryPage | 部分 | team.deprecate；最近 Work Item 关联 | TC-008、TC-130 | E1-D4 |
| P05 团队编辑器 | `docs/03:618–625`；`:910` | 团队库面板 | 部分 | team.updateDraft；主备优先级 UI | TC-121 | E1-D4 |
| P06 工作流库 | `docs/03:627–636`；`:911` | WorkflowLibraryPage | 部分 | 卡片统计字段；内置流程全流程（已挂 E1-D4） | TC-112、TC-136、TC-139 | E1-D4 |
| P07 工作流编辑器 | `docs/03:638–644`；`:912` | 画布面板（@xyflow） | 部分 | 节点类型齐备；发布校验定位；内置模板只读拦截 | TC-113、TC-137 | E1-D4 |
| P08 员工档案 | `docs/03:646–651`；`:913` | EmployeeLibraryPage | 部分 | employee.update；运行态汇总 | TC-007、TC-114 | E1-D4b |
| P09 岗位库 | `docs/03:653–658`；`:914` | RoleLibraryPage | 部分 | role.updateDraft；三方引用跳转 | TC-115 | E1-D4b |
| P10 执行中心 | `docs/03:660–664`；`:915` | 兜底 WorkbenchPage | 未开始 | workflowRun.get、task.list、scheduler.queue；Run 列表与计数 | TC-122 | E2-D1 |
| P11 工作流执行视图 | `docs/03:666–678`；`:916` | 兜底 | 未开始 | task.get、event.subscribe；节点表 + 时间线 | TC-016、TC-131 | E2-D2 |
| P12 节点分配面板 | `docs/03:680–688`；`:917` | 兜底 | 未开始 | task.prepareAssignment/preflight/start、assignment.get；两步保存 | TC-011、TC-012、TC-123 | E2-D3 |
| P13 员工活动面板 | `docs/03:690–696`；`:918` | 兜底 | 未开始 | employeeSession.get/list、hostSessionBinding.list、attempt.list；`permission.resolve` 注册落点 E3-D4（本页复用） | TC-124、TC-038 | E3-D3 |
| P14 任务/会话详情 | `docs/03:698–705`；`:919` | 兜底 | 未开始 | task.get、assignment.get、attempt.get/list、employeeSession.get、hostSessionBinding.get | TC-013、TC-026 | E3-D3 |
| P15 中断恢复 | `docs/03:707–712`；`:920` | 兜底 | 未开始 | task.cancel/skip/retry/resume/reassign；恢复路径选择 | TC-025 | E2-D4a |
| P16 产物与事件 | `docs/03:714–718`；`:921` | ArtifactsEventsPage | 部分 | 溯源链路；事件游标 | TC-018、TC-024 | E1-D1 |
| P17 项目/仓库 | `docs/03:848–852`；`:922` | WorkspacesPage 部分；`projects` 兜底 | 未开始（项目）/部分（仓库） | project.* 4、repository.scan；项目详情与归档 | TC-111 | E4-D1 |
| P18 研发迭代看板 | `docs/03:854–858`；`:923` | IterationPlanPage | 部分 | iteration.update；退出条件检查 | TC-116 | E1-D1 |
| P19 开发任务看板 | `docs/03:860–865`；`:924` | IterationPlanPage 内嵌 | 部分 | developmentTask.update；看板列与详情全字段 | TC-117 | E1-D1 |
| P20 工作区/集成 | `docs/03:867–871`；`:925` | WorkspacesPage | 部分 | 失败原因/串行锁；integration.* 后置 | TC-017、TC-118 | E1-D1；集成后置 N3 |
| P21 缺陷/返工 | `docs/03:874–879`；`:926` | DefectsReworkPage | 部分 | defect.update（additive）；QA/Attempt/Assignment 复用现有创建命令；返工时间线与超限动作 | TC-019、TC-020、TC-021、TC-119 | E2-D4b |
| P22 运行队列/人工干预 | `docs/03:881–885`；`:928` | 兜底 WorkbenchPage | 未开始 | scheduler.queue、task.cancel、workflowRun.cancel、approval.*、permission.resolve（注册 E3-D4，队列页复用）；七态分组 | TC-125、TC-129、TC-023 | E3-D5 |
| P23 通知中心 | `docs/03:888–894`；`:927` | 兜底 | 未开始 | notification.* 6；收件箱/过滤/批量/偏好/跳转 | TC-046、TC-127 | E3-D1/D2 |
| P24 执行时间线 | `docs/03:947–952`；`:986` | 无 | 未开始（后置 N2） | executionLog.list 在面；executionLog.append/get 后置 | TC-070、TC-084 | I2.0 |
| P25 产物中心 | `docs/03:954–958`；`:987` | 无 | 未开始（后置 N2） | projectArtifact.* | TC-076、TC-082 | I2.0 |
| P26 Issue 中心 | `docs/03:960–964`；`:988` | 无 | 未开始（后置 N2） | projectIssue.* | TC-078、TC-126 | I2.0 |
| P27 Decision 登记册 | `docs/03:966–969`；`:989` | 无 | 未开始（后置 N2） | projectDecision.* | TC-120 | I2.0 |
| P28 Knowledge Base | `docs/03:971–975`；`:990` | 无 | 未开始（后置 N2） | knowledge.* | TC-079 | I2.0 |
| P29 Context Pack 检查器 | `docs/03:977–981`；`:991` | 无 | 未开始（后置 N2） | contextPack.* | TC-081 | I2.0 |

### 附录 3 未入 Tauri 面 78 方法处置表（`comm` 复核差值 78；分类承接上游盘点）

> 口径：`comm -23`（156 − 78）。① = 本轮落地（挂切片）；② = 后置（N2/N3）；③ = 待评估（判据 + 决策时点）。分类沿用上游 v1.0.0 三轮评审结论（附录 4.7）；无新证据不改动，决策收口后在后续轮次修订。
> 注意：本表只覆盖当前契约 156 项与 Tauri 面 78 项的差值。E2/E4 拟新增命令（`handoff.create`、`defect.update`、`update.getStatus/check/download/cancelDownload/apply/rollback/setPolicy`、`content.reload` 及 QA 节点/attempt/assignment 创建命令）当前契约未声明，按 §5.3 七步 additive 新增，不计入本表 78 项；method 名以定稿契约为准。

#### A.3.1 ① 本轮落地（按 §6.2 切片重排），32 项

| 方法 | 归类依据 | 落点切片 |
|---|---|---|
| `repository.scan` | Project/Repository（V1.0 §1） | E4-D1 |
| `project.create` / `project.get` / `project.list` / `project.update` | Project 资产 | E4-D1 |
| `workItem.get` / `workItem.updateDraft` | Work Item 详情/草稿 | E1-D2 |
| `workItem.createRevision` | Work Item Revision 快照 | E1-D3 |
| `iteration.update` | Project Iteration | E1-D1 |
| `developmentTask.update` | Development Task | E1-D1 |
| `employee.update` | Employee 资产 | E1-D4b |
| `role.updateDraft` | Role 资产草稿 | E1-D4b |
| `team.updateDraft` / `team.deprecate` | Team 资产 | E1-D4 |
| `workflowRun.get` | Workflow Runtime 执行监控 | E1-D2 |
| `workflowRun.cancel` | Workflow Runtime 取消 | E2-D1 |
| `cli.get` / `cli.healthCheck` / `cli.enable` / `cli.addPath` | CLI 全量发现/健康（`docs/03:905` P00） | E1-D5 |
| `task.list` / `task.get` | Development Task 查询面（`docs/10` §7） | E2-D2 |
| `assignment.get` | Task Assignment 只读视图（P12 面板） | E2-D3 |
| `attempt.get` / `attempt.list` | Attempt 监控 | E3-D3 |
| `employeeSession.get` / `employeeSession.list` | Employee Session | E3-D3 |
| `hostSessionBinding.get` / `hostSessionBinding.list` | Host Session 接入 | E3-D3 |
| `agentClient.get` | Agent 客户端发现查询 | E1-D5 |
| `execution.createPlan` / `execution.validatePlan` | Node Executor Plan | E1-D3 |

#### A.3.2 ① 本轮落地 — E3（通知/审批/权限），10 项

| 方法 | 归类依据 | 落点切片 |
|---|---|---|
| `notification.list` / `notification.get` / `notification.markRead` / `notification.dismiss` / `notification.unreadCount` / `notification.updatePreferences` | 持久化通知收件箱（NOT-001 §4） | E3-D1/D2 |
| `approval.list` / `approval.get` / `approval.decide` | 人工审批 | E3-D4 |
| `permission.resolve` | 人工干预权限 | E3-D4 |

#### A.3.3 ① 本轮落地 — E5（发布验收域），1 项

| 方法 | 归类依据 | 落点切片 |
|---|---|---|
| `diagnostics.export` | 诊断包导出（`docs/16:35` §6；TC-087） | E5-D3 |

#### A.3.4 ② 后置 — N2（I2.0：Journal/产物/问题/决策/知识/Context Pack），21 项

| 方法 | 后置依据 |
|---|---|
| `executionLog.append` / `executionLog.get` | docs/37 三层执行 Journal（I2.0） |
| `projectArtifact.create` / `projectArtifact.get` / `projectArtifact.list` / `projectArtifact.review` / `projectArtifact.revise` | docs/38 项目研发产物体系（I2.0） |
| `projectIssue.create` / `projectIssue.list` / `projectIssue.update` | docs/38 问题沉淀体系（I2.0） |
| `projectDecision.create` / `projectDecision.list` / `projectDecision.review` | docs/38 决策沉淀体系（I2.0） |
| `knowledge.create` / `knowledge.createVersion` / `knowledge.get` / `knowledge.list` / `knowledge.reviewVersion` | docs/38 知识沉淀体系（I2.0） |
| `contextPack.build` / `contextPack.get` / `contextPack.list` | docs/38 / `docs/10:50` V1.4.0 扩展（P29，I2.0） |

#### A.3.5 ② 后置 — N3（集成/合并/完整 Runtime），2 项

| 方法 | 后置依据 |
|---|---|
| `integration.preview` / `integration.execute` | 集成任务与合并检查（N3；M3 §5 T5；PRD-DEV-007 后置） |

#### A.3.6 ③ 待评估（判据 + 决策时点），12 项

| 方法 | 判据 | 决策时点 |
|---|---|---|
| `task.prepareAssignment` / `task.preflight` / `task.start`（Q1） | V1.0 Task Assignment 闭环必经（PRD-ASG-001/002，`docs/02:75–76`；P12 映射 `docs/03:917`）。E1-D5 前对照已注册 `execution.dispatchPrompt` 与领取流程，逐条确认 Prepared 创建 / Preflight 校验 / Start 锁定由哪个命令落地；结论写入缺口账 | E1 收口（12-30）随 E1-D5 |
| `task.cancel` / `task.skip` | P22 运行队列（`docs/03:928`）/ P15 中断恢复（`docs/03:920`）映射；对照现有 Development Task 流转（`developmentTask.transition` 在面）核定任务取消/跳过是否需独立命令；注意当前 `task.*` 全部未入面 | E1 收口（12-30）随 E1-D5，决策先于 E2-D4a 注册 |
| `task.retry` / `task.resume` / `task.reassign` | 重跑/续跑/改派涉及返工域与运行时恢复（P15 映射）；是否 V1.0 必需取决于 E2 返工闭环验收结果 | E2-D3 收口（01-05）决策，先于 E2-D4a（01-06）注册 |
| `execution.createRun`（Q3） | 对照 P02 创建需求映射（`docs/03:907`）与 V1.0 Workflow Runtime 启动流程（`docs/02:23` 步骤 6）；核对 Run 创建由谁触发、是否复用 `workflowRun.list`/`execution.dispatchPrompt` | E1 收口（12-30） |
| `integration.get`（Q10） | 集成域整体后置（N3）；只读查询是否保留，对照 P20 映射（`docs/03:925`）与现有 workspace 查询面；结论与 A.3.5 后置行一致 | E1 收口（12-30） |
| `scheduler.queue`（Q7） | 页面映射在 P10（`docs/03:915`）、P23（`docs/03:927`）、P22（`docs/03:928`）；是否纳入 V1.0 单机范围，对照 P10/P22 现有核定（不引 docs/41） | E3 收口（01-13）随 E3-D5 |
| `event.subscribe` | 前端实时推送通道是否替代 `event.replay` 轮询；`docs/10:71` 注明仍未实现、能力文件不得授予；对照 E3/E5 执行中心监控需求核定 | E3 收口（01-13）随 E3-D4 |

> 计数核对：① 32（E1/E2/E4）+ 10（E3）+ 1（E5）= 43；② 21（N2）+ 2（N3）= 23；③ 12；合计 43 + 23 + 12 = **78**。分类随待评估命令决策结果在后续轮次修订。

---

### 附录 4 工程主干承接（原 PLAN-M4-001 并入）

> **沿革**：本稿早期版本以独立文件 PLAN-M4-001（v1.0.0，2026-12-23，三轮评审定稿，90 KB，SHA-256 `11c2aeb3f6620c2ab211ea901905974d2492fe27f5efa4f80814f89c4e0170ab`）承载工程主干，正文以「沿用 M4-001 §x」的方式外部引用。该文件已整体合并入本稿并退役，不再存在对应路径。以下把仍被引用的实质内容就地承接为 4.1–4.8；**本节与正文冲突时以正文为准**（正文的切片号、能力计数、日历为最新判定），本节的作用是保证定稿自包含与可追溯。

#### 4.1 选题评分与缺口驱动（原 §3.1–§3.3）

每个候选切片按三维打分（高 / 中 / 低），选题顺序：**先补阻断 V1.0 演示的闭环缺口 → 再补已声明未注册的契约命令 → 再补体验与覆盖率**。

| 维度 | 高 | 中 | 低 |
|---|---|---|---|
| 价值（V） | 直接命中 `docs/02:14` §1 V1.0 范围；真机端到端闭环必经 | 补齐已有闭环的边缘能力（分页、过滤、错误态） | 内部整洁、文档/重构类 |
| 风险（R） | 数据丢失、安全、不可逆外部操作、契约升版、迁移 | 多端（后端 + ACL + 前端 allowlist）同步 | 单端、纯展示、单测可覆盖 |
| 成本（C） | 需新契约 additive + 新迁移 + 多端落地 | 已声明命令注册 + 后端运行时 + 页面接入 | 单端微调 / 脚本与证据 |

排序规则：V 高且 R 高的前置（风险前置）；V 高 C 低的快速取胜优先排进迭代前段；V 低的债务类工作按域前置到对应业务切片，不集中压到 E5。

| 象限 | 数量 | 本轮动作 | 依据 |
|---|---|---|---|
| NEED_TASK | 8（TC-132…139） | 第一优先：逐簇补任务卡，承接 S1–S3 已实现主体；对应场景挂进切片 | `cases/gap-report.md` |
| READY | 91 | 按 V1.0 范围命中度挑选；优先 defect/rework、notification、assignment/dispatch、artifact/handoff、workspace、release 域 | `cases/INDEX.md` 域分布 |
| NEED_CASE / BACKLOG | 0 | 本轮不产生新缺口象限；新增能力必须同步挂七要素场景 | `docs/47` §3.2 |

可演示增量纪律：① 每个切片是端到端可演示单元（后端 + ACL + 前端页面或可见状态），不按前后端墙式切分；数据丢失/安全/不可逆操作改动需第二人复核（`docs/13` §4）。② 当天增量当天真机验收，不降低验收标准追进度；Slip 顺延并在切片记录注明原因（`docs/12` §2）。③ 每个迭代收尾留一个 Demo 切片：全链路真机走通 + 录屏 + 冒烟回归 exit 0 + 缺口账刷新。

#### 4.2 容量台账校准依据与任务卡落地（原 §3.4–§3.5）

生效规则见正文 §5.2；下表为校准依据，供复核容量假设时对照（不是第二套标准）。

| 参数 | 校准依据 |
|---|---|
| 日产出 1–3 切片/天 | M1–M3 原定 2026-12-30→2027-01-19，实际 12-18 全部完成；12-23 一天推进内置工作流 3 切片 + 更新器 + 迁移修复 |
| 迭代粒度 1 周 ≈ 1 主题 | `docs/13` §1；`docs/12` §5.2 |
| 场景上限 ≤6（E5 复核类 ≤8） | 上游两轮评审的容量约束 |
| 命令阈值 ≤8（Q4） | 六处同步成本实测；超出按附录 3 ①类顺序顺延下一可用工作日 |
| 估点 SP 1/2/3、偏差 >30% 进风险台账 | `docs/46` §4.1；`scripts/velocity_report.py --week` |

**任务卡九项（`docs/46:209–216` §4.1）**：表头 8 项——迭代、优先级、领域、负责角色、验收角色、估点（SP）、依赖、挂载用例；正文 4 节——`## 目标`（一句话可验证）、`## 实现范围`（文件/模块落点，须在 write_scopes 内）、`## 挂载用例`（独立成节，精确到场景 `TC-nnn.SNN`，来源 `cases/<域>/TC-nnn.yaml`）、`## 完成定义`（门类别 A/B/C 与 `gate.json` 的 cases 结论要求）。卡内 `| 状态 |` 行保留，`tests/test_task_readiness.py` 断言卡片状态 == `tasks.yaml` 生命周期。

**领卡与流转**：切片开始前由实现者 claim（`scripts/state_append.py --op claim`，含 claim_epoch、owner_machine、worktree_id、base_sha、tier、verification_matrix、dor_selfcheck）；完成由验收角色复核，`scripts/state_project.py --check` 投影一致后才允许 complete。

#### 4.3 迭代依赖与失败处置（原 §4.1–§4.6）

| 迭代 | 进入依赖 | 已知失败模式 → 处置 |
|---|---|---|
| E1 | M3 收口基线（`main` HEAD）；`builtinWorkflow.list/adopt` 后端已可用 | 命令批量过大 → 按 ≤8 阈值分批、顺延只落下一可用工作日；命令语义与 schema 字段不符 → 逐项核对；发布/废弃并发 → 沿用进程级写锁 + 名称唯一校验，不得回退 |
| E2 | E1 列表分页与任务/迭代更新已落地；状态机与事件计数规则不变 | 契约命令面扩大、六处同步易漏 → 按 §5.3 七步逐项核对；`closed` 证据依赖真实 Git commit，外部 Host 不可用 → 降级后端真机脚本断言并标注 |
| E3 | E2 返工升级事件可作为 `rework_escalated` 源；E1 资产/任务页面可作为跳转目标 | 通知源必须在已提交领域事件上投影 → 不得在 Host 回调线程同步发 OS 通知；本轮不接 OS 插件（工具链/权限面）；偏好字段预留 ≠ OS 投递已兑现（O3） |
| E4 | `docs/49` 决策卡待 D2 签署；签名未到位时演练按 ad-hoc 路径执行并标注 | 更新器是新供应链能力（可替换 UI/内容）→ 信任根钉二进制、路径白名单、逐文件哈希、仅 daemon 允许 0755 必须保留（`docs/48` §8）；GitHub Releases 国内可用性为已知限制（`docs/48` §10.5） |
| E5 | E1–E4 全部收口；签名状态（正式/ad-hoc）如实记录 | 观测性/隐私/性能复核历史数据可能不足 → 先按七要素补场景再固化，不放宽断言；单切片复核场景 ≤8，超出顺延下一工作日 |

#### 4.4 风险缓解动作（原 §8.1–§8.2）

| 风险 ID | 描述（`docs/18`） | 信号 | 缓解动作 | 承接 |
|---|---|---|---|---|
| RISK-001 | ACP v1/v2 语义与 Host Profile 不一致 | Prompt/State/Resume 语义不匹配 | 锁定 ACP v1，v2 默认关闭；与真实 Host 协商后再议 | 全程；E5 复测 |
| RISK-002 | Host 会话不支持恢复 | resume unsupported/error | capability gate；每次 resume 视为新 Attempt，不宣称连续会话 | E3 |
| RISK-003 | Host 活动事件不足以形成 Artifact 证据 | 只有文本输出无文件事件 | 证据三源合一：输出 Schema + 文件系统扫描 + 人工确认 | E2 |
| RISK-004 | 外部派发结果无法判断 | Daemon crash window；结果未知 | 幂等键 + `dispatch_unknown` + 人工确认；不承诺外部 exactly-once | E2/E3 |
| RISK-005 | Employee Session 上下文混用 | 跨项目文件/历史注入 | Project Scope 隔离；跨项目仅 Artifact-only 受控共享 | E3 |
| RISK-006 | 多 Agent 并行写同一目录冲突 | dirty tree/overwrite/conflict | Git Worktree 隔离；并行写阻断或显式串行共享锁 | E1/E5（已 PASS，保持回归） |
| RISK-007 | QA 缺陷与修复轮次失去追踪 | 重跑覆盖旧 QA 结果 | 每轮新 generation/Attempt/新 commit；旧轮次证据保留 | E2 |
| RISK-008 | 任务清单大于团队容量 | P0 spillover；切片积压 | 按 §5.2 台账记录估点与退出条件；超容量以 Unknown 上报 | 全程 |
| RISK-009 | Desktop/Daemon 生命周期不一致 | app exit 导致 Host orphan | 监督器 + 显式 Unknown；恢复边界 E3-D3 定稿、E5-D1 故障注入复核 | E3/E5 |
| RISK-010 | CLI path/version/认证变化 | 路径失效/upgrade；auth 阻断 | fingerprint 与 health/auth 分离；历史绑定保留；版本漂移即刷新 fixture | E1/E5 |
| RISK-011 | Host 权限边界弱于产品预期 | Host 不支持 sandbox/permission | 按 profile 分级 enforced/best-effort/unsupported；不宣称统一强沙箱 | E3/E5 |
| RISK-012 | 原型被误当真实功能 | demo 状态无后端证据 | API/页面映射核对；原型免责声明；验收必须有后端证据 | E1/E5 |
| RISK-013 | Worktree 创建/清理失败 | `git worktree list` 与 DB 不一致 | 幂等 workspace operations；不一致停止并进人工清理队列，不 force-remove | E1 |
| RISK-014 | Artifact 引用失效或内容被改写 | hash mismatch/missing file | SHA-256 校验、原子写入、引用检查；`artifact.open` 篡改检测 | E1/E2 |
| RISK-015 | 本地凭证泄漏 | token 进入 DB/日志 | secret redaction；诊断/通知/payload 脱敏；OS 凭证存储需求登记后置 | E3/E5 |
| NR-01 | 更新器供应链（坏包/密钥泄露/路径逃逸） | 包篡改、索引回滚、非允许路径出现可执行位 | 信任根钉二进制；detached 签名；seq 水位；路径白名单 + 逐文件哈希；根密钥离线 + 轮换流程 | E4 |
| NR-02 | 容量高估导致 Slip | 单切片超 1 天未演示；积压 >3 | 按 §5.2 校准；每日卡点；降级或顺延，不降验收标准 | 全程 |
| NR-03 | 外部 Host 不可用/拒答/配额耗尽 | refusal、-32603、quota exhausted | 真机标注环境状态；后端真机脚本兜底；不记为产品缺陷；成本/配额入 §11.3 | 全程 |
| NR-04 | 契约 additive 膨胀失控 | 命令/事件/`$defs` 持续增长、schema 失配 | 每轮升版复核必要性；复用既有 `$defs`；守卫计数 + schema.sql 同步 | 全程 |
| NR-05 | 新旧客户端/数据目录不兼容 | 旧客户端读新 schema 崩溃 | 单向升级 + 显式拒绝；expand-contract；回滚前 schema 预检 | E4/E5 |
| NR-06 | 签名证书不到位阻塞发布 | 无证书；Gatekeeper/SmartScreen 拦截 | 提前采购决策；未到位前 ad-hoc 仅内部分发并标注 | E4/E5 |
| NR-07 | 通知投影器成为一致性单点 | 重启后通知缺失或重复 | 事件驱动投影 + 双去重 + cursor 同事务；重启补拉验证纳入 E3 验收 | E3 |
| NR-08 | 发布验收域遗漏导致 RC 不成立 | 备份/诊断/许可证任一域无真机留证 | §7.3 G7 逐项核对；E5-D2/D3/D4 锁定三域 | E5 |

#### 4.5 技术债观察项 TD-07–TD-10（原 §7.5）

> 编号说明：原稿用 D7–D10，与本稿 §3 的矩阵域编号 D1–D12 冲突，此处统一改记 TD-07–TD-10。

| # | 项 | 来源 | 承接 |
|---|---|---|---|
| TD-07 | `docs/MANIFEST.md` schema 版本落后于 `migrations/`（现写 1.4.0，实际 1.6.0） | `docs/48` §15 | E5-D4 |
| TD-08 | 手册 v2.0 原文缺失，内置工作流一致性基准为 expected-manifest + TC-132~139 | M3 §13.1/§13.3 | 输入缺口：原文到位后回补逐字段复核；不阻塞本轮 |
| TD-09 | 错误态直接暴露底层 DB 文案（如 FK constraint failed） | M3 §12.4 | E2-D2 入参层转 `IPC_INVALID_ARGUMENT` 友好错误；E3 同类复核 |
| TD-10 | 骨架团队出现在目标团队草稿下拉等 UI 过滤问题 | M3 §12.4 | E1-D4 下拉过滤修复并写入退出条件 |

#### 4.6 度量基线明细（原 §9.1–§9.2）

| 进度指标 | 定义 / 来源 | 目标基线 |
|---|---|---|
| 切片完成率 | 当天演示 PASS 切片数 / 计划切片数（`gate.json`） | 每迭代 ≥80%；未完成顺延并注明原因 |
| 迭代退出条件达成 | §6 各迭代退出条件逐条核对 | 收口切片全部勾选 |
| 缺口账迁移 | `cases/gap-report.md` 象限变化 | E5 收口 NEED_TASK = 0 |
| 演示留证覆盖 | 有截图/录屏 + `gate.json` 的切片占比 | 100%（轻量 3 步底线） |
| 估点偏差 | 计划 SP / 实际 SP；顺延切片数 | 每迭代收口记录；偏差 >30% 进风险台账 |

| 质量指标 | 定义 / 来源 | 目标基线 |
|---|---|---|
| 守卫绿数 | Rust fmt/clippy/`test --lib`、前端 typecheck/lint/test/build、Python 契约/schema/编码/用例/lint | 全绿；红灯按 §9.3 前置转绿或显式登记 |
| client 场景 PASS | harness 固化的 V1.0 范围场景通过数 / 总数 | E5 给出明确通过/未覆盖账，不宣称全绿 |
| 缺陷逃逸 | 返工后仍流出的缺陷数（M-04 口径） | 参考 M-04，缺数据返回 null 不伪造 |
| 更新质量信号 | `update.activation.success_rate` / `rollback.count` / `blacklist.count` / 下载失败码分布（`docs/48` §10.3） | E4 演练可读取；激活率红线在发布说明定义 |
| 内置工作流度量 | M-01 一次通过率、M-02 返工率、M-03 门禁周期、M-04 逃逸缺陷率、M-05 升级按期解决率、M-06 证据完整度、M-07 回归自动化覆盖、M-08 自动回滚成功率 | `scripts/workflow_engine/metrics.py` 只读计算；缺数据 null |

产品价值与外部依赖度量见 §11.3（本稿已含），不在此重复。

#### 4.7 上游评审闭合条目与三轮记录（原 §11–§12）

上游 v1.0.0 经两轮审核，闭合条目全部「已改」、无未采纳项；本稿承接其结论，落点已迁移到本稿章节（下表给迁移后的位置，便于追溯）。

| 条目 | 一句话结论 | 本稿落点 |
|---|---|---|
| P0-1 已声明未注册命令全量盘点 | 78 项逐条标注 ①落地 43 / ②后置 23 / ③待评估 12 | 附录 3 |
| P0-2 E5 切片超载 | 红灯按域前置；自动化拆 E1-D5 离线固化 + E5 分批；用例上限入容量规则 | §9.3、§5.2、§6.2 |
| P0-3 备份/诊断/SBOM 三域无切片 | 各有切片与真机/脚本验收；G7 补三域物料 | §6.2 E5-D2/D3/D4、§7.3 |
| P0-4 任务卡与看板落地机制缺失 | 九项模板 + claim/complete 流转 + `gate.json` | 附录 4.2、§13.4 |
| P1-1 通知保留与归档策略 | 90 天/10,000 条、归档已读、critical/attention 未读不自动删 | §6.2 E3-D1、§7.3 G2 |
| P1-2 OS 偏好与基线取舍 | 偏好本地存盘兑现契约承诺，OS 投递后置 | §6.2 E3-D2、§12.1 O3 |
| P1-3 两条遗留观察项无落点 | 错误文案入 E2-D2；骨架团队下拉入 E1-D4 | 附录 4.5 TD-09/TD-10 |
| P1-4 其余 7 条 case_lint warning | 逐项归属，无页面归属者登记「不收敛 + 理由」 | §9.4 C10、§6.2 E1-D5 |
| P1-5 治理资产同步未进切片 | ADR-0021、docs/11 §9、runbook、docs/23 四处同步 | §6.2 E4-D4 |
| P1-6 性能无量化阈值 | 查询 p95<200ms、冷启动不阻塞交互；越界即失败 | §8 性能行、§6.2 E5-D4 |
| P1-7 daemon 崩溃恢复只标 E5 回归 | in-flight 恢复或转 Unknown 边界 E3 定稿、E5 故障注入复核 | §6.2 E3-D3/E5-D1、RISK-009 |
| P1-8 两次契约升版规则未统一 | 七步同步清单 + 版本号守卫递增 | §5.3 |
| P1-9 外部 Host 成本/配额/成功率缺指标 | stop_reason 分布、配额耗尽次数、可用性比例；缺数据 null | §11.3、NR-03 |
| P1-10 可观测性用例未挂接 | TC-024 入 E3、TC-122/124 入 E5 | §6.2 E3-D1/E5-D3 |
| P1-11 T15 决策准则缺失 | 给判据 + 决策时点（E1 收口） | §9.1 T15、§6.2 E1-D5 |
| P1-12 版本切点未对照版本策略 | 切点对照 semver 与交付清单，最终由负责人定 | §7.1、§12.1 O1 |
| P2-1/G15 i18n 未声明非目标 | V1.0 仅中文 UI，多语言显式后置 | §2.2 N9 |
| P2-2 切片日期落在周末 | 全部按工作日排期并标注星期 | §5.2、§6.2 |
| P2-3 隐私审查可合并表述 | 更新 notes/通知/诊断包/Artifact 元数据并一条宽口径 | §8 安全隐私行、§6.2 E5-D4 |
| P2-4 TC-137 挂 E1 但无动作 | E1-D4 增补节点-岗位版本匹配联动复核 | §9.4 C8 |
| P2-5 签名分支未写死 | 正式签名 / ad-hoc 两条路径各自验收口径写清 | §6.2 E4-D5 |
| G1–G15 遗漏清单 | 人力容量、备份恢复、诊断导出、许可证 SBOM、日志可观测、崩溃恢复、并发压测、隐私宽口径、发布说明/手册、任务卡落地、成本配额、通知保留、多机预留、工具链锁定、i18n —— 逐条已给落点 | §5.2/§6.2/§7.3/§8/§9/§11.3 |
| Q1/Q3/Q10 待评估命令判据 | 补 ASG 三步核对、`execution.createRun` 边界、`integration.get` 对照基准 | 附录 3 A.3.6 |
| Q2 E5-D3 四主题过载 | TC-138 补卡前移 E1-D5；E5-D3 只留诊断导出 | §6.2 E1-D5/E5-D3 |
| Q4 命令注册缺阈值 | ≤8 个/切片，超出按 ①类顺序顺延 | §5.2 |
| Q5 错误码/日志可读性 | 落 E5-D4，对照 `docs/11` §7 | §8、§6.2 E5-D4 |
| Q6 任务卡正文节数 | 正文 4 节，`## 挂载用例` 独立 | 附录 4.2 |
| Q7 `scheduler.queue` 引用不准 | 改引 `docs/03:915/927/928` | 附录 3 A.3.6 |
| Q8 隐私回归无场景点 | 无现成场景的脱敏点随切片补挂，不以 TC-038 覆盖全部 | §8、§6.2 E5-D4 |
| Q9 9 条 warning 构成 | 9 = 2（C1，E1-D4 闭环）+ 7（C10，E1-D5） | §9.4 C1/C10 |
| Q10/G8 隐私与集成基准 | 见上 Q10 行与 G8 行 | 附录 3、§8 |

| 轮次 | 规划者动作 | 审核者结论 | 主要修订 |
|---|---|---|---|
| 第 1 轮 | 产出首版主结构（10 节） | 有条件通过；事实核查 25 条 2 FAIL（78 方法仅盘 14；三验收域无切片）；P0×4、P1×12、P2×5、G1–G15 | 未入面方法全量 comm 盘点；E5 红灯与自动化按域前置；三验收域补切片；任务卡机制；G1–G15 逐条落点 |
| 第 2 轮 | 重排切片表，新增附录与吸收对照表 | 有条件通过；P0 全闭（P0-2/P0-4 带保留）；新增 P1×5、P2×5，必改 8 条 | 78 方法分 ①43/②23/③12；TC-138 前移；命令阈值与顺延规则；错误码落点；warning 构成拆分 |
| 第 3 轮 | 闭合 8 条必改与 Q8/Q10，转可发布形态 | 定稿，待产品与技术负责人签署 | O1–O5 为签署时拍板项 |

#### 4.8 旧 backlog 处置（原 §2.3）

| 处置动作 | 规则 |
|---|---|
| 保留 | 旧任务卡、用例库、证据原地保留，编号与 `traceability.csv` 引用不失效 |
| 不重写 | 已完成的旧任务只做逆向回填（把实际行为固化成用例），不重做实现 |
| 重新挑选 | 仅当簇同时满足：命中 V1.0 范围、在当前单机 MVP 可验证、在 `cases/gap-report.md` 进入 READY/NEED_TASK，才拆新切片任务卡 |
| 隔离登记 | 新切片任务卡与旧 I1.x 任务池分开登记；旧任务保持 backlog 原状，不领取 |

### 附录 5 评审结论与闭合状态（原 REVIEW-M4-003 并入）

> **沿革**：本稿三轮互评与签署前订正的原始记录原以独立文件 REVIEW-M4-003 承载（376 行，SHA-256 `976114c254e1393462eb9a73c90e95a57540da93951a509c3a6d6dfca2eb980e`），该文件已压缩为本节并退役，不再存在对应路径。正文出现的 `R2-n` / `N-n` / `F2-n` 条目号均指本节所列条目；结论以本稿正文为准。

| 轮次 | 结论 | 主要意见 | 闭合状态 |
|---|---|---|---|
| 第 1 轮 | 有条件通过 | P0 11 条：P02 五步向导、P12 分配面板、P15 中断恢复、P10 执行中心、P23 通知收件箱、P03 需求详情、P17 项目页等无真实承载；P1/P2 17 条；断言抽查 18 条 2 FAIL、3 待核实 | 全闭：切片改为「页面 + 所需命令 + 验收」成对交付，11 条 P0 逐条指到 §6.2 切片，页面增量进当天可演示项 |
| 第 2 轮 | 有条件通过 | 11 条 P0 闭环成立；新增 R2-1…R2-12（P1×6 / P2×6，必改 8 条）；F2-9/F2-10/F2-11 FAIL | 已改 10、部分改 2（R2-3 矩阵计数、R2-12 残留占位），后由 V3-2 与 N1/N3 闭合 |
| 第 3 轮 | 有条件通过 | 事实抽查 10 条 PASS 8 / FAIL 2（§3.13 计数、星期标签 off-by-one）；R2 无未改与回退；签署前必改 3 条 | 已闭：计数按逐行清点回填 1/33/1/20/2（§3.13）；星期标签按 `date -j` 实测订正；附录 1 占位回填 |
| 第 4 轮（签署前订正） | 订正闭合，准予签署 | N1 计数、N2 日历、N3 占位与 D4 对齐、N4 `permission.resolve` 落点、N5 历史引用括注 | 全闭，逐条见 §13.5 |

**未闭合项（转入正文追踪，不在本节闭环）**：① ③类 12 个未入面命令的最终归类待 E1-D5/E2-D3/E3-D5 决策时点收口（附录 3 A.3.6）；② 33 条「部分」的 Rust 落地度待 E1-D5/E5-D5 实测回填（§3.13 注、附录 1 末列）；③ O1–O9 待产品与技术负责人签署时拍板（§12）；④ 容量按单人单机假设，外部 Host 长期不可用可能滑到 W6（§10.2 NR-03）。

**已知口径分歧（已裁定，不回改）**：审核回执所附星期表与系统日历差一日（如 01-04 实为周一调休上班日、01-01 实为周四）；本稿一律以 `date -j` / Python `datetime` 实测为准。审核回执给出的能力计数 31/19 与逐行清点不符，已按「部分 29 + 待核实 4 = 33、未开始 20」订正（清点过程见 §3.13 注）。

---

## 变更记录

| 日期 | 版本 | 变更 | 追溯 |
|---|---|---|---|
| 2026-12-25 | 0.5.0 | 合并上游草稿 PLAN-M4-001 的工程主干内容为附录 4（4.1–4.8），全部外部指针改为文内引用；上游文件已删除，本稿自此自包含 | 被合并文件 `PLAN-M4-001-post-MVP-roadmap.md`，90 KB / 720 行 / v1.0.0，原 SHA-256 `11c2aeb3f6620c2ab211ea901905974d2492fe27f5efa4f80814f89c4e0170ab` |
| 2026-12-25 | 0.6.0 | 合并并删除 REVIEW-M4-003（压缩为附录 5「评审结论与闭合状态」，正文评审指路改为自述结论或本稿条目号）、合并并删除 PLAN-M4-001（工程主干并入附录 4）；`docs/iterations/` 仅余本稿，全文无指向已删文件的可查路径；`docs/FILE_INDEX.txt`、`docs/SHA256SUMS.txt` 同步 | 被删文件：`REVIEW-M4-003-iteration-plan.md`（376 行，SHA-256 `976114c254e1393462eb9a73c90e95a57540da93951a509c3a6d6dfca2eb980e`；并入前 375 行版本 SHA-256 `f552240d5b599b3e67e344e1fd2f864bbb895045f2ad58e5d30f97062f2cc1a4`）、`PLAN-M4-001-post-MVP-roadmap.md`（720 行 / 90 KB，SHA-256 `11c2aeb3f6620c2ab211ea901905974d2492fe27f5efa4f80814f89c4e0170ab`） |
