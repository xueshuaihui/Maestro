# TASK-I1.1-003 — Daemon Implementer 实施记录

| 属性 | 值 |
|---|---|
| Task ID | TASK-I1.1-003 |
| Claim ID | `claim-i1.1-003-f82995ce-2106-48ba-9310-792003839611` |
| Claim epoch | 1 |
| task_spec_sha256 | `ad618dbb4acbf0d7079e5194ddf18358d2081be405298f36446cae580a4fb69a` |
| Base SHA | `d80267d744cc63ac2739bb3c42e863a1702ac1f5` (origin/main) |
| Scope baseline | `origin/main@566aec591ac5924bc474b3801c453090100da59b`（PCR-002 state PR 已合入） |
| 角色 | Daemon Implementer（独立 subagent） |
| 日期 | 2026-12-12 |

## 1. 实现范围与决策

本轮按 `docs/iterations/i1.1/TASK-I1.1-003/PCR-002-runtime-instance-lock.md` 与
`/tmp/maestro-decision/TASK-I1.1-003-LOCK-20261212/RULING.md` 的自主裁定（方案 D）修复
CR BLOCKER-1 与 MAJOR-2。AC、客户端场景、契约、CI/guard 均未改写。

功能代码（含本轮新增）仅限：

- `src-tauri/crates/maestro-daemon/src/supervisor.rs`
- `src-tauri/crates/maestro-application/src/lib.rs`
- `src-tauri/desktop/src/daemon.rs`（PCR-002 精确扩容）
- `src-tauri/desktop/tests/supervisor_live.rs`（PCR-002 精确扩容）
- `tests/evidence/TASK-I1.1-003/IMPLEMENTATION-NOTES.md`（evidence-only）

`src-tauri/desktop/src/client.rs` 零 diff（`git diff origin/main -- ...` 输出为空，exit 0）。
未改 `runtime.rs`、`contracts/`、`migrations/`、`.github/`、`src/`、`Cargo.toml`、`Cargo.lock`、
`docs/tasks/tasks.yaml`，也未改任何 gate 报告或既有未跟踪证据。

### 1.1 BLOCKER-1 — 真实跨进程 `InstanceLock`（WP-001）

`maestro-daemon::supervisor` 新增 additive、std-only API：

- `INSTANCE_LOCK_FILE = "daemon.lock"`、`INSTANCE_LOCK_SCHEMA = "maestro.daemon.lock/1"`；
- `InstanceLockRecord { schema, instance_id, pid, heartbeat_at, heartbeat_ms }`，只含身份与心跳，
  **不含 token/secret/private reasoning**，字段缺失、schema 不符或 JSON 损坏一律 fail closed；
- `InstanceLock::{acquire, refresh, release}`：固定路径 `OpenOptions::new().write(true).create_new(true)`
  原子获取；`refresh`/`release` 仅在 `instance_id` 与 `pid` 同时匹配时生效，release 幂等且
  绝不删除他人锁；陈旧恢复仅在心跳超过 `HEARTBEAT_STALE_MS` **且无活 publication** 时，以唯一
  tombstone 原子 rename 后再次 `create_new`，仅一个恢复者获胜；corrupt/跨源不一致均 `Err`。
- `instance_decision` 先读同一 lock：fresh + 与 publication 身份一致 → 走既有真实 loopback
  校验并给出 `AlreadyRunning`；仅持锁未发布 → `Unavailable(instance_lock_held)`；stale → `Stale`；
  stale lock + 活 publication、身份冲突或 corrupt → `Err`。无 lock 时保留 003 前的 publication-only
  决策，属于 additive-only；`SupervisorApi` 三签名逐字未变，crate 仍 dependency-free。

`desktop/src/daemon.rs` 接线：先生成 instance_id 并在 **bind/publication 之前** acquire；失败写稳定日志
`reason=instance_lock_acquire_failed code=...` 并以退出码 5 退出，绝不 bind/publish。lock 以 `Arc`
传入心跳与父进程监听：publication 成功后 refresh，refresh 失败即停心跳让 publication 自然 stale。
graceful shutdown（首次接受，重复分支提前返回）与 parent-exit 均先写 stopped publication，再由
owner 身份匹配的 `release` 清理；无第二次退出。

### 1.2 MAJOR-2 — TC 逐项映射

