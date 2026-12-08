# REVIEW-CR4 — G-CR 最终轮 / TASK-I1.1-015

| 字段 | 值 |
|---|---|
| `review_id` | `CR4-I1.1-015-20261208T140202Z` |
| `reviewed_head_sha` | `ec829f2d3ac26fc02aa3afc0ce1409d5c595fea9` |
| `branch` | `feature/TASK-I1.1-015/impl-3ef11ee` |
| `role` | `code_reviewer`（独立最终复审） |
| `gate` | `G-CR`（round 4 / F-6 修复后，FINAL） |
| `reviewed_at_utc` | `2026-12-08T14:02:02Z` |
| `base_sha` | `3ef11ee`（全量 diff 基准）；`192b9c9`（F-6 修复前基准） |
| `decision` | **PASS** |

**方法学**：在 `C:/Users/xuesh/.maestro/worktrees/maestro-i1.1-014` 做只读静态复审（git/grep/sha256sum + 文件读取）。
未运行 `pnpm build`、`pnpm test`、`pnpm run typecheck`、`cargo test`；未安装/启动/结束客户端或 Daemon；
未改动 `docs/iterations/i1.1/TASK-I1.1-015/evidence/reviews/` 以外文件；未提交。
测试实际退出码、真实 GUI 场景与安装/退出/卸载分别属于 G-AUTO/G-CLIENT/G-E2E/G-SEC，不在本报告结论范围内。

## 1. exact commands run

```bash
cd /c/Users/xuesh/.maestro/worktrees/maestro-i1.1-014 && git rev-parse HEAD && git branch --show-current && git status --short
cd /c/Users/xuesh/.maestro/worktrees/maestro-i1.1-014 && ls -la docs/iterations/i1.1/TASK-I1.1-015/evidence/reviews/ 2>/dev/null; echo "---evidence dirs---"; ls docs/iterations/i1.1/TASK-I1.1-015/evidence/
cd /c/Users/xuesh/.maestro/worktrees/maestro-i1.1-014 && echo "=== diff stat 3ef11ee..HEAD ===" && git diff --stat 3ef11ee..HEAD && echo "=== name-status 3ef11ee..HEAD ===" && git -c core.quotepath=false diff --name-status 3ef11ee..HEAD && echo "=== name-status 192b9c9..HEAD ===" && git -c core.quotepath=false diff --name-status 192b9c9..HEAD && echo "=== numstat 192b9c9..HEAD ===" && git diff --numstat 192b9c9..HEAD && echo "=== show HEAD stat ===" && git show --format=fuller --find-renames --stat HEAD
cd /c/Users/xuesh/.maestro/worktrees/maestro-i1.1-014 && echo "=== F-1 guard tests ===" && grep -n -A22 'tc106_shutdown_result_carries_the_id_used_in_both_logs' src-tauri/desktop/src/lib.rs && echo "=== ipc.test.ts TC-109 ===" && grep -n -A16 'TC-109 shutdown' src/src/ipc.test.ts && echo "=== auth writes ===" && grep -rn '"auth"' src-tauri/desktop/src/ src/src/ && echo "=== token in logs/formats ===" && grep -rnE 'log\([^)]*token|format!\([^)]*token|writeln!\([^)]*token|emit_log\([^)]*token|console\.[a-z]+\([^)]*token' src-tauri/desktop/src/ src/src/ || true
cd /c/Users/xuesh/.maestro/worktrees/maestro-i1.1-014 && echo "=== git show HEAD (full diff) ===" && git show --format=medium HEAD -- src-tauri/desktop/src/daemon.rs && echo "=== shell/parser tests anywhere ===" && grep -rniE 'shell|bare|protocol' src-tauri/desktop/src/*.rs src/src/*.test.ts | grep -iE 'test|fn tc|assert' | head -n 60
cd /c/Users/xuesh/.maestro/worktrees/maestro-i1.1-014 && echo "=== ipc.ts OperationResult ===" && grep -n -A14 -B4 'OperationResultView\|asOperationResult' src/src/shared/api/ipc.ts | head -n 80 && echo "=== DiagnosticsPage shutdown cid ===" && grep -n -A8 -B5 'Shutdown Correlation ID' src/src/features/diagnostics/DiagnosticsPage.tsx && echo "=== doc sha256 ===" && sha256sum "docs/17_ADR架构决策与待决事项.md" "docs/24_前端技术架构与实现规范.md" && grep -E "17_ADR|24_前端" docs/SHA256SUMS.txt
cd /c/Users/xuesh/.maestro/worktrees/maestro-i1.1-014 && echo "=== removed test declarations in full diff ===" && git diff 3ef11ee..HEAD | grep -nE '^-[^-].*(fn tc[0-9]+|test\(|it\(|describe\()' || true && echo "=== bypass markers in added lines ===" && git diff 3ef11ee..HEAD | grep -nE '^\+.*(eslint-disable|@ts-ignore|@ts-expect-error|@ts-nocheck|test\.skip|it\.skip|describe\.skip|\.only\(|continue-on-error)' || true && echo "=== numstat tests ===" && git diff --numstat 3ef11ee..HEAD -- src/src/ipc.test.ts src/src/state-machine.test.ts src-tauri/desktop/src/lib.rs src-tauri/desktop/src/client.rs src-tauri/desktop/src/daemon.rs && echo "=== protected paths diff ===" && git diff --name-only 3ef11ee..HEAD -- contracts/ .github/workflows/ docs/tasks/tasks.yaml migrations/ && echo "(end protected paths)"
cd /c/Users/xuesh/.maestro/worktrees/maestro-i1.1-014 && echo "=== task card write scopes ===" && grep -rn -A20 -i 'write scopes\|write_scopes' docs/iterations/i1.1/TASK-I1.1-015/*.md docs/tasks/ 2>/dev/null | grep -iE 'src-tauri|src/src|docs/|contracts|workflow|migrations|write.scope' | head -n 50 && echo "=== all token refs in desktop src ===" && grep -rn 'token' src-tauri/desktop/src/*.rs | grep -v '^.*tests' | head -n 80 && echo "=== UTC now ===" && date -u +%Y%m%dT%H%M%SZ && date -u +%Y-%m-%dT%H:%M:%SZ
cd /c/Users/xuesh/.maestro/worktrees/maestro-i1.1-014 && ls docs/tasks/cards/ | grep -i 'I1.1-015' && grep -n -A14 '### Write Scopes' docs/tasks/cards/TASK-I1.1-015.md
```

