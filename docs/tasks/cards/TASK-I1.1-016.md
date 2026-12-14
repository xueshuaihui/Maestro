# TASK-I1.1-016 — Desktop/DB Diagnostics 接线与命令契约（D3）

| 属性 | 值 |
|---|---|
| 迭代 | I1.1 |
| 优先级 | P0 |
| 领域 | Desktop |
| 负责角色 | Desktop |
| 验收角色 | Tech Lead |
| 建议估点 | 8 SP（Kickoff 重新估算） |
| 状态 | completed |
| 依赖 | TASK-I1.1-015、TASK-I1.1-005（A′ 反转，见 `docs/iterations/i1.1/TASK-I1.1-005/PCR-001-a-prime-dependency-reversal.md`） |
| 测试 | TC-035、TC-043、TC-105、TC-106、TC-109 |

## 目标
为 `TASK-I1.1-005`（SQLite migration、备份和 Repository 基础）的强制真实客户端验证提供可执行入口：在 015 已交付的真实 Daemon/IPC 通道上新增 DB 命令契约，并在 Dev/Diagnostics Screen 提供真实可操作的 GUI 入口，使"空库创建/升级/备份恢复""失败迁移不进入半可用状态"两条 AC 可从真实 Maestro Desktop Client 操作并观察真实回包。本任务解决 `DB-I1.1-005-001`（D3，维护者 2026-12-07 批准）识别的计划缺口：005 的客户端场景要求界面操作 DB，但其 write_scopes 不含客户端目录，且 `contracts/commands.yaml` 无 DB/migration/backup 命令、015 明确不新增命令，导致 005 的 AC 无法从真实客户端执行。

## 实现范围
在 015 的真实 IPC 通道上以 additive-only 方式新增四个 DB 命令（`db.getStatus` 只读；`db.migrate` / `db.backup` / `db.restore` mutating），在 `contracts/ipc.schema.json` 增加对应 request/result `$defs`；契约版本 bump 到 1.5.0 并对齐 commands/events/ipc title 与 `src-tauri/desktop/src/lib.rs` 断言；三处放行（`capabilities/`、`permissions/`、`build.rs` 命令清单）原子一致，并同步 `src/src/shared/api/ipc.ts` 的 facade 与 Rust `invoke_handler`；在 `DiagnosticsPage` 增加 DB 操作与状态回显控件。DB 核心迁移/备份/事务语义由 `TASK-I1.1-005` 实现，本任务只提供真实命令通道与 GUI 入口，**不得用桩/硬编码伪造 DB 语义**（DOC-44 §3.3）；handler 与 005 sqlite 实现之间保持稳定 IPC seam。

## 交付物
四个 DB 命令契约与 request/result schema；三处放行一致的命令注册；Diagnostics 的 DB 状态/操作/失败注入控件；契约版本 1.5.0 对齐；幂等与 `db.restore` 受控保护；macOS 可构建目标（不破坏 002 Windows MSI 与 015 macOS 能力）。

## 验收标准
- [x] AC-01：从真实客户端 Diagnostics 触发空库创建/migration 升级/备份/恢复并可见真实 IPC 回包与 correlation_id
- [x] AC-02：注入失败 migration 时 Diagnostics 显示失败且不进入半可用状态
- [x] AC-03：db.restore 仅在显式二次确认、绑定 backup_id/expected_version/idempotency_key、恢复前自动备份后执行并留下 correlation_id 审计

## 测试要求
实现对应测试：TC-035、TC-043、TC-105、TC-106、TC-109。测试必须覆盖成功路径和至少一个关键失败/冲突路径（含失败 migration、幂等重放、restore 未确认拒绝）；结果写入该迭代 session 记录。

## 强制真实客户端操作验证（V1.9.2）
- **必须执行：** `required=true`；验证角色：`client_operation_verifier`；客户端类型：`maestro_desktop_client`。
- **入口：** `Maestro Desktop Client：Dev/Diagnostics Screen`
- **场景清单：** `Task Execution Plan 中冻结的 client_validation.scenarios`
- **场景覆盖：** 每条 AC-xx 至少对应一个独立 scenario；Planner 必须在 Task Execution Plan 中冻结 GUI 前置条件、具体操作步骤、预期结果、失败/恢复路径和清理步骤。
- **必须由独立 Client Operation Verifier 逐条执行；禁止 Mock/API-only/CLI-only/截图审阅/Implementer 自测替代：**
- `CLIENT-TASK-I1.1-016-01` — 从真实客户端界面操作并验证：Diagnostics 触发空库创建/migration 升级/备份/恢复并可见真实 IPC 回包与 correlation_id（验收引用：AC-01）
- `CLIENT-TASK-I1.1-016-02` — 从真实客户端界面操作并验证：注入失败 migration 时 Diagnostics 显示失败且不进入半可用状态（验收引用：AC-02）
- `CLIENT-TASK-I1.1-016-03` — 从真实客户端界面操作并验证：db.restore 仅经显式二次确认、绑定 backup_id/expected_version/idempotency_key、恢复前自动备份后执行并留下 correlation_id 审计（验收引用：AC-03）
- **证据：** `tested_commit_sha_equal_pr_head_sha`、`client_build_id_and_version`、`os_version_architecture_and_runtime_profile`、`tester_session_id_and_timestamp`、`scenario_steps_expected_actual_and_pass_fail`、`screenshots_or_screen_recording`、`sanitized_client_daemon_host_logs`、`evidence_artifact_refs`。
- **修复闭环：** 任一验证方式发现问题均回交 Fix Implementer；每次修复产生新 Head SHA 后，旧证据全部失效，必须在新 SHA 上重跑完整必需验证矩阵直至全部 PASS。

