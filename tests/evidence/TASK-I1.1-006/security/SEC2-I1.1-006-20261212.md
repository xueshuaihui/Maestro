# SEC2-I1.1-006 — 独立安全复审报告（终轮，head `16928d44`）

| 项 | 值 |
|---|---|
| Task ID | TASK-I1.1-006（Event Store、Outbox 与 Cursor 基础设施） |
| PR | #93 |
| Review 角色 | Independent Security Reviewer（G-SEC），final round |
| PR Head SHA | `16928d44fa1ecdaa31294efe1fc49bae2feac74c` |
| Base SHA | `f4e2826542babec9fadf49172a4c2d9975bcda4b` |
| 本轮重点 delta | `1feeadbe..16928d44`（6 文件 / +353 −11）：`skip_serializing_if` 序列化修复、shutdown-no-drain 测试、文档/注释修正 |
| 评审基准 | 只读评审：未修改源码、未提交、未合并；第 1 轮报告 `SEC-I1.1-006-20261212.md` 未改动（SHA-1 校验和前缀 `d55560aa…`，评审前后一致），本文件为唯一写入 |
| **总体判定** | **PASS_WITH_NON_BLOCKING_RESIDUAL** |

## 1. 结论

本轮 delta 只做了三件低风险的事：给 `EventEnvelopeView` 的 4 个可选字段加 `skip_serializing_if = "Option::is_none"`、新增 2 个测试、修正注释。经核验：

- **没有引入新泄漏**：新行为只会让字段「消失」，不会新增任何字段或值；`payload`、`source`、`occurred_at` 等必填字段不受影响（`lib.rs:504-524`）。
- **没有放宽校验**：`#[serde(default)]` 与 `deny_unknown_fields` 未变，`validate_event_page` 在**反序列化后的结构体**上执行，与「序列化时是否略过 None」完全正交（`lib.rs:534-569`）。原先被拒的值（`cursor<1`、非严格递增、`payload` 非对象、`schema_version<1`、未声明字段）现在仍被拒。
- **absent 与 explicit-null 在 UI 契约层仍可区分**：`ipc.ts` 继续拒 `schema_version/contract_version: null`，新增 TS 测试双向钉死（`ipc.test.ts:708-746`）；`delivered_at` 保持「必须存在且为 null」的契约（`client.rs:87-100`、`ipc.ts:423,685-690`，未加 skip）。
- 六个攻击面在 head 上全部复验通过；`dispatch_unknown` 恰好一次、无重复投递、无破坏性删除、无 token/路径/调用方串外泄到日志。

无 HIGH、无 MEDIUM。残留为 3 项 LOW（L1/L2/L3，均为原样保留）+ 5 项 INFO，均不阻断验收。

## 2. Delta 逐项复核

### 2.1 序列化修复不制造新泄漏/新绕过

| 检查点 | 证据 | 结论 |
|---|---|---|
| 仅略过 None，不加字段 | `lib.rs:510,512,517,519` 四个属性；其余必填字段无属性 | 无新增字段/值 |
| `deny_unknown_fields` 仍在 | `lib.rs:503`（`EventEnvelopeView`）、`lib.rs:525`（`EventPageView`） | 未放宽 |
| 校验与序列化解耦 | `validate_event_page` 作用于 `EventPageView` 值（`lib.rs:534-569`），调用点在 `parse_db_result` 之后（`lib.rs:707-708`） | 无跳过项 |
| daemon 侧本来就不发 null | `event_envelope` 用 `if let Some(...)` 插入 `correlation_id/causation_id`，且从不写 `schema_version/contract_version`（`daemon.rs:511-538`） | 修复后与 wire 真实形状一致；实测 envelope 无 null |
| `delivered_at` 保守不动 | `client.rs:93-100` 无 `skip`；`asOutboxEntry` 用 `readNullableString`（`ipc.ts:423`），缺失键会抛错，故「显式 null」是必需契约 | 契约忠实 |
| 与既有模式一致 | base 版 `lib.rs` 已有 9 处 `skip_serializing_if`（`SystemStatus` 的 015 语义，`tc024` 钉死），本次沿用同一机制 | 非新机制 |

真实 daemon 验证（迁移后 `event.replay(after_cursor=0, limit=1000)`）：envelope 键为 `{aggregate_id, aggregate_type, causation_id, correlation_id, cursor, event_id, event_type, occurred_at, payload, source}`，**null 字段 0 个**；outbox 行键恰 6 个且 `delivered_at` 存在。

