# TASK-I0.1-002 — Daemon IPC 传输与鉴权 Spike

本目录是 I0.1 的**技术试验**，不是生产实现。I0.1 不建立正式 Monorepo，所有代码只允许存在于
`spikes/i0.1/TASK-I0.1-002/`；正式 IPC Gateway 属于 TASK-I1.1-004。

- 任务卡：`docs/tasks/cards/TASK-I0.1-002.md`
- 证据规范：`docs/40_I0.1_技术Spike执行与证据规范.md`
- 结论摘要：`evidence/summary.md`
- 机器可读结果：`evidence/result.json`
- 环境：`evidence/environment.json`

## 1. 这个 Spike 回答什么

| 问题 | 结论 | 证据 |
|---|---|---|
| UDS / Named Pipe / loopback 里谁能靠内核证明调用方身份 | 只有 UDS（`getpeereid` / `SO_PEERCRED`） | `evidence/summary.md` §3.2 |
| 短期 token 能否拒绝缺失 / 错误 / 过期调用，且跨进程成立 | 能，三种状态分别返回 `UNAUTHENTICATED` / `UNAUTHENTICATED` / `TOKEN_EXPIRED` | `tests/ipc_auth.rs`、`tests/e2e_process.rs` |
| Command RPC 是否可承载契约信封 | 是，12 帧全部通过 `contracts/ipc.schema.json` 1.4.0 校验 | `evidence/wire-contract.json` |
| `after_cursor` 补拉与重连是否不丢不重 | 是 | `tests/tc024_event_replay.rs` |
| 路径穿越 / 符号链接 / UNC 是否被拒 | 是，且在 bind 之前拒绝 | `tests/tc036_path_traversal.rs` |
| 哪个传输更快 | UDS p50 21.02 µs vs loopback 36.37 µs（macOS） | `evidence/bench.json` |

**范围限制**：全部实测在 macOS 26.6.2 x86_64 完成。本迭代声明的首发 OS 是 Windows 11，
Windows 侧（Named Pipe、Windows 上的 AF_UNIX）为 `NOT_TESTED`；跨 UID 进程拒绝为 `BLOCKED`
（本机无 sudo、无第二个账号）。不要把这里的数字外推到 Windows。

## 2. 实现结构

```text
Cargo.toml            serde / serde_json / libc，无其它依赖
src/
  transport/mod.rs    UDS 与 loopback 监听/连接；peer uid/gid/pid；sun_path 长度守卫
  endpoint.rs         端点路径策略：拒绝 `..`、绝对路径、UNC/卷、符号链接祖先
  token.rs            256-bit token，TTL，常量时间比较，脱敏打印
  rpc.rs              契约信封类型（Request / Success / Error / Notification）
  events.rs           内存事件日志，cursor 单调，after_cursor 补拉，Condvar 唤醒
  server.rs           握手、5 个契约命令、订阅推送、连接计数
  client.rs           连接、鉴权、命令、事件收集
  bench.rs            往返时延统计（p50/p95/p99）
  main.rs             CLI：serve / probe / bench / path-check / version
tests/
  ipc_auth.rs            鉴权与权限（10 个用例）
  tc024_event_replay.rs  TC-024 事件补拉（4 个用例）
  tc036_path_traversal.rs TC-036 路径穿越（5 个用例）
  e2e_process.rs         独立进程拒绝路径（3 个用例）
tools/validate_wire_contract.py  独立语言的契约校验器
evidence/              证据包（summary / environment / result / 原始日志）
```

## 3. 如何复现

### 3.1 任务卡要求的命令（工作目录为文档包根 `docs/`）

```bash
cargo test --manifest-path spikes/i0.1/TASK-I0.1-002/Cargo.toml
cargo clippy --manifest-path spikes/i0.1/TASK-I0.1-002/Cargo.toml --all-targets -- -D warnings
```

两条命令在本机退出码均为 0（48 个测试通过、无 clippy 告警）。

> 注意：`docs/tests/test_doc_encoding.py` 会解码 `docs/` 下所有文件且不跳过 `target/`，
> 所以在树内构建之后该门禁会因 `.rlib` 非 UTF-8 而失败。`target/` 已被 `.gitignore` 排除；
> 跑完上面的命令后执行 `cargo clean --manifest-path spikes/i0.1/TASK-I0.1-002/Cargo.toml`
> 即可恢复基线门禁（本次实测即为此顺序）。

### 3.2 手工观察一次真实拒绝

```bash
BIN=spikes/i0.1/TASK-I0.1-002/target/debug/ipc-spike
$BIN serve --runtime /tmp/misp-demo --duration 30 &
$BIN probe --runtime /tmp/misp-demo --token-mode none   # exit 3, UNAUTHENTICATED
$BIN probe --runtime /tmp/misp-demo --token-mode wrong  # exit 3, UNAUTHENTICATED
$BIN probe --runtime /tmp/misp-demo --token-mode ok     # exit 0, system.getVersion
$BIN serve --runtime /tmp/misp-expired --duration 20 --token-ttl 0 &
$BIN probe --runtime /tmp/misp-expired --token-mode ok  # exit 3, TOKEN_EXPIRED
```

`--runtime` 必须短：UNIX socket 路径受 `sun_path` 限制（macOS 104 字节），超限会被显式拒绝。

### 3.3 契约一致性校验（需要 `jsonschema`）

```bash
$BIN serve --runtime /tmp/misp-wire --duration 20 &
python3 spikes/i0.1/TASK-I0.1-002/tools/validate_wire_contract.py --runtime /tmp/misp-wire
```

### 3.4 时延

```bash
cargo run --release --manifest-path spikes/i0.1/TASK-I0.1-002/Cargo.toml -- \
  bench --runtime /tmp/misp-bench --iterations 2000 --warmup 200 --auth-samples 200
```

`connect_and_auth` 含 accept 循环 5 ms 轮询，不作为传输对比；只有 `command_rpc_system_get_version`
在两传输间可比。

## 4. 安全相关设计

- 运行目录 `0700`，socket 文件 `0600`，握手文件 `0600`；握手文件权限被放宽时读取即失败。
- token 只出现在握手文件与脱敏日志中（`ab…[redacted,64chars]`）；代码中没有任何日志打印完整 token。
- peer uid 与允许 uid 不一致时 fail-closed：即使凭证读取失败也按拒绝处理。
- 端点名在 bind 之前解析校验：`..`、绝对路径、UNC/卷、符号链接祖先一律拒绝。
- 所有错误与事件都携带 `correlation_id`。

## 5. 明确未做

- 未实现 Windows Named Pipe（Windows 专属 API，本机为 macOS，标 `UNSUPPORTED`）。
- 未实现 token 刷新与轮换；一个守护进程生命周期一个 token。
- 未实现事件持久化、重启补拉、cursor 落盘（属 TASK-I1.1-006）。
- 未实现任何业务命令；只做传输、鉴权、事件通道。
- 未修改 `contracts/`、`tasks/`、`.maestro/`、ADR 或任何共享文件。
