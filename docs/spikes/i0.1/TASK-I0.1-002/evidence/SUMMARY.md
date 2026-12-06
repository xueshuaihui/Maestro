# TASK-I0.1-002 证据摘要（实现者自跑，非客户端验收）

- claim: `claim-i0.1-002-2036f7bf-f642-4062-b0b6-ad7e48e99d3e`（owner `dev-machine-b`）
- base commit: `16e9add720e382448367094b1643a57a3907d7f0`
- 主机：Windows 10.0.26200 / x86_64，非管理员，单一交互用户 `XUESH\xuesh`
- `evidence/result.json` 的 `status` 与三条 `client_scenarios` **一律 NOT_TESTED**（D-10）。

> 本文件中每个数字都对应一条真实执行过的命令与退出码。凡是"没做/做不到"的项
> 一律写 NOT_MEASURED 并给原因，不做推断补充。

## 1. 构建与静态检查

| 命令（cwd = 仓库根） | 结果 | 退出码 |
|---|---|---|
| `cargo test --manifest-path docs/spikes/i0.1/TASK-I0.1-002/Cargo.toml` | `test result: ok. 49 passed; 0 failed` | 0 |
| `cargo clippy --manifest-path docs/spikes/i0.1/TASK-I0.1-002/Cargo.toml --all-targets -- -D warnings` | `Finished dev profile` | 0 |
| `cargo build --manifest-path docs/spikes/i0.1/TASK-I0.1-002/Cargo.toml` | `Finished dev profile` | 0 |

`--print-build-info` 是构建身份绑定的唯一权威：`git_sha` 等于构建时 HEAD，
`build.rs` 监听 HEAD，重建后必然指向新提交。它的具体值随 HEAD 变化，因此本文件
不写死某个快照值——被验证 head 的实测原文记录在 verifier 的
`run-metadata.json`（`ipc_spike_build_info` 字段），并与该 head 逐字比对。

**关于 `git_sha` 的自指（CR nit-2，已修复）**：`fixtures/*.json` **不再包含
`git_sha` 字段**。任何"提交 fixture → HEAD 变化 → 重建二进制 → fixture 里的 SHA
又过期"的循环都无法闭合，因此 fixture 的 JSON 现在只带
`generator: "ipc-spike"` + `generator_version: "0.1.0"` + `recorded_at_utc`：
fixture 是某次真实运行的观测快照，不承担构建身份绑定。构建身份的绑定只由
`ipc-spike --print-build-info` 输出的 `git_sha` 与被验证 head 的逐字比对承担
（`build.rs` 监听 HEAD，重建后必然指向新提交）。

## 2. 三个 verify 场景（真实拉起 daemon 子进程并回收）

| 场景 | 退出码 | 墙钟耗时 | status | residual_processes |
|---|---|---|---|---|
| `verify --scenario auth-reject` | 0 | 274 ms | PASS（14/14 断言） | 0 |
| `verify --scenario command-rpc-event-stream` | 0 | 1193 ms | PASS（14/14 断言） | 0 |
| `verify --scenario transport-decision` | 0 | 331 ms | PASS（10/10 断言） | 0 |

**verify 默认只读（CR R-1，已修复）**：`verify` 现在默认只输出一行 JSON 到
stdout、**不写 fixtures**，跑完后 `git status --porcelain` 保持干净；只有显式
`--write-fixtures`（如 `ipc-spike verify --scenario auth-reject --write-fixtures`）
才刷新 `fixtures/*.json`。`adapter.json` 的 argv 不带该开关，因此 Harness/Verifier
运行时不会污染工作树。场景 03 的 cross-check 判据也已修订（详见
`TASK-EXECUTION-PLAN.yaml` 与 `client-scenario.yaml` 末尾的"判据修订说明"）：
fixture 的结构/样本数/chosen 一致性判 FAIL，时延数字漂移只记为观测差异。

Harness 的 `binary_fingerprint` 超时是 5 s，三个场景都远低于该上限。
Harness 的 stdout 上限是 8192 字节；实测各场景 stdout 分别为 5737 / 3779 / 3112 字节，
均在上限内（ACL 主体数为稳定的 3 条，不会突然膨胀）。

### 2.1 空环境复测（模拟 Harness 的 `env_clear()`）

Harness 用 `.env_clear()` 启动适配器，`TEMP`/`TMP`/`USERPROFILE` 全部缺失。
用 `env -i` 复现该条件：

| 命令 | 退出码 | 耗时 | status |
|---|---|---|---|
| `env -i <abs>/ipc-spike.exe verify --scenario auth-reject` | 0 | 203 ms | PASS |
| `env -i <abs>/ipc-spike.exe verify --scenario command-rpc-event-stream` | 0 | 1235 ms | PASS |
| `env -i <abs>/ipc-spike.exe verify --scenario transport-decision` | 0 | 348 ms | PASS |

