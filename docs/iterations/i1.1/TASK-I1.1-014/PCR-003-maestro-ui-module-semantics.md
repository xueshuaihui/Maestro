# PCR-I1.1-014-003 — `@maestro/ui` 模块语义（D2）

| 字段 | 记录 |
|---|---|
| PCR ID | `PCR-I1.1-014-003` |
| 任务 | `TASK-I1.1-014` |
| 决策级别 | **D2（计划/契约变更）** |
| 提出 | Task Planner（DoR 检查发现规范要求与仓库布局存在未定义语义，2026-12-07） |
| 审批人 | 项目维护者（用户在 WorkBuddy 会话中明确批准，2026-12-07 22:35 GMT+8） |
| 审批结论 | **批准**：`@maestro/ui` 采用单包内路径别名，不新建子包；AC 不变 |
| 状态 | `APPROVED` / `APPLIED`（本 state PR） |

## 1. 变更内容

| 项 | 变更前 | 变更后（已批准） |
|---|---|---|
| `@maestro/ui` 语义 | 规范要求“业务代码只能从 `@maestro/ui` 导入”，但未定义其物理形态 | **模块别名**：`@maestro/ui` → `src/src/shared/ui/index.ts`；`@maestro/ui/antd` → `src/src/shared/ui/antd/index.ts`；`@maestro/ui/maestro` → `src/src/shared/ui/maestro/index.ts` |
| 解析方式 | 无 | `src/tsconfig.web.json` 与 `src/tsconfig.json` 增 `paths`；`vite.config.ts` 增 `resolve.alias`；二者必须同源一致 |
| 导入纪律 | 规范原则性要求 | 业务代码禁止直接 `from "antd"`；控件一律经 `@maestro/ui` 导出。以单测断言源码 import 面守护 |

## 2. 事实依据（实测）

- `src/pnpm-workspace.yaml`：`packages: ['.']`——单包 workspace，无子包解析基础。
- 现有代码已有 4 个文件直接 `import … from "antd"`（`app/App.tsx`、`features/diagnostics/DiagnosticsPage.tsx`、`features/workbench/StatusPanel.tsx`、`features/workbench/WorkbenchPage.tsx`），说明约束尚未建立。
- `@ant-design/icons` 虽作为 `antd` 的传递依赖在 `src/pnpm-lock.yaml`（`antd@6.7.2` → `@ant-design/icons@6.3.4`），但实测直接 `import "@ant-design/icons"` 报 `ERR_MODULE_NOT_FOUND`：pnpm 严格隔离下传递依赖不可直接引用，必须显式声明为直接依赖。

## 3. 备选方案与被否理由

| 方案 | 结论 | 理由 |
|---|---|---|
| A. 新建 `src/packages/ui` 子包（真实 package） | 否 | 牵动四处：`pnpm-workspace.yaml` 的 packages、`scripts/check_licenses.py` 的 `src/node_modules` 扫描假设、CI `working-directory`、Tauri 前端构建入口；I1.1 阶段无隔离收益，却引入 workspace 拓扑风险 |
| B. 只做路径别名但不加导入纪律约束 | 否 | 无法验证 AC-01“所有基础控件使用统一组件库”，约束退化为口头约定 |
| C. 路径别名 + 同源配置 + 导入面单测守护（采纳） | 是 | 零 workspace 拓扑变更；纪律可自动化验证；后续如需独立子包可平滑迁移 |

## 4. 影响与残余风险

- **影响**：`tsconfig.json`、`tsconfig.web.json`、`vite.config.ts` 需同步维护别名，任一处漂移会导致 `typecheck` 或打包失败——以类型检查与构建作为天然守护。
- **残余风险**：别名不阻止 `import "antd"` 直接成功（运行时仍可解析）；AC-01 的强制力来自源码扫描单测 + CR 审查，而非模块系统。若后续需要硬隔离，应升级为真实子包（另立 D2）。
- **可逆性**：删除 `paths`/`alias` 与 `shared/ui` 入口即可；调用点需同步改回相对路径。
