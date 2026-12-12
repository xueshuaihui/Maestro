# G-E2E / OS / Host 验证报告 — TASK-I1.1-006

- 任务：Event Store、Outbox 与 Cursor 基础设施（AC-01 / AC-02 / AC-03 的 OS / Host 层证据）
- PR：#93，被验 head：`1feeadbefcd1af78eba30815867dd653ef63acc9`（`fix(i1.1-006): restore plan reclaim predicate and claim consistency`，2026-12-12 21:28:47 +0800）
- Worktree：`/Users/xuesh/www/Maestro-worktrees/TASK-I1.1-006`（验证期间未修改任何受版本控制的源码，未 commit、未 merge）
- 验证角色：Independent E2E / OS / Host Verifier（G-E2E）。**不覆盖** G-CLIENT（Tauri 窗口 / Diagnostics 页面点击）门禁，该门禁由另一 agent 负责。
- 验证日期：2026-12-12

## 结论

**Verdict: PASS**（40 项自动断言全部 PASS，0 FAIL；另行人工复核导出 SQL）。

本 host 上以真实 `maestro-desktop --daemon` 进程 + 真实 loopback JSON-RPC + 真实 SQLite 文件（`sqlite3` CLI 在应用外读取）复现了：cursor 严格递增、同 `event_id` 不产生第二行、事件与 outbox 同事务入队、lease 归属当前 `instance_id`、dispatch 只在请求 tick 发生、`SIGKILL` 后单次 reclaim 并落到终态 `dispatch_unknown`（`attempts=1`、恰一条 `outbox.dispatch.unknown`）、`limit` 服务端 50 行上限与稳定错误码、优雅关闭后无孤儿进程/无锁泄漏/`ALREADY_STOPPED`。

## 0. Host 与工具链事实（实测）

| 项 | 值 |
|---|---|
| `sw_vers` | `ProductName: macOS` / `ProductVersion: 26.6.2` / `BuildVersion: 25G83` |
| `uname -m` | `x86_64` |
| `uname -r` | `25.6.0` |
| CPU | `Intel(R) Core(TM) i7-9750H CPU @ 2.60GHz`（`sysctl -n hw.optional.arm64` 为空、`sysctl.proc_translated` 为空 → 真 Intel，非 Rosetta） |
| rustc / cargo | `1.98.1` / `1.98.1` |
| sqlite3 CLI | `/usr/bin/sqlite3`（`3.50.6`） |

## 1. 从本 head 构建真实桌面二进制，并证明其对应 `1feeadbe`

未改动 `tauri.conf.json`（`git diff --name-only -- src-tauri/desktop/tauri.conf.json` 输出为空；`git diff --stat` 为空，`git status --porcelain` 只有 4 个未跟踪的 `tests/evidence/TASK-I1.1-006/*` 目录）。

```console
$ cargo clean -p maestro-desktop --manifest-path src-tauri/desktop/Cargo.toml
exit 0
$ /usr/bin/time -p cargo build --manifest-path src-tauri/desktop/Cargo.toml --bin maestro-desktop
   Compiling maestro-desktop v0.1.0 (/Users/.../TASK-I1.1-006/src-tauri/desktop)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 17.40s
real 17.49   build_exit=0
```

（说明：首次未加 `cargo clean -p` 的 `cargo build` 为 0.42 s 的缓存命中，未重新链接，故不作为“本次构建”证据；上表是强制重编该 crate 的真实构建，退出码 0。）

构建产物中嵌入的身份（`build.rs` 由 `git rev-parse HEAD` 注入 `MAESTRO_COMMIT` / `MAESTRO_BUILD_ID`）：

| 项 | 值 |
|---|---|
| 文件 | `src-tauri/desktop/target/debug/maestro-desktop`（37,060,480 B，mtime 22:00） |
| 架构 | `Mach-O 64-bit executable x86_64` |
| SHA-256 | `758b63fb2058584511d8086d685581a0a99f4b54c08c02473fabf9d050062b8f` |
| 嵌入 commit | `1feeadbefcd1af78eba30815867dd653ef63acc9`（`strings -a … \| grep -o "1feeadb[a-z0-9]*"` → 该 40 位串 + `b1d5356-1feeadb`） |
| 嵌入 build id | `b1d5356-1feeadb`（格式 `<epoch-hex>-<short_commit>`，short 与 head 前 7 位一致） |
| 嵌入 contract / pkg version | `1.6.0` / `0.1.0` |
| `git rev-parse HEAD` | `1feeadbefcd1af78eba30815867dd653ef63acc9`（一致） |