这条复测暴露并修复了一个真实缺陷：未修复前 `env -i` 下 `std::env::temp_dir()`
退化为 `C:\Windows`，`CreateDirectoryW` 返回 `win32=5`（拒绝访问），场景直接 FAIL。
修复办法是 `util::temp_root()`：先看 `TEMP`/`TMP`，缺失时用
`SHGetKnownFolderPath(FOLDERID_LocalAppData)\Temp`（不依赖环境变量），
并新增单测 `local_app_data_fallback_resolves_without_environment`。

## 3. 三传输实测（`verify --scenario transport-decision`，200 次往返/传输）

提交的 `fixtures/latency-matrix.json`（@ 2026-12-05T20:56:20Z）：

| transport | available | acl_enforceable | peer_pid | p50 µs | p95 µs | p99 µs | samples |
|---|---|---|---|---|---|---|---|
| pipe | true | true | true | 56 | 136 | 170 | 200 |
| tcp | true | **false** | false | 67 | 152 | 345 | 200 |
| unix | true | true | **false** | 102 | 235 | 355 | 200 |

另一次运行（@ 20:54:19Z）为 pipe 52/134/161、tcp 77/173/257、unix 60/250/379。
**时延绝对值会漂移 ±10–30%**（共享构建机），因此决策规则不建立在“谁最快”
之上，而建立在三个可判真假的属性上：可用性、ACL 可强制性、能否报出对端 pid。
`chosen=pipe` 唯一，`rationale` 由程序生成并同时引用 ACL 审计与时延实测。

## 4. ACL 实测（逐字来自 `fixtures/auth-matrix.json`）

管道对象的 `dacl_principals`（读回，非推断）：

```json
[
  {"sid":"S-1-5-18","account":"NT AUTHORITY\\SYSTEM","ace_type":"ACCESS_ALLOWED","access_mask":"0x001f01ff"},
  {"sid":"S-1-5-21-4053245183-438292912-633722948-1001","account":"XUESH\\xuesh","ace_type":"ACCESS_ALLOWED","access_mask":"0x001f01ff"},
  {"sid":"S-1-5-1000-2002940792-1769172844-1","account":null,"ace_type":"ACCESS_ALLOWED","access_mask":"0x001f01ff"}
]
```

- `raw_sddl`: `D:P(A;;FA;;;SY)(A;;FA;;;S-1-5-21-4053245183-438292912-633722948-1001)(A;;FA;;;S-1-5-1000-2002940792-1769172844-1)`
- `sddl_requested`: `D:P(A;;FA;;;SY)(A;;FA;;;S-1-5-21-4053245183-438292912-633722948-1001)`
- `has_everyone=false`、`has_anonymous=false`、`has_system=true`、`current_user_present=true`
- 握手文件（token 的唯一发放通道）`principals` 恰为 SYSTEM + `XUESH\xuesh` 两条，无第三者。
- AF_UNIX socket 文件：`D:PAI(A;;FA;;;SY)(A;;FA;;;S-1-5-21-4053245183-438292912-633722948-1001)`
- TCP：`acl_enforceable=false`，理由写入夹具（loopback 端口无 per-user ACL，任何本机进程都能连，只能靠 token 拒绝）。

### 偏差（必须由验证者裁断，不得掩盖）

本机安全环境在 `CreateNamedPipeW` 返回后读回的对象 DACL 里多出一条第三方 ACE
（`S-1-5-1000-2002940792-1769172844-1`）：`sddl_requested` 只请求了 SYSTEM +
当前用户，而 `raw_sddl` 读回多出该 SID，因此判定为**宿主注入**（不是本程序加的）。
它的具体来源**未实测（NOT_MEASURED）**：`TokenGroups` 中并不包含该 SID
（夹具字段 `in_current_token=false`），程序不声称它来自本进程 token 的默认 DACL。
实现**未尝试删除**宿主注入 ACE；非管理员下能否删除**未实测（NOT_MEASURED）**。
它不是 Everyone / Anonymous / Authenticated Users，也不在任何广泛组内，故
`has_everyone=false`、`has_anonymous=false` 仍成立；但冻结措辞"dacl_principals
只含当前用户 SID 与 SYSTEM"在本机**不完全成立**。程序把该事实写进
`deviations[]` 且置 `frozen_expectation_met=false`，**没有**把它算作通过。

## 5. 未覆盖 / NOT_MEASURED（明确列出）

