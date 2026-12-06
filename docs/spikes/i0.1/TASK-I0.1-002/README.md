# TASK-I0.1-002 — Daemon IPC 传输与鉴权 Spike

在**本机真实运行**的 IPC 探针：自起 daemon，实测 Windows Named Pipe / loopback TCP /
AF_UNIX 三种传输的可用性、ACL 可强制性与往返时延，并实现短期 token 鉴权、
Command RPC、Event Stream 与断线续传，最后据此冻结**唯一首发传输**。

结论：**首发传输选定 Windows Named Pipe**，理由与时延见
[`adr/ADR-SPIKE-002-transport.md`](adr/ADR-SPIKE-002-transport.md)
和 [`fixtures/transport-decision.json`](fixtures/transport-decision.json)。

- 本任务只写 `docs/spikes/i0.1/TASK-I0.1-002/`，不改 `contracts/`、`docs/tasks/`、其他 spike。
- `evidence/result.json` 的 `status` 与三条 `client_scenarios` 恒为 **NOT_TESTED**：
  客户端验收只能由独立 verifier 在 Harness 里跑出来（D-10 / DOC-044 §8）。

## 构建

```bash
# 仓库根执行；Windows x86_64-pc-windows-msvc，无需管理员权限
export PATH="/c/Users/xuesh/.cargo/bin:$PATH"
export RUSTUP_TOOLCHAIN=stable-x86_64-pc-windows-msvc

cargo test   --manifest-path docs/spikes/i0.1/TASK-I0.1-002/Cargo.toml
cargo clippy --manifest-path docs/spikes/i0.1/TASK-I0.1-002/Cargo.toml --all-targets -- -D warnings
# adapter.json 指向 release 产物（GUI Gate 真实验证用的就是这个）：
cargo build --release --manifest-path docs/spikes/i0.1/TASK-I0.1-002/Cargo.toml
```

产物：`docs/spikes/i0.1/TASK-I0.1-002/target/release/ipc-spike.exe`
（`adapter.json` 里写的正是这个带 `.exe` 的路径——Windows 上 Harness 会 `canonicalize`，
无后缀的路径会 `FILE_NOT_FOUND`。用 **release** 而非 debug：release 的 CRT
（ucrtbase.dll 等）在 System32，Harness 以 `env_clear()` 启动子进程时也能解析；
debug CRT（vcruntime140d.dll）不在 System32，空环境下 DLL 解析失败会变成
`exit=5, stdout=""`。）

## 跑三个验收场景

每个 `verify` 都**自己拉起 daemon 子进程**（复用本 exe 的 `daemon` 子命令），
结束时回收（含超时 kill），并在 stdout 打**一行 JSON**；退出码 0 = 全部断言通过，
非 0 = 有断言失败（JSON 里 `assertions.failed` 写明哪一条）。

```bash
cd docs/spikes/i0.1/TASK-I0.1-002
./target/release/ipc-spike.exe verify --scenario auth-reject                # AC-01，约 0.3 s
./target/release/ipc-spike.exe verify --scenario command-rpc-event-stream   # AC-02，约 1.2 s
./target/release/ipc-spike.exe verify --scenario transport-decision         # AC-03，约 0.4 s
```

其余子命令：

```bash
./target/release/ipc-spike.exe --print-build-info        # 构建时间/版本/git_sha（等于构建时 HEAD）
./target/release/ipc-spike.exe daemon --transport pipe --token-ttl-secs 30   # 前台 daemon
./target/release/ipc-spike.exe client --session <id> --op ping               # 手动发一条命令
```

## 设计要点

