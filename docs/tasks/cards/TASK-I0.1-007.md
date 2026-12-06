# TASK-I0.1-007 — Git Worktree 与 Host 权限边界 Spike

| 属性 | 值 |
|---|---|
| 迭代 | I0.1 |
| 优先级 | P0 |
| 领域 | Workspace/Security |
| 负责角色 | Daemon |
| 验收角色 | Security |
| 建议估点 | 5 SP（Kickoff 重新估算） |
| 状态 | completed（claim-i0.1-007-9e17d0ea，dev-machine-b，PR #41，verified head 973b335） |
| 依赖 | TASK-I0.1-001、TASK-I0.1-009 |
| 测试 | TC-017、TC-030、TC-036、TC-105、TC-106、TC-109、TC-108 |

## 目标
Git Worktree 与 Host 权限边界 Spike 的目标是为 Maestro V1.0 提供可验收的端到端能力，不以单纯提交代码作为完成标准。

## 实现范围
使用临时仓库验证 worktree add/list/remove、dirty 状态、冲突和路径授权；识别 Host 是否强制 cwd/permission。

## 交付物
Worktree Spike 和 Host enforcement matrix。

## 验收标准
- [ ] AC-01：并行工作区路径互异
- [ ] AC-02：危险路径拒绝
- [ ] AC-03：Host 能力分类准确

## 测试要求
实现对应测试：TC-017, TC-030, TC-036。测试必须覆盖成功路径和至少一个关键失败/冲突路径；结果写入该迭代 session 记录。

## 强制真实客户端操作验证（V1.9.2）
- **必须执行：** `required=true`；验证角色：`client_operation_verifier`；客户端类型：`spike_client_harness`。
- **入口：** `spikes/i0.1/TASK-I0.1-009/client-harness/`
- **平台范围：** `primary_supported_os`、`windows_10_x64`、`every_additional_os_affected_by_this_task`（机 B Windows 10.0.26200 / x86_64；D-14 起 001 的 macOS 专用 Harness 不再是本任务入口。`primary_supported_os` 不表示首发 OS 已决定——ADR-SPIKE-001 只实测了 macOS）。
- **场景清单：** `spikes/i0.1/TASK-I0.1-007/client-scenario.yaml`
- **场景覆盖：** 每条 AC-xx 至少对应一个独立 scenario；Planner 必须在 Task Execution Plan 中冻结 GUI 前置条件、具体操作步骤、预期结果、失败/恢复路径和清理步骤。
- **必须由独立 Client Operation Verifier 逐条执行；禁止 Mock/API-only/CLI-only/截图审阅/Implementer 自测替代：**
- `CLIENT-TASK-I0.1-007-01` — 从真实客户端界面操作并验证：并行工作区路径互异（验收引用：AC-01）
- `CLIENT-TASK-I0.1-007-02` — 从真实客户端界面操作并验证：危险路径拒绝（验收引用：AC-02）
- `CLIENT-TASK-I0.1-007-03` — 从真实客户端界面操作并验证：Host 能力分类准确（验收引用：AC-03）
- **证据：** `tested_commit_sha_equal_pr_head_sha`、`client_build_id_and_version`、`os_version_architecture_and_runtime_profile`、`tester_session_id_and_timestamp`、`scenario_steps_expected_actual_and_pass_fail`、`screenshots_or_screen_recording`、`sanitized_client_daemon_host_logs`、`evidence_artifact_refs`。
- **修复闭环：** 任一验证方式发现问题均回交 Fix Implementer；每次修复产生新 Head SHA 后，旧证据全部失效，必须在新 SHA 上重跑完整必需验证矩阵直至全部 PASS。

## 完成定义
- 真实客户端操作验证报告 PASS，且 tested_commit_sha、client_build_id 对应本次 PR Head SHA。
- CR、QA、客户端真实操作验证及适用的 E2E/安全/性能/可访问性验证全部通过。
- 修复产生新 Head SHA 后，本任务完整必需验证矩阵已重跑并全部通过。
- 对应实现与 `contracts/` / `docs/` 契约一致。
- 需要数据库变更时提交 migration 和升级测试。
- 日志携带 correlation_id，禁止记录密钥和私有推理内容。
- PR 链接该 Task ID，责任 reviewer 通过。
- 更新任务状态、追踪矩阵和实际测试证据。

## 关联权威文档
- `docs/02_产品需求规格说明书.md`
- `docs/04_领域模型与业务规则.md`
- `docs/14_开发任务拆分与依赖.md`
- `docs/15_测试策略与验收计划.md`
- `docs/06_CLI扫描与ACP适配器方案.md`
- `docs/22_项目研发任务与代码工作区方案.md`
- `docs/11_安全与本地权限设计.md`

- `docs/40_I0.1_技术Spike执行与证据规范.md`

- `docs/44_每迭代真实客户端验证与开发修复全验证闭环规范.md`（每任务验证矩阵和真实客户端闭环）

## 关联机器契约
- `contracts/traceability.csv`
- `contracts/commands.yaml`
- `contracts/events.yaml`
- `contracts/ipc.schema.json`

## Definition of Ready
- 依赖任务已验收，或迭代负责人记录了明确的并行/临时 Mock 决策。
- 本任务的输入、输出、边界和验收条件已由负责人与验收角色确认。
- 需修改的 JSON Schema / SQL / command / event 已有明确版本与兼容策略。
- 测试环境、fixture、测试数据和本地权限已准备。
- 如实现范围改变数据模型或行为语义，先创建 ADR/Revision，再开始代码修改。

## 评审交付要求
- Pull Request 标题或描述引用本 Task ID。
- PR 描述列出实际修改模块、迁移/契约变更、测试命令及结果、已知限制。
- Reviewer 按本卡验收条件逐条勾选；未通过项不得以“代码已合并”视为完成。


## Implementation Contract（与 tasks.yaml 同步）

**Readiness:** `ready`

### Write Scopes
- `spikes/i0.1/TASK-I0.1-007/`
### Test Commands
```bash
cargo test --manifest-path spikes/i0.1/TASK-I0.1-007/Cargo.toml
cargo clippy --manifest-path spikes/i0.1/TASK-I0.1-007/Cargo.toml --all-targets -- -D warnings
```


### Implementation Steps
1. 读取本卡引用的需求/设计/契约，并将实现目标限定为：使用临时仓库验证 worktree add/list/remove、dirty 状态、冲突和路径授权；识别 Host 是否强制 cwd/permission。
2. 在声明的写入路径内实现：Worktree Spike 和 Host enforcement matrix。
3. 按验收条件逐条实现和自检：并行工作区路径互异；危险路径拒绝；Host 能力分类准确。
4. 为测试 ID TC-017, TC-030, TC-036 增加成功、失败、边界和恢复测试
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
- `docs/14_开发任务拆分与依赖.md`
- `docs/15_测试策略与验收计划.md`
- `docs/06_CLI扫描与ACP适配器方案.md`
- `docs/22_项目研发任务与代码工作区方案.md`
- `docs/11_安全与本地权限设计.md`

### Contract References
- `contracts/traceability.csv`
- `contracts/commands.yaml`
- `contracts/events.yaml`
- `contracts/ipc.schema.json`
