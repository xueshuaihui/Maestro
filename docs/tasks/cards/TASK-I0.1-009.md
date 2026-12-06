# TASK-I0.1-009 — 跨平台（Windows 可用）Spike Client Harness

| 属性 | 值 |
|---|---|
| 迭代 | I0.1 |
| 优先级 | P0 |
| 领域 | Adapter/Desktop |
| 负责角色 | Desktop |
| 验收角色 | Tech Lead |
| 建议估点 | 5 SP（Kickoff 重新估算） |
| 状态 | completed |
| 执行机器 | 机 B（Windows） |
| 依赖 | TASK-I0.1-001 |
| 测试 | TC-001、TC-015、TC-101、TC-105、TC-106、TC-108、TC-109 |

## 目标
把 TASK-I0.1-001 交付的 macOS 专用 Spike Client Harness 演进为跨平台可运行版本，使机 B（Windows）能在本机执行自己的真实客户端 Gate，而不是把客户端验收永久外包给机 A。本任务是 DOC-044 §9 所要求的"扩展 Harness 公共 API 时必须提交 Plan Change Request 和独立依赖任务"中的那个独立依赖任务，决策编号 D-14（维护者 2026-12-05 批准）。

## 实现范围
在 `docs/spikes/i0.1/TASK-I0.1-009/` 内交付便携版 Harness：Tauri v2 + Windows WebView2（主用平台）与既有 macOS 26.6.2/x86_64 路径并存；提供 Windows 构建/安装/卸载脚本、Scenario Manifest 加载、真实 Spike 组件调用、实际结果与脱敏日志展示、截图/录屏证据采集。实现方式是**复制** 001 的 Harness 到 `docs/spikes/i0.1/TASK-I0.1-009/client-harness/` 后改造，绝不修改 `docs/spikes/i0.1/TASK-I0.1-001/`（该目录 diff 必须为空），不写入 `src/`、`src-tauri/`。

**接线选择（D-14，选 Option 1 并说明理由）**：TASK-I0.1-002/003/007 的 `client_validation.entrypoint` 改指 `docs/spikes/i0.1/TASK-I0.1-009/client-harness/`，`platform_scope` 以 Windows 为主。理由：这三个任务在机 B（Windows）执行，而 001 的 Harness 只支持 macOS（`daemon.rs` 用 `libc::kill/getppid/SIGTERM`、`files.rs:205` 硬编码 `/usr/bin/open`、`tauri.conf.json` 只产出 `app`、`install.sh` 只装 `.app`），在 Windows 上根本无法产出客户端证据；`client-validation.schema.json` 是 `additionalProperties: false` 且 `entrypoint` 为单值字符串，Option 2（并列第二个 entrypoint）必须扩宽 schema，因此被排除。002/003/007 保留对 001 的依赖（Harness 能力与场景语义来源），并新增对 009 的硬依赖（可运行的 Windows 入口）。

## 交付物
跨平台 Harness 源码与 Windows 构建/安装脚本、Windows 真实运行证据（环境、截图/录屏、脱敏日志）、平台支持矩阵（Windows 主用 / macOS 保留）、平台限制与差异的 ADR 增补，以及 `ADR-009`：记录 DOC-044 §6 "统一迭代候选客户端" 与"按执行平台选择 Harness"之间的张力与取舍；由 Tech Lead 签署、以 TASK-I0.1-008 为汇总归集点（独立验证原则与 ADR-SPIKE-001 先例），009 不自签。

## 验收标准
- [ ] AC-01：Windows 10 x64 上构建、安装并真实启动 Harness
- [ ] AC-02：Windows 上加载 Scenario Manifest 并触发真实组件、展示实际结果/错误/脱敏日志
- [ ] AC-03：共享平台抽象层在 Windows 单测通过，且 `docs/spikes/i0.1/TASK-I0.1-001/` 零改动（该目录 diff 必须为空）；macOS 端到端回归由机 A 的 Orchestrator 在 009 的 PR Head SHA 上派发独立 Client Operation Verifier 执行，证据归档到 `docs/spikes/i0.1/TASK-I0.1-009/evidence/macos-regression/<run-id>/`；若机 A 尚未执行，009 将该条记为 `UNSUPPORTED` 并需维护者批准，禁止伪造 PASS
- [ ] AC-04：机 B 由独立 verifier 在 Windows 上完成完整客户端 Gate 并与 PR Head SHA 绑定

