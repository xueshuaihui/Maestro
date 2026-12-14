# PCR-I1.1-003-002 — 真实跨进程单实例锁的最小接线（D2，自主裁定）

| 属性 | 值 |
|---|---|
| 决策 ID | PCR-I1.1-003-002 / RULING-I1.1-003-LOCK-20261212 |
| 决策级别 | D2（写范围精确扩容；AC/客户端场景/契约/CI 均不变） |
| 裁定者 | 独立 Architect / Tech Lead 子 Agent（用户 2026-12-12 最高优先级授权） |
| 基线 | `origin/main@d80267d744cc63ac2739bb3c42e863a1702ac1f5`；PR #83 head `2e535d2cd33ac1c212eb1fb1cd86c31c749c7d83` |
| Brief | `/tmp/maestro-decision/TASK-I1.1-003-LOCK-20261212/DECISION-BRIEF.md` |
| Ruling | `/tmp/maestro-decision/TASK-I1.1-003-LOCK-20261212/RULING.md` |

## 1. 问题

独立 G-CR 在 `tests/evidence/TASK-I1.1-003/reviews/REVIEW-CR-I1.1-003-20261212.md:48-52` 提出 BLOCKER-1：`RealDaemonSupervisor::instance_decision` 只是被动读取 publication，没有 `create_new` 独占锁，也未接入真实 daemon 启动路径；`src-tauri/desktop/src/client.rs:111-153` 的 015 `spawn_gate` 仅为进程内 `Mutex<()>`，`src-tauri/desktop/src/daemon.rs:123-168` 先 bind 再 rename 发布，两个客户端进程可同时看到“无 publication”并各自启动 daemon，违反 AC-01 与冻结计划 WP-001。

## 2. 备选方案与影响矩阵

| 方案 | AC-01 | 自动化证据 | 写范围 | 契约/CI | 可逆性 |
|---|---|---|---|---|---|
| A 仅 argument 015 spawn_gate 已足够 | 不成立（CR 反例） | 无 | 不变 | 不变 | 高但无效 |
| B 新增后续任务接锁 | 当前 003 无法满足 | 延后 | 不变 | 不变 | 中 |
| C 仅 supervisor 内实现锁 | 仍不接真实启动路径 | 弱 | 不变 | 不变 | 高但无效 |
| **D（裁定）** daemon crate 内 std-only `InstanceLock` + 精确扩容 daemon.rs/supervisor_live.rs 接线 | 满足 | 两真实进程争锁测试 | +2 具体文件 | 零 diff | 高 |

## 3. 裁定与执行边界

采用方案 D：

1. 在 `src-tauri/crates/maestro-daemon/src/supervisor.rs`（现有写范围）additive 新增 `INSTANCE_LOCK_FILE`、`InstanceLockRecord`、`InstanceLock::{acquire,refresh,release}`，固定路径 `runtime_dir/daemon.lock`，`OpenOptions::new().write(true).create_new(true)` 原子创建；仅含 instance_id/pid/heartbeat，不含 token/secret；stale 恢复须无活 publication 且以 tombstone + `create_new` 保证单赢；corrupt/跨源不一致一律 fail closed。
2. 精确追加两个写范围：`src-tauri/desktop/src/daemon.rs`（在 bind 前 acquire、publication 后 refresh、owner 匹配才 release）与 `src-tauri/desktop/tests/supervisor_live.rs`（两真实 `--daemon` 进程争锁测试）。
3. **`src-tauri/desktop/src/client.rs` 零 diff**：015 `spawn_gate`、stale-no-respawn、force 清理保持原样；不得复制或改写。
4. `runtime.rs`、`contracts/`、`migrations/`、`.github/`、`src/`、`Cargo.toml`/`Cargo.lock` 零 diff；无 contract bump、无新 command/event/schema、无新 registry 依赖。

## 4. 「目标需求不变」论证

- `docs/tasks/tasks.yaml` 的三条 AC 与 `client_validation` 三条场景逐字未改；任务卡 AC 段与冻结的 GUI steps/expected/failure/cleanup 未改。
- `SupervisorApi` 三个入口签名不变；契约仍为 1.6.0，无新 wire 字段。
- 六门仍全部 required；修复产生新 Head SHA 后，旧证据全部失效，必须在同一新 SHA 上重跑完整矩阵。
- 无安全/数据放宽：lock 内容脱敏、stale/corrupt fail closed、不删他人锁、不做破坏性数据操作。
- 唯一新增的用户可见行为是第二个 daemon 在 bind/publish 前退出，OS 进程数保持 1——这正是 AC-01 明确要求。

## 5. D-9 与审计义务

- 按最终任务卡 blob 重算 `claim.task_spec_sha256`，并同步 `TASK-EXECUTION-PLAN.yaml` 顶层同名字段；claim_id/epoch/base_sha 不变。
- 同步 `docs/SHA256SUMS.txt`、`docs/FILE_INDEX.txt`、`docs/iterations/I1.1-session.md`。
- 功能 PR 不得写 `docs/tasks/tasks.yaml`；completion 证据引用只能在代码合入 main 后的独立 state PR 写入。
