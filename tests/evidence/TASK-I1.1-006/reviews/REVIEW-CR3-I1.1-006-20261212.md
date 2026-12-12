# REVIEW-CR3-I1.1-006-20261212 — 独立代码评审（G-CR，final round）

| 属性 | 值 |
|---|---|
| review_id | `REVIEW-CR3-I1.1-006-20261212` |
| 任务 | TASK-I1.1-006（Event Store、Outbox 与 Cursor 基础设施） |
| Gate | G-CR（`code_review`，`docs/iterations/i1.1/TASK-I1.1-006/TASK-EXECUTION-PLAN.yaml:506-517`） |
| reviewed_head_sha | `16928d44fa1ecdaa31294efe1fc49bae2feac74c` |
| base_sha | `f4e2826542babec9fadf49172a4c2d9975bcda4b`（`origin/main`） |
| 上一轮 | `REVIEW-CR2-I1.1-006-20261212`（head `1feeadbe`，APPROVE，2 MINOR / 8 NIT）、`REVIEW-CR-I1.1-006-20261212`（head `eebcef20`，APPROVE，6 MINOR） |
| 本轮增量 | `1feeadbe..16928d44`，6 个路径 |
| 触发动因 | G-CLIENT 在真实 GUI 上每次点击 `Replay events` 都渲染 `IPC_ERROR — schema_version must be an integer >= 1` |
| 评审日期 | 2026-12-12 |
| 评审方式 | 只读：仅读文件、跑只读/可重复命令与测试；变异实验全部在 `/tmp` 的 HEAD 克隆中做（见 §5），未改本工作树源码、未提交、未合并 |
| 裁定依据 | 冻结计划 `TASK-EXECUTION-PLAN.yaml`；PCR `PCR-001-diagnostics-read-surface.md`（R2′ 12 条硬约束）；任务卡 `docs/tasks/cards/TASK-I1.1-006.md`；DOC-044 |
| 决策 | **APPROVE**（0 BLOCKER / 0 MAJOR / 0 MINOR / 8 NIT） |

## 1. 命令与退出码（本轮独立实跑，macOS x86_64 / rustc 1.98.1）

| # | 命令 | 退出码 | 结果摘要 |
|---|---|---|---|
| 1 | `cd src-tauri && cargo fmt --all --check` | **0** | 无 diff |
| 2 | `git diff --check` | **0** | 工作树无空白错 |
| 3 | `git diff --check f4e28265..16928d44` | **0** | 全 diff 无空白错/冲突标记 |
| 4 | TEP jsonschema（Draft 2020-12，反序列化后的计划 vs `.maestro/schemas/task-execution-plan.schema.json`） | **0**（`error_count=0`） | 计划零 error |
| 5 | `cd src-tauri && cargo test --workspace` | **0** | 170 passed / 0 failed（14+33+9+31+5+73+3+2） |
| 6 | `cargo test --manifest-path src-tauri/desktop/Cargo.toml` | **0** | 75 lib（本轮 73→75）+ 4 `supervisor_live` passed |
| 7 | `cargo clippy --workspace --all-targets -- -D warnings` | **0** | `Finished`，无 warning |
| 8 | `pnpm --dir src test` | **0** | 32 passed / 0 failed（node 子测试 41+） |
| 9 | `pnpm --dir src run typecheck` | **0** | tsc ×3 全绿 |
| 10 | `python3 tests/test_document_contracts.py` | **0** | `commands=143 events=60 schema_defs=240`；SystemStatus 12 字段守卫 PASS |
| 11 | `python3 tests/test_client_validation_contracts.py` | **0** | tasks=132 / acceptance_criteria=373 / scenarios=373 |
| 12 | `python3 tests/test_schema_invariants.py` | **0** | SQL/FK 不变量全 PASS |
| 13 | `python3 tests/test_task_readiness.py` | **0** | `spec_ready=132 lifecycle_ready=7 lifecycle_claimed=1`（与 claim 态一致） |
| 14 | `python3 tests/test_doc_encoding.py` | **0** | 3247 文件 UTF-8 严格解码 PASS |
| 15 | `python3 tests/test_ci_plan_sync_guard.py` | **0** | CI/计划同步守卫 PASS |
| 16 | `cd docs && shasum -a 256 -c SHA256SUMS.txt` | **0** | 833/833 OK |

10-16 为评审方独立复核证据真实性，不替代 G-AUTO/G-INTEGRATION。

