# REVIEW-CR2-I1.1-003 — G-CR 独立代码评审（第二轮）

| 属性 | 值 |
|---|---|
| review_id | `REVIEW-CR2-I1.1-003-20261212` |
| round | 2（复核 `REVIEW-CR-I1.1-003-20261212` 的 BLOCKER-1 / MAJOR-2 / NIT-3） |
| reviewed_head_sha | `bea36c891332f2d82ed8714343da7941ebdec11d` |
| base_sha | `566aec591ac5924bc474b3801c453090100da59b` |
| reviewer | Independent Code Reviewer (G-CR) |
| decision | **APPROVE** |

## 1. 结论

上一轮三项发现均已解决：std-only 跨进程 `InstanceLock` 已实现并接入真实 `--daemon` 启动路径；六类 TC 已逐项映射且有真实测试；过期注释已更新。全部强制复核项通过，自动化命令退出码为 0。判 **APPROVE**，无 BLOCKER / MAJOR / NIT 遗留。

## 2. 上一轮发现复核

### BLOCKER-1 — RESOLVED
- `maestro-daemon::supervisor` additive 新增 std-only 锁：`INSTANCE_LOCK_FILE`（`src-tauri/crates/maestro-daemon/src/supervisor.rs:35`）、`InstanceLockRecord`（`:232`，仅 `schema/instance_id/pid/heartbeat_at/heartbeat_ms`，无 token/secret）、`InstanceLock`（`:250`）；`acquire` 用 `OpenOptions::new().write(true).create_new(true)` 原子创建固定 `runtime_dir/daemon.lock`（`:412`），`refresh` 仅在 `instance_id`+`pid` 双字段匹配时回写（`:530`），`release` 仅 owner 删除且幂等（`:594`）。stale 恢复须心跳过期 **且** 无活 publication，先 rename 唯一 tombstone 再 `create_new`（`:412-465`）；corrupt/跨源不一致一律 `INSTANCE_LOCK_CORRUPT` / fail closed（`:305-325,1095-1170`）。
- 真实接线：`src-tauri/desktop/src/daemon.rs:139` 在 `TcpListener::bind`（`:147`）与 publish 之前 acquire，失败以退出码 5 退出且不 bind/publish；publish 成功后 `:202` refresh；心跳 `:323` 仅成功发布后 refresh，失败即停拍；shutdown（`:724`）与 parent-exit（`:379`）先写 stopped publication 再由 owner release。
- 两真实进程争锁测试：`src-tauri/desktop/tests/supervisor_live.rs:192` 启两个真实 `--daemon`，断言 lock/publication 同一 owner、`owner_pid == winner OS pid`、loser 退出码 5 且日志含 `instance_lock_acquire_failed`、winner 仍 status/shutdown、shutdown 后 lock 被清理；本地运行 exit 0。
- `src-tauri/desktop/src/client.rs` 零 diff；`instance_decision`（`supervisor.rs:1106`）先读 lock，fresh+身份一致→真实 loopback→`AlreadyRunning`，仅持锁未发布→`Unavailable(HELD)`，stale/corrupt→fail closed。

### MAJOR-2 — RESOLVED
逐项映射见 `tests/evidence/TASK-I1.1-003/IMPLEMENTATION-NOTES.md:61-75`：TC-025（`:1818`、live `:69,192`）、TC-034（`maestro-application/src/lib.rs:296`、`supervisor.rs:2677`）、TC-042（`lib.rs:321`、`supervisor.rs:2730`）、TC-105（G-CLIENT 场景显式映射，不冒充结果）、TC-106（`supervisor.rs:1919`、live `:69`）、TC-109（预存契约回归）。失败/冲突分支均有具体断言；无 fake/mock 证据。

### NIT-3 — RESOLVED
模块头 `supervisor.rs:1-7` 与 `CrashStatus` 注释（`:84-86`）已改为描述三类 crash 候选；`daemon.rs:5-10` scope 注释同步。

## 3. 强制复核项

| 检查 | 结果 |
|---|---|
| diff ⊆ 写范围（两 crate + evidence + daemon.rs/supervisor_live.rs 两文件） | PASS：仅 5 文件，见 §4 |
| contracts/、.github/、src/、docs/tasks 零 diff | PASS |
| `SupervisorApi` 三签名（probe_instance/read_crash_status/graceful_shutdown） | PASS：与 base 逐字一致（`supervisor.rs:634-645`） |
| 新依赖 | PASS：`Cargo.toml`/`Cargo.lock` 零 diff，两 crate 仍 dependency-free |
| token 泄漏 | PASS：lock 记录与日志仅含固定 reason/code/cid，`lock_cid` 仅由 instance_id 派生（`daemon.rs:91-94`） |
| stale/corrupt fail closed | PASS：见 BLOCKER-1 与 `supervisor.rs:2815-2833`  corrupt 测试 |
| AC/client 三场景不变 | PASS：`docs/tasks/tasks.yaml`、任务卡零 diff |
| D-9 hash `88665a59...3275b17` | PASS：任务卡 SHA256=该值；`TASK-EXECUTION-PLAN.yaml:3` 与 `docs/tasks/tasks.yaml:1452` 同值；SHA256SUMS 校验 OK |
| 无第二 reopen | PASS：shutdown memo + stopped publication + lock release 三重门 |

## 4. diff 文件（base..head）
- `src-tauri/crates/maestro-application/src/lib.rs`
- `src-tauri/crates/maestro-daemon/src/supervisor.rs`
- `src-tauri/desktop/src/daemon.rs`
- `src-tauri/desktop/tests/supervisor_live.rs`
- `tests/evidence/TASK-I1.1-003/IMPLEMENTATION-NOTES.md`

## 5. 只读命令与退出码

| 命令 | exit code |
|---|---:|
| `cargo fmt --check --manifest-path src-tauri/Cargo.toml`（虚拟 manifest 无 target，与首轮同） | 1 |
| `cargo fmt --all --check --manifest-path src-tauri/Cargo.toml` | 0 |
| `git diff --check 566aec..HEAD` | 0 |
| TEP jsonschema：`Draft202012Validator(task-execution-plan.schema.json).iter_errors(plan)` → 0 errors | 0 |
| `Draft202012Validator.check_schema(task-execution-plan.schema.json)` | 0 |
| `python3 tests/test_agent_orchestration_contracts.py` | 0 |
| `python3 tests/test_client_validation_contracts.py` | 0 |
| `cargo test --workspace --manifest-path src-tauri/Cargo.toml`（daemon 25 / application 10） | 0 |
| `cargo test --manifest-path src-tauri/desktop/Cargo.toml`（58 unit + 2 integration，含 tc001） | 0 |
| `cargo clippy --manifest-path src-tauri/Cargo.toml --workspace -- -D warnings` | 0 |
| `shasum -a 256 -c`（docs/ 下 003 计划条目） | 0 |

`cargo fmt --check` 的非零与首轮相同，仅为虚拟 workspace manifest 无 target 的调用形式问题；`--all` 修正后为 0，不是代码失败。

## 6. 门禁结论
G-CR：**APPROVE**。修复产生新 Head SHA，按 DOC-044 §4/§5 其余门禁须在同一 `bea36c8` 上完成；本报告未修改源码、未提交/合并。