按“pure policy/evidence boundary”原则补齐：`maestro-application::lifecycle` 新增 `LeaseRelease/
lease_release_on_cancel` 与 `RestartClaim/restart_claim` 纯规则；`maestro-daemon::supervisor` 新增
带字面 `tc034_`/`tc042_` 的锁证据测试；`supervisor_live.rs` 新增两真实进程争锁集成测试。
业务层（host/lease 实现）不在本任务写范围，未越界。

## 2. 测试 ID 逐项映射（TC-025 / 034 / 042 / 105 / 106 / 109）

所有命令在最终 Head SHA 上运行（macOS Darwin，rustc/cargo 1.98.1）。exit code 均为实际记录值。

| TC | 测试名 | 命令 | exit code | 成功路径 | 失败/冲突路径 |
|---|---|---|---:|---|---|
| TC-025 | `supervisor::tests::tc025_probe_reads_real_publication_and_real_jsonrpc_fields`；`tc001_cross_process_instance_lock_single_owner_and_publication`；`tc025_tc106_live_daemon_bridge_delegation_and_shutdown` | `cargo test --workspace`；`cargo test --manifest-path src-tauri/desktop/Cargo.toml` | 0 / 0 | 真 publication + 真 loopback 快照；两真实 `--daemon` 仅一 owner/一 publication，winner 仍可 status/shutdown | 无 publication → `StartNew`；身份冲突 → `IDENTITY_MISMATCH`；corrupt/stale → fail closed；loser 非 0 退出且不 bind/publish |
| TC-034 | `lifecycle::tests::tc034_cancel_releases_a_lease_only_for_the_matching_owner`；`supervisor::tests::tc034_instance_lock_release_requires_matching_owner` | `cargo test --workspace` | 0 | 仅 accepted + owner 匹配才释放 lease/lock；重复 release 幂等 | 非 owner 的 cancel/release → `LeaseRelease::Keep` / `INSTANCE_LOCK_LOST`，锁不被删除；crash evidence 永不映射 `Running` |
| TC-042 | `lifecycle::tests::tc042_daemon_restart_never_preempts_a_live_foreign_owner`；`supervisor::tests::tc042_stale_lock_recovery_has_single_winner_and_fails_closed` | `cargo test --workspace` | 0 | 无 owner 或同 identity 才 `Adopt`；无活 publication 时 stale 恢复成功且 tombstone 唯一 | 不同 live owner → `Defer`；stale lock + 活 publication → `LIVE_PUBLICATION`；跨源不一致 → `INSTANCE_LOCK_CORRUPT`；第二恢复者 `INSTANCE_ALREADY_RUNNING` |
| TC-105 | G-CLIENT-owned：`CLIENT-TASK-I1.1-003-01/02/03` 三冻结 diagnostics_path 场景由独立 client verifier 在最终 Head SHA 执行；本记录仅显式映射，不冒充其结果 | `python3 tests/test_client_validation_contracts.py`（契约层断言 TC-105 ∈ test_ids，G-INT） | 0（契约层） | 契约层 TC-105 存在且三场景 required；真实 GUI 场景由 G-CLIENT 判定 | 场景/字段缺失由 `tests/test_client_validation_contracts.py` fail；本 implementer 不产出 G-CLIENT 报告 |
| TC-106 | `supervisor::tests::tc106_repeated_shutdown_is_idempotent_and_stable`；`tc003_duplicate_shutdown_is_idempotent_without_a_second_exit`；`tc025_tc106_live_daemon_bridge_delegation_and_shutdown` | `cargo test --workspace`；`cargo test --manifest-path src-tauri/desktop/Cargo.toml` | 0 / 0 | 首次 shutdown 写 stopped 并 release，重复 shutdown 返回 `ALREADY_STOPPED`，无第二次 exit | 非空 idempotency_key 校验、stale/stopped/unreachable 均不转发第二次 shutdown |
| TC-109 | `db::tests::tc109_*`（workspace 预存契约回归）；`tests/test_schema_invariants.py`、`tests/test_document_contracts.py`（G-INT，非本轮改动） | `cargo test --workspace`；G-INT 冻结命令（见 QA 报告） | 0 | 既有字段/约束未破坏，无 contract/version bump | 契约删除既有字段或 schema 反例由 G-INT fail；本轮零改动 |

本轮新增/相关测试计数：`maestro-daemon` 25 passed，`maestro-application` 10 passed，
desktop 58 unit + 2 integration passed。所有 `failure/conflict` 分支均有对应断言，非空泛文案。

