# REVIEW-CR3-I1.1-003 — G-CR 独立代码评审（最终轮）

| 属性 | 值 |
|---|---|
| review_id | `REVIEW-CR3-I1.1-003-20261212` |
| task_id | `TASK-I1.1-003` |
| worktree | `/Users/xuesh/www/Maestro-worktrees/TASK-I1.1-003` |
| reviewed_head_sha | `f029a979e5297e122f38015f02db63d71536e3be` |
| base_sha | `566aec591ac5924bc474b3801c453090100da59b` |
| delta reviewed | `bea36c891332f2d82ed8714343da7941ebdec11d..f029a979e5297e122f38015f02db63d71536e3be`（kernel advisory `InstanceLock` FFI fix） |
| reviewer | Independent Code Reviewer (G-CR) |
| verdict | **APPROVE** |
| severity | **NONE** — 无 BLOCKER / MAJOR / MINOR / NIT 要求修改 |

本轮只做只读 diff/契约/证据审查；未修改源码、未提交、未合并。本报告是唯一新写入文件。

## 1. 结论

最终 head 完整 diff 相对 base 仍严格落在当前授权写范围：两个 crate（`maestro-daemon`、`maestro-application`）、`daemon.rs`、`supervisor_live.rs` 与 `tests/evidence/TASK-I1.1-003/`。此前 CR1 的 BLOCKER-1/MAJOR-2/NIT-3 以及 SEC2 的 HIGH/MEDIUM 项均已由内核仲裁 advisory lock 方案闭合；`unsafe` 仅两个 FFI 调用点，范围窄且有理由；无 token 泄漏，stale/corrupt 均 fail closed；两进程、四 contender、kill-9 successor 测试均存在；TC 映射、D-9 hash、AC 与三条客户端场景均未退化。判 **APPROVE**。

## 2. Diff 与范围

`git diff --name-status base..head` 仅含 5 个 tracked 文件：

- `src-tauri/crates/maestro-application/src/lib.rs`
- `src-tauri/crates/maestro-daemon/src/supervisor.rs`
- `src-tauri/desktop/src/daemon.rs`
- `src-tauri/desktop/tests/supervisor_live.rs`
- `tests/evidence/TASK-I1.1-003/IMPLEMENTATION-NOTES.md`

工作区其它未跟踪内容均在 `tests/evidence/TASK-I1.1-003/` 下。`bea36c8..f029a97` 增量仅 `supervisor.rs`、`daemon.rs`、`supervisor_live.rs`、`IMPLEMENTATION-NOTES.md`，即 SEC2 修复的最小增量。

零差异校验：`src-tauri/desktop/src/client.rs` 零 diff；`contracts/`、`.github/`、`src/`、`docs/tasks/`、`migrations/`、`*Cargo.toml`、`*Cargo.lock` 均零 diff（对应 `git diff --quiet` exit 0）。未改契约版本、未新增 command/event/schema/migration。

## 3. 前轮发现闭合情况

| 前轮发现 | 结论 | 依据 |
|---|---|---|
| CR1 BLOCKER-1：无跨进程锁、可双 daemon | RESOLVED | `supervisor.rs:42-44,348-368,583-699` 固定 `daemon.lock` 与 OS advisory lock；`daemon.rs:139` 在 `TcpListener::bind`（`:150`）和 publish 前 acquire，失败退出码 5；`:202,319` 仅成功后 refresh。两真实进程测试 `supervisor_live.rs:226`、四 contender `:352`、kill-9 successor `:437`。 |
| CR1 MAJOR-2：TC 映射不完整 | RESOLVED | `IMPLEMENTATION-NOTES.md:61-75` 逐项映射；测试见 `supervisor.rs:1986,2087,2845,2889,2984`、`maestro-application/src/lib.rs:296,321`、`supervisor_live.rs:86,226,352,437`。TC-105 明确由 G-CLIENT 持有，未冒充结果。 |
| CR1 NIT-3：017 旧注释 | RESOLVED | `supervisor.rs:1-22`、`daemon.rs:5-10` 已描述 003 锁所有权。 |
| SEC2-01 HIGH：stale 恢复 rename TOCTOU | RESOLVED | 生产路径无 tombstone/rename；`supervisor.rs:597-629` 打开稳定 inode，`os_lock::try_lock` 一次 syscall 仲裁；`supervisor.rs:2889-2980`、live 四 contender/kill-9 测试覆盖。 |
| SEC2-02 HIGH：release check→unlink TOCTOU | RESOLVED | `supervisor.rs:532-539,705-786` 只用持有 fd 读写，`release` 在锁仍持有时按 `instance_id`+`pid` 校验，drop `File` 原子释放；foreign 记录保留文件，重复 release 幂等。 |
| SEC2-03 MEDIUM：force 重启双进程窗口 | RESOLVED | `daemon.rs:367-375,711-719` 先写 stopped publication 并保留锁直到真实 `process::exit(0)`；`supervisor.rs:654-684` 持锁后交叉校验 publication，身份不一致 fail closed。 |
| SEC2-04/05/06/07 LOW/INFO 残留 | 非阻断沿用 | 锁文件权限依赖 per-user runtime dir/umask（`supervisor.rs:597-610`）、`read_to_string` 无字节上限（`:532-538`）、历史错误文案约束（`:1188-1202`）、未来时间戳保守 fail-closed（`:479-481`）；未在最终增量中放宽，也不产生伪健康或双 owner。 |

