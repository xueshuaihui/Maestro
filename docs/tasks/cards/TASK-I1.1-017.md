# TASK-I1.1-017 — Desktop↔maestro-daemon Supervisor 接线与契约正式化（D2）

| 属性 | 值 |
|---|---|
| 迭代 | I1.1 |
| 优先级 | P0 |
| 领域 | Desktop |
| 负责角色 | Desktop |
| 验收角色 | Tech Lead |
| 建议估点 | 3 SP（Kickoff 重新估算） |
| 状态 | completed |
| 依赖 | TASK-I1.1-016 |
| 测试 | TC-025、TC-043、TC-105、TC-106、TC-109 |

## 目标
为 `TASK-I1.1-003`（Daemon 单实例生命周期与进程监督）的强制真实客户端验证提供可达路径：desktop 是独立 workspace 且当前不依赖 `maestro-daemon`/`maestro-application`，003 在其冻结 write_scopes 内实现的 supervisor 不会被真实 Desktop 客户端调用，G-CLIENT 只能重验 015。本任务让 desktop 以本地 path 依赖 `maestro-daemon`，把 Diagnostics 的 Refresh Health/Start-Reconnect/Shutdown 经 desktop bridge 委托给 003 supervisor API，使 003 的单实例锁/崩溃识别/退出策略可从真实客户端触发并对账；并把 daemon health 字段正式写入 `SystemStatus` schema，additive-only bump 契约到 1.6.0。解决 `DB-I1.1-003-002`（D2，维护者 2026-12-08 批准）识别的执行级 DoR 缺口。

## 实现范围
在 `src-tauri/desktop/Cargo.toml` 增加 `path = "../crates/maestro-daemon"` 本地依赖（零 crates.io 新增，根 workspace D-K7 零第三方约束不变）；定义并冻结 `maestro-daemon` supervisor 的最小对外 API seam（单实例判定、崩溃状态读取、优雅关闭入口），使 003 在其 write_scopes 内实现核心时保持稳定接口；在 `DiagnosticsPage` 把 Refresh/Start-Reconnect/Shutdown 的判定来源从 desktop 本地 `Supervisor` 切换为经 bridge 委托的 maestro-daemon supervisor，全部回显来自真实 IPC 回包；在 `contracts/ipc.schema.json` 把 `instance_id`/`pid`/`parent_pid`/`heartbeat_seq`/`heartbeat_at`/`started_at`/`uptime_ms`/`reason`/`scan_state` 正式写入 `SystemStatus` `$defs`，additive-only bump 契约到 1.6.0（承接 016 的 1.5.0），commands/events/ipc title 与 `src-tauri/desktop/src/lib.rs` 断言同步。本任务**只提供真实可达路径，不重复实现 015 的 spawn_gate/stale-publication 不 respawn，也不抢先实现 003 的单实例锁/崩溃退避核心**；禁用桩/硬编码伪造调用链（DOC-44 §3.3）。

## 交付物
desktop 本地 path 依赖与 bridge 调用 maestro-daemon supervisor 的真实调用链（Diagnostics → desktop bridge → maestro-daemon supervisor → 真实 `--daemon` 进程/日志 cid 对账）；`SystemStatus` 正式 daemon health 字段；契约版本 1.6.0 对齐；可被 003 G-CLIENT 复用的真实客户端入口；macOS 可构建目标（不破坏 002 Windows MSI 与 015/016 macOS 能力）。

## 验收标准
- [x] AC-01：从真实客户端 Diagnostics 的 Refresh/Start-Reconnect 经 desktop bridge 调用 maestro-daemon supervisor 并回显其真实 instance_id/pid/heartbeat
- [x] AC-02：Shutdown 经 bridge 委托 003 supervisor 且回包与 correlation_id 可对账真实 daemon 日志
- [x] AC-03：契约 1.6.0 中 SystemStatus 正式包含 daemon health 字段且现有字段不删不改

## 测试要求
实现对应测试：TC-025、TC-043、TC-105、TC-106、TC-109。测试必须覆盖成功路径和至少一个关键失败/冲突路径（含 bridge 未真正委托、path 依赖加载失败、契约 bump 删除既有字段被拒）；接线必须证明真实路径被触发（非 mock/API-only/CLI-only）；结果写入该迭代 session 记录。

