# REVIEW-CR-I1.1-003 — G-CR 独立代码评审

| 属性 | 值 |
|---|---|
| review_id | `REVIEW-CR-I1.1-003-20261212` |
| reviewed_head_sha | `2e535d2cd33ac1c212eb1fb1cd86c31c749c7d83` |
| base_sha | `d80267d744cc63ac2739bb3c42e863a1702ac1f5` |
| reviewer | Independent Code Reviewer (G-CR) |
| decision | **CHANGES_REQUESTED** |

## 1. 结论

PR 的范围、哈希、API 稳定性、依赖边界、崩溃证据方向、关闭幂等主体逻辑与自动化命令均基本符合冻结计划；但**冻结的跨进程单实例锁没有落地**：实现只把 `daemon.json` 当作被动 publication，没有固定 lock 文件的原子独占创建，也没有把 `InstanceDecision` 接入实际 spawn 路径。两个客户端进程并行启动时仍可能各自根据 `NO_PUBLICATION` 启动 daemon，违反 AC-01 与 WP-001/风险条款。另有 TC-034/TC-042/TC-105/TC-109 在本任务写范围内缺少逐项测试与证据映射。故判 `CHANGES_REQUESTED`。

## 2. 强制核验结果

### diff_vs_frozen_write_scopes — PASS
`git diff --name-status base..head` 仅含：
- `src-tauri/crates/maestro-application/src/lib.rs`
- `src-tauri/crates/maestro-daemon/src/supervisor.rs`
- `tests/evidence/TASK-I1.1-003/IMPLEMENTATION-NOTES.md`

未改 `docs/tasks/tasks.yaml`、`contracts/`、`src/`、`src-tauri/desktop/`、CI/guard。证据目录由 `docs/iterations/i1.1/TASK-I1.1-003/PCR-001-evidence-write-scope.md:24,46` 授权。

### task_spec_sha256 / plan hash — PASS
- `docs/tasks/cards/TASK-I1.1-003.md` SHA256 = `ad618dbb4acbf0d7079e5194ddf18358d2081be405298f36446cae580a4fb69a`，与卡claim/冻结计划一致（`docs/iterations/i1.1/TASK-I1.1-003/TASK-EXECUTION-PLAN.yaml:3`、`docs/tasks/tasks.yaml:1449`）。
- `docs/iterations/i1.1/TASK-I1.1-003/TASK-EXECUTION-PLAN.yaml` SHA256 = `92e008e55b420ac67c07622be07255ed1b16772d016f829e2357fec35cad3e60`，与 `docs/SHA256SUMS.txt:85` 一致；`shasum -a 256 -c` 结果 `OK`。
- `task-claim.schema.json` Draft 2020-12 校验 claimed 元数据：0 errors。计划 schema 校验：0 errors。
- 记录：冻结计划 `base_commit`/claim `base_sha` 为 `79c4f28...`，与本次 PR base `d80267d...` 不同；D-9/状态 PR 先例下不视为哈希失败。

### supervisor_api_signature_stability / additive-only / deps / contract — PASS
当前 `SupervisorApi` 三入口（`src-tauri/crates/maestro-daemon/src/supervisor.rs:206-217`）与 base（`base:supervisor.rs:134-145`）逐字一致：`probe_instance`、`read_crash_status`、`graceful_shutdown` 签名未变。删除行仅为方法内部实现/注释，无公开项删除；新增 `CrashReason/CrashEvidence/instance_decision` 及 `maestro-application::lifecycle` 均为 additive。两 crate `Cargo.toml:10` `[dependencies]` 仍为空且未入 diff；无 contract/schema/version bump。

### instance_lock_real_publication_only — **FAIL**
见 BLOCKER-1。无 fabricated pid/socket/token：`supervisor.rs:369-453` 从真实 publication 读取，`call_loopback` 用真实 port/token（`465-497`）；`instance_decision` 以真实 loopback 校验身份（`623-647,676-710`）。但无跨进程锁获取/独占语义。

