# QA-I1.1-010 — 独立 QA 验证报告（G-AUTO / G-INT）

| 属性 | 值 |
|---|---|
| 报告 ID | QA-I1.1-010-20261212 |
| 任务 | TASK-I1.1-010 — 统一日志、Correlation ID 与诊断元信息 |
| PR / Head SHA | #88 / `008ca114163b5dbe15d274f234ca5e067446c4be` |
| Worktree | `/Users/xuesh/www/Maestro-worktrees/TASK-I1.1-010` |
| 验证角色 | 独立 QA Verifier（G-AUTO + G-INT；非 Implementer，未修改源码/未 commit/未 merge） |
| 日期 / UTC | 2026-12-12 / 2026-12-12T10:36:48Z |
| 环境 | macOS Darwin；cargo/rustc `1.98.1`；node `v22.23.4`；pnpm `12.5.1`；Python `3.13.12`；jsonschema `4.26.0`；jq `1.7.1` |

## 0. 验证前置与执行约定

- `git rev-parse HEAD` = `008ca114163b5dbe15d274f234ca5e067446c4be`，与 PR #88 Head 一致。
- 验证开始时 `git status --short` 无任何 tracked 变更；仓库根节点**没有** `Cargo.toml`，故 `cargo test --workspace` / `cargo clippy --workspace --all-targets -- -D warnings` / `cargo fmt --all --check` 按 `.github/workflows/ci.yml:74-82` 的 `working-directory: src-tauri` 执行（命令字符串原样不变）。`cargo test --manifest-path src-tauri/desktop/Cargo.toml` 在 worktree 根执行。
- 前置构建产物 `src/node_modules/`、`src/dist/web/`、`src-tauri/target/` 已存在，满足 Tauri `generate_context!()` 与 pnpm 测试前置条件。
- 验证期间出现并行角色生成的**未跟踪**证据目录 `tests/evidence/TASK-I1.1-010/{reviews,security,verifier}/`；本次验证只写本报告，未触碰这些目录。

---

## 1. G-AUTO — 自动化单元 / Lint / Typecheck

| # | 精确命令（cwd） | Exit | 计数 / 结果 |
|---|---|---:|---|
| A1 | `cd .../src-tauri && cargo test --workspace` | **0** | 7 crate 单测共 **114 passed / 0 failed**（adapters 14、application 10、daemon 30、domain 5、infrastructure 50、ipc 3、ports 2）；7 个 doc-test target 各 0 test |
| A2 | `cd .../src-tauri && cargo clippy --workspace --all-targets -- -D warnings` | **0** | 7 crate 全部 `Finished dev`，**0 warning / 0 error** |
| A3 | `cd .../src-tauri && cargo fmt --all --check` | **0** | 输出 0 字节，无 diff |
| A4 | `cd <worktree> && cargo test --manifest-path src-tauri/desktop/Cargo.toml` | **0** | lib 单测 64 + 集成 `tests/supervisor_live.rs` 4 = **68 passed / 0 failed**；2 doc-test target 0 test |
| A5 | `cd <worktree> && pnpm --dir src test` | **0** | `tsc` + `node --test dist/*.test.js` 50 passed / 0 failed（`1..50`）+ `test:components` 32 passed / 0 failed；合计 **82 passed / 0 failed** |
| A6 | `cd <worktree> && pnpm --dir src run typecheck` | **0** | `tsc --noEmit` ×3（tsconfig / web / node）全部 0 error |

证据日志：`/tmp/qa_i1_1_010_{cargo_test_workspace,clippy,fmt,desktop_test,pnpm_test,typecheck}.log`。

A1 中 TC-038 相关测试（全部 `ok`）：
- `supervisor::tests::tc038_causation_helpers_keep_cid_and_stage_reconciling` — `src-tauri/crates/maestro-daemon/src/supervisor.rs:3152`
- `supervisor::tests::tc038_causation_failure_rejects_bad_cid_and_unknown_stage` — `supervisor.rs:3192`
- `supervisor::tests::tc038_causation_boundary_accepts_exact_contract_lengths` — `supervisor.rs:3209`
- `supervisor::tests::tc038_causation_recovery_after_rejection_reuses_the_same_validation` — `supervisor.rs:3219`
- `supervisor::tests::tc038_secret_scan_and_redaction_never_emit_credential_values` — `supervisor.rs:3235`