| 项 | 状态 | 原因 |
|---|---|---|
| 跨 OS 用户连接被 ACL 拒绝 | **NOT_MEASURED** | 本机仅一个交互用户，无管理员权限无法创建第二个 OS 用户；只能在安全描述符层面断言 DACL 不含 Everyone/Anonymous。绝不虚构"另一个用户被拒"的实测。 |
| 删除宿主注入的第三条 ACE | **NOT_MEASURED** | 实现未尝试删除宿主注入 ACE（没有任何 `SetSecurityInfo`/删除路径的代码尝试）；非管理员下能否删除未实测。以 deviations 记录代替。 |
| 绝对时延预算（如 p95 < 5 ms） | **不适用** | 本 spike 只做三种传输的相对比较；未做长稳/并发压测（单连接顺序往返 200 次）。 |
| 真实客户端 GUI 验收 | **NOT_TESTED** | 只能由独立 client_operation_verifier 在 Harness 中执行 `client-scenario.yaml`。 |
| macOS 上的传输结论 | **不适用** | 本机为 Windows；`ADR-SPIKE-002` 明确该结论不跨平台外推。 |

## 6. 清理事实

每个场景结束时 `residual_processes=0`（已作为断言项，非口头声明）。`%TEMP%` 下
`maestro-ipc-spike-<session>/` 与 `m<session>.sock` 由 daemon 退出时删除；
daemon 还会在 `--parent-pid` 指向的父进程消失时自行退出（watchdog 线程）。

## 7. 与正式契约的帧形偏离（QA F-3，显式记录）

本 spike 的线上帧是**简化 NDJSON**：命令帧 `op / correlation_id / status /
result / error_code`，事件 `seq / kind`，断线重连用 `resume_from_seq`。
`docs/contracts/ipc.schema.json` 定义的是 JSON-RPC 2.0 信封
（`CommandEnvelope`：jsonrpc/id/method/params；`SuccessResponse` /
`ErrorResponse`），`docs/contracts/events.yaml` 的排序语义是
`event_id` + `after_cursor`。两者**不一致**——这是冻结的
`TASK-EXECUTION-PLAN.yaml` 有意授权的 spike 简化，不是疏忽：

- I0.1 规则禁止修改正式契约；本任务只在 `spikes/i0.1/TASK-I0.1-002/` 内试验。
- 正式实现（I1.x）必须二选一：迁移到 JSON-RPC 信封（命令/响应映射直接），或
  走契约变更流程把简化帧提升为正式契约；事件排序需统一 `event_id`/`cursor`
  语义，`seq` 只是 spike 内部的临时游标。
- 该偏离已同时写入 `evidence/result.json` 的 `limitations[]`。

## 8. 客户端 Gate（round-20261206T041517Z，独立验证者，GUI PASS）

独立 `client_operation_verifier` 在主桌面通过已合并的 TASK-I0.1-009 Harness
（0.1.0 / cb77792，安装版 exe `46ba55b0…`）执行了三条场景的完整 GUI 流程。
**本轮全部 PASS（HARNESS_OBSERVED），无 BLOCKED**；tested head `c10fbd2`
与 `--print-build-info.git_sha`、worktree HEAD 三者逐字一致（stderr 首行
`verify-started … git_sha=c10fbd2` 亦核对）。

| 场景 | AC | 结果 | 关键观察 |
|---|---|---|---|
| 01 | AC-01 | **PASS** | 4 条未授权连接（missing/bad_signature/foreign_key/expired）全部 rejected=true 且连接被关闭，错误码 AUTH_REQUIRED/AUTH_INVALID×2/AUTH_EXPIRED；本轮 runtime DACL 恰含 SYSTEM+当前用户两条；断言 14/14；residual=0 |
| 02 | AC-02 | **PASS** | ping/describe ok；同 correlation_id 重放 `idempotent_replay=true` 且 result_identical、无额外副作用；事件 seq 1..6 无缺口无重复；重连按 last_seq=6 续传 replayed_seqs=[7,8,9] 恰为缺口，duplicates=0、gaps=0；断言 14/14 |
| 03 | AC-03 | **PASS** | pipe/tcp/unix 均 available、各 200 样本；chosen 唯一=pipe 且 acl_enforceable=true，rationale 同时引用 DACL 审计与实测时延；与 `fixtures/latency-matrix.json` 对照集合/样本数/chosen 一致，p50/p95 漂移按 CR R-1 仅记观测 |

之前四轮（round-20261206T022311Z / 024409Z / 031140Z / 034852Z）保留为历史，
各自问题与修复：GUI 通道封锁 → adapter human_check 超长 → env_clear 空环境 +
debug CRT → Harness 进程被沙箱 Job 限制（`IsProcessInJob` 观测）。round-5 用
`explorer.exe` ShellExecute 启动 Harness 脱离限制进程树后，同一被验证产物
三场景全部 exit 0——行为级证据与 Job 假设一致（该 Windows 构建上
`IsProcessInJob(NULL)` 对所有进程返回 True，不可判别）。

第三方 SID 最终裁断（独立验证者）：fixture 历史快照含
`S-1-5-1000-2002940792-1769172844-1`（account=null、非广泛主体）；round-4 环境中
其存在时 4/4 未授权连接仍被拒；round-5 runtime 完全未复现 → **不构成非授权访问，
来源 NOT_MEASURED**，仅为环境特异性观测，不判 FAIL。