## 4. 强制核验

- **SupervisorApi 签名**：`supervisor.rs:803-813` 与 base 的 `probe_instance/read_crash_status/graceful_shutdown` 三个签名逐字一致。
- **依赖**：两 crate `Cargo.toml:10` `[dependencies]` 为空；无新 registry crate。
- **unsafe FFI**：仅 `supervisor.rs:97`（Unix `flock`）与 `:146`（Windows `LockFileEx`）两处。fd/handle 来自本结构体持有且调用期有效的 `File`；`flock` 仅整数参数，`LockFileEx` 使用零初始化固定布局 `#[repr(C)] Overlapped`（`:117-154`）；理由见 `:60-70,88-108,113-166`。范围窄且正当。
- **token 泄漏**：锁记录仅 schema/instance_id/pid/heartbeat（`:348-354,393-405`）；publication token 只用于出站帧（`:1042-1044,1079-1085`）；锁日志仅 code/cid/instance_id（`daemon.rs:93-94,141-145,202-206,320`），测试断言锁文件无 token（`supervisor.rs:2852-2855`）。
- **stale/corrupt fail closed**：严格解析（`:407-477,532-539`）；acquire 跨源不一致拒绝（`:654-684`）；refresh/release foreign 记录拒绝（`:705-786`）；corrupt 测试 `:2984-3001`。
- **测试与 TC**：TC-025/034/042/105/106/109 映射完整；两进程与 4-contender 真实测试存在且断言 winner/publication/owner/loser exit code/锁清理。
- **D-9 hash**：任务卡实算 SHA256 = `88665a5961db90b800bda4728f7a392f5cd0f3bebea02926dad9018343275b17`，与 `TASK-EXECUTION-PLAN.yaml:3`、`tasks.yaml:1452`、`SHA256SUMS.txt:676` 一致；相关 `SHA256SUMS` 4 条校验 exit 0。
- **AC/客户端场景**：`docs/tasks/cards/TASK-I1.1-003.md:24-40` 与冻结 `client_validation` 三场景零 diff；本轮未改写 AC、GUI steps、expected/failure/cleanup。QA2/E2E 旧报告仍引用 `bea36c8`，本 G-CR 未将其作为最终 head 的客户端证据使用。

## 5. 只读命令与退出码

| 命令 | exit code |
|---|---:|
| `cargo fmt --all --check --manifest-path src-tauri/Cargo.toml` | 0 |
| `git diff --check 566aec5..f029a97` | 0 |
| TEP jsonschema：`Draft202012Validator.check_schema` + `iter_errors(plan)` | 0（`SCHEMA_ERRORS=0`） |
| `shasum -a 256 -c`（003 相关 4 条） | 0 |
| `git diff --quiet ... -- src-tauri/desktop/src/client.rs` | 0（零 diff） |
| `git diff --quiet ... -- contracts .github src docs/tasks migrations` | 0（零 diff） |
| `git diff --quiet ... -- '*Cargo.toml' '*Cargo.lock'` | 0（零 diff） |

## 6. 门禁结论

G-CR：**APPROVE**。无要求修改的 finding（severity NONE）；SEC3 的非阻断残留未构成新回归。其它闸门须按 DOC-044 在最终 head `f029a97` 上分别绑定并重跑；本报告不代替 G-CLIENT/G-E2E/G-AUTO/G-INT 的最终证据。
