# REVIEW-CR2-I1.1-006-20261212 — 独立代码评审（G-CR，round 2）

| 属性 | 值 |
|---|---|
| review_id | `REVIEW-CR2-I1.1-006-20261212` |
| 任务 | TASK-I1.1-006（Event Store、Outbox 与 Cursor 基础设施） |
| Gate | G-CR（`code_review`，`required_role: code_reviewer`，`docs/iterations/i1.1/TASK-I1.1-006/TASK-EXECUTION-PLAN.yaml:506-517`） |
| reviewed_head_sha | `1feeadbefcd1af78eba30815867dd653ef63acc9` |
| base_sha | `f4e2826542babec9fadf49172a4c2d9975bcda4b`（`origin/main`） |
| 上一轮 | `REVIEW-CR-I1.1-006-20261212`（head `eebcef20`，APPROVE，6 MINOR / 5 NIT） |
| 评审日期 | 2026-12-12 |
| 评审方式 | 只读：仅读文件、跑只读/可重复命令与测试；未修改源码、未提交、未合并。报告仅写入本文件 |
| 裁定依据 | 冻结计划 `TASK-EXECUTION-PLAN.yaml`；PCR `PCR-001-diagnostics-read-surface.md`（R2′ 12 条硬约束）；任务卡 `docs/tasks/cards/TASK-I1.1-006.md`；DOC-044 |
| 决策 | **APPROVE**（0 BLOCKER / 0 MAJOR / 2 MINOR（1 新 1 旧未在本轮范围）/ 7 NIT） |

## 1. 命令与退出码

| # | 命令 | 退出码 | 结果摘要 |
|---|---|---|---|
| 1 | `cd src-tauri && cargo fmt --all --check` | **0** | 无 diff |
| 2 | `git diff --check f4e28265..1feeadbe` | **0** | 无空白错/冲突标记 |
| 3 | TEP jsonschema（Draft 2020-12，计划 vs `.maestro/schemas/task-execution-plan.schema.json`） | **0 errors**（进程退出 0） | 0 errors |
| 4 | `cd src-tauri && cargo test --workspace` | **0** | 170 passed / 0 failed（round-1 为 167，+3 为本轮新增） |
| 5 | `cargo test --manifest-path src-tauri/desktop/Cargo.toml` | **0** | 73 + 4（`supervisor_live`）passed |
| 6 | `pnpm --dir src test` | **0** | 32 passed / 0 failed |
| 7 | `pnpm --dir src run typecheck` | **0** | tsc ×3 全绿 |
| 8 | `python3 tests/test_document_contracts.py` | **0** | `commands=143 events=60 schema_defs=240`；SystemStatus 12 字段 + `additionalProperties:true` 守卫 PASS |
| 9 | `python3 tests/test_client_validation_contracts.py` | **0** | tasks=132 / acceptance_criteria=373 / scenarios=373 |
| 10 | `python3 tests/test_schema_invariants.py` | **0** | `foreign_key_check []`，SQL 不变量全 PASS |
| 11 | `python3 tests/test_task_readiness.py` | **0** | `spec_ready=132 lifecycle_ready=7 lifecycle_claimed=1`（与 claim 态一致） |
| 12 | `python3 tests/test_doc_encoding.py` | **0** | 3173 文件 UTF-8 严格解码 PASS |
| 13 | `cd docs && shasum -a 256 -c SHA256SUMS.txt` | **0** | 833/833 OK（含本轮重算的两行） |

4-13 为评审方独立复核证据真实性，不替代 G-AUTO/G-INTEGRATION。

## 2. round-1 发现处置核验（grounded in `eebcef20..1feeadbe`）

本轮 delta 仅 9 个文件：`docs/10_IPC_API与事件契约.md`、`docs/SHA256SUMS.txt`、`docs/iterations/I1.1-session.md`、`events/outbox.rs`、`tests/event_store_rules.rs`、`sqlite/outbox.rs`、`desktop/src/client.rs`、`desktop/src/daemon.rs`、`IMPLEMENTATION-NOTES.md`。全部落在批准写范围内。

