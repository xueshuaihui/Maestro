# REVIEW-CR3 — G-CR 最终轮 / TASK-I1.1-015

| 字段 | 值 |
|---|---|
| `review_id` | `CR3-I1.1-015-20261208T135337Z` |
| `reviewed_head_sha` | `192b9c9dfac1b6f35261e2fe3ebe1da8dec322c4` |
| `branch` | `feature/TASK-I1.1-015/impl-3ef11ee` |
| `role` | `code_reviewer`（独立最终复审） |
| `gate` | `G-CR`（round 3 / F-5 修复后） |
| `reviewed_at_utc` | `2026-12-08T13:53:37Z` |
| `base_sha` | `3ef11ee`（全量 diff 基准）；`8177862`（F-5 修复前基准） |
| `decision` | **PASS** |

**方法学**：在 `C:/Users/xuesh/.maestro/worktrees/maestro-i1.1-014` 做只读静态复审；未运行 `pnpm build`、`pnpm test`、`pnpm run typecheck`、`cargo test`，未安装/启动/结束客户端或 Daemon，未改动 `docs/iterations/i1.1/TASK-I1.1-015/evidence/reviews/` 以外文件，未提交。QA/G-CLIENT/G-AUTO 的运行时结论仍不属于本报告结论范围。

## 1. exact commands run

```bash
cd "C:/Users/xuesh/.maestro/worktrees/maestro-i1.1-014" && git status --short && git rev-parse HEAD && git branch --show-current
find docs/iterations/i1.1/TASK-I1.1-015/evidence -type f | sort
git -C "C:/Users/xuesh/.maestro/worktrees/maestro-i1.1-014" diff --stat 3ef11ee..HEAD
git -C "C:/Users/xuesh/.maestro/worktrees/maestro-i1.1-014" -c core.quotepath=false diff --name-status 3ef11ee..HEAD
git -C "C:/Users/xuesh/.maestro/worktrees/maestro-i1.1-014" diff --numstat 8177862..HEAD
git -C "C:/Users/xuesh/.maestro/worktrees/maestro-i1.1-014" -c core.quotepath=false diff --name-status 8177862..HEAD
git -C "C:/Users/xuesh/.maestro/worktrees/maestro-i1.1-014" show --format=fuller --find-renames --stat HEAD
git -C "C:/Users/xuesh/.maestro/worktrees/maestro-i1.1-014" diff 8177862..HEAD -- src-tauri/desktop/src/daemon.rs
git -C "C:/Users/xuesh/.maestro/worktrees/maestro-i1.1-014" diff --name-only 3ef11ee..HEAD -- contracts/ .github/workflows/ docs/tasks/tasks.yaml
git -C "C:/Users/xuesh/.maestro/worktrees/maestro-i1.1-014" diff 3ef11ee..HEAD | grep -nE "^\+.*(eslint-disable|@ts-ignore|@ts-expect-error|@ts-nocheck|test\.skip|it\.skip|describe\.skip|\.only\(|continue-on-error)" || true
grep -n -A12 -B4 "3.1" docs/iterations/i1.1/TASK-I1.1-015/PCR-002-daemon-channel-and-dependency-boundary.md | head -n 80
grep -rn -E 'auth|response' docs/iterations/i1.1/TASK-I1.1-015/PCR-002-daemon-channel-and-dependency-boundary.md | head -n 60
grep -rnE 'log\([^)]*token|format!\([^)]*token|writeln!\([^)]*token|emit_log\([^)]*token|console\.[a-z]+\([^)]*token' src-tauri/desktop/src/ src/src/ || true
grep -rn -i 'token' src-tauri/desktop/src/daemon.rs src-tauri/desktop/src/client.rs src-tauri/desktop/src/lib.rs src-tauri/desktop/src/runtime.rs | head -n 80
grep -rn -E 'TcpListener|TcpStream|write_all' src-tauri/desktop/src/*.rs
sha256sum "docs/17_ADR架构决策与待决事项.md" "docs/24_前端技术架构与实现规范.md"
grep -E "17_ADR|24_前端" docs/SHA256SUMS.txt
git -C "C:/Users/xuesh/.maestro/worktrees/maestro-i1.1-014" diff 3ef11ee..HEAD -- src-tauri/desktop/src/ src/src/ipc.test.ts src/src/state-machine.test.ts | grep -nE '^-[^-].*(fn tc[0-9]+|test\(|it\(|describe\()' || true
git -C "C:/Users/xuesh/.maestro/worktrees/maestro-i1.1-014" diff --numstat 3ef11ee..HEAD -- src/src/ipc.test.ts src/src/state-machine.test.ts src-tauri/desktop/src/lib.rs src-tauri/desktop/src/client.rs src-tauri/desktop/src/daemon.rs
grep -n -A6 -B6 'command=system.shutdown outcome=ok' src-tauri/desktop/src/daemon.rs src-tauri/desktop/src/lib.rs
grep -n -A22 'tc106_shutdown_result_carries_the_id_used_in_both_logs' src-tauri/desktop/src/lib.rs
grep -n -A18 'TC-109 shutdown' src/src/ipc.test.ts
date -u +%Y%m%dT%H%M%SZ
```

另以只读文件读取检查：FIX-LOG、CR1/CR2 review、SEC-STATIC 报告、`client.rs`、`daemon.rs`、`lib.rs`、`ipc.ts`、`ipc.test.ts`、`DiagnosticsPage.tsx`、`App.tsx`、`PCR-002`、`TASK-EXECUTION-PLAN.yaml` 相关段落。

## 2. findings_closure

### F-1（blocker，round 1）— **仍关闭**

