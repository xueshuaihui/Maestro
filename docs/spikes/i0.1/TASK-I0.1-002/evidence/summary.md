# TASK-I0.1-002 — Daemon IPC 传输与鉴权 Spike 证据摘要

| 字段 | 值 |
|---|---|
| 任务 | TASK-I0.1-002 Daemon IPC 传输与鉴权 Spike |
| 迭代 | I0.1（active） |
| 机器 alias | `dev-machine-b` |
| 分支 | `agent/TASK-I0.1-002/bootstrap-dev-machine-b-c405a49d` |
| 基线 Commit | `b2634f302cad37a5b86266dc84d737ebc02f6950` |
| 实测时间（UTC） | 2026-12-03T16:16:26Z |
| 实测 OS | macOS 26.6.2（build 25G83），x86_64，Intel i7-9750H / 16 GB |
| 总体状态 | **PASS（仅限 macOS 实测范围）** |
| 未测范围 | Windows 11（本迭代声明的首发 OS）、跨 UID 进程、token 轮换 |

## 1. 问题

V1.0 的 Daemon 需要在本机暴露一个 IPC 端点，同时满足 NFR-SEC-001（仅本机用户可访问）与 NFR-PERF-002（简单本地查询 p95 < 200 ms）。在正式 Monorepo 建立之前（I0.1 不做生产实现），需要用最小可运行程序回答三个问题：

1. UDS / Named Pipe / loopback 三种候选里，哪一种能让**内核**证明调用方身份，而不是仅依赖应用层 token？
2. 短期 token 能否在真实进程边界上拒绝非授权调用，包括缺失、错误和过期三种状态？
3. `after_cursor` 事件补拉与断线重连能否做到不丢、不重？

## 2. 方法

- 实现 `maestro-ipc-spike`（Rust，依赖仅 serde / serde_json / libc），包含 UDS 与 loopback 监听、握手鉴权、5 个契约命令、事件流与 NDJSON 帧。
- 所有拒绝路径都由**真实守护进程 + 真实 socket** 产生；跨进程用例由 `tests/e2e_process.rs` 启动独立 PID 的 `ipc-spike serve` 进程，再用第二个进程执行 `ipc-spike probe`。
- 线格式一致性由 **Python** 脚本独立校验（`tools/validate_wire_contract.py`），直接对照 `contracts/ipc.schema.json` 1.4.0，避免只用 Rust 侧自证。
- 时延用 release 构建、单条已鉴权连接、串行 `system.getVersion` 往返，2000 次采样（预热 200 次）。

## 3. 结果

### 3.1 任务卡测试命令

| 命令 | 退出码 | 结果 |
|---|---|---|
| `cargo test --manifest-path spikes/i0.1/TASK-I0.1-002/Cargo.toml` | 0 | PASS，48 通过 / 0 失败（26 单元 + 3 跨进程 + 10 鉴权 + 4 TC-024 + 5 TC-036） |
| `cargo clippy --manifest-path spikes/i0.1/TASK-I0.1-002/Cargo.toml --all-targets -- -D warnings` | 0 | PASS，无告警 |

原始输出：`evidence/raw/cargo-test.log`、`evidence/raw/cargo-clippy.log`。

### 3.2 鉴权（NFR-SEC-001）

| 场景 | 结果 | 证据 |
|---|---|---|
| UDS 内核返回 peer uid/gid | PASS | `src/transport/mod.rs` 单元测试，`getpeereid` 返回 501 |
| peer uid 与守护进程允许的 uid 不一致 | PASS（`FORBIDDEN_PEER`） | `tests/ipc_auth.rs::peer_uid_mismatch_is_forbidden` |
| 无 token | PASS（`UNAUTHENTICATED`） | 跨进程探针，退出码 3 |
| 错误 token | PASS（`UNAUTHENTICATED`） | 跨进程探针，退出码 3 |
| 过期 token（守护进程 TTL=0） | PASS（`TOKEN_EXPIRED`） | 跨进程探针，退出码 3 |
| 首帧不是握手（直接发命令） | PASS（`UNAUTHENTICATED` 并关闭连接） | `tests/ipc_auth.rs::command_before_handshake_is_rejected` |
| 握手后失败连接不可继续调用 | PASS | `wrong_token_is_rejected_and_connection_is_closed` |
| socket 文件 0600 / 运行目录 0700 | PASS | `socket_and_runtime_dir_permissions_are_private` |
| 握手文件权限被放宽到 0644 | PASS（读取即拒绝） | `handshake_file_with_loose_permissions_is_refused` |
| **跨 UID 进程被拒绝** | **BLOCKED** | 无 sudo、无第二本机账号，无法构造 |

`evidence/raw/auth-transcript.txt` 是真实终端记录：`none` / `wrong` / 过期三种情形均退出码 3，`ok` 退出码 0。

### 3.3 TC-024 事件补拉

| 场景 | 结果 |
|---|---|
| 从 `after_cursor=0` 订阅拿到全部历史事件，cursor 严格递增且不重复 | PASS |
| 断线 → 追加 2 条事件 → 用最后 cursor 重连：只收到新的 2 条，`event_id` 不重复 | PASS |
| 分页 `event.replay`：limit=4，`next_cursor` 依次推进 4 → 8 → 10 | PASS |
| 同一窗口重复 replay 返回相同 `event_id`（供消费方去重） | PASS |
| 按 `event_types` 过滤订阅 | PASS |

### 3.4 TC-036 路径穿越

