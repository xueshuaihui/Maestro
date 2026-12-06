# TASK-I1.9-003 — 主分支任务状态 CAS、权限隔离与并发验证

- Iteration: I1.9
- Priority: P0/P1（以 tasks.yaml 为准）
- Area: Git Collaboration
- Status: ready_for_refinement
- Goal: 验证并实现目标 Git Hosting 上 main 任务状态 fast-forward CAS、并发失败语义和权限隔离。

## Dependencies
- TASK-I1.9-001

## Scope
- 按 ARC-007 和 AGENT-001 实施。
- 不新增独立协调服务、数据库或任务服务器。
- 更新受影响文档、脚本、CI 和测试。

## Deliverables
main Task Claim CAS 脚本、双客户端并发测试、task-state-writer 最小权限策略、Main State Update PR 回退配置和平台实测报告。

## 验收标准
- [ ] AC-01：两个 Worker 同时领取同一任务只有一个 CAS 成功
- [ ] AC-02：失败者不覆盖成功者
- [ ] AC-03：普通 Agent/Implementer 不得向 main 推送功能代码；只有受限 task-state-writer 可提交合法任务状态更新，无法安全授权时使用串行 Main State Update PR。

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
```

### Implementation Steps
1. 读取本卡引用的需求/设计/契约，并将实现目标限定为：在目标 Git Hosting 验证 main 任务状态 fast-forward CAS、权限和并发失败语义；实现 main Task Claim CAS 与 task-state-writer 最小权限策略。
2. 在声明的写入路径内实现：main Task Claim CAS 脚本、双客户端并发测试、task-state-writer 最小权限策略、Main State Update PR 回退配置和平台实测报告。
3. 按验收条件逐条实现和自检：两个 Worker 从同一 main 基线领取同一任务时最多一个 fast-forward 更新成功；失败者必须 fetch 并重判定、不得覆盖成功者；普通 Agent/Implementer 不得向 main 推送功能代码，只有受限 task-state-writer 可提交合法任务状态更新或走串行 Main State Update PR。
4. 为测试 ID TC-052, TC-053 增加成功、失败、边界和恢复测试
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
- `CLIENT-TASK-I1.9-003-01` — 从真实客户端界面操作并验证：两个 Worker 同时领取同一任务只有一个 CAS 成功（验收引用：AC-01）
- `CLIENT-TASK-I1.9-003-02` — 从真实客户端界面操作并验证：失败者不覆盖成功者（验收引用：AC-02）
- `CLIENT-TASK-I1.9-003-03` — 从真实客户端界面操作并验证：普通 Agent 无法向 main 推送功能代码；受限 task-state-writer 只能更新合法的 docs/tasks/tasks.yaml 状态字段，超范围更新必须拒绝（验收引用：AC-03）
- **证据：** `tested_commit_sha_equal_pr_head_sha`、`client_build_id_and_version`、`os_version_architecture_and_runtime_profile`、`tester_session_id_and_timestamp`、`scenario_steps_expected_actual_and_pass_fail`、`screenshots_or_screen_recording`、`sanitized_client_daemon_host_logs`、`evidence_artifact_refs`。
- **修复闭环：** 任一验证方式发现问题均回交 Fix Implementer；每次修复产生新 Head SHA 后，旧证据全部失效，必须在新 SHA 上重跑完整必需验证矩阵直至全部 PASS。



**关联测试 ID：** TC-052、TC-053、TC-061、TC-105、TC-106、TC-109

## 强制验证规范
- `docs/44_每迭代真实客户端验证与开发修复全验证闭环规范.md`（每任务验证矩阵和真实客户端闭环）

