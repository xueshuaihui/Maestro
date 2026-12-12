# TASK-I1.1-003 — Daemon Implementer 实施记录

| 属性 | 值 |
|---|---|
| Task ID | TASK-I1.1-003 |
| Claim ID | `claim-i1.1-003-f82995ce-2106-48ba-9310-792003839611` |
| Claim epoch | 1 |
| task_spec_sha256 | `ad618dbb4acbf0d7079e5194ddf18358d2081be405298f36446cae580a4fb69a` |
| Base SHA | `d80267d744cc63ac2739bb3c42e863a1702ac1f5` (origin/main) |
| 角色 | Daemon Implementer（独立 subagent） |
| 日期 | 2026-12-12 |

## 1. 实现范围与决策

功能代码严格限定在两个冻结 crate：

- `src-tauri/crates/maestro-daemon/src/supervisor.rs`
- `src-tauri/crates/maestro-application/src/lib.rs`

未修改 `docs/tasks/tasks.yaml`、`contracts/`、`src-tauri/desktop/`、`src/`、CI 或任何契约文件。未创建任何 gate 报告（CR/QA/Client/E2E/SEC 由独立 agent 后续产出）。

### 1.1 AC-01 单实例决策（WP-001）

`RealDaemonSupervisor::instance_decision(&self, cid)` 是 additive 方法，`SupervisorApi` 三个签名保持 017 冻结形态。决策**只**来自两类真实证据：

1. 真实原子 publication `daemon.json`（由真实 `--daemon` 进程写入，含真实 owner `instance_id`/`pid`/heartbeat）。它本身就是跨进程单实例锁；supervisor 不创建 sidecar 锁文件（冻结的 daemon 不会维护它，必然陈旧/伪造），也不发明 pid/port/token。
2. 一跳真实 loopback `system.getStatus`，并做 publication 与回包的 `instance_id`/`pid` 交叉校验。

映射：无 publication → `StartNew`；真实回包身份一致 → `AlreadyRunning`（禁止第二实例）；陈旧 publication → `Stale`；已停止 → `Unavailable(shutdown_completed)`；loopback 不可达 → `Unavailable(daemon_unreachable)`；publication 损坏 → 错误（fail closed）。重复决策幂等；实际 spawn 仍由 015 的 desktop `spawn_gate` 独占，本实现不复制、不替换。

### 1.2 AC-02 崩溃证据（WP-002）

新增 additive `CrashEvidence`/`CrashReason`/`crash_reason` 与 `read_crash_evidence(cid)`。`read_crash_status` 委托给它并保持 017 结构体不变，从而可区分五个稳定 token：`no_runtime_file`、`heartbeat_stale`、`shutdown_completed`、`identity_mismatch`、`daemon_unreachable`（加 `ok`）。仅 `heartbeat_stale`/`identity_mismatch`/`daemon_unreachable` 置 `detected=true`；stale/stopped 永不报健康。`probe_instance` 现在要求 getStatus 必须携带且匹配 `instance_id`/`pid`，否则 `IDENTITY_MISMATCH`。correlation_id 全程透传。

`maestro-application` 新增 additive 纯策略模块 `lifecycle`（`CrashKind`/`HealthVerdict`/`ShutdownModePolicy`），dependency-free、无 IO；crash evidence 永不映射为 `Running`。

### 1.3 AC-03 关闭策略（WP-003）

`graceful_shutdown` 仅接收冻结枚举 `ShutdownMode::{Graceful, ForceAfterConfirmation}`（wire 字符串校验仍在 desktop `shutdown_via`）。新增进程内 `shutdown_gate` 串行化决策，并按真实 publication `instance_id` 记录已被真实接受的关闭（`ShutdownMemo`）：重复关闭返回 `ALREADY_STOPPED`，不转发第二次 `system.shutdown`；新的真实实例可正常关闭。force 模式的 publication 清理仍归 015 的 `client.rs`。所有 error reason 均为固定字符串，token 不进入错误或日志。

