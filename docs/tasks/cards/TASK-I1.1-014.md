# TASK-I1.1-014 — Ant Design v6 集成与 Maestro Design System

| 属性 | 值 |
|---|---|
| 迭代 | I1.1 |
| 优先级 | P0 |
| 领域 | Desktop |
| 负责角色 | Desktop |
| 验收角色 | Product |
| 建议估点 | 5 SP（Kickoff 重新估算） |
| 状态 | completed |
| 依赖 | TASK-I1.1-002 |
| 测试 | TC-051、TC-105、TC-106、TC-109 |

## 目标
建立统一、成熟、可维护的 React UI 组件体系，保证 Maestro 页面风格和交互一致。

## 实现范围
集成 antd v6 与 `@ant-design/icons` v6；React >=18；使用 ConfigProvider、Maestro Design Tokens 和 `@maestro/ui` 封装。基础表单、表格、导航、弹窗、抽屉、反馈统一使用 antd；专业图形/终端/Diff 使用专用组件。

## 交付物
主题 Tokens、基础组件入口、业务组件样例、组件展示页、lockfile 和视觉回归基线。

## 验收标准
- [x] AC-01：所有基础控件使用统一组件库
- [x] AC-02：关键页面覆盖 loading/empty/error/disabled/conflict
- [x] AC-03：键盘焦点和无障碍检查通过
- [x] AC-04：CI 运行组件测试

## 强制真实客户端操作验证（V1.9.2）
- **必须执行：** `required=true`；验证角色：`client_operation_verifier`；客户端类型：`maestro_desktop_client`。
- **入口：** `Maestro Desktop Client：功能页面或开发诊断页`
- **场景清单：** `Task Execution Plan 中冻结的 client_validation.scenarios`
- **场景覆盖：** 每条 AC-xx 至少对应一个独立 scenario；Planner 必须在 Task Execution Plan 中冻结 GUI 前置条件、具体操作步骤、预期结果、失败/恢复路径和清理步骤。
- **必须由独立 Client Operation Verifier 逐条执行；禁止 Mock/API-only/CLI-only/截图审阅/Implementer 自测替代：**
- `CLIENT-TASK-I1.1-014-01` — 从真实客户端界面操作并验证：所有基础控件使用统一组件库（验收引用：AC-01）
- `CLIENT-TASK-I1.1-014-02` — 从真实客户端界面操作并验证：关键页面覆盖 loading/empty/error/disabled/conflict（验收引用：AC-02）
- `CLIENT-TASK-I1.1-014-03` — 从真实客户端界面操作并验证：键盘焦点和无障碍检查通过（验收引用：AC-03）
- `CLIENT-TASK-I1.1-014-04` — 从真实客户端界面操作并验证：CI 运行组件测试（验收引用：AC-04）
- **证据：** `tested_commit_sha_equal_pr_head_sha`、`client_build_id_and_version`、`os_version_architecture_and_runtime_profile`、`tester_session_id_and_timestamp`、`scenario_steps_expected_actual_and_pass_fail`、`screenshots_or_screen_recording`、`sanitized_client_daemon_host_logs`、`evidence_artifact_refs`。
- **修复闭环：** 任一验证方式发现问题均回交 Fix Implementer；每次修复产生新 Head SHA 后，旧证据全部失效，必须在新 SHA 上重跑完整必需验证矩阵直至全部 PASS。

## 完成定义
- 真实客户端操作验证报告 PASS，且 tested_commit_sha、client_build_id 对应本次 PR Head SHA。
- CR、QA、客户端真实操作验证及适用的 E2E/安全/性能/可访问性验证全部通过。
- 修复产生新 Head SHA 后，本任务完整必需验证矩阵已重跑并全部通过。
同步 FE-001/FE-002、PRD、任务追踪和测试用例；antd 升级策略有 ADR。


## Implementation Contract（与 tasks.yaml 同步）

**Readiness:** `ready`

### Write Scopes
- `src/src/shared/ui/`
- `src/src/shared/theme/`
- `src/src/features/`
- `src/`
- `.github/workflows/`
- `docs/`

### Test Commands
```bash
pnpm --dir src test
pnpm --dir src run lint
pnpm --dir src run typecheck
```

### Implementation Steps
1. 读取本卡引用的需求/设计/契约，并将实现目标限定为：集成 antd v6 与匹配版本 icons，建立 ConfigProvider、Maestro Tokens、@maestro/ui 基础封装、组件状态展示和视觉回归基线。
2. 在声明的写入路径内实现：可复用 UI 组件层、浅色工作台主题、组件展示页和锁定依赖。
3. 按验收条件逐条实现和自检：所有基础控件使用统一组件库；关键页面覆盖 loading/empty/error/disabled/conflict；键盘焦点和无障碍检查通过；CI 运行组件测试。
4. 为测试 ID TC-051 增加成功、失败、边界和恢复测试
5. 若涉及 Schema/IPC/Event/Artifact，先更新契约和 migration，再实现 Repository/Service/Handler/UI
6. 运行本卡 test_commands，记录每条命令 exit code、测试 ID 和证据引用

### Failure Cases
- 输入/状态不满足前置条件时拒绝执行并返回稳定错误码
- 重复命令/事件不得重复产生副作用（幂等）
- 权限不足、依赖未完成或资源冲突必须阻止状态推进
- 进程/Daemon 中断后保留检查点和历史记录，不覆盖已有结果

### Design References
- `docs/02_产品需求规格说明书.md`
- `docs/04_领域模型与业务规则.md`
- `docs/05_系统总体架构.md`
- `docs/14_开发任务拆分与依赖.md`
- `docs/15_测试策略与验收计划.md`
- `docs/24_前端技术架构与实现规范.md`（FE-001）
- `docs/28_UI组件库与Maestro设计系统.md`（FE-002）

### PCR
- `docs/iterations/i1.1/TASK-I1.1-014/PCR-001-write-scope-and-path-semantics.md`（写范围、路径语义、设计引用）
- `docs/iterations/i1.1/TASK-I1.1-014/PCR-002-test-commands.md`（测试命令）
- `docs/iterations/i1.1/TASK-I1.1-014/PCR-003-maestro-ui-module-semantics.md`（`@maestro/ui` 模块语义）
- `docs/iterations/i1.1/TASK-I1.1-014/PCR-004-visual-regression-baseline.md`（视觉回归基线口径）
- `docs/iterations/i1.1/TASK-I1.1-014/PCR-005-ac04-ci-execution-path.md`（AC-04 的 CI 执行路径：并入 pnpm test，工作流零改动）

### Contract References
- `contracts/traceability.csv`
- `contracts/commands.yaml`
- `contracts/events.yaml`
- `contracts/ipc.schema.json`


## 强制验证规范
- `docs/44_每迭代真实客户端验证与开发修复全验证闭环规范.md`（每任务验证矩阵和真实客户端闭环）

