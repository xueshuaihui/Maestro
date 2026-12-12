# SEC3-I1.1-003 — 独立安全复核（G-SEC, third pass）

| 属性 | 值 |
|---|---|
| review_id | SEC3-I1.1-003-20261212 |
| task_id | TASK-I1.1-003 |
| worktree | `/Users/xuesh/www/Maestro-worktrees/TASK-I1.1-003` |
| reviewed_head_sha | `f029a979e5297e122f38015f02db63d71536e3be`（PR #83 head） |
| baseline | `bea36c891332f2d82ed8714343da7941ebdec11d` → head；SEC2 报告基于此基线 |
| 方法 | 只读源代码/diff/契约审查 + 重跑 Rust 测试；未修改源码、未提交、未合并 |
| 结论 | **PASS_WITH_NON_BLOCKING_RESIDUAL** |

## 1. 范围与 diff 事实

本次 head 相对基线仅改 4 个文件：`src-tauri/crates/maestro-daemon/src/supervisor.rs`、`src-tauri/desktop/src/daemon.rs`、`src-tauri/desktop/tests/supervisor_live.rs`、`tests/evidence/TASK-I1.1-003/IMPLEMENTATION-NOTES.md`。`git diff <base> <head> -- .github contracts Cargo.lock src-tauri/Cargo.toml src-tauri/desktop/Cargo.toml src-tauri/crates/maestro-daemon/Cargo.toml docs/tasks/tasks.yaml src-tauri/desktop/src/client.rs` 输出 0 字节：CI/契约/依赖清单/AC 场景/客户端零改动。工作区无已跟踪源码改动；本报告是唯一写入。

## 2. SEC2 发现逐项复核

| 原发现 | 结论 | 证据 |
|---|---|---|
| SEC2-01 HIGH：stale 恢复 rename TOCTOU | **PASS（已消除）** | 生产路径不再有 `create_new`+tombstone+`rename`：仅剩 `OpenOptions::create(true).truncate(false)` 打开稳定 inode（`supervisor.rs:594-610`），随后一次非阻塞独占 OS 锁 syscall 决定赢家（`supervisor.rs:86-109`、`supervisor.rs:111-167`、`supervisor.rs:611-629`）。`fs::rename`/`.stale-` 仅出现在注释或测试断言（`supervisor.rs:10`、`supervisor.rs:580`、`supervisor.rs:2909`、`supervisor.rs:2928`、`supervisor.rs:2949`）。四进程真实争锁仅 1 赢、3 名失败者退出码 5：`supervisor_live.rs:352-430`；`kill -9` 后 2 名 successor 仅 1 赢：`supervisor_live.rs:437-508`。 |
| SEC2-02 HIGH：release check→unlink TOCTOU | **PASS（已消除）** | 身份校验改为对持有描述符 `read_held`（`supervisor.rs:749-769`），`remove_file` 在锁仍持有时执行（`supervisor.rs:771-780`），最后 `drop(file)` 原子释放内核锁（`supervisor.rs:782-785`）；无按路径重开（refresh 亦只用持有 fd：`supervisor.rs:705-740`）。foreign 记录导致 `INSTANCE_LOCK_LOST` 且文件保留：`supervisor.rs:2862-2875`、`supervisor.rs:2956-2979`；重复 release 幂等：`supervisor.rs:755-757`、`supervisor.rs:2881-2884`。 |
| SEC2-03 MEDIUM：force restart 双进程窗口 | **PASS（已消除）** | `acquire` 在 bind/publish 前完成并在持锁后交叉检查 publication（`daemon.rs:136-150`、`daemon.rs:194-198`；`supervisor.rs:631-684`）。graceful/parent-exit 均先写 `stopped=true`，不再提前 release；锁保留到真实 `process::exit(0)`（`daemon.rs:371-375`、`daemon.rs:714-719`、`daemon.rs:429-433`）。窗口内 contender 得 `HELD`（`supervisor.rs:2902-2906`）。 |

补充确认：

