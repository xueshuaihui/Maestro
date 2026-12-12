# QA-I1.1-006-20261212 — 独立 QA 验证（G-AUTO + G-INT）

| 项 | 值 |
|---|---|
| 任务 | TASK-I1.1-006 — Event Store、Outbox 与 Cursor 基础设施 |
| 闸门 | `G-AUTO`（automated_unit_lint_typecheck）、`G-INT`（integration_contract_regression） |
| 验证角色 | `qa_verifier`（独立于 implementer 与 code reviewer） |
| PR | #93 |
| 被测 Head SHA | `1feeadbefcd1af78eba30815867dd653ef63acc9` |
| Base SHA | `f4e2826542babec9fadf49172a4c2d9975bcda4b`（`git merge-base --is-ancestor` → 0） |
| Worktree | `/Users/xuesh/www/Maestro-worktrees/TASK-I1.1-006`（分支 `feature/TASK-I1.1-006/claim-i1.1-006-...`） |
| 时间（UTC） | 2026-12-12T13:36Z – 13:52Z |
| 环境 | macOS Darwin 26.6.2 / x86_64；`rustc 1.98.1`；`cargo 1.98.1`；`node v22.23.4`；`pnpm 12.5.1`；`Python 3.13.12`；`jsonschema 4.26.0`；`PyYAML 6.0.4` |
| 变更范围 | 未修改任何仓库源文件、未 commit、未 merge；仅新增本报告 |

---

## 1. 判定摘要

| 闸门 / 测试 ID | 判定 | 依据 |
|---|---|---|
| **G-AUTO** | **PASS** | 全部 7 条任务卡命令 + 6 条扩展守卫均 exit 0；170 + 77 + 92 个测试通过，0 失败 |
| **G-INT** | **PASS** | 契约零改动（143 commands / 60 events / 240 $defs / 四载体 1.6.0）、`contracts/`、`docs/tasks/`、`.github/`、`migrations/` 对 base 零 diff、TEP schema 0 error、833 行摘要 OK |
| TC-024 | **PASS** | 成功 + 冲突/重复路径见 §4 |
| TC-026 | **PASS** | 成功 + 失败/冲突 + 恢复（死主 reclaim、非 owner 拒绝、unknown 单终态）见 §4 |
| TC-041 | **PASS** | 成功 + 边界（50 上限、空页回显）+ 畸形参数拒绝见 §4 |
| TC-105 / TC-106 / TC-109 | **NOT_TESTED（GUI 面）** | 单元层在 `cargo test` 全绿；真实客户端 GUI 证据归 `G-CLIENT`（`client_operation_verifier`），见 §5 |
| `G-CLIENT` / `G-E2E` / `G-CR` / `G-SEC` | 不在本次委托范围 | 需独立角色（真实 Windows 11 x64 + WebView2 GUI、进程表、安全审查） |

**结论：在 Head `1feeadbe` 上，G-AUTO 与 G-INT 均判 PASS。** 唯一负面发现是 F-01（存活变异体，属测试覆盖缺口，不构成产品缺陷），另附 F-02（注释过度声明）。

---

## 2. G-AUTO 命令矩阵（在 Head `1feeadbe` 逐条原样执行）

