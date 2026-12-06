# ADR-SPIKE-002：Daemon IPC 首发传输选择（Spike 决议）

- 状态：Accepted（Spike 结论，待 I0.2 复用前复核）
- 日期：2026-12-05
- 任务：TASK-I0.1-002（Daemon IPC 传输与鉴权 Spike）
- 主机：Windows 10.0.26200 / x86_64，非管理员账户 `XUESH\xuesh`
- 关联证据：`docs/spikes/i0.1/TASK-I0.1-002/fixtures/latency-matrix.json`、
  `fixtures/transport-decision.json`、`fixtures/auth-matrix.json`、
  `verify --scenario transport-decision` 的 stdout

## 背景

Maestro 需要一个本机 daemon 与其 GUI 客户端之间的 IPC 通道，并要求：

1. **鉴权**：只允许持有短期 token 的进程通信；非授权本机进程必须被拒（AC-01）。
2. **可归因**：token 与进程绑定，daemon 需要能指出是谁在连。
3. **性能**：单连接 commuting 的往返时延要低（命令 RPC + 事件推送）。
4. **可移植性**：Windows 是 I0.1 的主机（D-14），但后续可能上 macOS。

候选传输：Windows Named Pipe、loopback TCP（127.0.0.1）、AF_UNIX（Windows 10 1803+）。

## 决策

**首发传输选定为 Windows Named Pipe**（`\\.\pipe\maestro-ipc-spike-<session>`）。

### 决策规则（写死在 `verify --scenario transport-decision` 里）

一个 transport 才有资格成为首发，当且仅当同时满足：

- `available = true`（真实建立监听、真实连接成功、真实完成 200 次往返）；
- `acl_enforceable = true`（能用 SDDL 构造只含 SYSTEM + 当前用户 SID 的 DACL，
  并**从活对象读回**该 DACL 审计：`has_everyone=false`、`has_anonymous=false`，
  且不含 Authenticated Users / Builtin Users / Interactive）；
- `peer_pid_reported = true`（daemon 能拿到连接方进程 id，这是 AC-01 把 token
  绑到进程的前提）。

在满足三条的候选里，取**实测 p50 最低者**。用中位数而非 p95 是因为共享构建机
的尾部噪声大；p95/p99 仍随同发布。若没有任何 transport 能报出对端 pid，则退化为
"ACL 可强制 + p50 最低"，并在 `decision_note` 里写明用了退化规则。

## 实测依据（200 次往返 / transport，同一进程、同一构建）

代表运行 1（`fixtures/latency-matrix.json` @ 2026-12-05T20:54:19Z）：

| transport | available | acl_enforceable | peer_pid | p50 µs | p95 µs | p99 µs | samples |
|---|---|---|---|---|---|---|---|
| pipe (Named Pipe) | true | true | true | 52 | 134 | 161 | 200 |
| tcp (127.0.0.1:0) | true | **false** | false | 77 | 173 | 257 | 200 |
| unix (AF_UNIX) | true | true | **false** | 60 | 250 | 379 | 200 |

代表运行 2（同机、同构建，@ 2026-12-05T20:56:20Z）：

| transport | p50 µs | p95 µs | p99 µs | samples |
|---|---|---|---|---|
| pipe | 56 | 136 | 170 | 200 |
| tcp | 67 | 152 | 345 | 200 |
| unix | 102 | 235 | 355 | 200 |

结论：绝对时延在两次运行间漂移 ±10–30%（共享构建机，非独占），pipe 与 tcp 的
**相对次序**稳定（pipe 更快），而 unix 的中位数在大约 60–100 µs 区间抖动，可能
落在 pipe 之上或之下。**结构性结论**（TCP 无 per-user ACL、AF_UNIX 在 Windows
无 peer pid、pipe 三者兼备）在每次运行中稳定复现，这才是决策依据；时延只用于
证明 pipe 没有因安全性付出数量级代价。

### 为什么不是 TCP

- 端口一旦 listen，**任何本机进程都能连上**；没有 per-user ACL 可加，
  `acl_enforceable` 只能写 false（这是唯一诚实结论）。
- Winsock 的 `getpeername` 在 TCP 上只有地址端口，拿不到 pid，token 便无法与进程绑定。
- 鉴权责任全部压给 token：一旦 token 泄漏（或客户端被调试器接管），没有第二道门。

### 为什么不是 AF_UNIX

- Windows 的 AF_UNIX 本机可用（`windows-sys` 直调 `socket/bind/listen/accept`），
  socket 文件也能设 NTFS DACL 并通过审计。
- 但 **Windows 不提供 `SO_PEERCRED` 等价物**，daemon 无法取得连接方 pid，
  于是 AC-01 的"token↔进程"绑定在这一传输上不可实现。
- 另外多一个文件系统产物需要清理，收益不抵成本。

### 为什么是 Named Pipe

- 内核对象带 DACL：`D:P(A;;FA;;;SY)(A;;FA;;;S-1-5-21-...-1001)`，
  读回审计确认只有 SYSTEM 与当前用户，`has_everyone=false`、`has_anonymous=false`。
- `GetNamedPipeClientProcessId` 直接给出连接方 pid，token 可绑定到进程。
- 无文件系统产物，会话结束即消失。
- 实测 p50 与最快的 unix 处于同一噪声带内，并未因安全性付出性能代价
  （具体数字见 `fixtures/latency-matrix.json` 与 `evidence/SUMMARY.md`；
  每次运行的观测会漂移 ±10-30%，决策依据是结构性规则而非绝对数值）。

## 已知偏差与限制

- **额外 ACE**：本机安全环境在 `CreateNamedPipeW` 返回前就注入了第三个 ACE
  （`S-1-5-1000-2002940792-1769172844-1`）：`sddl_requested` 只请求了 SYSTEM 与
  当前用户，但读回的 `raw_sddl` 多出该 SID；夹具字段 `in_current_token=false`
  表明它并不在本进程 token 的组里，其注入来源**未实测（NOT_MEASURED）**。
  实现未尝试删除它（没有任何 `SetSecurityInfo` 删除路径）；非管理员下能否删除
  同样未实测。该主体不是 Everyone/Anonymous/Authenticated Users，也不在任何
  广泛组内；它不使 AC-01 失效（未持 token 的进程仍被拒），但确实使
  "dacl_principals 只含 SYSTEM + 当前用户"这句冻结措辞在本机不完全成立。
  `verify` 把它写进 `deviations[]` 并置 `frozen_expectation_met=false`，由验证者判定。
- **跨 OS 用户**：本机只有一个交互用户，无法真实以第二个 OS 用户身份连接；
  "ACL 阻止他人连接"只能在安全描述符层面断言（NOT_MEASURED，见 evidence/SUMMARY.md）。

## 后续（I0.2 起）

- 正式 daemon 应以 Named Pipe 为默认传输，并把 `pipe_name` 的 session 后缀换成
  产品级命名（如 `maestro-daemon-v1-<user>`），避免与本 spike 冲突。
- 若将来上 macOS，需重新评估：macOS 的 UDS + `LOCAL_PEERCRED` 同样能给出 peer pid，
  届时 AF_UNIX 可能反超，本 ADR 的"pipe 胜出"结论不跨平台外推。