A4 中 TC-038 相关测试（全部 `ok`）：`daemon::tests::tc038_attempt_line_reconciles_with_the_request_cid`（`desktop/src/daemon.rs:1462`）、`tc038_failure_boundary_and_recovery_attempt_lines_keep_fresh_causation`（`:1489`）、`tc038_secret_scan_of_log_and_attempt_lines_has_zero_hits`（`:1475`）、`tests::tc038_status_result_and_desktop_log_share_cid_and_causation`（`desktop/src/lib.rs:697`）、`tc038_probe_failure_and_recovery_keep_distinct_fresh_ids`（`:718`）、`tc038_boundary_invalid_cid_becomes_a_placeholder_not_a_leaked_value`（`:735`）；真实 `--daemon` 集成 `tc025_tc106_live_daemon_bridge_delegation_and_shutdown`（`desktop/tests/supervisor_live.rs:86`）在 `:159-168` 对账真实 stdout 的 `correlation_id` / `causation_id` / `log_schema`。

A5 中 TC-038 相关测试（全部 `ok`）：`TC-038 success/failure/boundary/recovery/AC-02`（`src/src/ipc.test.ts:516,535,547,559,572`）。

**G-AUTO 判定：PASS**（A1–A6 全 exit 0；成功/失败/边界/恢复与 AC-02 负向扫描均通过；非恒定/非 mock 性见 §4）。

---

## 2. G-INT — 集成 / 契约 / 回归

所有 Python 命令 cwd = worktree root。

| # | 精确命令 | Exit | 计数 / 结果 |
|---|---|---:|---|
| I1 | `python3 tests/test_document_contracts.py` | **0** | commands=143、events=60、schema_defs=240、tasks=132、cards=132、requirements=91、tests=108、pages=30；017 additive-only 守卫通过 |
| I2 | `python3 tests/test_schema_invariants.py` | **0** | 25 条 accept/reject + 017 additive-only 守卫，`foreign_key_check []`，ALL INVARIANT TESTS PASSED |
| I3 | `python3 tests/test_client_validation_contracts.py` | **0** | tasks=132、acceptance_criteria=373、scenarios=373、verification_methods=6、iterations=11、sessions=10；`:39` 断言 TC-105/106/109 ∈ task.test_ids |
| I4 | `python3 tests/test_task_readiness.py` | **0** | total=132、spec_ready=132、lifecycle_ready=8、claimed=1、completed=17、in_refinement=106 |
| I5 | `python3 tests/test_doc_encoding.py` | **1**（当前 worktree）/ **0**（clean Head 复验） | 当前 worktree 因并行角色未跟踪的无后缀二进制 `tests/evidence/TASK-I1.1-010/verifier/round-20261212/scripts/axctl` 抛 `UnicodeDecodeError`（`0xcf` at byte 0）；该文件不在 HEAD（只跟踪 `IMPLEMENTATION-NOTES.md`）。在 `/tmp/qa_i1_1_010_mut` clean checkout（同 SHA）复验：**3006 files UTF-8 strict decode PASS / 384 binary payloads skipped**，exit 0 |
| I6 | `python3 scripts/ci_plan_sync.py` | **0** | 17 steps 与 `ci.yml` 镜像一致、cargo.lock digest 当前 |
| I7 | `cd docs && sha256sum -c SHA256SUMS.txt` | **0** | **830 行 OK / 0 FAILED** |
| I8 | TEP jsonschema（下方命令） | **0** | 2 文件 valid / 0 errors；`Draft202012Validator.check_schema` 通过 |

I8 精确命令（Python here-doc，未写入仓库）：

```
python3 - <<'PY'
import json, yaml
from pathlib import Path
from jsonschema import Draft202012Validator
schema = json.loads(Path('.maestro/schemas/task-execution-plan.schema.json').read_text())
Draft202012Validator.check_schema(schema)
v = Draft202012Validator(schema)
for t in ['docs/templates/task-execution-plan.yaml',
          'docs/iterations/i1.1/TASK-I1.1-010/TASK-EXECUTION-PLAN.yaml']:
    errs = list(v.iter_errors(yaml.safe_load(Path(t).read_text())))
    assert not errs, (t, errs)
PY
```

schema：`.maestro/schemas/task-execution-plan.schema.json`（draft 2020-12）；目标 TEP `docs/iterations/i1.1/TASK-I1.1-010/TASK-EXECUTION-PLAN.yaml`。证据日志：`/tmp/qa_i1_1_010_{test_document_contracts,test_schema_invariants,test_client_validation_contracts,test_task_readiness,test_doc_encoding,test_doc_encoding_clean,ci_plan_sync,sha256sum,tep_jsonschema}.log`。