## 2. Event cursor 单调 + 每次健康跃迁恰一行 + 同 event_id 去重

驱动方式：真实 `--daemon` 进程（`--runtime-dir /tmp/…/runtime --db-dir /tmp/… --parent-pid <driver>`），真实 `db.migrate`（`state=MIGRATED`，`schema_version=1.4.0`，`applied=3 waived=1`）后再取 `system.getStatus`。DB 读取全部用应用外的 `/usr/bin/sqlite3`。

| 观察 | 实测 | 判定 |
|---|---|---|
| 首次观测 | `last_append.outcome=inserted`，`event_id=evt-ad3ebd16…d8007e9`，`cursor=1`，`event_cursor=1` | PASS |
| 重复同观测（同实例、同前后态） | `outcome=duplicate`，返回**同一** `event_id` 与 `cursor=1`；DB 中 `events=1`、`outbox=1` | PASS |
| 4 s 空转（4 个 heartbeat，`heartbeat_seq 0→4`，进程存活） | 事件/outbox/cursor 完全不变（`events=1, max_cursor=1`） | PASS |
| 全量迁移计数（整轮） | `RUNNING->STOPPED=22`、`STOPPED->RUNNING=21`、`RUNNING->RUNNING=2`；`SELECT event_id … HAVING COUNT(*)>1` → `dup_groups=0` | PASS |
| `events.event_id UNIQUE` 在 DB 层真的拒绝重复 | 对 DB 副本执行同 `event_id` 插入：`sqlite3` 退出码 **19**，`Error: stepping, UNIQUE constraint failed: events.event_id`；`pragma_index_list` 中 `sqlite_autoindex_events_1 unique=1` | PASS |
| cursor 严格递增（应用外分页复核） | 66 条事件分 3 页取完，`cursor` 严格递增、无重复；`max_cursor=69`（AUTOINCREMENT 有空洞属正常，无回退） | PASS |

## 3. Outbox：同事务入队、lease 归属当前实例、dispatch 只在请求 tick

| 观察 | 实测 | 判定 |
|---|---|---|
| 入队行携带当前 `instance_id` 与租约到期 | `state=processing`、`attempts=0`、`lease_owner=inst-17fb3-881211c8bb352c48`（= 该进程自己的 `instance_id`）、`lease_expires_at=2026-12-12T14:12:22Z`（now+600 s） | PASS |
| 事件与其 outbox 行同一事务提交 | 应用外只读快照轮询 432 次，`health_events` 与 `health_outbox` 计数**零**次不一致（最终 44=44）；轮询期间共发生 20 代真实重启的提交 | PASS |
| 无请求则不动（无后台计时器） | 首次入队后 4 s 零请求：outbox 行仍 `processing/attempts=0`，DB 无任何变化 | PASS |
| 单个请求 tick 只推进一步 | 重启后 3 s 零请求：行仅被回收到 `pending`（`attempts=0`、`lease_owner=NULL`），`unknown_events=0`；随后**一次** `system.getStatus`：该行 `pending → dispatch_unknown`、`attempts=1`、租约清空；同 tick 只结算这一行，另一行 `O2` 仍 `processing` | PASS |

`dispatch_unknown` 与事件严格 1:1：`outbox` 中 `state='dispatch_unknown'` 22 行、`SUM(attempts)=22`；`events` 中 `outbox.dispatch.unknown` 22 条、`COUNT(DISTINCT json_extract(payload_json,'$.outbox_id'))=22`。`outbox` 45 行 / 45 个不同 `idempotency_key`。

## 4. 真实重启恢复（SIGKILL → 新 daemon）