## 完成定义
- 真实客户端操作验证报告 PASS，且 tested_commit_sha、client_build_id 对应本次 PR Head SHA。
- CR、QA、客户端真实操作验证及适用的 E2E/安全/性能/可访问性验证全部通过。
- 修复产生新 Head SHA 后，本任务完整必需验证矩阵已重跑并全部通过。
- 对应实现与 `contracts/` / `docs/` 契约一致；契约版本 additive-only bump 到 1.5.0，现有 method/字段不删不改。
- 四个 DB 命令在 `capabilities/`、`permissions/`、`build.rs`、Rust `invoke_handler` 与 `ipc.ts` facade 五处一致放行。
- mutating DB 命令强制 `idempotency_key`；`db.restore` 受控开放（二次确认 + backup_id/expected_version + 恢复前自动备份 + correlation_id 审计）。
- 不为通过客户端门而用桩伪造 DB 语义；DB 语义验证归 `TASK-I1.1-005`。
- 日志携带 correlation_id，禁止记录密钥和私有推理内容。
- PR 链接该 Task ID，责任 reviewer 通过。
- 更新任务状态、追踪矩阵和实际测试证据。

## 关联权威文档
- `docs/02_产品需求规格说明书.md`
- `docs/03_信息架构与页面交互规格.md`
- `docs/04_领域模型与业务规则.md`
- `docs/09_持久化数据模型.md`
- `docs/14_开发任务拆分与依赖.md`
- `docs/15_测试策略与验收计划.md`
- `docs/24_前端技术架构与实现规范.md`

- `docs/44_每迭代真实客户端验证与开发修复全验证闭环规范.md`（每任务验证矩阵和真实客户端闭环）

## 关联机器契约
- `contracts/traceability.csv`
- `contracts/commands.yaml`
- `contracts/events.yaml`
- `contracts/ipc.schema.json`
- `contracts/schema.sql`

## Definition of Ready
- 依赖任务已验收，或迭代负责人记录了明确的并行/临时 Mock 决策。
- 本任务的输入、输出、边界和验收条件已由负责人与验收角色确认。
- 需修改的 JSON Schema / SQL / command / event 已有明确版本与兼容策略（本卡已冻结：additive-only bump 1.5.0）。
- 测试环境、fixture、测试数据和本地权限已准备。
- 如实现范围改变数据模型或行为语义，先创建 ADR/Revision，再开始代码修改。

## 评审交付要求
- Pull Request 标题或描述引用本 Task ID。
- PR 描述列出实际修改模块、迁移/契约变更、测试命令及结果、已知限制。
- Reviewer 按本卡验收条件逐条勾选；未通过项不得以"代码已合并"视为完成。


## Implementation Contract（与 tasks.yaml 同步）

**Readiness:** `ready`

### Write Scopes
- `contracts/commands.yaml`
- `contracts/ipc.schema.json`
- `contracts/events.yaml`
- `src-tauri/desktop/`
- `src/src/features/diagnostics/`
- `src/src/shared/api/ipc.ts`
- `src/src/app/`
- `src/src/ipc.test.ts`
- `tests/`
- `docs/`

### Test Commands
```bash
pnpm --dir src test
pnpm --dir src run typecheck
cargo test --manifest-path src-tauri/desktop/Cargo.toml
python tests/test_document_contracts.py
python tests/test_client_validation_contracts.py
```