## 强制真实客户端操作验证（V1.9.2）
- **必须执行：** `required=true`；验证角色：`client_operation_verifier`；客户端类型：`maestro_desktop_client`。
- **入口：** `Maestro Desktop Client：Dev/Diagnostics Screen（Daemon Health）`
- **场景清单：** `Task Execution Plan 中冻结的 client_validation.scenarios`
- **场景覆盖：** 每条 AC-xx 至少对应一个独立 scenario；Planner 必须在 Task Execution Plan 中冻结 GUI 前置条件、具体操作步骤、预期结果、失败/恢复路径和清理步骤。
- **必须由独立 Client Operation Verifier 逐条执行；禁止 Mock/API-only/CLI-only/截图审阅/Implementer 自测替代：**
- `CLIENT-TASK-I1.1-017-01` — 从真实客户端界面操作并验证：Diagnostics Refresh Health/Start-Reconnect 经 desktop bridge 调用 maestro-daemon supervisor 并回显其真实 instance_id/pid/heartbeat（验收引用：AC-01）
- `CLIENT-TASK-I1.1-017-02` — 从真实客户端界面操作并验证：Shutdown 经 bridge 委托 003 supervisor 且回包与 correlation_id 可对账真实 daemon 日志（验收引用：AC-02）
- `CLIENT-TASK-I1.1-017-03` — 从真实客户端界面操作并验证：契约 1.6.0 的 SystemStatus 正式包含 daemon health 字段且现有字段不删不改（验收引用：AC-03）
- **证据：** `tested_commit_sha_equal_pr_head_sha`、`client_build_id_and_version`、`os_version_architecture_and_runtime_profile`、`tester_session_id_and_timestamp`、`scenario_steps_expected_actual_and_pass_fail`、`screenshots_or_screen_recording`、`sanitized_client_daemon_host_logs`、`evidence_artifact_refs`。
- **修复闭环：** 任一验证方式发现问题均回交 Fix Implementer；每次修复产生新 Head SHA 后，旧证据全部失效，必须在新 SHA 上重跑完整必需验证矩阵直至全部 PASS。

## 完成定义
- 真实客户端操作验证报告 PASS，且 tested_commit_sha、client_build_id 对应本次 PR Head SHA。
- CR、QA、客户端真实操作验证及适用的 E2E/安全/性能/可访问性验证全部通过。
- 修复产生新 Head SHA 后，本任务完整必需验证矩阵已重跑并全部通过。
- 对应实现与 `contracts/` / `docs/` 契约一致；契约 additive-only bump 到 1.6.0，现有字段不删不改。
- desktop 以本地 path 依赖 maestro-daemon，零 crates.io 新增，根 workspace D-K7 不变；调用链可为 003 的 G-CLIENT 复用且证明真实路径被触发。
- 不重复 015 的 spawn_gate/stale-publication 语义，不抢先实现 003 的单实例/崩溃核心，不用桩伪造调用链。
- 日志携带 correlation_id，禁止记录密钥和私有推理内容。
- PR 链接该 Task ID，责任 reviewer 通过。
- 更新任务状态、追踪矩阵和实际测试证据。

## 关联权威文档
- `docs/02_产品需求规格说明书.md`
- `docs/04_领域模型与业务规则.md`
- `docs/14_开发任务拆分与依赖.md`
- `docs/15_测试策略与验收计划.md`
- `docs/24_前端技术架构与实现规范.md`

- `docs/44_每迭代真实客户端验证与开发修复全验证闭环规范.md`（每任务验证矩阵和真实客户端闭环）

## 关联机器契约
- `contracts/traceability.csv`
- `contracts/commands.yaml`
- `contracts/events.yaml`
- `contracts/ipc.schema.json`

## Definition of Ready
- 依赖任务已验收（016 完成后方可 claim 本任务）。
- 本任务的输入、输出、边界和验收条件已由负责人与验收角色确认。
- 需修改的 JSON Schema 已有明确版本与兼容策略（本卡已冻结：additive-only bump 1.6.0，承接 016 的 1.5.0）。
- 测试环境、fixture、测试数据和本地权限已准备。
- 如实现范围改变数据模型或行为语义，先创建 ADR/Revision，再开始代码修改。

## 评审交付要求
- Pull Request 标题或描述引用本 Task ID。
- PR 描述列出实际修改模块、契约变更、测试命令及结果、已知限制（含 desktop Cargo.lock/release binary 字节变化）。
- Reviewer 按本卡验收条件逐条勾选；未通过项不得以"代码已合并"视为完成。


## Implementation Contract（与 tasks.yaml 同步）

**Readiness:** `ready`

### Write Scopes
- `src-tauri/desktop/`
- `src-tauri/crates/maestro-daemon/`
- `src-tauri/crates/maestro-application/`
- `contracts/ipc.schema.json`
- `contracts/commands.yaml`
- `contracts/events.yaml`
- `src/src/features/diagnostics/`
- `src/src/shared/api/ipc.ts`
- `tests/`

### Test Commands
```bash
pnpm --dir src test
pnpm --dir src run typecheck
cargo test --manifest-path src-tauri/desktop/Cargo.toml
cargo test --workspace
python tests/test_document_contracts.py
python tests/test_client_validation_contracts.py
```

