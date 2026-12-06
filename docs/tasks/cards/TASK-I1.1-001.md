# TASK-I1.1-001 — Monorepo、代码规范与 CI 基础

| 属性 | 值 |
|---|---|
| 迭代 | I1.1 |
| 优先级 | P0 |
| 领域 | Engineering |
| 负责角色 | Tech Lead |
| 验收角色 | QA |
| 建议估点 | 5 SP（Kickoff 重新估算） |
| 状态 | completed |
| 依赖 | TASK-I0.1-008 |
| 测试 | TC-035、TC-045、TC-105、TC-106、TC-109 |

## 目标
Monorepo、代码规范与 CI 基础 的目标是为 Maestro V1.0 提供可验收的端到端能力，不以单纯提交代码作为完成标准。

## 实现范围
按 Tauri 标准布局建立 Rust workspace（`src-tauri/`，含 crates：domain / application / infrastructure / ipc / daemon / adapters / ports）与前端工作区（`src/`）；固定 Rust/Node/Tauri 版本；配置 lint、typecheck、test 和构建 CI（`.github/workflows/`）。

## 交付物
仓库结构、lockfiles、CI workflow。

## 验收标准
- [ ] AC-01：干净 clone 可按 README 构建
- [ ] AC-02：CI 对 Rust/TS/SQL/YAML/JSON 运行检查

## 测试要求
实现对应测试：TC-035, TC-045。测试必须覆盖成功路径和至少一个关键失败/冲突路径；结果写入该迭代 session 记录。

## 强制真实客户端操作验证（V1.9.2）
- **必须执行：** `required=true`；验证角色：`client_operation_verifier`；客户端类型：`maestro_desktop_client`。
- **入口：** `Maestro Desktop Client：功能页面或开发诊断页`
- **场景清单：** `Task Execution Plan 中冻结的 client_validation.scenarios`
- **场景覆盖：** 每条 AC-xx 至少对应一个独立 scenario；Planner 必须在 Task Execution Plan 中冻结 GUI 前置条件、具体操作步骤、预期结果、失败/恢复路径和清理步骤。
- **必须由独立 Client Operation Verifier 逐条执行；禁止 Mock/API-only/CLI-only/截图审阅/Implementer 自测替代：**
- `CLIENT-TASK-I1.1-001-01` — 从真实客户端界面操作并验证：干净 clone 可按 README 构建（验收引用：AC-01）
- `CLIENT-TASK-I1.1-001-02` — 从真实客户端界面操作并验证：CI 对 Rust/TS/SQL/YAML/JSON 运行检查（验收引用：AC-02）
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
- `src-tauri/`
- `src/`
- `../.github/workflows/`
- `tests/`
- `docs/`

### Test Commands
```bash
cargo test --manifest-path src-tauri/Cargo.toml --workspace
cargo clippy --manifest-path src-tauri/Cargo.toml --workspace --all-targets -- -D warnings
```

### Implementation Steps
1. 读取本卡引用的需求/设计/契约，并将实现目标限定为：按 Tauri 标准布局建立 Rust workspace（`src-tauri/`）与前端工作区（`src/`）；固定 Rust/Node/Tauri 版本；配置 lint、typecheck、test 和构建 CI。
2. 在声明的写入路径内实现：仓库结构、lockfiles、CI workflow。
3. 按验收条件逐条实现和自检：干净 clone 可按 README 构建；CI 对 Rust/TS/SQL/YAML/JSON 运行检查。
4. 为测试 ID TC-035, TC-045 增加成功、失败、边界和恢复测试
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

### Contract References
- `contracts/traceability.csv`
- `contracts/commands.yaml`
- `contracts/events.yaml`
- `contracts/ipc.schema.json`


## Kickoff 决策（2026-12-06，维护者批准）

