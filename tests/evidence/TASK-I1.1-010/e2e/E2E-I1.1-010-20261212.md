# G-E2E — TASK-I1.1-010 独立端到端 / OS / Host 验证

| 项 | 值 |
|---|---|
| Verdict | **PASS_WITH_NON_BLOCKING_RESIDUAL** |
| Tested commit SHA | `008ca114163b5dbe15d274f234ca5e067446c4be` |
| PR #88 head | `008ca114163b5dbe15d274f234ca5e067446c4be`（`gh pr view 88 --json headRefOid` 实测一致） |
| `tested_commit_sha_equal_pr_head_sha` | YES |
| 角色 | Independent E2E / OS / Host Verifier（G-E2E）；未替代 G-CLIENT、未使用 mock/API-only/CLI-only 代替 GUI |
| 会话 / 时间 | `e2e-i1.1-010-20261212` / 2026-12-12 10:34:59Z–10:40:10Z（本地 18:34–18:40） |
| 宿主 | macOS 26.6.2 (25G83), Darwin 25.6.0, **x86_64** |
| 工具链 | rustc/cargo 1.98.1, node 22.23.4, pnpm 12.5.1, Xcode 15+ (`/Applications/Xcode.app/Contents/Developer`) |
| Client build id | `6b1d2271-008ca11`（UI `Build ID` 与 build-script env 双向一致） |
| Contract / schema | `1.6.0` / `maestro.log/1.6.0` |
| Runtime profile | `TAURI_IPC_REAL`, `Mock Mode = DISABLED`（UI 实测） |
| 工作树约束 | 未修改源码、未 commit、未 merge；`tauri.conf.json` SHA-256 前后均为 `185ca7dfb216c9322f6a407cd94352dee534b946773ea433583ff7fcea024579`；仅新增本报告 |

## 1. 构建与命令（均在 worktree 内执行）

| 命令 | Exit code | 说明 |
|---|---:|---|
| `git -C /Users/xuesh/www/Maestro-worktrees/TASK-I1.1-010 rev-parse HEAD` | 0 | 输出目标 SHA |
| `gh pr view 88 --json headRefOid,title,state,baseRefName` | 0 | head OID 与目标 SHA 一致 |
| `pnpm --dir src build` | 0 | 前端真实产物 `dist/web/assets/index-tznMPzOC.js` |
| `cargo build --manifest-path src-tauri/desktop/Cargo.toml` | 0 | 真实 debug 客户端 `maestro-desktop`，36,420,440 B |
| `strings <binary> \| grep 008ca114163b...` | 0 | 二进制内嵌精确 HEAD；build-script 输出 `MAESTRO_COMMIT` / `MAESTRO_BUILD_ID=6b1d2271-008ca11` |
| `shasum -a 256 src-tauri/desktop/tauri.conf.json` | 0 | 构建前后均 `185ca7df...`，未改配置 |
| `swiftc -O /tmp/maestro-ax.swift -o /tmp/maestro-ax` | 0 | 使用 macOS 原生 Accessibility API 驱动真实 GUI（工具置于 /tmp，不写工作树） |
| `HOME=/tmp/maestro-e2e-home-20261212 <binary>`（后台） | 0 | 客户端 GUI 以 `Quit maestro-desktop` 正常退出，exit 0 |
| `screencapture -x -R256,84,1280,800 <png>`（多次） | 0 | 截图见第 7 节 |

真实进程拓扑：客户端 PID `24063`；客户端通过 `std::process::Command` 以 `--daemon --runtime-dir ... --parent-pid 24063 --session-id ...` 启动同一二进制的 daemon 子进程。首个 daemon PID `24111`，UI `Start / Reconnect Daemon` 后新 daemon PID `26030`（UI `Parent PID = 24063`，与 `daemon.json` 一致）。daemon 使用 `Stdio::inherit()`，因此 stdout/stderr 汇入客户端 stdout；两类行由 `[maestro-desktop]` / `[maestro-daemon]` 标记区分，均为真实 OS 进程输出，无 mock。

## 2. CLIENT-TASK-I1.1-010-01 — 一次 UI 操作跨 Desktop/Daemon 关联（PASS）

以下 CID 均从真实 GUI 点击后立即读取 Diagnostics 页面（AX 树）与 stdout，并用 FNV-1a 独立复算 causation 值一致。

| UI 操作 | UI 显示 CID / Causation / Schema | client stdout | daemon stdout | 结果 |
|---|---|---|---|---|
| `Invoke system.getStatus` | `cid-18f07b59a70bdc10-47` / `cause-command-01a9570958f5ef6f` / `maestro.log/1.6.0` | `E2E-I1.1-010-...stdout:284` 同 CID/causation | `:281–283` 同 CID/causation | PASS |
| `Refresh Health` | `cid-18f07b5c52924428-50` / `cause-command-5bd2c584ffc4e35d` / `maestro.log/1.6.0` | `:320` 同 CID/causation | `:317–319` 同 CID/causation | PASS |
| `Start / Reconnect Daemon`（shutdown 半步） | shutdown CID `cid-18f07b5df6e1efc8-56` / `cause-command-dc92a23d4e2c3c00` | `:342` daemon_state=STOPPED | `:341` outcome=ok, state=STOPPED | PASS |
| `Start / Reconnect Daemon`（新 Host 半步） | UI PID `26030`, Parent PID `24063`, `cid-18f07b5e44144020-58` / `cause-command-c48e2e2d451fa234` | `:348` RUNNING 同 CID | `:344` `event=started ... correlation_id=cid-inst-65ae-435fdb70359211e2 ... causation_id=cause-host-d5dca951e245a5c2`; `:345–347` 新 CID/causation | PASS |
| `Shutdown Daemon` | Shutdown CID `cid-18f07b6b560e9020-81` / `cause-command-7d7dafa481fae7e0` | `:507` STOPPED 同 CID | `:506` outcome=ok 同 CID | PASS |