| # | 命令 | 工作目录 | Exit | 计数 / 结果 | 日志 |
|---|---|---|---|---|---|
| A1 | `cargo test --workspace` | `src-tauri/` | **0** | **170 passed / 0 failed**（adapters 14、application lib 33、`event_store_rules` 9、daemon 31、domain 5、infrastructure 73、ipc 3、ports 2；doc-tests 7 组 0） | `/tmp/qa006/cargo-test.log` |
| A2 | `cargo clippy --workspace --all-targets -- -D warnings` | `src-tauri/` | **0** | 0 warning / 0 error（`Finished dev profile`） | `/tmp/qa006/clippy.log` |
| A3 | `cargo fmt --all --check` | `src-tauri/` | **0** | 0 行输出（无 diff） | `/tmp/qa006/fmt.log` |
| A4 | `cargo test --manifest-path src-tauri/desktop/Cargo.toml` | repo root | **0** | **77 passed / 0 failed**（lib 73 + `supervisor_live` 4） | `/tmp/qa006/desktop-test.log` |
| A5 | `pnpm --dir src test` | repo root | **0** | **92 passed / 0 failed**（`node --test` 60 + vitest 组件 32）；含 “IPC allowlist contains exactly the eight implemented commands”、“WP-04 negative: a ninth command and event.subscribe stay unreachable” | `/tmp/qa006/pnpm-test.log` |
| A6 | `pnpm --dir src run typecheck` | repo root | **0** | 3 次 `tsc --noEmit`（base / web / node）全通过 | `/tmp/qa006/typecheck.log` |
| A7 | `python3 tests/test_document_contracts.py` | repo root | **0** | `commands=143 events=60 schema_defs=240 tasks=132 cards=132 requirements=91 tests=108 pages=30` + PASS 全段 | `/tmp/qa006/test_document_contracts.log` |
| A8 | `python3 tests/test_schema_invariants.py` | repo root | **0** | `foreign_key_check []`、`ALL INVARIANT TESTS PASSED` | `/tmp/qa006/test_schema_invariants.log` |
| A9 | `python3 tests/test_client_validation_contracts.py` | repo root | **0** | `tasks=132, acceptance_criteria=373, scenarios=373, methods=6, iterations=11, sessions=10` | `/tmp/qa006/test_client_validation_contracts.log` |
| A10 | `python3 tests/test_task_readiness.py` | repo root | **0** | `total=132 spec_ready=132 lifecycle_ready=7 ...` | `/tmp/qa006/test_task_readiness.log` |
| A11 | `python3 tests/test_doc_encoding.py` | repo root | **0** | `UTF-8 strict decode: 3174 files`，跳过 405 个二进制载荷 | `/tmp/qa006/test_doc_encoding.log` |
| A12 | `python3 scripts/ci_plan_sync.py` | repo root | **0** | `PASS (17 steps mirror ci.yml, cargo.lock digest current)` | `/tmp/qa006/ci_plan_sync.log` |

> 说明：A1/A4 均为真实 SQLite 临时文件 + 真实 `MigrationRunner`（`src-tauri/crates/maestro-infrastructure/src/sqlite/events.rs:321`、`outbox.rs:427`），非 mock。

---

## 3. G-INT 契约与集成回归矩阵

| # | 检查 | 命令 | 结果 | 证据 |
|---|---|---|---|---|
| I1 | `docs` 摘要完整性 | `cd docs && shasum -a 256 -c SHA256SUMS.txt` | **exit 0**，**833 行 OK / 0 FAILED** | `/tmp/qa006/shasum.log` |
| I2 | TEP JSON Schema（draft 2020-12） | `Draft202012Validator.check_schema` + `iter_errors`（见 §7 复现） | **exit 0**，`errors=0` | `/tmp/qa006/tep_jsonschema.log` |
| I3 | 空白/冲突标记 | `git diff --check` / `git diff --check f4e2826..HEAD` | **均 exit 0** | — |
| I4 | `contracts/` 零 diff | `git diff --stat f4e2826..HEAD -- contracts/` | **0 行** | — |
| I5 | `docs/tasks/` 零 diff | 同上 `-- docs/tasks/` | **0 行**（任务卡未变，D-9 卡片 sha 保持） | — |
| I6 | `.github/` 零 diff | 同上 `-- .github/` | **0 行**（CI 计划未改） | — |
| I7 | `migrations/` 零 diff（附加） | 同上 `-- migrations/` | **0 行**（无新 migration，schema 仍 1.4.0） | — |
| I8 | 契约计数不变量 | A7 输出 | `143 / 60 / 240` 不变；四载体 1.6.0（`tests/test_document_contracts.py` 全绿） | `/tmp/qa006/test_document_contracts.log` |
| I9 | 放行面精确 8 条 | A1（`src-tauri/desktop/src/lib.rs:1148-1168` 的 `COMMANDS`/`ALIASES: [&str; 8]`）+ A5 | `event.replay` 五处放行齐备：`src/src/shared/api/ipc.ts:12-21`、`src-tauri/desktop/src/lib.rs:662` 与 `:733`、`src-tauri/desktop/build.rs:202`、`capabilities/system-ipc.json:14`、`permissions/system-ipc.toml:48-50`、`permissions/autogenerated/event.replay.toml:4-11` | 见左列行号 |
| I10 | 负向探针仍在 | A1（`lib.rs:1316-1326`、`:1389-1404` “第九条必须被拒”）+ A5（`src/src/ipc.test.ts:68`） | 全部通过，未弱化为子集判断 | 见左列行号 |
| I11 | 无通配符放行 | `grep '"\*"'` 于 capability / system-ipc.toml / autogenerated | **无匹配**（grep exit 1）；`system-ipc.toml` 无 `deny` 权限 | — |
| I12 | 015/016/017 回归 | A1（daemon 31）+ A4（db 与 supervisor 共 73 + `supervisor_live` 4） | 全绿；`Supervisor::call_if_running` 的 `event.replay` 只读分支 `src-tauri/desktop/src/lib.rs:583-640` 不复活已死 daemon | `/tmp/qa006/desktop-test.log` |

