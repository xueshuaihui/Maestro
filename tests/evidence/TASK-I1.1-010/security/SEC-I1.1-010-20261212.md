# SEC-I1.1-010 — 独立安全评审报告

| 项 | 值 |
|---|---|
| Task ID | TASK-I1.1-010（统一日志、Correlation ID 与诊断元信息） |
| PR | #88 |
| Review 角色 | Independent Security Reviewer (G-SEC) |
| PR Head SHA | `008ca114163b5dbe15d274f234ca5e067446c4be` |
| Base SHA | `ff0a534f3f61b71cb169a8958040cb01b829ab18` |
| 评审日期 | 2026-12-12 |
| 评审范围 | `git diff ff0a534f..008ca114`；TASK-I1.1-010 card；docs/11、docs/23、contracts 冻结状态 |
| **总体判定** | **PASS_WITH_NON_BLOCKING_RESIDUAL** |

## 1. 结论

AC-02（secret scan/redaction 无凭证泄漏）与新增日志/causation helper 在冻结 head 上**通过安全评审**，无 HIGH/MEDIUM 阻断项。存在三项 LOW/INFO 级非阻断残留（见 §4），不阻碍本任务验收，但建议在后续迭代收紧。

评审过程中未修改任何源码、未提交、未合并；本报告为唯一写入文件。

## 2. 逐项验证

| # | 验证项 | 分类 | 证据（path:line） | 判定 |
|---|---|---|---|---|
| V1 | 无 token/secret/private reasoning/raw environment 进入日志/UI/错误 | INFO | `supervisor.rs:978` `sanitize_log_line()` 统一脱敏并在 `supervisor.rs:983–1027` 覆盖 7 类 key + bearer；`daemon.rs:86` `log()` 与 `lib.rs:46` `emit_log()` 写入前调用；`supervisor_live.rs` 用真实 publication token 做零命中负向扫描；所有新增日志仅写稳定 code/reason/cid/有界计数 | PASS |
| V2 | 脱敏确定性且已测试 | INFO | `supervisor.rs:913` FNV-1a 64（无随机源）；`supervisor.rs:3232` tc038 secret-scan 测试；`daemon.rs:1483` tc038 secret-scan；`ipc.test.ts:552` TC-038 AC-02；多轮运行断言稳定 | PASS |
| V3 | cid/causation allowlist 阻止任意 stage 串 | INFO | `supervisor.rs:901–909` `causation_stage::{COMMAND,EVENT,ATTEMPT,HOST}` + `ALL` 白名单；`supervisor.rs:928–942` 复用 `validate_cid()` 并拒绝非白名单 stage；`ipc.ts:38,247–252` TS 侧同源白名单；`supervisor.rs:3198`、`ipc.test.ts:530` 明确拒绝 `private_reasoning` 作为 stage | PASS |
| V4 | 无新增 unsafe / 依赖 | INFO | `git diff --name-only` 无 `Cargo.toml`/`Cargo.lock`/`package.json`；diff 中无 `unsafe`/`Command::new`/`dangerouslySetInnerHTML`；`cargo clippy --workspace -- -D warnings` exit 0 | PASS |
| V5 | 无 log injection / 换行注入 | INFO | `supervisor.rs:980` 与 `ipc.ts:270` 将 `\r`/`\n` 压平为空格；测试断言 `!sanitized.contains('\n')`；字段顺序固定、每行单一 `correlation_id=`（`supervisor.rs:3157`、`lib.rs:706`） | PASS_WITH_NON_BLOCKING_RESIDUAL（见 R2） |
| V6 | 性能有界 | INFO | `supervisor.rs:913` FNV-1a 仅处理经 `validate_cid()` 限长 8..=128 字节的 cid + 固定 stage；`sanitize_log_line` 为 O(n) 有限次扫描，key/marker 循环有限且 `search_from` 单调递增，无二次爆炸；全程无堆外分配或文件 I/O | PASS |
| V7 | Diagnostics 文本/a11y 可读 | INFO | `DiagnosticsPage.tsx:57–72` `BuildField`/`text()` 使用 `<dt>/<dd>` 与显式 `—` 占位；`:96,234,271,274,465,530` 自由文本与原始 JSON 统一 `redactDiagnosticText()`；`:452–460` 新增 Causation ID/Log Schema/Cross-process Trace 为只读回显；既有 `role="status" aria-live="polite"` 与 text+icon+color 三态未弱化 | PASS |
| V8 | 无 CI/guard/contract/AC/scenario 弱化 | INFO | diff 仅含 11 文件，无 `contracts/`、`tasks.yaml`、`.github/`、guards；docs/11 §9、docs/23 为纯 additive 说明；`docs/SHA256SUMS.txt` 两条哈希与文件实际 `shasum -a 256` 一致；`test_document_contracts` / `test_schema_invariants` / `test_client_validation_contracts` / `test_task_readiness` / `ci_plan_sync` 均 exit 0 | PASS |
| V9 | 无破坏性/安全权限变更 | INFO | diff 无文件删除、无权限位/ACL 操作、无实例锁或 publication 语义改动；`SupervisorApi` 三签名未变（见 IMPLEMENTATION-NOTES.md:21） | PASS |