## 2. 测试覆盖（新增加 12 条 Rust 测试）

`maestro-daemon`（22 passed）：single-instance StartNew/AlreadyRunning/Stale/Stopped/Unavailable/identity-conflict/corrupt；五类 crash reason；mismatch 永不产出 snapshot；invalid cid 拒绝并保留 cid；token 脱敏；重复关闭零二次退出；`tc003_real_daemon_process_publication_and_loopback` 通过 `Command` 启动**真实独立 OS 子进程**（真实 bind/publication/heartbeat/loopback JSON-RPC），断言 snapshot pid 等于真实 child pid、decision 为 `AlreadyRunning`、evidence 为 `Ok`。

`maestro-application`（8 passed）：crash evidence 永不映射 Running；token 冻结；仅两种关闭 mode；idempotency key 非空。

## 3. 验证命令与退出码

所有命令在最终 Head SHA 上运行；环境 macOS（Darwin），rustc/cargo `1.98.1`。

| 命令 | 退出码 | 结果摘要 |
|---|---|---|
| `cargo test --workspace`（cwd=`src-tauri/`） | 0 | 全部通过：maestro-daemon 22、desktop-independent workspace 50、maestro-application 8、ipc 3、ports 2、其余 14/5/3 与 7 个 doc-test 均 0 failed |
| `cargo clippy --workspace -- -D warnings`（cwd=`src-tauri/`） | 0 | 无 warning/error，workspace 检查完成 |
| `cargo test --manifest-path src-tauri/desktop/Cargo.toml`（cwd=repo root） | 0 | 58 unit tests + 1 integration test（`tc025_tc106_live_daemon_bridge_delegation_and_shutdown`，真实 `--daemon` 子进程）全部通过；doc-test 0 |
| `git diff --check`（cwd=repo root） | 0 | 无 trailing whitespace / conflict marker |
| `git diff --name-only`（cwd=repo root） | 0 | 仅两个允许 crate（见下） |

### 3.1 desktop 测试的前置条件说明（可复现）

首次运行 `cargo test --manifest-path src-tauri/desktop/Cargo.toml` 退出码为 **101**（非本改动导致）：Tauri `generate_context!()` 要求 `src/dist/web` 存在，而干净 worktree 未构建前端。为完成冻结命令，用只读的 gitignored 构建产物准备环境：临时软链 `src/node_modules` 到 primary checkout（已删除），执行 `pnpm --dir src build`（exit 0，输出 `src/dist/web/`，被 `.gitignore` 忽略）后重跑，exit 0。`src/dist/web` 仅为被忽略的构建产物，不在 diff 中。

### 3.2 diff 范围（相对 base SHA）

```
src-tauri/crates/maestro-application/src/lib.rs
src-tauri/crates/maestro-daemon/src/supervisor.rs
tests/evidence/TASK-I1.1-003/IMPLEMENTATION-NOTES.md
```

`tests/evidence/TASK-I1.1-003/` 为 PCR-I1.1-003-001 授权的 evidence-only 写范围；文件仅含实施记录，非产品代码、非 gate 报告。

## 4. 边界与交接

- 未修改 `docs/tasks/tasks.yaml` 的 status/claim/completion。
- 未修改任何 contract、desktop、前端、CI guard。
- 未新增依赖；两个 crate 的 `Cargo.toml` `[dependencies]` 仍为空。
- `SupervisorApi` 三签名未变；017 bridge 委托守卫保持可用。
- AC-01 可由冻结范围内实现满足：015 `spawn_gate` 仍独占实际 spawn，003 只提供真实证据驱动的单实例决策；无需修改 desktop 代码。
- 真实客户端 GUI 三场景（CLIENT-TASK-I1.1-003-01/02/03）与六闸报告由独立 verifier 在最终 PR Head SHA 上产出，本记录不冒充 G-CLIENT/G-E2E/G-SEC 证据。
