# REVIEW-CR2 — G-CR / TASK-I1.1-015

| 字段 | 值 |
|---|---|
| `review_id` | `CR2-I1.1-015-20261208T134010Z` |
| `reviewed_head_sha` | `81778627c268310d1525112896c446e8e35c2aa9` |
| `branch` | `feature/TASK-I1.1-015/impl-3ef11ee` |
| `role` | `code_reviewer` |
| `gate` | `G-CR`（round 2 / FIX-LOOP 复核） |
| `reviewed_at_utc` | `2026-12-08T13:40:10Z` |
| `previous_round` | `CR-I1.1-015-20261208T133421Z` / head `2ffb2df0bd8476b122cd6011a3e37ffd55d1a78b` / decision `FAIL`（F-1 blocker；F-2/F-3 minor；F-4 nit） |
| `decision` | **PASS** |

**方法学**：在 `C:/Users/xuesh/.maestro/worktrees/maestro-i1.1-014` 做只读静态复核；未运行 `pnpm build`、`pnpm test`、`pnpm run typecheck`、`cargo test`；未安装或启动客户端；未改动 `docs/iterations/i1.1/TASK-I1.1-015/evidence/reviews/` 以外文件，未提交。QA/G-CLIENT/G-AUTO 的运行时结论仍不属于本报告结论范围。

## 1. exact commands run

```bash
git -C "C:/Users/xuesh/.maestro/worktrees/maestro-i1.1-014" status --short --branch && git -C "C:/Users/xuesh/.maestro/worktrees/maestro-i1.1-014" rev-parse HEAD && git -C "C:/Users/xuesh/.maestro/worktrees/maestro-i1.1-014" show --stat --oneline --decorate 81778627c268310d1525112896c446e8e35c2aa9
git -C "C:/Users/xuesh/.maestro/worktrees/maestro-i1.1-014" show --format=fuller --find-renames 81778627c268310d1525112896c446e8e35c2aa9
git -C "C:/Users/xuesh/.maestro/worktrees/maestro-i1.1-014" diff --stat 81778627c268310d1525112896c446e8e35c2aa9^..81778627c268310d1525112896c446e8e35c2aa9 && git -C "C:/Users/xuesh/.maestro/worktrees/maestro-i1.1-014" diff --name-only 2ffb2df..8177862
git -C "C:/Users/xuesh/.maestro/worktrees/maestro-i1.1-014" diff 3ef11ee..8177862 --name-status && git -C "C:/Users/xuesh/.maestro/worktrees/maestro-i1.1-014" diff 3ef11ee..8177862 --numstat && git -C "C:/Users/xuesh/.maestro/worktrees/maestro-i1.1-014" diff 2ffb2df..8177862 | grep -nE "^\+.*(eslint-disable|@ts-ignore|@ts-expect-error|@ts-nocheck|test\.skip|it\.skip|describe\.skip|\.only\(|continue-on-error)" || true
date -u +%Y%m%dT%H%M%SZ && ls -ld "C:/Users/xuesh/.maestro/worktrees/maestro-i1.1-014/docs/iterations/i1.1/TASK-I1.1-015/evidence/reviews"
git -C "C:/Users/xuesh/.maestro/worktrees/maestro-i1.1-014" diff 2ffb2df..8177862 --numstat && git -C "C:/Users/xuesh/.maestro/worktrees/maestro-i1.1-014" diff 2ffb2df..8177862 -- src-tauri/desktop/src/client.rs src-tauri/desktop/src/daemon.rs src-tauri/desktop/src/lib.rs src/src/features/diagnostics/DiagnosticsPage.tsx src/src/ipc.test.ts src/src/shared/api/ipc.ts
grep -nE "F-4|strict|严格|envelope|response|800|correlation_id|Shutdown Correlation" "C:/Users/xuesh/.maestro/worktrees/maestro-i1.1-014/docs/iterations/i1.1/TASK-I1.1-015/PCR-002-daemon-channel-and-dependency-boundary.md" "C:/Users/xuesh/.maestro/worktrees/maestro-i1.1-014/docs/iterations/i1.1/TASK-I1.1-015/TASK-EXECUTION-PLAN.yaml" | head -n 120
git -C "C:/Users/xuesh/.maestro/worktrees/maestro-i1.1-014" -c core.quotepath=false diff --name-status 3ef11ee..2ffb2df && echo "---new diff scope---" && git -C "C:/Users/xuesh/.maestro/worktrees/maestro-i1.1-014" diff --name-only 2ffb2df..8177862 && echo "---contracts workflows docs---" && git -C "C:/Users/xuesh/.maestro/worktrees/maestro-i1.1-014" diff --name-only 3ef11ee..8177862 -- contracts/ .github/workflows/ docs/tasks/tasks.yaml
```

另以只读文件读取检查：round-1 review、`client.rs`、`daemon.rs`、`lib.rs`、`ipc.ts`、`ipc.test.ts`、`DiagnosticsPage.tsx`、`App.tsx`、`contracts/ipc.schema.json`、`PCR-002`、`TASK-EXECUTION-PLAN.yaml`。

