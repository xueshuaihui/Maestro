# SEC-I1.1-003 — 安全复核报告（G-SEC）

| 属性 | 值 |
|---|---|
| review_id | SEC-I1.1-003-20261212 |
| task_id | TASK-I1.1-003 |
| reviewed_head_sha | `2e535d2cd33ac1c212eb1fb1cd86c31c749c7d83` |
| diff | `git diff d80267d..2e535d2`（base `d80267d744cc63ac2739bb3c42e863a1702ac1f5`） |
| 复核方式 | 独立只读源码审查 + 只读 `git`/`grep`/契约核对；未修改源码、未提交、未合并 |
| 冻结计划 | `docs/iterations/i1.1/TASK-I1.1-003/TASK-EXECUTION-PLAN.yaml`（`task_spec_sha256: ad618db…`） |
| 结论 | **PASS_WITH_NON_BLOCKING_RESIDUAL** |

## 0. diff 范围核对（冻结写范围）

`git diff --name-only` 仅 3 个文件，均落在冻结写范围或授权 evidence-only 范围：

- `src-tauri/crates/maestro-daemon/src/supervisor.rs`（冻结 crate）
- `src-tauri/crates/maestro-application/src/lib.rs`（冻结 crate，additive `lifecycle` 模块）
- `tests/evidence/TASK-I1.1-003/IMPLEMENTATION-NOTES.md`（PCR 授权 evidence-only）

未触及 `src-tauri/desktop/`、`src/`、`contracts/`、`docs/tasks/tasks.yaml`、CI、guard、schema、migration。`git diff --check` 通过。

## 1. 逐项安全验证

### 1.1 密钥 / 私钥推理 / 原始 socket 数据泄漏；correlation_id 保留与有界

**PASS_WITH_NON_BLOCKING_RESIDUAL**

- 新增 `CrashEvidence`（`supervisor.rs:166-180`）只从真实 publication 复制 `instance_id/pid/heartbeat_seq/heartbeat_at`，不含 `token`；token 仅在 `read_publication`（`supervisor.rs:444-446`）内部用于认证 loopback 帧，注释明确“never returned, logged, or included in an error message”。
- 新增 6 个 crash token 均为固定字符串常量（`supervisor.rs:116-123`）；新增错误码/错误原因均为固定字面量（`supervisor.rs:630-644`、`676-710`、`716-775`、`827-885`）。新增生产代码无任何日志宏（`grep` 无 `println!/eprintln!/log::/emit_log/tracing`），无 token/secret 拼接路径。
- 测试 `tc003_errors_never_leak_the_publication_token`（`supervisor.rs:1120-1160`）用真实 token 值断言错误 `Display` 与 `reason` 均不含该 token。
- `validate_cid`（`supervisor.rs:277-288`）将合法 cid 限制为 8..=128；所有新增入口（`instance_decision`/`read_crash_evidence`/`probe_instance`/`graceful_shutdown`）首行均调用它，并在所有成功与失败投影中逐字保留 `correlation_id`（`CrashEvidence.correlation_id`、`CrashStatus.correlation_id`、`ShutdownOutcome.correlation_id`）。新增 `tc003_invalid_correlation_id_is_rejected_by_every_entry`（`supervisor.rs:1085-1118`）覆盖空/短/129 字符拒绝且保留 cid。
- UI 投影：`bridge.rs:86-101` 只使用 `CrashStatus.detected` 做 fail-closed 分支，UI 状态仍来自 015 `client.rs` 的真实回包；无新增字段进入前端。

**非阻断残留（均为 017 既有、被新入口继承，非本次引入）：**
- LOW — `call_loopback` 把 daemon JSON-RPC `error.message` 原样放入 `SupervisorError.reason`（`supervisor.rs:590-604`），`ShutdownOutcome.message` 同样取真实回包 `message`（`supervisor.rs:874`）。若被信任的本地 daemon 返回含敏感内容的消息，会经错误/UI 透出。新代码 `instance_decision`/`read_crash_evidence`/`graceful_shutdown` 的 `Err(failure) => return Err(failure)`（`supervisor.rs:704`、`760`、`870`）继承该行为；建议后续统一白名单/脱敏，但不构成本次阻断。
- LOW — `validate_cid` 拒绝时把**未截断**的输入 cid 写入错误 `correlation_id`（`supervisor.rs:281-286`）。桌面侧 cid 由自身生成（8..=128），无外部可控长串注入面；仅静态残留。

