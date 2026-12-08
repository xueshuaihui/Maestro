# TASK-I1.1-015 — Desktop↔Daemon 接线与 Diagnostics 可观测

| 属性 | 值 |
|---|---|
| 迭代 | I1.1 |
| 优先级 | P0 |
| 领域 | Desktop |
| 负责角色 | Desktop |
| 验收角色 | Tech Lead |
| 建议估点 | 5 SP（Kickoff 重新估算） |
| 状态 | completed |
| 依赖 | TASK-I1.1-002 |
| 测试 | TC-043、TC-105、TC-106、TC-109 |

## 目标
为 Maestro Desktop Client 提供真实、可观测的 Daemon 接入路径：桌面壳能启动/连接一个真实的 Daemon 进程，Dev/Diagnostics Screen 能显示来自真实 IPC 回包的 Daemon 状态与健康信息，为 `TASK-I1.1-003`（Daemon 单实例生命周期与进程监督）的强制真实客户端验证提供可执行入口。本任务解决 `DB-I1.1-003-001`（D2，维护者 2026-12-07 批准）识别的集成缺口：002 交付的诊断页是骨架（`system.getStatus` 返回硬编码 `DISCONNECTED`），003 与其后继任务均无客户端写权限，导致 003 的 AC 无法从真实客户端观测。

## 实现范围
在 Desktop 壳内按 I0.1 Spike 已验证的零第三方依赖范式，实现 Daemon 进程的 spawn/connect 生命周期、心跳与存活判定、状态投影，并把真实状态接入 Dev/Diagnostics Screen；注册并放行既有契约命令 `system.getStatus` / `system.shutdown`，不新增 command/event/schema（D2 口径）。此阶段提供**最小真实 Daemon**：它是真实独立进程、写真实心跳、对真实 IPC 命令回包，不是 Mock/桩/截图；其单实例锁、崩溃识别、退出策略等 supervisor 语义由后续 `TASK-I1.1-003` 在本框架上实现。

## 交付物
可启动/连接真实 Daemon 的 Desktop 壳；显示真实 Daemon 状态与健康的 Dev/Diagnostics Screen；按既有契约放行的 IPC 命令与状态投影；macOS 可构建目标（不破坏 002 的 Windows MSI 能力）。

## 验收标准
- [x] AC-01：从真实客户端启动后 Diagnostics 显示真实 IPC 回包的状态与心跳而非硬编码常量
- [x] AC-02：真实 Daemon 终止后状态翻转且无 stale healthy
- [x] AC-03：基于既有 system.shutdown 契约的关闭入口可对账真实回包与 correlation_id

## 测试要求
实现对应测试：TC-043、TC-105、TC-106、TC-109。测试必须覆盖成功路径和至少一个关键失败/冲突路径；结果写入该迭代 session 记录。

## 强制真实客户端操作验证（V1.9.2）
- **必须执行：** `required=true`；验证角色：`client_operation_verifier`；客户端类型：`maestro_desktop_client`。
- **入口：** `Maestro Desktop Client：Dev/Diagnostics Screen`
- **场景清单：** `Task Execution Plan 中冻结的 client_validation.scenarios`
- **场景覆盖：** 每条 AC-xx 至少对应一个独立 scenario；Planner 必须在 Task Execution Plan 中冻结 GUI 前置条件、具体操作步骤、预期结果、失败/恢复路径和清理步骤。
- **必须由独立 Client Operation Verifier 逐条执行；禁止 Mock/API-only/CLI-only/截图审阅/Implementer 自测替代：**
- `CLIENT-TASK-I1.1-015-01` — 从真实客户端界面操作并验证：启动后连接/拉起真实 Daemon，Diagnostics 显示真实 IPC 回包的状态与心跳（验收引用：AC-01）
- `CLIENT-TASK-I1.1-015-02` — 从真实客户端界面操作并验证：真实 Daemon 被终止后 Diagnostics 状态翻转且无 stale healthy（验收引用：AC-02）
- `CLIENT-TASK-I1.1-015-03` — 从真实客户端界面操作并验证：基于既有 system.shutdown 契约的关闭入口可对账真实回包与 correlation_id（验收引用：AC-03）
- **证据：** `tested_commit_sha_equal_pr_head_sha`、`client_build_id_and_version`、`os_version_architecture_and_runtime_profile`、`tester_session_id_and_timestamp`、`scenario_steps_expected_actual_and_pass_fail`、`screenshots_or_screen_recording`、`sanitized_client_daemon_host_logs`、`evidence_artifact_refs`。
- **修复闭环：** 任一验证方式发现问题均回交 Fix Implementer；每次修复产生新 Head SHA 后，旧证据全部失效，必须在新 SHA 上重跑完整必需验证矩阵直至全部 PASS。

## 完成定义
- 真实客户端操作验证报告 PASS，且 tested_commit_sha、client_build_id 对应本次 PR Head SHA。
- CR、QA、客户端真实操作验证及适用的 E2E/安全/性能/可访问性验证全部通过。
- 修复产生新 Head SHA 后，本任务完整必需验证矩阵已重跑并全部通过。
- 对应实现与 `contracts/` / `docs/` 契约一致。
- 不新增 command/event/schema；复用 `system.getStatus`/`system.shutdown` 与 `daemon.health.changed`（若必须新增字段则升级 D3）。
- 日志携带 correlation_id，禁止记录密钥和私有推理内容。
- PR 链接该 Task ID，责任 reviewer 通过。
- 更新任务状态、追踪矩阵和实际测试证据。