另以只读文件读取检查：FIX-LOG、CR3 review、PCR-001/002、任务卡 `TASK-I1.1-015.md`、
`daemon.rs`、`client.rs`、`lib.rs`、`ipc.ts`、`DiagnosticsPage.tsx`、`ipc.test.ts`。

## 2. findings_closure

### F-1（blocker，round 1）— **仍关闭**

`src-tauri/desktop/src/lib.rs:208-235` 的一次 `correlation_id()` 同时进入 `Supervisor::shutdown()`、
`shutdown_log_line()` 与序列化 `OperationResult.correlation_id`；同一 id 作为 JSON-RPC `id`
（`client.rs:297-305`）由 Daemon 取为审计 id（`daemon.rs:438-442`）并写入
`command=system.shutdown outcome=ok`（`daemon.rs:614-617`）。前端
`src/src/shared/api/ipc.ts:69-75,173-187` 接受并校验 8..=128，`DiagnosticsPage.tsx:126-129`
显示 `Shutdown Correlation ID`，守护测试在 `lib.rs:444-462` 与 `ipc.test.ts:206-219`。
最终提交只改 `daemon.rs`，未触碰该证据链。

### F-2（minor，round 1）— **仍关闭**

`client.rs:282-319,337-339`：单一绝对 `deadline = Instant::now() + 800ms`，connect/write/read
均用 `remaining()` 重设超时并在写入前后与读取后检查耗尽；冻结值守护 `client.rs:648-651`。
`192b9c9..HEAD` 未改 `client.rs`。

### F-3（minor，round 1）— **仍关闭**

`daemon.rs:314-348`：超长帧先写回并 flush `IPC_FRAME_TOO_LARGE`，随后 `return` 断连；
F-6 提交仅在其后的外壳构造处改动，断连语义未变。

### F-4（nit，round 1）— **仍关闭（最终提交未触碰 `client.rs`）**

`client.rs:340-407`：入站要求 shell 为对象且含对象 `response`；`response` 字段白名单
`jsonrpc/id/result/error/contract_version`、`jsonrpc=="2.0"`、`id` 与请求一致、
`contract_version` 为字符串、result/error 恰有其一、error 为对象且字段白名单
`code/message/retryable/details/correlation_id`。裸 JSON-RPC 回包因缺 `response` 在
`client.rs:345-348` 被拒。成功外壳（含 `result`+`contract_version`）可解析；错误外壳
（无 `auth`、含 `response.error`）同样可解析并映射为 `ProbeFailure::Rpc`
（`client.rs:374-403`）——F-6 移除错误壳 `auth` 不会破坏错误路径。`192b9c9..HEAD` 零改动
`client.rs`，CR2 的关闭结论仍适用；静态代码核对与最终提交的一致性已复核。

### F-5（blocker，round 2）— **仍关闭**