| 发现 | 处置 | 核验结论与证据 |
|---|---|---|
| MINOR-1 回收判据被 `attempts = 0` 收窄 | fixed | **VALID**。回收 SQL 已是纯析取 `WHERE state = 'processing' AND (lease_owner IS NULL OR lease_owner <> ?1 OR lease_expires_at IS NULL OR lease_expires_at <= ?2)`，无 `attempts` 谓词（`src-tauri/crates/maestro-infrastructure/src/sqlite/outbox.rs:138-141`）；纯镜像 `claim_decision` 删除 `attempts > 0 → Skip` 分支，`processing` 仅由租约决定（`src-tauri/crates/maestro-application/src/events/outbox.rs:145-165`），`reclaim_predicate` 与 SQL 逐条同构（`:99-116`，含 `lease_owner = None` / `lease_expires_at = None` 两个 orphan 分支）。终态保护仍在：`CLAIMABLE` 只匹配 `pending`/`retry_wait`/`processing`（`:59-64`），`delivered`/`dispatch_unknown`/`dead_letter`/`cancelled` 永不进入；本实例活租仍递延（纯层 `:347-356` 的 `Skip` 断言 + SQL `lease_owner <> ?1`）。单赢家：仍是**一条** 带谓词的 `UPDATE ... attempts = attempts + 1`（`:186-198`），事务内 SELECT 后校验；`claimed == 0` 返回 `None`，不再"选中即认领"。回归测试三条真实存在并跑绿：`tc026_a_stranded_processing_attempt_is_reclaimed_exactly_once`（seed `processing/attempts=1/死主` → claim 成功、`attempts=2`、owner 转移、第二 pass 为 `None` 且 `attempts` 仍 2，`:634-666`）、`tc026_startup_reclaim_recovers_a_stranded_attempt`（`attempts=2` → `pending` → 可认领 → `attempts=3`，`:668-700`）、纯层 `tc026_a_stranded_attempt_is_reclaimed_under_the_frozen_predicate` 与 `event_store_rules::tc026_boundary_a_foreign_owner_on_a_live_lease_is_still_reclaimed`。静态变异核对：把 `attempts = 0` 重新加回，上述四条全部 RED（seed 行无法被选中/更新 0 行、纯层返回 `Skip`、启动回收计数变 0）。 |
| MINOR-3 候选集与认领条件不一致 | fixed | **VALID**。单一常量 `CLAIMABLE`（`:42-64`）被 `format!` 同时插入候选 `SELECT`（`:169-176`）与认领 `UPDATE`（`:186-194`），两处谓词字符串同源，无法再漂移；参数序 `?1=instance, ?2=now, ?3=lease_expires_at, ?4=outbox_id` 与 `params![...]` 对齐（`:188-190`、`:196-198`）。饥饿回归测试 `tc026_a_retry_wait_head_cannot_starve_the_rows_behind_it`（`:702-741`：老 `retry_wait/attempts=1` 头 + 新 `pending` 尾 → 两 pass 各认领一次、第三 pass `None`，头 `attempts` 递增为 2）。静态变异：恢复 `attempts = 0` 守卫 → 头部 `SELECT` 命中而 `UPDATE` 0 行 → `.expect("the head is claimable")` RED。 |
| MINOR-5 `Health` doc 被常量截断 | fixed | **VALID**。`What one observation concluded…` 文档块已回到 `pub struct Health` 正上方（`src-tauri/desktop/src/client.rs:126-136`），`OUTBOX_PROJECTION_LIMIT` 独占两行 doc（`:49-51`），中间由 `LastAppend` 结构自然分隔，无粘连。 |
| MINOR-4 session backlog 指针缺失 | fixed | **VALID**。`docs/iterations/I1.1-session.md:495-505` 新增「TASK-I1.1-006 正式化债 backlog 登记」，逐字复述 `event_cursor` / `last_append` / `outbox` 的冻结形状与 ≤10 上限，并声明 1.7.0 原地正式化、禁止 payload/`last_error` 原文；`docs/SHA256SUMS.txt:11`、`:52` 两行重算字节一致（评审方独立复算 `d6fc5bf1…e833`、`bd64ccfc…0d38`，`shasum -c` 833/833 OK）。`docs/10_IPC_API与事件契约.md:73` 同步把"每行最多一次自然尝试"改为"健康尝试每行至多一次"，并显式写明判据不含 `attempts`、`processing/attempts > 0` 行必须可回收——文档与实现现已一致。 |
| MINOR-6 终态回显滞后一个 tick | documented, not changed | **理由技术上成立，且未弱化 AC-03**。① 冻结场景 `CLIENT-TASK-I1.1-006-03` step 2（计划 `:475-476`）逐字要求入队 tick 观测到 `State=processing / Lease owner=IA / Attempts=0`；若把投影放到 `dispatch_pass` 之后，同一请求即反映 post-dispatch 态，该 frozen step 不可复现。② `dispatch_pass` 每 tick 至多结算一行（`daemon.rs:340-356` 单次 `claim_next`），二次读取会造成 `event_cursor`/`last_append` 为 dispatch 前、`outbox` 为 dispatch 后的混合快照。③ 终态仍由真实点击可见：`event.replay` 成功后客户端确实再发一次真实 `system.getStatus`（`src/src/app/App.tsx:451` → `silentStatus` `:270-286`，结果经 `HEALTH_UPDATED` 驱动 Outbox 表 `DiagnosticsPage.tsx:414`/`:469`），另有 1500ms 真实轮询（`App.tsx:49`、`:477-479`）兜底，故 AC-03「Replay/刷新后可看到终态」在真实点击下成立，无需后台定时器、不违反 PCR 约束 5。理由已落在代码处（`daemon.rs:139-146`）与证据文件（`IMPLEMENTATION-NOTES.md:218`）。 |
| MINOR-2 shutdown 不排空的变异防护 | not in this round | 未变更（`daemon.rs` 仅 +9 行 doc），仍为开放的自动化缺口，随补丁任务关闭。见 §5 MINOR-1。 |