### 2.2 六个攻击面复验（head 上）

| # | 面 | 关键证据 | 判定 |
|---|---|---|---|
| 1 | `system.getStatus` extras 有界/脱敏 | 行上限 `daemon.rs:100`（10）；投影 6 字段 `daemon.rs:1174-1195`；`recent(10)` + `lease_owner_present` 布尔 `daemon.rs:271-281`；`OutboxRow` 不含 payload/last_error `outbox.rs:79-93`。实测 extras 键 = `{event_cursor,last_append,outbox}`，`last_append` 键 3 个，outbox 行键 6 个，全响应中 `payload_json/last_error/token` 命中 0 | PASS |
| 2 | `event.replay` 参数/上限/预算 | 白名单 `daemon.rs:1546-1557`；`as_i64` 严格整数 `:1558-1573`；`u32::try_from` 负值归 0 再拒 `:1574`；`validate_replay_request` `cursor.rs:59-67` 于 `daemon.rs:1575-1582` 调用；`page_limit=min(50)` `cursor.rs:70-72`；`LIMIT ?2` 索引区间 `events.rs:139-183`；desktop 侧独立校验 `lib.rs:673-695`。17 类畸形参数全部 `IPC_INVALID_ARGUMENT`、无 `result`、无 panic；越界 i64 被拒 | PASS |
| 3 | `event.replay` 预算 | 实测 5 次 7.77–9.22 ms（预算 800 ms，`runtime.rs:30`） | PASS |
| 4 | lease 不可伪造/劫持 | 领取与终结的 owner 均来自 daemon 自身 `instance_id`，无任何 IPC 参数可达；`CLAIMABLE` 同时用于 SELECT/UPDATE `outbox.rs:59-65,159-205`；终结要求 `state='processing' AND lease_owner=?2` `:228-240`；`deliver` 同 guard `:265-285` | PASS |
| 5 | `dispatch_unknown` 恰好一次 / 无重复投递 | 实测：A 实例留下 2 条 `processing/attempts=0` 行；B 实例两次 tick 各终结 1 条（unknown 事件 1→2），第 3 次 tick `duplicate` 且 unknown 计数仍为 2；终结行 `state=dispatch_unknown,attempts=1,lease_owner=NULL`。payload 仅 `{outbox_id,idempotency_key,reason="action_not_registered"}` 三字段 | PASS |
| 6 | 无破坏性删除 | 新增 SQL 仅 INSERT/UPDATE/SELECT（对 events/outbox/idempotency 三处 SQL 检索 `DELETE`/`DROP`/`TRUNCATE` = 0 命中）；实测 post-shutdown 表集合完整 | PASS |
| 7 | 错误码稳定、不回显调用方串（L1）/不泄 token 路径 | 除 L1 外全部为固定文案；daemon 日志仅 `code=`（实测日志中 "forged" 出现 0 次、`panic` 0 次、`/Users/` 0 次、token 0 次）；`event.replay` 存储失败文案固定 `daemon.rs:1594` | PASS（L1 见 §3） |
| 8 | 轮询不放大（DoS 面） | 实测 30 次 `system.getStatus`：events 0→1、outbox 0→1（事件 id 含 `aggregate_id`，同实例重复观测只产生 duplicate，幂等键吸收） | PASS |

### 2.3 新测试不削弱任何东西

- `tc041_success_an_omitted_optional_envelope_field_is_not_emitted_as_null`（`lib.rs:1078-1135`）与 `tc106_shutdown_leaves_every_outbox_row_for_the_successor`（`daemon.rs:2462-2563`）均位于 `#[cfg(test)] mod tests` 内。
- `daemon.rs` 中 `cfg(test)` 仅 1 处（`:1628`，模块边界）；生产函数 `dispatch_pass/record_state/event_envelope` 无测试分支。
- `lib.rs` 中 `cfg(test)` 仅 `:749`、`:1210` 两个测试模块边界；`client.rs:348` 的 `#[cfg(test)] shutdown` 为 base 既有（`git show f4e28265` 可证），生产走 `shutdown_via`（`client.rs:397`、`bridge.rs:125`），本次未改动。
- 新测试只断言「应当发生的行为」，未添加任何测试专用开关、环境变量或短路分支。

### 2.4 契约/放行面/依赖/CI