---

## 4. TC-024 / TC-026 / TC-041 映射（成功 + 失败/冲突/边界/恢复）

### TC-024 — 确定性 `event_id` 与同 id 幂等追加

| 层级 | 测试名 | 路径 | 路径类型 | 命令 |
|---|---|---|---|---|
| 规则（原像/摘要） | `tc024_preimage_is_the_pinned_length_prefixed_layout` | `src-tauri/crates/maestro-application/src/events/event.rs:233` | 成功（固定向量） | `cd src-tauri && cargo test -p maestro-application tc024_` |
| 规则 | `tc024_event_id_is_the_pinned_digest_with_the_prefix` | `event.rs:263` | 成功 | 同上 |
| 规则 | `tc024_the_digest_shape_is_checked_not_trusted` | `event.rs:276` | 失败（大写字/短摘要/非 hex） | 同上 |
| 规则 | `tc024_volatile_fields_are_not_part_of_the_identity` | `event.rs:297` | 成功（correlation/causation/heartbeat/occurred_at 不入 id） | 同上 |
| 规则 | `tc024_empty_identity_is_rejected` | `event.rs:332` | 失败（4 个空身份字段 → `EVENT_INVALID_IDENTITY`） | 同上 |
| 规则 | `tc024_outbox_identifiers_are_derived_from_the_event_id` / `tc024_a_foreign_id_cannot_be_used_as_an_event_id` | `src-tauri/crates/maestro-application/src/events/idempotency.rs:82` / `:100` | 成功 / 失败 | 同上 |
| SQLite | `tc024_the_fixed_vector_matches_the_application_preimage` | `src-tauri/crates/maestro-infrastructure/src/sqlite/events.rs:382` | 成功（字节串 + 摘要 + id） | `cd src-tauri && cargo test -p maestro-infrastructure tc024_` |
| SQLite | `tc024_append_then_duplicate_keeps_one_row_and_one_cursor` | `events.rs:397` | **冲突/重复**（一行一 cursor，回读既有 cursor） | 同上 |
| SQLite | `tc024_a_volatile_field_cannot_change_the_id` | `events.rs:418` | 冲突（易变字段不同 → 仍 `Duplicate`） | 同上 |
| SQLite | `tc024_the_latest_event_of_a_type_is_readable_for_state_recovery` / `tc024_an_empty_preimage_is_refused_instead_of_hashed` | `events.rs:500` / `:524` | 恢复 / 失败 | 同上 |
| 服务语义 | `tc024_success_a_repeated_observation_is_one_row_with_one_id` | `src-tauri/crates/maestro-application/tests/event_store_rules.rs:179` | 成功 | `cd src-tauri && cargo test --test event_store_rules tc024_` |
| 服务语义 | `tc024_conflict_a_volatile_field_change_still_dedupes` | `event_store_rules.rs:210` | 冲突 | 同上 |
| 服务语义 | `tc024_conflict_a_real_transition_is_a_second_row` | `event_store_rules.rs:222` | 冲突（真实跃迁必须另起一行） | 同上 |
| IPC/daemon | `tc024_success_a_repeat_observation_is_a_duplicate_at_the_same_cursor` | `src-tauri/desktop/src/daemon.rs:2271` | 成功 + 冲突（`inserted` → `duplicate`×2，cursor 不变，outbox 仅一行 `processing`） | `cargo test --manifest-path src-tauri/desktop/Cargo.toml tc024` |
| 前端解析 | `TC-024 diagnostics: a status without the extras still parses` / `TC-024/TC-026 diagnostics: ...` | `src/src/ipc.test.ts:785` / `:731` | 成功 / 缺省 | `pnpm --dir src test` |

