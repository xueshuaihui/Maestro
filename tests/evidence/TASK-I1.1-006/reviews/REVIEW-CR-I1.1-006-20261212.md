# REVIEW-CR-I1.1-006-20261212 — 独立代码评审（G-CR）

| 属性 | 值 |
|---|---|
| review_id | `REVIEW-CR-I1.1-006-20261212` |
| 任务 | TASK-I1.1-006（Event Store、Outbox 与 Cursor 基础设施） |
| Gate | G-CR（`code_review`，`required_role: code_reviewer`，`docs/iterations/i1.1/TASK-I1.1-006/TASK-EXECUTION-PLAN.yaml:506-517`） |
| reviewed_head_sha | `eebcef20d6d5de8b5d7c979bfe7d87d1327a65f9` |
| base_sha | `f4e2826542babec9fadf49172a4c2d9975bcda4b`（`origin/main`） |
| 评审日期 | 2026-12-12 |
| 评审方式 | 只读：仅读文件、跑只读/可重复命令与测试；未修改源码、未提交、未合并 |
| 裁定依据 | 冻结计划 `docs/iterations/i1.1/TASK-I1.1-006/TASK-EXECUTION-PLAN.yaml`；PCR `docs/iterations/i1.1/TASK-I1.1-006/PCR-001-diagnostics-read-surface.md`（R2′ 12 条硬约束）；任务卡 `docs/tasks/cards/TASK-I1.1-006.md`；DOC-044；DOC-045 |
| 决策 | **APPROVE**（0 BLOCKER / 0 MAJOR / 6 MINOR / 5 NIT，均见 §5） |

## 1. 命令与退出码

| # | 命令 | 退出码 | 结果摘要 |
|---|---|---|---|
| 1 | `cd src-tauri && cargo fmt --all --check` | **0** | 无 diff（注意：仓库根无 `Cargo.toml`，`cargo fmt --all --check` 必须在该 workspace 根 `src-tauri/` 下执行；在仓库根执行会以 1 退出并提示 could not find `Cargo.toml`，这是仓库布局而非本次变更问题） |
| 2 | `git diff --check f4e28265..eebcef20` | **0** | 无空白/冲突标记 |
| 3 | TEP jsonschema 校验（`jsonschema` Draft 2020-12，`docs/iterations/i1.1/TASK-I1.1-006/TASK-EXECUTION-PLAN.yaml` vs `.maestro/schemas/task-execution-plan.schema.json`） | **0 errors** | 与 PCR §5「Schema V2，0 errors」一致 |
| 4 | `cd src-tauri && cargo test --workspace` | **0** | 全绿 |
| 5 | `cargo test --manifest-path src-tauri/desktop/Cargo.toml` | **0** | 含 `acl_tests`（8 条命令精确相等 + 第九条/删条负例）、`supervisor_live` 4 passed |
| 6 | `pnpm --dir src test` | **0** | 32 passed / 0 failed |
| 7 | `pnpm --dir src run typecheck` | **0** | tsc ×3 全绿 |
| 8 | `python3 tests/test_document_contracts.py` | **0** | `commands=143 events=60 schema_defs=240`；`SystemStatus` 12 声明字段 + `additionalProperties:true` 守卫 PASS |
| 9 | `python3 tests/test_client_validation_contracts.py` | **0** | tasks=132，scenarios=373，verification_methods=6 |

上述 4-9 为评审方为核验证据真实性额外执行的只读命令，不替代 G-AUTO/G-INTEGRATION 的 QA 结论。

## 2. 写范围与零改动核验