| 输入 | 结果 |
|---|---|
| `../evil.sock`、`sub/../../evil.sock`、`./sock` | 拒绝（Traversal），且运行目录外**没有**生成 socket 文件 |
| `/tmp/evil.sock`、`\\server\share\evil.sock`、`C:\Windows\evil.sock` | 拒绝（AbsoluteOrUnc） |
| 运行目录下 `link -> /outside`，请求 `link/evil.sock` | 拒绝（SymlinkedAncestor），链接后方无文件生成 |
| 套接字路径长度达到 `sun_path` 上限（macOS 104 字节） | 拒绝并给出明确提示，而不是含糊的 bind 失败 |
| 正常相对名 `maestro-ipc.sock` | 接受，并落在运行目录内 |

### 3.5 时延（release，2000 采样）

| 传输 | p50 | p95 | p99 | mean | max |
|---|---|---|---|---|---|
| UDS | 21.02 µs | 38.16 µs | 71.71 µs | 62.88 µs | 29.92 ms（单次调度抖动） |
| loopback | 36.37 µs | 57.26 µs | 89.46 µs | 39.62 µs | 159.77 µs |

两者都远低于 NFR-PERF-002 的 200 ms p95 预算（约三个数量级）。UDS 的 p50/p95 明显更低。

**连接+鉴权**：UDS p50 5832.83 µs、loopback p50 5873.47 µs。这个数字**不能**用来比较传输：accept 循环为支持优雅退出采用了 5 ms 非阻塞轮询，新建连接最多等待一个轮询周期，测到的是调度开销而不是传输开销。

### 3.6 线格式契约一致性

Python 校验器对运行中的守护进程抓取 12 帧并逐条校验，0 失败：`CommandEnvelope`、`SuccessResponse`（3）、`VersionInfo`、`SystemStatus`、`EventPage`、`Subscription`、`EventEnvelope`、`ErrorResponse`。见 `evidence/wire-contract.json`。

## 4. 发现

1. **macOS 的 `accept()` 继承监听套接字的 `O_NONBLOCK`**（BSD 语义），导致已接受连接上的读立即返回 EAGAIN。Spike 最初因此出现"鉴权成功后立刻断连"，修复方式是在 accept 后显式 `set_nonblocking(false)`。这是落地时必须在网关层固化的一条实现约束。
2. **UNIX socket 路径长度是硬上限**（macOS 104 字节含 NUL）。用户 profile 路径较深时默认运行目录可能直接不可用，需要短路径策略（如 `$TMPDIR` 短名或 `~/Library/Application Support` 之外的短基址）。
3. **loopback 无法证明调用方身份**：TCP 在回环上不携带 peer credential，token 成为唯一门禁。仅靠 token 不满足 NFR-SEC-001 的"仅本机用户可访问"。
4. 契约存在 5 处缺口（鉴权命令、帧格式、事件通知包装、错误码词表、parse error 的 `id` 取值），详见 `evidence/result.json` 的 `contract_observations`。Spike 只记录，未修改共享契约。
5. **文档基线门禁与构建产物冲突**：`tests/test_doc_encoding.py` 会遍历 `docs/` 下所有文件且不跳过构建输出，因此只要在树内跑过 `cargo build/test`，该门禁就会因为 `target/` 下的 `.rlib` 非 UTF-8 而失败。本次实测顺序是：先按任务卡原样执行两条命令（退出码 0），再 `cargo clean`，随后五条文档基线测试全部通过（284 文件）。`target/` 已被 `.gitignore` 排除，提交树不受影响；建议迭代负责人让该测试跳过 `target/`，或在 I0.1 期间要求 `CARGO_TARGET_DIR` 指向文档树之外。

## 5. 结论与建议

- **首发传输选择：UDS 为主，loopback 为显式回退**。理由：只有 UDS 能让内核证明调用方 uid；实测 RPC 更快；不额外开放 TCP 监听端口。回退仅在 UDS 端点无法创建时启用，且必须接受"token 是唯一门禁"的安全降级并记录。
- 该建议状态为 **CONDITIONAL_PENDING_WINDOWS_MEASUREMENT**：Windows 11 上 Named Pipe 与 AF_UNIX 的可用性本机无法验证，不得凭本次 macOS 数据推断。
- 鉴权模型建议：守护进程启动时生成 256-bit 随机 token，TTL 120 s，仅通过 0700 目录下的 0600 握手文件发布；连接首帧必须是鉴权帧；失败即关闭，不留半开会话。
- 需要 ADR：传输选择、鉴权模型、端点路径策略、运行目录长度预算、客户端 cursor 恢复语义。

## 6. 限制（不得外推）

1. 全部结果为 macOS 26.6.2 x86_64；Windows 11 为 **NOT_TESTED**。
2. Windows Named Pipe 在本 OS 为 **UNSUPPORTED**，未实现，也未测。
3. 跨 UID 拒绝为 **BLOCKED**（无 sudo / 第二账号）；peer 凭证判定本身已用真实内核凭证 + 策略注入覆盖。
4. 基准的客户端与守护进程同进程，只用于传输往返对比，不是跨进程测量。
5. 连接+鉴权时延含 5 ms 轮询，不可作为传输对比。
6. 事件日志在内存中且上限 4096 条；持久化、重启补拉和 cursor 持久化属于 TASK-I1.1-006。
7. 每次守护进程启动只发一个 token，无刷新、轮换或按客户端分权。
8. 仅实现 5 个契约命令，无业务命令（I0.1 不做生产实现）。
9. NDJSON 帧格式是本 Spike 的选择，契约未定义。
10. `session.authenticate` 不在 `contracts/commands.yaml` 中，是本 Spike 自定名。