## 2. 增量 diff（`1feeadbe..16928d44`，6 路径）的成分分析

| 路径 | 性质 | 是否改变行为 |
|---|---|---|
| `src-tauri/desktop/src/lib.rs` | 4 条 `serde` 属性 + 结构体 doc + 1 条新单测 | **是**，唯一的行为改动（见 §3） |
| `src-tauri/desktop/src/client.rs` | 纯 doc（`OutboxEntry` 的 `delivered_at` 例外说明） | 否 |
| `src-tauri/desktop/src/daemon.rs` | 纯测试（`mod tests` 内 +110 行） | 否 |
| `src-tauri/crates/maestro-application/src/events/outbox.rs` | 纯 doc（`ClaimDecision::Skip`） | 否 |
| `src/src/ipc.test.ts` | 纯测试（+47 行） | 否 |
| `tests/evidence/TASK-I1.1-006/IMPLEMENTATION-NOTES.md` | 证据笔记 + 架构修正（arm64→x86_64） | 否 |

`src/src/shared/api/ipc.ts` 本轮 **零 diff**（`git diff 1feeadbe..16928d44 -- src/src/shared/api/ipc.ts` 为空），即前端校验器未被放宽。6 个路径全部已在 round-2 的 28 路径集合内，**没有新增路径**。

## 3. 序列化修复：正确性、完备性、契约忠实性

### 3.1 根因与修法（逐条核对代码）

- 命令返回值就是 wire：`event_replay` 返回 `Result<EventPageView, CommandError>`（`src-tauri/desktop/src/lib.rs:672-709`），Tauri 用 serde 序列化该结构体，因此 view 的 `serde` 属性直接决定发给前端（`invoke` 结果）的字节。
- daemon 侧确实**省略**可选键：`event_envelope` 只在 `Some` 时插入 `correlation_id` / `causation_id`，且从不写 `contract_version` / `schema_version`（`src-tauri/desktop/src/daemon.rs:511-543`）。
- 旧写法只有 `#[serde(default)]`：只影响**反序列化**；把 `None` 回写给前端就是 `null`。前端 `asEventEnvelope` 对 `schema_version !== undefined` 走严格分支（`src/src/shared/api/ipc.ts:478-483`），`null` 必然抛 `schema_version must be an integer >= 1` —— 与 G-CLIENT 观察到的文案逐字一致。
- 修法：四个 `Option` 字段改为 `#[serde(default, skip_serializing_if = "Option::is_none")]`（`src-tauri/desktop/src/lib.rs:504-521`）。`default` 保留（仍可读省略的入站页），`skip` 只作用于出站。**没有**放宽校验，**没有**让任何一层接受 `null`。

### 3.2 完备性审计：006 改动的 client 面逐个过

| 出站结构 | 字段 | 现状 | 判定 |
|---|---|---|---|
| `EventEnvelopeView`（006 新增） | `correlation_id`/`causation_id`/`contract_version`/`schema_version` | 本轮加 `skip` | **修好**；schema 中前两者 `["string","null"]` 且非 required，后两者为纯 `integer`/`string` 且非 required → 省略合法、`null` 非法（`contracts/ipc.schema.json#/$defs/EventEnvelope`） |
| `EventPageView` | 无 `Option` | — | 无需改 |
| `SystemStatus`（含 006 三个 extras） | 11 个 `Option` 全部 `skip_serializing_if` | 早已如此（`lib.rs:159-181`） | 无需改 |
| `OperationResult` | 2 个 `Option`，均 `skip` | 早已如此（`lib.rs:217-223`） | 无需改 |
| `client::LastAppend` | 无 `Option` | — | 无需改 |
| `client::OutboxEntry.delivered_at` | `Option<String>`，**故意保留 `null`** | 未改 | **正确**，见 3.3 |
| `db.rs` 的 `Db*Result`（005/016 面，非 006） | 多个 `Option` 无 `skip` | 未改 | **正确**：前端用 `readNullableString` 读它们（`ipc.ts:744/760-762/778`），键必须存在 |

结论：修复**完整**，且**精准**——若按"绝不输出 `null`"一刀切改掉 `db.rs`，会立刻打断 `db.getStatus` 的既有契约（`readNullableString` 对缺键直接抛错）。本轮只碰 006 的 view，边界判断准确。

### 3.3 `delivered_at: null` 不是同一个 bug（契约忠实性）