| 检查项 | 结论 | 证据 |
|---|---|---|
| 全部变更文件 ⊆ 11 个批准写范围 + `tests/evidence/TASK-I1.1-006/` | PASS | 27 个变更路径逐一归类：`docs/`（`docs/10_IPC_API与事件契约.md`、`docs/SHA256SUMS.txt`）、`src-tauri/crates/maestro-application/src/events/`（5 新文件）、`.../src/lib.rs`、`.../tests/event_store_rules.rs`、`src-tauri/crates/maestro-infrastructure/src/sqlite/`（3 新 + `mod.rs`）、`src-tauri/desktop/`（Cargo.toml/Cargo.lock/build.rs/capabilities/permissions/src×3）、`src/src/features/diagnostics/`、`src/src/shared/api/ipc.ts`、`src/src/ipc.test.ts`、`src/src/app/`、`tests/evidence/TASK-I1.1-006/IMPLEMENTATION-NOTES.md`。写范围定义见 `docs/tasks/cards/TASK-I1.1-006.md:85-96` |
| `contracts/` 零 diff | PASS | `git diff --stat f4e28265..eebcef20 -- contracts/` 为空（命令面仍 143，`$defs` 仍 240，见命令 8 输出） |
| `docs/tasks/tasks.yaml`、`docs/tasks/cards/` 零 diff | PASS | `git diff --stat ... -- docs/tasks` 为空；符合 DOC-045 §1.4（功能分支不得改任务状态） |
| `.github/` 零 diff | PASS | `git diff --stat ... -- .github/` 为空，无 CI/gate 放松 |
| 根 `Cargo.lock` 零 diff | PASS | `git diff --stat ... -- Cargo.lock` 为空 |
| `src-tauri/desktop/Cargo.lock` 仅新增本地 path 包 | PASS | `src-tauri/desktop/Cargo.lock:1844-1848` 新增 `maestro-application 0.1.0`，`:1857` 在 `maestro-desktop` 依赖表加一行；无 crates.io 新增。先例见 `src-tauri/desktop/Cargo.toml:36-40`（017 的 `maestro-daemon`），本次 `:41-44` |
| application crate 仍零依赖、零 IO | PASS | `src-tauri/crates/maestro-application/Cargo.toml:10` 的 `[dependencies]` 为空；`events/` 内无 `std::fs`/`std::io`/`std::time`/`SystemTime` 引用（仅 `std::fmt`）。SHA-256 留在 infrastructure（`src-tauri/crates/maestro-infrastructure/Cargo.toml:12` 的既有 `sha2`） |

## 3. Frozen 计划与卡片一致性

| 检查项 | 结论 | 证据 |
|---|---|---|
| `task_spec_sha256` = `15b443b2…7197` 与卡片 blob 一致 | PASS | 卡片 blob 在 head、base、工作树三处均为 `15b443b20976754972a59927164be80dbe0fba992d363368e3a9780717477197`；计划 `TASK-EXECUTION-PLAN.yaml:3` 同值。**注意**：PCR §5 写的 `task_spec_sha256=de87b394…` 与 `TASK-EXECUTION-PLAN.yaml:336-338`「D-9 卡片 blob = de87b394…」是**过时文本**，与卡片实际 blob 不符；以冻结计划字段 `:3` 与任务指令的 `15b443b2…` 为准。此偏差落在 state/PCR 文档侧，不在本 PR 内（本 PR 未改 PCR/计划），记 NIT-4 |
| 计划 `base_commit` 正确 | PASS（含说明） | `TASK-EXECUTION-PLAN.yaml:4` = `77a1e1d0…`（PR #91 合并点，计划冻结基线），是 PR base `f4e28265` 的祖先；两者之间 5 个提交全部为 `docs/SHA256SUMS.txt`、`docs/iterations/I1.1-session.md`、计划、卡片、`docs/tasks/tasks.yaml`（claim PR #92），**零代码路径变化**，故不构成代码基线漂移。NIT-3 |
| 三条 AC、三条冻结场景、证据项逐字未变 | PASS | 卡片零 diff；计划 `client_validation` 段 `:380-504` 未被本 PR 触及 |

## 4. R2′ 12 条硬约束逐条核验

