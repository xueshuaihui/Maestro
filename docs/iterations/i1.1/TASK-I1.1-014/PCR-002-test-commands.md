# PCR-I1.1-014-002 — 测试命令可执行化（D2）

| 字段 | 记录 |
|---|---|
| PCR ID | `PCR-I1.1-014-002` |
| 任务 | `TASK-I1.1-014` |
| 决策级别 | **D2（计划/契约变更）** |
| 提出 | Task Planner（DoR 检查发现命令在仓库根不可执行，2026-12-07） |
| 审批人 | 项目维护者（用户在 WorkBuddy 会话中明确批准，2026-12-07 22:35 GMT+8） |
| 审批结论 | **批准**：三条测试命令改为 `pnpm --dir src …` 形式；AC 不变 |
| 状态 | `APPROVED` / `APPLIED`（本 state PR） |

## 1. 变更内容

| 项 | 变更前 | 变更后（已批准） |
|---|---|---|
| 组件/单元测试 | `pnpm test -- --runInBand` | `pnpm --dir src test` |
| Lint | `pnpm lint` | `pnpm --dir src run lint` |
| 类型检查 | `pnpm typecheck` | `pnpm --dir src run typecheck` |

不改 `src/package.json` 现有 script 语义（`test` 仍为 `tsc -p tsconfig.json && node --test "dist/*.test.js"`）；实现期仅按需扩展 `tsconfig.json` 的 `jsx`/`include` 以纳入 `.tsx` 组件测试（D1 内部选择）。

## 2. 事实依据（实测）

- 仓库根无 `package.json` / `pnpm-workspace.yaml`；在 `D:\WWW\Maestro` 执行 `pnpm test -- --runInBand` 实测报错：
  `ERR_PNPM_NO_IMPORTER_MANIFEST_FOUND — No package.json ... was found in "D:\WWW\Maestro"`。
- `--runInBand` 是 Jest 参数；本项目测试运行器为 Node 内置 `node --test`（Node v22.23.4），不接受该参数。
- 与 `TASK-I1.1-002` 采用同一口径（`PCR-I1.1-002-002`），已完成并通过 Gate，属既有基线而非新决策。

## 3. 备选方案与被否理由

| 方案 | 结论 | 理由 |
|---|---|---|
| A. 仓库根新增转发 `package.json` | 否 | 突破 D-K2，制造双 workspace 歧义 |
| B. 保留原命令并在 CI 里 `cd src` | 否 | `--runInBand` 仍不被 `node --test` 支持，本地不可执行 |
| C. `pnpm --dir src …`（采纳） | 是 | 可执行、与 workspace 布局一致、与 002 基线一致 |

## 4. 影响与残余风险

- **影响**：CR/QA/Gate 按新命令记录 exit code 与测试 ID 证据。
- **残余风险**：组件测试若需 `.tsx` 编译，须扩 `tsconfig.json`（`jsx: react-jsx`、`include` 加 `src/**/*.tsx`），并有单测守护，避免影响既有 `.ts` 测试产物路径。
- **可逆性**：回退 tasks.yaml 与卡片命令字段即可。