- **D-K1 布局**：本任务与全迭代采用 Tauri 标准布局——Rust 侧 `src-tauri/`（workspace 根与 `crates/*`），前端侧 `src/`（`src/features/*`），CI 在 `../.github/workflows/`（见 D-K6）。原卡面"建立 desktop/daemon/adapter/contracts/tests/docs 目录"的措辞作废，`write_scopes` 已同步修正。
- **D-K2 根级清单归属**：`docs/tasks/tests` 的写入范围校验器只接受目录前缀或已存在路径，故根级 `package.json` 不入范围；pnpm 工作区根定为 `src/`（`src/package.json` + `src/pnpm-workspace.yaml`），Rust 工具链固定在 `src-tauri/`。构建说明写入 `docs/`（仅新增构建章节/文件，不得改动既有编号文档的治理内容）。
- **D-K3 真实客户端门**：本任务只改构建/CI/元数据，不新增可操作页面，故 Planner 必须将 `CLIENT-TASK-I1.1-001-01/02` 定为 `scenario_mode: client_regression_smoke`，并在计划中填写 `mode_rationale`：以 I0.1 已交付的真实 Tauri Spike Client Harness（`docs/spikes/i0.1/TASK-I0.1-001/`）在 PR Head SHA 上启动并展示构建产物与 CI 检查结果；禁止以 curl / 直接 API / Mock UI 替代。
- **D-K6 CI 落点（计划期修正 D-K1/D-K2）**：GitHub Actions 只读取**仓库根**的 `.github/workflows/`，而本仓库的 `docs/` 是 Git 根（`/Users/xuesh/www/Maestro`）的子目录，`docs/.github/workflows/` 永远不会被 GitHub 执行。因此 AC-02 的唯一合法落点是仓库根的 `../.github/workflows/`，本卡 `write_scopes` 已显式声明该路径（不隐藏、不越权、不做静默范围扩张）。代价与边界：该目录是**本任务唯一**位于 `docs/` 之外的写入路径，存放 `ci.yml` 与说明性 `README.md`（后者用于让 `write_scopes` 里的 `../.github/workflows/` 在 claim 时可解析，不参与 CI 执行）；若后续仓库按 `README.md` 第 18 行的原始设计（`docs/` 内容作为仓库根）拍平，该路径自动变为 `.github/workflows/`，无需改代码，只需改范围声明。可逆：删除该目录即可回退。
- **D-K7 依赖边界**：本任务只交付**可构建、可检查的骨架**，不引入任何第三方 Rust crate（`Cargo.lock` 仅 7 个本地成员），以确保离线与低带宽环境仍能通过 CI 基线；真实依赖（serde、sqlx、tauri 等）由 002 及后续任务按其卡片引入。前端仅引入 `typescript`（typecheck/构建）与 Node 内置 `node:test`（单测），不引入 vitest/eslint，避免 001 阶段引入与能力无关的工具链风险。
- **D-K8 测试 ID 映射**：`TC-035` 在本任务按**迁移清单门禁**交付（迁移文件命名/顺序/校验和/重复版本拒绝，含失败路径单测），SQLite 实际执行与 V1.1→V1.2 数据升级属 TASK-I1.1-005，本任务只交付门禁与基线迁移文件；`TC-045` 按**开源合规清单**交付（`Cargo.lock`/`package.json` 依赖清点 + 许可证白名单断言 + NOTICE/SBOM 生成脚本），二者均在本卡证据中标注覆盖层级，不夸大为端到端完成。
- **D-K9 工具链固定机制（实现期计划变更，D2 已批准）**：**不交付** `src-tauri/rust-toolchain.toml`，改为 `dtolnay/rust-toolchain@1.98.1`（CI 固定）+ `scripts/check_toolchain.py`（断言机器**实际**版本等于清单值）+ `Cargo.toml` `rust-version = "1.98"`（MSRV 下限）。事实依据：交付该文件时 rustup 在每次 `cargo` 调用前整包安装独立 `1.98.1`，本机实测 37 分 40 秒后因 `rustfmt` 组件冲突失败，阻塞实现与 verifier 复现。审批路径：本卡与执行计划由 claim PR `d60e8fc` 冻结，该变更属 `docs/42_…:66` 的 **D2「计划/契约变更」**，已由项目维护者于 2026-12-06 批准，正式记录见 `docs/iterations/i1.1/TASK-I1.1-001/PCR-001-toolchain-pinning.md`（`PCR-I1.1-001-001`），计划 `decision_briefs` 记作 `D-06`。**残余风险 R-07**：本地开发者在未运行 `check_toolchain.py` 时可用更高版本编译，`rust-version` 只是下限；不得把 D-K9 表述为等价于 `rust-toolchain.toml`。可逆：加回一个文件 + 回退 `rust-version` + 删除脚本与 ci-plan 步骤。
- **D-K10 客户端门 Harness 边界（实现期计划变更，D2 已批准）**：D-K3 预设"用 I0.1 Harness 执行本任务两条 client regression smoke"在结构上不可行——Harness 的 adapter 注册硬编码只接受 `TASK-I0.1-###` 目录（`docs/spikes/i0.1/TASK-I0.1-001/src-tauri/src/discovery.rs` 的 `strip_prefix("TASK-I0.1-")`），故 `TASK-I1.1-001` 无法注册，点 Run 必然返回 `ADAPTER_UNAVAILABLE`（真实客户端实测，非推断）。已批准把两条场景的 `expected_result` 改为"该 SHA 客户端真实启动 + manifest 正确解析 2 条场景 + Daemon 运行 + 工件由 verifier 独立命令复现 + `ADAPTER_UNAVAILABLE` 逐字记录为注册域边界"，并明确该边界既不构成 adapter 执行 PASS，也不构成 FAIL。**残余风险 R-08**：adapter 绑定执行这一层本任务不再验证，必须在 TASK-I1.1-002 真客户端上重新覆盖，不得声称"客户端全链路已验"。完整记录见 `docs/iterations/i1.1/TASK-I1.1-001/PCR-002-client-harness-adapter-boundary.md`（计划 `decision_briefs` 记作 `D-07`）。