- **被杀 owner 自动释放且仅一名后继获取**：live force-kill 测试验证 publication/lock 均改为真实 successor pid，另一名以退出码 5 失败，且新 owner 可 `status`/`shutdown`（`supervisor_live.rs:437-508`）。
- **cross-check 在 bind/publish 前**：`InstanceLock::acquire` 成功才进入 `TcpListener::bind`（`daemon.rs:139-150`），失败/身份不一致均 fail closed（`supervisor.rs:654-684`）。
- **unsafe FFI 窄且正当**：全仓改动中仅两个 `unsafe` 块（`supervisor.rs:97`、`supervisor.rs:146`）；传入 fd/handle 来自本结构体持有且在调用期有效的 `File`；`flock` 仅标量参数；`LockFileEx` 使用零初始化、固定布局的 `#[repr(C)] Overlapped` 与 DWORD 范围（`supervisor.rs:60-70`、`supervisor.rs:117-154`）。无裸指针写入、无生命周期外逃逸；依赖清单零 diff，未引入 crate。
- **无 token/secret 进入锁或日志**：锁记录字段固定为 schema/instance_id/pid/heartbeat（`supervisor.rs:342-354`、`supervisor.rs:393-405`）；错误 reason 为固定 token（`supervisor.rs:46-55`）；获取失败日志仅含 code/instance_id/cid（`daemon.rs:141-145`）；测试断言锁文件无 `token`（`supervisor.rs:2852-2855`）。
- **stale/corrupt fail closed**：严格 schema/字段/类型解析（`supervisor.rs:407-460`），仅空文件可视为无历史记录（`supervisor.rs:634-640`），身份不一致拒绝（`supervisor.rs:654-677`），refresh 校验失败即 `INSTANCE_LOCK_LOST`（`supervisor.rs:705-740`），corrupt 锁阻断启动（`supervisor.rs:2983-3001`）。
- **shutdown 模式与契约未变**：`ShutdownMode` 仍只 `graceful|force_after_confirmation`（`supervisor.rs:216-235`、`daemon.rs:666`）；幂等与模式拒绝测试仍通过；`client.rs` 零 diff。

## 3. 非阻断残留

- **SEC3-R1 LOW**：锁文件未显式设置 0600/ACL，权限依赖 per-user runtime dir 与 umask（`supervisor.rs:597-610`、`desktop/src/lib.rs:444-450`）。锁不含 secret，风险低；沿用 SEC2-04，不作为阻断。
- **SEC3-R2 LOW**：`read_held` 仍用无上限 `read_to_string`，JSON 深度上限 32 但字节数无界（`supervisor.rs:532-538`、`supervisor.rs:58`、`supervisor.rs:1640`）。同用户恶意膨胀锁文件可造成本地 DoS，但仅 fail-closed，不产生伪健康或双 daemon；沿用 SEC2-05。
- **SEC3-R3 INFO**：Windows `LockFileEx` 分支为 `#[cfg(windows)]`，本次在 Darwin 仅做静态/编译面审查，未运行时验证；`ERROR_IO_PENDING` 被映射为 `Contended`（`supervisor.rs:111-166`）在同步 std `File` 上不会形成双 owner，最坏是保守拒绝。无内存安全问题。

## 4. 验证命令与结果

| 命令（均在指定 worktree/相应 manifest） | 结果 |
|---|---|
| `git diff --check`（含 `bea36..f029`） | exit 0，无输出 |
| `cargo test --locked --manifest-path src-tauri/Cargo.toml -p maestro-daemon` | 25 passed, 0 failed |
| `cargo test --locked --manifest-path src-tauri/Cargo.toml --workspace` | 109 unit passed, 0 failed；doc-tests 0 |
| `cargo test --locked --manifest-path src-tauri/desktop/Cargo.toml --test supervisor_live` | 4 passed, 0 failed |
| `cargo test --locked --manifest-path src-tauri/desktop/Cargo.toml` | 58 unit + 4 integration passed, 0 failed |

未发现残留的 check-then-rename/remove 竞态或可产生双 daemon 的窗口。SEC2 三项 HIGH/MEDIUM 均已由内核仲裁锁闭合，剩余仅为既有低风险/平台验证残留。

**Verdict: PASS_WITH_NON_BLOCKING_RESIDUAL**