- `readNullableString`（`src/src/shared/api/ipc.ts:685-690`）：`null` → `null`；非 string（含 `undefined`）→ 抛 `must be a string or null`。即前端**要求这个键存在**。
- 冻结形状把它声明为可空：`docs/10_IPC_API与事件契约.md:75` 明写 `delivered_at: string|null`；PCR-001 §R2′ 约束 1 与计划 `:119`、`:355` 都把 `delivered_at` 列为该行六个字段之一。
- SEC 证据 `tests/evidence/TASK-I1.1-006/security/SEC-I1.1-006-20261212.md:56` 断言 outbox 行的键集合**恰好**是这六个键——若省略 `delivered_at`，该证据与 `asOutboxEntry` 会同时失效。
- 因此 `null` 在这里是"契约规定"，不是"桌面发明"。新 doc（`src-tauri/desktop/src/client.rs:84-91`）把这条例外的理由写在结构体上方，与 `EventEnvelopeView` 的说明互相指向，读代码即可分辨两种情形。

### 3.4 回归测试是否真会因回退而红（怎么做的方法见 §5）

| 测试 | 直接回退后的行为 | 结论 |
|---|---|---|
| `desktop::tests::tc041_success_an_omitted_optional_envelope_field_is_not_emitted_as_null`（`lib.rs:1078-1140`） | M1（只删 `schema_version` 的 skip）→ **RED**；M2（删四条 = 还原线上 bug）→ **RED** | 非空测；断言直接绑在 serde 属性上 |
| `ipc.test.ts`「TC-041 boundary: an absent optional version is accepted, an explicit null is not」（`src/src/ipc.test.ts:708-750`） | M4（把前端校验器放宽为接受 `null`）→ **RED** | 能锁住"用放宽校验器来消灭报错"这条错误修法 |

注意（见 §8 N1）：TS 测试**不能**观察到 Rust 侧的属性回退——它是前端契约测试，不与 Rust 共享进程。真正会因回退而红的是那条 Rust 单测（M1/M2 已实测）。

## 4. 全 diff 在 head 的复验（冻结计划 + R2′）

| 检查项 | 结论 | 证据 |
|---|---|---|
| 28 路径 ⊆ 批准写范围 | **PASS** | `git diff --name-only f4e28265..16928d44` 恰好 28 条，逐条落在卡片 11 个 scope（`docs/tasks/cards/TASK-I1.1-006.md:85-96`）内：`docs/`（10_IPC、SHA256SUMS、iterations/I1.1-session.md）、`maestro-application/src/events/`×5 + `src/lib.rs` + `tests/`、`maestro-infrastructure/src/sqlite/`×4、`desktop/`（Cargo.toml/lock、build.rs、capabilities、permissions×3、src×3）、`src/src/{app,features/diagnostics,ipc.test.ts,shared/api/ipc.ts}`、`tests/evidence/` |
| `contracts/`、`docs/tasks/`、`docs/tasks/cards/`、`.github/`、根 `src-tauri/Cargo.lock` | **零 diff** | 五条 `git diff --name-only` 均为 0；`commands=143 events=60 schema_defs=240` 不变 |
| D-9 一致 | **PASS** | 卡片 blob 在 base 与 head 均 `15b443b20976754972a59927164be80dbe0fba992d363368e3a9780717477197`（`shasum -a 256` 两处一致）；计划 `TASK-EXECUTION-PLAN.yaml:3` 同值；claim 记录 `docs/tasks/tasks.yaml`（`claim.task_spec_sha256`）同值；`docs/iterations/I1.1-session.md:493` 同值 |
| 五处 7→8 精确相等 + 负例 | **PASS** | ①`src/src/shared/api/ipc.ts:12-21`；②`src/src/ipc.test.ts:52-74`（deepEqual 8 + 「第九条/`event.subscribe` 不可达」负例）；③`lib.rs:1220-1242`（`COMMANDS`/`ALIASES` 各 8）、`:735-744`（`generate_handler` 8）、`:1366-1420`（capabilities 精确相等、无通配/无 deny、第九 alias 与 `allow-event-subscribe` 负例、AppManifest 精确相等）、`:1452-1480`（第九 handler 负例、少一条负例）；④`build.rs:195-204`；⑤`capabilities/system-ipc.json:8-15` + `permissions/system-ipc.toml:48-51` + `permissions/autogenerated/event.replay.toml`。桌面 `acl_tests` 全绿 |
| 日志身份 `maestro.log/1.6.0` | **PASS** | `ipc.ts:66`、`supervisor.rs:894`、断言 `lib.rs:984`、`daemon.rs:2056`、`supervisor_live.rs:162` 全未改 |
| `SystemStatus` 12 声明字段 + `additionalProperties:true` | **PASS** | `contracts/` 零 diff；`test_document_contracts.py` exit 0（12 字段守卫 PASS） |
| 三条 frozen client scenarios 逐字未变 | **PASS** | 计划与卡片均零 diff（`client_validation` 段不在 28 路径内） |
| 无 AC/gate/CI 弱化 | **PASS** | `.github/` 零 diff；计划零 diff（gate 定义、AC 文本未动）；`test_ci_plan_sync_guard.py` exit 0；`scenarios=373` 不变 |
| application crate 零依赖零 IO | **PASS** | `Cargo.toml` 未改；`events/` 无 `std::fs`/`std::io`/`std::time` |
| 无新 crates.io 依赖 | **PASS** | 两个 lock 零 diff（`desktop/Cargo.lock` 只 +1 本地 path 包 `maestro-application`） |
| 证据笔记架构修正 | **PASS** | 实机 `uname -m = x86_64`、`rustc 1.98.1`，修正后的表述准确 |