| # | 约束 | 结论 | 证据 |
|---|---|---|---|
| 1 | extras 有界/只读/脱敏，精确形状，outbox ≤10 | PASS | daemon 只写三个字段：`daemon.rs:1165-1188`；outbox 投影仅 6 字段 `daemon.rs:125-133`、`:1171-1186`；上限常量 `daemon.rs:100`（10）、infra `outbox.rs:38`（PROJECTION_LIMIT=50 为防御上限，daemon 只取 10）、`outbox.rs:262-269`；前端二次拒绝 >10 `src/src/shared/api/ipc.ts:427-433`；单测断言每行恰 6 键 `daemon.rs:2305`；`payload_json`/`last_error` 从不进投影（`sqlite/outbox.rs:55-69`、`:267-268`）。无自由文本（`last_error` 只写固定 token `action_not_registered`，`events/outbox.rs:89`） |
| 2 | 形状按未来 `$defs` 冻结 | PASS | 形状与 1.7.0 债务声明一致：`docs/10_IPC_API与事件契约.md`「V1.6.0 …」段（formalisation paragraph），Rust `client.rs:62-103`、TS `ipc.ts:131-159` 三处描述同一形状 |
| 3 | canonical 原像五元组 + 长度前缀 + sha256 + `evt-`，不含易变字段，固定向量 | PASS | `events/event.rs:183-197`（`len:value` 布局）、`:199-209`（`evt-` + 64hex）、`:29-35`（五字段冻结）；摘要计算在 infra `sqlite/events.rs:51-59`、`:249-260`；固定向量 `events/event.rs:226-230` 与 `sqlite/events.rs:382-394`，两侧同值。评审方独立复算两个预镜像的 SHA-256：`61967267…1168`、`88b418ab…92f1`，**与代码内固定值一致**；`CANONICAL_FIELDS` 不含 `correlation_id`/`causation_id`/`heartbeat_seq`/`occurred_at`（`:297-329`） |
| 4 | 每次观测都尝试 append 并回报 outcome，800ms 内 | PASS | 三条路径全覆盖：inserted/duplicate `daemon.rs:207-233`，skipped（库不存在/打不开）`daemon.rs:240-257`，错误也返回 `skipped` 并带稳定码 `:224-232`；预算沿用 `runtime::PROBE_TIMEOUT_MS=800`（`client.rs` 观测与 `lib.rs:585-587` 的 replay 均用它） |
| 5 | dispatch 由请求 tick 驱动，无后台定时器；shutdown 不排空 outbox | PASS | `dispatch_pass` 唯一调用点 `daemon.rs:274`（在 `observe` 内）；`daemon.rs` 无新增 `thread::spawn`/定时器（新增线程仅既有的 `:737`/`:792`/`:839`）；shutdown 只 `record_state(... STOPPED)`（`daemon.rs:1265`）加注释明确不排空（`:1260-1264`） |
| 6 | 启动回收挂既有恢复 pass，判据 + `correlation_id` 计数日志 | PASS（有收窄，见 MINOR-1） | 紧邻 005 的 `db.recover_stale_processing()`（`daemon.rs:665-668`）后执行 `:676`，日志 `:677-681` 带 `reclaimed=` 与 `correlation_fields(&lock_cid, HOST)`（含 `correlation_id`）。SQL 判据 `sqlite/outbox.rs:111-115` 在 `lease_expires_at <= now OR lease_owner <> current_instance OR NULL` 之上**追加 `attempts = 0`**（见 MINOR-1） |
| 7 | 未知动作唯一终态 + 单条 `outbox.dispatch.unknown` | PASS | `mark_dispatch_unknown_and_append` 单事务、`state='processing' AND lease_owner=?` 护栏（`sqlite/outbox.rs:206-216`），非 owner 返回 `None`（`:217-222`），事件与终态同事务（`:223`）；payload 三字段 `daemon.rs:408-413`，与 `contracts/ipc.schema.json#/$defs/EventPayload_outbox_dispatch_unknown`（required 三字段、`additionalProperties:false`）完全一致；非 owner 拒绝与「只落一次」测试 `sqlite/outbox.rs:616-699` |
| 8 | `min(limit,50)` 且有界 EventPage 严守 `additionalProperties:false` | PASS | 服务端双重收敛：`rule::page_limit`（`events/cursor.rs:70-72`）+ `EventRepository::page` 的 `limit.min(PAGE_LIMIT)`（`sqlite/events.rs:151`）；`event_envelope` 只写声明字段（`daemon.rs:502-535`）；前端严格拒绝未声明字段（`ipc.ts:439-489`）；桌面端 `deny_unknown_fields`（`lib.rs:489-522`）。契约 `$defs/EventPage`、`EventEnvelope` 形状已核对（`additionalProperties:false`，required 8 项均被写入） |
| 9 | 五处放行原子 7→8，保留精确相等与第八/第九负例 | PASS | ①`src/src/shared/api/ipc.ts:13-21`；②`src/src/ipc.test.ts:52-74`（deepEqual 8 + 第九条/`event.subscribe` 负例）；③`lib.rs:1148-1158`（COMMANDS 8）、`:1160-1169`（ALIASES 8）、`:733`（generate_handler）、`:1305-1307`（精确相等）、`:1318-1333`（第九别名 + `event.subscribe`）、`:1384-1414`（第九 handler 与「删一条也必须被拒」）；④`build.rs:202`；⑤`capabilities/system-ipc.json:14` + `permissions/system-ipc.toml:47-51` + `permissions/autogenerated/event.replay.toml`。无通配符、无 deny 授予（`lib.rs:1308-1311`） |
| 10 | 不改 `maestro.log/1.6.0` | PASS | `src/src/shared/api/ipc.ts:66` 仍为 `maestro.log/1.6.0`；新日志行复用 `causation_fields`/`diagnostic_fields`（`daemon.rs:410-412`），实际输出 `log_schema=maestro.log/1.6.0`（`supervisor.rs:950-957`），`cargo test` 中 `daemon.rs:2047`、`lib.rs:974` 断言仍绿 |
| 11 | 不改 `SystemStatus` 12 声明字段与 `additionalProperties:true` | PASS | `contracts/` 零 diff；`tests/test_document_contracts.py` exit 0（`SystemStatus` 字段集/`additionalProperties` 守卫 `:220-273`、`:243-244` 全绿）；Rust 侧仅新增 3 个 `Option` + `skip_serializing_if`（`lib.rs:174-182`），缺省不序列化（单测 `lib.rs:1080-1092`） |
| 12 | 正式化债登记 `docs/10` + session backlog 指针 | PARTIAL（见 MINOR-4） | `docs/10_IPC_API与事件契约.md` 新增 1.7.0 正式化欠账段 + `docs/SHA256SUMS.txt:11` 重算（评审方复算 `48e85786…3103` 一致）；**session backlog 指针缺失**：本 PR 未触及 `docs/iterations/I1.1-session.md`，其中无 `1.7.0`/正式化债条目 |