### crash_evidence_no_fake_health — PASS（带范围说明）
`read_crash_evidence` 区分 `no_runtime_file/shutdown_completed/heartbeat_stale/daemon_unreachable/identity_mismatch/ok`（`supervisor.rs:649-663,676-776`）；`CrashReason::detected/is_healthy` 仅 stale/mismatch/unreachable 为 crash evidence（`138-164`）；`probe_instance` 对 stale/stopped/unreachable/mismatch 均返回 Err（`779-811`），`verify_identity` 要求 `instance_id`/`pid` 双源一致（`623-647`）。`read_crash_status` 保留 cid（`813-825`）。测试 `tc043_unreachable_daemon_is_not_constant_health`、`tc003_healthy_evidence_requires_a_real_loopback_reply` 对常量健康有反向保护。

### shutdown_idempotency_no_double_exit — PASS（主体）
`graceful_shutdown` 用进程内 gate + 真实 publication 检查，`no/stale/stopped/unreachable` 返回 `ALREADY_STOPPED`，仅接受 `STOPPED/SHUTDOWN_ACCEPTED` 后记账，新 `instance_id` 可重新关闭（`supervisor.rs:827-885`）。`ShutdownMode::from_wire` 仅接受两个契约值（`83-100`），客户端非空 key 校验在 `src-tauri/desktop/src/client.rs:315-330`，未改。cid 随所有错误/结果透传（`268-275,455-461`）；token 只用于出站帧且错误文案固定（`444-446,599-604`），测试覆盖脱敏（`2029-2068`）。

### no_desktop_or_contract_modification / no AC weakening — PASS
功能 diff 不含 desktop/frontend/contracts/docs/CI/guard；冻结的六门、`client_validation`、三场景与证据要求未被改写。

## 3. Findings

### BLOCKER-1 — 冻结的跨进程单实例锁未实现，AC-01 并行启动仍可双 daemon
- 位置：`src-tauri/crates/maestro-daemon/src/supervisor.rs:228-231,665-710`；`src-tauri/desktop/src/client.rs:111-155`；`src-tauri/desktop/src/bridge.rs:85-112,189-198`；`src-tauri/desktop/src/daemon.rs:123-168`。
- 证据：`RealDaemonSupervisor` 只有 `runtime_dir` 与进程内 `shutdown_gate`，没有固定 lock 文件/原子创建。`instance_decision` 在 `NO_PUBLICATION` 时返回 `StartNew`（`680-682`），仅做被动观察；未抢占锁。生产 `system.getStatus` 先调用 015 的 `ensure_running()`（`client.rs:138-155`），其 `spawn_gate` 是进程内 `Mutex<()>`（`111-116`），bridge 只调用 `read_crash_status`/`probe_instance`（`bridge.rs:85-112`），不调用 `instance_decision`。真实 daemon 先 `TcpListener::bind(127.0.0.1:0)` 再 `write_runtime_atomic`（`daemon.rs:123-168`），后者是 rename fallback，不是 `create_new` 独占创建。两个进程可同时看到无 publication、各自 bind 并覆盖 publication，形成两个 daemon。冻结计划明确要求 “runtime_dir 下固定 lock 文件 + 原子创建 + owner instance_id/pid/heartbeat”（`docs/iterations/i1.1/TASK-I1.1-003/TASK-EXECUTION-PLAN.yaml:10-11`）且风险条款禁止用 015 spawn_gate 充当 003 实现（`同文件:164`）。
- 影响：违反 AC-01 与 WP-001 核心输出；客户端三场景 01 只覆盖单进程重复点击，无法证明跨进程互斥。
- 要求：在允许写范围内实现真正的跨进程独占锁（固定路径 + 原子创建/可靠 recover + owner 身份），并把决策接入实际 start/attach 路径；不得伪造 pid/port/token 或改写 desktop 015 逻辑。