## 3. 全 diff 在 head 的复验（frozen plan + R2′）

| 检查项 | 结论 | 证据 |
|---|---|---|
| 写范围（11 个卡片 scope / 19 个计划 scope + evidence） | PASS | `git diff --name-only f4e28265..1feeadbe` = 28 路径，逐条归属：`docs/`（10_IPC、SHA256SUMS、iterations/I1.1-session.md）、`maestro-application/src/events/`×5 + `src/lib.rs` + `tests/`、`maestro-infrastructure/src/sqlite/`×4、`desktop/`（Cargo.toml/lock、build.rs、capabilities、permissions×3、src×3）、`src/src/{app,features/diagnostics,ipc.test.ts,shared/api/ipc.ts}`、`tests/evidence/TASK-I1.1-006/`。新增的 `docs/iterations/I1.1-session.md` 落在卡片 `docs/` scope（卡片 `:92`）内，非越界 |
| `contracts/` / `docs/tasks` / `.github/` / 根 `Cargo.lock` / `src-tauri/Cargo.lock` 零 diff | PASS | 五条 `git diff --stat` 均为空；`commands=143 events=60 schema_defs=240` 不变 |
| 三条 AC、三条冻结场景逐字未变 | PASS | 卡片零 diff；计划（含 `client_validation` 段 `:380-504`）不在 28 路径内，零 diff |
| D-9 `15b443b2…7197` | PASS | 卡片字节在 base、`eebcef20`、head、工作树四处均 `15b443b20976754972a59927164be80dbe0fba992d363368e3a9780717477197`；计划 `:3` 同值 |
| 五处放行原子 7→8 + 精确相等负例 | PASS | ①`src/src/shared/api/ipc.ts:12-21`；②`src/src/ipc.test.ts:52-74`（deepEqual 8 + 第九条/`event.subscribe` 负例）；③`lib.rs:1148-1169`（COMMANDS/ALIASES 各 8）、`:725-734`（generate_handler 8）、`:1305-1315`（capabilities 精确相等 + 无通配/无 deny）、`:1316-1334`（第九别名与 `event.subscribe` 负例）、`:1333-1340`（build.rs AppManifest 精确相等）、`:1389-1414`（第九 handler 负例）；④`build.rs:195-204`；⑤`capabilities/system-ipc.json:8-15` + `permissions/system-ipc.toml:48-51` + `permissions/autogenerated/event.replay.toml`。桌面 `acl_tests` 全绿 |
| 日志身份 `maestro.log/1.6.0` | PASS | `src/src/shared/api/ipc.ts:66`、断言 `daemon.rs:2056`、`lib.rs:974`、`tests/supervisor_live.rs:162`，均未改 |
| `SystemStatus` 12 声明字段 + `additionalProperties:true` | PASS | `contracts/` 零 diff；`tests/test_document_contracts.py` exit 0（`:220-273`、`:243-244` 守卫 PASS） |
| application crate 零依赖零 IO | PASS | `Cargo.toml` 未改（`[dependencies]` 空）；`events/` 仍无 `std::fs`/`std::io`/`std::time`；本轮 SQL/时间仍留在 infrastructure |
| 新依赖 | PASS | 两个 lock 零 diff，无 crates.io 新增 |