## 3. 测试证据（本次独立复跑）

| 命令 | 结果 |
|---|---|
| `cargo test -p maestro-daemon tc038`（cwd `src-tauri`） | 5 passed, 0 failed |
| `cargo test --manifest-path src-tauri/desktop/Cargo.toml tc038` | 6 passed, 0 failed |
| `cargo test --manifest-path src-tauri/desktop/Cargo.toml --test supervisor_live` | 4 passed, 0 failed（含真实 daemon token 零命中断言） |
| `pnpm --dir src test` | 50 passed, 0 failed（含 6 条 TC-038） |
| `pnpm --dir src run typecheck` | exit 0 |
| `git diff --check` | exit 0 |

## 4. 非阻断残留（LOW / INFO）

- **R1（LOW）— `isCausationId()` 仅校验前缀与长度，未限制 token 后缀。** `ipc.ts:247–252` 允许 `cause-<stage>-` 后接任意 ≤128 字节文本（如 `cause-command-token=SECRET01`）。`DiagnosticsPage.tsx:452,455–460` 的「Causation ID」「Cross-process Trace」字段使用 `text()` 直出，未套 `redactDiagnosticText()`。当前唯一生产者为受信任 daemon 且总生成本地 hash，实际不可达；但纵深防御上，若 IPC 响应被篡改，凭证样文本可绕过 UI 脱敏。建议后缀收紧为 `[0-9a-f]{16}|unavailable` 或对该字段亦做 redaction。stage 白名单本身**已正确生效**，不影响 V3 判定。
- **R2（LOW）— Rust 侧 bearer 脱敏仅处理首处。** `supervisor.rs:983` 使用 `if let Some(index)` 而非循环，仅剥离第一条 `bearer <value>`；TS 侧 `ipc.ts:270` 用 `/bearer\s+\S+/gi` 处理全部。当前新增日志 builder 不输出 bearer 文本，实际不可达；若未来错误串含两条 bearer 凭证，Rust 日志将残留第二条。建议改为 `while let` 循环。
- **R3（INFO）— 换行压平仅覆盖 CR/LF。** `supervisor.rs:980`/`ipc.ts:270` 未处理 Unicode 行分隔符（U+2028/U+2029）或 ANSI 转义。AC 明确要求的是 newline（已满足），终端转义注入风险极低，记录以备后续统一。

## 5. 判定说明

所有 HIGH/MEDIUM 关注点均通过；三项残留为纵深防御加固建议、当前代码路径不可达，故整体判定为 **PASS_WITH_NON_BLOCKING_RESIDUAL**。本次评审不构成对源码、提交或合并状态的任何修改。