## 5. 变异实验（方法：HEAD 克隆 + 独立 target，工作树零改动）

做法：`git clone --no-checkout <worktree> /tmp/mut-clone && git checkout --detach 16928d44`，另把工作树 `src-tauri/target` 与 `src/dist`（build 产物，非源码）克隆进临时目录，`CARGO_TARGET_DIR=/tmp/mut-006-target`；每轮变异后 `git checkout --` 复位。**本工作树源码未被修改**（`git status --porcelain` 只显示 evidence 目录未跟踪）。

| # | 变异 | 目标 | 实测结果 |
|---|---|---|---|
| — | 无变异基线 | `tc041_success_an_omitted_…` | **ok**（74 filtered），clone 与工作树一致 |
| M1 | 只删 `schema_version` 的 `skip_serializing_if`（= 线上 bug 的最小形态） | 同上 | **RED**：`schema_version must be omitted, never serialised as null: {...\"schema_version\":null}` |
| M2 | 删掉 `EventEnvelopeView` 内全部 4 条 skip（= 回退整个修复） | 同上 | **RED**：wire 复现 `..."causation_id":null,...,"contract_version":null,"schema_version":null`，正是 G-CLIENT 看到的形态 → 证明诊断与线上一致 |
| M3 | 在 shutdown 分支 `record_state` 后插入 `node.events.observe(&correlation_id)`（= QA 存活变异 P5「shutdown 排空」） | `tc106_shutdown_leaves_every_outbox_row_for_the_successor` | **RED**：`the graceful stop must not dispatch a due row`，`left: Some("dispatch_unknown") / right: Some("pending")` |
| M4 | 把前端 `asEventEnvelope` 的 `schema_version` 守卫放宽为接受 `null`（= 错误修法） | `TC-041 boundary: an absent optional version…` | **RED**（`# pass 40 / # fail 1`，该条 `not ok 35`） |

M4 仅在 `/tmp/tsmut`（`src/dist` 的编译产物副本，`{...}` 加 `{ "type": "module" }`）上执行，`node --test dist/ipc.test.js` 基线 41 pass，变异后 40 pass / 1 fail。

## 6. shutdown-no-drain 测试的实质性与"未扭曲生产代码"

- 测试体：`src-tauri/desktop/src/daemon.rs:2462-2563`，位于 `mod tests` 内（diff hunk 头 `@@ -2450,4 +2450,114 @@ mod tests {`）。
- 它做了真实的事：向真实迁移后的 SQLite 直接 `enqueue` 两行（`processing` + 本实例 `inst-1` 活租；`pending` 到期行，`daemon.rs:2477-2506`），发真实 `system.shutdown`（`:2514-2525`），再重开库断言：两行 state/attempts 不变（`:2529-2548`）、无任何行落终态（`:2549-2556`）、行数恰好 3（= 2 种子 + stop 自己的 `RUNNING→STOPPED` 行）、且**没有** `outbox.dispatch.unknown` 事件（`:2557-2563`）。
- 语义覆盖三种可能变异：①drain 派发 → `pending` 变 `dispatch_unknown`（M3 实测红）；②只 claim 不结算 → `pending` 变 `processing` 且 `attempts=1`，断言同时命中；③在 stop 里做无条件回收/结算 → `inst-1` 活租行被翻动，首条断言命中。
- **未扭曲生产代码**：本轮 `daemon.rs` 的 +110 行全部在 `mod tests`；shutdown 分支本轮零改动（生产逻辑仍是 `record_state` 后不排空，`daemon.rs:1270-1275`，注释与行为一致）。测试只用了既有 helper（`dispatch`/`frame`/`migrated_node`/`node`）与既有只读仓储方法（`state_of`/`recent`/`count`，`sqlite/outbox.rs:341`、`:302`、`:275`），没有新增 `#[cfg(test)]` 生产分支、没有新增测试专用钩子。

