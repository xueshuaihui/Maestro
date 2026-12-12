# REVIEW-CR-I1.1-010-20261212 — Independent Code Review (G-CR)

| 项 | 值 |
|---|---|
| review_id | `REVIEW-CR-I1.1-010-20261212` |
| task_id | `TASK-I1.1-010` |
| reviewed_head_sha | `008ca114163b5dbe15d274f234ca5e067446c4be` |
| base_sha | `ff0a534f3f61b71cb169a8958040cb01b829ab18` |
| worktree | `/Users/xuesh/www/Maestro-worktrees/TASK-I1.1-010` |
| 依据 | `git diff base..head`；`docs/iterations/i1.1/TASK-I1.1-010/TASK-EXECUTION-PLAN.yaml`；`docs/iterations/i1.1/TASK-I1.1-010/PCR-001-observability-scope.md`；任务卡 `docs/tasks/cards/TASK-I1.1-010.md`；`docs/tasks/tasks.yaml`；DOC-044/045 |
| 结论 | **CHANGES_REQUESTED** |

## 1. 范围与冻结状态

### 1.1 diff ⊆ PCR-001 批准写范围 — **FAIL（见 F-01）**
`git diff --name-status base..head` 共 11 个路径：

| 路径 | PCR-001:17 精确追加范围 | 结果 |
|---|---|---|
| `docs/11_安全与本地权限设计.md` | 是 | ✅ |
| `docs/23_运行手册与故障处理.md` | 是 | ✅ |
| `docs/SHA256SUMS.txt` | **否** | ❌ F-01 |
| `src-tauri/crates/maestro-daemon/src/supervisor.rs` | 是 | ✅ |
| `src-tauri/desktop/src/daemon.rs` | 是 | ✅ |
| `src-tauri/desktop/src/lib.rs` | 是 | ✅ |
| `src-tauri/desktop/tests/supervisor_live.rs` | 是 | ✅ |
| `src/src/features/diagnostics/DiagnosticsPage.tsx` | 是 | ✅ |
| `src/src/ipc.test.ts` | 是 | ✅ |
| `src/src/shared/api/ipc.ts` | 是 | ✅ |
| `tests/evidence/TASK-I1.1-010/IMPLEMENTATION-NOTES.md` | 是（`tests/evidence/TASK-I1.1-010/`） | ✅ |

`docs/SHA256SUMS.txt:12,24` 的修改不在 PCR-001 §2 的精确追加清单，也不在任务卡/tasks.yaml 的 `write_scopes` 中。虽然更新该清单是 `scripts/ci_plan_sync.py` / CI 文档哈希守卫的实际需要，但按本次审查基准，diff 不是 PCR-001 批准写范围的子集。

### 1.2 无 contract / CI / tasks 状态变更 — **PASS**
diff 不包含 `contracts/`、`Cargo.toml`、`Cargo.lock`、`.github/`、`scripts/`、`docs/tasks/tasks.yaml`、任务卡或冻结计划。AC-01/AC-02、六类 `verification_matrix`、真实客户端/G-CLIENT 硬门与 `required=true` 均未被改写。

### 1.3 冻结客户端场景 — **PASS（含 INFO-04）**
`TASK-EXECUTION-PLAN.yaml:238` 起仅保留 `CLIENT-TASK-I1.1-010-01`（AC-01）与 `CLIENT-TASK-I1.1-010-02`（AC-02）。`IMPLEMENTATION-NOTES.md` 明确声明“未新增第三场景”；diff 中无 `CLIENT-TASK-I1.1-010-03`。计划 `WP-003:138` / `WP-004:159` 仍残留“three/third scenario”旧措辞，但该计划为冻结基线且未被本 PR 改动，也未登记/实现第三场景，记为 INFO，不阻断。

### 1.4 D-9 哈希 — **PASS**
任务卡 git blob 实算 SHA-256 = `4603e507a50766d92353a86810b3ba91e7d82ca52f445277d1309dbdefea1b45`，与 `TASK-EXECUTION-PLAN.yaml:3`、`docs/tasks/tasks.yaml:2218`（claim.task_spec_sha256）及 `IMPLEMENTATION-NOTES.md` 一致。PCR-001 中的 `172274d5...` 是 claim 前 scope 分支卡片哈希；按 PCR-001 §4，claim PR 将状态镜像为 `claimed` 后重算为 `4603e507...`，当前三处同步正确。

## 2. 实现审查

### 2.1 SupervisorApi / contract 1.6.0 additive-only — **PASS**
`SupervisorApi` trait 三个签名（`supervisor.rs:803-814`）与 base 完全一致。`contracts/commands.yaml:1`、`contracts/events.yaml:1`、`contracts/ipc.schema.json` 未改，contract_version 仍为 1.6.0。新增字段 `SystemStatus.causation_id` / `log_schema`（`lib.rs:151-156`）与 TS `SystemStatusView` 可选字段（`ipc.ts:68-73`）为追加，不替换原 `correlation_id`。

### 2.2 既有 cid 生成/校验保留 — **PASS**
`ipc.ts:408` 的 `newCorrelationId()` 与 `supervisor.rs:875-881` 的 `validate_cid()` 逻辑未改；`lib.rs:43-65` 原 emit/log builder 结构仅追加字段与脱敏封装。新增 `isCorrelationId()` 复用同一 8..=128 `#Id` 边界（`ipc.ts:242`）。