## 4. 本轮变更的正确性复核（新增逻辑专项）

| 关注点 | 结论 |
|---|---|
| 终态不可被新 predicate 命中 | PASS：`CLAIMABLE` 仅覆盖 `pending`/`retry_wait`/`processing`，`attempts` 递增后 `tc026_an_unknown_action_terminates_once_with_one_event`（`:795-849`）与场景 03 step 6「再点三次 Replay 状态/attempts 不变」仍成立 |
| 活租不被自己抢回 | PASS：同实例 `lease_expires_at > now` → `Skip`；`tc026_a_live_lease_is_not_claimable_but_a_dead_owner_is` 已把"第二 pass 无候选"的时限参数由 `LATER` 收紧为 `NOW`（`:579-586`），断言的其实是"后继活租"，语义更准 |
| 单赢家 / 无双重尝试 | PASS：SELECT 与 UPDATE 同事务、UPDATE 带同谓词；`stranded` 测试第二 pass 为 `None` 且 `attempts` 保持 2 |
| 回收后不再滞留 | PASS：回收只改 `state/lease_*`，保留 `attempts`，随后可被认领（`attempts=3` 断言） |
| 纯层与 SQL 同构 | PASS：`pending/retry_wait → Claim` 两侧一致；`processing` 由 `reclaim_predicate` 唯一决定，NULL 分支两侧都有 |
| 无新表/新列/新 migration | PASS：仅用 `contracts/schema.sql` 既有 outbox 列；`test_schema_invariants.py` exit 0 |

## 5. 发现（按严重度）

### BLOCKER
无。

### MAJOR
无。

### MINOR

1. **（沿用 round-1 MINOR-2，本轮未在修复清单内）「shutdown 不排空 outbox」仍无自动化变异防护。**
   `src-tauri/desktop/src/daemon.rs:1274`（`record_state(..., STOPPED)`）注释正确，但无 Rust/TS 断言 `system.shutdown` 后 outbox 行 state/attempts 不变。变体"在 shutdown 里 drain"仍可让全部自动化测试保持绿。建议在补丁任务补一条断言。非阻断。

2. **（新）`ClaimDecision::Skip` 的文档仍在描述已被删除的"attempts 已记账"理由。**
   `src-tauri/crates/maestro-application/src/events/outbox.rs:128-129`：「Leave the row alone: it is terminal, **or an attempt is already recorded**, or a live lease is still held.」而本轮恰是把 `attempts` 从判定中移除（`:145-165`）。纯文档问题、不影响行为与 AC，但它正描述本轮被修掉的偏差，后续读者可能据此把 `attempts = 0` 守卫加回（即 MINOR-1 的回归路径）。建议改为"terminal，或仍持活租"。建议在本批小改中顺手修（与 round-1 NIT-1 同处一段）。

### NIT