## 5. 发现（按严重度）

### BLOCKER
无。

### MAJOR
无。

### MINOR

1. **回收判据相对冻结计划被收窄为 `attempts = 0`，中断中的 attempt 无法恢复。**
   `src-tauri/crates/maestro-infrastructure/src/sqlite/outbox.rs:111-115`（`WHERE state='processing' AND attempts = 0 AND (...)`）与 `src-tauri/crates/maestro-application/src/events/outbox.rs:142-166`（`processing && attempts > 0 → Skip`）都加了这个限制；而计划 `TASK-EXECUTION-PLAN.yaml:66` 与 PCR 约束 6（`PCR-...md:49`）只写 `lease_expires_at < now OR lease_owner <> current_instance`。后果：若进程在 `claim`（`outbox.rs:159-178`，attempts 已 +1）与 `mark_dispatch_unknown_and_append`（`:206-216`）之间死亡，该行会永久停在 `processing/attempts=1`，既不回收也不进 `dead_letter`，AC-03「重启后可恢复」在该窗口不成立。006 场景不可命中（场景 03 的 OB1 在崩溃时 `attempts=0`），且代码注释把「一次尝试不再重放」讲清楚了，故不阻断；但需二选一：把计划/PCR 的判据文本就地修订为含 `attempts = 0` 的版本，或在回收后对 `attempts>0` 的行补 `dead_letter`/显式 orphan 记账。建议在 1.7.0 正式化时一并处理。

2. **「shutdown 不排空 outbox」没有自动化变异防护。**
   `daemon.rs:1265` 的注释与实现正确，但无任何 Rust/TS 测试断言 shutdown 后 outbox 行仍在（`daemon.rs:1790-1840` 的 shutdown 测试只查幂等与 key；`daemon.rs:2308-2400` 的重启用例是直接构造崩溃行，不经过 shutdown 路径）。变体「在 shutdown 里 drain outbox」可让全部自动化测试继续绿，只能靠 G-CLIENT 拦截。建议补一条：`system.shutdown` 后断言 `processing` 行数与 state 不变。

3. **`claim_next` 的候选集与认领条件不一致，未来可能饿死队头。**
   `src-tauri/crates/maestro-infrastructure/src/sqlite/outbox.rs:140-152` 的候选 `SELECT` 接受 `retry_wait`（任意 attempts），但 `:159-173` 的 `UPDATE` 要求 `attempts = 0`。一旦有写入方产生 `retry_wait/attempts=1` 行（006 的 registry 为空、不产出该状态，故当前不可达），`claim_next` 会反复选中它、更新 0 行并返回 `None`，`ORDER BY created_at ASC` 之后的所有行都不再被 claimed。建议 `SELECT` 与 `UPDATE` 使用同一 predicate（或 006 明确禁止 `retry_wait`）。