## 2. findings_closure

### F-1（blocker）— **closed**

- `src-tauri/desktop/src/lib.rs:213-235`：一次生成的 `correlation_id` 同时用于 `supervisor.shutdown(&correlation_id, …)`、`shutdown_log_line(outcome, &correlation_id, &state)` 和序列化后的 `OperationResult.correlation_id`；`ALREADY_STOPPED` 路径同样携带该值。
- 同一 id 被转发为 JSON-RPC `id`：`src-tauri/desktop/src/client.rs:297-304` 写 `"id": correlation_id`；`src-tauri/desktop/src/daemon.rs:428-432` 从 request id 取审计 id，`daemon.rs:604-607` 以该 id 记录 shutdown 成功日志。
- `src/src/shared/api/ipc.ts:70-75,173-187`：`OperationResultView` 保留 `correlation_id`，`asOperationResult` 校验其类型并按 `#/$defs/Id`（8–128 字符）约束；`src/src/ipc.test.ts:206-219` 对保留、类型错误、过短 id 做了守护断言。
- `src/src/features/diagnostics/DiagnosticsPage.tsx:126-129` 新增可见 `Shutdown Correlation ID` 字段，绑定 `shutdownResult?.correlation_id`；`src/src/app/App.tsx:183-188` 将真实 `client.shutdown()` 结果原样写入 `shutdownResult`，随后的 `silentStatus()` 只刷新 `lastStatus`，不会覆盖 shutdown cid。
- Rust 守护测试：`src-tauri/desktop/src/lib.rs:443-462` 验证 serialized result 与 stdout `shutdown_log_line` 中的 cid 相同，并覆盖无 daemon 的幂等分支。三方对账链（UI / Desktop 日志 / Daemon 日志）现已可建立。

### F-2（minor）— **closed**

`src-tauri/desktop/src/client.rs:282-319,337`：以 `Instant::now() + 800ms` 建立单一绝对 `deadline`，connect 后 write/read 均改用 `remaining()`，write 前后、read 后继续检查剩余时间；不再可能把三个独立 800ms 超时累加到约 2.4s。

### F-3（minor）— **closed**

`src-tauri/desktop/src/daemon.rs:314-338`：`too_large` 为真时，先写出并 flush `IPC_FRAME_TOO_LARGE`，随后立即 `return`，不再继续 `loop` 接受同一连接的下一帧；正常帧路径不受影响。

### F-4（nit）— **closed**

`src-tauri/desktop/src/client.rs:340-407`：入站响应现校验 transport shell/response 均为 object、响应字段集合只允许 `jsonrpc/id/result/error/contract_version`、`jsonrpc == "2.0"`、`id ==` 本请求 correlation id、`contract_version` 为字符串、`result/error` 恰有其一、`error` 为 object 且无未声明字段。round-1 列出的四个缺口均已补齐。`daemon.rs:352-379` 产出的成功/错误信封与 `daemon.rs:428,540,608-614` 的正常 status/shutdown 回包均满足这些约束，因此没有引入正常路径回归。

## 3. scope、弱化与回归审计

- `3ef11ee..8177862` 仍为 20 个文件，全部落在既有 PCR 批准 scope（`docs/`、`src-tauri/desktop/`、`src/src/app/`、`src/src/features/diagnostics/` 及精确文件 `src/src/shared/api/ipc.ts`、`src/src/ipc.test.ts`、`src/src/state-machine.test.ts`）；`2ffb2df..8177862` 只改 6 个已批准实现/测试文件。
- `contracts/`、`.github/workflows/`、`docs/tasks/tasks.yaml` 在 `3ef11ee..8177862` 均无 diff；新增校验使用 `OperationResult.additionalProperties: true`，没有改契约。
- 新增行扫描未发现 `eslint-disable`、`@ts-ignore`、`@ts-expect-error`、`@ts-nocheck`、skip/only、`continue-on-error`；round-2 的测试 diff 为纯新增（`ipc.test.ts` +15 行，`lib.rs` 新增 Rust 守护测试），无测试/workflow/contract 弱化。
- 正常 `system.getStatus`/`system.shutdown` 的 id 回显、成功/错误信封结构、状态机和 1500ms 轮询逻辑未被改写；UI 新字段是附加展示，未替换原有 status “Correlation ID”。

## 4. new findings

无。

## 5. decision_reason

F-1 的 UI 对账断链已由 Rust / TS / UI 三层和两侧守护测试闭合；F-2/F-3/F-4 的建议均已落实，且没有改变正常回包格式或削弱既有测试。新 diff 不越 PCR 写范围，不改变冻结契约或 workflow。G-CR 阻断项已清除。

**decision: PASS**

**未验证事项（不属于本 Gate 结论）**：五条 test_commands 的退出码、真实客户端 GUI 与三方日志对账、安装/退出/卸载、许可与 a11y，分别由 G-AUTO/G-CLIENT/G-E2E/G-SEC 负责。本文件为 `evidence/reviews/` 下新增未跟踪文件，提交前需由对应角色显式 `git add`。