## 3. 验证命令与退出码

| 命令（cwd） | exit code | 结果摘要 |
|---|---:|---|
| `cargo fmt --check`（`src-tauri/`） | 0 | 无格式差异 |
| `cargo fmt --all --check`（`src-tauri/`） | 0 | 无格式差异 |
| `cargo test --workspace`（`src-tauri/`） | 0 | maestro-daemon 25、application 10、其余 workspace 全绿，0 failed |
| `cargo clippy --workspace -- -D warnings`（`src-tauri/`） | 0 | 无 warning/error |
| `cargo test --manifest-path src-tauri/desktop/Cargo.toml`（repo root） | 0 | 58 unit + 2 integration（含新增两进程争锁测试），0 failed |
| `git diff --check`（repo root） | 0 | 无 trailing whitespace / conflict marker |
| `git diff --name-only d80267d744cc63ac2739bb3c42e863a1702ac1f5..HEAD` | 0 | 见 §3.2 |
| `git diff origin/main -- src-tauri/desktop/src/client.rs` | 0 | 输出为空，`client.rs` 零 diff |
| `python3 tests/test_client_validation_contracts.py`（repo root） | 0 | TC-105 ∈ test_ids；tasks=132/scenarios=373 契约完整 |
| `python3 tests/test_schema_invariants.py`（repo root） | 0 | 27 反例 + FK 全绿 |
| `python3 tests/test_document_contracts.py`（repo root） | 0 | additive-only 守护通过 |

### 3.1 两真实进程争锁证据

`cargo test --manifest-path src-tauri/desktop/Cargo.toml --test supervisor_live tc001_cross_process_instance_lock_single_owner_and_publication -- --nocapture`
exit 0，测试输出：

```
LOCK-EVIDENCE instance_id=inst-115ba-403c7df63c7cb7bc owner_pid=71098 winner_child_pid=71098 publication_instance_id=inst-115ba-403c7df63c7cb7bc
```

含义：lock owner `instance_id` 与 publication `instance_id` 完全一致，owner `pid` 等于真实 winner OS 子进程 pid；
第二个真实 `--daemon` 以退出码 5 退出且日志含 `reason=instance_lock_acquire_failed`，未改 lock/publication；
winner 随后仍由既有 `DaemonBridge` 回答 `status`/`shutdown`，graceful shutdown 后 lock 被 owner 清理。

### 3.2 diff 范围说明

`git diff --name-only d80267d744cc63ac2739bb3c42e863a1702ac1f5..HEAD` 中
`docs/FILE_INDEX.txt`、`docs/SHA256SUMS.txt`、`docs/iterations/I1.1-session.md`、
`docs/iterations/i1.1/TASK-I1.1-003/{PCR-002-runtime-instance-lock.md,TASK-EXECUTION-PLAN.yaml}`、
`docs/tasks/cards/TASK-I1.1-003.md`、`docs/tasks/tasks.yaml` 来自已合入 `origin/main@566aec59`
的 PCR-002 Main State Update PR（本轮开始前即存在，非功能 PR 写入）。

本轮功能 delta（相对进入本轮时的 head `eed0560e4a6bd186a235cba56666b5a0596499c0`）只含：

```
src-tauri/crates/maestro-application/src/lib.rs
src-tauri/crates/maestro-daemon/src/supervisor.rs
src-tauri/desktop/src/daemon.rs
src-tauri/desktop/tests/supervisor_live.rs
tests/evidence/TASK-I1.1-003/IMPLEMENTATION-NOTES.md
```

完全落在 PCR-002 允许范围；`tests/evidence/TASK-I1.1-003/{reviews,qa,security}/` 下既有未跟踪证据未改未删。

## 4. 边界与交接

- 未修改 `docs/tasks/tasks.yaml`、`contracts/`、`src/`、CI/guard 或任何 gate 报告。
- 未新增依赖；`maestro-daemon`/`maestro-application` `Cargo.toml` `[dependencies]` 仍为空。
- `SupervisorApi` 三签名未变；契约仍 1.6.0，无新 command/event/schema。
- NIT-3：`supervisor.rs` 模块头/注释已改为 003 所有权，未改任何 AC 文本。
- 六闸（尤其 G-CR/G-CLIENT/G-E2E/G-SEC）须在本轮新 Head SHA 上全量重跑；本记录不冒充独立 gate 证据。