### Implementation Steps
1. 读取本卡引用的需求/设计/契约，并将实现目标限定为：DB 命令契约 additive-only 扩展、Diagnostics 真实 DB 操作入口、三处放行一致、契约版本 1.5.0 对齐；DB 核心迁移/备份语义由 `TASK-I1.1-005` 实现，本任务不得用桩伪造 DB 语义。
2. 在 `contracts/commands.yaml` 新增 `db.getStatus`（只读）、`db.migrate`、`db.backup`、`db.restore`（mutating）四个 method，在 `contracts/ipc.schema.json` 增加 request/result `$defs`；现有 method/字段不删不改，契约版本 additive-only bump 到 1.5.0，commands/events/ipc title 与 `src-tauri/desktop/src/lib.rs` 的契约版本断言同步。
3. 所有 mutating DB 命令强制 `idempotency_key`：UI 每次逻辑操作生成一次 UUID，重试同键返回原结果/错误且不重复副作用；按 method + 目标库/backup_id 作用域持久化，复用 `contracts/schema.sql` 的 `command_idempotency` 表。
4. `db.restore` 受控开放：仅开发/诊断入口、显式二次确认、绑定 `backup_id`/`expected_version`/revision、恢复前自动备份当前库，correlation_id 审计日志，不接受任意 SQL/任意路径/任意备份源。
5. 在 `src-tauri/desktop` 注册 DB 命令，`capabilities/`、`permissions/`、`build.rs` 命令清单三处原子一致，同步 `src/src/shared/api/ipc.ts` 的 `ALLOWED_COMMANDS`/`IpcClient` facade 与 Rust `invoke_handler`。
6. 在 `DiagnosticsPage` 增加 DB 状态、migration 版本、备份/恢复操作与失败注入控件，全部来自真实 IPC 回包；handler 与 005 sqlite 实现之间保持稳定的 IPC 契约 seam。
7. 保留 002 的 Windows MSI 与 015 的 macOS 构建能力，以 `pnpm --dir src exec tauri build --bundles app` 验证 macOS 目标。
8. 为测试 ID TC-035, TC-043, TC-105, TC-106, TC-109 增加成功、失败、边界、幂等和恢复测试。
9. 运行本卡 test_commands，记录每条命令 exit code、测试 ID 和证据引用。
10. 为本任务建立并冻结 client_validation 场景；由独立 Client Operation Verifier 在真实运行的 Maestro 客户端上执行全部验收路径并归档证据。
11. 任何修复产生新 Head SHA 后，必须重跑本任务完整必需验证矩阵（CR、自动化/契约/集成/回归、真实客户端操作、适用的 E2E/OS/安全验证），不得只重跑失败项。

### Failure Cases
- 输入/状态不满足前置条件时拒绝执行并返回稳定错误码
- 重复命令/事件不得重复产生副作用（幂等）
- 权限不足、依赖未完成或资源冲突必须阻止状态推进
- 进程/Daemon 中断后保留检查点和历史记录，不覆盖已有结果
- 失败 migration 不得进入半可用状态；`db.restore` 未二次确认或 backup_id/expected_version/idempotency_key 缺失时拒绝执行

### Design References
- `docs/02_产品需求规格说明书.md`
- `docs/03_信息架构与页面交互规格.md`
- `docs/04_领域模型与业务规则.md`
- `docs/09_持久化数据模型.md`
- `docs/14_开发任务拆分与依赖.md`
- `docs/15_测试策略与验收计划.md`
- `docs/24_前端技术架构与实现规范.md`

### Contract References
- `contracts/traceability.csv`
- `contracts/commands.yaml`
- `contracts/events.yaml`
- `contracts/ipc.schema.json`
- `contracts/schema.sql`

## 决策来源
- `DB-I1.1-005-001`（D3，维护者 2026-12-07 会话批准）：方案 A 新增前置任务 `TASK-I1.1-016` + D3 契约；契约 additive-only bump 到 1.5.0（不 bump 的显式例外被否决）；`db.restore` 在 Diagnostics 受控开放（二次确认 + backup_id/expected_version/idempotency_key + 恢复前自动备份 + correlation_id 审计）。
- 依据：`docs/iterations/I1.1-session.md`「TASK-I1.1-005 DoR 重判与 D3 决策」段；Brief `DB-I1.1-005-001` 存于仓库外 `/tmp/maestro-decision/TASK-I1.1-005-D3-20261207T150404Z/`。
- 若 016 无法在不实现 DB 核心的情况下通过真实客户端门，须回报维护者改用 A′（016 依赖 005 且 005 获临时 DoR 例外），不得静默降级或放宽 DOC-44。
- **`PCR-I1.1-005-001`（D3，维护者 2026-12-08 会话批准）**：该条款已触发并执行 A′。实测基线无任何 SQLite 执行层（无 `rusqlite`/`sqlx` 依赖、无连接代码、daemon 的 `db_state` 硬编码 `NOT_CONFIGURED`），016 的 AC-01 无法在不实现 DB 核心时真实通过；而 005 的客户端门又依赖本任务交付的 GUI，二者互为前置。据此反转执行顺序：005 先交付 DB 核心（其 G-CLIENT 暂缓、以 cargo 级真实测试覆盖语义，任务停在 `claimed` 不得完成），本任务随后交付契约 1.5.0 + 命令通道 + GUI，两条任务的客户端门在同一 Head SHA 上跑通并分别回填。详见 `docs/iterations/i1.1/TASK-I1.1-005/PCR-001-a-prime-dependency-reversal.md`。
