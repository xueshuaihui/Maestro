# PCR-I1.1-002-002 — 测试命令与工具链可执行化（D2）

| 字段 | 记录 |
|---|---|
| PCR ID | `PCR-I1.1-002-002` |
| 任务 | `TASK-I1.1-002` |
| 决策级别 | **D2（计划/契约变更）** |
| 提出 | Task Planner（DoR 检查发现命令不可执行，2026-12-07） |
| 审批人 | 项目维护者（用户在 WorkBuddy 会话中明确批准，2026-12-07 00:23 GMT+8） |
| 审批结论 | **批准**：三条测试命令改为 `pnpm --dir src …` 形式；实现期补 `lint` script/config；AC 不变 |
| 状态 | `APPROVED` / `APPLIED`（本 state PR） |

## 1. 变更内容

| 项 | 变更前 | 变更后（已批准） |
|---|---|---|
| 单元测试 | `pnpm test -- --runInBand` | `pnpm --dir src test` |
| Lint | `pnpm lint` | `pnpm --dir src run lint` |
| 类型检查 | `pnpm typecheck` | `pnpm --dir src run typecheck` |
| lint 能力 | `src/package.json` 无 `lint` script | 实现期新增 ESLint 配置与 `lint` script（D1 内部选择，随本 PCR 批准） |
| CI | 未覆盖 Tauri build | 实现期在 `.github/workflows/` 增补 `cargo test` / `tauri build` 步骤（与 PCR-001 写范围一致） |

## 2. 事实依据（实测）

- 仓库根无 `package.json`；pnpm workspace 根在 `src/`（D-K2）。
- `src/package.json` scripts 仅 `typecheck` / `build` / `test`，无 `lint`；`test` 为 `tsc -p tsconfig.json && node --test "dist/*.test.js"`。
- Node v22.23.4 的 `node --test` 不接受 Jest 风格 `--runInBand`；原命令在仓库根执行还会报找不到 manifest。
- 机 B 已有 `pnpm 12.26.0` / `node 22.23.4`；`cargo install tauri-cli` 因本机 GNU 工具链缺少 dlltool 失败，已改用 npm 版 `@tauri-apps/cli@2.13.0`（`pnpm --dir src exec tauri`，非产品变更），并据此产出 MSI。

## 3. 备选方案与被否理由

| 方案 | 结论 | 理由 |
|---|---|---|
| A. 在仓库根新增 `package.json` 转发脚本以保留原命令 | 否 | 突破 D-K2（根级 manifests 留在写范围外），且引入双 workspace 歧义 |
| B. 照抄原命令并在 CI 里 `cd src` | 否 | `--runInBand` 仍不被 node --test 支持；`lint` 脚本不存在 |
| C. `pnpm --dir src …` + 补 lint/config（采纳） | 是 | 命令可执行、与 workspace 布局一致、不改 AC |

## 4. 影响与残余风险

- **影响**：实现期必须交付可执行的 lint 配置；CR/QA 按新命令记录 exit code 与证据。
- **残余风险**：ESLint 依赖引入供应链面；按既有 `check_licenses` / lockfile 冻结流程处理，不引入未批准的外部服务。
- **可逆性**：回退 scripts/config/CI 步骤即可。