1. 首个 daemon（pid 98227，`instance_id=inst-17fb3-881211c8bb352c48`）留下 `processing/attempts=0` 且属主为该实例的 outbox 行；`kill -9` 后 `ps -p 98227` 为空（退出信号 -9）。DB 快照：该行仍 `processing/attempts=0`，`unknown_events=0`。
2. 异常退出后内核已释放实例锁：应用外 `flock(LOCK_EX|LOCK_NB)` 打开 `runtime/daemon.lock` **成功**（无锁泄漏、无需清理）。
3. 新 daemon（`inst-17fee-f7813fd13d63409`）启动日志恰一条：
   `command=outbox.recovery outcome=ok reclaimed=1 instance_id=inst-17fee-… log_schema=maestro.log/1.6.0`
4. 启动后零请求 3 s：该行 `state=pending, attempts=0, lease_owner=NULL`，`unknown_events=0` → 回收发生、但**没有**任何后台投递。
5. 一次请求 tick 后（DB 实测）：`state=dispatch_unknown`、`attempts=1`、`lease_owner=NULL`、`last_error=action_not_registered`；同时恰一条 `outbox.dispatch.unknown` 事件（`cursor=4`，payload `outbox_id` 即该行、`reason=action_not_registered`）。
6. 后续两次 tick（第 2、3 次请求）：该行 `state/attempts` 逐字段完全不变，`outbox.dispatch.unknown` 计数仍为 1 → 无盲目重发、无二次终止。

判定：**PASS**（“恰好一次回收”由 DB 侧单行、单次 `attempts` 自增、单条 unknown 事件三方交叉印证；`reclaimed=1` 为进程自报日志，仅作为辅证）。

## 5. 有界性与稳定错误码

事件由 20 代真实 daemon 重启自然累积（每代 1 次 `getStatus` + 1 次真实 `system.shutdown`），共 66 条（分页时刻）。

| 请求 | 实测 | 判定 |
|---|---|---|
| `{"after_cursor":0,"limit":1000}` | 返回 **50** 条，`next_cursor=53` = 末行 `cursor`，`cursor` 严格递增 | PASS |
| 逐页 `limit=50` | 3 页取完 66 条，无缺口/重复，末页 `next_cursor` = 全表 `max_cursor` | PASS |
| 空页 | `next_cursor` 回显 `after_cursor`（69） | PASS |
| `limit=0` / `-1` / `1001` | `IPC_INVALID_ARGUMENT`，`retryable=false`，`message="limit must be 1..=1000"` | PASS |
| `after_cursor=-1` | `IPC_INVALID_ARGUMENT`，`message="after_cursor must be >= 0"` | PASS |
| 多余字段 `foo` | `IPC_INVALID_ARGUMENT`，`message="EventReplay has an undeclared field: foo"` | PASS |
| 缺 `limit` / 缺 `after_cursor` | `IPC_INVALID_ARGUMENT`，`message="event.replay requires an integer limit"` / `…after_cursor` | PASS |

错误码在 7 个负向用例上完全一致（`code` + `retryable` 稳定，仅 `message` 区分原因）。

## 6. 优雅关闭 / 无孤儿 / 无锁泄漏 / ALREADY_STOPPED

`system.shutdown` 的 `ALREADY_STOPPED` 是 **Supervisor 层**（`maestro-daemon::supervisor::RealDaemonSupervisor`，即桌面 bridge 编译所用的同一类型）的判定，daemon 本身只会回 `STOPPED`/`SHUTDOWN_ACCEPTED`。因此用仓库外的探针程序直接调用该**生产代码**两遍（探针源码在 `/tmp/maestro-shutdown-probe`，未进入仓库）：

```console
$ shutdown-probe <runtime-dir> live
FIRST state=STOPPED message=daemon stopped by system.shutdown correlation_id=cid-e2e-shutdown-live-0001
SECOND state=ALREADY_STOPPED message=daemon is not running (shutdown_completed) correlation_id=cid-e2e-shutdown-live-0002
```