1. `src-tauri/crates/maestro-application/src/events/outbox.rs:87` 两行 doc 仍被误并为一行（`It is the only/// value written into ...`），`cargo fmt`/`clippy` 不报（沿用 round-1 NIT-1）。
2. `events/outbox.rs:99` 声称租约格式为定宽 `YYYY-MM-DDTHH:MM:SS.mmmZ`，daemon 实际写秒精度 `…SSZ`（`desktop/src/runtime.rs`）；比较仍安全，文档与实现不符（沿用 round-1 NIT-2）。
3. 计划/PCR 判据写 `lease_expires_at < now`（严格），代码为 `<= ?2`（含 `lease_expires_at IS NULL`、`lease_owner IS NULL` 两个 orphan 分支）：**超集**，边界 `now == expiry` 时更早回收，方向偏安全，但与冻结文本不是逐字相等。建议 1.7.0 把计划/PCR 文本改为 `<=` + NULL 分支，免得后续 G-CR 反复对账（`sqlite/outbox.rs:138-141`）。
4. `next_attempt_at` 在全仓 SQL 中从未被读取（仅 INSERT 写 NULL）。`retry_wait` 行本轮起在任意 `attempts` 都可立即认领，即"退避时间被忽略"。006 无 producer 写 `retry_wait`，当前不可达；登记为未来 retry 策略债。
5. 去掉 `attempts` 守卫后，无 `dead_letter` 升级路径：一条反复结算失败的行会每 `LEASE_TTL_MS`（10 min）被重新认领，`attempts` 无上界。与冻结判据一致，属未来重试策略债，建议 1.7.0 处理。
6. `claim_decision(..., _attempts: u32, ...)`（`events/outbox.rs:150`）保留了已无意义的公开参数，仅为稳定调用点；建议 1.7.0 一并移除，避免"参数存在即有人使用"的误读。
7. `sqlite/outbox.rs:785` 注释「Expired self lease: reclaimed too.」下断言的是 `0`（该行已被前一步回收成 `pending`），注释与断言不符。
8. 沿用 round-1 NIT-3/NIT-4：计划 `base_commit=77a1e1d0` 早于 PR base `f4e28265`（中间 5 提交零代码漂移）；PCR §5 与计划 `decision_briefs` 的 `task_spec_sha256=de87b394…` 与卡片实际 `15b443b2…` 不符（本 PR 未触碰这两处）。

## 6. 变异抗性复核（本轮新增）

| 变异 | 是否变红 | 证据 |
|---|---|---|
| 回收/认领重新加 `attempts = 0` | 是（4 条） | `sqlite/outbox.rs:634-700`、`:702-741`；`events/outbox.rs` 纯层测试；`event_store_rules.rs:357-383` |
| 只改候选 `SELECT` 不改 `UPDATE`（或反之） | 是 | 二者共用 `CLAIMABLE`，`starvation` 测试必然踩中 |
| 回收改回只认死主/不看 `lease_expires_at` | 是 | `tc026_reclaim_leaves_a_healthy_self_lease_alone`（`:770-793`） |
| 认领退化为无谓词 UPDATE（丢单赢家） | 是 | `stranded` 第二 pass `None` + `claims exactly once` 断言 |
| shutdown 排空 outbox | **否（无自动化）** | §5 MINOR-1，仍仅靠 G-CLIENT 场景 03 |

## 7. 结论

**APPROVE。**

- 0 BLOCKER / 0 MAJOR：满足 DOC-044 §2；写范围合规（28 路径全部落在批准 scope）、契约/任务/CI 零 diff、五处 7→8 精确相等守卫完整、D-9 与计划字段一致、三条冻结场景与 AC 文本逐字未变。
- round-1 MINOR-1/3/4/5 的修复**实质成立且有变异抗性**：判据回到计划纯析取、候选与认领共用单一谓词、`Health` 文档复位、session backlog 指针与 SHA256SUMS 齐备。
- round-1 MINOR-6 的"documented-not-changed"理由技术上正确，AC-03 未被弱化（终态在真实 Replay 后续 `getStatus` 或 1500ms 真实轮询下可见）。
- 余下 2 MINOR（shutdown 变异防护、`Skip` 文档陈旧）+ 8 NIT 均为补测/文档/未来隐患级别，不改变 AC 语义、不改变契约、不阻断合并。
- 本报告覆盖的 head 为 `1feeadbefcd1af78eba30815867dd653ef63acc9`；任何新 Head SHA 都使本评审失效（DOC-044 §4）。

### G-CR 证据字段

- `review_id`：`REVIEW-CR2-I1.1-006-20261212`
- `reviewed_head_sha`：`1feeadbefcd1af78eba30815867dd653ef63acc9`
- `findings`：BLOCKER 0 / MAJOR 0 / MINOR 2 / NIT 8（§5）
- `decision`：APPROVE
- `write_scope_diff`：28 个路径全部落在 11 个卡片写范围（含 `docs/`、`tests/`）内；`contracts/`、`docs/tasks`、`.github/`、根 `Cargo.lock`、`src-tauri/Cargo.lock` 零 diff（§3）
