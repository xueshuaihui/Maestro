# PCR-I1.1-002-001 — 写范围与路径语义修正（D2）

| 字段 | 记录 |
|---|---|
| PCR ID | `PCR-I1.1-002-001` |
| 任务 | `TASK-I1.1-002` |
| 决策级别 | **D2（计划/契约变更）** —— `docs/42_任务细化决策分级与人类审批边界.md` |
| 提出 | Task Planner（DoR 检查发现基线冲突，2026-12-07） |
| 审批人 | 项目维护者（用户在 WorkBuddy 会话中明确批准，2026-12-07 00:23 GMT+8） |
| 审批结论 | **批准**：将任务写范围与路径语义修正为下列五项；AC 不变，不触发 D3 |
| 状态 | `APPROVED` / `APPLIED`（本 state PR） |

## 1. 变更内容

| 项 | 变更前 | 变更后（已批准） |
|---|---|---|
| 写范围 | `[src/features/]` | `[src/src/features/, src/, src-tauri/, .github/workflows/, docs/iterations/i1.1/TASK-I1.1-002/]` |
| `src/features/` 语义 | 字面 repo-root 目录（实际不存在） | 解释为 pnpm workspace `src/` 内的 feature 目录，即 `src/src/features/`；`src/` 为 D-K2 批准的 workspace 根 |
| 可写入文件 | 仅 feature 源文件 | 前端入口与脚本（`src/`）、Tauri v2 壳与配置（`src-tauri/`）、CI（`.github/workflows/`）、任务证据目录 |

## 2. 事实依据（实测，非推断）

- `b012467` 树上不存在 repo-root `src/features/`；前端源码位于 `src/src/`，配置在 `src/package.json`、`src/tsconfig.json`。
- `src/tsconfig.json` 的 `rootDir: src`、`include: src/**/*.ts` 不覆盖 repo-root `src/features/`。
- `src-tauri/Cargo.toml`（001 交付）明确 `tauri` 依赖由 002+ 引入；无 `tauri.conf.json`、无 bin，当前无法产出可安装 Desktop skeleton。
- 任务交付物为“可安装 Desktop skeleton”，且客户端 Gate 要求真实 `maestro_desktop_client`；严格原写范围不可满足。

## 3. 备选方案与被否理由

| 方案 | 结论 | 理由 |
|---|---|---|
| A. 保留 `src/features/` 字面范围 | 否 | 目录不存在，无法编译，无法交付可安装 app；会造成范围外 diff 或交付失败 |
| B. 把 feature 源码塞进 `src/features/` 并改 tsconfig | 否 | 仍无法新增 Tauri 壳、CI 与证据目录；且要改 `src/` 已越界 |
| C. 修正五项写范围并明确路径语义（采纳） | 是 | 与 D-K1（Tauri 标准布局）/D-K2（pnpm 根在 `src/`）一致；改动可逆 |

## 4. 影响与残余风险

- **影响**：实现期可新增 `src-tauri/` 最小壳、前端入口、lint 配置、CI 步骤和本任务证据；不改产品 AC、不改正式 contracts/Schema/IPC。
- **残余风险**：范围扩大后须由 CR 逐文件核对是否落在五项内；任何契约字段变更另立 D2 PCR，功能 PR 不得私改 `docs/tasks/tasks.yaml` 状态字段。
- **可逆性**：删除新增文件、回退 tasks.yaml/卡片字段即可恢复原基线。
