# PCR-I1.1-015-003 — 最小真实 Daemon 的生命周期、存活判定与幂等（D1 登记）

| 字段 | 记录 |
|---|---|
| PCR ID | `PCR-I1.1-015-003` |
| 任务 | `TASK-I1.1-015` |
| 决策级别 | **D1（实现细节，Architect 决定并登记）** |
| 提出 | Architect（DoR 检查：I0.1 范式的 `kill(pid,0)` 在 Windows 无对应语义，必须给出等价替代） |
| 审批 | 无需人工审批；在 `docs/24`、`docs/04` 约束内决定，随卡片与计划一并冻结 |
| 状态 | `APPLIED` |

## 1. 三条必须落定的语义

| 语义 | 决定 | 理由 |
|---|---|---|
| 父进程消失后 Daemon 自退 | **stdin EOF 检测**：Desktop 以 `Stdio::piped()` 启动 Daemon 并持有写端；Daemon 阻塞读 stdin，读到 EOF 即退出 | I0.1 用的是 Unix `kill(pid,0)`，Windows 无该调用的等价 std 能力（`OpenProcess` 需第三方 crate）。stdin 管道关闭由操作系统在父进程死亡时保证发生，零依赖且跨平台 |
| 存活判定 | **心跳文件新鲜度 + TCP 探活双判据**：`now - updated_at_ms ≤ 3000` **且** 一次 `system.getStatus` 在 800ms 内返回 | 单靠文件会被「进程已死但文件还新」骗过（stale healthy）；单靠连接会漏掉「进程活着但卡死」。两条同时成立才算 `RUNNING` |
| 关闭幂等 | 契约 `system.shutdown` 要求 `idempotency_key`；Daemon 把 `last_idempotency_key` 写进 runtime 文件，同 key 重复调用返回**同一结果**且不再触发第二次退出；已退出后再次调用返回 `state=ALREADY_STOPPED` | 卡片 Failure Cases 明确「重复命令不得重复产生副作用」；`OperationResult.state` 是自由字符串，`ALREADY_STOPPED` 是真实状态而非编造 |

## 2. 进程与文件契约

- **spawn 形态**：`<同一个 exe> --daemon --runtime-dir <dir> --parent-pid <pid> --session-id <sid>`。
  Desktop 以 `Stdio::piped()` 持写端（用于父亡自退），stdout/stderr 继承以便与客户端 stdout 日志对账。
- **runtime 目录**：Tauri `app_local_data_dir()` 下的 `runtime/`（Windows：
  `%LOCALAPPDATA%\<identifier>\runtime\`）。目录与文件权限沿用系统默认，不额外提权。
- **runtime 文件 `daemon.json`**（原子写：先写 `daemon.json.tmp` 再 `rename`）：
  `schema`、`instance_id`、`pid`、`parent_pid`、`session_id`、`port`、`token`、`started_at`、
  `heartbeat_seq`、`heartbeat_at`、`updated_at_ms`、`last_idempotency_key`、`stopped`。
  崩溃或半写只会留下 `daemon.json.tmp`，读取方**只认 `daemon.json`**，读到坏 JSON 视为「无 Daemon」并 fail closed。
- **心跳**：每 **1000ms** 重写一次，`heartbeat_seq` 单调 +1；`stopped=true` 在优雅退出前写入。
- **UI 轮询**：Diagnostics 页可见时每 **1500ms** 静默探活一次（不进入 loading 态）；显式刷新仍走既有
  `STATUS_PENDING → STATUS_SUCCESS` 与 `MIN_LOADING_VISIBLE_MS=400`。

## 3. `daemon_state` 与 `reason` 的判定表

| 观测 | `daemon_state` | `reason` |
|---|---|---|
| runtime 文件不存在 | `DISCONNECTED` | `no_runtime_file` |
| runtime 文件存在但 JSON 损坏 | `DISCONNECTED` | `runtime_file_corrupt` |
| 心跳新鲜（≤3000ms）且 TCP 返回成功 | `RUNNING` | `ok` |
| 心跳新鲜但连接被拒或探活超时 800ms | `DISCONNECTED` | `connect_refused` / `probe_timeout` |
| 心跳过期（>3000ms） | `DISCONNECTED` | `heartbeat_stale` |
| `stopped=true` | `STOPPED` | `shutdown_completed` |
| spawn 失败或 spawn 后 5s 内无 runtime 文件 | `DISCONNECTED` | `spawn_failed` / `spawn_no_response` |

**无 stale healthy 的硬约束**：`RUNNING` 只在「本次探活真的成功」时出现；
`lastStatus` 里缓存的历史状态不得在探活失败时沿用。状态机侧由 `HEALTH_UPDATED` 事件强制
`RUNNING → DISCONNECTED` 翻转，测试须断言 `DISCONNECTED` 下永不渲染 `Ready`。

## 4. attach-or-spawn（本任务的边界，与 003 的分工）

- 启动时：读 runtime 文件 → 若心跳新鲜且探活成功，**attach**（不 spawn 第二个）；否则 spawn 新的。
- **不做单实例锁**：并发启动两个客户端的竞态、崩溃后的僵尸回收、退避重启等 supervisor 语义
  **属 `TASK-I1.1-003`**。本任务只保证「至少有一个真实 Daemon 且状态可观测」，并在 `result.json`
  的 `known_limitations` 里写明该边界。
- 提供 `Start / Reconnect Daemon` 入口：清理过期 runtime 文件后重新 spawn，用于 AC-02 的恢复路径。

## 5. 日志与隐私

Daemon 与 Desktop 各写一行 stdout 结构化日志，字段固定：
`[maestro-daemon] command=system.getStatus outcome=ok correlation_id=<cid> instance_id=… heartbeat_seq=… state=RUNNING`
与 `[maestro-desktop] command=system.shutdown outcome=ok correlation_id=<cid> daemon_state=STOPPED`。
禁止写入 token、用户路径以外的隐私内容与任何推理文本。AC-03 的对账即「UI 显示的 cid == Desktop 日志的 cid == Daemon 日志的 cid」。