## 测试要求
实现对应测试：TC-001, TC-015, TC-101。测试必须覆盖成功路径和至少一个关键失败/冲突路径；结果写入该迭代 session 记录。TC-001（首次启动：UI 可交互、状态展示）与 TC-015（UI→Daemon→Adapter→Host→Result 完整可追踪）覆盖 Harness 真实启动与真实组件调用；TC-101（Windows OS CI）用于证明构建与单元测试在 Windows 上可复现；TC-105/106/108/109 由本任务真实客户端 Gate 与验证矩阵覆盖。

## 强制真实客户端操作验证（V1.9.2）
- **必须执行：** `required=true`；验证角色：`client_operation_verifier`；客户端类型：`spike_client_harness`。
- **入口：** `docs/spikes/i0.1/TASK-I0.1-009/client-harness/`
- **场景清单：** `docs/spikes/i0.1/TASK-I0.1-009/client-scenario.yaml`
- **平台范围：** `primary_supported_os`、`windows_10_x64`、`macos_preserved`（Windows 10.0.26200 / x86_64 为当前执行平台；macOS 26.6.2 / x86_64 端到端回归由机 A 保留。`primary_supported_os` 不表示首发 OS 已决定——ADR-SPIKE-001 只实测了 macOS）。
- **场景覆盖：** 每条 AC-xx 至少对应一个独立 scenario；Planner 必须在 Task Execution Plan 中冻结 GUI 前置条件、具体操作步骤、预期结果、失败/恢复路径和清理步骤。
- **必须由独立 Client Operation Verifier 逐条执行；禁止 Mock/API-only/CLI-only/截图审阅/Implementer 自测替代：**
- `CLIENT-TASK-I0.1-009-01` — 从真实客户端界面操作并验证：Windows 10 x64 上构建、安装并真实启动 Harness（验收引用：AC-01）
- `CLIENT-TASK-I0.1-009-02` — 从真实客户端界面操作并验证：Windows 上加载 Scenario Manifest 并触发真实组件、展示实际结果/错误/脱敏日志（验收引用：AC-02）
- `CLIENT-TASK-I0.1-009-03` — 从真实客户端界面操作并验证：共享平台抽象层在 Windows 单测通过、TASK-I0.1-001 目录 diff 为空，并展示机 A Orchestrator 在 009 PR Head SHA 上派发的 macOS 端到端回归状态与 `evidence/macos-regression/<run-id>/` 归档（未执行即 UNSUPPORTED）（验收引用：AC-03）
- `CLIENT-TASK-I0.1-009-04` — 从真实客户端界面操作并验证：机 B 由独立 verifier 在 Windows 上完成完整客户端 Gate 并与 PR Head SHA 绑定（验收引用：AC-04）
- **证据：** `tested_commit_sha_equal_pr_head_sha`、`client_build_id_and_version`、`os_version_architecture_and_runtime_profile`、`tester_session_id_and_timestamp`、`scenario_steps_expected_actual_and_pass_fail`、`screenshots_or_screen_recording`、`sanitized_client_daemon_host_logs`、`evidence_artifact_refs`。
- **修复闭环：** 任一验证方式发现问题均回交 Fix Implementer；每次修复产生新 Head SHA 后，旧证据全部失效，必须在新 SHA 上重跑完整必需验证矩阵直至全部 PASS。

## 完成定义
- 真实客户端操作验证报告 PASS，且 tested_commit_sha、client_build_id 对应本次 PR Head SHA。
- AC-01..04 四条场景均来自真实窗口操作（`CLIENT-TASK-I0.1-009-01..04`），无 Mock/API-only 替代。
- CR、QA、客户端真实操作验证及适用的 E2E/OS/安全/性能/可访问性验证全部通过。
- 修复产生新 Head SHA 后，本任务完整必需验证矩阵已重跑并全部通过。
- 对应实现与 `contracts/` / `docs/` 契约一致；平台限制以"未实测即 UNSUPPORTED/NOT_TESTED"记录，不得写成已支持。
- 日志携带 correlation_id，禁止记录密钥和私有推理内容。
- PR 链接该 Task ID，责任 reviewer 通过。
- 更新任务状态、追踪矩阵和实际测试证据。

## 关联权威文档
- `docs/02_产品需求规格说明书.md`
- `docs/04_领域模型与业务规则.md`
- `docs/14_开发任务拆分与依赖.md`
- `docs/15_测试策略与验收计划.md`
- `docs/24_前端技术架构与实现规范.md`

- `docs/40_I0.1_技术Spike执行与证据规范.md`

- `docs/44_每迭代真实客户端验证与开发修复全验证闭环规范.md`（每任务验证矩阵和真实客户端闭环；§9 要求扩展 Harness 公共 API 走独立依赖任务，本任务即该任务）
- `docs/spikes/i0.1/TASK-I0.1-009/adr/ADR-009-cross-platform-harness.md`（待本任务创建；记录 §6 统一迭代候选客户端张力与平台限制；Tech Lead 签署、008 汇总）