## 7. 前两轮 MINOR/NIT 的处置复核（在 head 上核验）

| 项 | 处置 | 结论 |
|---|---|---|
| CR1 MINOR-1 回收判据被 `attempts = 0` 收窄 | fixed（round 2） | **仍成立**。SQL 为纯析取、无 `attempts` 谓词（`sqlite/outbox.rs:133-148`）；纯层 `claim_decision` 中 `processing` 只由 `reclaim_predicate` 决定（`events/outbox.rs:149-168`）；`reclaim_predicate` 仍是 owners/NULL/expiry 三支（`:110-120`）。本轮未触碰 |
| CR1 MINOR-3 候选集与认领条件不一致 | fixed（round 2） | **仍成立**。单一常量 `CLAIMABLE`（`sqlite/outbox.rs:47-62`）被 `SELECT`（`:169-176`）与 `UPDATE`（`:185-194`）共用，参数 `?1..?4` 对齐 |
| CR1 MINOR-5 `Health` doc 被常量截断 | fixed（round 2） | **仍成立**。`What one observation concluded…` 仍直接贴在 `pub struct Health` 上方（`client.rs:126-137`）；本轮新增 doc 落在 `OutboxEntry`（`client.rs:84-91`），未再粘连 |
| CR1 MINOR-4 正式化债指针 | fixed（round 2） | **仍成立**。`docs/10_IPC_API与事件契约.md:75` 明确 `delivered_at: string|null` 与 ≤10 上限；`docs/iterations/I1.1-session.md:495-505` backlog 条目存在；文档本轮零改动，因此 SHA256SUMS 仍有效（833/833 OK） |
| CR1 MINOR-6 终态滞后一 tick | documented, not changed | **仍成立**。理由在 `daemon.rs:135-147`（读序在 dispatch 之前、PCR 约束 5 禁止后台定时器、二次读取会混合快照）+ 客户端 `event.replay` 成功后再发 `system.getStatus`（`App.tsx:451`）与 1500ms 真实轮询兜底；AC-03 未弱化 |
| CR2 MINOR-1 shutdown 排空无自动化防护 | fixed（本轮） | **关闭**。M3 实测该变体被打红（§5）；PCR 约束 6 现有一条真实回归测试对应 |
| CR2 MINOR-2 `Skip` 文档仍描述已删除的"attempts 已记账" | fixed（本轮） | **关闭**。新 doc 明确 "terminal, or `processing` under a live lease held by *this* instance"，并写明 `attempts` 永不参与判定、判据是纯析取（`events/outbox.rs:128-134`），与 `:149-168` 实现逐字一致 |

## 8. 发现

### BLOCKER

无。

### MAJOR

无。增量中唯一的逻辑改动是 4 条 serde 属性，其余为 doc 与测试；170 单测 / 75+4 桌面测试 / 32 前端测试全绿，`clippy -D warnings` 与 `fmt --check` 干净。

### MINOR

无。

### NIT