| 观察 | 实测 | 判定 |
|---|---|---|
| 进程真的退出 | `wait()` → exit code **0**；`ps -p 98385` 为空 | PASS |
| 发布文件置为 stopped | `daemon.json`：`stopped=true`，`last_idempotency_key=cid-e2e-shutdown-live-0001` | PASS |
| 端口不再监听 | `connect 127.0.0.1:54024` → `ConnectionRefusedError` | PASS |
| 无实例锁泄漏 | 应用外 `flock` 成功取到 `runtime/daemon.lock` | PASS |
| 退出后再关闭仍幂等 | 探针再跑一次：两次调用都 `ALREADY_STOPPED`（无第二次退出副作用） | PASS |
| 无孤儿进程 | `ps -Ao pid,ppid,command \| grep -F "maestro-desktop --daemon"` 无输出 | PASS |
| 运行目录干净 | 仅 `daemon.json`、`daemon.lock`（无 `.tmp` 残留） | PASS |

## 7. 残余与诚实边界（non-blocking）

1. **GUI 未启动**：本报告的 G-E2E 不含 Tauri 窗口/Diagnostics 点击路径，G-CLIENT 门禁仍由另一 agent 负责；本报告不替代它。
2. **仅 macOS 26.6.2 / x86_64（Intel i7-9750H）一台主机**：未覆盖 Windows、未覆盖 macOS arm64。另注：`tests/evidence/TASK-I1.1-006/IMPLEMENTATION-NOTES.md` 多处把本轮真实运行环境写成 “macOS arm64”，与本机实测 `uname -m=x86_64`（非 Rosetta）不符——**文档准确性偏差，非行为缺陷**，建议回写给实现者更正。
3. **`reclaimed=1`** 是进程自报日志，OS/DB 侧证据是：单行、`attempts` 仅自增一次、恰一条 unknown 事件、后续 tick 不变。
4. **每 tick 只结算一行**是冻结设计：优雅关闭会留下 2 条 `processing` 行，后继实例需要 ≥2 个请求 tick 才能全部终结；本轮结束时 DB 内有 21 条 `pending` 属正常积压（未被隐藏，也未泄漏到进程/锁）。
5. **同事务的证据形式**是“432 次应用外只读快照从未观察到单边计数”，属“无撕裂状态”的观察证据；机制层面是 `EventRepository::append_with_outbox → append_in + enqueue_in` 单事务（代码事实，非本报告断言）。
6. 会话级 `ALREADY_STOPPED` 由仓库外探针驱动生产 Supervisor 得到，探针未提交；若验收要求“只能从 GUI 触发”，请以 G-CLIENT 报告为准。

## 8. 复现与产物

```console
# 1) 构建（不改 tauri.conf.json）
cargo clean -p maestro-desktop --manifest-path src-tauri/desktop/Cargo.toml          # exit 0
cargo build --manifest-path src-tauri/desktop/Cargo.toml --bin maestro-desktop       # exit 0
strings -a src-tauri/desktop/target/debug/maestro-desktop | grep -o "1feeadb[a-z0-9]*"

# 2) 端到端（真实 daemon + sqlite3 外部读取；运行数据在 /tmp/maestro-e2e-006/<run>）
python3 tests/evidence/TASK-I1.1-006/e2e/drive_e2e.py                                # exit 0，40 checks / 0 FAIL
```

产物（均在本目录，`.py`/`.json`/`.log`/`.db` 后缀，无无扩展名二进制）：

| 文件 | 说明 |
|---|---|
| `drive_e2e.py` | 本轮使用的驱动器（真实进程/RPC/sqlite3），可重跑 |
| `results.json` | 40 条断言的逐条 verdict + 实测值 + 23 个 daemon 实例日志（已把临时 one-shot token 字段替换为 `<redacted:16-hex-one-shot>`） |
| `daemon-d1.log` / `daemon-d2.log` / `daemon-live.log` | SIGKILL 前、重启后、最终实例的原始 stdout（含 `outbox.recovery reclaimed=…`、每次 append 的 `outcome=`、`dispatch_unknown` 行） |
| `unique-check.db` | 用于 `D.6` 的 DB 副本（插入重复 `event_id` 被 UNIQUE 拒绝，退出码 19） |

运行数据目录（不入库）：`/tmp/maestro-e2e-006/20261212T140222Z/`（`maestro.db` + `runtime/daemon.json`、`daemon.lock`）。