### TC-026 — Outbox 状态机、lease、reclaim、unknown 单终态

| 层级 | 测试名 | 路径 | 路径类型 | 命令 |
|---|---|---|---|---|
| 规则 | `tc026_the_state_tokens_match_the_frozen_schema` | `src-tauri/crates/maestro-application/src/events/outbox.rs:222` | 成功 | `cd src-tauri && cargo test -p maestro-application tc026_` |
| 规则 | `tc026_terminal_states_are_never_claimed_again` | `outbox.rs:239` | 失败/终态不可重投 | 同上 |
| 规则 | `tc026_a_live_lease_of_the_current_instance_defers_the_attempt` | `outbox.rs:274` | 冲突（活租不可认领） | 同上 |
| 规则 | `tc026_a_dead_owner_lease_is_reclaimed_immediately` | `outbox.rs:290` | 恢复（死主立即回收） | 同上 |
| 规则 | `tc026_an_expired_lease_of_the_same_instance_is_reclaimed_in_place` | `outbox.rs:312` | 恢复（同实例过期） | 同上 |
| 规则 | `tc026_a_stranded_attempt_is_reclaimed_under_the_frozen_predicate` | `outbox.rs:331` | 恢复（中途死亡） | 同上 |
| 规则 | `tc026_pending_and_retry_wait_are_due_regardless_of_lease` | `outbox.rs:364` | 边界 | 同上 |
| 规则 | `tc026_an_unknown_action_has_exactly_one_terminal_state` | `outbox.rs:378` | 失败（未知动作唯一出口 `dispatch_unknown`） | 同上 |
| 规则 | `tc026_the_reclaim_predicate_is_the_frozen_disjunction` | `outbox.rs:388` | 判定式冻结 | 同上 |
| SQLite | `tc026_enqueue_is_idempotent_on_the_idempotency_key` | `sqlite/outbox.rs:505` | 成功 + 重复入队 | `cd src-tauri && cargo test -p maestro-infrastructure tc026_` |
| SQLite | `tc026_the_append_and_its_outbox_row_commit_together` | `outbox.rs:531` | 成功（同事务） | 同上 |
| SQLite | `tc026_a_live_lease_is_not_claimable_but_a_dead_owner_is` | `outbox.rs:563` | 冲突/恢复 | 同上 |
| SQLite | `tc026_a_stranded_processing_attempt_is_reclaimed_exactly_once` | `outbox.rs:634` | 恢复（恰好一次，`attempts` 只加一次） | 同上 |
| SQLite | `tc026_startup_reclaim_recovers_a_stranded_attempt` | `outbox.rs:668` | 恢复（启动回收） | 同上 |
| SQLite | `tc026_a_retry_wait_head_cannot_starve_the_rows_behind_it` | `outbox.rs:702` | 边界（队头不饿死） | 同上 |
| SQLite | `tc026_a_pending_row_is_claimable_by_the_same_instance` / `tc026_reclaim_leaves_a_healthy_self_lease_alone` | `outbox.rs:743` / `:770` | 成功 / 负向（不得回收健康自租） | 同上 |
| SQLite | `tc026_an_unknown_action_terminates_once_with_one_event` | `outbox.rs:795` | 失败（unknown 只一次 + 单条事件） | 同上 |
| SQLite | `tc026_a_non_owner_cannot_terminate_someone_elses_row` | `outbox.rs:851` | 冲突（非 owner 不可终结） | 同上 |
| SQLite | `tc026_the_projection_is_bounded_and_never_exposes_the_payload` | `outbox.rs:880` | 边界（有界、无 payload） | 同上 |
| 服务语义 | `tc026_success_a_restart_reclaims_the_dead_owner_and_terminates_once` / `tc026_failure_a_second_foreign_pass_cannot_produce_a_second_attempt` / `tc026_boundary_a_foreign_owner_on_a_live_lease_is_still_reclaimed` | `event_store_rules.rs:297` / `:331` / `:346` | 成功 / 失败 / 边界 | `cargo test --test event_store_rules tc026_` |
| IPC/daemon | `tc026_success_a_restart_reclaims_the_dead_lease_and_terminates_once` | `src-tauri/desktop/src/daemon.rs:2324` | 恢复（重启回收 → `dispatch_unknown`，attempts=1，单条 unknown 事件，第二次 pass=0） | `cargo test --manifest-path src-tauri/desktop/Cargo.toml tc026` |
| IPC/daemon | `tc026_boundary_the_outbox_projection_is_bounded_to_ten_rows` | `daemon.rs:2408` | 边界（≤10 行，`OUTBOX_PROJECTION_LIMIT`，`daemon.rs:100`） | 同上 |
| 客户端封装 | `tc026_boundary_replay_may_start_only_a_daemon_that_is_not_working` | `src-tauri/desktop/src/lib.rs:1062` | 边界（不复活死 daemon） | 同上 |
| 前端 | `TC-026 failure: a widened or malformed outbox projection fails closed` | `src/src/ipc.test.ts:792` | 失败 | `pnpm --dir src test` |

