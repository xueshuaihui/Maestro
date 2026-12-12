# TASK-I1.1-013 — 多平台 Agent Client Discovery Provider 与签名目录

| 属性 | 值 |
|---|---|
| 迭代 | I1.1 |
| 优先级 | P0 |
| 领域 | Daemon |
| 负责角色 | Daemon |
| 验收角色 | Security |
| 建议估点 | 8 SP（Kickoff 重新估算） |
| 状态 | completed |
| 依赖 | TASK-I1.1-005、TASK-I1.1-017、TASK-I1.1-006 |
| 测试 | TC-049、TC-050、TC-105、TC-106、TC-109 |

## 目标
发现本机常见 Agent/AI 开发客户端，不将扫描范围限制为当前已接入的 CLI。

## 实现范围
实现跨平台 DiscoveryProvider：PATH/包管理器、macOS .app/Bundle ID、Windows 安装注册表/快捷方式、Linux desktop entries、IDE 扩展目录、历史和手动路径。加入开放签名目录和未知候选登记。豆包桌面端、doubao CLI、dbx 分开分类。

## 交付物
Provider 接口、平台实现、客户端签名规则、fixture、发现证据和错误分类。

## 验收标准
- [x] AC-01：三平台 Provider 可独立运行
- [x] AC-02：Doubao desktop/doubao CLI/dbx 分类分离
- [x] AC-03：未知客户端保留
- [x] AC-04：不读取浏览器 profile/凭证/用户文档
- [x] AC-05：不递归全盘扫描

## 强制真实客户端操作验证（V1.9.2）
- **必须执行：** `required=true`；验证角色：`client_operation_verifier`；客户端类型：`maestro_desktop_client`。
- **入口：** `Maestro Desktop Client：功能页面或开发诊断页`
- **场景清单：** `Task Execution Plan 中冻结的 client_validation.scenarios`
- **场景覆盖：** 每条 AC-xx 至少对应一个独立 scenario；Planner 必须在 Task Execution Plan 中冻结 GUI 前置条件、具体操作步骤、预期结果、失败/恢复路径和清理步骤。
- **必须由独立 Client Operation Verifier 逐条执行；禁止 Mock/API-only/CLI-only/截图审阅/Implementer 自测替代：**
- `CLIENT-TASK-I1.1-013-01` — 从真实客户端界面操作并验证：三平台 Provider 可独立运行（验收引用：AC-01）
- `CLIENT-TASK-I1.1-013-02` — 从真实客户端界面操作并验证：Doubao desktop/doubao CLI/dbx 分类分离（验收引用：AC-02）
- `CLIENT-TASK-I1.1-013-03` — 从真实客户端界面操作并验证：未知客户端保留（验收引用：AC-03）
- `CLIENT-TASK-I1.1-013-04` — 从真实客户端界面操作并验证：不读取浏览器 profile/凭证/用户文档（验收引用：AC-04）
- `CLIENT-TASK-I1.1-013-05` — 从真实客户端界面操作并验证：不递归全盘扫描（验收引用：AC-05）
- **证据：** `tested_commit_sha_equal_pr_head_sha`、`client_build_id_and_version`、`os_version_architecture_and_runtime_profile`、`tester_session_id_and_timestamp`、`scenario_steps_expected_actual_and_pass_fail`、`screenshots_or_screen_recording`、`sanitized_client_daemon_host_logs`、`evidence_artifact_refs`。
- **修复闭环：** 任一验证方式发现问题均回交 Fix Implementer；每次修复产生新 Head SHA 后，旧证据全部失效，必须在新 SHA 上重跑完整必需验证矩阵直至全部 PASS。

## 完成定义
- 真实客户端操作验证报告 PASS，且 tested_commit_sha、client_build_id 对应本次 PR Head SHA。
- CR、QA、客户端真实操作验证及适用的 E2E/安全/性能/可访问性验证全部通过。
- 修复产生新 Head SHA 后，本任务完整必需验证矩阵已重跑并全部通过。
更新 PRD、ARC-002/007、Schema/迁移、commands/events、测试和追踪矩阵；提供三平台 fixture 与可复现测试。


## Implementation Contract（与 tasks.yaml 同步）

**Readiness:** `ready`

### Write Scopes
- `src-tauri/crates/maestro-daemon/`
- `src-tauri/crates/maestro-application/`
- `src-tauri/desktop/`
- `src/src/features/diagnostics/`
- `src/src/shared/api/ipc.ts`
- `src/src/ipc.test.ts`
- `src/src/app/`
- `tests/`
- `docs/`

### Test Commands
```bash
cargo test --workspace
cargo clippy --workspace -- -D warnings
pnpm --dir src test
pnpm --dir src run typecheck
cargo test --manifest-path src-tauri/desktop/Cargo.toml
python tests/test_document_contracts.py
python tests/test_client_validation_contracts.py
```

### Implementation Steps
1. 读取本卡引用的需求/设计/契约，并将实现目标限定为：实现 PATH、macOS/Windows/Linux 应用发现、包管理器元数据、IDE 扩展目录和用户路径 Provider；支持未知候选、证据记录、去重和超时隔离。
2. 在声明的写入路径内实现：DiscoveryProvider 接口、跨平台 Provider、客户端签名目录、fixture。
3. 按验收条件逐条实现和自检：三平台 Provider 可独立运行；Doubao desktop/doubao CLI/dbx 分类分离；未知客户端保留；不读取浏览器 profile/凭证/用户文档；不递归全盘扫描。
4. 为测试 ID TC-049, TC-050 增加成功、失败、边界和恢复测试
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


## 强制验证规范
- `docs/44_每迭代真实客户端验证与开发修复全验证闭环规范.md`（每任务验证矩阵和真实客户端闭环）