| 检查 | 结果 |
|---|---|
| `contracts/` 零 diff | `git diff --name-only f4e28265..HEAD -- contracts/` 为空 |
| 五处放行原子 7→8 | `ipc.ts:12-20`、`ipc.test.ts:53-78`、`COMMANDS/ALIASES` + `generate_handler!` + 负向断言 `lib.rs:1148-1170,1381-1415`、`build.rs:199-203`、`capabilities/system-ipc.json`（仅追加 `allow-event-replay`，无通配）、`permissions/system-ipc.toml:46-50`（无 deny 删除）、`autogenerated/event.replay.toml` |
| 无通配/无 subscribe | 新测试与实测 `event.subscribe` → `IPC_UNKNOWN_METHOD`，capability 中无 `subscribe`/`*` |
| 依赖 | 仅新增本地 path `maestro-application`（`desktop/Cargo.toml:44`、`Cargo.lock` 单条本地包）；root 工作区锁文件与 `package.json` 未动 |
| `unsafe` | 新增代码 0 处 |
| CI/守卫/AC/scenario | `.github/`、`tests/`（除证据目录）、`scripts/`、`migrations/`、`docs/tasks/` 零 diff；`python3 tests/test_document_contracts.py` 与 `test_client_validation_contracts.py` 均 PASS |

## 3. 发现（分级）

| ID | 级别 | 位置 | 描述 | 影响/可达性 |
|---|---|---|---|---|
| L1 | LOW（**未修复，原样保留**） | `src-tauri/desktop/src/daemon.rs:1555`（`EventReplay has an undeclared field: {extra}`）；同类 `:1604`（未知方法回显 method 名） | 错误 message 原样拼接调用方提供的键名（含 `\n` 时实测返回 `…: x\n[maestro-daemon] forged`，长度无上限） | 受管 UI 只发 `after_cursor/limit`（`ipc.ts:965-990`），不可从 UI 触发；daemon 日志只记 `code=`（实测 0 次回显），无日志注入；UI 侧 `redactDiagnosticText` + React 转义 + CR/LF 压平（`DiagnosticsPage.tsx:450-452,475`）。建议改稳定 reason token，1.7.0 处理 |
| L2 | LOW（未修复） | `src-tauri/desktop/src/lib.rs:571-583,584-660` | 「只读」`event.replay` 在 `no_runtime_file｜shutdown_completed｜heartbeat_stale` 三种 reason 下会 `supervisor.spawn()` 拉起真实 daemon（每请求 ≤800 ms + 一次 `SPAWN_WAIT_MS`） | 与 015 `system.getStatus` 自动拉起同源，非新增权限；`spawn()` 以子进程句柄去重、`InstanceLock` 防双实例；`crash_suppressed/connect_refused/probe_timeout/lock_held/spawn_failed` 明确不拉起（`:1137-1147` 反证）。建议 1.7.0 显式化语义 |
| L3 | LOW（未修复） | `contracts/commands.yaml` `EventReplay` 无聚合过滤；实现 `daemon.rs:324-338` | `event.replay` 覆盖整张 `events` 表，无 `aggregate_type/aggregate_id` 过滤 | 当前表内仅 `daemon.health.changed`（payload `previous_state/state`）与 `outbox.dispatch.unknown`（payload 三字段，实测），**零现实敏感数据**。业务事件入表前需加 scope |
| I1 | INFO（未修复） | `src-tauri/crates/maestro-infrastructure/src/sqlite/events.rs:210-225` | `latest_by_type` 无 `event_type` 索引 → 每次 `system.getStatus` 全表扫描 | 实测 30 次轮询最大 16.9 ms；线性劣化，非安全漏洞 |
| I2 | INFO（未修复） | `src-tauri/crates/maestro-infrastructure/src/sqlite/outbox.rs:310,370` | `attempts: row.get::<_,i64>(4)?.max(0) as u32` 超 `u32::MAX` 截断（非饱和） | 需 ~4.29e9 次领取，不可达 |
| I3 | INFO（未修复） | `daemon.rs:1174-1195`、`ipc.ts:415-425` | 投影 `action` 取 `outbox.event_type` 原文，Rust/TS 只做字符串校验，无枚举白名单 | 当前仅 daemon 以常量写入，无注入面 |
| I4 | INFO（未修复） | `maestro-application/src/events/outbox.rs:87` | 文档注释错字 `... the only/// value written into ...` | 纯可读性（本轮修的注释在 `:125-132`，非此条） |
| I5 | INFO（**本轮新增**） | `src-tauri/desktop/src/lib.rs:510-519` | 因 `Option` 反序列化把「显式 null」与「缺失」合并为 `None`，再经 `skip_serializing_if` 丢弃，desktop→UI 这一跳不再能区分「daemon 发了 null」与「daemon 没发」。若未来出现违反契约、发 `"schema_version": null` 的 daemon，会被「洗白」为合法的 absent 而非被拒 | 当前 daemon 从不发 null（`event_envelope` 用 `if let Some`，且不写 version 字段），无可达路径；UI 侧仍硬拒 null（`ipc.test.ts:723-733`），纵深防御保留。属可接受的折中，登记为 1.7.0 契约注记 |