### TC-041 — cursor 严格递增分页、有界读取、畸形参数

| 层级 | 测试名 | 路径 | 路径类型 | 命令 |
|---|---|---|---|---|
| 规则 | `tc041_the_page_cap_is_fifty_not_the_contract_maximum` | `src-tauri/crates/maestro-application/src/events/cursor.rs:101` | 边界（1/49/50/51/1000 → ≤50） | `cd src-tauri && cargo test -p maestro-application tc041_` |
| 规则 | `tc041_malformed_replay_requests_are_rejected` | `cursor.rs:112` | 失败（`after_cursor<0`、`limit=0`、`limit=1001`） | 同上 |
| 规则 | `tc041_next_cursor_never_moves_backwards` | `cursor.rs:135` | 边界（空页回显 `after_cursor`） | 同上 |
| 规则 | `tc041_pages_are_strictly_increasing_across_a_replay_sequence` | `cursor.rs:146` | 边界 | 同上 |
| 规则 | `tc041_command_idempotency_is_a_three_way_decision` | `events/idempotency.rs:118` | 成功/冲突三分支 | 同上 |
| 服务语义 | `tc041_success_a_full_sequence_pages_without_gaps_or_repeats` | `event_store_rules.rs:239` | 成功（120 事件全序列无缺口） | `cargo test --test event_store_rules tc041_` |
| 服务语义 | `tc041_boundary_the_page_cap_wins_over_the_request` | `event_store_rules.rs:265` | 边界（请求 1000 → 50） | 同上 |
| 服务语义 | `tc041_failure_a_malformed_after_cursor_is_rejected_before_any_read` | `event_store_rules.rs:283` | 失败 | 同上 |
| SQLite | `tc041_paging_is_strictly_increasing_and_bounded` | `sqlite/events.rs:450` | 成功（60 行分 50+10，尾页 `next_cursor=60`） | `cargo test -p maestro-infrastructure tc041_` |
| SQLite | `tc041_a_cursor_past_the_end_is_an_empty_page_not_an_error` / `tc041_a_malformed_page_request_is_rejected_before_any_read` | `events.rs:478` / `:490` | 边界 / 失败 | 同上 |
| IPC/daemon | `tc041_success_event_replay_pages_the_real_store_without_gaps_or_repeats` | `daemon.rs:2118` | 成功（真实 SQLite + IPC 分派） | `cargo test --manifest-path src-tauri/desktop/Cargo.toml tc041` |
| IPC/daemon | `tc041_failure_event_replay_rejects_malformed_requests_before_any_read` | `daemon.rs:2219` | 失败（`EVENT_INVALID_AFTER_CURSOR`/`EVENT_INVALID_LIMIT`/未声明字段） | 同上 |
| 客户端封装 | `tc041_success_a_page_is_accepted_only_when_its_cursors_advance` / `tc041_failure_an_undeclared_envelope_field_cannot_reach_the_ui` | `src-tauri/desktop/src/lib.rs:1011` / `:1039` | 成功 / 失败 | 同上 |
| 前端 | `TC-041 success: a real EventPage passes strict validation in cursor order` / `TC-041 failure: duplicate/descending cursors ... fail closed` / `TC-041 boundary: an out-of-contract cursor or limit never reaches the transport` / `TC-041 recovery: a replay error keeps the daemon's code and correlation id` | `src/src/ipc.test.ts:664` / `:675` / `:715` / `:836` | 成功 / 失败 / 边界 / 恢复 | `pnpm --dir src test` |