### 2.3 correlation/causation 传播 — **PASS（附 F-02）**
`supervisor.rs:893-960` 新增 `log_schema`、`causation_stage`、FNV-1a、`causation_id()`、`causation_id_or_placeholder()`、`diagnostic_fields()`、`correlation_fields()`，均为 additive helper；stage 白名单为 `command|event|attempt|host`。`daemon.rs:86-104` 的命令行、Host 生命周期行与 `attempt_log_line()` 均带同一 UI cid 与 stage 对应 causation；`lib.rs:44-59` Desktop 行、`SystemStatus` 回包及 `DiagnosticsPage.tsx:452-457` 只读回显保持同 cid。`supervisor_live.rs:156-183` 用真实 `--daemon` stdout 与真实 publication token 做负向扫描。未发现重复 `correlation_id=` 字段或常量 cid。

### 2.4 脱敏：无 token/secret/私有推理 — **PASS（附 F-03）**
Rust `sanitize_log_line()`（`supervisor.rs:978-1017`）与 TS `redactDiagnosticText()`（`ipc.ts:263-272`）在写入/渲染前将凭证键值和换行压平为 `[REDACTED]`，保留 `reason=token_rejected` 等稳定 token；`DiagnosticsPage.tsx` 对 reason、DB error/message、Last IPC response、DB raw 均套用脱敏。测试使用明文 token 做负向扫描并断言零命中。未在日志/证据中引入真实凭证或私有推理内容。

### 2.5 TC-038/105/106/109 映射与覆盖 — **PASS（静态核验）**
`supervisor.rs:3149-3249`、`daemon.rs:1459-1505`、`lib.rs:692-752`、`ipc.test.ts:513-598` 覆盖成功、失败/非法 cid 与 stage、8/128 边界、拒绝后恢复、AC-02 零命中；`ipc.test.ts:598` 显式断言 TC-105/106/109 既有 parser/cid/idempotency 回归。`supervisor_live.rs` 保留 TC-025/TC-106 live daemon 测试并追加新断言。覆盖由源码与断言静态核验；本 CR 未独立复跑 `cargo test` / `pnpm test`（实现笔记自报 0），不替代 G-AUTO。

### 2.6 无 gate/AC 弱化 — **PASS**
未出现 `not_applicable` 替换、AC 删除、客户端证据削减或 mock/API-only/CLI-only 替代。修复闭环与新 SHA 重跑要求在文档/实现笔记中保持。

## 3. 命令与退出码（本 reviewer 实际执行）

| 命令 | cwd | exit code | 备注 |
|---|---|---:|---|
| `cargo fmt --all --check` | `src-tauri` | 0 | 无格式差异 |
| `git diff --check`（base..head） | worktree root | 0 | 无 whitespace 错误 |
| TEP jsonschema：`Draft202012Validator.check_schema()` + `iter_errors()` | worktree root | 0 | `SCHEMA_ERRORS=0`，`.maestro/schemas/task-execution-plan.schema.json` |

## 4. Findings

| ID | 严重度 | 位置 | 描述 | 要求 |
|---|---|---|---|---|
| F-01 | **MEDIUM** | `docs/SHA256SUMS.txt:12,24`；`PCR-001-observability-scope.md:17` | 修改 `docs/SHA256SUMS.txt` 不在 PCR-001 精确批准的写范围内；任务卡/tasks.yaml `write_scopes` 亦未列该路径。diff 不是批准范围的子集。 | 补充 D2 PCR 显式批准该清单文件，或从功能 diff 中移除并说明 CI 文档哈希守卫如何处理；不得在审查中默认扩大范围。 |
| F-02 | **MEDIUM** | `src/src/shared/api/ipc.ts:247-252`；`docs/11_安全与本地权限设计.md:54`；`src/src/features/diagnostics/DiagnosticsPage.tsx:452` | `isCausationId()` 仅校验前缀 `cause-<stage>-` 与长度，未约束后缀为冻结的 `<hash|unavailable>`；`cause-command-任意文本` 会通过并直接渲染到 Diagnostics 的 Causation ID 字段，与“稳定 token、无私有推理内容”契约不符。 | 收紧正则为 `^cause-(command|event|attempt|host)-([0-9a-f]{16}|unavailable)$`，并在渲染该字段时保持脱敏或 fail-closed；补对应负向测试。 |
| F-03 | **LOW** | `src-tauri/crates/maestro-daemon/src/supervisor.rs:983-991`；`docs/11_安全与本地权限设计.md:55` | Rust 脱敏仅替换第一处 `bearer `；同一行出现多个 bearer 值时后续值仍可能残留，与“`bearer <value>` 统一替换”契约有差距。TS 侧已使用全局 `/gi`。 | 改为循环/全局替换所有 `bearer <value>` 并加多 bearer 行的负向测试。 |
| INFO-04 | INFO | `docs/iterations/i1.1/TASK-I1.1-010/TASK-EXECUTION-PLAN.yaml:138,159` | 冻结计划 WP-003/WP-004 残留“three/third scenario”措辞；PCR-001 已拒绝第三场景，实际 manifest 与 diff 均只有两条场景。 | 仅记录，不在本 PR 修改冻结计划；后续治理清理时与 PCR 对齐。 |

## 5. 决策

**CHANGES_REQUESTED。** F-01 是写范围治理缺口，F-02 是新增可选诊断字段的契约校验缺口；二者均为 MEDIUM。F-03 为 LOW 加固项。修复后须按 DOC-044 在新 PR Head SHA 上重跑完整六闸（含 G-CR/G-AUTO/G-INT/G-CLIENT/G-E2E/G-SEC），旧证据作废。本审查不修改源码、不提交、不合并。