## 4. 独立复跑与实测证据（head `16928d44`）

| # | 项 | 结果 |
|---|---|---|
| T1 | `cargo test --workspace`（cwd `src-tauri`） | PASS：adapters 14 / application 33 + 集成 9 / daemon 31 / domain 5 / infrastructure 73 / ipc 3 / ports 2，全 0 failed |
| T2 | `cargo test --manifest-path src-tauri/desktop/Cargo.toml` | PASS：lib 75（较上轮 73 增 2）+ `supervisor_live` 4 |
| T3 | 新增用例定向复跑 | `tc041_success_an_omitted_optional_envelope_field_is_not_emitted_as_null`、`tc106_shutdown_leaves_every_outbox_row_for_the_successor` 均 ok |
| T4 | `python3 tests/test_document_contracts.py` | PASS：commands=143 events=60 schema_defs=240 + 017 additive 守卫 |
| T5 | `python3 tests/test_client_validation_contracts.py` | PASS：tasks=132/AC=373/scenarios=373 |
| P1 | 真实 daemon `system.getStatus` | extras 键 `{event_cursor,last_append,outbox}`；outbox 行键 6 个；禁用词命中 0；第二次 append `duplicate` 且 cursor 不变 |
| P2 | 真实 daemon `event.replay` | 页键恰 `{events,next_cursor}`；envelope 无 null；5 次时延 7.77–9.22 ms |
| P3 | 17 类畸形参数 | 数组/字符串/null params、float/string/bool/负/超 i64 after_cursor、limit 0/负/1001、缺失键、额外 `sql`、含换行键名 → 全部 fail-closed，无 `result`，无 panic；`i64::MAX` 返回空页且 `next_cursor` 不回退（无溢出） |
| P4 | 未知方法 / 错误 token | `IPC_UNKNOWN_METHOD` / `IPC_UNAUTHORIZED` |
| P5 | 300 层嵌套帧 | `IPC_INVALID_FRAME`，进程存活、后续请求正常 |
| P6 | 轮询放大 | 30 次 getStatus：events 0→1、outbox 0→1 |
| P7 | 优雅停机不排空 | `state=STOPPED`、rc=0；停机后 outbox 行仍为 `processing/attempts=0`（含遗留 lease） |
| P8 | 继任者回收 | 2 条孤儿行在 2 次 tick 内各终结一次（unknown 事件 1→2），第 3 次 tick 不再增加；终结行 `attempts=1, lease_owner=NULL` |
| P9 | 日志卫生 | token 出现 0 次、`/Users/` 0 次、`panic` 0 次、`forged` 0 次；`log_schema=maestro.log/1.6.0` 未变 |
| P10 | 工作区状态 | `git status` 仅本任务未跟踪证据目录；无 tracked 改动，无临时文件落入仓库（探针数据均在 `/tmp`） |

## 5. 判定说明

本轮 delta 是纯客户端序列化修复：它把「daemon 没发的可选字段」从错误的 `null` 恢复为「缺失」，与 `$defs/EventEnvelope`（`correlation_id/causation_id: ["string","null"]`、version 字段非 required）以及 `additionalProperties:false` 一致；校验路径完全未变，`delivered_at` 的 null 契约被刻意保留并有单测/TS 双向钉死。新增测试只固化既有生产行为，无测试旁路；契约、五处放行、依赖、CI/守卫零弱化；六类攻击面在真实 daemon 上复验通过。

唯一实质性残留仍是第 1 轮即存在的 **L1**（错误消息回显调用方键名/方法名），属 LOW 且不可从受管 UI 触发、无日志/DOM 注入；L2/L3 为语义与前瞻性设计债。故整体判定 **PASS_WITH_NON_BLOCKING_RESIDUAL**，建议 L1 与 L3 在 1.7.0 一并收敛。本评审未修改源码、未提交、未合并；第 1 轮报告保持原样，本文件为唯一写入。