`src-tauri/desktop/src/lib.rs:208-235` 的一次 `correlation_id()` 同时进入 `supervisor.shutdown()`、Desktop `shutdown_log_line()` 和序列化 `OperationResult.correlation_id`；同一 id 作为 JSON-RPC `id`（`client.rs:297-304`）被 Daemon 取为审计 id（`daemon.rs:431-435`）并写入 `command=system.shutdown outcome=ok`（`daemon.rs:607-610`）。前端 `src/src/shared/api/ipc.ts:69-75,173-187` 保留并校验该字段，`src/src/features/diagnostics/DiagnosticsPage.tsx:126-129` 显示 `Shutdown Correlation ID`；守护测试在 `src-tauri/desktop/src/lib.rs:444-462` 与 `src/src/ipc.test.ts:206-219`。`8177862..HEAD` 未触碰这些文件。

### F-2（minor，round 1）— **仍关闭**

`src-tauri/desktop/src/client.rs:282-319,337-339`：单一绝对 `deadline = Instant::now() + 800ms`，connect/write/read 均用 `remaining()` 重设超时并在 write 前后与 read 后检查耗尽。最终 diff 未改 `client.rs`。

### F-3（minor，round 1）— **仍关闭**

`src-tauri/desktop/src/daemon.rs:314-341`：超长帧先写回并 flush `IPC_FRAME_TOO_LARGE`，随后 `return` 断连；该段在 F-5 提交中仅在其后新增外壳构造，未改变断连语义。

### F-4（nit，round 1）— **仍关闭**

`src-tauri/desktop/src/client.rs:340-407`：入站校验 shell/response 为对象、response 字段白名单、`jsonrpc=="2.0"`、`id` 与请求一致、`contract_version` 字符串、result/error 恰有其一、error 对象及字段白名单；裸信封因缺少 `response` 在 `client.rs:345-348` 被拒。`client.rs` 在 `8177862..HEAD` 零改动，CR2 的关闭结论仍适用；`daemon.rs:369-382` 生成的成功/错误信封满足这些约束。

### F-5（blocker，round 2）— **closed**

- 发送端：`src-tauri/desktop/src/daemon.rs:299-336` 的 `serve()` 对每个请求（含超长帧错误路径与 shutdown 路径）统一写 `json!({ "auth": node.token, "response": response }).to_string() + "\n"`；`response` 仍是 `success_envelope`/`error_envelope` 产出的原契约信封（`daemon.rs:355-383`），未把 token 塞入信封。
- 回归测试：`src-tauri/desktop/src/daemon.rs:697-736` 的 `tc105_response_envelope_travels_inside_the_transport_shell` 用真实 `TcpListener::bind(("127.0.0.1", 0))` + `TcpStream::connect()` 往返，断言 `auth`、`response.jsonrpc == "2.0"`、`response.id == "cid-shell-0001"`、`response.result.daemon_state == "RUNNING"`，并断言顶层无 `result`（`daemon.rs:725-733`）。
- 唯一性：`grep -rn -E 'TcpListener|TcpStream|write_all' src-tauri/desktop/src/*.rs` 显示 socket 回包写入仅 `daemon.rs:333`；`client.rs:313` 写的是请求外壳，`runtime.rs:100` 写的是 `daemon.json` 文件，均无裸回包路径。
- 兼容客户端：`client.rs:297-305` 的请求外壳和 `client.rs:340-348` 的响应解析与上述外壳逐字段吻合；`client.rs:404-407` 只返回 `response.result`，外壳 `auth` 不会进入 `Health`、`OperationResult` 或前端。

## 3. scope、弱化与 token 审计

- `3ef11ee..HEAD` 仍为 20 个文件，全部在 PCR 批准 scope（`docs/`、`src-tauri/desktop/`、`src/src/app/`、`src/src/features/diagnostics/` 及精确文件 `src/src/shared/api/ipc.ts`、`src/src/ipc.test.ts`、`src/src/state-machine.test.ts`）；`contracts/`、`.github/workflows/`、`docs/tasks/tasks.yaml` 零 diff。
- `8177862..HEAD` 仅 `src-tauri/desktop/src/daemon.rs`（+46/-1）：+3 行外壳注释、1 行写回构造替换、1 个新增测试；无契约/工作流/测试删除。全量 diff 中测试声明删除扫描 0 命中；新增行绕过标记扫描 0 命中；两份改动文档 sha256 与 `docs/SHA256SUMS.txt` 逐字一致。
- token：`daemon.rs:133-141` 生成 `node.token`，`daemon.rs:192-213` 原样写入 `daemon.json` 的 `token`；`daemon.rs:331` 的响应 `auth` 正是同一 `node.token`（客户端请求侧 `client.rs:298` 用的是 `runtime.token`）。`grep` 未在日志/格式串中发现 token；拒绝路径不回显正确 token（`daemon.rs:437-451`），错误信封仅白名单字段（`daemon.rs:355-374`）。`daemon.rs:757` 的反向断言仍存在。该字段是 PCR-002 §3.1 已定义的私有传输外壳，不构成新增契约字段或新增日志暴露。

## 4. new findings

无。

## 5. decision_reason

F-1..F-4 在 CR2 已关闭且最终 diff 未触碰其证据链；F-5 的写回外壳、真实 loopback 回归测试、唯一写入点与严格客户端解析均核对一致。范围未越界，契约/工作流未改，测试未弱化，未见 token 日志泄露或契约信封污染。G-CR 无阻断项。

**decision: PASS**

**未验证事项（明确不属于本 Gate 结论）**：五条 test_commands 的实际退出码、真实客户端 GUI 三方对账与健康状态、安装/退出/卸载、许可与 a11y，分别由 G-AUTO/G-CLIENT/G-E2E/G-SEC 负责。本文件为 `evidence/reviews/` 下新增未跟踪文件，提交前需由对应角色显式 `git add`。
