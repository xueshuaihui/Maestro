# SCENARIO-04 · CLIENT-TASK-I1.1-014-04 · AC-04 CI 运行组件测试

- 场景来源：`TASK-EXECUTION-PLAN.yaml` → `client_validation.scenarios[3]`
- 被测 head：`3470a85d44f3463fb745a06ea61b7d04d9bb827a`（PR 62 head）
- 客户端会话：`run3`（pid 4472，renderer 27476）

## preconditions（实测）

| 前置项 | 实测 |
|---|---|
| 设计系统页含 `Component Test Matrix` 区块 | 是；区块说明文案 `The same array drives pnpm --dir src run test:components ; 12 scenarios over 5 required states.` |
| worktree 可执行 `pnpm --dir src run test:components` | 是（pnpm 12.26.0 / node 22.23.4） |
| CI 记录可读 | 是，`gh pr checks 62` 与 `gh run view 47854864284 --log --job 146753004670` 均成功 |

## 逐步骤 expected / actual

### 步骤 1 —— 读取 UI 矩阵

- expected（YAML）：在客户端设计系统页读取 `Component Test Matrix`，逐字记录列出的测试名与覆盖的组件/状态。
- actual（真实滚动 + UIA 读取，12 行逐字；列 `Component` / `State` / `Test`）：

| # | Component | State | Test |
|---|---|---|---|
| 1 | Button | default | `TC-051 component: Button renders a real antd button with theme tokens` |
| 2 | Input | default | `TC-051 component: Input renders an accessible textbox` |
| 3 | Form | default | `TC-051 component: Form error state is legible through its label and error classes` |
| 4 | Table | default | `TC-051 component: Table renders a real header with scoped column cells` |
| 5 | StatePanel | loading | `TC-051 component: StatePanel loading shows skeleton and announces politely` |
| 6 | StatePanel | empty | `TC-051 component: StatePanel empty shows the real Empty component and zero count` |
| 7 | StatePanel | error | `TC-051 component: StatePanel error renders four fields and fails closed without a payload` |
| 8 | StatePanel | disabled | `TC-051 component: StatePanel disabled marks aria-disabled and disables its action` |
| 9 | StatePanel | conflict | `TC-051 component: StatePanel conflict shows version mismatch and a recovery action` |
| 10 | StatusTag | default | `TC-051 component: StatusTag carries icon, text and aria-label, not colour alone` |
| 11 | AgentClientCard | disabled | `TC-051 component: AgentClientCard states why a client is not assignable` |
| 12 | Modal | default | `TC-051 component: overlay controls keep dialog semantics when closed` |

- 覆盖：4 个基础组件默认态 + 5 个五态（loading/empty/error/disabled/conflict）+ 2 个业务/状态组件 + 1 个覆盖层组件 = 12。
- 证据：`screenshots/S04-01-component-test-matrix.png`、`scripts/uia-27-test-matrix.json`、`scripts/uia-14-ds-error.json`、`logs/ui-matrix-vs-command.json`

### 步骤 2 —— 本地运行组件测试

- expected（YAML）：在 worktree 执行 `pnpm --dir src run test:components`，记录 exit code 与测试通过数。
- actual：exit code **0**；`tests 32`、`pass 32`、`fail 0`、`duration_ms ≈ 6669`；输出含 12 个 `TC-051 component:` 用例与其余 AC/边界用例。
- 证据：`logs/cmd-test-components.log`、`logs/cmd-test-components.exit`

### 步骤 3 —— 全量 `pnpm test`

- expected（YAML）：在 worktree 执行 `pnpm --dir src test`，确认其输出包含与上一步相同的组件测试名集合。
- actual：`$ tsc -p tsconfig.json && node --test "dist/*.test.js" && pnpm run test:components`；exit code **0**；先跑 23 条 TAP 单元用例（`# pass 23`），再跑组件测试段 `ℹ tests 32 / pass 32 / fail 0`。组件测试名集合与步骤 2 **完全相同**（32 vs 32，差集为空）。
- 证据：`logs/cmd-pnpm-test.log`、`logs/cmd-pnpm-test.exit`、`logs/test-name-sets.json`

### 步骤 4 —— 逐字比对集合

- expected（YAML）：逐字比对 UI 矩阵中的测试名与命令输出中的测试名集合，确认一致（无 UI 独有的虚构条目，也无命令中缺失的条目）。
- actual：UI 12 条 → 命令输出 32 条：`ui_not_in_command = []`（无虚构条目）；反向多出 20 条为页面之外的 AC/令牌/边界用例（`TC-051 AC-01…AC-04`、`tokens …`、`a11y …`、`boundary …`），属预期扩展，不构成「命令中缺失」。
- 证据：`logs/ui-matrix-vs-command.json`、`logs/test-name-sets.json`

### 步骤 5 —— CI 记录

- expected（YAML）：读取 CI 运行记录中 `unit test` 步骤的结论，确认 success 且其日志含组件测试用例名。
- actual：`gh pr checks 62` 六项全 pass，其中 `front-end workspace` pass（run 47854864284 / job 146753004670）。作业日志中 `unit test` 步骤执行 `pnpm test`，输出 `# pass 23`（单元）与 `ℹ tests 32 / pass 32 / fail 0`（组件），并逐字出现全部 12 个 `TC-051 component:` 用例名（`ui_names_missing_in_ci = []`）。未新增工作流步骤（与 PCR-005 一致）。
- 证据：`logs/gh-pr-checks-62.txt`、`logs/gh-run-47854864284-job-front-end-workspace.log`

## expected_result 与逐项判定

| expected_result 子句（YAML 逐字） | actual | 判定 |
|---|---|---|
| CI 的 `front-end workspace` job 中 `unit test` 步骤 success 且日志含组件测试用例名 | job pass；`unit test` 段含 12 个 TC-051 组件用例名并以 pass 32 / fail 0 结束 | PASS |
| 本地 `pnpm test` 与 `pnpm run test:components` 均 exit 0 | 两者 exit 0 | PASS |
| UI 矩阵测试名集合与命令输出集合完全一致 | UI 12 条全在命令 32 条中，差集为空 | PASS |
| 矩阵覆盖基础组件默认态与五态 | 4 个基础默认态 + 5 个五态 + 3 个其它 | PASS |

## 结论

**PASS**

## 证据索引

- 截图：`screenshots/S04-01-component-test-matrix.png`
- 命令输出：`logs/cmd-test-components.log`、`logs/cmd-pnpm-test.log`、`logs/test-name-sets.json`、`logs/ui-matrix-vs-command.json`
- CI：`logs/gh-pr-checks-62.txt`、`logs/gh-run-47854864284-job-front-end-workspace.log`