## 关联权威文档
- `docs/02_产品需求规格说明书.md`
- `docs/03_信息架构与页面交互规格.md`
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
- `src-tauri/desktop/`
- `src/src/features/diagnostics/`
- `src/src/shared/api/ipc.ts`
- `src/src/app/`
- `src/src/ipc.test.ts`
- `src/src/state-machine.test.ts`
- `docs/`

> 后四条由 `PCR-I1.1-015-001`（D2，维护者 2026-12-08 批准）追加：`App.tsx` 是唯一持有 IPC 客户端与
> 页面 reducer 的地方（轮询/关闭接线必改）；`ipc.test.ts:33` 断言「恰好两条命令」必须随
> `system.shutdown` 放行改为三条；TC-043 的七条用例住在 `state-machine.test.ts`；证据与 ADR 落 `docs/`。

### Test Commands
```bash
pnpm --dir src test
pnpm --dir src run typecheck
cargo test --manifest-path src-tauri/desktop/Cargo.toml
```

### Implementation Steps
1. 读取本卡引用的需求/设计/契约，并将实现目标限定为：Desktop 壳启动/连接真实 Daemon、心跳与状态投影、Diagnostics 真实可观测、既有契约命令放行。
2. 按 I0.1 Spike 已验证的进程范式（`--daemon` 自 spawn、心跳文件、父亡自退）在 `src-tauri/desktop/` 内实现最小真实 Daemon。
   **依赖边界经 `PCR-I1.1-015-002`（D2）修订**：根 workspace 维持零第三方 crate（D-K7 不变）；
   desktop crate 新增 `serde_json` 直依赖（该版本本就在 `Cargo.lock` 内，锁文件与产物字节零变化）。
   `kill(pid,0)` 在 Windows 无等价 std 能力，改用 **stdin EOF 父亡检测**（`PCR-I1.1-015-003`）。
3. 注册并放行既有契约命令 `system.getStatus` / `system.shutdown`，使 `system.getStatus` 返回真实 Daemon 状态投影而非硬编码常量；`capabilities/`、`permissions/`、`build.rs` 命令清单三处一致。
4. 在 `DiagnosticsPage` 增加实例标识、心跳、状态、reason、健康时间线与健康刷新入口，全部来自真实 IPC 回包。
5. 保留 002 的 Windows MSI 构建能力，并按 `pnpm --dir src exec tauri build --bundles app` 验证 macOS 可构建目标。
6. 为测试 ID TC-043, TC-105, TC-106, TC-109 增加成功、失败、边界和恢复测试。
7. 运行本卡 test_commands，记录每条命令 exit code、测试 ID 和证据引用。
8. 为本任务建立并冻结 client_validation 场景；由独立 Client Operation Verifier 在真实运行的 Maestro 客户端上执行全部验收路径并归档证据。
9. 任何修复产生新 Head SHA 后，必须重跑本任务完整必需验证矩阵（CR、自动化/契约/集成/回归、真实客户端操作、适用的 E2E/OS/安全验证），不得只重跑失败项。

### Failure Cases
- 输入/状态不满足前置条件时拒绝执行并返回稳定错误码
- 重复命令/事件不得重复产生副作用（幂等）
- 权限不足、依赖未完成或资源冲突必须阻止状态推进
- 进程/Daemon 中断后保留检查点和历史记录，不覆盖已有结果

### Design References
- `docs/02_产品需求规格说明书.md`
- `docs/03_信息架构与页面交互规格.md`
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
- `DB-I1.1-003-001`（D2，维护者 2026-12-07 会话批准；方案 A 新增前置任务 + 接线自带最小真实 daemon；若必须新增命令字段或用户可见关闭权限则升 D3）。
- 依据：`docs/iterations/I1.1-session.md`「增量 DoR 重判」与「架构调用链调研与执行方案」段。

## 变更记录（PCR）
- `docs/iterations/i1.1/TASK-I1.1-015/PCR-001-write-scope-expansion.md`（D2，写范围精确扩容四条）
- `docs/iterations/i1.1/TASK-I1.1-015/PCR-002-daemon-channel-and-dependency-boundary.md`（D2，通道形态/`serde_json` 直依赖/平台范围）
- `docs/iterations/i1.1/TASK-I1.1-015/PCR-003-daemon-lifecycle-liveness-idempotency.md`（D1，生命周期/存活判定/幂等）

## 平台范围（经 PCR-002 修订）
- 本任务真实客户端验证范围为 `primary_supported_os`（Windows x86_64 为当前主平台）+ 本任务实际影响到的其他 OS。
- 「macOS 可构建目标」按**构建配置不破坏**口径交付（不新增 macOS 专属依赖、不引入平台条件编译错误）；
  Windows 上**不得**声称 macOS 构建或客户端验证通过。macOS 未覆盖项记入 `result.json` 的 `known_limitations`。
