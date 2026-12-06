# TASK-I1.9-004 — 主分支任务状态 CAS 与串行领取回退流程

- Iteration: I1.9
- Priority: P0/P1（以 tasks.yaml 为准）
- Area: Git Collaboration
- Status: ready_for_refinement
- Goal: 实现 main 上的任务领取/完成状态闭环；保护规则不允许直接更新 main 时使用 Main State Update PR 串行合并。

## Dependencies
- TASK-I1.9-001

## Scope
- 按 ARC-007 和 AGENT-001 实施。
- 不新增独立协调服务、数据库或任务服务器。
- 更新受影响文档、脚本、CI 和测试。

## Deliverables
主分支状态 CAS/串行更新流程、Main State Update PR 模板、Claim/Completion Schema、CI 检查、并发测试和维护者操作手册。

## 验收标准
- [ ] AC-01：远程 main 未确认 status=claimed 时不得创建功能分支、Worktree 或启动 Implementer。
- [ ] AC-02：两个 Agent 并发领取同一 Task 时最多一个成功；失败方必须 fetch main 并跳过该 Task。
- [ ] AC-03：功能 PR 合入 main 且 Merge SHA 可达后，必须在 main 将任务状态更新为 completed 并远程确认。
- [ ] AC-04：远程 main 未确认 status=completed 前，同一 Controller 不得领取下一项任务。
- [ ] AC-05：功能 PR 修改 docs/tasks/tasks.yaml 的 status、claim 或 completion 字段时必须被 CI/合并门禁拒绝。
## Required Evidence
- PR/MR URL 和关联 Commit SHA
- 执行命令、退出码和测试结果
- 目标 Git Hosting 平台及配置说明
- 变更文件清单和已知限制


## Implementation Contract（与 tasks.yaml 同步）

**Readiness:** `ready`

### Write Scopes
- `.maestro/`
- `docs/`
- `tests/`

### Test Commands
```bash
python tests/test_git_ref_cas.py
python tests/test_git_collaboration_contract.py
python tests/test_main_branch_claim_protocol.py
```

### Implementation Steps
1. 读取本卡引用的需求/设计/契约，并将实现目标限定为：在 main 的 docs/tasks/tasks.yaml 中实现 Claim/Completion 状态更新 CAS；无法直接更新 main 时通过 Main State Update PR + 串行 Merge Queue/单一维护者流程。
2. 在声明的写入路径内实现：main 状态更新协议、Main State Update PR 模板、Schema、CI 检查、并发测试和操作手册。
3. 按验收条件逐条实现和自检：远程 main 未确认 claimed 不得创建功能分支；completed 未确认不得领取下一项；并发竞争同一 Task 最多一个成功。
4. 为测试 ID TC-053, TC-055 增加成功、失败、边界和恢复测试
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

### Contract References
- `contracts/traceability.csv`
- `contracts/commands.yaml`
- `contracts/events.yaml`
- `contracts/ipc.schema.json`



## 强制真实客户端操作验证（V1.9.2）
- **必须执行：** `required=true`；验证角色：`client_operation_verifier`；客户端类型：`maestro_desktop_client`。
- **入口：** `Maestro Desktop Client：功能页面或开发诊断页`
- **场景清单：** `Task Execution Plan 中冻结的 client_validation.scenarios`
- **场景覆盖：** 每条 AC-xx 至少对应一个独立 scenario；Planner 必须在 Task Execution Plan 中冻结 GUI 前置条件、具体操作步骤、预期结果、失败/恢复路径和清理步骤。
- **必须由独立 Client Operation Verifier 逐条执行；禁止 Mock/API-only/CLI-only/截图审阅/Implementer 自测替代：**
- `CLIENT-TASK-I1.9-004-01` — 从真实客户端界面操作并验证：远程 main 未确认 status=claimed 时禁止创建功能分支/Worktree/Implementer（验收引用：AC-01）
- `CLIENT-TASK-I1.9-004-02` — 从真实客户端界面操作并验证：两个 Agent 并发领取同一任务时最多一个成功；失败方刷新 main 后跳过该任务（验收引用：AC-02）
- `CLIENT-TASK-I1.9-004-03` — 从真实客户端界面操作并验证：功能 PR 合入 main 且 Merge SHA 可达后，在 main 更新并远程确认 completed（验收引用：AC-03）
- `CLIENT-TASK-I1.9-004-04` — 从真实客户端界面操作并验证：远程 main 未确认 completed 时，当前 Controller 无法领取下一项（验收引用：AC-04）
- `CLIENT-TASK-I1.9-004-05` — 从真实客户端界面操作并验证：功能 PR 修改任务状态/Claim/Completion 字段会被 CI 或合并门禁拒绝（验收引用：AC-05）
- **证据：** `tested_commit_sha_equal_pr_head_sha`、`client_build_id_and_version`、`os_version_architecture_and_runtime_profile`、`tester_session_id_and_timestamp`、`scenario_steps_expected_actual_and_pass_fail`、`screenshots_or_screen_recording`、`sanitized_client_daemon_host_logs`、`evidence_artifact_refs`。
- **修复闭环：** 任一验证方式发现问题均回交 Fix Implementer；每次修复产生新 Head SHA 后，旧证据全部失效，必须在新 SHA 上重跑完整必需验证矩阵直至全部 PASS。



**关联测试 ID：** TC-052、TC-053、TC-055、TC-056、TC-061、TC-105、TC-106、TC-109

## 强制验证规范
- `docs/44_每迭代真实客户端验证与开发修复全验证闭环规范.md`（每任务验证矩阵和真实客户端闭环）