### 1.2 锁文件创建 / 所有权 / 路径安全 / stale fail-closed / 权限提升

**PASS**

- 设计明确不创建 sidecar 锁文件：单实例“锁”就是真实 `--daemon` 进程原子写入的 `daemon.json` publication（`supervisor.rs:219-227` 注释；实现说明 §1.1）。生产代码无 `fs::write`/`OpenOptions`/`create_dir`，无文件模式或 ownership 设置，故不存在 world-writable 权限位、路径拼接注入或本地提权面。
- supervisor 构造来源可信：`bridge.rs:38-39` 传入 `supervisor.runtime_dir()`，其源头为 `src-tauri/desktop/src/lib.rs:448-449` 的 `app.path().app_local_data_dir()`；`read_publication` 仅做 `dir.join(RUNTIME_FILE)`（`RUNTIME_FILE="daemon.json"` 常量，`supervisor.rs:23`、`369-370`），无用户输入参与路径，无 `..` 穿越。`Command::new` 仅存在于测试子进程（`supervisor.rs:2135`）。
- stale/stopped/corrupt 一律 fail closed：`is_stale`（`supervisor.rs:297-299`）→ `InstanceDecision::Stale`（`690-694`）/ `CrashReason::HeartbeatStale`（`740-746`）/ `already_stopped(heartbeat_stale)`（`850-852`）；`stopped` → `Unavailable(shutdown_completed)`（`685-689`）；损坏/不支持 schema → 稳定错误码（`supervisor.rs:379-403`）。无伪造 instance_id/pid（实现说明 §1.1；`verify_identity` `supervisor.rs:623-647`）。

### 1.3 关闭模式契约 / 幂等 / 无任意命令执行 / 无越权删除

**PASS_WITH_NON_BLOCKING_RESIDUAL**

- `ShutdownMode` 仅两个变体（`supervisor.rs:77-100`），`ShutdownModePolicy::from_wire` 仅接受 `graceful|force_after_confirmation`（`maestro-application/src/lib.rs:171-179`），非法值返回 `None`；`graceful_shutdown` 形参是枚举而非字符串（`supervisor.rs:827-831`），无法注入第四种模式或命令。`call_loopback` 固定调用 `system.shutdown`（`supervisor.rs:862`），无 `Command`/`exec`。
- 幂等由三层保证：真实 publication `stopped`（`supervisor.rs:847-852`）、进程内 `shutdown_gate` + `ShutdownMemo`（`supervisor.rs:836-839`、`853-861`、`877-883`），以及 015 侧 daemon 对 idempotency_key 的去重（`desktop/src/daemon.rs:625-637`）。仅 `STOPPED|SHUTDOWN_ACCEPTED` 才写 memo（`supervisor.rs:879`）；测试 `tc003_duplicate_shutdown_is_idempotent_without_a_second_exit`（`supervisor.rs:1163-1217`）证明重复关闭 `loopback.count()` 仍为 1、返回 `ALREADY_STOPPED` 且新实例可关闭。
- 无破坏性删除：force 模式 publication 清理仍归 015 的 `client.rs:332-334`，003 未新增删除逻辑。不同 instance_id 才允许再次关闭（`supervisor.rs:856-861`），不会误杀新 daemon。

**非阻断残留（017 既有）：** `shutdown_via` 校验调用方 `idempotency_key` 非空（`client.rs:323-330`），但 `call_loopback` 实际以 cid 作为 wire idempotency_key（`supervisor.rs:475-479`）；幂等由上述三层机制兜底，不导致二次退出。建议后续统一口径。

### 1.4 依赖 / unsafe / panic / 有界读取与超时

**PASS_WITH_NON_BLOCKING_RESIDUAL**

- 两个 crate `Cargo.toml` 的 `[dependencies]` 仍为空；无新 registry 依赖。无 `unsafe` 块（grep 结果为空）。
- 严格 JSON reader 有 `MAX_JSON_DEPTH=32`（`supervisor.rs:31`、`983-986`）防栈溢出；`read_publication` 用 `u32/u16::try_from` 处理越界数值（`supervisor.rs:404-427`），新增生产代码无 `unwrap/expect/panic!`（唯一 `unwrap_or_else(|poison| poison.into_inner())` 在 `supervisor.rs:836-839`，为中毒锁的保守恢复，非 panic）。
- loopback 连接/读/写均受 `PROBE_TIMEOUT=800ms` 约束（`supervisor.rs:30`、`489-499`）；新增测试真实子进程也设 deadline（`supervisor.rs:1226-1247`）。
- **非阻断残留（017 既有，被新入口继承）：** `read_publication` 用无大小上限的 `fs::read_to_string`（`supervisor.rs:369-378`），`call_loopback` 用 `read_line` 无字节上限（`supervisor.rs:522-533`，仅受 800ms 超时约束）。在 loopback token 认证 + app-data 权限前提下风险低；建议未来增加字节上限。