1. **（新）跨语言回归链不是端到端**：Rust 单测断言"wire 里没有 `:null`"，TS 测试断言"absent 接受 / null 拒绝"，两者各自在自己语言内成立，但没有一条测试把桌面序列化后的字节喂给 `asEventPage`（语言边界所致）。因此 TS 测试无法发现 Rust 侧属性被回退。当前由 Rust 断言（M1/M2 实测红）承担该职责，覆盖充分；若将来要更强的锁，可在 Rust 侧直接断言 JSON 形状对齐 `contracts/ipc.schema.json` 的 `properties` 键集。非阻断。
2. `events/outbox.rs:87` 两行 doc 仍被误并为一行（`It is the only/// value written into ...`），`fmt`/`clippy` 不报（沿用 round-1 NIT-1）。
3. 判据文档仍写严格 `<`：`events/outbox.rs:17`（模块 doc）、`:109`（`reclaim_predicate` doc）为 `lease_expires_at < now`，实现为 `<=` 且多两个 NULL 分支（超集，方向偏安全）。与 round-2 NIT-3 同源，建议 1.7.0 把计划/PCR/doc 统一为 `<=` + NULL 分支。
4. `events/outbox.rs:98` 声称租约格式定宽 `YYYY-MM-DDTHH:MM:SS.mmmZ`，daemon 实际写秒精度 `…SSZ`（比较仍安全，沿用 round-1 NIT-2）。
5. `next_attempt_at` 在全仓 SQL 中从未被读取（仅 INSERT 写 NULL），`retry_wait` 行起立即可认领——006 无 producer 写该状态，登记为未来重试策略债。
6. 无 `dead_letter` 升级路径：反复失败的行每 `LEASE_TTL_MS`（10 min）被重新认领，`attempts` 无上界。与冻结判据一致，属 1.7.0 债。
7. `claim_decision(..., _attempts: u32, ...)`（`events/outbox.rs:159` 附近）保留已无意义的公开参数，建议 1.7.0 一并移除。
8. `sqlite/outbox.rs:785` 注释「Expired self lease: reclaimed too.」下断言的是 `0`（该行已被前一步回收），注释与断言不符；以及计划 `base_commit=77a1e1d0` 早于 PR base `f4e28265`、PCR §5 与计划 `decision_briefs` 的 `task_spec_sha256=de87b394…` 与卡片实际 `15b443b2…` 不符（本 PR 未触碰这两处，沿用 round-1 NIT-3/NIT-4）。

## 9. 结论

**APPROVE。**

- **0 BLOCKER / 0 MAJOR**：满足 DOC-044 §2。修正是对症的最小改动（4 条 `skip_serializing_if`），前端校验器未被放宽（`ipc.ts` 本轮零 diff，`schema_version` 严格分支在 `ipc.ts:478-483` 原样保留），`delivered_at: null` 属契约明示的可空字段而非同类缺陷（`docs/10:75`、`readNullableString`）。
- **回归测试非空**：M1/M2 实测把线上 bug 精确复现并打红（wire 出现 `causation_id/contract_version/schema_version: null`）；M4 证明 TS 测试能挡住"放宽校验器"这条错误修法。
- **shutdown-no-drain 测试真实**：M3 实测排空变异被打红（`pending → dispatch_unknown`），且生产代码为零改动、无测试专用钩子。
- 前两轮全部 MINOR 已关闭且在本 head 复核有效；本轮无新增 MINOR。
- 28 路径全在批准 scope，`contracts/`、`docs/tasks/`、`docs/tasks/cards/`、`.github/` 与两个 `Cargo.lock` 零 diff，D-9 四处同值，五处 7→8 精确相等含负例，`maestro.log/1.6.0`、`SystemStatus` 12 字段、三条冻结场景逐字未动，无 AC/gate/CI 弱化。
- 本报告覆盖的 head 为 `16928d44fa1ecdaa31294efe1fc49bae2feac74c`；任何新 Head SHA 都使本评审失效（DOC-044 §4）。
- 建议（非阻断，任一后续补丁处理即可）：清掉 §8 的 NIT 1-8，其中 NIT 1（跨层锁）与 NIT 3（`<` vs `<=` 文档）最值得在 1.7.0 正式化时一并处理。

### G-CR 证据字段

- `review_id`：`REVIEW-CR3-I1.1-006-20261212`
- `reviewed_head_sha`：`16928d44fa1ecdaa31294efe1fc49bae2feac74c`
- `base_sha`：`f4e2826542babec9fadf49172a4c2d9975bcda4b`
- `findings`：BLOCKER 0 / MAJOR 0 / MINOR 0 / NIT 8（§8）
- `decision`：APPROVE
- `commands`：`cargo fmt --all --check` 0、`git diff --check` 0（工作树与 `f4e28265..16928d44` 两次）、TEP jsonschema 0 errors、`cargo test --workspace` 0（170）、桌面 crate 0（75+4）、`clippy -D warnings` 0、`pnpm test` 0（32）、`typecheck` 0、7 个 python 守卫 0、`shasum -c` 0（833/833）
- `mutation_evidence`：M1/M2/M3/M4 均红（§5）；变异仅在 `/tmp` 克隆中执行，工作树源码零改动
- `write_scope_diff`：28 路径全部落在卡片 11 个写范围内；`contracts/`、`docs/tasks/`、`docs/tasks/cards/`、`.github/`、根 `src-tauri/Cargo.lock` 零 diff