### Implementation Steps
1. 读取本卡引用的需求/设计/契约，并将实现目标限定为：desktop 本地 path 依赖接线、Diagnostics→desktop bridge→maestro-daemon supervisor 的真实调用链、daemon health 字段契约正式化与 1.6.0 对齐；不重复 015 的 spawn_gate/stale-publication 不 respawn，也不抢先实现 003 的单实例锁/崩溃退避核心。
2. 在 `src-tauri/desktop/Cargo.toml` 增加 `path = "../crates/maestro-daemon"` 本地依赖；根 workspace D-K7 零第三方约束不变，禁止新增任何 crates.io 依赖；desktop Cargo.lock/release binary 字节变化须在 PR 描述记录。
3. 定义并冻结 maestro-daemon supervisor 的最小对外 API（单实例判定、崩溃状态读取、优雅关闭入口），使 003 在其 write_scopes 内实现核心时保持稳定的 seam；017 只接线不伪造单实例/崩溃语义。
4. 在 `contracts/ipc.schema.json` 把 instance_id/pid/parent_pid/heartbeat_seq/heartbeat_at/started_at/uptime_ms/reason/scan_state 正式写入 SystemStatus `$defs`；现有 method/字段不删不改，契约 additive-only bump 到 1.6.0（承接 016 的 1.5.0），commands/events/ipc title 与 `src-tauri/desktop/src/lib.rs` 断言同步。
5. 在 DiagnosticsPage 将 Refresh Health/Start-Reconnect/Shutdown 的判定来源从 desktop 本地 Supervisor 切换为经 bridge 委托的 maestro-daemon supervisor，全部回显来自真实 IPC 回包；capabilities/permissions/build.rs 命令清单三处保持原子一致。
6. 保留 002 Windows MSI 与 015/016 macOS 构建能力；以 `pnpm --dir src exec tauri build --bundles app` 验证 macOS 目标。
7. 为测试 ID TC-025, TC-043, TC-105, TC-106, TC-109 增加成功、失败、边界与调用链对账测试；接线必须证明真实路径被触发（非 mock/API-only/CLI-only）。
8. 运行本卡 test_commands，记录每条命令 exit code、测试 ID 和证据引用。
9. 为本任务建立并冻结 client_validation 场景；由独立 Client Operation Verifier 在真实运行的 Maestro 客户端上执行全部验收路径并归档证据。
10. 任何修复产生新 Head SHA 后，必须重跑本任务完整必需验证矩阵（CR、自动化/契约/集成/回归、真实客户端操作、适用的 E2E/OS/安全验证），不得只重跑失败项。

### Failure Cases
- 输入/状态不满足前置条件时拒绝执行并返回稳定错误码
- 重复命令/事件不得重复产生副作用（幂等）
- 权限不足、依赖未完成或资源冲突必须阻止状态推进
- 进程/Daemon 中断后保留检查点和历史记录，不覆盖已有结果
- desktop 无法加载 maestro-daemon path 依赖或 bridge 未真正委托 supervisor 时拒绝声称接线完成
- 契约 bump 若删除/改写既有字段则拒绝（additive-only 硬约束）

### Design References
- `docs/02_产品需求规格说明书.md`
- `docs/04_领域模型与业务规则.md`
- `docs/14_开发任务拆分与依赖.md`
- `docs/15_测试策略与验收计划.md`
- `docs/24_前端技术架构与实现规范.md`

### Contract References
- `contracts/traceability.csv`
- `contracts/commands.yaml`
- `contracts/events.yaml`
- `contracts/ipc.schema.json`

## 决策来源
- `DB-I1.1-003-002`（D2，维护者 2026-12-08 会话批准）：方案 A 新增前置任务 `TASK-I1.1-017` 持有 desktop 最小接线；003 写范围冻结、depends_on 追加 017；crate 依赖以本地 path 依赖 `../crates/maestro-daemon` 成立（零 crates.io 新增，根 workspace D-K7 不变）；契约 additive-only bump 到 1.6.0（维护者选择正式化 daemon health 字段，比 Brief 的"不触碰契约"推荐更严格）。
- 依据：`docs/iterations/I1.1-session.md`「TASK-I1.1-003 DoR 重判与 D2 决策」段；Brief `DB-I1.1-003-002` 存于仓库外 `/tmp/maestro-decision/TASK-I1.1-003-D2-20261208T150605Z/`。
- 017 与 016 同为 Desktop 写范围，必须串行（不得并行写 `src-tauri/desktop/`）；003 的 `task_spec_sha256` 与计划 base/hash 在 claim 前按实际字节重算，不得用预测值代替。