服务端二次收敛点（`min(limit,50)`）共两处，构成纵深防御：`src-tauri/desktop/src/daemon.rs:327`（`rule::page_limit`）与 `src-tauri/crates/maestro-infrastructure/src/sqlite/events.rs:151`（`limit.min(PAGE_LIMIT)`）。

---

## 5. TC-105 / TC-106 / TC-109 的 GUI 归属（G-CLIENT）

任务卡把 TC-105/106/109 与 TC-024/026/041 一并列入，但三者的 **GUI 侧证据** 属于 `G-CLIENT`（`required_role: client_operation_verifier`），本次 `qa_verifier` 委托范围仅为 G-AUTO + G-INT，故 GUI 面判 **NOT_TESTED**。

单元/契约层已在 A1 与 A4 中全部通过（`src-tauri/desktop/src/daemon.rs`）：

- TC-105：`:1664` 真实进程身份往返、`:1684` 响应信封在传输壳内、`:1731` 未授权不泄 token、`:1776` 未知方法/错误 token 失败关闭。
- TC-106：`:1799` `system.shutdown` 按键幂等 + 缺 `idempotency_key` 拒绝（`IPC_INVALID_ARGUMENT`）+ 第二次 `SHUTDOWN_ACCEPTED` + `record.stopped=true`。
- TC-109：`:1859` `getStatus` 空参数强制、`:1877` 未声明信封字段/坏 id 失败关闭、`:1911` token 常量时间精确比较、`:2028` `db.getStatus` 来自真实探测而非常量。

G-CLIENT 需在 Windows 11 x64 + WebView2 真实客户端上，用 `Build & Runtime` 的 `Commit=1feeadbe`、`Contract Version=1.6.0`、`Data Source=TAURI_IPC_REAL`、`Mock Mode=DISABLED` 逐条执行 `CLIENT-TASK-I1.1-006-01/02/03`。本报告不重复、也不替代该证据。

---

## 6. 变异探针（全部在 `/tmp` 副本，仓库零改动）

方法：`rsync` 出 slim 副本（`src-tauri/` + `migrations/` + `contracts/` + `tests/fixtures/` + `src/dist/`）→ 施加单一变异 → `find … -exec touch {} +`（避免 cargo 基于 mtime 的陈旧指纹）→ `CARGO_TARGET_DIR=/tmp/qa006/target cargo test --no-fail-fast`。

**基线对照**：未变异副本 `cargo test --workspace` = **0**（170 passed）、desktop = **0**（77 passed），证明 target 复用不污染结论。

