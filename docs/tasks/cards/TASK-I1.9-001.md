# TASK-I1.9-001 — Git-only 协作协议与公共 Claim 状态格式

- Iteration: I1.9
- Priority: P0/P1（以 tasks.yaml 为准）
- Area: Architecture
- Status: ready_for_refinement
- Goal: 冻结 Git-only 协作机制、Claim 状态和平台能力边界。

## Dependencies
- 无

## Scope
- 按 ARC-007 和 AGENT-001 实施。
- 不新增独立协调服务、数据库或任务服务器。
- 更新受影响文档、脚本、CI 和测试。

## Deliverables
ARC-007、Claim schema、CAS/PR 平台验证矩阵。

## 验收标准
- [ ] AC-01：方案不依赖独立协调服务
- [ ] AC-02：Claim 原子性边界和回退限制明确
- [ ] AC-03：schema 可校验

## Required Evidence
- PR/MR URL 和关联 Commit SHA
- 执行命令、退出码和测试结果
- 目标 Git Hosting 平台及配置说明
- 变更文件清单和已知限制


## Implementation Contract（与 tasks.yaml 同步）

**Readiness:** `ready`

### Write Scopes
- `src-tauri/crates/maestro-application/`
- `tests/`

### Test Commands
```bash
cargo test --workspace
cargo clippy --workspace -- -D warnings
```

### Implementation Steps
1. 读取本卡引用的需求/设计/契约，并将实现目标限定为：冻结 ARC-007、Claim/Lease/Epoch 结构、CAS 与 PR 回退策略及平台能力验证清单。
2. 在声明的写入路径内实现：协作协议、状态 schema、目标 Git Hosting 能力验证记录。
3. 按验收条件逐条实现和自检：方案不依赖独立协调服务；Claim 原子性边界和回退限制明确；schema 可校验。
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
- `CLIENT-TASK-I1.9-001-01` — 从真实客户端界面操作并验证：方案不依赖独立协调服务（验收引用：AC-01）
- `CLIENT-TASK-I1.9-001-02` — 从真实客户端界面操作并验证：Claim 原子性边界和回退限制明确（验收引用：AC-02）
- `CLIENT-TASK-I1.9-001-03` — 从真实客户端界面操作并验证：schema 可校验（验收引用：AC-03）
- **证据：** `tested_commit_sha_equal_pr_head_sha`、`client_build_id_and_version`、`os_version_architecture_and_runtime_profile`、`tester_session_id_and_timestamp`、`scenario_steps_expected_actual_and_pass_fail`、`screenshots_or_screen_recording`、`sanitized_client_daemon_host_logs`、`evidence_artifact_refs`。
- **修复闭环：** 任一验证方式发现问题均回交 Fix Implementer；每次修复产生新 Head SHA 后，旧证据全部失效，必须在新 SHA 上重跑完整必需验证矩阵直至全部 PASS。



**关联测试 ID：** TC-052、TC-053、TC-105、TC-106、TC-109

## 强制验证规范
- `docs/44_每迭代真实客户端验证与开发修复全验证闭环规范.md`（每任务验证矩阵和真实客户端闭环）

