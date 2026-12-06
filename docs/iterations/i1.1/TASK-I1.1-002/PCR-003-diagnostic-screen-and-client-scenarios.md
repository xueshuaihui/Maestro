# PCR-I1.1-002-003 — 真实 in-app 诊断页与三条客户端场景冻结（D2）

| 字段 | 记录 |
|---|---|
| PCR ID | `PCR-I1.1-002-003` |
| 任务 | `TASK-I1.1-002` |
| 决策级别 | **D2（计划冻结/契约基线变更）**；不改 AC，不触发 D3 |
| 提出 | Task Planner（DOC-44 要求真实 in-app developer/diagnostic screen，2026-12-07） |
| 审批人 | 项目维护者（用户在 WorkBuddy 会话中明确批准全部三项 PCR，2026-12-07 00:23 GMT+8） |
| 审批结论 | **批准**：在真实应用内提供诊断页，冻结三条场景的可观察 expected/actual 口径；证据必须来自真实 Tauri 客户端 |
| 状态 | `APPROVED` / `APPLIED`（正式冻结在 claim 后生成的 TASK-EXECUTION-PLAN.yaml） |

## 1. 变更内容

| 项 | 变更前 | 变更后（已批准） |
|---|---|---|
| 客户端入口 | 卡上仅写“Maestro Desktop Client：功能页面或开发诊断页” | 冻结为真实 Tauri app 内的 developer/diagnostic screen（`State Matrix` / `Build & Runtime` 区域） |
| 场景 01 | 冷启动可交互（抽象描述） | 从真实窗口启动开始计时，Window 可见后导航可点击、当前路由可观察、无 loading 卡死 |
| 场景 02 | loading/empty/error/offline 状态（抽象描述） | 诊断页四态按钮逐一触发，观察四条状态文案与当前路由/数据区状态逐字匹配；四态均由真实应用状态机产生 |
| 场景 03 | 无模拟运行状态（抽象描述） | 检查构建身份与运行进程：窗口进程为真实 app bin，状态来自 `system.getStatus`/`system.getVersion` 的真实回包；禁止原型 HTML、mock server、截图审阅或 API-only 证据 |
| 证据口径 | 未冻结 | 构建身份、进程名、OS/架构、场景 expected/actual、截图/录屏、脱敏日志、证据引用全部必须绑定 PR Head SHA |

## 2. 事实依据（实测）

- `docs/prototype/README.md` 明确 `maestro_v3_2_prototype.html`（P00–P16）与 `maestro_v3_3_supplemental_pages.html`（P17–P23）**只做交互示意**，不连接 Daemon、SQLite、ACP 或 Git；实现以 `docs/03`、`docs/24`、`contracts/` 为准。
- TASK-I1.1-002 卡片 `client_validation.mock_can_support_unit_tests_but_never_counts_as_client_operation_evidence: true`、`real_app_required: true`；`docs/44` 禁止 mock/API-only/截图审阅替代真实客户端操作。
- `b012467` 树上不存在可启动的 `maestro_desktop_client`；诊断页须由本任务在真实 app 内实现，不能借用 I0.1 Spike Harness（其 adapter 域只认 TASK-I0.1-*）。

## 3. 备选方案与被否理由

| 方案 | 结论 | 理由 |
|---|---|---|
| A. 用原型 HTML 做客户端 Gate | 否 | 与 `docs/prototype/README.md` 和 AC-03 直接冲突；无真实代码路径 |
| B. 用 I0.1 Spike Harness 加载 002 adapter | 否 | 001 实测 Harness 的 `is_task_dir_name` 只认 TASK-I0.1-*，注册会被拒；且其本身只是 Harness，不是 `maestro_desktop_client` |
| C. 在真实 app 内建诊断页并冻结四态/构建身份（采纳） | 是 | 满足 DOC-44 的“无功能页面时用真实 in-app developer/diagnostic screen”；全部场景走真实代码路径 |

## 4. 影响与残余风险

- **影响**：实现期需提供诊断页与四条可观察状态；不新增正式 command/event/schema，优先复用 `system.getStatus` / `system.getVersion`。
- **残余风险**：若实现期发现必须新增命令字段或改 AC，须升级为 D3 Decision Brief 并由维护者批准；不得在功能 PR 中私改。
- **可逆性**：诊断页文案与状态按钮可独立调整；删除诊断页即回退（但客户端 Gate 随之失效）。
