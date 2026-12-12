# TASK-I1.1-010 Implementer 实施与自测记录

| 项 | 值 |
|---|---|
| Task ID | TASK-I1.1-010（统一日志、Correlation ID 与诊断元信息） |
| Claim ID | claim-i1.1-010-6d72869d-6990-4734-b590-8553fbd63d94 |
| Claim epoch | 1 |
| 任务规格哈希 | `4603e507a50766d92353a86810b3ba91e7d82ca52f445277d1309dbdefea1b45` |
| 实施基线（本分支起始 HEAD） | `ff0a534f3f61b71cb169a8958040cb01b829ab18` |
| Claim 记录的 base_sha | `25f13954175224be190215b3b04ca717c9bb3bcb` |
| 分支 | `feature/TASK-I1.1-010/claim-i1.1-010-6d72869d-6990-4734-b590-8553fbd63d94` |
| 冻结客户端场景 | 仅 `CLIENT-TASK-I1.1-010-01`（AC-01）与 `CLIENT-TASK-I1.1-010-02`（AC-02），未新增第三场景 |
| 契约 | contract_version 保持 1.6.0；未修改 contracts/、Cargo.toml/Cargo.lock、CI/guards 或 tasks.yaml |

## 1. 实现摘要（additive）

- `src-tauri/crates/maestro-daemon/src/supervisor.rs`
  - 新增 `log_schema::VERSION = maestro.log/1.6.0`、`causation_stage::{command,event,attempt,host}`。
  - `causation_id()` 复用原 `validate_cid()`，从真实 cid 派生稳定 `cause-<stage>-<hash>`；不替换 `newCorrelationId()` 或 003 的 cid 校验。
  - `diagnostic_fields()`/`correlation_fields()` 固定字段顺序；`sanitize_log_line()` 在写入前脱敏 token/secret/password/api_key/credential/private_reasoning/authorization/bearer 值并压平换行。
  - `SupervisorApi` 三个签名及 003/005/016/017 行为未改。
- `src-tauri/desktop/src/lib.rs`
  - `SystemStatus` 增加 `causation_id`、`log_schema`；真实 IPC 响应同时保留原 `correlation_id`，UI 原始 JSON 可对账。
  - Desktop log builder 追加诊断字段，且每行只有一个 `correlation_id=`；`emit_log()` 写入前统一脱敏。
- `src-tauri/desktop/src/daemon.rs`
  - Daemon 命令、Host 生命周期与新增 `_attempt` 行使用同一 cid/causation 对账；只记录稳定 code/reason/cid，不记录请求参数或 token。
- `src-tauri/desktop/tests/supervisor_live.rs`
  - 真实 `--daemon` stdout 与 UI 响应 cid/causation 对账；用真实 publication token 做负向 secret scan。
- `src/src/shared/api/ipc.ts`
  - `SystemStatusView` 增加可选 `causation_id`/`log_schema`；复用 `#Id` 边界校验，新增 `isCausationId()`、`redactDiagnosticText()`。
- `src/src/features/diagnostics/DiagnosticsPage.tsx`
  - Daemon Health 新增 Causation ID、Log Schema、Cross-process Trace 只读回显；所有自由文本与 Last IPC response 渲染前脱敏。Build & Runtime 身份、Data Source/TAURI_IPC_REAL、Mock Mode/DISABLED 保持不变。

## 2. 测试覆盖映射

| 测试 ID | 路径 | 覆盖 |
|---|---|---|
| TC-038 success | `supervisor.rs`、`lib.rs`、`daemon.rs`、`supervisor_live.rs`、`ipc.test.ts` | 同一次 UI 操作的 cid/causation 在 Desktop、Daemon、Attempt/Host 与 Diagnostics 对账 |
| TC-038 failure | 同上 | 非法 cid、未知 stage、非法 schema/causation 元数据、失败注入路径 |
| TC-038 boundary | 同上 | `#Id` 8/128 边界、stage allowlist、每行单个 cid 字段 |
| TC-038 recovery | 同上 | 拒绝后新 cid 恢复、重复 shutdown 新 cid、illegal payload 不污染下一次解析 |
| TC-038 AC-02 | 同上 | token/secret/password/api_key/private_reasoning/bearer 精确负向扫描，命中 0 |
| TC-105/106/109 | `ipc.test.ts`、`daemon.rs`、`lib.rs`、`supervisor_live.rs` | 131/015/016/017 既有契约、shutdown 幂等、OperationResult/DB 结果 cid 与 idempotency 回归 |

## 3. 命令与精确退出码

所有命令均在 `/Users/xuesh/www/Maestro-worktrees/TASK-I1.1-010` 执行；标注 `cwd src-tauri` 的命令在该子目录执行。最终代码状态下：

| 命令 | Exit code |
|---|---:|
| `cargo test --workspace`（cwd `src-tauri`） | 0 |
| `cargo clippy --workspace -- -D warnings`（cwd `src-tauri`） | 0 |
| `pnpm --dir src build`（`desktop` tauri context 前置条件） | 0 |
| `cargo test --manifest-path src-tauri/desktop/Cargo.toml` | 0 |
| `pnpm --dir src test` | 0 |
| `pnpm --dir src run typecheck` | 0 |
| `python3 tests/test_document_contracts.py` | 0 |
| `python3 tests/test_schema_invariants.py` | 0 |
| `python3 tests/test_client_validation_contracts.py` | 0 |
| `python3 tests/test_task_readiness.py` | 0 |
| `python3 scripts/ci_plan_sync.py` | 0 |
| `git diff --check` | 0 |

备注：`cargo test --manifest-path src-tauri/desktop/Cargo.toml` 在中间快照曾两次返回 101，原因是并行验证过程中源码/构建产物短暂不同步（`attempt_log_line` 的 cid 前缀与测试断言、以及 015 既有 `client::tests::tc106_*` 临时目录竞态）；同步源码后独立重跑退出码为 0，随后 `cargo test --workspace` 与 `cargo clippy --workspace -- -D warnings` 再次均为 0。未修改这些既有测试以掩盖问题。

## 4. 范围差异

`git -c core.quotePath=false diff --name-only`（功能提交范围）：

```
docs/11_安全与本地权限设计.md
docs/23_运行手册与故障处理.md
src-tauri/crates/maestro-daemon/src/supervisor.rs
src-tauri/desktop/src/daemon.rs
src-tauri/desktop/src/lib.rs
src-tauri/desktop/tests/supervisor_live.rs
src/src/features/diagnostics/DiagnosticsPage.tsx
src/src/ipc.test.ts
src/src/shared/api/ipc.ts
tests/evidence/TASK-I1.1-010/IMPLEMENTATION-NOTES.md
```

以上路径全部在 PCR-I1.1-010-001 批准的 `write_scopes` 内。`git diff --check` 退出 0；`git diff` 不包含 `docs/tasks/tasks.yaml`、`contracts/`、`Cargo.toml`、`Cargo.lock`、`.github/`、CI/guards 或其他文档。tasks.yaml 状态与 claim 元数据未触碰。

## 5. 明确未完成/不代做

本文件只是 Implementer 自测记录，不是 CR/QA/Client/E2E/SEC 报告。未执行、未伪造独立客户端 GUI 验证、多 OS E2E 或安全专项报告；这些必须由对应独立角色在最终 PR Head SHA 上按 DOC-044 六门完成。Windows WebView2 实测在当前环境为 BLOCKED/NOT_TESTED，不得用 macOS 结果替代。