**G-INT 判定：PASS**（PR Head 内容维度 I1–I8 全绿；I5 的 exit 1 完全由未跟踪并行证据产物触发，clean 同 SHA 复验 exit 0，详见 F-01）。

---

## 3. TEP 闸门映射

`docs/iterations/i1.1/TASK-I1.1-010/TASK-EXECUTION-PLAN.yaml`：`G-AUTO`（`:330`）与 `G-INT`（`:342`）均 `applicability: required`、`required_role: qa_verifier`。本报告即两闸证据；TEP 自身通过 I8（0 errors）。证据项对应：`commands_with_exit_codes`→§1/§2；`cargo_test_workspace_exit_code`→A1；`cargo_clippy_workspace_dash_D_warnings_exit_code`→A2；`cargo_test_desktop_exit_code`→A4；`tc038_success_failure_boundary_recovery_results`+`cid_validation_and_redaction_assertions`→A1/A4/A5 + §4；`document_contracts_guard_exit`…`ci_plan_sync_exit`→I1/I2/I3/I4/I6；`contract_1_6_0_fields_unchanged`→I1/I2；`supervisor_and_db_regression_results`→A1/A4；`plan_schema_validation_exit_code`→I8。`G-CLIENT`（`:357`）`required_role: client_operation_verifier`，**不在本 verifier 委托范围**。

---

## 4. 变异 / 负向探针（证明测试会 RED）

方法：`git worktree add --detach /tmp/qa_i1_1_010_mut 008ca114...` 建立 clean 副本，仅在副本内编辑；每次变异后运行目标测试；结束后 `git checkout --` 还原并 `git worktree remove --force`。**原 worktree 未被修改，HEAD 仍为 `008ca114...`，临时 worktree 已删除。** TS 探针通过 symlink 原 `src/node_modules` 提供依赖；Rust 探针使用隔离 `CARGO_TARGET_DIR=/tmp/qa_i1_1_010_mut_target`。

| 探针 | 变异操作（仅临时副本） | 精确命令（cwd） | Exit | RED 证据 |
|---|---|---|---:|---|
| M1 恒定 cid | `newCorrelationId()` 恒定返回 `cid-00000000-0000-4000-8000-000000000000`（`src/src/shared/api/ipc.ts:408`） | `/tmp/qa_i1_1_010_mut && pnpm --dir src test` | **1** | `not ok 9 - TC-043 correlation id: every operation gets a fresh uuid-v4-backed id`；`expected/actual` 同为常量、`operator: notStrictEqual`；49 pass / 1 fail |
| M2 禁用脱敏 | `sanitize_log_line()` 首行 `return line.to_string();`（`supervisor.rs:978`） | `/tmp/qa_i1_1_010_mut/src-tauri && CARGO_TARGET_DIR=/tmp/qa_i1_1_010_mut_target cargo test -p maestro-daemon tc038_secret_scan_and_redaction_never_emit_credential_values` | **101** | `... FAILED`；panic `supervisor.rs:3246` “negative secret scan must find 0 hits”；0 passed / 1 failed / 29 filtered |
| M3 移除 causation helper | `diagnostic_fields()` 只输出 `log_schema=`，不再输出 `causation_id=`（`supervisor.rs:950`） | 同上 + `cargo test -p maestro-daemon tc038_causation_helpers_keep_cid_and_stage_reconciling` | **101** | `... FAILED`；panic `supervisor.rs:3168` `assertion failed: line.contains(&format!("causation_id={cause}"))`；0 passed / 1 failed / 29 filtered |
| M4 禁用前端脱敏 | `redactDiagnosticText()` 首行 `return value;`（`ipc.ts:260`） | `/tmp/qa_i1_1_010_mut && pnpm --dir src test` | **1** | `not ok 34 - TC-038 AC-02: redaction has zero credential hits and keeps stable tokens`；“secret scan must find zero hits / true !== false”；49 pass / 1 fail |

证据日志：`/tmp/qa_i1_1_010_mut_{M1,M2,M3,M4}.log`。结论：4 个探针全部按预期 RED，证明 cid 新鲜度、Rust/TS 双侧脱敏与 causation helper 均为真实逻辑，且现有测试具备检出能力；探针已全部还原。

---

## 5. 测试 ID 映射（TC-038 / 105 / 106 / 109）