4. **R2′ 约束 12 的 session backlog 指针缺失。** 见 §4 #12。`docs/iterations/I1.1-session.md` 全文无 `1.7.0`/正式化债条目；若按流程由后续 state PR 补，请在本任务的 completion 元数据中显式引用，否则该硬约束只完成一半。

5. **`Health` 的文档注释被新常量「截断」。**
   `src-tauri/desktop/src/client.rs:49-60`：原 `Health` 的文档块（`What one observation concluded…`，`:49-57`）与新增 `OUTBOX_PROJECTION_LIMIT` 的文档（`:58-59`）之间没有空行，形成同一段 doc comment 并挂在常量上；`pub struct Health`（`:134`）因此失去文档，常量则获得了一段描述 `Health` 的注释。纯文档问题，建议拆成两个独立 doc block。

6. **outbox 投影在 dispatch 之前读取，终态回显滞后一个 tick。**
   `daemon.rs:259-273`（append → event_cursor → outbox 投影）先于 `:274` 的 `dispatch_pass`。因此「加入队列的那一 tick 看到 processing/attempts=0」是刻意的，但被同一 tick 结算为 `dispatch_unknown` 的行也要等到**下一次** `system.getStatus` 才可见。场景 03 第 5 步之所以成立，是因为点击 Replay 成功后 App 会补一次 `silentStatus()`（`src/src/app/App.tsx:451`）。建议在 Client Operation Report 里写明「每次 Replay 后 Outbox 表随之刷新一次；若需确认终态请再点 Refresh Health」，避免 verifier 把「看到 pending」误判 FAIL。

### NIT

1. `src-tauri/crates/maestro-application/src/events/outbox.rs:87` 两行 doc 被误并成一行：`It is the only/// value written into ...`（`cargo fmt`/`clippy` 都不报）。
2. `outbox.rs:98-100` 声称租约时间为定宽 `YYYY-MM-DDTHH:MM:SS.mmmZ`，但 daemon 实际写秒精度 `…SSZ`（`src-tauri/desktop/src/runtime.rs:127-134`）。字符串比较仍然安全（同格式定宽），但文档与实现不符。
3. 计划 `base_commit=77a1e1d0` 早于 PR base `f4e28265`（中间 5 个提交仅 docs，零代码漂移）。若团队要求 `base_commit` 必须等于功能分支的实际 fork point，请在 completion 记录里注明，不改代码。
4. PCR §5 与计划 `decision_briefs` 里的 `task_spec_sha256=de87b394…`/`D-9=de87b394…` 已与卡片实际 blob `15b443b2…` 不符（`PCR-001:59`、`TASK-EXECUTION-PLAN.yaml:336-338`）。本 PR 未触及这两个文件，属 state 侧文本陈旧；建议下一次 state PR 校正，避免 G-CR/G-QA 反复对账。
5. `daemon.rs:1225-1266` 的 shutdown 分支仍持 `shared` 互斥锁做数据库 append，而 getStatus 特意先释放锁再做 DB 工作（`daemon.rs:1136-1142`）。shutdown 立刻退出，影响极小，但两者不一致；后续若在 shutdown 前加长 DB 操作需重新审视。

## 6. 测试与变异抗性核验