`daemon.rs:328-343` 的 `serve()` 对每个请求（含超长帧错误路径与 shutdown 路径）统一写
`response` 字段；成功回包仍带私有传输外壳 `auth`。回归测试
`tc105_response_envelope_travels_inside_the_transport_shell`（`daemon.rs:704-743`）用真实
`TcpListener::bind(("127.0.0.1", 0))` + `TcpStream::connect()` 往返，断言 `auth`、
`response.jsonrpc/id/result.daemon_state` 及顶层无 `result`。grep 显示 socket 回包写入仅
`daemon.rs:340`（`client.rs:313` 是请求，`runtime.rs` 是文件），无裸回包旁路。

### F-6（blocker，round 3）— **closed**

- 写回逻辑 `daemon.rs:333-337`：`let mut shell = Map::new();` →
  `if response.get("error").is_none() { shell.insert("auth", node.token) }` →
  `shell.insert("response", response)` → `Value::Object(shell).to_string() + '\n'`。
  即 `response` 始终写、`auth` 仅在成功（无 `error`）时写；该条件覆盖所有错误来源
  （`error_envelope` 是唯一的错误构造入口，`daemon.rs:362-381`）。
- 回归测试 `tc105_unauthorized_reply_does_not_leak_the_token_through_the_shell`
  （`daemon.rs:745-780`）为**真实 loopback** 往返：错误 token 请求后断言整行不含
  `"t0ken-value"`（`daemon.rs:771-774`）、`shell.get("auth").is_none()`
  （`daemon.rs:776`）、`response.error.code == "IPC_UNAUTHORIZED"`（`daemon.rs:777`）。
- 拒绝路径本身 `daemon.rs:451-458` 只返回固定字面量 message，不含 token；
  `error_envelope` 的 message 均为常量或请求方自带的 method 名，无真 token 注入。
- 最终提交 `192b9c9..HEAD` 仅 `daemon.rs`（+45/-1），diff 与上述一致，无其他语义改动。

## 3. scope、弱化与 token 审计

- `3ef11ee..HEAD` 共 20 个文件，逐项对照任务卡 `docs/tasks/cards/TASK-I1.1-015.md:87-94`
  与 PCR-001 批准的 write_scopes：`docs/`（4）、`src-tauri/desktop/`（11）、
  `src/src/app/App.tsx`（1，AC-01/02/03 接线）、`src/src/features/diagnostics/`（2）、
  精确文件 `src/src/shared/api/ipc.ts`、`src/src/ipc.test.ts`、`src/src/state-machine.test.ts`。
  越界 0。`contracts/`、`.github/workflows/`、`docs/tasks/tasks.yaml`、`migrations/` 零 diff。
- 弱化扫描：全量 diff 中被删除的测试声明 0 命中；新增行绕过标记
  （eslint-disable/@ts-ignore/skip/only/continue-on-error）0 命中；
  `ipc.test.ts` +98/-2（`system.shutdown` 加入白名单并补守护）、`state-machine.test.ts` +97/-0
  （TC-043 扩容）。两份改动文档 sha256 与 `docs/SHA256SUMS.txt` 逐字一致。
- token 审计：`auth` 的写入仅 `client.rs:298`（请求外壳）与 `daemon.rs:335`（成功回包外壳，
  受 F-6 条件保护）；`daemon.rs:447/449` 是服务端读取比对。日志/格式串中出现 token 的匹配
  为 0；`daemon.rs:192-213/230-246/277-292/598-613` 写的是 PCR-002 §3.1/R-2 规定的
  `daemon.json` 发布文件（含 token，属预期通道），不是日志或错误外壳。
  `constant_time_eq`（`daemon.rs:640-651`）保证错误 token 不泄漏时序。

## 4. new findings

无。非阻断观察：客户端严格解析器的负向分支由代码静态核对确认（CR2 同类口径），
本 head 未改 `client.rs`；真实 loopback 正向覆盖由 `daemon.rs:704-743` 提供。
这不是本次修复引入的回归，不构成 finding。

## 5. decision_reason

F-1..F-5 在 CR2/CR3 已关闭且最终提交未触碰其证据链；F-6 的条件写回、真实 loopback
回归断言（无 `auth`、无 token 字面量、`IPC_UNAUTHORIZED`）、错误路径不回显真 token
均逐项核对一致。严格客户端解析器仍接受成功外壳、拒绝裸/畸形外壳，并能解析无 `auth`
的错误外壳。写范围未越界，契约/工作流未改，测试未弱化，未见其他 token 写入错误外壳或日志。
G-CR 无阻断项。

**decision: PASS**

**未验证事项（不属于本 Gate 结论）**：五条 test_commands 的实际退出码、真实客户端 GUI
三方对账与健康状态、安装/退出/卸载、许可与 a11y，分别由 G-AUTO/G-CLIENT/G-E2E/G-SEC 负责。
本文件为 `evidence/reviews/` 下新增未跟踪文件，提交前需由对应角色显式 `git add`。