### MAJOR-2 — TC-034/TC-042/TC-105/TC-109 缺少本任务的逐项测试映射与证据
- 位置：`src-tauri/crates/maestro-daemon/src/supervisor.rs:1707-2187`；`src-tauri/crates/maestro-application/src/lib.rs:185-259`；`tests/evidence/TASK-I1.1-003/IMPLEMENTATION-NOTES.md:41-57`。
- 证据：写范围内新增/现有测试名仅见 `tc025_*`、`tc106_*` 与 `tc003_*`；没有 `tc034_*`/`tc042_*`/`tc105_*`/`tc109_*`。`lifecycle` 纯策略测试只覆盖 crash token/health verdict/shutdown mode/idempotency key（`lib.rs:185-259`），未覆盖 TC-034（Cancel/lease release）或 TC-042（daemon restart 不抢占 host/lease）。计划要求补齐六类 TC 且每条有 “测试名、命令、exit code、成功与失败/冲突路径”（`TASK-EXECUTION-PLAN.yaml:122,143`）；实施记录只给汇总命令（`IMPLEMENTATION-NOTES.md:51-57`），无逐 TC 映射。
- 正面事实：`tc003_real_daemon_process_publication_and_loopback`（`supervisor.rs:2128-2185`）启动真实 OS 子进程并做真实 TCP/publication/loopback；预存 `src-tauri/desktop/tests/supervisor_live.rs:69-149` 在 head 上启动真实 `--daemon` 并验证 shutdown/重复关闭，满足“至少一个真实进程路径”。但这些不替代 TC-034/042 的策略测试与 TC-105/109 的逐项证据映射。
- 要求：在本任务写范围补齐 TC-034/TC-042 纯策略/证据记录测试，并在实施记录中逐项列出 TC-025/034/042/105/106/109 的测试名、命令、exit code 与成功/失败路径；G-AUTO 证据要求 `tc025_tc034_tc042_tc105_tc106_tc109_results`（计划 `:203`）才可视为完整。

### NIT-3 — 源码顶部注释仍停留在 017 “不实现锁”状态
- 位置：`src-tauri/crates/maestro-daemon/src/supervisor.rs:1-7`；`CrashStatus` 注释 `:64-65`。
- 证据：模块头仍写 “TASK-I1.1-003 will implement ... This module deliberately does none of that”，`CrashStatus` 仍称 “only an expired heartbeat is reported as a crash candidate”，与当前 `read_crash_evidence` 实际返回的五类 reason 不一致。建议随修复同步注释，避免 reviewer 误判。

## 4. 只读检查命令与退出码

| 命令 | exit code |
|---|---:|
| `git -C <worktree> rev-parse HEAD` | 0 |
| `git -C <worktree> diff --check base..head` | 0 |
| `git -C <worktree> diff --name-status base..head` | 0 |
| `shasum -a 256 docs/tasks/cards/TASK-I1.1-003.md` | 0 |
| `shasum -a 256 docs/iterations/i1.1/TASK-I1.1-003/TASK-EXECUTION-PLAN.yaml` | 0 |
| `shasum -a 256 -c`（计划条目，cwd=`docs/`） | 0 |
| `python3 ... task-claim.schema.json validate` | 0 |
| `python3 ... task-execution-plan.schema.json validate` | 0 |
| `cargo fmt --check --manifest-path src-tauri/Cargo.toml`（首次，虚拟 manifest 无 target） | 1 |
| `cargo fmt --all --check --manifest-path src-tauri/Cargo.toml` | 0 |
| `cargo test --workspace --manifest-path src-tauri/Cargo.toml` | 0 |
| `cargo clippy --workspace -- -D warnings --manifest-path ...`（参数顺序错误） | 101 |
| `cargo clippy --manifest-path src-tauri/Cargo.toml --workspace -- -D warnings` | 0 |
| `cargo test --manifest-path src-tauri/desktop/Cargo.toml` | 0 |

说明：两次非零仅为命令参数/虚拟 manifest 调用形式错误，不是代码失败；修正后均 exit 0。`cargo test --workspace` 中 maestro-daemon 22 passed、maestro-application 8 passed；desktop 58 unit + 1 live integration passed。

## 5. 门禁结论

G-CR：**CHANGES_REQUESTED**。BLOCKER-1 必须先修复；修复产生新 Head SHA 后，按 DOC-044 §4/§5 与计划 `:145,351`，旧证据失效，必须在相同新 SHA 上重跑完整六闸。