| 要求 | 结论 | 证据 |
|---|---|---|
| TC-024 成功 + 冲突/失败路径 | PASS | `events/event.rs:232-370`（向量、digest 形状、空身份）、`sqlite/events.rs:396-447`（重复 append 一行一 cursor、易变字段不改 id、真实跃迁另起一行）、`daemon.rs:2270-2303`、`event_store_rules.rs:178-215` |
| TC-026 成功 + 失败/冲突 + 重复入队 + stale-lease 回收 + 非 owner 回收拒绝 + unknown 抑制 | PASS | 重复入队 UNIQUE 吸收 `sqlite/outbox.rs:479-503`；append+outbox 同事务 `:505-535`；活租不可认领/死主立即回收 `:537-562`；非 owner 不可终结且不可 deliver `:672-699`；unknown 只落一次、后续 pass attempts 不变 `:616-670`；daemon 端重启回收+单条 unknown `daemon.rs:2308-2398` |
| TC-041 成功 + 有界分页 + 畸形参数 | PASS | `sqlite/events.rs:449-497`（60 行分两页、空页回显、尾页、`after=-1/limit=0` 拒绝）；`events/cursor.rs:100-153`；`daemon.rs:2143-2255`；`lib.rs:1055-1100` |
| 固定 `event_id` 向量 | PASS | 两处固定向量 + 评审方独立 SHA-256 复算一致（§4 #3） |
| 变异：常量 `event_id` → 会红 | PASS | `sqlite/events.rs:417-447` 的 `assert!(!again.inserted)`/`count==1` 与 `events/event.rs:262-273` 的固定 digest 断言 |
| 变异：绕过去重（去掉 `ON CONFLICT DO NOTHING`）→ 会红 | PASS | `sqlite/events.rs:396-415`、`sqlite/outbox.rs:505-535`（单测直接断言行数） |
| 变异：移除启动回收 → 会红 | PASS | `sqlite/outbox.rs:564-584`、`daemon.rs:2337-2346` |
| 变异：shutdown 排空 outbox → 会红 | **FAIL（无自动化覆盖）** | 见 MINOR-2；仅 G-CLIENT 场景 03 能发现 |

## 7. 无行为/契约弱化核验

- 卡片、`tasks.yaml`、`.github/`、`contracts/` 全零 diff（§2）→ 无 AC 文本、场景文本、证据项、gate、CI 放松。
- 无新增 method、无新增 event type、无 migration/表结构变更：`contracts/` 零 diff + `tests/test_document_contracts.py` 输出 `commands=143 events=60 schema_defs=240`；`sqlite/events.rs`、`sqlite/outbox.rs`、`sqlite/idempotency.rs` 只使用 `contracts/schema.sql:650-724` 的既有表。
- 新依赖仅 `maestro-application` 本地 path（`src-tauri/desktop/Cargo.toml:41-44`），根 `Cargo.lock` 不变，application crate 零依赖零 IO（§2）。
- 用户可见行为增量限于 AC/PCR 授权范围：Diagnostics 新增 `Event / Outbox (diagnostics)` 区块（`DiagnosticsPage.tsx:418-470`），`system.getStatus` 新增三个只读 extras，`event.replay` 由「已声明未实现」变为「已声明已实现」。附注（NIT-3 之外）：`event.replay` 在 `no_runtime_file`/`shutdown_completed`/`heartbeat_stale` 三种 reason 下会拉起真实 daemon（`src-tauri/desktop/src/lib.rs:568-575`、`:606-631`），这与既有 `system.getStatus` 冷启动语义一致（`App.tsx:533-537` 注释），但 `docs/10` 未写明，建议补一句以免 verifier 把场景 01/03 的实例序列误读。

## 8. 结论

**APPROVE。**

- 0 BLOCKER / 0 MAJOR：满足 DOC-044 §2「CR 无 Blocker/Critical」的通过条件；写范围、契约零改动、五处 7→8 精确相等守卫、AC-01/02/03 与三条冻结场景的真实可达性均成立。
- 6 个 MINOR 均为「补测/补文档/未来隐患/回显时序」级别，不改变本任务的 AC 语义，也不改变契约：建议 MINOR-1、MINOR-2、MINOR-3、MINOR-4 在合并后的 1.7.0 正式化或紧跟的补丁任务中关闭；MINOR-5、MINOR-6 可在同批小改中顺手修。
- NIT 5 条可随任意后续提交修正。
- 本报告覆盖的 head 为 `eebcef20d6d5de8b5d7c979bfe7d87d1327a65f9`；任何新 Head SHA 都使本评审失效，需重跑 G-CR（DOC-044 §4）。

### G-CR 证据字段

- `review_id`：`REVIEW-CR-I1.1-006-20261212`
- `reviewed_head_sha`：`eebcef20d6d5de8b5d7c979bfe7d87d1327a65f9`
- `findings`：BLOCKER 0 / MAJOR 0 / MINOR 6 / NIT 5（§5）
- `decision`：APPROVE
- `write_scope_diff`：27 个路径全部落在 11 个批准写范围 + `tests/evidence/TASK-I1.1-006/` 内；`contracts/`、`docs/tasks/tasks.yaml`、`docs/tasks/cards/`、`.github/`、根 `Cargo.lock` 零 diff（§2）
