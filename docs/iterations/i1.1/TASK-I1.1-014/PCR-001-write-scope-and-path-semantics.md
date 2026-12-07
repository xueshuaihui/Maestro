# PCR-I1.1-014-001 — 写范围、路径语义与设计引用补全（D2）

| 字段 | 记录 |
|---|---|
| PCR ID | `PCR-I1.1-014-001` |
| 任务 | `TASK-I1.1-014`（Ant Design v6 集成与 Maestro Design System） |
| 决策级别 | **D2（计划/契约变更）** —— `docs/42_任务细化决策分级与人类审批边界.md` |
| 提出 | Task Planner（DoR 检查发现基线冲突，2026-12-07） |
| 审批人 | 项目维护者（用户在 WorkBuddy 会话中明确批准，2026-12-07 22:35 GMT+8） |
| 审批结论 | **批准**：写范围修正为下列六项；`src/features/` 语义同 002 解释；补 FE-001/FE-002 设计引用。AC 不变，不触发 D3 |
| 状态 | `APPROVED` / `APPLIED`（本 state PR） |

## 1. 变更内容

| 项 | 变更前 | 变更后（已批准） |
|---|---|---|
| 写范围 | `[src/features/]` | `[src/src/shared/ui/, src/src/shared/theme/, src/src/features/, src/, .github/workflows/, docs/]` |
| `src/features/` 语义 | 字面 repo-root 目录（不存在） | 解释为 pnpm workspace `src/` 内的 feature 目录，即 `src/src/features/`（与 `PCR-I1.1-002-001` 同口径） |
| 设计引用 | `docs/02`、`docs/04`、`docs/05`、`docs/14`、`docs/15` | 追加 `docs/24_前端技术架构与实现规范.md`（FE-001）、`docs/28_UI组件库与Maestro设计系统.md`（FE-002）——本任务的直接规范来源，原条目缺漏 |
| 后续迭代证据 | 无 | `docs/iterations/i1.1/TASK-I1.1-014/`（含 PCR、冻结执行计划、证据与 verifier 轮次），由 `docs/` 覆盖 |

## 2. 事实依据（实测，非推断）

- `b012467` 起 repo-root 不存在 `src/features/`：`ls -d src/features` → 无此目录；前端源码位于 `src/src/`，`src/pnpm-workspace.yaml` 的 `packages` 为 `['.']`（D-K2：workspace 根在 `src/`）。
- 卡片交付物含“锁定依赖”：必须改 `src/package.json` 与 `src/pnpm-lock.yaml`（写入 `@ant-design/icons`），二者均在 `src/` 而非 `src/features/`。
- FE-001 §2.4 / FE-002 §4 要求组件层落在 `shared/ui/antd/`、`shared/ui/maestro/`、`shared/theme/`；`@maestro/ui` 入口需 `src/tsconfig.json` 的 `paths` 与 `vite.config.ts` 的 `alias` 配合。
- AC-04「CI 运行组件测试」必须改 `.github/workflows/ci.yml` 的 `node` job（当前仅 install / typecheck / unit test / license 四步，无组件测试步骤）。
- 卡片完成定义要求“同步 FE-001/FE-002，antd 升级策略有 ADR”：写 `docs/` 下的规范修订与 ADR 是交付物本身，不是附带物。

## 3. 备选方案与被否理由

| 方案 | 结论 | 理由 |
|---|---|---|
| A. 保留 `src/features/` 字面范围 | 否 | 目录不存在；无法新增依赖、主题、组件层、CI 步骤与 ADR，交付物不可达 |
| B. 只扩到 `src/`，跳过 CI 与 docs | 否 | AC-04 直接要求 CI 运行组件测试；完成定义要求同步 FE-001/FE-002 与 ADR，跳过即 AC 不可验 |
| C. 六项写范围 + 路径语义 + 补设计引用（采纳） | 是 | 与 D-K1/D-K2 一致，含全部交付物，AC 不变 |

## 4. 影响与残余风险

- **影响**：实现期可新增 `shared/ui`、`shared/theme` 组件层，`src/` 依赖与配置，CI 组件测试步骤，`docs/` 下 PCR/计划/证据/ADR/规范修订。
- **残余风险**：范围较宽，CR 须逐文件核对是否落在六项内；任何 IPC/Schema/事件契约变更不在本 PCR 授权内（本任务不涉及）。功能 PR 不得私改 `docs/tasks/tasks.yaml` 的状态字段（须走 state PR）。
- **可逆性**：删除新增文件、回退 tasks.yaml/卡片字段与 checksum 条目即可恢复原基线。