说明：`:NNN` 为 `/tmp/maestro-e2e-client.stdout` 行号，便于逐行核对。旧 CID 未被恢复结果复用；`cause-command-*`、`cause-attempt-*`、`cause-host-*` 三种 stage 均在真实进程 stdout 中观测到。每行 `correlation_id=` 出现一次；实测最大行长 235 B。

## 3. CLIENT-TASK-I1.1-010-02 — 真实进程 redaction / secret scan（PASS）

- 从真实运行时 `/tmp/maestro-e2e-home-20261212/Library/Application Support/local.maestro.desktop/runtime/daemon.json` 读取真实 publication token（长度 32，报告不记录其值）。
- 对完整 client+daemon stdout（543 行）、4 份 AX UI dump 精确扫描：`token_hits = 0`。
- 对 stdout 扫描 `token=`, `secret=`, `password=`, `api_key=`, `credential=`, `private_reasoning=`, `authorization=`, `bearer `：全部 `0` 命中。
- 二进制内嵌 `maestro.log/1.6.0` 与 sanitizer 关键字；源码写入边界为 desktop `emit_log()` 与 daemon `log()` 均调用 `sanitize_log_line()`（`src-tauri/desktop/src/lib.rs:46`, `src-tauri/desktop/src/daemon.rs:86`），本次真实调用点只传稳定 code/cid，因此没有 `[REDACTED]` 标记被自然触发；这是防御性红线的实现层+实测零泄漏双重确认，非伪造的 marker 证据。

## 4. 失败注入路径（PASS）

GUI 依次点击 `Inject Failing Migration` → `Run Injected Migrate` → `Refresh Injection Status`。UI 显示 `Last Injection Code = DB_MIGRATION_FAILED`、`Injection DB State = UNSTARTABLE`，错误文本/raw response 经前端 `redactDiagnosticText()` 渲染。对应真实 daemon stdout：

- `:401 [maestro-daemon] command=db.migrate outcome=error code=DB_MIGRATION_FAILED correlation_id=cid-18f07b63038bef08-66`
- `:402 [maestro-daemon] attempt=db.migrate outcome=error code=DB_MIGRATION_FAILED correlation_id=cid-18f07b63038bef08-66 log_schema=maestro.log/1.6.0 causation_id=cause-attempt-57d3beb8c63c476f`
- `:403 [maestro-desktop] command=db.migrate outcome=error code=DB_MIGRATION_FAILED correlation_id=cid-18f07b63038bef08-66`

日志仅有稳定 code / cid / bounded stage，未记录 SQL、路径参数、idempotency key 或 secret；行长受控（≤235 B）。

## 5. 无孤儿进程（PASS）

- GUI `Shutdown Daemon` 后 publication `stopped=true`，PID `26030` 不再出现在 `pgrep -x maestro-desktop`（短暂 zombie 由仍存活父进程持有，父进程退出后由 init 回收）。
- GUI `Quit maestro-desktop` 后：客户端 PID `24063` GONE，daemon PID `26030` GONE；`pgrep -x maestro-desktop` 仅剩与本测试无关的 PID `24787`（另一会话的 release 客户端，未触碰）。
- 客户端 stdout 捕获任务 exit code `0`。

## 6. Windows WebView2 — NOT_TESTED（非阻断）

本次唯一可用宿主为 macOS 26.6.2 x86_64；环境中没有 Windows 主机、Windows WebView2 Runtime 或可创建该 GUI 会话的 runner。按任务授权记为 NOT_TESTED，未以 macOS 结果代替，也不使用 mock WebView2。

## 7. 截图证据

均存于 `/tmp`（遵守“只在工作树写本报告”）：

- `/tmp/maestro-e2e-02-diagnostics.png` — 真实 Diagnostics 页与 Daemon Health
- `/tmp/maestro-e2e-07-status-click.png` — `Invoke system.getStatus` 点击瞬间
- `/tmp/maestro-e2e-08-after-restart.png` — 新 daemon PID 26030 / parent 24063
- `/tmp/maestro-e2e-09-injection-error.png` — failure injection UI（无 secret）
- `/tmp/maestro-e2e-11-our-shutdown.png` — STOPPED 状态与 cid/causation
- `/tmp/maestro-e2e-03-build-runtime.png` — Commit / Build ID / TAURI_IPC_REAL / DISABLED

## 8. Residual 与结论

唯一 residual：Windows WebView2 未在 Windows 主机实测（第 6 节），按任务明确授权为非阻断。macOS 真实 GUI + 真实 `--daemon` 跨进程日志关联、凭证零泄漏、失败注入有界日志、进程清理均 PASS。故整体判定 **PASS_WITH_NON_BLOCKING_RESIDUAL**。