## 关联机器契约
- `contracts/traceability.csv`
- `contracts/commands.yaml`
- `contracts/events.yaml`
- `contracts/ipc.schema.json`

## Definition of Ready
- 依赖任务已验收，或迭代负责人记录了明确的并行/临时 Mock 决策（本任务依赖 TASK-I0.1-001 已 `completed`）。
- **工具链前置（当前未满足，必须先解决才能开工）**：机 B 现为 Windows 10.0.26200、rust host `x86_64-pc-windows-gnu`，**没有 MSVC 工具链、没有 Windows SDK**（WebView2 运行时 158.0.4370.61 已存在）。Tauri v2 的 Windows 目标需要 MSVC Build Tools + Windows SDK，安装并验证该前置条件属于本任务 DoR 的一部分，未完成前不得 Claim。
- 本任务的输入、输出、边界和验收条件已由负责人与验收角色确认。
- 需修改的 JSON Schema / SQL / command / event 已有明确版本与兼容策略（本任务不修改正式契约）。
- 测试环境、fixture、测试数据和本地权限已准备；Windows 构建产物不入库（源码 + lockfile + 脚本复现）。
- 如实现范围改变数据模型或行为语义，先创建 ADR/Revision，再开始代码修改。
- **证据诚实性**：任何未在真实 Windows 客户端上实测的平台能力必须标为 `UNSUPPORTED`/`NOT_TESTED`；禁止编造、复制 macOS 运行结果冒充 Windows 结果，也禁止用机 A 代跑后把结论写成机 B 实测。

## 评审交付要求
- Pull Request 标题或描述引用本 Task ID。
- PR 描述列出实际修改模块、迁移/契约变更、测试命令及结果、已知限制（尤其是 Windows 上未验证的平台行为）。
- Reviewer 按本卡验收条件逐条勾选；未通过项不得以"代码已合并"视为完成。


## Implementation Contract（与 tasks.yaml 同步）

**Readiness:** `ready`

### Write Scopes
- `docs/spikes/i0.1/TASK-I0.1-009/`
### Test Commands
```bash
pnpm --dir docs/spikes/i0.1/TASK-I0.1-009 test
pnpm --dir docs/spikes/i0.1/TASK-I0.1-009 typecheck
cargo test --manifest-path docs/spikes/i0.1/TASK-I0.1-009/src-tauri/Cargo.toml
```


### Implementation Steps
1. 读取本卡引用的需求/设计/契约，并将实现目标限定为：把 001 的 macOS 专用 Harness 演进为跨平台可运行版本（Windows 主用、macOS 保留），使机 B 能自行执行客户端 Gate。
2. I0.1 是技术 Spike 阶段；跨平台 Harness 源码、脚本和证据只能放在 `docs/spikes/i0.1/TASK-I0.1-009/`，不得修改 `docs/spikes/i0.1/TASK-I0.1-001/` 的公共源码，也不得写入 `src/`、`src-tauri/` 或任何生产目录。
3. 在声明的写入路径内实现：跨平台 Harness 源码与构建/安装脚本、Windows 真实运行证据、平台支持矩阵、平台限制 ADR 增补。
4. 按验收条件逐条实现和自检：Windows 10 x64 上可构建、安装并真实启动 Harness；Manifest 可加载并触发真实组件、展示实际结果/错误/脱敏日志；macOS 路径不退化；平台限制写入 ADR。
5. 为测试 ID TC-043, TC-101 增加成功、失败、边界和恢复测试
6. I0.1 不修改正式 contracts/、Schema、IPC 或 migration；发现正式契约问题时只记录 Spike 证据并提交 Plan Change Request，由负责人批准后安排后续迭代修改
7. 运行本卡 test_commands，记录每条命令 exit code、测试 ID 和证据引用
8. 为本任务建立并冻结 client_validation 场景；由独立 Client Operation Verifier 在真实运行的 Maestro 客户端上执行全部验收路径并归档证据。
9. 任何修复产生新 Head SHA 后，必须重跑本任务完整必需验证矩阵（CR、自动化/契约/集成/回归、真实客户端操作、适用的 E2E/OS/安全验证），不得只重跑失败项。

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
- `docs/24_前端技术架构与实现规范.md`
- `docs/40_I0.1_技术Spike执行与证据规范.md`

### Contract References
- `contracts/traceability.csv`
- `contracts/commands.yaml`
- `contracts/events.yaml`
- `contracts/ipc.schema.json`