| # | 变异 | 命令 | Exit | 变红测试 |
|---|---|---|---|---|
| P1 | `canonical_preimage` 恒定化（不同输入 → 同一 preimage/id） | `cargo test --workspace --no-fail-fast` | **101** | `events::event::tests::tc024_preimage_is_the_pinned_length_prefixed_layout`；`tc024_conflict_a_real_transition_is_a_second_row`；`tc041_boundary_the_page_cap_wins_over_the_request`；`tc041_success_a_full_sequence_pages_without_gaps_or_repeats` |
| P1′ | 同上，daemon 层 | `cargo test --manifest-path src-tauri/desktop/Cargo.toml --no-fail-fast` | **101** | `daemon::tests::tc026_success_a_restart_reclaims_the_dead_lease_and_terminates_once` |
| P2 | 删除 `ON CONFLICT(event_id) DO NOTHING`（`sqlite/events.rs:266`） | `cargo test --workspace --no-fail-fast` | **101** | `sqlite::events::tests::tc024_append_then_duplicate_keeps_one_row_and_one_cursor`；`sqlite::events::tests::tc024_a_volatile_field_cannot_change_the_id`；`sqlite::outbox::tests::tc026_enqueue_is_idempotent_on_the_idempotency_key`；`sqlite::outbox::tests::tc026_the_append_and_its_outbox_row_commit_together`（失败信息均为 `UNIQUE constraint failed: events.event_id`） |
| P2′ | 同上，daemon 层 | `cargo test --manifest-path src-tauri/desktop/Cargo.toml --no-fail-fast` | **101** | `daemon::tests::tc024_success_a_repeat_observation_is_a_duplicate_at_the_same_cursor`；`daemon::tests::tc041_success_event_replay_pages_the_real_store_without_gaps_or_repeats` |
| P3 | 关闭启动期死主回收（`reclaim_dead_leases` → `Ok(0)`，`sqlite/outbox.rs:134`） | `cargo test --workspace --no-fail-fast` | **101** | `sqlite::outbox::tests::tc026_startup_reclaim_recovers_a_stranded_attempt`；`sqlite::outbox::tests::tc026_reclaim_leaves_a_healthy_self_lease_alone`；`sqlite::outbox::tests::tc026_a_pending_row_is_claimable_by_the_same_instance` |
| P3′ | 同上，daemon 层 | `cargo test --manifest-path src-tauri/desktop/Cargo.toml --no-fail-fast` | **101** | `daemon::tests::tc026_success_a_restart_reclaims_the_dead_lease_and_terminates_once` |
| P4 | `event.replay` 忽略服务端 `min(limit,50)`（`rule::page_limit` 返回 `limit`，`events/cursor.rs:70`） | `cargo test --workspace --no-fail-fast` | **101** | `events::cursor::tests::tc041_the_page_cap_is_fifty_not_the_contract_maximum`；`tc041_boundary_the_page_cap_wins_over_the_request` |
| P4′ | 同上，daemon 层 | `cargo test --manifest-path src-tauri/desktop/Cargo.toml --no-fail-fast` | **0** | 无（见 F-02：daemon 用例只请求 `limit=50`，且 `sqlite/events.rs:151` 有第二道 clamp 兜底） |
| **P5** | **shutdown 时排空 outbox**（`daemon.rs:1275` 处对 `dispatch_pass` 循环） | `cargo test --manifest-path src-tauri/desktop/Cargo.toml --no-fail-fast` | **0** | **无 —— 存活变异体（F-01）** |
| P5b | 追加即派发（`append_transition` 内直接 `dispatch_pass`，等价“后台定时器/脱离请求 tick 派发”） | `cargo test --manifest-path src-tauri/desktop/Cargo.toml --no-fail-fast` | **101** | `daemon::tests::tc026_success_a_restart_reclaims_the_dead_lease_and_terminates_once`（`daemon.rs:2371`: 期望 `pending`，实际 `dispatch_unknown`） |

**探针小结**：5/6 个变异被自动测试立即判红（P1、P2、P3、P4、P5b），说明 event_id 确定性、同 id 去重、启动回收、有界分页与“派发只在请求 tick”这五类不变量都有真实的自动化守卫，而非恒真断言。

---

## 7. 发现

### F-01（MINOR，覆盖缺口）— “shutdown 不排空 outbox”无任何自动化测试守卫

- **现象**：在 `system.shutdown` 分支排空 outbox（P5）后，`cargo test --manifest-path src-tauri/desktop/Cargo.toml` 仍 **exit 0，77 passed**。
- **原因**：一是没有任何用例在“已迁移 DB + 有 processing 行”的前提下调用 `system.shutdown` 并检查 outbox 状态（`tc106_shutdown_is_idempotent_per_key_and_requires_the_key`（`daemon.rs:1799`）只断言信封与 runtime 文件，且其 `node()` 使用未迁移目录，`record_state` 直接返回 `None`）；二是重启回收用例 `tc026_success_a_restart_...`（`daemon.rs:2324`）用“新建第二个 `EventStoreRuntime`”模拟重启，绕过了 shutdown 分支。
- **影响**：该不变量仅由注释（`daemon.rs:88`、`:298`、`:1272`）与 `CLIENT-TASK-I1.1-006-03` / G-E2E 的真实重启观察承担。产品当前实现正确（`record_state` 后不排空），故非产品缺陷；但回归风险只能靠 GUI/E2E 兜底。
- **建议**：后续任务补一条“迁移后的 DB + processing 行 → `system.shutdown` → 行仍为 `processing` 且 attempts 不变”的 daemon 单测。
- **对闸门的影响**：不改变 G-AUTO/G-INT 判定（探针族 P5b 仍证明“脱离 tick 派发”会被抓）；仅记录为覆盖债务。

### F-02（INFO，注释过度声明）

- `src-tauri/crates/maestro-infrastructure/src/sqlite/events.rs:352-358` 的注释称“drift on **either** side of the split fails here”，但该测试用本地 `maestro_preimage` 重述字节串，不调用 `maestro_application::canonical_preimage`。P1（恒定化 application 侧原像）后该测试**未变红**，实际变红的是 application 侧向量测试。
- 结论：分层校验仍成立（application 侧有等价固定向量，`event.rs:233`），只是注释表述偏强，建议措辞收敛。