- **传输**：三种都是真实实现，不是推断。
  - `pipe`：`CreateNamedPipeW` + `SECURITY_ATTRIBUTES`，DACL 由 SDDL
    `D:P(A;;FA;;;SY)(A;;FA;;;S-1-5-21-...-<当前用户>)` 构造，创建后**读回**审计。
  - `tcp`：`TcpListener::bind("127.0.0.1:0")`，**永不绑 0.0.0.0**；`acl_enforceable=false` 并写明理由。
  - `unix`：`windows-sys` 直调 Winsock `socket/bind/listen/accept/connect`（AF_UNIX），
    socket 文件设 NTFS DACL 并读回；Windows 无 `SO_PEERCRED`，故拿不到对端 pid。
- **鉴权**：token = `base64url(payload).hex(hmac_sha256(key, payload))`，payload 含
  `nonce/pid/issued_at/expires_at/scope`；密钥 daemon 启动时随机生成，只通过 ACL 保护的
  握手文件发放。首帧必须是 `{"op":"auth","token":"..."}`；缺失 → `AUTH_REQUIRED`，
  签名/格式错 → `AUTH_INVALID`，过期 → `AUTH_EXPIRED`，随后**立即关闭连接**。
- **RPC/事件**：NDJSON 帧，每帧带 `correlation_id`；重复 id 走 `processed` 去重表，
  返回 `idempotent_replay=true` 且不产生第二次副作用。事件 `seq` 单调递增，
  `subscribe` 支持 `resume_from_seq`，重连恰好补上缺口、不重不漏。
- **服务端 I/O 模型**：**单线程 session**。原因是实测发现：在本机 Windows 上，
  一个挂起的阻塞 `ReadFile`（命名管道）会阻塞同进程另一线程的 `WriteFile`，
  会死锁；因此改成"发布者入队 + 所有者线程非阻塞 flush/poll"。
- **环境健壮性**：`util::temp_root()` 在 `TEMP`/`TMP` 缺失时回退
  `SHGetKnownFolderPath(FOLDERID_LocalAppData)\Temp`（Harness 会 `env_clear()`）；
  `main` 入口最早处 `util::ensure_minimal_win32_environment()` 用
  `GetSystemDirectoryW` 自补 `SystemRoot`/`windir`，否则 Winsock `WSAStartup`
  在空环境下失败，TCP/AF_UNIX 探测会拿到不可用结论（009 Harness 自适应，
  非沙箱削弱）。
- **路径安全**：`util::sanitize_session()` 把 `--session` 收敛为单段
  `[A-Za-z0-9_-]{0,48}`，防止 `..`/分隔符/盘符逃出 `%TEMP%` 或污染管道命名空间（TC-036）。

## 产物位置

```
docs/spikes/i0.1/TASK-I0.1-002/
├── Cargo.toml / Cargo.lock / build.rs
├── src/{main,lib}.rs + {transport,server,client,token,acl,bench,verify,build_info,util}.rs
├── adapter.json                 # Harness 描述符（仅 binary_fingerprint / read_text_file）
├── client-scenario.yaml         # 三条冻结客户端场景（AC-01..03）
├── fixtures/
│   ├── auth-matrix.json         # 鉴权拒绝矩阵 + 读回的 DACL
│   ├── latency-matrix.json      # 每传输 200 次往返的 p50/p95/p99
│   └── transport-decision.json  # 唯一首发结论 + 三传输属性
├── adr/ADR-SPIKE-002-transport.md
├── evidence/
│   ├── environment.json
│   ├── result.json              # status=NOT_TESTED（D-10）
│   └── SUMMARY.md               # 每个数字的命令与退出码；未覆盖项
└── README.md
```

## 已知偏差

宿主安全环境会在 `CreateNamedPipeW` 返回前给管道对象额外注入一条 ACE
（`S-1-5-1000-2002940792-1769172844-1`），非管理员下删不掉。它既不是
Everyone 也不是 Anonymous，`has_everyone=false`、`has_anonymous=false` 仍成立，
但"只含 SYSTEM + 当前用户"这句冻结措辞在本机不完全成立。程序把它记进
`deviations[]` 并置 `frozen_expectation_met=false`，由验证者裁断，不自行算作通过。
