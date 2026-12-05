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
| `cargo test --manifest-path docs/spikes/i0.1/TASK-I0.1-002/Cargo.toml` | `test result: ok. 47 passed; 0 failed` | 0 |
| `cargo clippy --manifest-path docs/spikes/i0.1/TASK-I0.1-002/Cargo.toml --all-targets -- -D warnings` | `Finished dev profile` | 0 |
| `cargo build --manifest-path docs/spikes/i0.1/TASK-I0.1-002/Cargo.toml` | `Finished dev profile` | 0 |
| `target/debug/ipc-spike.exe --print-build-info` | `git_sha=16e9add720e382448367094b1643a57a3907d7f0`，与 `git rev-parse HEAD` 逐字相同 | 0 |

`--print-build-info` 实测输出：

```json
{"built_at_utc":"2026-12-05T20:56:12Z","default_transport":"pipe","git_sha":"16e9add720e382448367094b1643a57a3907d7f0","git_sha_short":"16e9add","product":"ipc-spike","version":"0.1.0"}
```

**关于 `git_sha` 的自指**：`build.rs` 把构建时的 HEAD 编进二进制，而本次提交会改变
HEAD，因此**提交里不可能写入提交自身的 SHA**。`fixtures/*.json` 记录的
`git_sha` 是本分支的 base commit `16e9add`（构建时的 HEAD）；提交后重建二进制，
`--print-build-info` 会指向新的 HEAD，这既是 `build.rs` 正确性的证明，也说明
fixture 里的 SHA 是"构建时 HEAD"而非"提交 SHA"，两者不可混用。

## 2. 三个 verify 场景（真实拉起 daemon 子进程并回收）

| 场景 | 退出码 | 墙钟耗时 | status | residual_processes |
|---|---|---|---|---|
| `verify --scenario auth-reject` | 0 | 310 ms | PASS（14/14 断言） | 0 |
| `verify --scenario command-rpc-event-stream` | 0 | 1181 ms | PASS（14/14 断言） | 0 |
| `verify --scenario transport-decision` | 0 | 358 ms | PASS（10/10 断言） | 0 |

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

本机安全环境在 `CreateNamedPipeW` 返回前就向对象 DACL 注入了第三条 ACE
（`S-1-5-1000-2002940792-1769172844-1`）——它同样出现在本进程 token 的默认 DACL 里，
不是本程序加的；非管理员下 `SetSecurityInfo` 返回 `ACCESS_DENIED(5)`，删不掉。
它不是 Everyone / Anonymous / Authenticated Users，也不在任何广泛组内，故
`has_everyone=false`、`has_anonymous=false` 仍成立；但冻结措辞"dacl_principals
只含当前用户 SID 与 SYSTEM"在本机**不完全成立**。程序把该事实写进
`deviations[]` 且置 `frozen_expectation_met=false`，**没有**把它算作通过。

## 5. 未覆盖 / NOT_MEASURED（明确列出）

| 项 | 状态 | 原因 |
|---|---|---|
| 跨 OS 用户连接被 ACL 拒绝 | **NOT_MEASURED** | 本机仅一个交互用户，无管理员权限无法创建第二个 OS 用户；只能在安全描述符层面断言 DACL 不含 Everyone/Anonymous。绝不虚构"另一个用户被拒"的实测。 |
| 删除宿主注入的第三条 ACE | **NOT_MEASURED** | 需要管理员权限（`SetSecurityInfo` 返回 5）；以 deviations 记录代替。 |
| 绝对时延预算（如 p95 < 5 ms） | **不适用** | 本 spike 只做三种传输的相对比较；未做长稳/并发压测（单连接顺序往返 200 次）。 |
| 真实客户端 GUI 验收 | **NOT_TESTED** | 只能由独立 client_operation_verifier 在 Harness 中执行 `client-scenario.yaml`。 |
| macOS 上的传输结论 | **不适用** | 本机为 Windows；`ADR-SPIKE-002` 明确该结论不跨平台外推。 |

## 6. 清理事实

每个场景结束时 `residual_processes=0`（已作为断言项，非口头声明）。`%TEMP%` 下
`maestro-ipc-spike-<session>/` 与 `m<session>.sock` 由 daemon 退出时删除；
daemon 还会在 `--parent-pid` 指向的父进程消失时自行退出（watchdog 线程）。