### 1.5 guard / CI / 契约 / 证据要求未削弱；用户可见行为

**PASS**

- diff 仅 3 文件；`SupervisorApi` 三签名（`supervisor.rs:206-217`）与 017 冻结一致，新增方法全部 additive。契约 1.6.0 未改；`verify_identity` 要求 `instance_id`/`pid` 必填（`supervisor.rs:628-638`），与 `contracts/ipc.schema.json:415-469` 及真实 daemon 回包（`desktop/src/daemon.rs:574-588`）一致，属收紧而非放宽。
- 行为变化仅限 AC 授权的 daemon 健康/生命周期：新增 `read_crash_status` 的严谨 loopback 证据与 `identity_mismatch`/`daemon_unreachable` token（`supervisor.rs:716-775`、`813-825`）、`probe_instance` 强制身份交叉校验（`supervisor.rs:793-797`）、关闭幂等 gate；无 UI 控件/命令/schema 变化，015 spawn_gate 与 force 清理保持不变。

## 2. G-SEC 证据要求覆盖

| 计划要求 | 本报告覆盖 |
|---|---|
| lock_file_permission_and_owner_provenance_report | §1.2（无锁文件；publication 由真实 daemon 原子写入；路径来自 app_data） |
| no_secret_or_private_reasoning_in_logs_report | §1.1（无日志宏；固定 token；token 脱敏测试） |
| correlation_id_audit_triad_reconciliation_report | §1.1 静态保留/有界已核；client↔daemon stdout 三方对账需 G-CLIENT 运行时证据，本次不冒充 |
| graceful_shutdown_idempotency_and_no_double_exit_report | §1.3（三层幂等 + 真实验证测试） |
| stale_publication_not_reported_healthy_report | §1.2 / §1.5（stale/stopped/不匹配均 fail closed，无伪健康） |
| daemon_health_block_a11y_report_keyboard_icon_text | 不在安全静态审查范围；本次无 UI 代码改动，由可访问性 gate 覆盖 |
| dependency_no_new_registry_packages_report | §1.4（两 crate 依赖为空） |

## 3. 发现汇总

| ID | 级别 | 位置 | 摘要 | 处置 |
|---|---|---|---|---|
| SEC-003-01 | LOW | `supervisor.rs:590-604`, `874`, `704/760/870` | daemon JSON-RPC 原始 `message` 透传到错误/UI（017 既有，新入口继承） | 非阻断残留；建议后续脱敏 |
| SEC-003-02 | LOW | `supervisor.rs:281-286` | 非法 cid 未截断即写入错误 correlation_id（017 既有，桌面侧不可控） | 非阻断残留 |
| SEC-003-03 | INFO | `supervisor.rs:475-479`, `client.rs:323-330` | 调用方 idempotency_key 被 wire cid 取代；幂等由 memo/publication 兜底 | 记录，不阻断 |
| SEC-003-04 | INFO | `supervisor.rs:369-378`, `522-533` | publication/socket 行读取无字节上限（017 既有，受 800ms 超时约束） | 记录，不阻断 |

无 HIGH / MEDIUM 发现。

## 4. 结论

在冻结写范围、契约 1.6.0 additive-only、017 三入口签名稳定、015 spawn_gate/force 清理不被改写的前提下，新增代码未引入 token/secret/私钥推理泄漏、未创建不安全锁文件、未放宽关闭模式或幂等、未新增依赖或 unsafe、未削弱 guard/CI/证据要求。所有残留均为 017 既有且被新入口继承的静态边界问题，风险低且非本次引入。

**Verdict: PASS_WITH_NON_BLOCKING_RESIDUAL** —— 允许进入后续 gate；G-CLIENT/G-INT 仍需按冻结计划在该 Head SHA 上产出运行时对账证据（本报告不替代）。