| TC | 测试名 / 位置 | 命令 | 结果 | 闸门 |
|---|---|---|---|---|
| TC-038 | Rust：`supervisor.rs:3152/3192/3209/3219/3235`；`desktop/src/lib.rs:697/718/735`；`desktop/src/daemon.rs:1462/1475/1489`；集成 `desktop/tests/supervisor_live.rs:86`（`:159-168` cid/causation/schema 对账）。TS：`src/src/ipc.test.ts:516/535/547/559/572`。M2/M3/M4 RED | A1、A4、A5 | PASS | G-AUTO + G-INT |
| TC-105 | 契约层：`tests/test_client_validation_contracts.py:39`（TC-105 ∈ task.test_ids）；TS `ipc.test.ts:166/178/351/590`（health/db facade 字段保真与 cid 映射）。**真实 GUI 场景 `CLIENT-TASK-I1.1-010-01/02` 由 `client_operation_verifier` 在真实 Maestro Desktop Client 上执行，属 G-CLIENT 硬门** | I3、A5；真实 GUI **不在本委托** | **NOT_TESTED（真实 GUI，G-CLIENT-owned）**；契约/单元层 PASS | 不在本闸（G-CLIENT 单独判定） |
| TC-106 | `supervisor.rs:2233`；`desktop/src/client.rs:746/762`、`daemon.rs:1213`、`db.rs:2358/2382`、`lib.rs:611`；集成 `supervisor_live.rs:86`；TS `ipc.test.ts:187/202/365/389/401/590`；契约 `test_client_validation_contracts.py:39` | A1、A4、A5、I3 | PASS（幂等/重复 shutdown/DB replay 回归） | G-AUTO + G-INT |
| TC-109 | `tests/test_schema_invariants.py`（25 反例 + FK）、`tests/test_document_contracts.py`（1.6.0 additive-only）、`tests/test_client_validation_contracts.py:39`；TS `ipc.test.ts:217/225/484/491/590`；I7 摘要校验、I8 TEP schema 校验 | I1、I2、I3、I7、I8、A5 | PASS | G-INT（含 G-AUTO 单元） |

---

## 6. 发现（Findings）

- **F-01（Info / 环境污染，非 PR 缺陷）**：`python3 tests/test_doc_encoding.py` 在共享 worktree 内 exit 1，触发点是并行客户端验证角色写入的**未跟踪、无后缀**二进制 `scripts/axctl`；该 guard 的 `EXCLUDED_SUFFIXES`（`test_doc_encoding.py:15-16`）不豁免无后缀二进制。同 SHA clean checkout 复验 exit 0（3006 文件 / 384 二进制跳过）。既不回滚他人证据，也不修改 guard；G-INT 按 PR Head 内容判 PASS。
- **F-02（Info / 范围）**：TC-105 真实客户端 GUI 两场景按 TEP `:357` 属 G-CLIENT、`client_operation_verifier` 专属；本 verifier 仅 G-AUTO/G-INT，故真实 GUI NOT_TESTED，**非缺陷**，不得用本报告替代。
- **F-03（Info / 执行上下文）**：workspace cargo 命令的 cwd 为 `src-tauri`（`ci.yml:74-82`），仓库根无 `Cargo.toml`；A4 依赖 gitignored 的 `src/dist/web/` 构建产物，干净 checkout 需先构建前端。
- 无 High / Medium 严重度发现。

---

## 7. 闸门判定汇总

| Gate | 判定 | 证据 |
|---|---|---|
| **G-AUTO** | **PASS** | §1 A1–A6 全 exit 0（114+68+82 tests）；§4 M1/M3/M4 RED 证明 cid/helper/脱敏真实有效 |
| **G-INT** | **PASS** | §2 I1–I4/I6–I8 全 exit 0；I5 在 clean 同 SHA 复验 exit 0，当前 worktree 失败源为未跟踪并行产物（F-01） |
| G-CLIENT | NOT_TESTED（不在本委托） | TEP `:357` 指定 `client_operation_verifier`；TC-105 真实 GUI 须独立执行 |

---

## 8. 结论

在 PR #88 Head `008ca114...` 上，**G-AUTO 与 G-INT 均判 PASS**：全部指定命令在正确 CI 上下文按原字符串执行，A1–A6 全 exit 0，430 个单测/集成测试（114+68+82）与 3 次 typecheck 通过；契约、摘要（830 OK）与 TEP jsonschema（2 valid）全绿；4 个变异探针全部 RED，证明 correlation/causation 与脱敏不是恒定/mock。TC-038/106/109 通过；TC-105 真实 GUI 属 G-CLIENT、本闸 NOT_TESTED。唯一环境发现 F-01 为并行未跟踪二进制导致的编码守卫误报，clean 同 SHA 复验为 0。验证全程未修改源码、未 commit、未 merge；仅写入本报告。