### 正向确认

- `git status --short` 全程仅显示未跟踪目录（`tests/evidence/TASK-I1.1-006/reviews/` 为 code reviewer 既有产物，`tests/evidence/TASK-I1.1-006/qa/` 为本报告）；`git rev-parse HEAD` 始终为 `1feeadbe`；**未修改任何源文件、未 commit、未 merge**。
- 变异探针全部在 `/tmp/qa006/p*` 副本内完成；仓库内 `target/` 未被写入。

---

## 8. 复现（本报告使用的精确命令）

```sh
cd /Users/xuesh/www/Maestro-worktrees/TASK-I1.1-006
git rev-parse HEAD            # 1feeadbefcd1af78eba30815867dd653ef63acc9

cd src-tauri && cargo test --workspace                       ; echo $?   # 0
cargo clippy --workspace --all-targets -- -D warnings        ; echo $?   # 0
cargo fmt --all --check                                      ; echo $?   # 0
cd .. && cargo test --manifest-path src-tauri/desktop/Cargo.toml; echo $? # 0
pnpm --dir src test                                          ; echo $?   # 0
pnpm --dir src run typecheck                                 ; echo $?   # 0
python3 tests/test_document_contracts.py                     ; echo $?   # 0
python3 tests/test_schema_invariants.py                      ; echo $?   # 0
python3 tests/test_client_validation_contracts.py            ; echo $?   # 0
python3 tests/test_task_readiness.py                         ; echo $?   # 0
python3 tests/test_doc_encoding.py                           ; echo $?   # 0
python3 scripts/ci_plan_sync.py                              ; echo $?   # 0
(cd docs && shasum -a 256 -c SHA256SUMS.txt)                 ; echo $?   # 0
git diff --check; git diff --check f4e2826..HEAD             ; echo $?   # 0
for p in contracts docs/tasks .github migrations; do git diff --stat f4e2826..HEAD -- $p | wc -l; done  # 0 0 0 0
```

TEP jsonschema（stdin here-doc，不落盘）：

```sh
python3 - <<'PY'
import json, yaml
from pathlib import Path
from jsonschema import Draft202012Validator
schema = json.loads(Path('.maestro/schemas/task-execution-plan.schema.json').read_text())
Draft202012Validator.check_schema(schema)
v = Draft202012Validator(schema)
t = 'docs/iterations/i1.1/TASK-I1.1-006/TASK-EXECUTION-PLAN.yaml'
errs = list(v.iter_errors(yaml.safe_load(Path(t).read_text())))
print(t, 'errors=', len(errs)); raise SystemExit(0 if not errs else 1)
PY
echo $?   # 0
```

变异探针（示例：P2，其余同构，替换变异点即可）：

```sh
rsync -a --exclude target/ <worktree>/src-tauri <worktree>/migrations \
        <worktree>/contracts <worktree>/tests/fixtures /tmp/qa006/pN/
cp -a <worktree>/src/dist /tmp/qa006/pN/src/
# 施加变异（P2：删除 "ON CONFLICT(event_id) DO NOTHING"）
find /tmp/qa006/pN -type f -not -path '*/.git/*' -exec touch {} +
cd /tmp/qa006/pN/src-tauri && CARGO_TARGET_DIR=/tmp/qa006/target \
  cargo test --workspace --no-fail-fast ; echo $?   # 101
```

---

## 9. 附件（日志，均在 `/tmp/qa006/`，不入库）

`cargo-test.log`、`clippy.log`、`fmt.log`、`desktop-test.log`、`pnpm-test.log`、`typecheck.log`、`test_document_contracts.log`、`test_schema_invariants.log`、`test_client_validation_contracts.log`、`test_task_readiness.log`、`test_doc_encoding.log`、`ci_plan_sync.log`、`shasum.log`、`tep_jsonschema.log`、`probe0.log`、`probe0d.log`、`probe1.log`、`probe1-desktop.log`、`probe2.log`、`probe2-desktop.log`、`probe3.log`、`probe3-desktop.log`、`probe4.log`、`probe4-desktop.log`、`probe5.log`、`probe5b.log`。
